//! Traversal, path fidelity, ignore rules and file selection.
use super::*;

#[test]
fn colour_writes_ripgrep_s_escapes_around_the_path_line_number_and_match() {
    let data = text("x\nfoo foo\n");
    let needle = text("foo");
    let got = lit_scan(&data[..], &needle[..], false);
    let mut out = Vec::with_capacity(256);
    render_human(
        &mut out,
        "a.txt".as_bytes(),
        &data[..],
        &got,
        1,
        0,
        ":".as_bytes(),
        t_fmt(true, true, true),
        None,
        &t_empty_engine(),
    );
    assert_eq!(
        to_str(&out).unwrap(),
        "\x1b[0m\x1b[35ma.txt\x1b[0m:\x1b[0m\x1b[32m2\x1b[0m:\x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m \x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m\n"
    );
}

#[test]
fn the_walk_reads_gitignore_git_info_exclude_and_ignore_with_ignore_winning() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_walk").unwrap();
        os::mkdir_all(&path::join(&root, "src")).unwrap();
        os::mkdir_all(&path::join(&root, "build")).unwrap();
        os::mkdir_all(&path::join(&root, ".hid")).unwrap();
        os::mkdir_all(&path::join(&root, ".git/info")).unwrap();
        sys::write_text(&path::join(&root, "a.log"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "keep.log"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "excluded.txt"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "any.txt"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "build/x.txt"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "src/c.txt"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "src/d.log"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "src/keep.log"), "x\n").unwrap();
        sys::write_text(&path::join(&root, ".hid/h.txt"), "x\n").unwrap();
        sys::write_text(
            &path::join(&root, ".gitignore"),
            "*.log\n!keep.log\nbuild/\nsrc/c.txt\n",
        )
        .unwrap();
        sys::write_text(&path::join(&root, ".git/info/exclude"), "excluded.txt\n").unwrap();
        sys::write_text(&path::join(&root, ".ignore"), "any.txt\n!src/c.txt\n").unwrap();
        let mut out: Vec<String> = Vec::new();
        assert!(
            collect_files(
                &root,
                &Options::new(),
                walker::GitIgnorePolicy::ForceRepo,
                &mut out
            )
            .is_none()
        );
        assert_eq!(out.len(), 3);
        assert!(out[0].ends_with(&t_host_path("/keep.log")));
        assert!(out[1].ends_with(&t_host_path("/src/c.txt")));
        assert!(out[2].ends_with(&t_host_path("/src/keep.log")));
        let mut plain: Vec<String> = Vec::new();
        assert!(
            collect_files(
                &root,
                &Options::new(),
                walker::GitIgnorePolicy::Never,
                &mut plain
            )
            .is_none()
        );
        assert_eq!(plain.len(), 7);
        let g = walker::Glob::parse("!**/skip.me");
        assert!(g.matches("a/skip.me", walker::EntryKind::File));
        assert!(!g.matches("a/skip.me.not", walker::EntryKind::File));
        let only: Vec<walker::Glob> =
            vec![walker::Glob::parse("*.txt"), walker::Glob::parse("!no.txt")];
        assert!(walker::allowed(&only, "a.txt", walker::EntryKind::File));
        assert!(!walker::allowed(&only, "a.md", walker::EntryKind::File));
        assert!(!walker::allowed(&only, "no.txt", walker::EntryKind::File));
        os::remove_all(&root).unwrap()
    };
}

#[test]
fn metacharacter_free_patterns_stay_on_the_literal_simd_path() {
    assert!(!needs_regex("fn main"));
    assert!(!needs_regex("hello world"));
    assert!(needs_regex("fn [a-z_]+\\("));
    assert!(needs_regex("struct|enum"));
    assert!(needs_regex("a.b"));
    assert!(needs_regex("^fn "));
    let fn_hints = literal_hints("fn [a-z_]+\\(").unwrap();
    assert!(fn_hints.len() == 1 && fn_hints[0] == "fn ");
    let anchor_hints = literal_hints("^fn ").unwrap();
    assert!(anchor_hints.len() == 1 && anchor_hints[0] == "fn ");
    let alt_hints = literal_hints("struct|enum").unwrap();
    assert!(alt_hints.len() == 2 && alt_hints[0] == "struct" && alt_hints[1] == "enum");
    let grp_hints = literal_hints("(foo|bar)").unwrap();
    assert!(grp_hints.len() == 2 && grp_hints[0] == "foo" && grp_hints[1] == "bar");
    assert_eq!(literal_hints("(foo|bar)?").unwrap().len(), 0);
}

#[test]
fn a_streamed_file_prints_exactly_what_the_whole_buffer_path_prints() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_huge").unwrap();
        let path = path::join(&root, "big.log");
        let needle_line = text("needle here\n");
        let filler_line = text("lorem ipsum dolor sit amet consectetur\n");
        let mut body = Vec::with_capacity(5400000);
        let mut i: usize = 0;
        while body.len() < 5300000 {
            if i.is_multiple_of(1000) {
                body.extend_from_slice(&needle_line[..]);
            } else {
                body.extend_from_slice(&filler_line[..]);
            }
            i += 1;
        }
        sys::Fs::write(&path, &body).unwrap();
        let data = sys::Fs::read(&path).unwrap();
        assert!(data.len() > 4194304);
        let mut opts = Options::new();
        opts.query = "needle".to_string();
        opts.fixed = true;
        let e = Engine::new(&opts).unwrap();
        let mut scratch = Vec::with_capacity(65536);
        let mut sink = Vec::with_capacity(65536);
        let mut ctx = Ctx::new(0, 0);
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
        let none: Option<usize> = None;
        let found = scan_whole(&data[..], &opts, &e, none, false).unwrap();
        let mut want = Vec::with_capacity(65536);
        render_human(
            &mut want,
            path.as_bytes(),
            &data[..],
            &found,
            1,
            0,
            ":".as_bytes(),
            t_fmt(false, true, true),
            None,
            &t_empty_engine(),
        );
        assert_eq!(streamed, to_str(&want).unwrap());
        assert_eq!(hit.matched_lines, found.lines.len());
        assert_eq!(hit.searched, data.len());
        os::remove_all(&root).unwrap()
    };
}

#[test]
fn a_gitignore_glob_matches_a_prefix_at_any_depth() {
    assert!(walker::glob_at(
        "**/*.log",
        0,
        "x.log",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "**/*.log",
        0,
        "a/x.log",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "**/*.log",
        0,
        "a/b/x.log",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "**/*.log",
        0,
        "a/b/c/x.log",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(!walker::glob_at(
        "**/*.log",
        0,
        "x.log/y",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(!walker::glob_at(
        "**/*.log",
        0,
        "a/b/x.log.keep",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "**/foo",
        0,
        "foo",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "**/foo",
        0,
        "a/foo",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "**/foo",
        0,
        "a/b/foo",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(!walker::glob_at(
        "**/foo",
        0,
        "a/xfoo",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "a/**/b",
        0,
        "a/b",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "a/**/b",
        0,
        "a/x/b",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "a/**/b",
        0,
        "a/x/y/b",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(!walker::glob_at(
        "a/**/b",
        0,
        "a/b/c",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(!walker::glob_at(
        "a/**/b",
        0,
        "ab",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "a/**",
        0,
        "a/b",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(!walker::glob_at(
        "a/**",
        0,
        "a",
        0,
        walker::CaseMode::Sensitive
    ));
    assert!(walker::glob_at(
        "**",
        0,
        "anything/at/all",
        0,
        walker::CaseMode::Sensitive
    ));
}

#[test]
fn an_empty_negation_or_slash_line_in_an_ignore_file_is_skipped() {
    let mut ig = walker::Ignore::empty();
    ig.add("", "!\n/\n!/\n**/*.log\n");
    assert_eq!(ig.mark().1, 1);
    assert!(ig.ignored("a/b/x.log", walker::EntryKind::File));
    assert!(!ig.ignored("a/b/x.txt", walker::EntryKind::File));
}

#[test]
fn bgrep_walk_surfaces_bad_ignore_files_prunes_negated_dirs_and_honors_glob_order() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_wbad").unwrap();
        os::mkdir_all(&path::join(&root, "drop")).unwrap();
        os::mkdir_all(&path::join(&root, "sub/drop")).unwrap();
        // A non-UTF-8 byte makes `drop/.gitignore` unreadable, which is what a *directory* named
        // `.gitignore` used to be: `ripgrep` parity now walks such a directory quietly.
        let mut drop_gi = "*.none\n".as_bytes().to_vec();
        drop_gi.push(0xff);
        sys::Fs::write(&path::join(&root, "drop/.gitignore"), &drop_gi).unwrap();
        sys::write_text(&path::join(&root, "drop/x.txt"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "sub/drop/y.txt"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "a.log"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "keep.log"), "x\n").unwrap();
        sys::write_text(&path::join(&root, "plain.txt"), "x\n").unwrap();
        // !/drop/ prunes root drop/ (so its bad .gitignore is never read, even with
        // `report_non_utf8 = true`) but keeps sub/drop/.
        let mut prune = Options::new();
        prune.globs.push(walker::Glob::parse("!/drop/"));
        let mut pfiles: Vec<String> = Vec::new();
        let pbad: Option<String> = collect_files(
            &root,
            &prune,
            walker::GitIgnorePolicy::ForceRepo,
            &mut pfiles,
        );
        assert!(pbad.is_none());
        assert_eq!(pfiles.len(), 4);
        let mut pwo = walk_opts(
            std::slice::from_ref(&root),
            &prune,
            walker::GitIgnorePolicy::ForceRepo,
        );
        pwo.ignore.report_non_utf8 = true;
        let mut pw = walker::Walk::new(&pwo);
        while pw.next().is_some() {}
        assert!(pw.bad.is_none());
        // Without pruning, default `report_non_utf8 = false` stays quiet (ripgrep parity), while
        // opting in via `report_non_utf8 = true` surfaces `drop/.gitignore` via `w.bad`.
        let mut all: Vec<String> = Vec::new();
        assert!(
            collect_files(
                &root,
                &Options::new(),
                walker::GitIgnorePolicy::ForceRepo,
                &mut all
            )
            .is_none()
        );
        let mut rwo = walk_opts(
            std::slice::from_ref(&root),
            &Options::new(),
            walker::GitIgnorePolicy::ForceRepo,
        );
        rwo.ignore.report_non_utf8 = true;
        let mut rw = walker::Walk::new(&rwo);
        while rw.next().is_some() {}
        assert!(rw.bad.is_some());
        // Last-match-wins glob order: !*.log then keep.log keeps keep.log only.
        let mut order = Options::new();
        order.globs.push(walker::Glob::parse("!*.log"));
        order.globs.push(walker::Glob::parse("keep.log"));
        let mut ofiles: Vec<String> = Vec::new();
        let _obad: Option<String> =
            collect_files(&root, &order, walker::GitIgnorePolicy::Never, &mut ofiles);
        assert!(ofiles.len() == 1 && ofiles[0].ends_with(&t_host_path("/keep.log")));
        // walk.root_stat follows symlinked roots (e.g. /tmp on macOS, or an allocated temp root).
        let st = walker::root_stat(&root).unwrap();
        assert!(matches!(st.kind, sys::FileKind::Dir));
        os::remove_all(&root).unwrap()
    };
}

#[test]
fn parse_argv_supports_g_gpat_glob_and_glob() {
    let o = argv_opts(&[
        "-g".to_string(),
        "*.blood".to_string(),
        "-g!*.tmp".to_string(),
        "--glob".to_string(),
        "src/**".to_string(),
        "--glob=!target/**".to_string(),
        "needle".to_string(),
        "dir".to_string(),
    ])
    .unwrap();
    assert_eq!(o.globs.len(), 4);
    assert!(o.globs[0].pattern == b"*.blood" && !o.globs[0].negated);
    assert!(o.globs[1].pattern == b"*.tmp" && o.globs[1].negated);
    assert!(o.globs[2].pattern == b"src/**" && !o.globs[2].negated);
    assert!(o.globs[3].pattern == b"target/**" && o.globs[3].negated);
    assert_eq!(o.query, "needle");
    assert!(o.roots.len() == 1 && root_is(&o, 0, "dir"));
    assert!(parse_fails(&["-g".to_string()]));
    assert!(parse_fails(&["--glob".to_string()]));
}

#[test]
fn e_and_regexp_collect_multiple_patterns_and_treat_all_positionals_as_paths() {
    let o = argv_opts(&[
        "dir1".to_string(),
        "-e".to_string(),
        "foo".to_string(),
        "-ebar".to_string(),
        "--regexp".to_string(),
        "baz".to_string(),
        "--regexp=qux".to_string(),
        "dir2".to_string(),
    ])
    .unwrap();
    assert_eq!(o.patterns.len(), 4);
    assert!(
        o.patterns[0] == "foo"
            && o.patterns[1] == "bar"
            && o.patterns[2] == "baz"
            && o.patterns[3] == "qux"
    );
    assert!(o.roots.len() == 2 && root_is(&o, 0, "dir1") && root_is(&o, 1, "dir2"));
    let dash = argv_opts(&["-e".to_string(), "-foo".to_string()]).unwrap();
    assert!(dash.patterns.len() == 1 && dash.patterns[0] == "-foo");
    assert!(dash.roots.len() == 1 && root_is(&dash, 0, "."));
    assert!(parse_fails(&["-e".to_string()]));
    assert!(parse_fails(&["--regexp".to_string()]));
    let empty: Vec<String> = Vec::new();
    assert!(parse_fails(&empty));
    // Inline (?i) in one -e pattern must not leak into sibling patterns.
    let scoped = argv_opts(&[
        "-e".to_string(),
        "(?i)foo".to_string(),
        "-e".to_string(),
        "bar".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("FOO\nBAR\nbar\n", &scoped).unwrap(),
        "a.txt:1:FOO\na.txt:3:bar\n"
    );
    // Multi -e with -F treats regex metacharacters literally and handles empty/newline entries.
    let fixed = argv_opts(&[
        "-F".to_string(),
        "-e".to_string(),
        "a+b".to_string(),
        "-e".to_string(),
        "c*d".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("a+b\naab\nc*d\n", &fixed).unwrap(),
        "a.txt:1:a+b\na.txt:3:c*d\n"
    );
    let fixed_word_empty = argv_opts(&[
        "-F".to_string(),
        "-w".to_string(),
        "-e".to_string(),
        String::new(),
        "-e".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("foobar\nfoo bar\n", &fixed_word_empty).unwrap(),
        "a.txt:2:foo bar\n"
    );
    let fixed_nl = argv_opts(&[
        "-F".to_string(),
        "-e".to_string(),
        "a\nb".to_string(),
        "-e".to_string(),
        "ok".to_string(),
    ])
    .unwrap();
    let nl_refused = (|| -> Result<bool, heme_regex::Refused> {
        let _e = Engine::new(&fixed_nl)?;
        Ok(false)
    })()
    .unwrap_or(true);
    assert!(nl_refused);
}

#[test]
fn walk_respects_target_via_gitignore_and_no_ignore_without_hardcoded_skip() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_target").unwrap();
        for d in &[
            ".git".to_string(),
            "target".to_string(),
            "drivers/target".to_string(),
            "src".to_string(),
        ] {
            os::mkdir_all(&path::join(&root, d)).unwrap();
        }
        for f in &[
            "target/hit.txt".to_string(),
            "drivers/target/t.c".to_string(),
            "src/hit.txt".to_string(),
        ] {
            sys::write_text(&path::join(&root, f), "needle\n").unwrap();
        }
        let mut plain: Vec<String> = Vec::new();
        assert!(
            collect_files(
                &root,
                &Options::new(),
                walker::GitIgnorePolicy::RepoOnly,
                &mut plain
            )
            .is_none()
        );
        assert!(
            plain.len() == 3
                && plain[0].ends_with(&t_host_path("/drivers/target/t.c"))
                && plain[1].ends_with(&t_host_path("/src/hit.txt"))
                && plain[2].ends_with(&t_host_path("/target/hit.txt"))
        );
        sys::write_text(&path::join(&root, ".gitignore"), "target/\n").unwrap();
        let mut ig: Vec<String> = Vec::new();
        assert!(
            collect_files(
                &root,
                &Options::new(),
                walker::GitIgnorePolicy::RepoOnly,
                &mut ig
            )
            .is_none()
                && ig.len() == 1
                && ig[0].ends_with(&t_host_path("/src/hit.txt"))
        );
        let mut no_ig_o = Options::new();
        no_ig_o.no_ignore = true;
        let mut no_ig: Vec<String> = Vec::new();
        assert!(
            collect_files(
                &root,
                &no_ig_o,
                walker::GitIgnorePolicy::RepoOnly,
                &mut no_ig
            )
            .is_none()
                && no_ig.len() == 3
        );
        sys::write_text(&path::join(&root, ".gitignore"), "/target/\n").unwrap();
        let mut anc: Vec<String> = Vec::new();
        assert!(
            collect_files(
                &root,
                &Options::new(),
                walker::GitIgnorePolicy::RepoOnly,
                &mut anc
            )
            .is_none()
                && anc.len() == 2
                && anc[0].ends_with(&t_host_path("/drivers/target/t.c"))
                && anc[1].ends_with(&t_host_path("/src/hit.txt"))
        );
        os::remove_all(&root).unwrap()
    };
}

#[test]
fn pairset_3_4_col_triple_filter_handles_adaptive_swap_min_len_3_and_ascii_fold_twin_fast_path() {
    let none: Option<usize> = None;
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
    let pc = AltPlan::build(&crypto, true);
    match pc.pair_set {
        Some(ps) => {
            assert!(!ps.has_fast && ps.has_pair && ps.has_trip && ps.c3 != ps.c2);
        }
        None => {
            unreachable!();
        }
    }
    let mut hay = Vec::with_capacity(4096);
    for _i in 0..240 {
        hay.extend_from_slice("region check status ".as_bytes());
    }
    hay.extend_from_slice("\nhkdf and AESGCM and x25519\n".as_bytes());
    let sc = scan_alternation_plan(
        &hay[..],
        &pc,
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
    assert!(sc.lines.len() == 1 && sc.lines[0].matches.len() == 3);
    let log8: Vec<Vec<u8>> = vec![
        text("ERR"),
        text("WARN"),
        text("FATAL"),
        text("PANIC"),
        text("TIMEOUT"),
        text("REFUSED"),
        text("CORRUPT"),
        text("DENIED"),
    ];
    let pl = AltPlan::build(&log8, true);
    match pl.pair_set {
        Some(ps) => {
            assert!(ps.has_trip && ps.c3 == ps.c2);
        }
        None => {
            unreachable!();
        }
    }
    let mut lhay = Vec::with_capacity(1200);
    for _i in 0..80 {
        lhay.extend_from_slice("info ok pass ".as_bytes());
    }
    lhay.extend_from_slice("\ndenied and err\n".as_bytes());
    assert_eq!(
        count_alternation_plan(
            &lhay[..],
            &pl,
            MatchFlags {
                fold: true,
                word: false,
                spans: false,
                pike_spans: false,
                crlf: false,
                ascii_fold: false,
                anchor_hit: usize::MAX
            },
            none
        ),
        1
    );
    let mut thay = Vec::with_capacity(1024);
    for _i in 0..40 {
        thay.extend_from_slice("plain line no hits\n".as_bytes());
    }
    thay.extend_from_slice("hKdf then hkdf\nſha256 and chacha\n".as_bytes());
    let o_ic = argv_opts(&[
        "-i".to_string(),
        "HalfConn|ChaCha|Poly1305|X25519|Ed25519|Sha256|Hkdf|AesGcm".to_string(),
    ])
    .unwrap();
    let e_ic = Engine::new(&o_ic).unwrap();
    let tsc = scan_block(&thay[..], &o_ic, &e_ic, none, true).unwrap();
    assert!(
        tsc.lines.len() == 2 && tsc.lines[0].matches.len() == 2 && tsc.lines[1].matches.len() == 2
    );
    assert!(tsc.lines[0].matches[0].start == 0 && tsc.lines[0].matches[0].end == 6);
    assert_eq!(count_block(&thay[..], &o_ic, &e_ic, none).unwrap(), 2);
}

#[test]
fn unsorted_walk_options_for_q_yields_exact_same_file_set_as_sorted_walk() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_raw").unwrap();
        sys::Fs::make_dir_all(&format!("{root}/.git")).unwrap();
        sys::Fs::make_dir_all(&format!("{root}/sub")).unwrap();
        sys::Fs::make_dir_all(&format!("{root}/ignored_dir")).unwrap();
        sys::Fs::write(
            &format!("{root}/.gitignore"),
            &text("*.tmp\nignored_dir/\n"),
        )
        .unwrap();
        sys::Fs::write(&format!("{root}/a.txt"), &text("alpha\n")).unwrap();
        sys::Fs::write(&format!("{root}/skip.tmp"), &text("nope\n")).unwrap();
        sys::Fs::write(&format!("{root}/.hidden"), &text("nope\n")).unwrap();
        sys::Fs::write(&format!("{root}/sub/b.txt"), &text("beta\n")).unwrap();
        sys::Fs::write(&format!("{root}/ignored_dir/c.txt"), &text("nope\n")).unwrap();
        let o_sorted =
            argv_opts(&["--sort=path".to_string(), "beta".to_string(), root.clone()]).unwrap();
        let o_quiet = argv_opts(&[
            "--sort=path".to_string(),
            "-q".to_string(),
            "beta".to_string(),
            root.clone(),
        ])
        .unwrap();
        let wo_sorted = walk_opts(
            std::slice::from_ref(&root),
            &o_sorted,
            walker::GitIgnorePolicy::RepoOnly,
        );
        let wo_quiet = walk_opts(
            std::slice::from_ref(&root),
            &o_quiet,
            walker::GitIgnorePolicy::RepoOnly,
        );
        assert!(wo_sorted.sorted && !wo_quiet.sorted);
        let mut ws_sorted = walker::Walk::new(&wo_sorted);
        let mut ws_raw = walker::Walk::new(&wo_quiet);
        let mut a: Vec<String> = Vec::new();
        let mut b: Vec<String> = Vec::new();
        loop {
            match ws_sorted.next() {
                Some(e) => {
                    if entry_allowed(&e, &o_sorted.globs) {
                        a.push(e.rel);
                    }
                }
                None => {
                    break;
                }
            }
        }
        loop {
            match ws_raw.next() {
                Some(e) => {
                    if entry_allowed(&e, &o_quiet.globs) {
                        b.push(e.rel);
                    }
                }
                None => {
                    break;
                }
            }
        }
        sys::Fs::remove_tree(&root).unwrap();
        b.sort();
        assert!(a.len() == b.len() && a.len() == 2);
        for i in 0..a.len() {
            assert_eq!(a[i], b[i]);
        }
    };
}

#[test]
fn p1_5b_newline_pattern_rejection_ignores_hint_with_nl_and_refuses_embedded_newlines() {
    let m = heme_regex::Matcher::compile("foo", heme_regex::CompileOptions::default()).unwrap();
    let bad_hint = text("foo\nbar");
    let data = text("foo\nbar\nfoo\n");
    let flags = MatchFlags {
        fold: false,
        word: false,
        spans: false,
        pike_spans: false,
        crlf: false,
        ascii_fold: false,
        anchor_hit: usize::MAX,
    };
    assert_eq!(
        scan_regex_prefix(&data[..], &m, None, &bad_hint[..], false, flags, None)
            .lines
            .len(),
        0
    );
    assert!(matches!(
        heme_regex::analyze("a\nb").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        heme_regex::analyze("a\\nb").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        heme_regex::analyze("a\\x0ab").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        heme_regex::analyze("a\\x{0a}b").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        heme_regex::analyze("[\\n]").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(
        heme_regex::analyze("[^\\n]+")
            .unwrap()
            .literal_newline_at
            .is_none()
    );
    assert!(
        heme_regex::analyze("a\\\\nb")
            .unwrap()
            .literal_newline_at
            .is_none()
    );
    assert!(
        heme_regex::analyze("\\s+")
            .unwrap()
            .literal_newline_at
            .is_none()
    );
    assert!(
        heme_regex::analyze("(?x)a\nb # comment\nc")
            .unwrap()
            .literal_newline_at
            .is_none()
    );
    let ro1 = argv_opts(&["a\\nb".to_string()]).unwrap();
    let ro2 = argv_opts(&["-F".to_string(), "a\nb".to_string()]).unwrap();
    let ro3 = argv_opts(&["a\nb".to_string()]).unwrap();
    let ro4 = argv_opts(&["[\\n]".to_string()]).unwrap();
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&ro1)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&ro2)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&ro3)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&ro4)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    assert_eq!(
        whole_out(
            "a\\nb\n",
            &argv_opts(&["-F".to_string(), "a\\nb".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:a\\nb\n"
    );
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&["-o".to_string(), "[^\\n]+".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:abc\n"
    );
}

#[test]
fn missing_path_records_had_error_true_on_both_seq_and_par_search_dir_paths() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let opts = argv_opts(&["--no-messages".to_string(), "foo".to_string()]).unwrap();
        let e = Engine::new(&opts).unwrap();
        let mut totals = Totals {
            searches: 0,
            matched_files: 0,
            bytes: 0,
            lines: 0,
            matches: 0,
            ..Totals::default()
        };
        let mut st_seq = RunResult {
            matched: false,
            had_error: false,
            quiet: false,
        };
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let hit = search_one_seq(
            "/no/such/hgrep_test_file_1".as_bytes(),
            &opts,
            &e,
            false,
            PathOrigin::Explicit,
            &mut totals,
            &mut st_seq,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!hit && st_seq.had_error);
        let dir_out = par_search_dir(
            "/no/such/hgrep_test_dir_2".as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &opts,
            &e,
            false,
            4,
            SinkMode::Buffer,
            &mut totals,
            &mut sink,
            &mut ctx,
        )
        .unwrap();
        assert!(!dir_out.matched && dir_out.had_error);
    };
}

#[test]
fn walk_opts_wires_walk_resolve_global_ignore_via_home_and_xdg_config_home_and_skips_on_no_ignore()
{
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_global_ig").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let repo = path::join(&root, "repo");
        let home = path::join(&root, "home");
        let xdg = path::join(&root, "xdg");
        sys::Fs::make_dir_all(&format!("{repo}/.git")).unwrap();
        sys::Fs::make_dir_all(&format!("{home}/.config/git")).unwrap();
        sys::Fs::make_dir_all(&format!("{xdg}/git")).unwrap();
        sys::Fs::write(&format!("{repo}/keep.txt"), &text("hit\n")).unwrap();
        sys::Fs::write(&format!("{repo}/home.swp"), &text("hit\n")).unwrap();
        sys::Fs::write(&format!("{repo}/xdg.bak"), &text("hit\n")).unwrap();
        sys::Fs::write(&format!("{repo}/cfg.tmp"), &text("hit\n")).unwrap();
        sys::Fs::write(&format!("{home}/.config/git/ignore"), &text("*.swp\n")).unwrap();
        sys::Fs::write(&format!("{xdg}/git/ignore"), &text("*.bak\n")).unwrap();
        sys::Fs::write(&format!("{home}/.custom_ignore"), &text("*.tmp\n")).unwrap();
        {
            let _layers = layers(&["Env.Test"]);
            // 1. HOME fallback (~/.config/git/ignore) + -q unsorted path both honour global ignore.
            sys::EnvTest::set("HOME", &home);
            let mut f_home: Vec<String> = Vec::new();
            assert!(
                collect_files(
                    &repo,
                    &Options::new(),
                    walker::GitIgnorePolicy::RepoOnly,
                    &mut f_home
                )
                .is_none()
            );
            assert!(
                f_home.len() == 3
                    && !f_home[0].ends_with(".swp")
                    && !f_home[1].ends_with(".swp")
                    && !f_home[2].ends_with(".swp")
            );
            let mut f_q: Vec<String> = Vec::new();
            assert!(
                collect_files(
                    &repo,
                    &argv_opts(&["-q".to_string(), "hit".to_string(), repo.clone()]).unwrap(),
                    walker::GitIgnorePolicy::RepoOnly,
                    &mut f_q
                )
                .is_none()
            );
            assert_eq!(f_q.len(), 3);
            // 2. XDG_CONFIG_HOME/git/ignore overrides HOME fallback.
            sys::EnvTest::set("XDG_CONFIG_HOME", &xdg);
            let mut f_xdg: Vec<String> = Vec::new();
            assert!(
                collect_files(
                    &repo,
                    &Options::new(),
                    walker::GitIgnorePolicy::RepoOnly,
                    &mut f_xdg
                )
                .is_none()
            );
            assert!(
                f_xdg.len() == 3
                    && !f_xdg[0].ends_with(".bak")
                    && !f_xdg[1].ends_with(".bak")
                    && !f_xdg[2].ends_with(".bak")
            );
            // 3. ~/.gitconfig [core] excludesFile overrides XDG_CONFIG_HOME; --no-ignore skips all.
            sys::Fs::write(
                &format!("{home}/.gitconfig"),
                &text("[core]\n\texcludesFile = ~/.custom_ignore\n"),
            )
            .unwrap();
            let mut f_cfg: Vec<String> = Vec::new();
            assert!(
                collect_files(
                    &repo,
                    &Options::new(),
                    walker::GitIgnorePolicy::RepoOnly,
                    &mut f_cfg
                )
                .is_none()
            );
            assert!(
                f_cfg.len() == 3
                    && !f_cfg[0].ends_with(".tmp")
                    && !f_cfg[1].ends_with(".tmp")
                    && !f_cfg[2].ends_with(".tmp")
            );
            let no_ig =
                argv_opts(&["--no-ignore".to_string(), "hit".to_string(), repo.clone()]).unwrap();
            let wo_no = walk_opts(
                std::slice::from_ref(&repo),
                &no_ig,
                walker::GitIgnorePolicy::RepoOnly,
            );
            assert!(wo_no.global_ignore.is_none());
            let mut f_all: Vec<String> = Vec::new();
            assert!(
                collect_files(&repo, &no_ig, walker::GitIgnorePolicy::RepoOnly, &mut f_all)
                    .is_none()
            );
            assert_eq!(f_all.len(), 4);
        }
    };
}

#[test]
fn engine_literals_single_needle_arm_honours_plan_fold_even_when_opts_ignore_case_is_false() {
    let plan = AltPlan::build(&[text("Foo")], true);
    let e = Engine::Literals {
        plan,
        fold_needles: Vec::new(),
        has_empty: true,
        probe: None,
        has_nl: false,
        sk_teddy: None,
    };
    let mut o = Options::new();
    o.ignore_case = false;
    o.word = true;
    let d = text("foo\nbar\n");
    assert_eq!(
        scan_block(&d[..], &o, &e, None, false).unwrap().lines.len(),
        1
    );
    assert_eq!(count_block(&d[..], &o, &e, None).unwrap(), 1);
}

#[test]
fn heading_emits_path_header_with_blank_line_between_files_and_within_files() {
    let opts = argv_opts(&[
        "--heading".to_string(),
        "-n".to_string(),
        "-C1".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    let e = Engine::new(&opts).unwrap();
    let shape = file_shape(&opts);
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let d1 = text("foo\n");
    let d2 = text("1\nfoo\n3\n4\n5\n6\nfoo\n8\n");
    ctx.begin_file();
    let _ = search_slice(
        "h.txt".as_bytes(),
        &opts,
        &e,
        false,
        &d1[..],
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &make_paint("h.txt".as_bytes(), &opts, false, shape),
        shape,
    )
    .unwrap();
    ctx.begin_file();
    let _ = search_slice(
        "g.txt".as_bytes(),
        &opts,
        &e,
        false,
        &d2[..],
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &make_paint("g.txt".as_bytes(), &opts, false, shape),
        shape,
    )
    .unwrap();
    assert_eq!(
        to_str(&sink).unwrap(),
        "h.txt\n1:foo\n\ng.txt\n1-1\n2:foo\n3-3\n--\n6-6\n7:foo\n8-8\n"
    );
    // Plain heading mode (no context): blank line separates files.
    let p_opts =
        argv_opts(&["--heading".to_string(), "-n".to_string(), "foo".to_string()]).unwrap();
    let p_shape = file_shape(&p_opts);
    let mut p_sink = Vec::new();
    let mut p_ctx = Ctx::new(0, 0);
    let _ = search_slice(
        "h.txt".as_bytes(),
        &p_opts,
        &e,
        false,
        &d1[..],
        BinaryCheck::Checked,
        &mut p_sink,
        &mut p_ctx,
        &make_paint("h.txt".as_bytes(), &p_opts, false, p_shape),
        p_shape,
    )
    .unwrap();
    let _ = search_slice(
        "g.txt".as_bytes(),
        &p_opts,
        &e,
        false,
        &d2[..],
        BinaryCheck::Checked,
        &mut p_sink,
        &mut p_ctx,
        &make_paint("g.txt".as_bytes(), &p_opts, false, p_shape),
        p_shape,
    )
    .unwrap();
    assert_eq!(
        to_str(&p_sink).unwrap(),
        "h.txt\n1:foo\n\ng.txt\n2:foo\n7:foo\n"
    );
}

#[test]
fn x_u_uu_uuu_0_count_matches_files_without_match_column_b_and_m() {
    // -x / --line-regexp
    assert_eq!(
        whole_out(
            "foo\nfoobar\nbar\n",
            &argv_opts(&["-x".to_string(), "foo|bar".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\na.txt:3:bar\n"
    );
    assert_eq!(
        whole_out(
            "a.b\naxb\n",
            &argv_opts(&["-F".to_string(), "-x".to_string(), "a.b".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:a.b\n"
    );
    assert_eq!(
        whole_out(
            "a\n\nb\n",
            &argv_opts(&["-x".to_string(), String::new()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:\n"
    );
    // -u / -uu / -uuu
    let u1 = argv_opts(&["-u".to_string(), "p".to_string()]).unwrap();
    assert!(u1.no_ignore && !u1.hidden && !u1.text && !u1.binary);
    let u2 = argv_opts(&["-uu".to_string(), "p".to_string()]).unwrap();
    assert!(u2.no_ignore && u2.hidden && !u2.text && !u2.binary);
    let u3 = argv_opts(&["-uuu".to_string(), "p".to_string()]).unwrap();
    assert!(u3.no_ignore && u3.hidden && u3.binary && !u3.text);
    // -0 / --null
    let n_list = whole_out(
        "foo\n",
        &argv_opts(&["-0".to_string(), "-l".to_string(), "foo".to_string()]).unwrap(),
    )
    .unwrap();
    assert!(n_list.len() == 6 && n_list.as_bytes()[5] == 0);
    let n_line = whole_out(
        "foo\n",
        &argv_opts(&["-0".to_string(), "-N".to_string(), "foo".to_string()]).unwrap(),
    )
    .unwrap();
    assert!(n_line.as_bytes()[5] == 0 && &n_line[6..] == "foo\n");
    // --count-matches
    assert_eq!(
        whole_out(
            "foo foo\nbar\nfoo foo foo\n",
            &argv_opts(&[
                "--count-matches".to_string(),
                "-I".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "5\n"
    );
    assert_eq!(
        whole_out(
            "foo foo\nbar\nfoo foo foo\n",
            &argv_opts(&[
                "--count-matches".to_string(),
                "-I".to_string(),
                "-m1".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    assert_eq!(
        whole_out(
            "foo foo\nbar\nfoo foo foo\n",
            &argv_opts(&[
                "--count-matches".to_string(),
                "-I".to_string(),
                "-v".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1\n"
    );
    // --files-without-match
    assert_eq!(
        whole_out(
            "alpha\n",
            &argv_opts(&["--files-without-match".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt\n"
    );
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&["--files-without-match".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        ""
    );
    // --column and -b
    assert_eq!(
        whole_out(
            "alpha\nfoo bar foo\nbaz\n",
            &argv_opts(&[
                "-I".to_string(),
                "--column".to_string(),
                "-b".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2:1:6:foo bar foo\n"
    );
    assert_eq!(
        whole_out(
            "alpha\nfoo bar foo\nbaz\n",
            &argv_opts(&[
                "-I".to_string(),
                "--column".to_string(),
                "-b".to_string(),
                "-o".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2:1:6:foo\n2:9:14:foo\n"
    );
    assert_eq!(
        whole_out(
            "alpha\nfoo bar foo\nbaz\n",
            &argv_opts(&[
                "-I".to_string(),
                "--column".to_string(),
                "-A1".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2:1:foo bar foo\n3-baz\n"
    );
    assert_eq!(
        whole_out(
            "alpha\nfoo\n",
            &argv_opts(&[
                "-I".to_string(),
                "--column".to_string(),
                "-v".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:alpha\n"
    );
    // -M / --max-columns
    assert_eq!(
        whole_out(
            "123456789\nfoo12345\n123456789\n",
            &argv_opts(&[
                "-I".to_string(),
                "-M5".to_string(),
                "-C1".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1-[Omitted long context line]\n2:[Omitted long matching line]\n3-[Omitted long context line]\n"
    );
    assert_eq!(
        whole_out(
            "123456789foo\n",
            &argv_opts(&["-I".to_string(), "-M0".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "1:123456789foo\n"
    );
}

#[test]
fn sort_path_sortr_path_and_sort_none_cli_flags_parse_default_sortmode_none_and_reject_invalid_modes()
 {
    assert_eq!(
        argv_opts(&["needle".to_string()]).unwrap().sort_mode,
        SortMode::None
    );
    assert!(!argv_opts(&["needle".to_string()]).unwrap().is_sorted());
    assert_eq!(
        argv_opts(&[
            "--sort".to_string(),
            "path".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .sort_mode,
        SortMode::Path
    );
    assert!(
        argv_opts(&["--sort=path".to_string(), "needle".to_string()])
            .unwrap()
            .is_sorted()
    );
    assert_eq!(
        argv_opts(&[
            "--sortr".to_string(),
            "path".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .sort_mode,
        SortMode::PathRev
    );
    assert!(
        argv_opts(&["--sortr=path".to_string(), "needle".to_string()])
            .unwrap()
            .is_sorted()
    );
    assert_eq!(
        argv_opts(&[
            "--sort".to_string(),
            "none".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .sort_mode,
        SortMode::None
    );
    assert_eq!(
        argv_opts(&["--sort=none".to_string(), "needle".to_string()])
            .unwrap()
            .sort_mode,
        SortMode::None
    );
    assert_eq!(
        argv_opts(&["--sortr=none".to_string(), "needle".to_string()])
            .unwrap()
            .sort_mode,
        SortMode::None
    );
    assert_eq!(
        argv_opts(&[
            "--sort=none".to_string(),
            "--sort=path".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .sort_mode,
        SortMode::Path
    );
    assert_eq!(
        argv_opts(&[
            "--sort=path".to_string(),
            "--sortr=path".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .sort_mode,
        SortMode::PathRev
    );
    assert_eq!(
        argv_opts(&[
            "--sortr=path".to_string(),
            "--sort=none".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .sort_mode,
        SortMode::None
    );
    assert!(parse_fails(&["--sort".to_string()]));
    assert!(parse_fails(&["--sortr".to_string()]));
    assert!(parse_fails(&["--sort=".to_string(), "needle".to_string()]));
    assert!(parse_fails(&[
        "--sort=size".to_string(),
        "needle".to_string()
    ]));
    assert!(parse_fails(&[
        "--sortr=size".to_string(),
        "needle".to_string()
    ]));
    assert_eq!(
        argv_opts(&[
            "--sort".to_string(),
            "modified".to_string(),
            "needle".to_string()
        ])
        .unwrap()
        .sort_mode,
        SortMode::Modified
    );
}

#[test]
fn par_search_dir_multi_level_walk_honors_gitignore_ignore_rgignore_nested_git_hidden_glob_and_symlinks()
 {
    {
        let _layers = layers(&["EmptyEnv", "FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_ig").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, ".git/info")).unwrap();
        sys::Fs::write(
            &path::join(&root, ".git/info/exclude"),
            "excl.txt\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&root, ".gitignore"),
            "*.gen.txt\nignored_dir/\nparent_only.txt\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&root, ".ignore"),
            "!keep.gen.txt\ndrop_by_ignore.txt\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&root, ".rgignore"),
            "!rescue_by_rgignore.gen.txt\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(&path::join(&root, "excl.txt"), "TARGET excl\n".as_bytes()).unwrap();
        sys::Fs::write(
            &path::join(&root, "skip.gen.txt"),
            "TARGET skip_gen\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&root, "keep.gen.txt"),
            "TARGET keep_gen\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&root, "drop_by_ignore.txt"),
            "TARGET drop_ig\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&root, "rescue_by_rgignore.gen.txt"),
            "TARGET rescue_rg\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&root, ".hidden.txt"),
            "TARGET hidden_root\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::make_dir_all(&path::join(&root, "ignored_dir")).unwrap();
        sys::Fs::write(
            &path::join(&root, "ignored_dir/inside.txt"),
            "TARGET ignored_dir\n".as_bytes(),
        )
        .unwrap();
        // Nested git repo hides parent's .gitignore ("parent_only.txt" is NOT ignored inside subrepo/)
        let subrepo = path::join(&root, "subrepo");
        sys::Fs::make_dir_all(&path::join(&subrepo, ".git")).unwrap();
        sys::Fs::write(
            &path::join(&subrepo, "parent_only.txt"),
            "TARGET nested_repo_visible\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&subrepo, ".gitignore"),
            "local_sub.txt\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&subrepo, "local_sub.txt"),
            "TARGET local_sub_ignored\n".as_bytes(),
        )
        .unwrap();
        // Symlinked directory and symlinked file inside walked tree are not traversed
        let outside = os::temp_dir("/tmp", "b2_hgrep_sym").unwrap();
        let _later = Defer(|| {
            let _ok = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&outside)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        sys::Fs::write(
            &path::join(&outside, "sym.txt"),
            "TARGET outside_sym\n".as_bytes(),
        )
        .unwrap();
        t_make_dir_link(&outside, &t_host_join(&root, "link_dir")).unwrap();
        let _ = t_try_make_file_link(
            &t_host_join(&outside, "sym.txt"),
            &t_host_join(&root, "link_file.txt"),
        )
        .unwrap();
        assert!(par_parity_ok(&root, &["TARGET".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["--hidden".to_string(), "TARGET".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["--no-ignore".to_string(), "TARGET".to_string()]).unwrap());
        assert!(par_parity_ok(&root, &["-uu".to_string(), "TARGET".to_string()]).unwrap());
        assert!(
            par_parity_ok(
                &root,
                &[
                    "-g".to_string(),
                    "*.gen.txt".to_string(),
                    "TARGET".to_string()
                ]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &[
                    "-g".to_string(),
                    "!**/subrepo/**".to_string(),
                    "TARGET".to_string()
                ]
            )
            .unwrap()
        );
    };
}

#[test]
fn par_search_dir_reorder_gate_bounds_memory_under_16_kib_flood_cap_while_keeping_exact_j1_order_and_sort_none_totals()
 {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_flood").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        for d in 0..5 {
            let dir = path::join(&root, &format!("dir_0{d}"));
            sys::Fs::make_dir_all(&dir).unwrap();
            for f in 0..8 {
                let p = path::join(&dir, &format!("file_0{f}.txt"));
                let mut body = Vec::with_capacity(2560);
                for ln in 0..32 {
                    let row = format!("FLOOD_TOKEN d={d} f={f} line={ln} payload=0123456789abcdef0123456789abcdef\n").as_bytes().to_vec();
                    body.extend_from_slice(&row[..]);
                }
                sys::Fs::write(&p, &body).unwrap();
            }
        }
        let opts_sorted = argv_opts(&[
            "--sort=path".to_string(),
            "-H".to_string(),
            "-n".to_string(),
            "FLOOD_TOKEN".to_string(),
        ])
        .unwrap();
        let (_, _, t_seq, out_seq) = run_seq_dir(&root, &opts_sorted, false).unwrap();
        assert!(out_seq.len() > 81920);
        let e = Engine::new(&opts_sorted).unwrap();
        let tight_caps = ReorderCaps {
            soft_cap: 12288,
            hard_cap: 16384,
            flush_bytes: 4096,
        };
        let mut t_par = Totals {
            searches: 0,
            matched_files: 0,
            bytes: 0,
            lines: 0,
            matches: 0,
            ..Totals::default()
        };
        let mut sink_par = Vec::new();
        let mut ctx_par = Ctx::new(0, 0);
        let res_par = par_search_dir_with_caps(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &opts_sorted,
            &e,
            false,
            8,
            tight_caps,
            SinkMode::Buffer,
            &mut t_par,
            &mut sink_par,
            &mut ctx_par,
        )
        .unwrap();
        assert!(res_par.matched && !res_par.had_error);
        assert!(totals_eq(t_par, t_seq));
        assert_eq!(to_str(&sink_par).unwrap(), out_seq);
        // Single 8-file batch is ~20 KiB, so soft admission prevents unbounded accumulation across all 5 dirs (~100 KiB).
        assert!(res_par.peak_buffered_bytes < out_seq.len());
        // --sort=none produces identical totals and byte length without reorder buffering
        let opts_unsorted = argv_opts(&[
            "--sort=none".to_string(),
            "-H".to_string(),
            "-n".to_string(),
            "FLOOD_TOKEN".to_string(),
        ])
        .unwrap();
        let mut t_unsorted = Totals {
            searches: 0,
            matched_files: 0,
            bytes: 0,
            lines: 0,
            matches: 0,
            ..Totals::default()
        };
        let mut sink_unsorted = Vec::new();
        let mut ctx_unsorted = Ctx::new(0, 0);
        let res_unsorted = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &opts_unsorted,
            &Engine::new(&opts_unsorted).unwrap(),
            false,
            8,
            SinkMode::Buffer,
            &mut t_unsorted,
            &mut sink_unsorted,
            &mut ctx_unsorted,
        )
        .unwrap();
        assert!(res_unsorted.matched && !res_unsorted.had_error);
        assert!(totals_eq(t_unsorted, t_seq));
        assert_eq!(sink_unsorted.len(), out_seq.len());
        assert_eq!(res_unsorted.peak_buffered_bytes, 0);
    };
}

#[test]
fn par_search_dir_traverses_30_level_deep_directory_tree_within_14_permit_fd_budget_without_leaking_descriptors()
 {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_deep30").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let mut cur = root.clone();
        for lvl in 0..30 {
            cur = path::join(&cur, &format!("lvl_{lvl}"));
            sys::Fs::make_dir_all(&cur).unwrap();
            if lvl % 5 == 0 || lvl == 29 {
                sys::Fs::write(
                    &path::join(&cur, &format!("hit_{lvl}.txt")),
                    format!("DEEP_NEEDLE level={lvl}\n").as_bytes(),
                )
                .unwrap();
            }
        }
        let probe_path = if os::target_os() == 2 {
            t_host_join(&cur, "hit_29.txt")
        } else {
            os::NULL_DEVICE.to_string()
        };
        let probe_fd_before = os::open(&probe_path.clone(), os::O_RDONLY, 0).unwrap();
        let probe_before = probe_fd_before.borrow().raw_fd();
        os::close_quiet(probe_fd_before);
        let opts = argv_opts(&[
            "-H".to_string(),
            "-n".to_string(),
            "DEEP_NEEDLE".to_string(),
        ])
        .unwrap();
        let (m1, e1, t1, o1) = run_seq_dir(&root, &opts, false).unwrap();
        let (m16, e16, t16, o16) = run_par_dir(&root, &opts, false, 16).unwrap();
        let probe_fd_after = os::open(&probe_path, os::O_RDONLY, 0).unwrap();
        let probe_after = probe_fd_after.borrow().raw_fd();
        os::close_quiet(probe_fd_after);
        assert!(m1 && !e1 && t1.matched_files == 7);
        assert!(m16 == m1 && e16 == e1 && totals_eq(t16, t1) && o16 == o1);
        assert!(if os::target_os() == 2 {
            probe_after >= 0 && probe_after < probe_before + 64
        } else {
            probe_after == probe_before
        });
    };
}

#[test]
fn bgrep_overhaul_p0_p1_sort_none_walk_errors_flush_bytes_0_clamp_1_subdir_j8_hidden_git_nested_worktree_git_global_ignore_260_deep_path_max_tree_8_80_way_slim_teddy_and_2_mib_pread()
 {
    // 1. 8-way SlimTeddy, 64-way FatTeddy (via shared `pkg/regex` `Teddy`), and 80-way fallback +
    //    shared-prefix leftmost-first verification.
    let hay80 = text("noise line\npub structure and static ReceiptBank\n");
    let plan8 = AltPlan::build(
        &[
            text("alpha0"),
            text("bravo1"),
            text("charlie2"),
            text("delta3"),
            text("struct"),
            text("structure"),
            text("static"),
            text("ReceiptBank"),
        ],
        false,
    );
    match &plan8.teddy {
        Some(td) => {
            assert!(!td.is_fat() && td.len() == 8);
        }
        None => {
            unreachable!();
        }
    }
    let sc8 = scan_alternation_plan(
        &hay80[..],
        &plan8,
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
    assert!(sc8.lines.len() == 1 && sc8.lines[0].matches.len() == 3);
    assert_eq!(
        sc8.lines[0].matches[0].end - sc8.lines[0].matches[0].start,
        6
    );
    let mut needles64 = Vec::with_capacity(64);
    for k in 0..60 {
        needles64.push(text(&format!("zz_unused_kw_{k}_end")));
    }
    needles64.push(text("struct"));
    needles64.push(text("structure"));
    needles64.push(text("static"));
    needles64.push(text("ReceiptBank"));
    let plan64 = AltPlan::build(&needles64, false);
    match &plan64.teddy {
        Some(td) => {
            assert!(td.is_fat() && td.len() == 64);
        }
        None => {
            unreachable!();
        }
    }
    let sc64 = scan_alternation_plan(
        &hay80[..],
        &plan64,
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
    assert!(sc64.lines.len() == 1 && sc64.lines[0].matches.len() == 3);
    assert_eq!(
        sc64.lines[0].matches[0].end - sc64.lines[0].matches[0].start,
        6
    );
    let mut needles80 = Vec::with_capacity(80);
    for k in 0..76 {
        needles80.push(text(&format!("zz_unused_kw_{k}_end")));
    }
    needles80.push(text("struct"));
    needles80.push(text("structure"));
    needles80.push(text("static"));
    needles80.push(text("ReceiptBank"));
    let plan80 = AltPlan::build(&needles80, false);
    assert!(plan80.wide.is_some());
    assert!(plan80.teddy.is_none());
    assert!(plan80.set_range.is_none());
    assert!(plan80.range0.is_none());
    let mut alt80 = String::new();
    for i in 0..needles80.len() {
        if i > 0 {
            alt80.push('|');
        }
        alt80.push_str(&to_str(&needles80[i][..]).unwrap());
    }
    assert!(wants_par_argv(&[alt80.clone()]).unwrap());
    assert!(!wants_par_argv(&["-U".to_string(), alt80]).unwrap());
    // Non-UTF-8 needle forces build_wide to return .None, so narrow-plan fallback tables still build.
    needles80.push(vec![
        b'z', b'z', b'_', b'u', b'n', b'u', b's', b'e', b'd', 0xff,
    ]);
    let raw_plan81 = AltPlan::build(&needles80, false);
    assert!(raw_plan81.wide.is_none());
    assert!(raw_plan81.teddy.is_none());
    assert!(raw_plan81.set_range.is_some());
    let sc80 = scan_alternation_plan(
        &hay80[..],
        &plan80,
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
    assert!(sc80.lines.len() == 1 && sc80.lines[0].matches.len() == 3);
    // Earlier branch ("struct", len 6) wins over later shared-prefix "structure" (len 9) — leftmost-first!
    assert_eq!(
        sc80.lines[0].matches[0].end - sc80.lines[0].matches[0].start,
        6
    );
    // 2. -i regex hint with 's'/'k' on UTF-8 text containing em-dash (no fold twin) uses AltPlan fast path.
    let sk_opts = argv_opts(&["-i".to_string(), "(status|kind)[0-9]+".to_string()]).unwrap();
    assert_eq!(
        whole_out("note — header\nSTATUS404 and Kind7\n", &sk_opts).unwrap(),
        "a.txt:2:STATUS404 and Kind7\n"
    );
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        // 3. --sort=none emits walk_errors (malformed .gitignore) and sets had_error = true;
        //    ReorderCaps { flush_bytes: 0 } clamps cleanly without stalling.
        let err_root = os::temp_dir("/tmp", "b2_hgrep_p01").unwrap();
        let _later = Defer(|| {
            let _ok = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&err_root)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        sys::Fs::make_dir_all(&path::join(&err_root, ".git")).unwrap();
        sys::Fs::make_dir_all(&path::join(&err_root, "only_sub")).unwrap();
        // A file that cannot be read is a real per-file walk error under `--sort=none` (also
        // exercises a 1-subdir root at -j8!). A *directory* named .gitignore is walked quietly.
        let locked = t_host_join(&err_root, "only_sub/locked.txt");
        sys::Fs::write(&locked, &text("LOCKED_HIT\n")).unwrap();
        sys::Fs::write(
            &t_host_join(&err_root, "only_sub/.ignore"),
            &text("*.skip\n"),
        )
        .unwrap();
        sys::Fs::write(
            &t_host_join(&err_root, "only_sub/hit.txt"),
            &text("ONE_SUB_HIT\n"),
        )
        .unwrap();
        sys::Fs::write(
            &t_host_join(&err_root, "only_sub/drop.skip"),
            &text("ONE_SUB_HIT\n"),
        )
        .unwrap();
        let o_unsorted = argv_opts(&[
            "--sort=none".to_string(),
            "--no-messages".to_string(),
            "ONE_SUB_HIT".to_string(),
        ])
        .unwrap();
        let mut t_u = Totals {
            searches: 0,
            matched_files: 0,
            bytes: 0,
            lines: 0,
            matches: 0,
            ..Totals::default()
        };
        let mut s_u = Vec::new();
        let mut c_u = Ctx::new(0, 0);
        let out_u = if os::target_os() == 2 {
            t_win_deny_read(&locked).unwrap();
            let _later = Defer(|| {
                t_win_restore_read(&locked);
            });
            par_search_dir_with_caps(
                err_root.as_bytes(),
                RootPrefix::Keep,
                None,
                &[],
                &o_unsorted,
                &Engine::new(&o_unsorted).unwrap(),
                false,
                8,
                ReorderCaps {
                    soft_cap: 0,
                    hard_cap: 0,
                    flush_bytes: 0,
                },
                SinkMode::Buffer,
                &mut t_u,
                &mut s_u,
                &mut c_u,
            )
            .unwrap()
        } else {
            let lfd = os::open(&locked, os::O_RDONLY, 0).unwrap();
            let raw_lfd = lfd.borrow().raw_fd();

            os::fchmod(raw_lfd, 0).unwrap();
            let _later = Defer(|| {
                let _ = os::fchmod(raw_lfd, 420);
            });
            par_search_dir_with_caps(
                err_root.as_bytes(),
                RootPrefix::Keep,
                None,
                &[],
                &o_unsorted,
                &Engine::new(&o_unsorted).unwrap(),
                false,
                8,
                ReorderCaps {
                    soft_cap: 0,
                    hard_cap: 0,
                    flush_bytes: 0,
                },
                SinkMode::Buffer,
                &mut t_u,
                &mut s_u,
                &mut c_u,
            )
            .unwrap()
        };
        assert!(out_u.matched && out_u.had_error && t_u.matched_files == 1);
        // 4. --hidden / -uu enters .git/ unless excluded via -g '!.git/**' (matching rg 15.2.0).
        sys::Fs::write(
            &t_host_join(&err_root, ".git/HEAD_TOKEN"),
            &text("GIT_INTERNAL_HIT\n"),
        )
        .unwrap();
        let o_def = argv_opts(&["GIT_INTERNAL_HIT".to_string()]).unwrap();
        let (m_def, _, _, _) = run_par_dir(&err_root, &o_def, false, 4).unwrap();
        assert!(!m_def);
        assert!(
            par_parity_ok(
                &err_root,
                &["--hidden".to_string(), "GIT_INTERNAL_HIT".to_string()]
            )
            .unwrap()
        );
        let (m_hid, _, _, txt_hid) = run_par_dir(
            &err_root,
            &argv_opts(&["--hidden".to_string(), "GIT_INTERNAL_HIT".to_string()]).unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(m_hid && txt_hid.contains(&t_host_path(".git/HEAD_TOKEN")));
        let o_excl_git = argv_opts(&[
            "--hidden".to_string(),
            "-g".to_string(),
            "!**/.git/**".to_string(),
            "GIT_INTERNAL_HIT".to_string(),
        ])
        .unwrap();
        let w_ex = walk_excludes(&o_excl_git.globs);
        let mut t_eg = Totals {
            searches: 0,
            matched_files: 0,
            bytes: 0,
            lines: 0,
            matches: 0,
            ..Totals::default()
        };
        let mut s_eg = Vec::new();
        let mut c_eg = Ctx::new(0, 0);
        let out_eg = par_search_dir(
            err_root.as_bytes(),
            RootPrefix::Keep,
            None,
            &w_ex[..],
            &o_excl_git,
            &Engine::new(&o_excl_git).unwrap(),
            false,
            4,
            SinkMode::Buffer,
            &mut t_eg,
            &mut s_eg,
            &mut c_eg,
        )
        .unwrap();
        assert!(!out_eg.matched);
        // 5. Non-repo parent with nested worktree (.git FileKind.File + commondir info/exclude) & global gitignore.
        let ws_root = os::temp_dir("/tmp", "b2_hgrep_wt").unwrap();
        let _later = Defer(|| {
            let _ok = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&ws_root)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        let glob_ig = path::join(&ws_root, "global_ig");
        sys::Fs::write(&glob_ig, &text("*.glob_ignored\n")).unwrap();
        let common_git = path::join(&ws_root, "real_git");
        let wt_git = path::join(&common_git, "worktrees/sub");
        sys::Fs::make_dir_all(&path::join(&common_git, "info")).unwrap();
        sys::Fs::make_dir_all(&wt_git).unwrap();
        sys::Fs::write(
            &path::join(&common_git, "info/exclude"),
            &text("commondir_excl.txt\n"),
        )
        .unwrap();
        sys::Fs::write(&path::join(&wt_git, "commondir"), &text("../..\n")).unwrap();
        let nested_wt = path::join(&ws_root, "workspace/nested_wt");
        sys::Fs::make_dir_all(&nested_wt).unwrap();
        sys::Fs::write(
            &path::join(&nested_wt, ".git"),
            &text(&format!("gitdir: {wt_git}\n")),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&nested_wt, "commondir_excl.txt"),
            &text("WT_NEEDLE\n"),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&nested_wt, "skip.glob_ignored"),
            &text("WT_NEEDLE\n"),
        )
        .unwrap();
        sys::Fs::write(&path::join(&nested_wt, "keep.txt"), &text("WT_NEEDLE\n")).unwrap();
        // Outside nested_wt (not in any git repo), global gitignore must NOT ignore top.glob_ignored!
        sys::Fs::write(
            &path::join(&ws_root, "workspace/top.glob_ignored"),
            &text("WT_NEEDLE\n"),
        )
        .unwrap();
        let o_wt = argv_opts(&["WT_NEEDLE".to_string()]).unwrap();
        let mut t_wt = Totals {
            searches: 0,
            matched_files: 0,
            bytes: 0,
            lines: 0,
            matches: 0,
            ..Totals::default()
        };
        let mut s_wt = Vec::new();
        let mut c_wt = Ctx::new(0, 0);
        let out_wt = par_search_dir(
            path::join(&ws_root, "workspace").as_bytes(),
            RootPrefix::Keep,
            Some(&glob_ig.into_bytes()),
            &[],
            &o_wt,
            &Engine::new(&o_wt).unwrap(),
            false,
            4,
            SinkMode::Buffer,
            &mut t_wt,
            &mut s_wt,
            &mut c_wt,
        )
        .unwrap();
        assert!(out_wt.matched && !out_wt.had_error && t_wt.matched_files == 2);
        let txt_wt = to_str(&s_wt).unwrap();
        assert!(txt_wt.contains("keep.txt") && txt_wt.contains("top.glob_ignored"));
        assert!(!txt_wt.contains("commondir_excl.txt") && !txt_wt.contains("skip.glob_ignored"));
        // 6. Explicit binary file with match in first 64 KiB, late NUL at ~70 KiB, and no matches
        //    after NUL must still emit `binary file matches (found "\0" byte around offset ...)`!
        let p03_path = path::join(&ws_root, "late_nul_explicit.bin");
        let mut p03_buf = Vec::with_capacity(80000);
        p03_buf.append(&mut text("EARLY_HIT_ONLY\n"));
        let pad64 = text("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n");
        while p03_buf.len() < 70000 {
            p03_buf.extend_from_slice(&pad64[..]);
        }
        let p03_nul = p03_buf.len();
        p03_buf.push(0);
        p03_buf.append(&mut text("no_more_hits_in_tail\n"));
        sys::Fs::write(&p03_path, &p03_buf).unwrap();
        let o_p03 = argv_opts(&["-H".to_string(), "EARLY_HIT_ONLY".to_string()]).unwrap();
        let mut scr_p03 = Vec::with_capacity(READ_BLOCK);
        let mut snk_p03 = Vec::new();
        let mut ctx_p03 = Ctx::new(0, 0);
        let h_p03 = search_file(
            p03_path.as_bytes(),
            &o_p03,
            &Engine::new(&o_p03).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scr_p03,
            &mut snk_p03,
            &mut ctx_p03,
            SinkMode::Buffer,
        )
        .unwrap();
        let txt_p03 = to_str(&snk_p03).unwrap();
        assert!(h_p03.matched && txt_p03.contains("EARLY_HIT_ONLY"));
        assert!(txt_p03.contains(&format!(
            "binary file matches (found \"\\0\" byte around offset {p03_nul})"
        )));
        // 7. >256-level deep tree (265 levels) AND >REL_HOP_LIMIT (>896 B) relative path tree both succeed at -j1 and -j8.
        //    Built via descriptor-relative DirFd so even > Darwin PATH_MAX (1024 B) creates and cleans up cleanly.
        let deep_root = os::temp_dir("/tmp", "b2_dp").unwrap();
        let _later = Defer(|| {
            let _ok = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&deep_root)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        {
            let rfd = os::DirFd::open_dir_nofollow(&deep_root).unwrap();
            let leaf265 = {
                let mut cur = rfd;
                let mut lvl = 0;
                loop {
                    if lvl == 265 {
                        break cur;
                    }
                    let nxt = match (|| -> Result<os::DirFd, os::Errno> {
                        cur.mkdir_at_bytes(b"d0", 493)?;
                        cur.open_dir_at_nofollow_bytes(b"d0")
                    })() {
                        Ok(v) => v,
                        Err(os::Errno { code }) => {
                            cur.close_quiet();
                            panic!("{:?}", os::Errno { code })
                        }
                    };
                    cur.close_quiet();
                    (cur, lvl) = (nxt, lvl + 1);
                    continue;
                }
            };

            let f1 = leaf265
                .open_at_bytes(b"h.txt", os::O_WRONLY | os::O_CREAT | os::O_TRUNC, 420)
                .unwrap();

            os::write_all(&f1, b"BEYOND_256_AND_HOP_LIMIT\n").unwrap();
        }
        {
            let rfd2 = os::DirFd::open_dir_nofollow(&deep_root).unwrap();
            let seg58_b = *b"s0123456789abcdef0123456789abcdef0123456789abcdef012345678";
            let leafhop = {
                let mut cur = rfd2;
                let mut lvl = 0;
                loop {
                    if lvl == 16 {
                        break cur;
                    }
                    let nxt = match (|| -> Result<os::DirFd, os::Errno> {
                        cur.mkdir_at_bytes(&seg58_b, 493)?;
                        cur.open_dir_at_nofollow_bytes(&seg58_b)
                    })() {
                        Ok(v) => v,
                        Err(os::Errno { code }) => {
                            cur.close_quiet();
                            panic!("{:?}", os::Errno { code })
                        }
                    };
                    cur.close_quiet();
                    (cur, lvl) = (nxt, lvl + 1);
                    continue;
                }
            };

            let f2 = leafhop
                .open_at_bytes(
                    b"hop_leaf.txt",
                    os::O_WRONLY | os::O_CREAT | os::O_TRUNC,
                    420,
                )
                .unwrap();

            os::write_all(&f2, b"BEYOND_256_AND_HOP_LIMIT\n").unwrap();
        }
        let o_deep = argv_opts(&[
            "--sort=path".to_string(),
            "BEYOND_256_AND_HOP_LIMIT".to_string(),
        ])
        .unwrap();
        let (md1, ed1, td1, od1) = run_par_dir(&deep_root, &o_deep, false, 1).unwrap();
        let (md8, ed8, td8, od8) = run_par_dir(&deep_root, &o_deep, false, 8).unwrap();
        assert!(md1 && !ed1 && td1.matched_files == 2);
        assert!(md8 && !ed8 && td8.matched_files == 2 && od8 == od1);
        // 8. >= 2 MiB single-file parallel pread (-j4 / -j8) matches -j1 across fast literal and Slim Teddy.
        let p2m = path::join(&ws_root, "two_mib.txt");
        let mut b2m = Vec::with_capacity(PAR_HUGE_MIN + 131072);
        let noise64 = text("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
        let mut ln_i: usize = 0;
        while b2m.len() < PAR_HUGE_MIN + 65536 {
            if ln_i.is_multiple_of(4096) {
                b2m.append(&mut text(&format!("row {ln_i} ReceiptBank SegStore\n")));
            } else {
                b2m.extend_from_slice(&noise64[..]);
            }
            ln_i += 1;
        }
        sys::Fs::write(&p2m, &b2m).unwrap();
        let (h2m_1, o2m_1) =
            huge_file_run(&p2m, &["-I".to_string(), "ReceiptBank".to_string()], 1).unwrap();
        let (h2m_8, o2m_8) =
            huge_file_run(&p2m, &["-I".to_string(), "ReceiptBank".to_string()], 8).unwrap();
        assert!(h2m_8.matched && h2m_8.matched_lines == h2m_1.matched_lines && o2m_8 == o2m_1);
    };
}

#[test]
fn drop_in_walk_parity_d_l_loops_broken_max_filesize_iglob_no_ignore_vcs_ignore_file_latin_1_gitignore()
 {
    {
        let _layers = layers(&["EmptyEnv", "FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_dropin").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, ".git")).unwrap();
        sys::Fs::make_dir_all(&path::join(&root, "sub/deep")).unwrap();
        sys::Fs::write(&path::join(&root, "TOP.TXT"), &text("hello top\n")).unwrap();
        sys::Fs::write(&path::join(&root, "sub/mid.txt"), &text("hello sub\n")).unwrap();
        sys::Fs::write(
            &path::join(&root, "sub/deep/leaf.txt"),
            &text("hello deep\n"),
        )
        .unwrap();
        sys::Fs::write(&path::join(&root, "git_ign.txt"), &text("hello git\n")).unwrap();
        sys::Fs::write(&path::join(&root, "dot_ign.txt"), &text("hello dot\n")).unwrap();
        sys::Fs::write(
            &path::join(&root, "custom_ign.txt"),
            &text("hello custom\n"),
        )
        .unwrap();
        sys::Fs::write(&path::join(&root, ".gitignore"), &text("git_ign.txt\n")).unwrap();
        sys::Fs::write(&path::join(&root, ".ignore"), &text("dot_ign.txt\n")).unwrap();
        let custom_ig_path = path::join(&root, "extra.ignore");
        sys::Fs::write(&custom_ig_path, &text("custom_ign.txt\n")).unwrap();
        // 1. -d / --max-depth across -j1, -j4, and --sort=none
        let (md1, ed1, td1, od1) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "-d".to_string(),
                "1".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(
            md1 && !ed1
                && td1.matched_files == 2
                && od1.contains("TOP.TXT")
                && !od1.contains("mid.txt")
        );
        let (md1_1, ed1_1, td1_1, od1_1) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "-d".to_string(),
                "1".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(md1_1 == md1 && ed1_1 == ed1 && totals_eq(td1_1, td1) && od1_1 == od1);
        let (md2_1, ed2_1, td2_1, od2_1) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--max-depth".to_string(),
                "2".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        let (md2_4, ed2_4, td2_4, od2_4) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--max-depth".to_string(),
                "2".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(
            md2_1
                && !ed2_1
                && md2_1 == md2_4
                && ed2_1 == ed2_4
                && totals_eq(td2_1, td2_4)
                && od2_1 == od2_4
        );
        assert!(od2_4.contains("mid.txt") && !od2_4.contains("leaf.txt"));
        let (md0, ed0, td0, _) = run_par_dir(
            &root,
            &argv_opts(&["-d".to_string(), "0".to_string(), "hello".to_string()]).unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(!md0 && !ed0 && td0.searches == 0);
        // 2. --max-filesize skips walked files strictly larger than limit (including --files)
        let mut big_buf = text("hello ");
        for _i in 0..2048 {
            big_buf.push(120);
        }
        big_buf.push(10);
        sys::Fs::write(&path::join(&root, "big.dat"), &big_buf).unwrap();
        let (mf_m1, mf_e1, mf_t1, mf_o1) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--max-filesize".to_string(),
                "1K".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        let (mf_m4, mf_e4, mf_t4, mf_o4) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--max-filesize".to_string(),
                "1K".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(mf_m4 && !mf_e4 && !mf_o4.contains("big.dat") && mf_o4.contains("TOP.TXT"));
        assert!(mf_m1 == mf_m4 && mf_e1 == mf_e4 && totals_eq(mf_t1, mf_t4) && mf_o1 == mf_o4);
        let (mff_1, mffe_1, _, mff_o1) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--max-filesize".to_string(),
                "1K".to_string(),
                "--files".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        let (mff_4, mffe_4, _, mff_o4) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--max-filesize".to_string(),
                "1K".to_string(),
                "--files".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(
            mff_1
                && !mffe_1
                && mff_1 == mff_4
                && mffe_1 == mffe_4
                && mff_o1 == mff_o4
                && !mff_o4.contains("big.dat")
        );
        // 3. --iglob case-insensitive positive and negative matching
        let o_ig = argv_opts(&[
            "--iglob".to_string(),
            "*.txt".to_string(),
            "hello".to_string(),
        ])
        .unwrap();
        let ex_ig = walk_excludes(&o_ig.globs);
        let mut t_ig = Totals::default();
        let mut s_ig = Vec::new();
        let mut c_ig = Ctx::new(0, 0);
        let out_ig = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &ex_ig[..],
            &o_ig,
            &Engine::new(&o_ig).unwrap(),
            false,
            4,
            SinkMode::Buffer,
            &mut t_ig,
            &mut s_ig,
            &mut c_ig,
        )
        .unwrap();
        let txt_ig = to_str(&s_ig).unwrap();
        assert!(
            out_ig.matched
                && !out_ig.had_error
                && txt_ig.contains("TOP.TXT")
                && txt_ig.contains("mid.txt")
                && !txt_ig.contains("big.dat")
        );
        // 4. --no-ignore-vcs ignores .gitignore but still respects .ignore
        let (nv_m1, nv_e1, nv_t1, nv_o1) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--no-ignore-vcs".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        let (nv_m4, nv_e4, nv_t4, nv_o4) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--no-ignore-vcs".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(nv_m4 && !nv_e4 && nv_o4.contains("git_ign.txt") && !nv_o4.contains("dot_ign.txt"));
        assert!(nv_m1 == nv_m4 && nv_e1 == nv_e4 && totals_eq(nv_t1, nv_t4) && nv_o1 == nv_o4);
        // 5. --ignore-file applies extra ignore file even under --no-ignore
        let (if_m1, if_e1, if_t1, if_o1) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--no-ignore".to_string(),
                "--ignore-file".to_string(),
                custom_ig_path.clone(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        let (if_m4, if_e4, if_t4, if_o4) = run_par_dir(
            &root,
            &argv_opts(&[
                "--sort=path".to_string(),
                "--no-ignore".to_string(),
                "--ignore-file".to_string(),
                custom_ig_path,
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(
            if_m4
                && !if_e4
                && !if_o4.contains("custom_ign.txt")
                && if_o4.contains("git_ign.txt")
                && if_o4.contains("dot_ign.txt")
        );
        assert!(if_m1 == if_m4 && if_e1 == if_e4 && totals_eq(if_t1, if_t4) && if_o1 == if_o4);
        // 6. -L / --follow resolves file & dir symlinks, catches ancestor loops & broken symlinks cleanly
        let lroot = os::temp_dir("/tmp", "b2_hgrep_follow").unwrap();
        let _later = Defer(|| {
            let _ = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&lroot)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        sys::Fs::make_dir_all(&path::join(&lroot, "a")).unwrap();
        sys::Fs::make_dir_all(&path::join(&lroot, "b")).unwrap();
        sys::Fs::write(&path::join(&lroot, "a/fa.txt"), &text("FOLLOW_HIT a\n")).unwrap();
        sys::Fs::write(&path::join(&lroot, "b/fb.txt"), &text("FOLLOW_HIT b\n")).unwrap();
        t_make_dir_link(&t_host_join(&lroot, "b"), &t_host_join(&lroot, "a/link_b")).unwrap();
        t_make_dir_link(&t_host_join(&lroot, "a"), &t_host_join(&lroot, "a/loop_a")).unwrap();
        let _ = t_try_make_file_link(
            &t_host_join(&lroot, "missing_x"),
            &t_host_join(&lroot, "broken"),
        )
        .unwrap();
        let (fl_m1, fl_e1, _, fl_o1) = run_par_dir(
            &lroot,
            &argv_opts(&[
                "--sort=path".to_string(),
                "-L".to_string(),
                "--no-messages".to_string(),
                "FOLLOW_HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        let (fl_m4, fl_e4, _, fl_o4) = run_par_dir(
            &lroot,
            &argv_opts(&[
                "--sort=path".to_string(),
                "-L".to_string(),
                "--no-messages".to_string(),
                "FOLLOW_HIT".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(fl_m1 && fl_e1 && fl_m4 && fl_e4 && fl_o1 == fl_o4);
        assert!(
            fl_o4.contains(&t_host_path("a/link_b/fb.txt"))
                && fl_o4.contains(&t_host_path("a/fa.txt"))
        );
        let (fl_mu, fl_eu, _, _) = run_par_dir(
            &lroot,
            &argv_opts(&[
                "-L".to_string(),
                "--sort=none".to_string(),
                "--no-messages".to_string(),
                "FOLLOW_HIT".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(fl_mu && fl_eu);
        // 7. Byte-tolerant non-UTF-8 / Latin-1 .gitignore never sets had_error and still ignores both raw and UTF-8 rules
        let nroot = os::temp_dir("/tmp", "b2_hgrep_latin1").unwrap();
        let _later = Defer(|| {
            let _ = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&nroot)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        sys::Fs::make_dir_all(&path::join(&nroot, ".git")).unwrap();
        let mut lgi = text("caf");
        lgi.push(0xe9);
        push_s(&mut lgi, ".txt\n*.skip\n");
        sys::Fs::write(&path::join(&nroot, ".gitignore"), &lgi).unwrap();
        sys::Fs::write(&path::join(&nroot, "ok.txt"), &text("LATIN1_HIT ok\n")).unwrap();
        sys::Fs::write(&path::join(&nroot, "drop.skip"), &text("LATIN1_HIT skip\n")).unwrap();
        let (la_m1, la_e1, la_t1, la_o1) = run_par_dir(
            &nroot,
            &argv_opts(&["--sort=path".to_string(), "LATIN1_HIT".to_string()]).unwrap(),
            false,
            1,
        )
        .unwrap();
        let (la_m4, la_e4, la_t4, la_o4) = run_par_dir(
            &nroot,
            &argv_opts(&["--sort=path".to_string(), "LATIN1_HIT".to_string()]).unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(
            la_m4
                && !la_e4
                && la_t4.matched_files == 1
                && la_o4.contains("ok.txt")
                && !la_o4.contains("drop.skip")
        );
        assert!(la_m1 == la_m4 && la_e1 == la_e4 && totals_eq(la_t1, la_t4) && la_o1 == la_o4);
    };
}

#[test]
fn rss_speed_paths_multi_root_par_search_dirs_unsorted_non_ascii_req_whole_buf_ok_regex_and_j1_huge_streaming()
 {
    // 1. `PatternInfo.required_non_ascii_atom` & whole_buf_ok soundness across Greek, Latin, negated, and -i.
    let e_grk = Engine::new(&argv_opts(&["\\p{Greek}+".to_string()]).unwrap()).unwrap();
    assert!(matches!(
        e_grk,
        Engine::Regex {
            whole_buf_ok: true,
            non_ascii_req: true,
            ..
        }
    ));
    let e_lat = Engine::new(&argv_opts(&["\\p{Latin}+".to_string()]).unwrap()).unwrap();
    assert!(matches!(
        e_lat,
        Engine::Regex {
            whole_buf_ok: true,
            non_ascii_req: false,
            ..
        }
    ));
    let e_neg = Engine::new(&argv_opts(&["\\p{^Greek}+".to_string()]).unwrap()).unwrap();
    assert!(matches!(
        e_neg,
        Engine::Regex {
            whole_buf_ok: false,
            non_ascii_req: false,
            ..
        }
    ));
    assert_eq!(
        whole_out(
            "plain ascii only\nsecond line\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "\\p{Greek}+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "plain ascii\nhello αβγ world\nplain\nΩ\n",
            &argv_opts(&[
                "-I".to_string(),
                "-n".to_string(),
                "\\p{Greek}+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2:hello αβγ world\n4:Ω\n"
    );
    assert_eq!(
        whole_out(
            "plain ascii\nhello αβγ world\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-v".to_string(),
                "\\p{Greek}+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "plain ascii\n"
    );
    assert_eq!(
        whole_out(
            "plain ascii\nhello αβγ world\n",
            &argv_opts(&[
                "-I".to_string(),
                "-c".to_string(),
                "\\p{Greek}+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1\n"
    );
    assert_eq!(
        whole_out(
            "plain ascii\r\nhello αβγ\r\n",
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "\\p{Greek}+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "hello αβγ\r\n"
    );
    // 2. par_search_dirs_unsorted matches per-root sorted output set-for-set across multiple dirs + >16-file batches.
    {
        let _layers = layers(&["PoolTasks"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_rss_spd").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let d1 = path::join(&root, "r1");
        let d2 = path::join(&root, "r2");
        let d2sub = path::join(&d2, "nested");
        sys::Fs::make_dir_all(&d1).unwrap();
        sys::Fs::make_dir_all(&d2sub).unwrap();
        for i in 0..36 {
            sys::Fs::write(
                &path::join(&d1, &format!("f_{i}.txt")),
                &text(&format!("line alpha HIT_{i}\n")),
            )
            .unwrap();
        }
        sys::Fs::write(&path::join(&d2, "top.txt"), &text("HIT_top\n")).unwrap();
        sys::Fs::write(&path::join(&d2sub, "deep.txt"), &text("HIT_deep\n")).unwrap();
        let opts_u = argv_opts(&[
            "--sort".to_string(),
            "none".to_string(),
            "-H".to_string(),
            "-N".to_string(),
            "HIT_".to_string(),
        ])
        .unwrap();
        let eng_u = Engine::new(&opts_u).unwrap();
        let mut tot_u = Totals::default();
        let mut sink_u = Vec::new();
        let mut ctx_u = Ctx::new(0, 0);
        let rpaths: Vec<Vec<u8>> = vec![path_bytes(d1.as_bytes()), path_bytes(d2.as_bytes())];
        let out_u = par_search_dirs_unsorted(
            &rpaths[..],
            RootPrefix::Keep,
            &opts_u,
            &eng_u,
            false,
            4,
            SinkMode::Buffer,
            &mut tot_u,
            &mut sink_u,
            &mut ctx_u,
        )
        .unwrap();
        assert!(out_u.matched && !out_u.had_error);
        assert!(tot_u.searches == 38 && tot_u.lines == 38 && tot_u.matched_files == 38);
        let txt_u = to_str(&sink_u).unwrap();
        assert!(txt_u.contains("HIT_0\n") && txt_u.contains("HIT_35\n"));
        assert!(txt_u.contains("HIT_top\n") && txt_u.contains("HIT_deep\n"));
        // 3. -j1 huge streaming (>= 2 MiB) exact count + boolean skip-NUL fast paths.
        let p_big = path::join(&root, "big_stream.txt");
        let mut big = Vec::with_capacity(2300000);
        for _i in 0..48000 {
            push_s(
                &mut big,
                "filler line 0123456789 abcdefghijklmnopqrstuvwxyz\n",
            );
        }
        push_s(&mut big, "TAIL_STREAM_NEEDLE\n");
        sys::Fs::write(&p_big, &big).unwrap();
        let mut sc = Vec::new();
        let mut sk = Vec::new();
        let mut cx = Ctx::new(0, 0);
        let o_bl = argv_opts(&[
            "-j1".to_string(),
            "-l".to_string(),
            "TAIL_STREAM_NEEDLE".to_string(),
        ])
        .unwrap();
        let h_bl = search_file(
            p_big.as_bytes(),
            &o_bl,
            &Engine::new(&o_bl).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut sk,
            &mut cx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_bl.matched && to_str(&sk).unwrap() == format!("{p_big}\n"));
        sk.clear();
        let o_bc = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-c".to_string(),
            "TAIL_STREAM_NEEDLE".to_string(),
        ])
        .unwrap();
        let h_bc = search_file(
            p_big.as_bytes(),
            &o_bc,
            &Engine::new(&o_bc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut sk,
            &mut cx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_bc.matched && h_bc.matched_lines == 1 && to_str(&sk).unwrap() == "1\n");
    };
}

#[test]
fn s_tier_wave_1_regressions_new_bug_1_6_cliff_1_a14_p1_3_4_sortmode_none_default_and_sortr_path() {
    // `-x '[]|^a]'` and `-x '[]$|a]'` preserve leading `]` inside bracket classes.
    assert_eq!(
        whole_out(
            "]\n|\n^\n$\na\nb\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-x".to_string(),
                "[]|^a]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "]\n|\n^\na\n"
    );
    assert_eq!(
        whole_out(
            "]\n|\n^\n$\na\nb\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-x".to_string(),
                "[]$|a]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "]\n|\n$\na\n"
    );
    // `-S -P` smart-case matches `rg 16.0.0` regardless of lookarounds or escape letters.
    assert_eq!(
        whole_out(
            "fooBAR\nfoobar\nFOOBAR\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-S".to_string(),
                "-P".to_string(),
                "foo(?=BAR)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "fooBAR\n"
    );
    assert_eq!(
        whole_out(
            "fooBAR\nfoobar\nFOOBAR\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-S".to_string(),
                "-P".to_string(),
                "FOO(?=bar)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "fooBAR\nfoobar\nFOOBAR\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-S".to_string(),
                "-P".to_string(),
                "foo(?=bar)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "fooBAR\nfoobar\nFOOBAR\n"
    );
    assert_eq!(
        whole_out(
            "_Foo\n_foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-S".to_string(),
                "-P".to_string(),
                "\\Dfoo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "_Foo\n_foo\n"
    );
    assert_eq!(
        whole_out(
            "afoo\nAFOO\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-S".to_string(),
                "-P".to_string(),
                "\\p{Ll}foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "afoo\n"
    );
    assert_eq!(
        whole_out(
            "afoo\naFOO\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-S".to_string(),
                "-P".to_string(),
                "\\p{lower}foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "afoo\naFOO\n"
    );
    // TTY stdout suppresses default `-n` on `sole_stdin` (unless explicit `-n` or `--column`),
    // and `TERM=dumb` disables `ColorMode.Auto` on TTY (force-color vars do not override it; `--color=always` does).
    let mut o_stdin_tty = argv_opts(&["hello".to_string()]).unwrap();
    apply_output_defaults(
        &mut o_stdin_tty,
        OutputEnv {
            stdout_tty: true,
            single_file: true,
            sole_stdin: true,
        },
    );
    assert!(!o_stdin_tty.line_number && !o_stdin_tty.with_filename);
    let mut o_stdin_n = argv_opts(&["-n".to_string(), "hello".to_string()]).unwrap();
    apply_output_defaults(
        &mut o_stdin_n,
        OutputEnv {
            stdout_tty: true,
            single_file: true,
            sole_stdin: true,
        },
    );
    assert!(o_stdin_n.line_number);
    let mut o_file_tty = argv_opts(&["hello".to_string(), "f.txt".to_string()]).unwrap();
    apply_output_defaults(
        &mut o_file_tty,
        OutputEnv {
            stdout_tty: true,
            single_file: true,
            sole_stdin: false,
        },
    );
    assert!(o_file_tty.line_number);
    let mut o_col = Options::new();
    o_col.color = sys::ColorMode::Auto;
    assert!(!{
        let _layers = layers(&["EnvTermDumb", "FakeTty"]);
        color_on(&o_col)
    });
    assert!(!{
        let _layers = layers(&["EnvTermDumbForced", "FakeTty"]);
        color_on(&o_col)
    });
    o_col.color = sys::ColorMode::Always;
    assert!({
        let _layers = layers(&["EnvTermDumb", "FakeTty"]);
        color_on(&o_col)
    });
    // >1024 DFA states (-> Pike), >64 character classes / >4096 bytes / >64 captures
    // (-> Pcre fallback),
    // while default dialect still refuses lookarounds and backreferences.
    assert_eq!(
        whole_out(
            "000100000000000\n000000000000000\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "[01]*1[01]{11}".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "000100000000000\n"
    );
    assert_eq!(
        whole_out(
            "xx 100000000000 yy\nxx_100000000000_yy\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-w".to_string(),
                "[01]*1[01]{11}".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "xx 100000000000 yy\n"
    );
    let mut cls70 = String::with_capacity(640);
    for ci in 0..70 {
        if ci > 0 {
            cls70.push('|');
        }
        cls70.push('[');
        if ci < 26 {
            cls70.push((65 + ci) as u8 as char);
        } else if ci < 52 {
            cls70.push((97 + (ci - 26)) as u8 as char);
        } else if ci < 62 {
            cls70.push((48 + (ci - 52)) as u8 as char);
        } else {
            let d = (48 + (ci - 62)) as u8;
            cls70.push_str("\\x{010");
            cls70.push(d as char);
            cls70.push('}');
        }
        cls70.push_str("]Z");
    }
    assert_eq!(
        whole_out(
            "AZ\nno\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), cls70]).unwrap()
        )
        .unwrap(),
        "AZ\n"
    );
    let mut caps70 = String::with_capacity(320);
    for _k in 0..70 {
        caps70.push_str("(a?)");
    }
    caps70.push_str("TARGET");
    assert_eq!(
        whole_out(
            "TARGET\nmiss\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), caps70]).unwrap()
        )
        .unwrap(),
        "TARGET\n"
    );
    assert!(Engine::new(&argv_opts(&["foo(?=bar)".to_string()]).unwrap()).is_err());
    assert!(Engine::new(&argv_opts(&["(a)\\1".to_string()]).unwrap()).is_err());
    // Cliff #1: `-U -P` scratch reuse across multi-match buffers + `-P 'RARE_ALPHA(?= RARE_BETA)'`.
    assert_eq!(
        whole_out(
            "a\nb1\na\nb2\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "-o".to_string(),
                "(a)\n(?=b[0-9])".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a\na\n"
    );
    assert_eq!(
        whole_out(
            "RARE_ALPHA NOPE\nRARE_ALPHA RARE_BETA\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "RARE_ALPHA(?= RARE_BETA)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "RARE_ALPHA RARE_BETA\n"
    );
    // On-disk regressions (UTF-16LE late NUL, hidden dotfiles, .git globs, unreadable
    // ignore files, and --sortr=path):
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_w1").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // > 64 KiB raw UTF-16LE binary file with late NUL and NO trailing newline:
        // streams pre-NUL matches + binary notice, and finds post-NUL untitled tail match without `-U`.
        let p_u16_late = path::join(&root, "late_u16le.bin");
        let mut u16_buf: Vec<u8> = vec![0xFF, 0xFE];
        let row_bytes = "alpha line\n".as_bytes().to_vec();
        for _ln in 0..4500 {
            for b in &row_bytes {
                u16_buf.push(*b);
                u16_buf.push(0);
            }
        }
        u16_buf.push(0);
        u16_buf.push(0);
        for b in "TAIL_NO_NL".as_bytes() {
            u16_buf.push(*b);
            u16_buf.push(0);
        }
        sys::Fs::write(&p_u16_late, &u16_buf).unwrap();
        let mut scratch = Vec::with_capacity(READ_BLOCK);
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let o_pre = argv_opts(&["-I".to_string(), "-N".to_string(), "alpha".to_string()]).unwrap();
        let h_pre = search_file(
            p_u16_late.clone().as_bytes(),
            &o_pre,
            &Engine::new(&o_pre).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_pre = to_str(&sink).unwrap();
        assert!(h_pre.matched && h_pre.matched_lines == 4468);
        assert!(out_pre.starts_with("alpha line\n"));
        assert!(out_pre.contains("binary file matches (found \"\\0\" byte around offset 49500)"));
        sink.clear();
        let o_tail =
            argv_opts(&["-I".to_string(), "-N".to_string(), "TAIL_NO_NL".to_string()]).unwrap();
        let h_tail = search_file(
            p_u16_late.as_bytes(),
            &o_tail,
            &Engine::new(&o_tail).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(
            h_tail.matched
                && to_str(&sink).unwrap()
                    == "binary file matches (found \"\\0\" byte around offset 49500)\n"
        );
        // `--sort=none --no-ignore --ignore-file <empty / comment-only>` still drops hidden
        // dotfiles.
        let hid_dir = path::join(&root, "hid_a14");
        sys::Fs::make_dir_all(&hid_dir).unwrap();
        sys::Fs::write(&path::join(&hid_dir, ".secret"), &text("FIND_HID\n")).unwrap();
        sys::Fs::write(&path::join(&hid_dir, "visible.txt"), &text("FIND_HID\n")).unwrap();
        let ig_empty = path::join(&root, "empty.ig");
        let ig_comment = path::join(&root, "comment.ig");
        sys::Fs::write(&ig_empty, &text("")).unwrap();
        sys::Fs::write(&ig_comment, &text("# comment only\n   \n")).unwrap();
        for igf in &[ig_empty, ig_comment] {
            let (mh, eh, th, oh) = run_par_dir(
                &hid_dir,
                &argv_opts(&[
                    "--sort=none".to_string(),
                    "--no-ignore".to_string(),
                    "--ignore-file".to_string(),
                    igf.to_string(),
                    "FIND_HID".to_string(),
                ])
                .unwrap(),
                false,
                4,
            )
            .unwrap();
            assert!(
                mh && !eh
                    && th.matched_files == 1
                    && oh.contains("visible.txt")
                    && !oh.contains(".secret")
            );
        }
        // `-g '.git/**'` + `.gitignore` `!.git/` walks `.git` monotonically.
        let git_dir = path::join(&root, "git_a14");
        sys::Fs::make_dir_all(&path::join(&git_dir, ".git")).unwrap();
        sys::Fs::write(&path::join(&git_dir, ".git/HEAD"), &text("GIT_HEAD_HIT\n")).unwrap();
        sys::Fs::write(&path::join(&git_dir, ".gitignore"), &text("!.git/\n")).unwrap();
        let o_gw = argv_opts(&[
            "-g".to_string(),
            "**/.git/**".to_string(),
            "GIT_HEAD_HIT".to_string(),
        ])
        .unwrap();
        let ex_gw = walk_excludes(&o_gw.globs);
        let mut t_gw = Totals::default();
        let mut s_gw = Vec::new();
        let mut c_gw = Ctx::new(0, 0);
        let r_gw = par_search_dir(
            git_dir.as_bytes(),
            RootPrefix::Keep,
            None,
            &ex_gw[..],
            &o_gw,
            &Engine::new(&o_gw).unwrap(),
            false,
            2,
            SinkMode::Buffer,
            &mut t_gw,
            &mut s_gw,
            &mut c_gw,
        )
        .unwrap();
        assert!(
            r_gw.matched
                && !r_gw.had_error
                && text::contains(&to_str(&s_gw).unwrap(), &t_host_path(".git/HEAD"))
        );
        // `--sortr=path` reverses deterministic walk order identically at `-j 1` and `-j 4`.
        let sr_dir = t_host_join(&root, "sortr_tree");
        sys::Fs::make_dir_all(&t_host_join(&sr_dir, "a")).unwrap();
        sys::Fs::make_dir_all(&t_host_join(&sr_dir, "b")).unwrap();
        sys::Fs::write(&t_host_join(&sr_dir, "a/1.txt"), &text("SR_HIT\n")).unwrap();
        sys::Fs::write(&t_host_join(&sr_dir, "a/2.txt"), &text("SR_HIT\n")).unwrap();
        sys::Fs::write(&t_host_join(&sr_dir, "b/1.txt"), &text("SR_HIT\n")).unwrap();
        sys::Fs::write(&t_host_join(&sr_dir, "c.txt"), &text("SR_HIT\n")).unwrap();
        let (_, _, _, sr_o1) = run_par_dir(
            &sr_dir,
            &argv_opts(&[
                "--sortr=path".to_string(),
                "-I".to_string(),
                "--files".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        let (_, _, _, sr_o4) = run_par_dir(
            &sr_dir,
            &argv_opts(&[
                "--sortr=path".to_string(),
                "-I".to_string(),
                "--files".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        let sr_c = t_host_join(&sr_dir, "c.txt");
        let sr_b1 = t_host_join(&sr_dir, "b/1.txt");
        let sr_a2 = t_host_join(&sr_dir, "a/2.txt");
        let sr_a1 = t_host_join(&sr_dir, "a/1.txt");
        let want_sr = format!("{sr_c}\n{sr_b1}\n{sr_a2}\n{sr_a1}\n");
        assert!(sr_o1 == want_sr && sr_o4 == want_sr);
        // `resolve_walk_errors` turns raw unreadable ignore-file paths into exact OS `errno`
        // messages.
        let missing_ig = path::join(&root, "no_such_dir/.gitignore");
        let mut raw_werrs: Vec<String> = vec![missing_ig.clone()];
        resolve_walk_errors(&mut raw_werrs);
        assert!(raw_werrs[0].starts_with("hgrep: "));
        assert!(!raw_werrs[0].contains("could not be read"));
    };
}

/// Blood's `trim` takes away the five spaces of ASCII. Rust's also takes these.
#[test]
fn a_config_line_keeps_spaces_that_are_not_ascii() {
    for space in ["\u{a0}", "\u{3000}", "\u{85}", "\u{2028}", "\u{b}"] {
        let line = format!("{space}-i{space}");
        assert_eq!(
            parse_config_bytes(format!(" \t{line}\u{c} \n").as_bytes()),
            [line]
        );
    }
}

#[test]
fn bgrep_config_path_and_ripgrep_config_path_prepend_config_args_unless_no_config_is_passed() {
    // Pure config parser: BOM, comments, indented comments, blank lines, CRLF, and whitespace trimming.
    let parsed_cfg = parse_config_bytes(
        b"\xef\xbb\xbf# top comment\n  # indented\r\n\n  --ignore-case  \r\n-g\n  *.txt  \n",
    );
    assert_eq!(parsed_cfg.len(), 3);
    assert!(parsed_cfg[0] == "--ignore-case" && parsed_cfg[1] == "-g" && parsed_cfg[2] == "*.txt");
    // `--no-config` detection ignores occurrences after `--` or consumed as a flag value.
    assert!(argv_has_no_config(&[
        "--no-config".to_string(),
        "ALPHA".to_string(),
        "f.txt".to_string()
    ]));
    assert!(argv_has_no_config(&[
        "-ePAT".to_string(),
        "--no-config".to_string(),
        "f.txt".to_string()
    ]));
    assert!(!argv_has_no_config(&[
        "--".to_string(),
        "--no-config".to_string(),
        "f.txt".to_string()
    ]));
    assert!(!argv_has_no_config(&[
        "-e".to_string(),
        "--no-config".to_string(),
        "f.txt".to_string()
    ]));
    assert!(!argv_has_no_config(&[
        "-ie".to_string(),
        "--no-config".to_string(),
        "f.txt".to_string()
    ]));
    {
        let _layers = layers(&["Tasks.Deterministic", "Env.Test", "Stdio.Capture"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_cfg").unwrap();
        let _later = Defer(|| {
            let _ = sys::Fs::remove_tree(&root);
        });
        let target = path::join(&root, "sample.txt");
        let rgrc = path::join(&root, "rgrc");
        let bgrc = path::join(&root, "bgrc");
        sys::Fs::write(&target, "alpha line\n--no-config\n".as_bytes()).unwrap();
        sys::Fs::write(&rgrc, "# comment\n\n--ignore-case\n".as_bytes()).unwrap();
        sys::Fs::write(&bgrc, "--case-sensitive\n".as_bytes()).unwrap();
        // 1. RIPGREP_CONFIG_PATH enables --ignore-case, CLI -s overrides it, and --no-config skips it.
        sys::EnvTest::set("RIPGREP_CONFIG_PATH", &rgrc);
        assert!(
            run_with_args(
                &["-q".to_string(), "ALPHA".to_string(), target.clone()],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        assert!(
            !run_with_args(
                &[
                    "-q".to_string(),
                    "-s".to_string(),
                    "ALPHA".to_string(),
                    target.clone()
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
                    "ALPHA".to_string(),
                    target.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        // `-- --no-config` searches for literal `--no-config` and STILL applies RIPGREP_CONFIG_PATH!
        assert!(
            run_with_args(
                &[
                    "-q".to_string(),
                    "--".to_string(),
                    "--NO-CONFIG".to_string(),
                    target.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        // 2. Non-empty BGREP_CONFIG_PATH takes precedence over RIPGREP_CONFIG_PATH; empty falls back.
        sys::EnvTest::set("HGREP_CONFIG_PATH", &bgrc);
        assert!(
            !run_with_args(
                &["-q".to_string(), "ALPHA".to_string(), target.clone()],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        sys::EnvTest::set("HGREP_CONFIG_PATH", "");
        assert!(
            run_with_args(
                &["-q".to_string(), "ALPHA".to_string(), target.clone()],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        // 3. Missing config file logs warning to stderr and continues searching cleanly (matching rg).
        sys::StdioCapture::clear_stderr();
        sys::EnvTest::set("RIPGREP_CONFIG_PATH", &path::join(&root, "missing_rgrc"));
        let res_miss = run_with_args(
            &["-q".to_string(), "alpha".to_string(), target],
            &Vec::new(),
        )
        .unwrap();
        assert!(res_miss.matched && !res_miss.had_error);
        assert!(
            sys::StdioCapture::stderr_text()
                .unwrap()
                .contains("RIPGREP_CONFIG_PATH")
        );
    };
}

#[test]
fn glob_case_insensitive_makes_every_g_glob_match_case_insensitively_in_any_flag_order() {
    let before = argv_opts(&[
        "--glob-case-insensitive".to_string(),
        "-g".to_string(),
        "*.TXT".to_string(),
        "pat".to_string(),
        "d".to_string(),
    ])
    .unwrap();
    assert!(before.glob_case_insensitive && before.globs.len() == 1);
    assert!(
        before.globs[0].matches("a.txt", walker::EntryKind::File)
            && before.globs[0].matches("A.TXT", walker::EntryKind::File)
    );
    let after = argv_opts(&[
        "-g".to_string(),
        "*.txt".to_string(),
        "--glob-case-insensitive".to_string(),
        "pat".to_string(),
        "d".to_string(),
    ])
    .unwrap();
    assert!(after.globs[0].matches("A.TXT", walker::EntryKind::File));
    let iglob = argv_opts(&[
        "--iglob".to_string(),
        "*.MD".to_string(),
        "pat".to_string(),
        "d".to_string(),
    ])
    .unwrap();
    assert!(iglob.globs[0].matches("readme.md", walker::EntryKind::File));
    let plain = argv_opts(&[
        "-g".to_string(),
        "*.txt".to_string(),
        "pat".to_string(),
        "d".to_string(),
    ])
    .unwrap();
    assert!(
        plain.globs[0].matches("a.txt", walker::EntryKind::File)
            && !plain.globs[0].matches("A.TXT", walker::EntryKind::File)
    );
}

#[test]
fn no_require_git_applies_gitignore_outside_a_repository_roots_keep_their_own_rules() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_noreq").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&root).unwrap();
        sys::Fs::write(&path::join(&root, ".gitignore"), "*.skip\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "keep.skip"), "needle\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "keep.txt"), "needle\n".as_bytes()).unwrap();
        let mut o = argv_opts(&["needle".to_string()]).unwrap();
        o.sort_mode = SortMode::Path;
        o.with_filename = false;
        o.line_number = false;
        assert_eq!(dir_search_out(&root, &o).unwrap(), "needle\nneedle\n");
        o.no_require_git = true;
        assert_eq!(dir_search_out(&root, &o).unwrap(), "needle\n");
    };
}

#[test]
fn no_ignore_parent_skips_ancestor_ignore_files_but_keeps_the_root_s_own_gitignore() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_noparent").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, ".git")).unwrap();
        sys::Fs::make_dir_all(&path::join(&root, "sub")).unwrap();
        sys::Fs::write(&path::join(&root, ".gitignore"), "*.skip\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "keep.skip"), "needle\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "sub/keep.skip"), "needle\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "sub/keep.txt"), "needle\n".as_bytes()).unwrap();
        let mut o = argv_opts(&["needle".to_string()]).unwrap();
        o.sort_mode = SortMode::Path;
        o.with_filename = false;
        o.line_number = false;
        // Walking `sub/`: the parent repo's .gitignore hides sub/keep.skip by default.
        assert_eq!(
            dir_search_out(&path::join(&root, "sub"), &o).unwrap(),
            "needle\n"
        );
        o.no_ignore_parent = true;
        assert_eq!(
            dir_search_out(&path::join(&root, "sub"), &o).unwrap(),
            "needle\nneedle\n"
        );
        // Walking the repo root: its own .gitignore still applies (and covers sub/keep.skip too).
        assert_eq!(dir_search_out(&root, &o).unwrap(), "needle\n");
    };
}

#[test]
fn t_0_1_2_u_line_mode_fast_path_keeps_trim_context_separator_and_ignore_glob_flags() {
    let mut o = Options::new();
    o.trim = true;
    o.context_separator = None;
    o.no_ignore_parent = true;
    o.no_require_git = true;
    o.glob_case_insensitive = true;
    let f = opts_without_multiline(&o);
    assert!(f.trim && f.no_ignore_parent && f.no_require_git && f.glob_case_insensitive);
    assert!(f.context_separator.is_none());
    let mut custom = Options::new();
    custom.context_separator = Some("~~".to_string());
    let fc = opts_without_multiline(&custom);
    assert!(match &fc.context_separator {
        Some(s) => s == "~~",
        None => false,
    });
}

#[test]
fn u_trim_without_o_cannot_bypass_trimming_through_the_plain_multiline_fast_path() {
    let o = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-U".to_string(),
        "--trim".to_string(),
        "alpha\n +beta".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("   alpha\n   beta\n", &o).unwrap(),
        "alpha\nbeta\n"
    );
}

#[test]
fn mapped_huge_line_human_path_trims_before_the_64_kib_branch() {
    {
        let mut data = Vec::with_capacity(OUT_CHUNK + 8);
        for _i in 0..OUT_CHUNK {
            data.push(32);
        }
        data.push(97);
        data.push(10);
        let opts = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "--trim".to_string(),
            "a".to_string(),
        ])
        .unwrap();
        let e = Engine::new(&opts).unwrap();
        let mut sink = Vec::new();
        let hit =
            stream_human_mapped("a.txt".as_bytes(), &opts, &e, &data[..], None, &mut sink).unwrap();
        assert!(hit.matched);
        assert_eq!(to_str(&sink).unwrap(), "a\n");
    };
}

#[test]
fn regression_sort_path_u_matches_across_a_newline_in_a_walked_320_kib_file() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_walked_u").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let sub = path::join(&root, "sub");
        sys::Fs::make_dir_all(&sub).unwrap();
        let path = path::join(&sub, "big.txt");
        let pad = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n".to_string();
        let mut b = Vec::with_capacity(340_000);
        while b.len() < 300_000 {
            b.extend_from_slice(pad.as_bytes());
        }
        b.extend_from_slice("HEADTAIL\nNEXTLINE\n".as_bytes());
        while b.len() < 327_680 {
            b.extend_from_slice(pad.as_bytes());
        }
        sys::Fs::write(&path, &b).unwrap();
        // The file is walked (>= WALKED_WHOLE_MAX) and must still see the cross-line match.
        let opts = argv_opts(&[
            "--sort".to_string(),
            "path".to_string(),
            "-U".to_string(),
            "HEADTAIL\nNEXTLINE".to_string(),
        ])
        .unwrap();
        let (m, _, _, out) = run_par_dir(&root, &opts, false, 2).unwrap();
        assert!(m);
        assert!(out.contains("big.txt"));
        assert!(out.contains("HEADTAIL"));
    };
}

#[test]
fn walk_opts_falls_back_from_home_to_userprofile_for_global_gitignore() {
    {
        let _layers = layers(&["UserProfileOnlyEnv"]);
        let wo = walk_opts(
            &[".".to_string()],
            &Options::new(),
            walker::GitIgnorePolicy::RepoOnly,
        );
        assert!(
            (if let Some(p) = &wo.global_ignore
                && p.ends_with(".config/git/ignore".as_bytes())
            {
                true
            } else {
                false
            })
        );
    };
}

#[test]
fn regression_ignore_file_leading_slash_rules_anchor_at_the_cwd_for_relative_and_absolute_roots() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_iganchor").unwrap();
        let _later = Defer(|| {
            let _ = sys::Fs::remove_tree(&root);
        });
        let ig = path::join(&root, "ig");
        sys::Fs::write(&ig, &text("/root.txt\n/sub/x.txt\nsub/x.txt\n/sub/deep/\n")).unwrap();
        // The four root spellings bgrep accepts map to two cwd-relative prefixes: '.' and $PWD are
        // empty, 'sub' and $PWD/sub are 'sub'. A leading '/' left on the base breaks every anchored
        // rule, so `--ignore-file` must anchor on these prefixes, exactly like ripgrep.
        let p_dot = glob_prefix_with_cwd(&t_msp(".".as_bytes(), RootPrefix::Keep), "");
        let p_sub = glob_prefix_with_cwd(&t_msp("sub".as_bytes(), RootPrefix::Keep), "");
        let p_pwd = glob_prefix_with_cwd(&t_msp(root.as_bytes(), RootPrefix::Keep), &root);
        let p_pwd_sub = glob_prefix_with_cwd(
            &t_msp(path::join(&root, "sub").as_bytes(), RootPrefix::Keep),
            &root,
        );
        assert!(p_dot.is_empty() && p_sub == "sub" && p_pwd.is_empty() && p_pwd_sub == "sub");
        // Walking '.' or $PWD (prefix ""): every anchored rule hides its cwd-relative path.
        assert!(matches!(
            t_ig_verdict(&ig, &p_dot, b"", b"root.txt", false).unwrap(),
            Some(true)
        ));
        assert!(matches!(
            t_ig_verdict(&ig, &p_pwd, b"", b"root.txt", false).unwrap(),
            Some(true)
        ));
        assert!(matches!(
            t_ig_verdict(&ig, &p_dot, b"sub", b"x.txt", false).unwrap(),
            Some(true)
        ));
        assert!(matches!(
            t_ig_verdict(&ig, &p_dot, b"sub", b"deep", true).unwrap(),
            Some(true)
        ));
        assert!(
            t_ig_verdict(&ig, &p_dot, b"", b"x.txt", false)
                .unwrap()
                .is_none()
        );
        // Walking 'sub' or $PWD/sub (prefix "sub"): '/sub/x.txt' still hides, '/root.txt' no longer.
        assert!(matches!(
            t_ig_verdict(&ig, &p_sub, b"", b"x.txt", false).unwrap(),
            Some(true)
        ));
        assert!(matches!(
            t_ig_verdict(&ig, &p_pwd_sub, b"", b"x.txt", false).unwrap(),
            Some(true)
        ));
        assert!(
            t_ig_verdict(&ig, &p_sub, b"", b"root.txt", false)
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            t_ig_verdict(&ig, &p_sub, b"", b"deep", true).unwrap(),
            Some(true)
        ));
    };
}

#[test]
fn regression_unreadable_gitignore_ignore_rgignore_are_skipped_without_an_error_exit() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_badign").unwrap();
        let _later = Defer(|| {
            let _ = sys::Fs::remove_tree(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, ".git")).unwrap();
        sys::Fs::write(&path::join(&root, "a.txt"), &text("needle\n")).unwrap();
        sys::Fs::write(&path::join(&root, "b.log"), &text("needle\n")).unwrap();
        // Each unreadable ignore file contributes no rules and no error: nothing is silenced and
        // the walk still succeeds (ripgrep warns or skips and exits 0; bgrep skips silently).
        let (m_gi, err_gi, out_gi) = t_scan_with_unreadable_ignore(&root, ".gitignore").unwrap();
        assert!(m_gi && !err_gi && out_gi.contains("a.txt") && out_gi.contains("b.log"));
        let (m_ig, err_ig, out_ig) = t_scan_with_unreadable_ignore(&root, ".ignore").unwrap();
        assert!(m_ig && !err_ig && out_ig.contains("a.txt") && out_ig.contains("b.log"));
        let (m_rg, err_rg, out_rg) = t_scan_with_unreadable_ignore(&root, ".rgignore").unwrap();
        assert!(m_rg && !err_rg && out_rg.contains("a.txt") && out_rg.contains("b.log"));
        // A readable ignore file still hides as before (the fix only skips unreadable ones).
        let gi = path::join(&root, ".ignore");
        sys::Fs::write(&gi, &text("*.log\n")).unwrap();
        let (m_ok, err_ok, _t2, out_ok) = run_par_dir(
            &root.clone(),
            &argv_opts(&["--files".to_string()]).unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(m_ok && !err_ok && out_ok.contains("a.txt") && !out_ok.contains("b.log"));
    };
}

#[test]
fn rg_parity_aliases_sort_files_no_sort_files_maxdepth_mmap_no_mmap_no_hidden() {
    let s = argv_opts(&["--sort-files".to_string(), "x".to_string(), "d".to_string()]).unwrap();
    assert!(s.is_sorted() && matches!(s.sort_mode, SortMode::Path));
    let ns = argv_opts(&[
        "--sort-files".to_string(),
        "--no-sort-files".to_string(),
        "x".to_string(),
        "d".to_string(),
    ])
    .unwrap();
    assert!(!ns.is_sorted() && matches!(ns.sort_mode, SortMode::None));
    let back = argv_opts(&[
        "--no-sort-files".to_string(),
        "--sort-files".to_string(),
        "x".to_string(),
        "d".to_string(),
    ])
    .unwrap();
    assert!(back.is_sorted());
    let md = argv_opts(&[
        "--maxdepth".to_string(),
        "2".to_string(),
        "x".to_string(),
        "d".to_string(),
    ])
    .unwrap();
    assert!(match md.max_depth {
        Some(v) => v == 2,
        None => false,
    });
    let mde = argv_opts(&["--maxdepth=3".to_string(), "x".to_string(), "d".to_string()]).unwrap();
    assert!(match mde.max_depth {
        Some(v) => v == 3,
        None => false,
    });
    // --maxdepth is the same knob as -d, and the last one on the line wins.
    let both = argv_opts(&[
        "-d".to_string(),
        "5".to_string(),
        "--maxdepth=2".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    assert!(match both.max_depth {
        Some(v) => v == 2,
        None => false,
    });
    assert_eq!(
        argv_opts(&["--mmap".to_string(), "x".to_string()])
            .unwrap()
            .query,
        "x"
    );
    assert_eq!(
        argv_opts(&["--no-mmap".to_string(), "x".to_string()])
            .unwrap()
            .query,
        "x"
    );
    assert!(
        !argv_opts(&[
            "--hidden".to_string(),
            "--no-hidden".to_string(),
            "x".to_string()
        ])
        .unwrap()
        .hidden
    );
    assert!(
        argv_opts(&[
            "--no-hidden".to_string(),
            "--hidden".to_string(),
            "x".to_string()
        ])
        .unwrap()
        .hidden
    );
    // A later --no-hidden beats -uu: each -u level lands in argv order, not after the loop.
    assert!(
        !argv_opts(&[
            "-uu".to_string(),
            "--no-hidden".to_string(),
            "x".to_string()
        ])
        .unwrap()
        .hidden
    );
    assert!(
        argv_opts(&[
            "--no-hidden".to_string(),
            "-uu".to_string(),
            "x".to_string()
        ])
        .unwrap()
        .hidden
    );
    assert!(
        argv_opts(&["-uu".to_string(), "x".to_string()])
            .unwrap()
            .hidden
    );
}

#[test]
fn lisp_globs_match_rg_and_version_help_share_one_0_1_6_constant() {
    let tl = format_type_list();
    assert!(tl.contains("\nlisp: *.el, *.jl, *.lisp, *.lsp\n"));
    assert!(!tl.contains("\nlisp: *.el, *.jl, *.lisp, *.lsp, *.sc"));
    assert!(tl.contains("\nscheme: *.sc, *.scm, *.sld, *.ss\n"));
    let defs = type_defs_builtin();
    let mut tf = TypeFilter::empty();
    type_filter_add_from(&defs[..], &mut tf, "lisp", true).unwrap();
    assert!(
        type_filter_allows_bytes(&tf, "a.el".as_bytes())
            && type_filter_allows_bytes(&tf, "a.lsp".as_bytes())
    );
    assert!(
        type_filter_allows_bytes(&tf, "a.jl".as_bytes())
            && !type_filter_allows_bytes(&tf, "a.sc".as_bytes())
    );
    assert!(!type_filter_allows_bytes(&tf, "a.scm".as_bytes()));
    assert_eq!(VERSION_TEXT, format!("hgrep {VERSION_TRIPLE}"));
    assert!(help_text().starts_with(&format!("{VERSION_TEXT}\n")));
    assert!(help_text().contains("\n  -V, --version"));
    assert!(help_text().contains("\n  -., --hidden"));
    let ver = match (|| -> Result<bool, Fault> {
        let _ = parse_argv(&["--version".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Version) => true,
        Err(Fault::Help) => false,
        Err(Fault::Usage { .. }) => false,
        Err(Fault::TypeList) => false,
    };
    assert!(ver);
}

#[test]
fn pathflavor_matrix_glob_prefix_with_cwd_in_anchors_windows_posix_roots_and_emits_slash_separated_relative_keys()
 {
    let posix = path::PathFlavor::Posix;
    let win = path::PathFlavor::Windows;
    // POSIX: exact matching, trailing slash stripping without destroying '/', repo vs repo2, literal '\' preserved.
    assert_eq!(
        glob_prefix_with_cwd_in("/work/repo/sub/deep/", "/work/repo", posix),
        "sub/deep"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("/work/repo/", "/work/repo", posix),
        ""
    );
    assert_eq!(
        glob_prefix_with_cwd_in("/work/repo", "/work/repo/", posix),
        ""
    );
    assert_eq!(
        glob_prefix_with_cwd_in("/work/repo2/sub/", "/work/repo", posix),
        "/work/repo2/sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("/other/dir/", "/work/repo", posix),
        "/other/dir"
    );
    assert_eq!(glob_prefix_with_cwd_in("/", "/work/repo", posix), "/");
    assert_eq!(glob_prefix_with_cwd_in("/sub/deep", "/", posix), "sub/deep");
    assert_eq!(
        glob_prefix_with_cwd_in("././sub/deep/", "", posix),
        "sub/deep"
    );
    assert_eq!(glob_prefix_with_cwd_in("./", "", posix), "");
    assert_eq!(glob_prefix_with_cwd_in(".", "", posix), "");
    assert_eq!(
        glob_prefix_with_cwd_in("sub\\deep/", "", posix),
        "sub\\deep"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("/work/repo/a\\b/", "/work/repo", posix),
        "a\\b"
    );
    // Windows: drive-letter CI, '/' vs '\' equivalence, UNC volume CI, verbatim drive/UNC, trailing sep preservation,
    // ./ and .\ runs, repo vs repo2 boundary, bare C: untouched, no ../ for outside roots, and '/' output.
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\work\\repo\\sub\\deep\\", "C:\\work\\repo", win),
        "sub/deep"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("c:/work/repo/sub\\deep/", "C:\\work\\repo\\", win),
        "sub/deep"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\Work\\Repo\\", "c:/work/repo", win),
        ""
    );
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\work\\repo2\\sub\\", "C:\\work\\repo", win),
        "C:/work/repo2/sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\work\\", "C:\\work\\repo", win),
        "C:/work"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("D:\\other\\dir\\", "C:\\work\\repo", win),
        "D:/other/dir"
    );
    assert_eq!(glob_prefix_with_cwd_in("C:\\\\", "D:\\work", win), "C:/");
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\sub\\deep\\", "c:\\", win),
        "sub/deep"
    );
    assert_eq!(glob_prefix_with_cwd_in("C:\\", "c:/", win), "");
    assert_eq!(
        glob_prefix_with_cwd_in("\\\\SERVER\\Share\\sub\\deep\\", "//server/share", win),
        "sub/deep"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("//server/share/sub/", "\\\\SERVER\\Share\\", win),
        "sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("\\\\SERVER\\Share\\", "//server/share", win),
        ""
    );
    assert_eq!(
        glob_prefix_with_cwd_in("\\\\server\\share\\", "C:\\work", win),
        "//server/share"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("\\\\?\\C:\\work\\repo\\sub\\", "C:\\work\\repo", win),
        "sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\work\\repo\\sub\\", "\\\\?\\C:\\work\\repo", win),
        "sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in(".\\.\\.\\sub\\deep\\", "", win),
        "sub/deep"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("./.\\sub/deep\\", "", win),
        "sub/deep"
    );
    assert_eq!(glob_prefix_with_cwd_in(".\\", "", win), "");
    assert_eq!(glob_prefix_with_cwd_in(".", "", win), "");
    assert_eq!(glob_prefix_with_cwd_in("C:", "C:\\work", win), "C:");
    assert_eq!(
        glob_prefix_with_cwd_in("C:sub\\deep\\", "", win),
        "C:sub/deep"
    );
    // The slash-separated Windows relative prefix feeds BaseKind.Ancestor custom ignore rules cleanly.
    let pfx_win = glob_prefix_with_cwd_in("C:\\work\\repo\\sub\\deep\\", "C:\\work\\repo", win);
    assert_eq!(pfx_win, "sub/deep");
    let mut rig = walker::RootIgnore::empty();
    rig.add_custom_ignore_bytes(pfx_win.as_bytes(), b"/sub/deep/hit.txt\n/other.txt\n");
    let mut sc = walker::EntryScratch::new();
    assert!(matches!(
        rig.entry_verdict(
            &walker::DirIgnore::root(false),
            b"",
            b"hit.txt",
            walker::EntryKind::File,
            &mut sc
        ),
        Some(true)
    ));
    sc.reset();
    assert!(
        rig.entry_verdict(
            &walker::DirIgnore::root(false),
            b"",
            b"other.txt",
            walker::EntryKind::File,
            &mut sc
        )
        .is_none()
    );
}

/// Text form of `shown_path_bytes_in` for the parity tests; the pipeline writes bytes.
pub fn shown_path_in(flavor: path::PathFlavor, path: &[u8], sep: Option<u8>) -> String {
    let b = shown_path_bytes_in(flavor, path, sep);
    path_lossy(&b[..])
}

#[test]
fn pathflavor_matrix_display_path_joining_and_shown_path_in_keep_posix_windows_parity() {
    let posix = path::PathFlavor::Posix;
    let win = path::PathFlavor::Windows;
    // needs_path_sep_in: empty, bare drive, existing sep, normal path.
    assert!(!needs_path_sep_in(posix, b""));
    assert!(!needs_path_sep_in(posix, b"/tmp/"));
    assert!(needs_path_sep_in(posix, b"/tmp"));
    assert!(needs_path_sep_in(posix, b"C:"));
    assert!(!needs_path_sep_in(win, b""));
    assert!(!needs_path_sep_in(win, b"C:"));
    assert!(!needs_path_sep_in(win, b"C:\\"));
    assert!(!needs_path_sep_in(win, b"C:/"));
    assert!(!needs_path_sep_in(win, b"C:\\dir\\"));
    assert!(needs_path_sep_in(win, b"C:\\dir"));
    // make_shown_prefix_in + join_rel_paths_in + join_root_rel_in + format_shown_leaf_in.
    assert_eq!(t_msp_in(".".as_bytes(), RootPrefix::StripDot, posix), "");
    assert_eq!(t_msp_in(".".as_bytes(), RootPrefix::Keep, posix), "./");
    assert_eq!(
        t_msp_in("/tmp/dir".as_bytes(), RootPrefix::Keep, posix),
        "/tmp/dir/"
    );
    assert_eq!(
        t_msp_in("/tmp/dir/".as_bytes(), RootPrefix::Keep, posix),
        "/tmp/dir/"
    );
    assert_eq!(t_msp_in(".".as_bytes(), RootPrefix::StripDot, win), "");
    assert_eq!(t_msp_in(".".as_bytes(), RootPrefix::Keep, win), ".\\");
    assert_eq!(
        t_msp_in("C:\\dir".as_bytes(), RootPrefix::Keep, win),
        "C:\\dir\\"
    );
    assert_eq!(
        t_msp_in("C:\\dir\\".as_bytes(), RootPrefix::Keep, win),
        "C:\\dir\\"
    );
    assert_eq!(
        t_msp_in("C:/dir/".as_bytes(), RootPrefix::Keep, win),
        "C:/dir/"
    );
    assert_eq!(t_msp_in("C:".as_bytes(), RootPrefix::Keep, win), "C:");
    assert_eq!(t_msp_in("".as_bytes(), RootPrefix::Keep, win), "");
    assert_eq!(
        join_rel_paths_in(posix, "a".as_bytes(), "b".as_bytes()),
        "a/b"
    );
    assert_eq!(join_rel_paths_in(posix, "".as_bytes(), "b".as_bytes()), "b");
    assert_eq!(
        join_rel_paths_in(win, "a".as_bytes(), "b".as_bytes()),
        "a\\b"
    );
    assert_eq!(
        join_rel_paths_in(win, "a\\b".as_bytes(), "c".as_bytes()),
        "a\\b\\c"
    );
    assert_eq!(join_rel_paths_in(win, "".as_bytes(), "b".as_bytes()), "b");
    assert_eq!(
        join_root_rel_in(posix, "/tmp/dir".as_bytes(), "a/b".as_bytes()),
        "/tmp/dir/a/b"
    );
    assert_eq!(
        join_root_rel_in(posix, "/tmp/dir/".as_bytes(), "a/b".as_bytes()),
        "/tmp/dir/a/b"
    );
    assert_eq!(
        join_root_rel_in(win, "C:\\dir".as_bytes(), "a\\b".as_bytes()),
        "C:\\dir\\a\\b"
    );
    assert_eq!(
        join_root_rel_in(win, "C:\\dir\\".as_bytes(), "a\\b".as_bytes()),
        "C:\\dir\\a\\b"
    );
    assert_eq!(
        join_root_rel_in(win, "C:".as_bytes(), "a\\b".as_bytes()),
        "C:a\\b"
    );
    assert_eq!(
        t_fsl_in(
            "/tmp/dir/".as_bytes(),
            "a/b".as_bytes(),
            b"c.txt",
            true,
            posix
        ),
        "/tmp/dir/a/b/c.txt"
    );
    assert_eq!(
        t_fsl_in(
            "C:\\dir\\".as_bytes(),
            "a\\b".as_bytes(),
            b"c.txt",
            true,
            win
        ),
        "C:\\dir\\a\\b\\c.txt"
    );
    assert_eq!(
        t_fsl_in("C:".as_bytes(), "a\\b".as_bytes(), b"c.txt", true, win),
        "C:a\\b\\c.txt"
    );
    assert_eq!(
        t_fsl_in("".as_bytes(), "a\\b".as_bytes(), b"c.txt", true, win),
        "a\\b\\c.txt"
    );
    assert_eq!(
        t_fsl_in("".as_bytes(), "".as_bytes(), b"c.txt", true, win),
        "c.txt"
    );
    assert_eq!(
        t_fsl_in(
            "C:\\dir\\".as_bytes(),
            "a\\b".as_bytes(),
            b"c.txt",
            false,
            win
        ),
        ""
    );
    // shown_path_in applies --path-separator only in output formatting, honoring host flavor.
    assert_eq!(
        shown_path_in(posix, "a/b\\c/d.txt".as_bytes(), Some(58)),
        "a:b\\c:d.txt"
    );
    assert_eq!(
        shown_path_in(win, "C:\\dir\\a\\b.txt".as_bytes(), Some(47)),
        "C:/dir/a/b.txt"
    );
    assert_eq!(
        shown_path_in(win, "C:\\dir/a\\b.txt".as_bytes(), Some(92)),
        "C:\\dir\\a\\b.txt"
    );
    assert_eq!(
        shown_path_in(win, "C:\\dir\\a\\b.txt".as_bytes(), None),
        "C:\\dir\\a\\b.txt"
    );
}

// Unicode path bytes must never reach `std.text.push_byte` (which refuses every byte >= 128):
// the display joiners, the Windows slashers, the `-E` ASCII fold, and `--path-separator` all
// copy valid UTF-8 slices and touch only ASCII separator/letter bytes.
#[test]
fn unicode_paths_display_join_windows_slashing_ascii_lower_and_path_separator_keep_utf_8_whole() {
    let posix = path::PathFlavor::Posix;
    let win = path::PathFlavor::Windows;
    let rel = "日本語/café".to_string();
    let leaf = text("🔥.txt");
    // Windows display joins the internal '/'-separated rel with '\', multi-byte scalars intact.
    assert_eq!(
        t_fsl_in("C:\\dir\\".as_bytes(), rel.as_bytes(), &leaf[..], true, win),
        "C:\\dir\\日本語\\café\\🔥.txt"
    );
    assert_eq!(
        t_fsl_in("".as_bytes(), rel.as_bytes(), &leaf[..], true, win),
        "日本語\\café\\🔥.txt"
    );
    // POSIX display keeps '/' and passes the rel through untouched.
    assert_eq!(
        t_fsl_in(
            "/tmp/dir/".as_bytes(),
            rel.as_bytes(),
            &leaf[..],
            true,
            posix
        ),
        "/tmp/dir/日本語/café/🔥.txt"
    );
    assert_eq!(
        t_msp_in("C:\\日本語".as_bytes(), RootPrefix::Keep, win),
        "C:\\日本語\\"
    );
    // win_rel_to_posix rewrites '\' to '/', collapses separator runs, keeps every scalar whole.
    let wrel = "日本語\\café\\🔥\\sub\\file.txt".to_string();
    assert_eq!(
        win_rel_to_posix(&wrel, 0, wrel.len()),
        "日本語/café/🔥/sub/file.txt"
    );
    let wdup = "日本語\\\\café".to_string();
    assert_eq!(win_rel_to_posix(&wdup, 0, wdup.len()), "日本語/café");
    // win_slashed_prefix rewrites a UNC header without collapsing its leading '//'.
    let unc = "\\\\server\\日本語\\café".to_string();
    assert_eq!(win_slashed_prefix(&unc, unc.len()), "//server/日本語/café");
    // Both helpers drive the cwd-relative glob anchor through public behavior.
    assert_eq!(
        glob_prefix_with_cwd_in(
            "C:\\日本語\\café\\src",
            "C:\\日本語\\café",
            path::PathFlavor::Windows
        ),
        "src"
    );
    // shown_path_in swaps separators around multi-byte scalars, byte for byte.
    assert_eq!(
        shown_path_in(posix, "日本語/café/🔥.txt".as_bytes(), Some(58)),
        "日本語:café:🔥.txt"
    );
    assert_eq!(
        shown_path_in(win, "C:\\日本語\\café\\🔥.txt".as_bytes(), Some(47)),
        "C:/日本語/café/🔥.txt"
    );
    assert_eq!(
        shown_path_in(posix, "日本語/café/🔥.txt".as_bytes(), Some(47)),
        "日本語/café/🔥.txt"
    );
    assert_eq!(
        shown_path_in(posix, "日本語/café/🔥.txt".as_bytes(), None),
        "日本語/café/🔥.txt"
    );
    // ascii_lower_str folds A..Z only; every other scalar (including É and 🔥) is preserved.
    assert_eq!(
        text::ascii_lower_str("CAFÉ/Ünïcode/A-Bc.TXT"),
        "cafÉ/Ünïcode/a-bc.txt"
    );
    assert_eq!(text::ascii_lower_str("日本語/🔥"), "日本語/🔥");
    // `-E` folds its value with the same helper, so a Unicode encoding name fails cleanly.
    assert!(t_parse_fails(&[
        "-E".to_string(),
        "UTF-8CAFÉ".to_string(),
        "x".to_string()
    ]));
}

#[test]
fn unicode_directories_bgrep_walks_日本語_café_names_and_path_separator_keeps_them() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_unicode").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        os::mkdir_all(&path::join(&root, "日本語/café")).unwrap();
        let p = t_text(&root, "日本語/café/hit.txt", "needle\n").unwrap();
        // The default POSIX walk finds the file under multi-byte directory names.
        let (m, out) = t_walk_hits(&root, &["-l".to_string(), "needle".to_string()]).unwrap();
        assert!(m && out.contains(&p));
        // `--path-separator /` rewrites separators in a Unicode path without splitting scalars.
        let (m_sep, out_sep) = t_walk_hits(
            &root,
            &[
                "--path-separator".to_string(),
                "/".to_string(),
                "-l".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        // Host output uses '\\' on Windows, so compare against the '/'-separated form, not `out`.
        assert!(
            m_sep && out_sep.contains(&shown_path_in(path::host_flavor(), p.as_bytes(), Some(47)))
        );
        // `--files` lists the same Unicode path.
        let (m_files, out_files) = t_walk_hits(&root, &["--files".to_string()]).unwrap();
        assert!(m_files && out_files.contains(&p));
        // A case-insensitive ignore stack folds a multi-byte UTF-8 rule and excludes the dir.
        sys::write_text(&path::join(&root, ".ignore"), "日本語/\n").unwrap();
        let (_m_ig, out_ig) = t_walk_hits(
            &root,
            &[
                "--ignore-file-case-insensitive".to_string(),
                "--files".to_string(),
            ],
        )
        .unwrap();
        assert!(!out_ig.contains(&p));
    };
}

#[test]
fn top8_1_type_add_type_clear_include_negated_globs_and_built_in_blood_type() {
    // Built-in blood type + custom type-add / type-clear in format_type_list_for_argv.
    let tl_custom = format_type_list_for_argv(&[
        "--type-add".to_string(),
        "myfoo:*.foo".to_string(),
        "--type-add".to_string(),
        "myfoo:*.bar".to_string(),
        "--type-add".to_string(),
        "combo:include:rust".to_string(),
        "--type-add".to_string(),
        "combo:*.blood".to_string(),
        "--type-clear".to_string(),
        "zig".to_string(),
        "--type-list".to_string(),
    ]);
    assert!(tl_custom.contains("blood: *.blood"));
    assert!(tl_custom.contains("myfoo: *.bar, *.foo"));
    assert!(tl_custom.contains("combo: *.blood, *.rs"));
    assert!(!tl_custom.contains("zig: *.zig"));
    // Malformed --type-add specs and unknown include targets fail with Fault.Usage.
    let bad1 = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&[
            "--type-add".to_string(),
            "missingcolon".to_string(),
            "pat".to_string(),
        ])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    assert!(bad1);
    let bad2 = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&[
            "--type-add".to_string(),
            ":*.foo".to_string(),
            "pat".to_string(),
        ])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    assert!(bad2);
    let bad3 = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&[
            "--type-add".to_string(),
            "myfoo:include:nonexistent_xyz".to_string(),
            "pat".to_string(),
        ])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    assert!(bad3);
    let bad4 = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&[
            "--type-clear".to_string(),
            "rust".to_string(),
            "-t".to_string(),
            "rust".to_string(),
            "pat".to_string(),
        ])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    assert!(bad4);
    // Walked directory filtering: built-in blood, repeated --type-add, include:, -t before --type-add, --type-clear + re-add.
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_top8_types").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::write(&path::join(&root, "a.blood"), "HIT blood\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "b.foo"), "HIT foo\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "c.bar"), "HIT bar\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "d.rs"), "HIT rs\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "skip.foo"), "HIT skip\n".as_bytes()).unwrap();
        // Built-in blood type
        let mut o_bl = argv_opts(&[
            "-t".to_string(),
            "blood".to_string(),
            "HIT".to_string(),
            root.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_bl,
            OutputEnv {
                stdout_tty: false,
                single_file: false,
                sole_stdin: false,
            },
        );
        let mut tb = Totals::default();
        let mut sb = Vec::new();
        let mut cb = Ctx::new(0, 0);
        let _ = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &o_bl,
            &Engine::new(&o_bl).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tb,
            &mut sb,
            &mut cb,
        )
        .unwrap();
        let out_bl = from_utf8_lossy(&sb[..]);
        assert!(
            out_bl.contains("a.blood:HIT blood\n")
                && !out_bl.contains("b.foo")
                && !out_bl.contains("d.rs")
        );
        // -t before --type-add + repeated --type-add + include:
        let mut o_inc = argv_opts(&[
            "-t".to_string(),
            "mycode".to_string(),
            "--type-add".to_string(),
            "mycode:include:rust".to_string(),
            "--type-add".to_string(),
            "mycode:*.bar".to_string(),
            "HIT".to_string(),
            root.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_inc,
            OutputEnv {
                stdout_tty: false,
                single_file: false,
                sole_stdin: false,
            },
        );
        let mut ti = Totals::default();
        let mut si = Vec::new();
        let mut ci = Ctx::new(0, 0);
        let _ = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &o_inc,
            &Engine::new(&o_inc).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut ti,
            &mut si,
            &mut ci,
        )
        .unwrap();
        let out_inc = from_utf8_lossy(&si[..]);
        assert!(
            out_inc.contains("c.bar:HIT bar\n")
                && out_inc.contains("d.rs:HIT rs\n")
                && !out_inc.contains("a.blood")
        );
        // --type-add with negated glob
        let mut o_neg = argv_opts(&[
            "--type-add".to_string(),
            "myf:*.foo".to_string(),
            "--type-add".to_string(),
            "myf:!skip.foo".to_string(),
            "-t".to_string(),
            "myf".to_string(),
            "HIT".to_string(),
            root.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_neg,
            OutputEnv {
                stdout_tty: false,
                single_file: false,
                sole_stdin: false,
            },
        );
        let mut tn = Totals::default();
        let mut sn = Vec::new();
        let mut cn = Ctx::new(0, 0);
        let _ = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &o_neg,
            &Engine::new(&o_neg).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tn,
            &mut sn,
            &mut cn,
        )
        .unwrap();
        let out_neg = from_utf8_lossy(&sn[..]);
        assert!(out_neg.contains("b.foo:HIT foo\n") && !out_neg.contains("skip.foo"));
        // --type-clear + re-add
        let mut o_clr = argv_opts(&[
            "--type-clear".to_string(),
            "rust".to_string(),
            "--type-add".to_string(),
            "rust:*.bar".to_string(),
            "-t".to_string(),
            "rust".to_string(),
            "HIT".to_string(),
            root.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_clr,
            OutputEnv {
                stdout_tty: false,
                single_file: false,
                sole_stdin: false,
            },
        );
        let mut tc = Totals::default();
        let mut sc = Vec::new();
        let mut cc = Ctx::new(0, 0);
        let _ = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &o_clr,
            &Engine::new(&o_clr).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tc,
            &mut sc,
            &mut cc,
        )
        .unwrap();
        let out_clr = from_utf8_lossy(&sc[..]);
        assert!(out_clr.contains("c.bar:HIT bar\n") && !out_clr.contains("d.rs"));
    };
}

#[test]
fn top8_hidden_dotfiles_re_included_by_gitignore_negations_match_rg_under_bgrep_l() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_top8_hidden_neg").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&format!("{root}/.git")).unwrap();
        sys::Fs::write(&format!("{root}/.env"), "KEY ignored\n".as_bytes()).unwrap();
        sys::Fs::write(&format!("{root}/.env.example"), "KEY example\n".as_bytes()).unwrap();
        sys::Fs::write(&format!("{root}/.other_hidden"), "KEY other\n".as_bytes()).unwrap();
        sys::Fs::write(&format!("{root}/visible.txt"), "KEY visible\n".as_bytes()).unwrap();
        sys::Fs::write(
            &format!("{root}/.gitignore"),
            "KEY\n*.env\n!.env.example\n!.gitignore\n".as_bytes(),
        )
        .unwrap();
        let p_env = t_host_join(&root, ".env");
        let p_env_ex = t_host_join(&root, ".env.example");
        let p_gi = t_host_join(&root, ".gitignore");
        let p_other = t_host_join(&root, ".other_hidden");
        let p_vis = t_host_join(&root, "visible.txt");
        let p_key = t_host_join(&root, ".git/KEYFILE");
        // `!.env.example` beats the hidden filter, while `.env` and unrelated dotfiles stay out.
        let (hit_a, out_a) =
            cli_dir_list(&root, &["-l".to_string(), "KEY".to_string(), root.clone()]).unwrap();
        assert!(hit_a);
        assert!(out_a.contains(&format!("{p_env_ex}\n")));
        assert!(out_a.contains(&format!("{p_gi}\n")));
        assert!(!out_a.contains(&format!("{p_env}\n")));
        assert!(!out_a.contains(&format!("{p_other}\n")));
        assert!(out_a.contains(&format!("{p_vis}\n")));
        // `!.gitignore` whitelists the ignore file itself when no other rule matches it.
        sys::Fs::write(
            &format!("{root}/.gitignore"),
            "KEY\n!.gitignore\n".as_bytes(),
        )
        .unwrap();
        let (hit_b, out_b) =
            cli_dir_list(&root, &["-l".to_string(), "KEY".to_string(), root.clone()]).unwrap();
        assert!(hit_b);
        assert!(out_b.contains(&format!("{p_gi}\n")));
        assert!(!out_b.contains(&format!("{p_env_ex}\n")));
        // `.git` stays hidden unless `--hidden`, and `--no-ignore` drops the whitelist source.
        sys::Fs::write(&format!("{root}/.git/KEYFILE"), "KEY internal\n".as_bytes()).unwrap();
        sys::Fs::write(
            &format!("{root}/.gitignore"),
            "KEY\n*.env\n!.env.example\n!.gitignore\n".as_bytes(),
        )
        .unwrap();
        let (_, out_plain) =
            cli_dir_list(&root, &["-l".to_string(), "KEY".to_string(), root.clone()]).unwrap();
        assert!(!out_plain.contains(&format!("{p_key}\n")));
        let (_, out_hidden) = cli_dir_list(
            &root,
            &[
                "-l".to_string(),
                "--hidden".to_string(),
                "KEY".to_string(),
                root.clone(),
            ],
        )
        .unwrap();
        assert!(out_hidden.contains(&format!("{p_key}\n")));
        assert!(out_hidden.contains(&format!("{p_other}\n")));
        // `--hidden` does not defeat `*.env`: ignore rules still apply to dotfiles.
        assert!(!out_hidden.contains(&format!("{p_env}\n")));
        let (_, out_noig) = cli_dir_list(
            &root,
            &[
                "-l".to_string(),
                "--no-ignore".to_string(),
                "KEY".to_string(),
                root.clone(),
            ],
        )
        .unwrap();
        assert!(out_noig.contains(&format!("{p_vis}\n")));
        assert!(!out_noig.contains(&format!("{p_env_ex}\n")));
    };
}

/// Creates the directory link `link -> target` (`ln -s` on POSIX, NTFS junction on Windows).
pub fn walk_link_symlink(target: &str, link: &str) -> bool {
    (|| -> Result<bool, sys::IoError> {
        test::make_dir_link(link, target)?;
        Ok(true)
    })()
    .unwrap_or(false)
}

/// `par/pear/up -> ..` where `par/sibling.txt` sits *outside* `par/pear`.
pub fn walk_link_loop_fixture(root: &str) -> Result<bool, sys::IoError> {
    sys::Fs::make_dir_all(&t_host_join(root, "par/pear"))?;
    sys::Fs::make_dir_all(&t_host_join(root, "other"))?;
    sys::Fs::write(
        &t_host_join(root, "par/sibling.txt"),
        &text("SIBLINGHIT outside\n"),
    )?;
    sys::Fs::write(
        &t_host_join(root, "par/pear/p.txt"),
        &text("PEARHIT inside\n"),
    )?;
    sys::Fs::write(&t_host_join(root, "other/o.txt"), &text("OTHERHIT\n"))?;
    Ok(walk_link_symlink("..", &t_host_join(root, "par/pear/up")))
}

#[test]
fn p0_2_l_reports_an_ancestor_symlink_above_the_root_and_searches_nothing_outside_it() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic", "Stdio.Capture"]);
        let root = t_fresh("b2_hgrep_p02").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        assert!(walk_link_loop_fixture(&root).unwrap());
        let sub = t_host_join(&root, "par/pear");
        let up = t_host_join(&sub, "up");
        let inside = t_host_join(&sub, "p.txt");
        let outside = t_host_join(&root, "par/sibling.txt");
        // 1. Search: every walker (`-j 1` seq, sorted par, unsorted par) exits with a walk error,
        //    prints NOTHING, and names the loop at `up` — not one level too late at `up/pear`.
        sys::StdioCapture::clear_stderr();
        let (m1, e1, o1) = t_parallel_walk(
            &sub.clone(),
            &argv_opts(&["-L".to_string(), "SIBLINGHIT".to_string()]).unwrap(),
            1,
        )
        .unwrap();
        let s1 = sys::StdioCapture::stderr_text().unwrap();
        assert!(!m1 && e1 && o1.is_empty());
        assert!(s1.contains("File system loop found") && s1.contains("points to an ancestor"));
        assert!(s1.contains(&up));
        sys::StdioCapture::clear_stderr();
        let (m4, e4, o4) = t_parallel_walk(
            &sub.clone(),
            &argv_opts(&[
                "--sort=path".to_string(),
                "-L".to_string(),
                "SIBLINGHIT".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        let s4 = sys::StdioCapture::stderr_text().unwrap();
        assert!(!m4 && e4 && o4.is_empty());
        assert!(s4.contains("File system loop found") && s4.contains("points to an ancestor"));
        assert!(s4.contains(&up));
        sys::StdioCapture::clear_stderr();
        let (mu, eu, ou) = t_parallel_walk(
            &sub.clone(),
            &argv_opts(&[
                "--sort".to_string(),
                "none".to_string(),
                "-L".to_string(),
                "SIBLINGHIT".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        let su = sys::StdioCapture::stderr_text().unwrap();
        assert!(!mu && eu && ou.is_empty());
        assert!(su.contains("File system loop found") && su.contains("points to an ancestor"));
        assert!(su.contains(&up));
        // 2. `--files` lists only what is inside the root: nothing from `par/` leaks out, and the
        //    plain sibling symlink (`link_other`) is still followed.
        sys::Fs::make_dir_all(&t_host_join(&root, "other")).unwrap();
        assert!(walk_link_symlink(
            &t_host_join(&root, "other"),
            &t_host_join(&sub, "link_other")
        ));
        sys::StdioCapture::clear_stderr();
        let (fm1, fe1, fo1) = t_parallel_walk(
            &sub.clone(),
            &argv_opts(&["--files".to_string(), "-L".to_string()]).unwrap(),
            1,
        )
        .unwrap();
        assert!(fm1 && fe1);
        assert!(fo1.contains(&inside) && fo1.contains(&t_host_join(&sub, "link_other/o.txt")));
        assert!(!fo1.contains(&outside) && !fo1.contains("sibling.txt"));
        sys::StdioCapture::clear_stderr();
        let (fm4, fe4, fo4) = t_parallel_walk(
            &sub.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-L".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(fm4 && fe4);
        assert!(fo4.contains(&inside) && fo4.contains(&t_host_join(&sub, "link_other/o.txt")));
        assert!(!fo4.contains(&outside) && !fo4.contains("sibling.txt"));
        sys::StdioCapture::clear_stderr();
        let (fmu, feu, fou) = t_parallel_walk(
            &sub.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-L".to_string(),
                "--sort".to_string(),
                "none".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(fmu && feu);
        assert!(fou.contains(&inside) && fou.contains(&t_host_join(&sub, "link_other/o.txt")));
        assert!(!fou.contains(&outside) && !fou.contains("sibling.txt"));
        assert!(text::contains(
            &sys::StdioCapture::stderr_text().unwrap(),
            "File system loop found"
        ));
        // 3. Without `-L` the symlink is not followed at all and nothing is an error.
        sys::StdioCapture::clear_stderr();
        let (rm, re, ro) = t_parallel_walk(
            &sub.clone(),
            &argv_opts(&["--files".to_string(), "--sort=path".to_string()]).unwrap(),
            4,
        )
        .unwrap();
        assert!(rm && !re);
        assert!(ro.contains(&inside));
        assert!(!ro.contains("sibling.txt") && !ro.contains("link_other"));
        assert_eq!(sys::StdioCapture::stderr_text().unwrap(), "");
        // 4. A self-loop (`self -> .`) and a two-level hop (`deep -> ../..`) join `up`, and all
        //    three are caught because the seeded chain reaches every parent up to root.
        assert!(walk_link_symlink(".", &t_host_join(&sub, "self")));
        assert!(walk_link_symlink("../..", &t_host_join(&sub, "deep")));
        sys::StdioCapture::clear_stderr();
        let (lm, le, lo) = t_parallel_walk(
            &sub.clone(),
            &argv_opts(&["-L".to_string(), "SIBLINGHIT".to_string()]).unwrap(),
            4,
        )
        .unwrap();
        let ls = sys::StdioCapture::stderr_text().unwrap();
        assert!(!lm && le && lo.is_empty());
        assert!(ls.contains(&t_host_join(&sub, "self")));
        assert!(ls.contains(&t_host_join(&sub, "deep")));
        assert!(ls.contains(&up));
        assert_eq!(text::count(&ls, "File system loop found"), 3);
    };
}

#[test]
fn p0_3_posix_bracket_classes_match_in_g_iglob_and_gitignore() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic", "Stdio.Capture"]);
        let root = t_fresh("b2_hgrep_p03").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let names: &[String] = &[
            "a.txt".to_string(),
            "B.txt".to_string(),
            "DEAD.txt".to_string(),
            "abd.txt".to_string(),
            "1.txt".to_string(),
            "_x.txt".to_string(),
            "x1.txt".to_string(),
        ];
        for n in names {
            sys::Fs::write(&t_host_join(&root, n), &text("HIT\n")).unwrap();
        }
        let one = text::concat(&t_host_join(&root, "1.txt"), "\n");
        // 1. `-g '[[:alpha:]]*'` keeps letter-initial names (rc 0), never `1.txt` or `_x.txt`.
        let (m_a, e_a, out_a) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-g".to_string(),
                "[[:alpha:]]*".to_string(),
            ])
            .unwrap(),
            1,
        )
        .unwrap();
        assert!(m_a && !e_a);
        assert!(out_a.contains(&t_host_join(&root, "a.txt")));
        assert!(out_a.contains(&t_host_join(&root, "B.txt")));
        assert!(out_a.contains(&t_host_join(&root, "DEAD.txt")));
        assert!(out_a.contains(&t_host_join(&root, "x1.txt")));
        assert!(!out_a.contains(&t_host_join(&root, "1.txt")));
        assert!(!out_a.contains(&t_host_join(&root, "_x.txt")));
        // 2. The other classes and both negations over the same fixture.
        let (m_u, e_u, out_u) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-g".to_string(),
                "[[:upper:]]*".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(m_u && !e_u);
        assert!(
            out_u.contains(&t_host_join(&root, "B.txt"))
                && out_u.contains(&t_host_join(&root, "DEAD.txt"))
        );
        assert!(!out_u.contains(&t_host_join(&root, "a.txt")));
        let (m_d, e_d, out_d) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-g".to_string(),
                "[[:digit:]]*".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(m_d && !e_d && out_d == one);
        let (m_x, e_x, out_x) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-g".to_string(),
                "[[:xdigit:]]*".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(m_x && !e_x);
        assert!(
            out_x.contains(&t_host_join(&root, "a.txt"))
                && out_x.contains(&t_host_join(&root, "B.txt"))
        );
        assert!(out_x.contains(&t_host_join(&root, "1.txt")));
        assert!(
            !out_x.contains(&t_host_join(&root, "_x.txt"))
                && !out_x.contains(&t_host_join(&root, "x1.txt"))
        );
        let (m_n, e_n, out_n) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-g".to_string(),
                "[![:digit:]]*".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(m_n && !e_n);
        assert!(
            !out_n.contains(&t_host_join(&root, "1.txt"))
                && out_n.contains(&t_host_join(&root, "_x.txt"))
        );
        let (m_c, e_c, out_c) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-g".to_string(),
                "[^[:alpha:]]*".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(m_c && !e_c);
        assert!(
            out_c.contains(&t_host_join(&root, "1.txt"))
                && out_c.contains(&t_host_join(&root, "_x.txt"))
        );
        assert!(!out_c.contains(&t_host_join(&root, "a.txt")));
        let (m_p, e_p, out_p) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-g".to_string(),
                "[[:word:]]*".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(m_p && !e_p);
        assert!(
            out_p.contains(&t_host_join(&root, "_x.txt"))
                && out_p.contains(&t_host_join(&root, "x1.txt"))
        );
        // 3. `--iglob` folds the class: `[[:upper:]]*` also takes lowercase names.
        let (m_i, e_i, out_i) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "--iglob".to_string(),
                "[[:upper:]]*".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(m_i && !e_i);
        assert!(
            out_i.contains(&t_host_join(&root, "a.txt"))
                && out_i.contains(&t_host_join(&root, "DEAD.txt"))
        );
        assert!(out_i.contains(&t_host_join(&root, "x1.txt")));
        assert!(!out_i.contains(&t_host_join(&root, "1.txt")));
        // 4. `.gitignore` runs through the same matcher.
        sys::Fs::make_dir_all(&t_host_join(&root, ".git")).unwrap();
        sys::Fs::write(&t_host_join(&root, ".gitignore"), &text("[[:upper:]]*\n")).unwrap();
        let (m_g, e_g, out_g) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&["--files".to_string(), "--sort=path".to_string()]).unwrap(),
            4,
        )
        .unwrap();
        assert!(m_g && !e_g);
        assert!(!out_g.contains("DEAD.txt") && !out_g.contains("B.txt"));
        assert!(out_g.contains("abd.txt") && out_g.contains("a.txt"));
        assert!(out_g.contains("1.txt") && out_g.contains("_x.txt") && out_g.contains("x1.txt"));
        sys::Fs::write(&t_host_join(&root, ".gitignore"), &text("[![:digit:]]*\n")).unwrap();
        let (m_g2, e_g2, out_g2) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&["--files".to_string(), "--sort=path".to_string()]).unwrap(),
            1,
        )
        .unwrap();
        assert!(m_g2 && !e_g2 && out_g2 == one);
    };
}

#[test]
fn p1_6_directories_named_ignore_gitignore_rgignore_are_walked_quietly_rc_0() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic", "Stdio.Capture"]);
        let root = t_fresh("b2_hgrep_p16").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&t_host_join(&root, ".git")).unwrap();
        sys::Fs::make_dir_all(&t_host_join(&root, ".ignore")).unwrap();
        sys::Fs::make_dir_all(&t_host_join(&root, ".gitignore")).unwrap();
        sys::Fs::make_dir_all(&t_host_join(&root, ".rgignore")).unwrap();
        sys::Fs::write(
            &t_host_join(&root, ".ignore/kept.txt"),
            &text("HIT ignored-dir\n"),
        )
        .unwrap();
        sys::Fs::write(
            &t_host_join(&root, ".gitignore/gi.txt"),
            &text("HIT gitignore-dir\n"),
        )
        .unwrap();
        sys::Fs::write(
            &t_host_join(&root, ".rgignore/rg.txt"),
            &text("HIT rgignore-dir\n"),
        )
        .unwrap();
        sys::Fs::write(&t_host_join(&root, "ok.txt"), &text("HIT plain\n")).unwrap();
        // `--files` succeeds quietly in every walker and still walks the three directories.
        sys::StdioCapture::clear_stderr();
        let (m1, e1, o1) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-.".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            1,
        )
        .unwrap();
        assert!(m1 && !e1);
        assert!(o1.contains("ok.txt") && o1.contains(&t_host_path(".ignore/kept.txt")));
        assert!(
            o1.contains(&t_host_path(".gitignore/gi.txt"))
                && o1.contains(&t_host_path(".rgignore/rg.txt"))
        );
        assert_eq!(sys::StdioCapture::stderr_text().unwrap(), "");
        sys::StdioCapture::clear_stderr();
        let (m4, e4, o4) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-.".to_string(),
                "--sort=path".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(m4 && !e4 && o4.contains(&t_host_path(".ignore/kept.txt")));
        assert_eq!(sys::StdioCapture::stderr_text().unwrap(), "");
        sys::StdioCapture::clear_stderr();
        let (mu, eu, ou) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--files".to_string(),
                "-.".to_string(),
                "--sort".to_string(),
                "none".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(mu && !eu && ou.contains(&t_host_path(".gitignore/gi.txt")));
        assert_eq!(sys::StdioCapture::stderr_text().unwrap(), "");
        // A real search over the same tree is equally quiet.
        sys::StdioCapture::clear_stderr();
        let (ms, es, os) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "-.".to_string(),
                "--sort=path".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(ms && !es);
        assert!(
            os.contains(&t_host_path(".ignore/kept.txt"))
                && os.contains(&t_host_path(".gitignore/gi.txt"))
        );
        assert_eq!(sys::StdioCapture::stderr_text().unwrap(), "");
        // A *file* named `.ignore` is still a rule source: its rule hides `hidden.txt`.
        sys::Fs::remove_tree(&path::join(&root, ".ignore")).unwrap();
        sys::Fs::write(&path::join(&root, ".ignore"), &text("hidden.txt\n")).unwrap();
        sys::Fs::write(&path::join(&root, "hidden.txt"), &text("HIT hidden\n")).unwrap();
        let (mf, ef, of) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&["--files".to_string(), "--sort=path".to_string()]).unwrap(),
            4,
        )
        .unwrap();
        assert!(mf && !ef);
        assert!(!of.contains("hidden.txt") && of.contains("ok.txt"));
    };
}

#[test]
fn v0_1_5_r1_path_separator_rewrites_every_printed_path() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_sep").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, "a/b")).unwrap();
        let p = t_text(&root, "a/b/c.txt", "needle\n").unwrap();
        let shown = shown_path_in(path::host_flavor(), p.as_bytes(), Some("\\".as_bytes()[0]));
        assert!(shown.contains("a\\b\\c.txt"));
        assert!(!shown.contains("a/b"));
        // Normal output, `-l`, `--vimgrep`, and `--json` all carry the separator form.
        let (h, out) = t_search(
            &p,
            &[
                "--path-separator".to_string(),
                "\\".to_string(),
                "-H".to_string(),
                "-n".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h.matched && out.len() == shown.len() + 10);
        assert!(out.starts_with(&shown));
        assert!(out.contains(":1:needle\n"));
        let (h_l, out_l) = t_search(
            &p,
            &[
                "--path-separator".to_string(),
                "\\".to_string(),
                "-l".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_l.matched && out_l.starts_with(&shown));
        let (h_v, out_v) = t_search(
            &p,
            &[
                "--path-separator".to_string(),
                "\\".to_string(),
                "--vimgrep".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_v.matched && out_v.starts_with(&shown));
        assert!(out_v.contains(":1:1:needle\n"));
        // JSON keeps the file's real path: `--path-separator` is display-only there.
        let (h_j, out_j) = t_search(
            &p,
            &[
                "--path-separator".to_string(),
                "\\".to_string(),
                "--json".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_j.matched && out_j.contains(&format!("\"path\":{{\"text\":\"{p}\"}}")));
        assert!(!out_j.contains("a\\\\b\\\\c.txt"));
        // A walked directory prints the same form for `-l` and `--files`.
        let (m, out_dir) = t_walk_hits(
            &root,
            &[
                "--path-separator".to_string(),
                "\\".to_string(),
                "-l".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(m && out_dir.contains(&shown));
        let (m_f, out_files) = t_walk_hits(
            &root,
            &[
                "--path-separator".to_string(),
                "\\".to_string(),
                "--files".to_string(),
            ],
        )
        .unwrap();
        assert!(m_f && out_files.contains(&shown));
        // `rg` takes exactly one byte: a longer separator is a usage error, while the empty value
        // unsets a custom separator and restores `/` (rc 0).
        assert!(t_parse_fails(&[
            "--path-separator".to_string(),
            "ab".to_string(),
            "needle".to_string()
        ]));
        let o_reset = t_opts(&[
            "--path-separator".to_string(),
            "\\".to_string(),
            "--path-separator".to_string(),
            String::new(),
            "needle".to_string(),
        ])
        .unwrap();
        let reset_none = match o_reset.path_separator {
            None => true,
            Some(_s) => false,
        };
        assert!(reset_none);
        // `-U` block output and `--passthru --json` `begin`/`match` records carry the separator too.
        let p_ml = t_text(&root, "a/b/ml.txt", "foo\nbar\n").unwrap();
        let shown_ml = shown_path_in(
            path::host_flavor(),
            p_ml.as_bytes(),
            Some("\\".as_bytes()[0]),
        );
        let (h_ml, out_ml) = t_search(
            &p_ml,
            &[
                "-U".to_string(),
                "--path-separator".to_string(),
                "\\".to_string(),
                "-H".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ml.matched && out_ml.starts_with(&shown_ml));
        let (h_pj, out_pj) = t_search(
            &p,
            &[
                "--passthru".to_string(),
                "--json".to_string(),
                "--path-separator".to_string(),
                "\\".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_pj.matched && out_pj.contains(&format!("\"path\":{{\"text\":\"{p}\"}}")));
        assert!(!out_pj.contains("a\\\\b\\\\c.txt"));
        // The default leaves every `/` alone.
        let (h_d, out_d) = t_search(
            &p,
            &["-H".to_string(), "-n".to_string(), "needle".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_d.matched && out_d == format!("{p}:1:needle\n"));
    };
}

#[test]
fn v0_1_5_r1_sort_path_composes_with_path_separator() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_sepsort").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, "z")).unwrap();
        sys::Fs::make_dir_all(&path::join(&root, "a")).unwrap();
        let pb = t_text(&root, "z/b.txt", "needle\n").unwrap();
        let pa = t_text(&root, "a/a.txt", "needle\n").unwrap();
        let shown_a = shown_path_in(path::host_flavor(), pa.as_bytes(), Some("\\".as_bytes()[0]));
        let shown_b = shown_path_in(path::host_flavor(), pb.as_bytes(), Some("\\".as_bytes()[0]));
        // Sorting and path rewriting must agree on one order, and both must print the same bytes.
        let (m, out) = t_walk_hits(
            &root,
            &[
                "--sort".to_string(),
                "path".to_string(),
                "--path-separator".to_string(),
                "\\".to_string(),
                "-l".to_string(),
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(m && out == format!("{shown_a}\n{shown_b}\n"));
        let (mf, out_f) = t_walk_hits(
            &root,
            &[
                "--sort".to_string(),
                "path".to_string(),
                "--path-separator".to_string(),
                "\\".to_string(),
                "--files".to_string(),
            ],
        )
        .unwrap();
        assert!(mf && out_f == format!("{shown_a}\n{shown_b}\n"));
    };
}

#[test]
fn v0_1_5_r1_sort_sortr_modified_order_files_by_mtime_ties_broken_by_path() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_sort").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let pa = t_text(&root, "a.txt", "needle\n").unwrap();
        let pb = t_text(&root, "b.txt", "needle\n").unwrap();
        let pc = t_text(&root, "c.txt", "needle\n").unwrap();
        flags_touch(&pa, "202001010000").unwrap();
        flags_touch(&pb, "202101010000").unwrap();
        flags_touch(&pc, "202201010000").unwrap();
        let opts = t_opts(&[
            "--sort".to_string(),
            "modified".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(matches!(opts.sort_mode.key(), SortKey::Modified));
        assert!(!opts.sort_mode.reverse() && opts.is_sorted() && opts.sorts_by_time());
        let opts_r = t_opts(&[
            "--sortr".to_string(),
            "modified".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(matches!(opts_r.sort_mode.key(), SortKey::Modified) && opts_r.sort_mode.reverse());
        let opts_a = t_opts(&[
            "--sort".to_string(),
            "accessed".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(matches!(opts_a.sort_mode.key(), SortKey::Accessed));
        let opts_c = t_opts(&[
            "--sort=created".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(matches!(opts_c.sort_mode.key(), SortKey::Created));
        assert!(t_parse_fails(&[
            "--sort".to_string(),
            "size".to_string(),
            "needle".to_string()
        ]));
        let (m, out) = flags_sorted(&[
            "--sort".to_string(),
            "modified".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(m && out == format!("{pa}:needle\n{pb}:needle\n{pc}:needle\n"));
        let (mr, out_r) = flags_sorted(&[
            "--sortr".to_string(),
            "modified".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(mr && out_r == format!("{pc}:needle\n{pb}:needle\n{pa}:needle\n"));
        // `--files` takes the same order and prints each path once.
        let (mf, out_f) = flags_sorted(&[
            "--sort".to_string(),
            "modified".to_string(),
            "--files".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(mf && out_f == format!("{pa}\n{pb}\n{pc}\n"));
    };
}

#[test]
fn v0_1_5_r1_stat_time_and_sort_sortr_accessed_created_order_by_distinct_non_lexical_timestamps() {
    // 1. Unit check: stat_time reads distinct (atime, mtime, created) slots on every target.
    let at = |sec, nsec| os::Timespec { sec, nsec };
    let st = sys::CStat::with_times(
        at(1_100, 111),
        at(2_200, 222),
        at(3_300, 333),
        at(4_400, 444),
    );
    let (as_, an) = stat_time(st, SortKey::Accessed);
    let (ms, mn) = stat_time(st, SortKey::Modified);
    let (cs, cn) = stat_time(st, SortKey::Created);
    assert!(as_ == 1_100 && an == 111);
    assert!(ms == 2_200 && mn == 222);
    let want_cs: i64 = if os::macos() { 4_400 } else { 3_300 };
    let want_cn: i64 = if os::macos() { 444 } else { 333 };
    assert!(cs == want_cs && cn == want_cn);
    assert!(as_ != ms && ms != cs && as_ != cs);
    // 2. Live filesystem sort with three mutually distinct orders:
    //    created:  b (2020) < c (2021) < a (2022)
    //    modified: a (2023) < b (2024) < c (2025)
    //    accessed: c (2020) < a (2021) < b (2022)
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_sort_ac").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let pa = t_text(&root, "a.txt", "needle\n").unwrap();
        let pb = t_text(&root, "b.txt", "needle\n").unwrap();
        let pc = t_text(&root, "c.txt", "needle\n").unwrap();
        flags_stamp_times(&pa, "202201010000", "202301010000", "202106010000").unwrap();
        flags_stamp_times(&pb, "202001010000", "202401010000", "202206010000").unwrap();
        flags_stamp_times(&pc, "202101010000", "202501010000", "202006010000").unwrap();
        let (ma, out_a) = flags_sorted(&[
            "--sort".to_string(),
            "accessed".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(ma && out_a == format!("{pc}:needle\n{pa}:needle\n{pb}:needle\n"));
        // Re-stamp before --sortr so filesystems with relatime/strict atime cannot drift after reading.
        flags_stamp_times(&pa, "202201010000", "202301010000", "202106010000").unwrap();
        flags_stamp_times(&pb, "202001010000", "202401010000", "202206010000").unwrap();
        flags_stamp_times(&pc, "202101010000", "202501010000", "202006010000").unwrap();
        let (mar, out_ar) = flags_sorted(&[
            "--sortr".to_string(),
            "accessed".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(mar && out_ar == format!("{pb}:needle\n{pa}:needle\n{pc}:needle\n"));
        // Verify --sort created & --sortr created on platforms with writable birth/creation time (macOS & Windows).
        let created_ok = if os::linux() {
            true
        } else {
            let (mc, out_c) = flags_sorted(&[
                "--sort".to_string(),
                "created".to_string(),
                "needle".to_string(),
                root.clone(),
            ])
            .unwrap();
            let (mcr, out_cr) = flags_sorted(&[
                "--sortr".to_string(),
                "created".to_string(),
                "needle".to_string(),
                root.clone(),
            ])
            .unwrap();
            mc && out_c == format!("{pb}:needle\n{pc}:needle\n{pa}:needle\n")
                && mcr
                && out_cr == format!("{pa}:needle\n{pc}:needle\n{pb}:needle\n")
        };
        assert!(created_ok);
    };
}

#[test]
fn v0_1_5_r1_time_sort_compares_sec_nsec_and_does_not_follow_symlinks_without_l() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_sort2").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let pa = t_text(&root, "a.txt", "needle\n").unwrap();
        let pb = t_text(&root, "b.txt", "needle\n").unwrap();
        let pl = t_host_join(&root, "link.txt");
        let has_link = t_link_file(&pa, &pl).unwrap();
        flags_touch(&pa, "202001010000").unwrap();
        flags_touch(&pb, "202201010000").unwrap();
        // `(sec, nsec)` is two `i64`s: the same seconds order by nanoseconds, never by overflow.
        let e1 = SortEntry {
            path: path_bytes(b"a"),
            origin: PathOrigin::Walked,
            when_sec: 5,
            when_nsec: 900_000_000,
        };
        let e2 = SortEntry {
            path: path_bytes(b"b"),
            origin: PathOrigin::Walked,
            when_sec: 6,
            when_nsec: 1,
        };
        let e3 = SortEntry {
            path: path_bytes(b"c"),
            origin: PathOrigin::Walked,
            when_sec: 6,
            when_nsec: 0,
        };
        assert!(matches!(time_entry_cmp(&e1, &e2), Ordering::Less));
        assert!(matches!(time_entry_cmp(&e2, &e3), Ordering::Greater));
        // Without `-L` the walker never yields the symlink, so the time sort never stats or lists it.
        let (m, out) = flags_sorted(&[
            "--sort".to_string(),
            "modified".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(m && out == format!("{pa}:needle\n{pb}:needle\n"));
        assert!(!out.contains("link.txt"));
        let link_ok = if has_link {
            let (ml, out_l) = flags_sorted(&[
                "--sort".to_string(),
                "modified".to_string(),
                "-L".to_string(),
                "needle".to_string(),
                root.clone(),
            ])
            .unwrap();
            ml && out_l.contains(&pl) && out_l.contains(&pa)
        } else {
            true
        };
        assert!(link_ok);
    };
}

#[test]
fn v0_1_5_r1_no_glob_case_insensitive_field_context_separator_and_hyperlink_format() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_glob").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // `--glob-case-insensitive` then `--no-glob-case-insensitive`: the last flag wins.
        let o_ci = t_opts(&[
            "--glob-case-insensitive".to_string(),
            "-g".to_string(),
            "*.TXT".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        assert!(o_ci.globs[0].case_insensitive);
        let o_cs = t_opts(&[
            "--glob-case-insensitive".to_string(),
            "--no-glob-case-insensitive".to_string(),
            "-g".to_string(),
            "*.TXT".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        assert!(!o_cs.globs[0].case_insensitive && o_cs.no_glob_case_insensitive);
        let o_back = t_opts(&[
            "--no-glob-case-insensitive".to_string(),
            "--glob-case-insensitive".to_string(),
            "-g".to_string(),
            "*.TXT".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        assert!(o_back.globs[0].case_insensitive);
        // `--field-context-separator` replaces the `-` on context lines only (rg: `3|three`).
        let p = t_text(&root, "fcs.txt", "one\ntwo needle\nthree\n").unwrap();
        let (h, out) = t_search(
            &p,
            &[
                "-I".to_string(),
                "-n".to_string(),
                "-A1".to_string(),
                "--field-context-separator".to_string(),
                "|".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h.matched && out == "2:two needle\n3|three\n");
        let (h_both, out_both) = t_search(
            &p,
            &[
                "-I".to_string(),
                "-n".to_string(),
                "-A1".to_string(),
                "--field-context-separator".to_string(),
                "|".to_string(),
                "--field-match-separator".to_string(),
                "#".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_both.matched && out_both == "2#two needle\n3|three\n");
        // `--hyperlink-format none` adds nothing; `default` wraps the path in OSC-8 `file://`.
        let (h_n, out_n) = t_search(
            &p,
            &[
                "--color".to_string(),
                "always".to_string(),
                "--hyperlink-format".to_string(),
                "none".to_string(),
                "-l".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_n.matched && !out_n.contains("8;;"));
        let (h_hl, out_hl) = t_search(
            &p,
            &[
                "--color".to_string(),
                "always".to_string(),
                "--hyperlink-format".to_string(),
                "default".to_string(),
                "-l".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_hl.matched && out_hl.contains("file://"));
        assert!(out_hl.contains("8;;"));
    };
}

pub fn t_search_bytes(
    path: &str,
    args: &[String],
    origin: PathOrigin,
) -> Result<(FileHit, Vec<u8>), Failure> {
    let opts = t_opts(args)?;
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let shape = file_shape(&opts);
    let mut ctx = Ctx::new(opts.before, opts.after);
    if matches!(shape, Shape::Context) {
        ctx.begin_file();
    }
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let mut sink = Vec::new();
    let hit = search_file(
        path.as_bytes(),
        &opts,
        &e,
        color,
        origin,
        &mut scratch,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
    )?;
    Ok((hit, sink))
}

pub fn assert_unescape_sep(raw: &str, want: &[u8]) {
    let got = unescape_field_sep(raw);
    assert!(&got[..] == want);
    let (last, n) = unescape_sep(raw);
    assert_eq!(n, want.len());
    assert_eq!(
        last,
        (if want.is_empty() {
            0
        } else {
            want[want.len() - 1]
        })
    );
}

pub fn assert_slice_bytes(
    args: &[String],
    data: &[u8],
    path: &str,
    want: &[u8],
) -> Result<(), Failure> {
    let opts = t_opts(args)?;
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let shape = file_shape(&opts);
    let mut ctx = Ctx::new(opts.before, opts.after);
    if matches!(shape, Shape::Context) {
        ctx.begin_file();
    }
    let mut sink = Vec::new();
    let paint = make_paint(path.as_bytes(), &opts, color, shape);
    let _ = search_slice(
        path.as_bytes(),
        &opts,
        &e,
        color,
        data,
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &paint,
        shape,
    )?;
    assert!(&sink[..] == want);
    Ok(())
}

pub fn check_bad_utf8_fails(args: &[Vec<u8>]) -> bool {
    match (|| -> Result<bool, Fault> {
        check_argv_utf8_cli(args, 0)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    }
}

#[test]
fn issue_999_field_match_separator_and_field_context_separator_unescape_like_ripgrep() {
    // 1. Escapes, literals, raw hex bytes (including invalid UTF-8), and malformed \x rules.
    assert_unescape_sep("", b"");
    assert_unescape_sep(" :: ", b" :: ");
    assert_unescape_sep("\\t", b"\t");
    assert_unescape_sep("\\n", b"\n");
    assert_unescape_sep("\\r", b"\r");
    assert_unescape_sep("\\0", b"\x00");
    assert_unescape_sep("\\\\", b"\\");
    assert_unescape_sep("\\\\t", b"\\t");
    assert_unescape_sep("\\\\\\t", b"\\\t");
    assert_unescape_sep("\\", b"\\");
    assert_unescape_sep("\\x3b", b";");
    assert_unescape_sep("\\x3B", b";");
    assert_unescape_sep("\\x00", b"\x00");
    assert_unescape_sep("\\x7f", b"\x7f");
    assert_unescape_sep("\\x80", b"\x80");
    assert_unescape_sep("\\xff", b"\xff");
    assert_unescape_sep("\\xFF", b"\xff");
    assert_unescape_sep("\\xc3\\xa9", b"\xc3\xa9");
    assert_unescape_sep("\\xc3x", b"\xc3x");
    assert_unescape_sep("\\t\\x80\\x3b", b"\t\x80;");
    assert_unescape_sep("\\07", b"\x007");
    assert_unescape_sep("\\00", b"\x000");
    assert_unescape_sep(
        "\\a\\b\\e\\f\\v\\q\\X3b\\u003b\\u{3b}\\:\\-",
        b"\\a\\b\\e\\f\\v\\q\\X3b\\u003b\\u{3b}\\:\\-",
    );
    assert_unescape_sep("\\é", b"\\\xc3\xa9");
    // Malformed \x consumes failed nibble byte(s) before resuming (bstr::unescape_bytes).
    assert_unescape_sep("\\x", b"\\x");
    assert_unescape_sep("\\x3", b"\\x3");
    assert_unescape_sep("\\x3g", b"\\x3g");
    assert_unescape_sep("\\xg3", b"\\xg3");
    assert_unescape_sep("\\x\\t", b"\\x\\t");
    assert_unescape_sep("\\x\\\\", b"\\x\\\\");
    assert_unescape_sep("\\x\\\\t", b"\\x\\\t");
    assert_unescape_sep("\\x\\\\\\t", b"\\x\\\\t");
    assert_unescape_sep("\\x\\x3b", b"\\x\\x3b");
    assert_unescape_sep("\\x\\\\x3b", b"\\x\\;");
    assert_unescape_sep("\\x3\\t", b"\\x3\\t");
    assert_unescape_sep("\\x3\\\\", b"\\x3\\\\");
    assert_unescape_sep("\\x3\\\\t", b"\\x3\\\t");
    assert_unescape_sep("\\x3\\x3b", b"\\x3\\x3b");
    assert_unescape_sep("\\x3\\\\x3b", b"\\x3\\;");
    assert_unescape_sep("\\xg\\t", b"\\xg\t");
    assert_unescape_sep("\\xg\\x3b", b"\\xg;");
    assert_unescape_sep("\\xé\\t", b"\\x\xc3\xa9\t");
    assert_unescape_sep("\\x3é\\t", b"\\x3\xc3\xa9\t");
    let bad_ps1 = (|| -> Result<Options, Fault> {
        t_opts(&[
            "--path-separator".to_string(),
            "\\x\\t".to_string(),
            "x".to_string(),
        ])
    })();
    match &bad_ps1 {
        Err(Fault::Usage { msg }) => {
            assert!(msg.contains("4 bytes"));
        }
        _ => {
            unreachable!();
        }
    }
    let bad_ps2 = (|| -> Result<Options, Fault> {
        t_opts(&[
            "--path-separator".to_string(),
            "\\x3\\t".to_string(),
            "x".to_string(),
        ])
    })();
    match &bad_ps2 {
        Err(Fault::Usage { msg }) => {
            assert!(msg.contains("5 bytes"));
        }
        _ => {
            unreachable!();
        }
    }
    // 2. Raw non-UTF-8 argv bytes are rejected (only escape sequences produce invalid UTF-8).
    assert!(check_bad_utf8_fails(&[
        args::testing::raw_arg("--field-match-separator", &[]),
        args::testing::raw_arg("", &[0x80]),
        args::testing::raw_arg("x", &[])
    ]));
    assert!(check_bad_utf8_fails(&[
        args::testing::raw_arg("--field-match-separator=", &[0x80]),
        args::testing::raw_arg("x", &[])
    ]));
    assert!(check_bad_utf8_fails(&[
        args::testing::raw_arg("--field-context-separator", &[]),
        args::testing::raw_arg("", &[0xff]),
        args::testing::raw_arg("x", &[])
    ]));
    assert!(check_bad_utf8_fails(&[
        args::testing::raw_arg("--field-context-separator=", &[0xff]),
        args::testing::raw_arg("x", &[])
    ]));
    // 3. Defaults, empty, last-wins, `=` syntax, and copy_options preservation.
    let o_def = t_opts(&["x".to_string()]).unwrap();
    assert!(!o_def.field_sep.custom && !o_def.field_context_sep.custom);
    assert!(field_sep_bytes(&o_def) == b":");
    assert!(field_context_sep_bytes(&o_def) == b"-");
    let o_empty = t_opts(&[
        "--field-match-separator".to_string(),
        "\\t".to_string(),
        "--field-match-separator=".to_string(),
        "--field-context-separator=".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    assert!(o_empty.field_sep.custom && o_empty.field_context_sep.custom);
    assert!(field_sep_bytes(&o_empty) == b"");
    assert!(field_context_sep_bytes(&o_empty) == b"");
    let o_raw = t_opts(&[
        "--field-match-separator=\\t\\x80".to_string(),
        "--field-context-separator".to_string(),
        "\\xff".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    let o_cp = copy_options(&o_raw);
    assert!(field_sep_bytes(&o_cp) == b"\t\x80");
    assert!(field_context_sep_bytes(&o_cp) == b"\xff");
    // 4. Byte-exact rendering across output modes (never coerced through UTF-8 `str`).
    assert_slice_bytes(
        &[
            "-I".to_string(),
            "-n".to_string(),
            "-B1".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"1-a\n2:x\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-I".to_string(),
            "-n".to_string(),
            "-B1".to_string(),
            "--field-context-separator".to_string(),
            "\\x3b".to_string(),
            "--field-match-separator".to_string(),
            "\\t".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"1;a\n2\tx\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-I".to_string(),
            "-n".to_string(),
            "-B1".to_string(),
            "--field-context-separator=".to_string(),
            "--field-match-separator=".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"1a\n2x\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "-C1".to_string(),
            "--field-match-separator".to_string(),
            "\\x80".to_string(),
            "--field-context-separator".to_string(),
            "\\xff".to_string(),
            "x".to_string(),
        ],
        b"a\nx\nb\n",
        "F",
        b"F\xff1\xffa\nF\x802\x80x\nF\xff3\xffb\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "--field-match-separator".to_string(),
            "\\x80".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"F\x802\x80x\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "--field-match-separator".to_string(),
            "\\0".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"F\x002\x00x\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-I".to_string(),
            "-n".to_string(),
            "--field-match-separator".to_string(),
            "\\x00".to_string(),
            String::new(),
        ],
        b"a\nb\n",
        "F",
        b"1\x00a\n2\x00b\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "-o".to_string(),
            "--field-match-separator".to_string(),
            "\\x00".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"F\x002\x00x\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "-o".to_string(),
            "-C1".to_string(),
            "--field-match-separator".to_string(),
            "\\x80".to_string(),
            "--field-context-separator".to_string(),
            "\\xff".to_string(),
            "x".to_string(),
        ],
        b"a\nx\nb\n",
        "F",
        b"F\xff1\xffa\nF\x802\x80x\nF\xff3\xffb\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "--field-match-separator".to_string(),
            "\\x80".to_string(),
            "x".to_string(),
        ],
        b"a\nx\nb\n",
        "F",
        b"F\x801\x80a\nF\x803\x80b\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "--field-match-separator".to_string(),
            "\\t\\x80".to_string(),
            "xx".to_string(),
        ],
        b"a\nxx\nb\n",
        "F",
        b"F\t\x801\t\x80a\nF\t\x803\t\x80b\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "--vimgrep".to_string(),
            "--field-match-separator".to_string(),
            "\\x80".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"F\x802\x801\x80x\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "--passthru".to_string(),
            "--field-match-separator".to_string(),
            "\\t".to_string(),
            "--field-context-separator".to_string(),
            "\\x3b".to_string(),
            "x".to_string(),
        ],
        b"a\nx\nb\n",
        "F",
        b"F;1;a\nF\t2\tx\nF;3;b\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "-U".to_string(),
            "--field-match-separator".to_string(),
            "\\x80".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"F\x802\x80x\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-0".to_string(),
            "-n".to_string(),
            "-C1".to_string(),
            "--field-match-separator".to_string(),
            "\\t".to_string(),
            "--field-context-separator".to_string(),
            "\\x3b".to_string(),
            "x".to_string(),
        ],
        b"a\nx\nb\n",
        "F",
        b"F\x001;a\nF\x002\tx\nF\x003;b\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "--heading".to_string(),
            "-C1".to_string(),
            "--field-match-separator".to_string(),
            "\\x80".to_string(),
            "--field-context-separator".to_string(),
            "\\xff".to_string(),
            "x".to_string(),
        ],
        b"a\nx\nb\n",
        "F",
        b"F\n1\xffa\n2\x80x\n3\xffb\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-c".to_string(),
            "--field-match-separator".to_string(),
            "\\t".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"F:1\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-H".to_string(),
            "-n".to_string(),
            "--color".to_string(),
            "always".to_string(),
            "--field-match-separator".to_string(),
            "\\x80".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"\x1b[0m\x1b[35mF\x1b[0m\x80\x1b[0m\x1b[32m2\x1b[0m\x80\x1b[0m\x1b[1m\x1b[31mx\x1b[0m\n",
    )
    .unwrap();
    assert_slice_bytes(
        &[
            "-I".to_string(),
            "-n".to_string(),
            "-B1".to_string(),
            "--field-context-separator".to_string(),
            "\\x3\\t".to_string(),
            "--field-match-separator".to_string(),
            "\\x\\\\".to_string(),
            "x".to_string(),
        ],
        b"a\nx\n",
        "F",
        b"1\\x3\\ta\n2\\x\\\\x\n",
    )
    .unwrap();
    // 5. File search path and unescaped length bound in explicit parallel gate.
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "hgrep_issue999").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = t_text(&root, "in.txt", "a\nx\nb\n").unwrap();
        let (hf, outf) = t_search_bytes(
            &p,
            &[
                "-I".to_string(),
                "-n".to_string(),
                "-C1".to_string(),
                "--field-context-separator".to_string(),
                "\\x3b".to_string(),
                "--field-match-separator".to_string(),
                "\\t\\x80".to_string(),
                "x".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hf.matched && &outf[..] == b"1;a\n2\t\x80x\n3;b\n");
        let mut roots = Vec::with_capacity(16);
        for _ in 0..16 {
            roots.push(path_bytes(p.as_bytes()));
        }
        let mut ok8 = t_opts(&[
            "-H".to_string(),
            "--no-messages".to_string(),
            "--no-ignore".to_string(),
            "--field-match-separator".to_string(),
            "\\t\\t\\t\\t\\t\\t\\t\\t".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        ok8.roots = roots.clone();
        assert!(can_par_explicit_roots(&ok8, false, 4, SinkMode::Buffer));
        let mut bad9 = t_opts(&[
            "-H".to_string(),
            "--no-messages".to_string(),
            "--no-ignore".to_string(),
            "--field-match-separator".to_string(),
            "\\t\\t\\t\\t\\t\\t\\t\\t\\t".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        bad9.roots = roots;
        assert!(!can_par_explicit_roots(&bad9, false, 4, SinkMode::Buffer));
    };
}

#[test]
fn v0_1_5_r1_stats_prints_nothing_under_files_and_counts_pre_inversion_for_files_without_match() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_stats").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p_hit = t_text(&root, "hit.txt", "needle\nneedle\n").unwrap();
        let p_miss = t_text(&root, "miss.txt", "nothing\n").unwrap();
        // `rg --files --stats` lists files and prints no totals block.
        let o_files =
            t_opts(&["--files".to_string(), "--stats".to_string(), root.clone()]).unwrap();
        let mut sink_files = Vec::new();
        push_run_summary(&mut sink_files, &o_files, Totals::default(), 1000);
        assert_eq!(sink_files.len(), 0);
        // A file that held matches is still one that "contained matches".
        let (h_hit, out_hit) = t_search(
            &p_hit,
            &[
                "-I".to_string(),
                "--files-without-match".to_string(),
                "--stats".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_hit.matched && h_hit.matched_lines == 2 && out_hit.is_empty());
        let (h_miss, out_miss) = t_search(
            &p_miss,
            &[
                "--files-without-match".to_string(),
                "--stats".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_miss.matched && out_miss.len() == p_miss.len() + 1);
        assert!(out_miss.starts_with(&p_miss));
        let mut totals = Totals::default();
        let _ = record_hit(&mut totals, h_hit);
        let _ = record_hit(&mut totals, h_miss);
        assert_eq!(totals.matched_files, 1);
        assert_eq!(totals.lines, 2);
        assert_eq!(totals.searches, 2);
        let o_wo = t_opts(&[
            "--files-without-match".to_string(),
            "--stats".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        let mut sink = Vec::new();
        push_run_summary(&mut sink, &o_wo, totals, 1000);
        let stats = from_utf8_lossy(&sink[..]);
        assert!(stats.contains("1 files contained matches"));
        assert!(stats.contains("2 files searched"));
        // `--files-without-match` without `--stats` still prints only the missing path.
        let (m, out) = t_walk_hits(
            &root,
            &["--files-without-match".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(m && out.len() == p_miss.len() + 1);
        assert!(out.starts_with(&p_miss));
    };
}

#[test]
fn v0_1_5_r1_r3_sort_modified_keeps_the_walk_s_globs_same_filters_as_a_search() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_sortglob").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, "sub")).unwrap();
        sys::Fs::make_dir_all(&path::join(&root, "keep")).unwrap();
        let p_top = t_text(&root, "top.txt", "needle\n").unwrap();
        let p_sub = t_text(&root, "sub/inner.txt", "needle\n").unwrap();
        let p_keep = t_text(&root, "keep/inner.txt", "needle\n").unwrap();
        flags_touch(&p_top, "202001010000").unwrap();
        flags_touch(&p_sub, "202101010000").unwrap();
        flags_touch(&p_keep, "202201010000").unwrap();
        // A time sort collects through a `--files` walk, so `-g '!sub/'` has to drop `sub/` there.
        let (ms, out_s) = flags_sorted(&[
            "--sort".to_string(),
            "modified".to_string(),
            "-g".to_string(),
            "!sub/".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(ms && out_s.contains(&p_top) && out_s.contains(&p_keep));
        assert!(!out_s.contains(&p_sub));
        // The plain walk filters the same set, so sorted and walked runs agree on what was searched.
        let (mw, out_w) = flags_dir_filtered(
            &root,
            &["-g".to_string(), "!sub/".to_string(), "needle".to_string()],
        )
        .unwrap();
        assert!(mw && out_w.contains(&p_top) && out_w.contains(&p_keep));
        assert!(!out_w.contains(&p_sub));
        let (mf, out_f) = flags_sorted(&[
            "--sort".to_string(),
            "modified".to_string(),
            "--files".to_string(),
            "-g".to_string(),
            "!sub/".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(mf && out_f.contains(&p_keep) && !out_f.contains(&p_sub));
    };
}

#[test]
fn v0_1_5_r1_r4_sort_modified_keeps_t_positive_g_and_ignore_file() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_sortkeep").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p_rs = t_text(&root, "a.rs", "needle\n").unwrap();
        let p_txt = t_text(&root, "b.txt", "needle\n").unwrap();
        let p_skip = t_text(&root, "skip.rs", "needle\n").unwrap();
        flags_touch(&p_rs, "202001010000").unwrap();
        flags_touch(&p_txt, "202101010000").unwrap();
        flags_touch(&p_skip, "202201010000").unwrap();
        // A time sort collects through `--files` mode, so its `Options` copy must carry the walk
        // filters: `-t rs` and a positive `-g '*.rs'` both drop the `.txt` file there.
        let (m_t, out_t) = flags_sorted(&[
            "--sort".to_string(),
            "modified".to_string(),
            "-t".to_string(),
            "rs".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(m_t && out_t == format!("{p_rs}:needle\n{p_skip}:needle\n"));
        let (m_g, out_g) = flags_sorted(&[
            "--sort".to_string(),
            "modified".to_string(),
            "-g".to_string(),
            "*.rs".to_string(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(m_g && out_g == format!("{p_rs}:needle\n{p_skip}:needle\n"));
        // `--ignore-file` has to reach the collect walk too, exactly as it does a plain search.
        let ig = t_text(&root, "ig", "skip.rs\n").unwrap();
        let (m_i, out_i) = flags_sorted(&[
            "--sort".to_string(),
            "modified".to_string(),
            "--ignore-file".to_string(),
            ig.clone(),
            "needle".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(m_i && out_i == format!("{p_rs}:needle\n{p_txt}:needle\n"));
        // Sorted, because an unsorted walk answers in readdir order (this box's is not alphabetical)
        // and the assertion pins the filter's effect, not the filesystem's entry order.
        let (m_w, out_w) = flags_dir_filtered(
            &root,
            &[
                "--sort".to_string(),
                "path".to_string(),
                "--ignore-file".to_string(),
                ig,
                "needle".to_string(),
            ],
        )
        .unwrap();
        assert!(m_w && out_w == format!("{p_rs}:needle\n{p_txt}:needle\n"));
    };
}

#[test]
fn p1_no_ignore_dot_exclude_global_files_reach_every_walker() {
    {
        let _layers = layers(&["JFHome", "Tasks.Deterministic"]);
        let home = "/tmp/b2_hgrep_jf_home".to_string();
        let _ = (|| -> Result<bool, sys::IoError> {
            sys::Fs::remove_tree(&home)?;
            Ok(true)
        })()
        .unwrap_or(false);
        let _later = Defer(|| {
            let _ = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&home)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        sys::Fs::make_dir_all(&t_host_join(&home, ".config/git")).unwrap();
        config_put(&t_host_join(&home, ".config/git/ignore"), "d.txt\n").unwrap();
        let root = t_fresh("b2_hgrep_jf_ign").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&t_host_join(&root, ".git/info")).unwrap();
        config_put(&t_host_join(&root, ".git/info/exclude"), "c.txt\n").unwrap();
        config_put(&t_host_join(&root, ".ignore"), "b.txt\n").unwrap();
        let a = t_host_join(&root, "a.txt");
        let b = t_host_join(&root, "b.txt");
        let c = t_host_join(&root, "c.txt");
        let d = t_host_join(&root, "d.txt");
        config_put(&a, "x\n").unwrap();
        config_put(&b, "x\n").unwrap();
        config_put(&c, "x\n").unwrap();
        config_put(&d, "x\n").unwrap();
        // Default: .ignore hides b, .git/info/exclude hides c, the global gitignore hides d.
        let def = config_files_par(&root, &["--files".to_string()], 2).unwrap();
        assert!(def.contains(&a));
        assert!(!def.contains(&b) && !def.contains(&c) && !def.contains(&d));
        // Each switch revives exactly its own source, on the parallel walk...
        let nodot = config_files_par(
            &root,
            &["--files".to_string(), "--no-ignore-dot".to_string()],
            2,
        )
        .unwrap();
        assert!(nodot.contains(&b) && !nodot.contains(&c) && !nodot.contains(&d));
        let noexcl = config_files_par(
            &root,
            &["--files".to_string(), "--no-ignore-exclude".to_string()],
            2,
        )
        .unwrap();
        assert!(noexcl.contains(&c) && !noexcl.contains(&b) && !noexcl.contains(&d));
        let noglob = config_files_par(
            &root,
            &["--files".to_string(), "--no-ignore-global".to_string()],
            2,
        )
        .unwrap();
        assert!(noglob.contains(&d) && !noglob.contains(&b) && !noglob.contains(&c));
        // ...on the sequential (-j 1) walk...
        let seq = config_files_par(
            &root,
            &["--files".to_string(), "--no-ignore-dot".to_string()],
            1,
        )
        .unwrap();
        assert!(seq.contains(&b) && !seq.contains(&c) && !seq.contains(&d));
        // ...on the unsorted multi-root walk...
        let uns = config_files_unsorted(
            &root,
            &["--files".to_string(), "--no-ignore-exclude".to_string()],
        )
        .unwrap();
        assert!(uns.contains(&c) && !uns.contains(&b) && !uns.contains(&d));
        // ...and on the --sort modified collection that feeds the time-sorted search.
        let tmod = config_files_time(
            &root,
            &[
                "--files".to_string(),
                "--sort=modified".to_string(),
                "--no-ignore-global".to_string(),
                root.clone(),
            ],
        )
        .unwrap();
        assert!(tmod.contains(&d) && !tmod.contains(&b) && !tmod.contains(&c));
        // --no-ignore-files drops --ignore-file rules even when the rule arrives first.
        let rules = t_host_join(&root, "custom.ign");
        config_put(&rules, "a.txt\n").unwrap();
        let with_rules = config_files_par(
            &root,
            &[
                "--files".to_string(),
                "--no-ignore-dot".to_string(),
                "--no-ignore-exclude".to_string(),
                "--no-ignore-global".to_string(),
                "--ignore-file".to_string(),
                rules.clone(),
            ],
            2,
        )
        .unwrap();
        assert!(with_rules.contains(&b) && !with_rules.contains(&a));
        let no_rules = config_files_par(
            &root,
            &[
                "--files".to_string(),
                "--no-ignore-dot".to_string(),
                "--no-ignore-exclude".to_string(),
                "--no-ignore-global".to_string(),
                "--no-ignore-files".to_string(),
                "--ignore-file".to_string(),
                rules.clone(),
            ],
            2,
        )
        .unwrap();
        assert!(no_rules.contains(&a) && no_rules.contains(&b));
        // `--no-ignore-parent` rebuilds the root ignore state: the `--ignore-file` switches ride
        // along, so the rules still apply and `--no-ignore-files` still drops them.
        let np_on = config_files_par(
            &root,
            &[
                "--files".to_string(),
                "--no-ignore-dot".to_string(),
                "--no-ignore-exclude".to_string(),
                "--no-ignore-global".to_string(),
                "--no-ignore-parent".to_string(),
                "--ignore-file".to_string(),
                rules.clone(),
            ],
            2,
        )
        .unwrap();
        assert!(np_on.contains(&b) && !np_on.contains(&a));
        let np_off = config_files_par(
            &root,
            &[
                "--files".to_string(),
                "--no-ignore-dot".to_string(),
                "--no-ignore-exclude".to_string(),
                "--no-ignore-global".to_string(),
                "--no-ignore-parent".to_string(),
                "--no-ignore-files".to_string(),
                "--ignore-file".to_string(),
                rules.clone(),
            ],
            2,
        )
        .unwrap();
        assert!(np_off.contains(&a) && np_off.contains(&b));
    };
}

#[test]
fn p1_no_ignore_files_never_opens_a_named_ignore_file() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic", "Stdio.Capture"]);
        let root = t_fresh("b2_hgrep_jf_noigf").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let a = t_host_join(&root, "a.txt");
        config_put(&a, "x\n").unwrap();
        let missing = t_host_join(&root, "MISSING");
        // `rg --no-ignore-files --ignore-file MISSING` opens nothing, so nothing is reported.
        sys::StdioCapture::clear_stderr();
        let quiet = config_files_par(
            &root,
            &[
                "--files".to_string(),
                "--no-ignore-files".to_string(),
                "--ignore-file".to_string(),
                missing.clone(),
            ],
            2,
        )
        .unwrap();
        assert!(quiet.contains(&a));
        assert_eq!(sys::StdioCapture::stderr_text().unwrap(), "");
        // Without the switch the same path reports its errno, so the pin above is not vacuous.
        sys::StdioCapture::clear_stderr();
        let _loud = config_files_par(
            &root,
            &[
                "--files".to_string(),
                "--ignore-file".to_string(),
                missing.clone(),
            ],
            2,
        )
        .unwrap();
        assert!(text::contains(
            &sys::StdioCapture::stderr_text().unwrap(),
            "No such file or directory"
        ));
    };
}

#[test]
fn p2_plain_literal_f_e_sets_take_the_wide_aho_corasick_path_with_identical_semantics() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_jf_wide").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let h = t_host_join(&root, "h.txt");
        config_put(&h, "abc abc\nABC abc\nword swords words\nfoo-bar foo\n").unwrap();
        // A second haystack isolates leftmost-first arm order from the other patterns.
        let h_small = t_host_join(&root, "h2.txt");
        config_put(&h_small, "abc abc\n").unwrap();
        // Two pattern files differing only in alternation order; both cross Teddy's 64-arm cap.
        let p_abc = t_host_join(&root, "p_abc");
        let p_ab = t_host_join(&root, "p_ab");
        let mut abc_text = "abc\nab\nword\nfoo-bar\n".to_string();
        let mut ab_text = "ab\nabc\nword\nfoo-bar\n".to_string();
        for i in 0..70 {
            let mut filler = "zf".to_string();
            text::push_u64(&mut filler, i);
            abc_text.push_str(&filler);
            abc_text.push('\n');
            ab_text.push_str(&filler);
            ab_text.push('\n');
        }
        config_put(&p_abc, &abc_text).unwrap();
        config_put(&p_ab, &ab_text).unwrap();
        // Leftmost-first: alternation order decides which arm wins at the same start.
        let (h1, out1) = config_search(
            &h_small,
            &[
                "-o".to_string(),
                "-N".to_string(),
                "-I".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h1.matched && out1 == "abc\nabc\n");
        let (h2, out2) = config_search(
            &h_small,
            &[
                "-o".to_string(),
                "-N".to_string(),
                "-I".to_string(),
                "-f".to_string(),
                p_ab.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h2.matched && out2 == "ab\nab\n");
        // -f without -F answers exactly what -F -f answers for -o, -c, -w and -i.
        let (hn1, plain1) = config_search(
            &h,
            &[
                "-o".to_string(),
                "-N".to_string(),
                "-I".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        let (hf1, fixed1) = config_search(
            &h,
            &[
                "-F".to_string(),
                "-o".to_string(),
                "-N".to_string(),
                "-I".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hn1.matched == hf1.matched && plain1 == fixed1);
        let (hn2, plain2) = config_search(
            &h,
            &["-c".to_string(), "-f".to_string(), p_abc.clone()],
            PathOrigin::Explicit,
        )
        .unwrap();
        let (hf2, fixed2) = config_search(
            &h,
            &[
                "-F".to_string(),
                "-c".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hn2.matched_lines == hf2.matched_lines && plain2 == fixed2);
        let (hn3, plain3) = config_search(
            &h,
            &[
                "-w".to_string(),
                "-o".to_string(),
                "-N".to_string(),
                "-I".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        let (hf3, fixed3) = config_search(
            &h,
            &[
                "-F".to_string(),
                "-w".to_string(),
                "-o".to_string(),
                "-N".to_string(),
                "-I".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hn3.matched == hf3.matched && plain3 == fixed3);
        let (hn4, plain4) = config_search(
            &h,
            &[
                "-i".to_string(),
                "-o".to_string(),
                "-N".to_string(),
                "-I".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        let (hf4, fixed4) = config_search(
            &h,
            &[
                "-F".to_string(),
                "-i".to_string(),
                "-o".to_string(),
                "-N".to_string(),
                "-I".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hn4.matched == hf4.matched && plain4 == fixed4);
        let (hn5, plain5) = config_search(
            &h,
            &[
                "-i".to_string(),
                "-c".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        let (hf5, fixed5) = config_search(
            &h,
            &[
                "-F".to_string(),
                "-i".to_string(),
                "-c".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hn5.matched_lines == hf5.matched_lines && plain5 == fixed5);
        // Multi -e takes the same path (74 arms), keeping CLI order.
        let mut ev: Vec<String> = vec![
            "-o".to_string(),
            "-N".to_string(),
            "-I".to_string(),
            "-e".to_string(),
            "abc".to_string(),
            "-e".to_string(),
            "ab".to_string(),
        ];
        for i in 0..70 {
            let mut filler = "ze".to_string();
            text::push_u64(&mut filler, i);
            ev.push("-e".to_string());
            ev.push(filler);
        }
        let (he, oute) = config_search(&h_small, &ev, PathOrigin::Explicit).unwrap();
        assert!(he.matched && oute == "abc\nabc\n");
        // --json reports the same match texts from both spellings.
        let (hj1, j1) = config_search(
            &h,
            &["--json".to_string(), "-f".to_string(), p_abc.clone()],
            PathOrigin::Explicit,
        )
        .unwrap();
        let (hj2, j2) = config_search(
            &h,
            &[
                "--json".to_string(),
                "-F".to_string(),
                "-f".to_string(),
                p_abc.clone(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hj1.matches == hj2.matches && hj1.matched_lines == hj2.matched_lines);
        assert!(j1.contains("\"match\":{\"text\":\"abc\"}"));
        assert!(j2.contains("\"match\":{\"text\":\"abc\"}"));
    };
}

#[test]
fn p4_path_separator_rewrites_displayed_paths_never_json_path_text() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_jf_jsonpath").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = t_host_join(&root, "a.txt");
        config_put(&p, "foo\n").unwrap();
        let (hj, outj) = config_search(
            &p,
            &[
                "--path-separator".to_string(),
                "|".to_string(),
                "--json".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hj.matched);
        assert!(outj.contains(&format!("\"path\":{{\"text\":\"{p}\"}}")));
        assert!(!outj.contains("|"));
        // The human path still uses the requested separator.
        let (hh, outh) = config_search(
            &p,
            &[
                "--path-separator".to_string(),
                "|".to_string(),
                "-H".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hh.matched && outh.contains("|"));
        // Context JSON goes through the paint's real path too.
        config_put(&p, "x\ny\n").unwrap();
        let (hc, outc) = config_search(
            &p,
            &[
                "--path-separator".to_string(),
                "|".to_string(),
                "--json".to_string(),
                "-A1".to_string(),
                "x".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hc.matched);
        assert!(outc.contains(&format!("\"path\":{{\"text\":\"{p}\"}}")));
        assert!(!outc.contains("|"));
    };
}

#[test]
fn v0_1_5_ignore_file_root_anchoring_strips_any_absolute_root_posix_or_windows() {
    let win = path::PathFlavor::Windows;
    let px = path::PathFlavor::Posix;
    // 1. POSIX absolute roots keep their pre-existing behavior (cwd stripping, repeated `./`).
    assert_eq!(
        glob_prefix_with_cwd_in("/work/repo/apps/hgrep/", "/work/repo", px),
        "apps/hgrep"
    );
    assert_eq!(glob_prefix_with_cwd_in("/work/repo/", "/work/repo", px), "");
    assert_eq!(glob_prefix_with_cwd_in("/work/repo", "/work/repo", px), "");
    assert_eq!(
        glob_prefix_with_cwd_in("/other/dir/apps/hgrep/", "/work/repo", px),
        "/other/dir/apps/hgrep"
    );
    assert_eq!(glob_prefix_with_cwd_in("/repo/sub", "/", px), "repo/sub");
    assert_eq!(
        glob_prefix_with_cwd_in("././apps/hgrep/", "", px),
        "apps/hgrep"
    );
    // 2. Windows drive/UNC roots are absolute and mix separators, so a cwd prefix strips however
    //    either side is spelled; the drive letter's case is irrelevant; and every returned prefix
    //    is `/`-separated, the form ignore bases and globs speak (`\` and `/` are one identity).
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\work\\repo\\sub\\", "C:\\work\\repo", win),
        "sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\work\\repo", "C:\\work\\repo", win),
        ""
    );
    assert_eq!(
        glob_prefix_with_cwd_in("C:/work/repo/sub", "C:\\work\\repo", win),
        "sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\work\\repo\\sub", "c:/work/repo", win),
        "sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\work\\repo\\sub", "C:\\", win),
        "work/repo/sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("C:\\other\\dir", "C:\\work\\repo", win),
        "C:/other/dir"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("\\\\srv\\share\\sub", "\\\\srv\\share", win),
        "sub"
    );
    assert_eq!(
        glob_prefix_with_cwd_in("\\\\srv\\share", "\\\\srv\\share", win),
        ""
    );
    assert_eq!(glob_prefix_with_cwd_in(".\\sub\\", "", win), "sub");
    assert_eq!(glob_prefix_with_cwd_in(".\\a\\b\\", "", win), "a/b");
}

#[test]
fn v0_1_5_l_suppresses_filtered_dangling_symlinks_and_diagnoses_kept_ones_rg_16() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_dangling").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let d_dir = t_host_join(&root, "d");
        sys::Fs::make_dir_all(&d_dir).unwrap();
        sys::Fs::write(&t_host_join(&d_dir, ".ok"), "hidden\n".as_bytes()).unwrap();
        sys::Fs::write(&t_host_join(&d_dir, "plain.txt"), "plain\n".as_bytes()).unwrap();
        // The tree without `-L` never stats links: silent, no error, hidden entry skipped.
        let (o_nofollow, out_nofollow) =
            t_walk_result(&d_dir, &["--sort=path".to_string(), "plain".to_string()]).unwrap();
        assert!(!o_nofollow.had_error && o_nofollow.matched);
        assert!(!out_nofollow.contains(".ok"));
        // `d/.x -> nowhere` is hidden, so rg 16 drops it without `--hidden`. `d_dir` is flat, so
        // `--sort=none` takes the small-tree sequential fallback; unsorted-pool coverage is on the
        // multi-directory `n` tree in the `--files -L` test below.
        let has_sym = t_link_file("nowhere", &t_host_join(&d_dir, ".x")).unwrap();
        let sym_checks_ok = if has_sym {
            let (o_dangle, out_dangle) = t_walk_result(
                &d_dir,
                &[
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let (o_raw, out_raw) = t_walk_result(
                &d_dir,
                &[
                    "--no-ignore".to_string(),
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let (o_hidden, _out_hidden) = t_walk_result(
                &d_dir,
                &[
                    "-L".to_string(),
                    "--hidden".to_string(),
                    "--sort=path".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let (o_nf2, out_nf2) =
                t_walk_result(&d_dir, &["--sort=path".to_string(), "plain".to_string()]).unwrap();
            let root_t = os::temp_dir("/tmp", "b2_hgrep_v015_dangling_t").unwrap();
            let _later = Defer(|| {
                let _ok = (|| -> Result<bool, sys::IoError> {
                    sys::Fs::remove_tree(&root_t)?;
                    Ok(true)
                })()
                .unwrap_or(false);
            });
            // Isolate each type-filter case: `dt` has only `.x` and `y` (so `-t py` keeps nothing),
            // `dt_hid` owns `.hidden.py` (positive `-t py` keeps hidden entries), and `dt_vis` owns
            // `z.py` (so `-t py` diagnoses it without `.hidden.py`, and `-T py` suppresses it).
            let dt = t_host_join(&root_t, "d");
            sys::Fs::make_dir_all(&dt).unwrap();
            let _ = t_link_file("nowhere", &t_host_join(&dt, ".x")).unwrap();
            let _ = t_link_file("nowhere", &t_host_join(&dt, "y")).unwrap();
            let (o_typed, _out_typed) = t_walk_result(
                &dt,
                &[
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "-t".to_string(),
                    "py".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let (o_typed_neg, _out_typed_neg) = t_walk_result(
                &dt,
                &[
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "-T".to_string(),
                    "py".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let dt_hid = t_host_join(&root_t, "hid");
            sys::Fs::make_dir_all(&dt_hid).unwrap();
            let _ = t_link_file("nowhere", &t_host_join(&dt_hid, ".hidden.py")).unwrap();
            let (o_typed_hid, _out_typed_hid) = t_walk_result(
                &dt_hid,
                &[
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "-t".to_string(),
                    "py".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let dt_vis = t_host_join(&root_t, "vis");
            sys::Fs::make_dir_all(&dt_vis).unwrap();
            let _ = t_link_file("nowhere", &t_host_join(&dt_vis, "z.py")).unwrap();
            let (o_typed2, _out_typed2) = t_walk_result(
                &dt_vis,
                &[
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "-t".to_string(),
                    "py".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let (o_typed_neg_supp, _out_typed_neg_supp) = t_walk_result(
                &dt_vis,
                &[
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "-T".to_string(),
                    "py".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let dt_git = t_host_join(&root_t, "git");
            sys::Fs::make_dir_all(&t_host_join(&dt_git, ".git")).unwrap();
            sys::Fs::write(
                &t_host_join(&dt_git, ".gitignore"),
                "ignored.py\n".as_bytes(),
            )
            .unwrap();
            let _ = t_link_file("nowhere", &t_host_join(&dt_git, "ignored.py")).unwrap();
            let (o_ig, _out_ig) = t_walk_result(
                &dt_git,
                &[
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let (o_ig_typed, _out_ig_typed) = t_walk_result(
                &dt_git,
                &[
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "-t".to_string(),
                    "py".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let (o_ig_raw, _out_ig_raw) = t_walk_result(
                &dt_git,
                &[
                    "-L".to_string(),
                    "--no-ignore".to_string(),
                    "--sort=path".to_string(),
                    "plain".to_string(),
                ],
            )
            .unwrap();
            let (_m_ig_glob, e_ig_glob, _t_ig_glob, _out_ig_glob) = run_par_dir(
                &dt_git,
                &argv_opts(&[
                    "-L".to_string(),
                    "--sort=path".to_string(),
                    "-g".to_string(),
                    "*.py".to_string(),
                    "plain".to_string(),
                ])
                .unwrap(),
                false,
                2,
            )
            .unwrap();
            // `--no-ignore` keeps `.gitignore` from masking `ignored.py`, so `!e_ig_glob_neg`
            // proves the negative glob itself excludes the dangling link.
            let (_m_ig_glob_neg, e_ig_glob_neg, _t_ig_glob_neg, _out_ig_glob_neg) = run_par_dir(
                &dt_git,
                &argv_opts(&[
                    "-L".to_string(),
                    "--no-ignore".to_string(),
                    "--sort=path".to_string(),
                    "-g".to_string(),
                    "!ignored.py".to_string(),
                    "plain".to_string(),
                ])
                .unwrap(),
                false,
                2,
            )
            .unwrap();
            !o_dangle.had_error
                && o_dangle.matched
                && out_dangle.contains("plain.txt:plain\n")
                && !out_dangle.contains(".ok")
                && !o_raw.had_error
                && !out_raw.contains(".ok")
                && o_hidden.had_error
                && !o_nf2.had_error
                && o_nf2.matched
                && !out_nf2.contains(".ok")
                && !o_typed.had_error
                && o_typed_hid.had_error
                && o_typed2.had_error
                && o_typed_neg.had_error
                && !o_typed_neg_supp.had_error
                && !o_ig.had_error
                && !o_ig_typed.had_error
                && o_ig_raw.had_error
                && e_ig_glob
                && !e_ig_glob_neg
        } else {
            true
        };
        assert!(sym_checks_ok);
    };
}

/// Non-overlapping occurrences of `needle` in `hay`, so a diagnostic can be pinned to exactly once.
pub fn filtered_count(hay: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let mut n: usize = 0;
    let mut at: usize = 0;
    while at + needle.len() <= hay.len() {
        if &hay[at..at + needle.len()] == needle {
            n += 1;
            at += needle.len();
        } else {
            at += 1;
        }
    }
    n
}

#[test]
fn v0_1_5_files_l_diagnoses_a_dangling_link_once_on_stderr_and_never_lists_it() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic", "Stdio.Capture"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_files_dangling").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // `f` is flat (the sequential fallback re-walks it); `n` has a subdirectory, so its
        // root-level links hit `seed_listed_root` and `n/sub` links hit `run_unsorted_worker`.
        let f = t_host_join(&root, "f");
        let n = t_host_join(&root, "n");
        sys::Fs::make_dir_all(&f).unwrap();
        sys::Fs::make_dir_all(&t_host_join(&n, "sub")).unwrap();
        sys::Fs::write(&t_host_join(&f, "plain.txt"), "plain\n".as_bytes()).unwrap();
        sys::Fs::write(&t_host_join(&f, ".ok"), "hidden\n".as_bytes()).unwrap();
        sys::Fs::write(&t_host_join(&n, "sub/plain.txt"), "plain\n".as_bytes()).unwrap();
        sys::Fs::write(&t_host_join(&n, "sub/.ok"), "hidden\n".as_bytes()).unwrap();
        let has_sym = t_link_file("nowhere", &t_host_join(&f, "y")).unwrap();
        let files_checks_ok = if has_sym {
            let _ = t_link_file("nowhere", &t_host_join(&f, ".x")).unwrap();
            let _ = t_link_file("nowhere", &t_host_join(&n, "y")).unwrap();
            let _ = t_link_file("nowhere", &t_host_join(&n, ".x")).unwrap();
            let _ = t_link_file("nowhere", &t_host_join(&n, "sub/y")).unwrap();
            let _ = t_link_file("nowhere", &t_host_join(&n, "sub/.x")).unwrap();
            let fy = t_host_join(&f, "y");
            let fx = t_host_join(&f, ".x");
            let ny = t_host_join(&n, "y");
            let nx = t_host_join(&n, ".x");
            let nsy = t_host_join(&n, "sub/y");
            let nsx = t_host_join(&n, "sub/.x");
            let y_msg = format!("{fy}: No such file or directory");
            let x_msg = format!("{fx}: No such file or directory");
            let ny_msg = format!("{ny}: No such file or directory");
            let nx_msg = format!("{nx}: No such file or directory");
            let sy_msg = format!("{nsy}: No such file or directory");
            let sx_msg = format!("{nsx}: No such file or directory");
            sys::StdioCapture::clear_stderr();
            let (o_f, out_f) = t_walk_result(
                &f,
                &[
                    "-L".to_string(),
                    "--files".to_string(),
                    "--sort=path".to_string(),
                ],
            )
            .unwrap();
            let err_f = sys::StdioCapture::stderr_text().unwrap();
            sys::StdioCapture::clear_stderr();
            let (o_fh, out_fh) = t_walk_result(
                &f,
                &[
                    "-L".to_string(),
                    "--files".to_string(),
                    "--hidden".to_string(),
                    "--sort=path".to_string(),
                ],
            )
            .unwrap();
            let err_fh = sys::StdioCapture::stderr_text().unwrap();
            sys::StdioCapture::clear_stderr();
            let (o_n, out_n) = t_walk_result(
                &n,
                &[
                    "-L".to_string(),
                    "--files".to_string(),
                    "--sort=path".to_string(),
                ],
            )
            .unwrap();
            let err_n = sys::StdioCapture::stderr_text().unwrap();
            sys::StdioCapture::clear_stderr();
            let (o_nh, out_nh) = t_walk_result(
                &n,
                &[
                    "-L".to_string(),
                    "--files".to_string(),
                    "--hidden".to_string(),
                    "--sort=path".to_string(),
                ],
            )
            .unwrap();
            let err_nh = sys::StdioCapture::stderr_text().unwrap();
            // `--sort=none` on `n` has a subdirectory, so it routes to `par_walk_unsorted_listed`
            // (exercising `seed_listed_root` on `n/y` and `run_unsorted_worker` on `n/sub/y`).
            sys::StdioCapture::clear_stderr();
            let (o_nu, out_nu) = t_walk_result(
                &n,
                &[
                    "-L".to_string(),
                    "--files".to_string(),
                    "--sort=none".to_string(),
                ],
            )
            .unwrap();
            let err_nu = sys::StdioCapture::stderr_text().unwrap();
            sys::StdioCapture::clear_stderr();
            let (o_nuh, out_nuh) = t_walk_result(
                &n,
                &[
                    "-L".to_string(),
                    "--files".to_string(),
                    "--hidden".to_string(),
                    "--sort=none".to_string(),
                ],
            )
            .unwrap();
            let err_nuh = sys::StdioCapture::stderr_text().unwrap();
            o_f.had_error
                && out_f.contains(&t_host_path("/plain.txt\n"))
                && filtered_count(&out_f, "\n") == 1
                && filtered_count(&err_f, &y_msg) == 1
                && filtered_count(&err_f, &x_msg) == 0
                && o_fh.had_error
                && out_fh.contains(&t_host_path("/plain.txt\n"))
                && out_fh.contains(&t_host_path("/.ok\n"))
                && filtered_count(&out_fh, "\n") == 2
                && filtered_count(&err_fh, &y_msg) == 1
                && filtered_count(&err_fh, &x_msg) == 1
                && o_n.had_error
                && out_n.contains(&t_host_path("/sub/plain.txt\n"))
                && filtered_count(&out_n, "\n") == 1
                && filtered_count(&err_n, &ny_msg) == 1
                && filtered_count(&err_n, &nx_msg) == 0
                && filtered_count(&err_n, &sy_msg) == 1
                && filtered_count(&err_n, &sx_msg) == 0
                && o_nh.had_error
                && out_nh.contains(&t_host_path("/sub/plain.txt\n"))
                && out_nh.contains(&t_host_path("/sub/.ok\n"))
                && filtered_count(&out_nh, "\n") == 2
                && filtered_count(&err_nh, &ny_msg) == 1
                && filtered_count(&err_nh, &nx_msg) == 1
                && filtered_count(&err_nh, &sy_msg) == 1
                && filtered_count(&err_nh, &sx_msg) == 1
                && o_nu.had_error
                && out_nu.contains(&t_host_path("/sub/plain.txt\n"))
                && filtered_count(&out_nu, "\n") == 1
                && filtered_count(&err_nu, &ny_msg) == 1
                && filtered_count(&err_nu, &nx_msg) == 0
                && filtered_count(&err_nu, &sy_msg) == 1
                && filtered_count(&err_nu, &sx_msg) == 0
                && o_nuh.had_error
                && out_nuh.contains(&t_host_path("/sub/plain.txt\n"))
                && out_nuh.contains(&t_host_path("/sub/.ok\n"))
                && filtered_count(&out_nuh, "\n") == 2
                && filtered_count(&err_nuh, &ny_msg) == 1
                && filtered_count(&err_nuh, &nx_msg) == 1
                && filtered_count(&err_nuh, &sy_msg) == 1
                && filtered_count(&err_nuh, &sx_msg) == 1
        } else {
            let (o_plain, out_plain) = t_walk_result(
                &f,
                &[
                    "-L".to_string(),
                    "--files".to_string(),
                    "--sort=path".to_string(),
                ],
            )
            .unwrap();
            !o_plain.had_error && out_plain.contains(&t_host_path("/plain.txt\n"))
        };
        assert!(files_checks_ok);
    };
}

#[test]
fn v0_1_5_walked_large_file_b3_and_a1_b3_separators_match_a_direct_file_byte_for_byte() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_ctx").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = flags_big_file(&root).unwrap();
        let st = sys::Fs::stat(&p).unwrap();
        assert!(st.len > 400 * 1024);
        let (done_b, walked_b, _tb) = flags_walk(
            &root,
            &["-H".to_string(), "-B3".to_string(), "MATCH".to_string()],
        )
        .unwrap();
        assert!(done_b);
        let (_hb, direct_b) = t_search(
            &p,
            &["-H".to_string(), "-B3".to_string(), "MATCH".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert_eq!(walked_b, direct_b);
        let (done_a, walked_a, _ta) = flags_walk(
            &root,
            &[
                "-H".to_string(),
                "-A1".to_string(),
                "-B3".to_string(),
                "MATCH".to_string(),
            ],
        )
        .unwrap();
        assert!(done_a);
        let (_ha, direct_a) = t_search(
            &p,
            &[
                "-H".to_string(),
                "-A1".to_string(),
                "-B3".to_string(),
                "MATCH".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert_eq!(walked_a, direct_a);
        assert_eq!(
            text::count(&walked_b, "--\n"),
            text::count(&direct_b, "--\n")
        );
    };
}

#[test]
fn v0_1_5_cli_1_liners_hidden_help_no_bogus_debug_hint_invert_probe_flags() {
    assert!(HELP_TEXT.contains("-., --hidden"));
    assert!(!HELP_TEXT.contains("-.  --hidden"));
    assert!(!HELP_TEXT.contains("--debug"));
    let paint = Paint {
        path: path_bytes(b"p"),
        field_sep: FieldSep {
            custom: true,
            bytes: path_bytes(b":"),
        },
        ctx_field_sep: FieldSep {
            custom: true,
            bytes: path_bytes(b"-"),
        },
        fmt: fmt_for(&Options::new(), false),
        json: false,
        only_matching: false,
        heading: false,
        invert: true,
        query: "q".to_string(),
        no_unicode: true,
        replace: None,
        raw_path: Vec::new(),
        vimgrep: false,
        ctx_sep_on: true,
        ctx_sep: "--".to_string(),
        with_filename: false,
        word: false,
        ignore_case: false,
        fixed: false,
        patterns: Vec::new(),
    };
    let probe = make_inv_probe_opts(&paint);
    assert!(probe.no_unicode);
}

/// The `st_dev` of `path`, or `None` when it cannot be stat'ed.
pub fn traversal_dev(path: &str) -> Option<usize> {
    (|| -> Result<Option<usize>, os::Errno> {
        let st = os::lstat(path)?;
        Ok(Some(sys::stat_dev(st)))
    })()
    .unwrap_or(None)
}

#[test]
fn one_file_system_stops_at_a_child_directory_whose_st_dev_differs_from_the_root_s() {
    {
        let mut boundary = false;
        if let Some(r) = traversal_dev("/dev")
            && let Some(c) = traversal_dev("/dev/pts")
            && r != c
        {
            boundary = true;
        }
        let mut plain = walker::raw_options(&["/dev".to_string()]);
        plain.max_depth = Some(2);
        let mut crossed = walker::raw_options(&["/dev".to_string()]);
        crossed.one_file_system = true;
        crossed.max_depth = Some(2);
        if !boundary {
            // /dev/pts is not a separate mount on this host (macOS has none), so -x has nothing
            // to stop and must answer exactly what the plain walk does.
            assert_eq!(
                traversal_crosses_pts(&mut crossed),
                traversal_crosses_pts(&mut plain)
            );
            return;
        }
        assert!(!traversal_crosses_pts(&mut crossed));
        // Without the flag the same walk does cross, so the boundary stopped it.
        assert!(traversal_crosses_pts(&mut plain));
    };
}

/// Whether a raw walk of `/dev` at depth 2 yields any entry under the `/dev/pts` mount.
pub fn traversal_crosses_pts(opts: &mut walker::RawOptions) -> bool {
    let mut w = walker::RawWalk::new(opts.clone());
    loop {
        match w.next() {
            Some(e) => {
                if from_utf8_lossy(&e.rel[..]).starts_with("pts/") {
                    return true;
                }
            }
            None => {
                return false;
            }
        }
    }
}

#[test]
fn no_ignore_files_drops_ignore_file_rules_the_default_applies_and_folds_them() {
    {
        let root = t_fresh("b2_hgrep_no_ignore_files").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, ".git")).unwrap();
        sys::Fs::write(&path::join(&root, "custom.txt"), &traversal_bytes("x")).unwrap();
        sys::Fs::write(&path::join(&root, "CUSTOM.TXT"), &traversal_bytes("x")).unwrap();
        let croot = walker::new_cstr(root.as_bytes());
        let dir = open_dir_cstr(&croot, true).unwrap();

        let dots = walker::DirMeta {
            local_git: Some(sys::FileKind::Dir),
            has_gitignore: false,
            has_ignore: false,
            has_rgignore: false,
            has_fdignore: false,
        };
        let mut e1: Vec<String> = Vec::new();
        let mut keep = walker::build_root_ignore_options(
            &croot[..],
            &dir,
            dots,
            walker::GitIgnorePolicy::RepoOnly,
            None,
            walker::IgnoreOptions::default(),
            &mut e1,
        );
        let rule_bytes = traversal_bytes("custom.txt\n");
        keep.add_custom_ignore_bytes(b"", &rule_bytes[..]);
        assert!(keep.custom.has_any_rules());
        let mut folded_opts = walker::IgnoreOptions::default();
        folded_opts.ignore_file_case_insensitive = true;
        let mut e2: Vec<String> = Vec::new();
        let mut folded = walker::build_root_ignore_options(
            &croot[..],
            &dir,
            dots,
            walker::GitIgnorePolicy::RepoOnly,
            None,
            folded_opts,
            &mut e2,
        );
        let rule_fold = traversal_bytes("custom.txt\n");
        folded.add_custom_ignore_bytes(b"", &rule_fold[..]);
        let mut s2 = walker::EntryScratch::new();
        // The folded custom rule hides both spellings.
        assert!(matches!(
            folded.entry_verdict(
                &walker::DirIgnore::root(true),
                b"",
                b"CUSTOM.TXT",
                walker::EntryKind::File,
                &mut s2
            ),
            Some(true)
        ));
        let mut off_opts = walker::IgnoreOptions::default();
        off_opts.no_ignore_files = true;
        let mut e3: Vec<String> = Vec::new();
        let mut off = walker::build_root_ignore_options(
            &croot[..],
            &dir,
            dots,
            walker::GitIgnorePolicy::RepoOnly,
            None,
            off_opts,
            &mut e3,
        );
        let rule_off = traversal_bytes("custom.txt\n");
        off.add_custom_ignore_bytes(b"", &rule_off[..]);
        assert!(!off.custom.has_any_rules());
        let mut s3 = walker::EntryScratch::new();
        assert!(
            off.entry_verdict(
                &walker::DirIgnore::root(true),
                b"",
                b"custom.txt",
                walker::EntryKind::File,
                &mut s3
            )
            .is_none()
        );
    };
}

#[test]
fn the_sorted_walker_s_ignore_snapshots_come_from_the_one_walk_digbank_nested_gitignore_at_j_4() {
    {
        let _layers = layers(&["W15Env", "Tasks.Deterministic", "Stdio.Capture"]);
        let root = t_fresh("b2_hgrep_digbank_share").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, ".git")).unwrap();
        sys::Fs::make_dir_all(&path::join(&root, "sub")).unwrap();
        sys::Fs::write(
            &path::join(&root, ".gitignore"),
            &traversal_bytes("*.log\n"),
        )
        .unwrap();
        sys::Fs::write(
            &path::join(&root, "sub/.gitignore"),
            &traversal_bytes("!keep.log\n"),
        )
        .unwrap();
        sys::Fs::write(&path::join(&root, "a.log"), &traversal_bytes("HIT a\n")).unwrap();
        sys::Fs::write(
            &path::join(&root, "sub/keep.log"),
            &traversal_bytes("HIT keep\n"),
        )
        .unwrap();
        sys::Fs::write(&path::join(&root, "sub/b.log"), &traversal_bytes("HIT b\n")).unwrap();
        let (m, e, out) = t_parallel_walk(
            &root.clone(),
            &argv_opts(&[
                "--sort=path".to_string(),
                "-j".to_string(),
                "4".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            4,
        )
        .unwrap();
        assert!(m && !e);
        assert!(out.contains(&t_host_path("sub/keep.log")));
        assert!(!out.contains("a.log") && !out.contains(&t_host_path("sub/b.log")));
        // The bank itself is `walk.DigBank`: one publish/take round trip hands the rules back.
        let mut bank = walker::DigBank::new();
        let ig = walker::DirIgnore::root(true);
        let id = bank.publish(ig.clone_state(), 1);
        assert_eq!(bank.live_slots(), 1);
        let _taken = bank.take(id);
        assert_eq!(bank.live_slots(), 0);
    };
}

/// Runs one real `bgrep` walk of `root` at `workers` and returns whether it printed `probe`
/// (an absolute path under a separate mount).
pub fn traversal_walk_prints(
    root: &str,
    argv: &[String],
    workers: usize,
    probe: &str,
) -> Result<bool, Failure> {
    let opts = argv_opts(argv)?;
    let mut totals = Totals {
        searches: 0,
        matched_files: 0,
        bytes: 0,
        lines: 0,
        matches: 0,
        ..Totals::default()
    };
    let mut sink = Vec::with_capacity(4096);
    let mut ctx = Ctx::new(0, 0);
    let excludes = walk_excludes(&opts.globs);
    let _out = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        None,
        &excludes[..],
        &opts,
        &Engine::new(&opts)?,
        false,
        workers,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok(text::contains(&to_str(&sink)?, probe))
}

#[test]
fn one_file_system_skips_a_mount_boundary_in_every_search_walker_seq_sorted_unsorted() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        // A real mount boundary: on Linux `/dev/shm` is a tmpfs whose `st_dev` differs from `/dev`'s.
        let mut boundary = false;
        if let Some(rd) = traversal_dev("/dev")
            && let Some(cd) = traversal_dev("/dev/shm")
        {
            boundary = rd != cd;
        }
        if !boundary {
            return;
        }
        let probe = format!(
            "/dev/shm/b2_hgrep_one_fs_probe_{}_{}",
            perf::thread_id(),
            perf::now_ns()
        );
        sys::Fs::write(&probe, "needle\n".as_bytes()).unwrap();
        let _later = Defer(|| {
            let _ = sys::Fs::remove(&probe);
        });
        // Without the flag the sequential walker does cross the mount, so the skips below mean something.
        assert!(traversal_walk_prints("/dev", &["--files".to_string()], 1, &probe).unwrap());
        // Sequential (`-j 1`), the sorted parallel walker, the listed unsorted walker, and the fast
        // unsorted walker each stop at a child directory whose `st_dev` differs from its parent's.
        assert!(
            !traversal_walk_prints(
                "/dev",
                &["--files".to_string(), "--one-file-system".to_string()],
                1,
                &probe
            )
            .unwrap()
        );
        assert!(
            !traversal_walk_prints(
                "/dev",
                &[
                    "--files".to_string(),
                    "--one-file-system".to_string(),
                    "--sort=path".to_string()
                ],
                2,
                &probe
            )
            .unwrap()
        );
        assert!(
            !traversal_walk_prints(
                "/dev",
                &["--files".to_string(), "--one-file-system".to_string()],
                2,
                &probe
            )
            .unwrap()
        );
        assert!(
            !traversal_walk_prints(
                "/dev",
                &[
                    "--files".to_string(),
                    "--one-file-system".to_string(),
                    "--no-ignore".to_string()
                ],
                2,
                &probe
            )
            .unwrap()
        );
    };
}

pub fn bgrep_win_set_hidden(path: &str) -> bool {
    if os::target_os() == 2 {
        let mut cmd = sys::command("attrib");
        sys::arg(&mut cmd, "+h");
        sys::arg(&mut cmd, path);
        match (|| -> Result<bool, Failure> {
            let _o = sys::Process::run(&cmd)?;
            Ok(true)
        })() {
            Ok(v) => v,
            Err(Failure::Io(sys::IoError { .. })) => false,
            Err(e) => panic!("{e:?}"),
        }
    } else {
        false
    }
}

pub fn bgrep_only_plain_hit(s: &str) -> bool {
    s.contains("NEEDLE plain")
        && !s.contains("NEEDLE secret")
        && !s.contains("NEEDLE inside")
        && !s.contains("NEEDLE ignored")
}

#[test]
fn windows_bgrep_hides_file_attribute_hidden_files_and_dirs_by_default_shows_with_h_while_honoring_gitignore_and_keeps_explicit_hidden_roots()
 {
    {
        let _layers = layers(&["W15Env", "Tasks.Deterministic", "Stdio.Capture"]);
        let win_ok = if os::target_os() == 2 {
            let root = t_fresh("b2_hgrep_win_hidden").unwrap();
            let _later = Defer(|| {
                t_cleanup(&root);
            });
            let hdir_p = path::join(&root, "hdir");
            let secret_p = path::join(&root, "secret.txt");
            let ign_p = path::join(&root, "ign_secret.log");
            let gi_p = path::join(&root, ".gitignore");
            sys::Fs::make_dir_all(&path::join(&root, ".git")).unwrap();
            sys::Fs::make_dir_all(&hdir_p).unwrap();
            sys::Fs::write(&gi_p, &traversal_bytes("*.log\n")).unwrap();
            sys::Fs::write(
                &path::join(&root, "plain.txt"),
                &traversal_bytes("NEEDLE plain\n"),
            )
            .unwrap();
            sys::Fs::write(&secret_p, &traversal_bytes("NEEDLE secret\n")).unwrap();
            sys::Fs::write(&ign_p, &traversal_bytes("NEEDLE ignored\n")).unwrap();
            sys::Fs::write(
                &path::join(&hdir_p, "inside.txt"),
                &traversal_bytes("NEEDLE inside\n"),
            )
            .unwrap();
            let (s1, s2, s3, s4) = {
                (
                    bgrep_win_set_hidden(&secret_p),
                    bgrep_win_set_hidden(&hdir_p),
                    bgrep_win_set_hidden(&ign_p),
                    bgrep_win_set_hidden(&gi_p),
                )
            };
            // Default (seq -j 1, sorted -j 2, unsorted -j 2): only plain.txt matches.
            let (_m1, e1, out_seq) = t_parallel_walk(
                &root.clone(),
                &argv_opts(&["-j".to_string(), "1".to_string(), "NEEDLE".to_string()]).unwrap(),
                1,
            )
            .unwrap();
            let (_m2, e2, out_sort) = t_parallel_walk(
                &root.clone(),
                &argv_opts(&[
                    "--sort=path".to_string(),
                    "-j".to_string(),
                    "2".to_string(),
                    "NEEDLE".to_string(),
                ])
                .unwrap(),
                2,
            )
            .unwrap();
            let (_m3, e3, out_uns) = t_parallel_walk(
                &root.clone(),
                &argv_opts(&["-j".to_string(), "2".to_string(), "NEEDLE".to_string()]).unwrap(),
                2,
            )
            .unwrap();
            // --no-ignore alone (fast_no_ig path): STILL hides secret.txt and hdir/inside.txt!
            let (_m4, e4, out_noig) = t_parallel_walk(
                &root.clone(),
                &argv_opts(&[
                    "--no-ignore".to_string(),
                    "-j".to_string(),
                    "2".to_string(),
                    "NEEDLE".to_string(),
                ])
                .unwrap(),
                2,
            )
            .unwrap();
            // --hidden alone: shows secret.txt and hdir/inside.txt, STILL honors .gitignore (*.log)!
            let (_m5, e5, out_hid) = t_parallel_walk(
                &root.clone(),
                &argv_opts(&[
                    "--hidden".to_string(),
                    "--sort=path".to_string(),
                    "-j".to_string(),
                    "2".to_string(),
                    "NEEDLE".to_string(),
                ])
                .unwrap(),
                2,
            )
            .unwrap();
            // --hidden --no-ignore: shows all four.
            let (_m6, e6, out_hi) = t_parallel_walk(
                &root.clone(),
                &argv_opts(&[
                    "--hidden".to_string(),
                    "--no-ignore".to_string(),
                    "-j".to_string(),
                    "2".to_string(),
                    "NEEDLE".to_string(),
                ])
                .unwrap(),
                2,
            )
            .unwrap();
            // Explicit hidden root (depth == 0): still searches inside.txt!
            let (_m7, e7, out_root) = t_parallel_walk(
                &hdir_p.clone(),
                &argv_opts(&["-j".to_string(), "2".to_string(), "NEEDLE".to_string()]).unwrap(),
                2,
            )
            .unwrap();
            s1 && s2
                && s3
                && s4
                && !e1
                && !e2
                && !e3
                && !e4
                && !e5
                && !e6
                && !e7
                && bgrep_only_plain_hit(&out_seq)
                && bgrep_only_plain_hit(&out_sort)
                && bgrep_only_plain_hit(&out_uns)
                && bgrep_only_plain_hit(&out_noig)
                && out_hid.contains("NEEDLE plain")
                && out_hid.contains("NEEDLE secret")
                && out_hid.contains("NEEDLE inside")
                && !out_hid.contains("NEEDLE ignored")
                && out_hi.contains("NEEDLE plain")
                && out_hi.contains("NEEDLE secret")
                && out_hi.contains("NEEDLE inside")
                && out_hi.contains("NEEDLE ignored")
                && out_root.contains("NEEDLE inside")
        } else {
            true
        };
        assert!(win_ok);
    };
}

#[test]
fn v0_1_6_path_separator_unescapes_c_escapes_and_measures_unescaped_bytes() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        assert_eq!(
            stream_sep(
                &t_opts(&[
                    "--path-separator".to_string(),
                    "\\t".to_string(),
                    "x".to_string()
                ])
                .unwrap()
            ),
            "\t"
        );
        assert_eq!(
            stream_sep(
                &t_opts(&[
                    "--path-separator".to_string(),
                    "\\n".to_string(),
                    "x".to_string()
                ])
                .unwrap()
            ),
            "\n"
        );
        assert_eq!(
            stream_sep(
                &t_opts(&[
                    "--path-separator".to_string(),
                    "\\r".to_string(),
                    "x".to_string()
                ])
                .unwrap()
            ),
            "\r"
        );
        assert_eq!(
            stream_sep(
                &t_opts(&[
                    "--path-separator".to_string(),
                    "\\\\".to_string(),
                    "x".to_string()
                ])
                .unwrap()
            ),
            "\\"
        );
        assert_eq!(
            stream_sep(
                &t_opts(&[
                    "--path-separator".to_string(),
                    "\\x41".to_string(),
                    "x".to_string()
                ])
                .unwrap()
            ),
            "A"
        );
        assert_eq!(
            stream_sep(
                &t_opts(&[
                    "--path-separator".to_string(),
                    "?".to_string(),
                    "x".to_string()
                ])
                .unwrap()
            ),
            "?"
        );
        // `\0` and `\x00` name the one-byte NUL separator; the empty value unsets it.
        let nul_sep = stream_sep(
            &t_opts(&[
                "--path-separator".to_string(),
                "\\x00".to_string(),
                "x".to_string(),
            ])
            .unwrap(),
        );
        assert!(nul_sep.len() == 1 && nul_sep.as_bytes()[0] == 0);
        let o_none = t_opts(&[
            "--path-separator".to_string(),
            String::new(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_none.path_separator.is_none());
        // Unknown escapes stay literal, so they are more than one byte and are refused (rg: 2..4).
        assert!(t_parse_fails(&[
            "--path-separator".to_string(),
            "\\a".to_string(),
            "x".to_string()
        ]));
        assert!(t_parse_fails(&[
            "--path-separator".to_string(),
            "\\xZZ".to_string(),
            "x".to_string()
        ]));
        assert!(t_parse_fails(&[
            "--path-separator".to_string(),
            "ab".to_string(),
            "x".to_string()
        ]));
        assert!(t_parse_fails(&[
            "--path-separator".to_string(),
            "é".to_string(),
            "x".to_string()
        ]));
        // Every `/` in a printed path becomes the escape's byte.
        let tab = t_opts(&[
            "--path-separator".to_string(),
            "\\t".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert_eq!(stream_sep(&tab), "\t");
        assert_eq!(
            shown_path_in(
                path::host_flavor(),
                "d1/sub/f.txt".as_bytes(),
                tab.path_separator
            ),
            "d1\tsub\tf.txt"
        );
        // A byte at or above 0x80 is refused: a Blood str holds valid UTF-8 only, so it can never
        // be widened silently into the two-byte scalar of the same value.
        assert!(t_parse_fails(&[
            "--path-separator".to_string(),
            "\\x80".to_string(),
            "x".to_string()
        ]));
        assert!(t_parse_fails(&[
            "--path-separator".to_string(),
            "\\xff".to_string(),
            "x".to_string()
        ]));
    };
}

/// Concatenates `parts`, terminating each with `term` (a NUL for `--null-data` records).
pub fn join_records(parts: &[String], term: u8) -> String {
    let mut b = Vec::with_capacity(64);
    for p in parts {
        b.extend_from_slice(p.as_bytes());
        b.push(term);
    }
    from_utf8_lossy(&b[..])
}

/// Creates the directory link `link -> target` (`ln -s` on POSIX, a junction on Windows).
/// An 135_594-byte `--null-data` file: a 65_530-byte record, then a 70_000-byte record that
/// crosses two `READ_BLOCK` boundaries, then the short records `alpha` through `omega`.
pub fn stream_null_fixture(root: &str, name: &str) -> Result<String, sys::IoError> {
    let mut v = vec![65; 65530];
    v.push(0);
    let big = vec![66; 70000];
    v.extend_from_slice(&big[..]);
    v.push(0);
    let tail = join_records(
        &[
            "alpha".to_string(),
            "hit one".to_string(),
            "beta".to_string(),
            "hit two".to_string(),
            "gamma\nwith newline".to_string(),
            "hit three".to_string(),
            "omega".to_string(),
        ],
        0,
    );
    let tb = tail.as_bytes().to_vec();
    v.extend_from_slice(&tb[..]);
    let p = t_host_join(root, name);
    sys::Fs::write(&p, &v)?;
    Ok(p.clone())
}

/// Whether `-C 2`, `-B 2`, and `--passthru` all miss `match` in the explicit binary `path`.
pub fn stream_binary_miss(path: &str) -> Result<bool, Failure> {
    let (h_c, o_c) = t_search(
        path,
        &["-C".to_string(), "2".to_string(), "match".to_string()],
        PathOrigin::Explicit,
    )?;
    let (h_b, o_b) = t_search(
        path,
        &["-B".to_string(), "2".to_string(), "match".to_string()],
        PathOrigin::Explicit,
    )?;
    let (h_p, o_p) = t_search(
        path,
        &["--passthru".to_string(), "match".to_string()],
        PathOrigin::Explicit,
    )?;
    Ok(!h_c.matched
        && o_c.is_empty()
        && !h_b.matched
        && o_b.is_empty()
        && !h_p.matched
        && o_p.is_empty())
}

/// Whether `-C 2`, `-B 2`, and `--passthru` all report `binary file matches` for `path`.
pub fn stream_binary_hit(path: &str) -> Result<bool, Failure> {
    let (h_c, o_c) = t_search(
        path,
        &["-C".to_string(), "2".to_string(), "match".to_string()],
        PathOrigin::Explicit,
    )?;
    let (h_b, o_b) = t_search(
        path,
        &["-B".to_string(), "2".to_string(), "match".to_string()],
        PathOrigin::Explicit,
    )?;
    let (h_p, o_p) = t_search(
        path,
        &["--passthru".to_string(), "match".to_string()],
        PathOrigin::Explicit,
    )?;
    Ok(h_c.matched
        && o_c.contains("binary file matches")
        && h_b.matched
        && o_b.contains("binary file matches")
        && h_p.matched
        && o_p.contains("binary file matches"))
}

#[test]
fn p0_z_refuses_a_fifo_root_as_not_a_regular_file_instead_of_blocking() {
    {
        let root = t_fresh("b2_hgrep_v016_fifo").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        if os::windows() {
            return;
        }
        let fifo = t_host_join(&root, "p.gz");
        assert!(t_mkfifo(&fifo));
        // A real FIFO with no writer: the non-blocking open plus `fstat` must answer at once,
        // never decoding a pipe (which would block forever).
        let o = t_opts(&["-z".to_string(), "needle".to_string()]).unwrap();
        let e = Engine::new(&o).unwrap();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let code = match (|| -> Result<i32, SearchError> {
            let _h = search_compressed_path(
                fifo.as_bytes(),
                &o,
                &e,
                false,
                Shape::Plain,
                &mut sink,
                &mut ctx,
                SinkMode::Buffer,
            )?;
            Ok(-1)
        })() {
            Ok(v) => v,
            Err(SearchError::Errno(os::Errno { code })) => code,
            Err(SearchError::NotFound(NotFound)) => -2,
        };
        assert_eq!(code, ZIP_ERR_NOT_REGULAR);
        assert_eq!(zip_err_message(code), "not a regular file");
        assert_eq!(
            fmt_errno_msg(fifo.as_bytes(), code),
            format!("hgrep: {fifo}: not a regular file")
        );
    };
}

#[test]
fn p1_a_symlinked_directory_root_walks_at_1_2_and_4_workers_unsorted_sorted_files_d_1() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_v016_symroot").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let d = t_host_join(&root, "d");
        sys::Fs::make_dir_all(&t_host_join(&d, "sub")).unwrap();
        sys::Fs::write(&t_host_join(&d, "a"), "hi\n".as_bytes()).unwrap();
        sys::Fs::write(&t_host_join(&d, "sub/b"), "hi\n".as_bytes()).unwrap();
        if os::windows() {
            return;
        }
        let l = t_host_join(&root, "l");
        assert!(walk_link_symlink(&d, &l));
        let pa = t_host_join(&l, "a");
        let pb = t_host_join(&l, "sub/b");
        // Every worker count reaches both files under the symlink (the root batch must follow it).
        let (m1, e1, out1) = t_parallel_walk(&l, &t_opts(&["hi".to_string()]).unwrap(), 1).unwrap();
        assert!(m1 && !e1 && out1.contains(&pa) && out1.contains(&pb));
        let (m2, e2, out2) = t_parallel_walk(&l, &t_opts(&["hi".to_string()]).unwrap(), 2).unwrap();
        assert!(m2 && !e2 && out2.contains(&pa) && out2.contains(&pb));
        let (m4, e4, out4) = t_parallel_walk(&l, &t_opts(&["hi".to_string()]).unwrap(), 4).unwrap();
        assert!(m4 && !e4 && out4.contains(&pa) && out4.contains(&pb));
        let (ms, es, outs) = t_parallel_walk(
            &l.clone(),
            &t_opts(&["--sort=path".to_string(), "hi".to_string()]).unwrap(),
            2,
        )
        .unwrap();
        assert!(ms && !es && outs.contains(&pa) && outs.contains(&pb));
        let (mf, ef, outf) =
            t_parallel_walk(&l.clone(), &t_opts(&["--files".to_string()]).unwrap(), 2).unwrap();
        assert!(mf && !ef && outf.contains(&pa) && outf.contains(&pb));
        // -d 1 lists the root's own file without opening `l` itself as a failed directory.
        let (md, ed, outd) = t_parallel_walk(
            &l,
            &t_opts(&["-d".to_string(), "1".to_string(), "hi".to_string()]).unwrap(),
            2,
        )
        .unwrap();
        assert!(md && !ed);
        assert!(outd.contains(&pa) && !outd.contains(&pb));
    };
}

#[test]
fn p1_u_m_limits_matches_not_the_single_coalesced_block() {
    let o2 = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-U".to_string(),
        "-m".to_string(),
        "2".to_string(),
        ".*\\n.*".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("aa\naaaaaa\nb\naaa foo", &o2).unwrap(),
        "aa\naaaaaa\nb\n"
    );
    let o1 = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-U".to_string(),
        "-m".to_string(),
        "1".to_string(),
        ".*\\n.*".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("aa\naaaaaa\nb\naaa foo", &o1).unwrap(),
        "aa\naaaaaa\n"
    );
}

#[test]
fn p1_s_matches_rg_16_0_0_across_i_i_x_comments_and_lu_only_uppercase() {
    assert!(!resolve_case(
        CaseMode::Smart,
        &["(?i)İ".to_string(), "a\\b".to_string()],
        false,
        RegexEngine::Default
    ));
    assert!(!resolve_case(
        CaseMode::Smart,
        &["(?i:FOO)bar".to_string()],
        false,
        RegexEngine::Default
    ));
    assert!(!resolve_case(
        CaseMode::Smart,
        &["(?i)(?m:BAR)".to_string(), "baz".to_string()],
        false,
        RegexEngine::Default
    ));
    assert!(resolve_case(
        CaseMode::Smart,
        &["(?x)foo\n# TODO\nbar".to_string()],
        false,
        RegexEngine::Default
    ));
    assert_eq!(
        whole_out(
            "A\n",
            &argv_opts(&[
                "-S".to_string(),
                "-e".to_string(),
                "(?i)İ".to_string(),
                "-e".to_string(),
                "a\\b".to_string(),
                "-I".to_string(),
                "-N".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "BAR\n",
            &argv_opts(&[
                "-S".to_string(),
                "-e".to_string(),
                "(?i)FOO".to_string(),
                "-e".to_string(),
                "bar".to_string(),
                "-I".to_string(),
                "-N".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "BAZ\n",
            &argv_opts(&[
                "-S".to_string(),
                "-e".to_string(),
                "(?i)(?m:BAR)".to_string(),
                "-e".to_string(),
                "baz".to_string(),
                "-I".to_string(),
                "-N".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "fooBAR\n",
            &argv_opts(&[
                "-S".to_string(),
                "(?i:FOO)bar".to_string(),
                "-I".to_string(),
                "-N".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "FOOBAR\n",
            &argv_opts(&[
                "-S".to_string(),
                "(?x)foo\n# TODO\nbar".to_string(),
                "-I".to_string(),
                "-N".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "FOOBAR\n"
    );
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-S".to_string(),
                "(?i)FOO".to_string(),
                "-I".to_string(),
                "-N".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            "BAR\n",
            &argv_opts(&[
                "-S".to_string(),
                "(?P<FOO>bar)".to_string(),
                "-I".to_string(),
                "-N".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "BAR\n"
    );
    assert_eq!(
        whole_out(
            "FOO\n",
            &argv_opts(&[
                "-S".to_string(),
                "\\bfoo\\b".to_string(),
                "-I".to_string(),
                "-N".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "FOO\n"
    );
    // Titlecase ǅ is Lt, not Lu, so it keeps folding on and `a` matches `A`.
    assert_eq!(
        whole_out(
            "A\n",
            &argv_opts(&[
                "-S".to_string(),
                "-e".to_string(),
                "(?i)ǅ".to_string(),
                "-e".to_string(),
                "a".to_string(),
                "-I".to_string(),
                "-N".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "A\n"
    );
}

#[test]
fn p0_z_refuses_a_suffix_less_fifo_through_search_one_seq_without_blocking() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_v016_fifo_nolit").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        if os::windows() {
            return;
        }
        let fifo = t_host_join(&root, "plain_pipe");
        assert!(t_mkfifo(&fifo));
        assert!(zip_file_is_compressed(fifo.as_bytes()));
        let opts = t_opts(&[
            "-z".to_string(),
            "--no-messages".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        let e = Engine::new(&opts).unwrap();
        let mut totals = Totals::default();
        let mut status = RunResult::default();
        let mut scratch = Vec::with_capacity(READ_BLOCK);
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let hit = search_one_seq(
            fifo.as_bytes(),
            &opts,
            &e,
            false,
            PathOrigin::Explicit,
            &mut totals,
            &mut status,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!hit && status.had_error);
    };
}

#[test]
fn p0_medium_600_kib_walked_j_1_and_2_mib_vimgrep_n_match_buffered_output() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_v016_vim_paths").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 1. 600 KiB explicit file (Load.Whole >= 512 KiB, workers > 1): must keep exact line/col.
        let med = t_host_join(&root, "med.txt");
        let mut filler = vec![98; 63];
        filler.push(10);
        let mut med_buf = Vec::with_capacity(620000);
        for _i in 0..9600 {
            med_buf.extend_from_slice(&filler[..]);
        }
        let hit_line = "xyz\n".as_bytes().to_vec();
        med_buf.extend_from_slice(&hit_line[..]);
        sys::Fs::write(&med, &med_buf).unwrap();
        let (hm, om) = t_search(
            &med,
            &[
                "--vimgrep".to_string(),
                "-j".to_string(),
                "4".to_string(),
                "y".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hm.matched && hm.matched_lines == 1);
        assert_eq!(om, format!("{med}:9601:2:xyz\n"));
        // 2. Walked < 256 KiB file under -j 1 (seq_walk .Whole -> search_slice_live).
        let wdir = t_host_join(&root, "wdir");
        sys::Fs::make_dir_all(&wdir).unwrap();
        let wf = t_host_join(&wdir, "small.txt");
        sys::Fs::write(&wf, "alpha\nabc\n".as_bytes()).unwrap();
        let (mw, ew, ow) = t_parallel_walk(
            &wdir,
            &t_opts(&["--vimgrep".to_string(), "b".to_string()]).unwrap(),
            1,
        )
        .unwrap();
        assert!(mw && !ew && ow == format!("{wf}:2:2:abc\n"));
        // 3. >= 2 MiB file with --vimgrep -N (par_pread_file keep_scan, not render_in_worker).
        let big = t_host_join(&root, "big.txt");
        let mut big_buf = Vec::with_capacity(2200000);
        for _i in 0..34000 {
            big_buf.extend_from_slice(&filler[..]);
        }
        big_buf.extend_from_slice(&hit_line[..]);
        sys::Fs::write(&big, &big_buf).unwrap();
        let (hb, ob) = t_search(
            &big,
            &[
                "--vimgrep".to_string(),
                "-N".to_string(),
                "-j".to_string(),
                "4".to_string(),
                "y".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(hb.matched && hb.matched_lines == 1);
        assert_eq!(ob, format!("{big}:2:xyz\n"));
    };
}

/// One raw filename's bytes as an owned buffer (argv words, expected output).
pub fn raw_path_b(s: &[u8]) -> Vec<u8> {
    path_bytes(s)
}

/// Writes `body` to `name` under the open directory `dir`.
pub fn raw_path_put(dir: &os::DirFd, name: &[u8], body: &[u8]) -> Result<(), os::Errno> {
    let fd = dir.open_at_bytes(name, os::O_WRONLY | os::O_CREAT | os::O_TRUNC, 420)?;

    os::write_all(&fd, body)?;
    Ok(())
}

/// Whether `hay` holds `needle` as a contiguous byte run.
pub fn raw_path_has(hay: &[u8], needle: &[u8]) -> bool {
    find_run(hay, 0, hay.len(), needle) < hay.len()
}

/// The base64 of `raw` in the standard alphabet ripgrep's JSON uses.
pub fn raw_path_b64(raw: &[u8]) -> String {
    let mut out = String::new();
    enc::push_base64(&mut out, raw, raw.len(), enc::Base64::Standard);
    out
}

/// One raw path `parent` + `/` + `leaf`.
pub fn raw_path_join(parent: &[u8], leaf: &[u8]) -> Vec<u8> {
    let mut out = path_bytes(parent);
    out.push(47);
    out.extend_from_slice(leaf);
    out
}

/// The first index where `a` and `b` differ, or `a.len` when one runs out first.
pub fn raw_path_diff(a: &[u8], b: &[u8]) -> usize {
    let n: usize = if a.len() < b.len() { a.len() } else { b.len() };
    let mut i: usize = 0;
    while i < n && a[i] == b[i] {
        i += 1;
    }
    i
}

/// Prints a search of `opts` over `path` (whose bytes are raw) into a fresh sink.
pub fn raw_path_search(path: &[u8], opts: &Options) -> Result<Vec<u8>, Failure> {
    let e = Engine::new(opts)?;
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let _hit = search_file(
        path,
        opts,
        &e,
        false,
        PathOrigin::Explicit,
        &mut scratch,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
    )?;
    Ok(sink)
}

#[test]
fn issue_118_an_explicit_non_utf_8_path_argument_opens_argv_and_prints_its_exact_bytes() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        if !os::linux() {
            return;
        }
        let root = os::temp_dir("/tmp", "b2_hgrep_i118_argv").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let dir = os::DirFd::open_dir(&root).unwrap();

        raw_path_put(&dir, b"caf\xe9.log", b"TARGET here\n").unwrap();
        let raw_path = raw_path_join(root.as_bytes(), b"caf\xe9.log");
        // The CLI path: lossy text words for the flag parser, exact bytes for the operand. The
        // run proves the operand resolved and opened (a lossy rewrite would hit ENOENT).
        let words: Vec<Vec<u8>> = vec![
            raw_path_b(b"--no-config"),
            raw_path_b(b"-H"),
            raw_path_b(b"TARGET"),
            raw_path.clone(),
        ];
        let r = run_with_args(
            &[
                "--no-config".to_string(),
                "-H".to_string(),
                "TARGET".to_string(),
                path_lossy(&raw_path[..]),
            ],
            &words,
        )
        .unwrap();
        let opened = r.matched && !r.had_error;
        assert!(opened);
        // The rendering pipeline over the same raw bytes: the path crosses unchanged.
        let mut o = Options::new();
        o.mode = Mode::Lines;
        o.with_filename = true;
        o.line_number = false;
        o.color = sys::ColorMode::Never;
        o.query = "TARGET".to_string();
        o.patterns = vec!["TARGET".to_string()];
        let got = raw_path_search(&raw_path[..], &o).unwrap();
        let mut want = raw_path.clone();
        want.extend_from_slice(b":TARGET here\n");
        let gl = got.len();
        let wl = want.len();
        assert_eq!(gl, wl);
        let at = raw_path_diff(&got[..], &want[..]);
        assert_eq!(at, gl);
    };
}

#[test]
fn issue_118_walked_non_utf_8_names_stay_distinct_in_l_and_files_0() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        if !os::linux() {
            return;
        }
        let root = os::temp_dir("/tmp", "b2_hgrep_i118_walk").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let dir = os::DirFd::open_dir(&root).unwrap();

        raw_path_put(&dir, b"a\xffb.txt", b"TARGET ff\n").unwrap();
        raw_path_put(&dir, b"a\xfeb.txt", b"TARGET fe\n").unwrap();
        raw_path_put(&dir, b"bad\xffname.txt", b"TARGET bad\n").unwrap();
        raw_path_put(&dir, b"caf\xe9.log", b"TARGET cafe\n").unwrap();
        raw_path_put(&dir, b"plain.txt", b"TARGET plain\n").unwrap();
        let root_b = path_bytes(root.as_bytes());
        // `--files -0`: one raw NUL-terminated name per walked file.
        let mut o = Options::new();
        o.mode = Mode::Files;
        o.null_sep = true;
        o.color = sys::ColorMode::Never;
        o.sort_mode = SortMode::None;
        let mut sink = Vec::new();
        let mut totals = Totals::default();
        let mut ctx = Ctx::new(0, 0);
        let e = Engine::new(&o).unwrap();
        let _out = par_search_dir(
            &root_b[..],
            RootPrefix::Keep,
            None,
            &[],
            &o,
            &e,
            false,
            1,
            SinkMode::Buffer,
            &mut totals,
            &mut sink,
            &mut ctx,
        )
        .unwrap();
        let names = &sink[..];
        let pair_names = raw_path_has(names, b"a\xffb.txt") && raw_path_has(names, b"a\xfeb.txt");
        assert!(pair_names);
        let rest_names =
            raw_path_has(names, b"bad\xffname.txt") && raw_path_has(names, b"caf\xe9.log");
        assert!(rest_names);
        // Never the lossy rewrite (U+FFFD), and all five files are distinct entries.
        let clean_names = !raw_path_has(names, b"\xef\xbf\xbd");
        assert!(clean_names);
        let five_names = bytes::count_byte(names, 0) == 5;
        assert!(five_names);
        // `-l`: only the matching names, raw bytes intact.
        let mut l = Options::new();
        l.mode = Mode::List;
        l.color = sys::ColorMode::Never;
        l.sort_mode = SortMode::None;
        l.query = "TARGET".to_string();
        l.patterns = vec!["TARGET".to_string()];
        let mut lsink = Vec::new();
        let mut ltotals = Totals::default();
        let mut lctx = Ctx::new(0, 0);
        let le = Engine::new(&l).unwrap();
        let _lout = par_search_dir(
            &root_b[..],
            RootPrefix::Keep,
            None,
            &[],
            &l,
            &le,
            false,
            1,
            SinkMode::Buffer,
            &mut ltotals,
            &mut lsink,
            &mut lctx,
        )
        .unwrap();
        let listed = &lsink[..];
        let pair_listed =
            raw_path_has(listed, b"a\xffb.txt") && raw_path_has(listed, b"a\xfeb.txt");
        assert!(pair_listed);
        let rest_listed =
            raw_path_has(listed, b"bad\xffname.txt") && raw_path_has(listed, b"caf\xe9.log");
        assert!(rest_listed);
        let clean_listed = !raw_path_has(listed, b"\xef\xbf\xbd");
        assert!(clean_listed);
    };
}

#[test]
fn issue_118_json_names_a_non_utf_8_path_with_base64_bytes_and_a_utf_8_path_with_text() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        if !os::linux() {
            return;
        }
        let root = os::temp_dir("/tmp", "b2_hgrep_i118_json").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let dir = os::DirFd::open_dir(&root).unwrap();

        raw_path_put(&dir, b"a\xffb.txt", b"TARGET bad\n").unwrap();
        let raw_path = raw_path_join(root.as_bytes(), b"a\xffb.txt");
        let mut o = Options::new();
        o.json = true;
        o.with_filename = true;
        o.color = sys::ColorMode::Never;
        o.query = "TARGET".to_string();
        o.patterns = vec!["TARGET".to_string()];
        let got = raw_path_search(&raw_path[..], &o).unwrap();
        let body = &got[..];
        let jclean = !raw_path_has(body, b"\xef\xbf\xbd");
        assert!(jclean);
        // The exact base64 ripgrep emits, in begin/match/end records.
        let obj = format!(
            "{{\"path\":{{\"bytes\":\"{}\"}}",
            raw_path_b64(&raw_path[..])
        );
        let jbytes = raw_path_has(body, obj.as_bytes());
        assert!(jbytes);
        let jbegin = raw_path_has(
            body,
            b"{\"type\":\"begin\",\"data\":{\"path\":{\"bytes\":\"",
        );
        assert!(jbegin);
        let jmatch = raw_path_has(
            body,
            b"{\"type\":\"match\",\"data\":{\"path\":{\"bytes\":\"",
        );
        assert!(jmatch);
        let jend = raw_path_has(body, b"{\"type\":\"end\",\"data\":{\"path\":{\"bytes\":\"");
        assert!(jend);
        // A valid UTF-8 name keeps ripgrep's text form.
        raw_path_put(&dir, b"plain.txt", b"TARGET ok\n").unwrap();
        let ok_path = raw_path_join(root.as_bytes(), b"plain.txt");
        let mut j = Options::new();
        j.json = true;
        j.with_filename = true;
        j.color = sys::ColorMode::Never;
        j.query = "TARGET".to_string();
        j.patterns = vec!["TARGET".to_string()];
        let got_ok = raw_path_search(&ok_path[..], &j).unwrap();
        let ok_obj = format!("{{\"path\":{{\"text\":\"{}\"}}", path_lossy(&ok_path[..]));
        let jtext = raw_path_has(&got_ok[..], ok_obj.as_bytes());
        assert!(jtext);
    };
}

#[test]
fn issue_118_an_implicit_root_searches_even_with_raw_positional_words() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        // `bgrep PATTERN` with no PATH keeps the implicit root `.`. The raw CLI words must never
        // replace it, or the pattern is stat'ed as a path and the run dies with ENOENT.
        let words: Vec<Vec<u8>> = vec![
            raw_path_b(b"--no-config"),
            raw_path_b(b"-q"),
            raw_path_b(b"namespace"),
        ];
        let r = run_with_args(
            &[
                "--no-config".to_string(),
                "-q".to_string(),
                "namespace".to_string(),
            ],
            &words,
        )
        .unwrap();
        assert!(r.matched);
        assert!(!r.had_error);
        assert_eq!(exit_code_for(r), 0);
    };
}

#[test]
fn issue_118_heading_and_u_print_a_non_utf_8_path_as_raw_bytes() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        if !os::linux() {
            return;
        }
        let root = os::temp_dir("/tmp", "b2_hgrep_i118_render").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let dir = os::DirFd::open_dir(&root).unwrap();

        raw_path_put(&dir, b"a\xffb.txt", b"TARGET bad\n").unwrap();
        let raw_path = raw_path_join(root.as_bytes(), b"a\xffb.txt");
        // `--heading`: the heading is the file's exact bytes, never U+FFFD.
        let mut h = Options::new();
        h.heading = true;
        h.with_filename = true;
        h.line_number = false;
        h.color = sys::ColorMode::Never;
        h.query = "TARGET".to_string();
        h.patterns = vec!["TARGET".to_string()];
        let got_h = raw_path_search(&raw_path[..], &h).unwrap();
        let hb = &got_h[..];
        assert!(raw_path_has(hb, b"a\xffb.txt"));
        let hclean = !raw_path_has(hb, b"\xef\xbf\xbd");
        assert!(hclean);
        // `-U`: the multiline prefix carries the same exact bytes.
        let mut m = Options::new();
        m.multiline = true;
        m.with_filename = true;
        m.line_number = false;
        m.color = sys::ColorMode::Never;
        m.query = "TARGET".to_string();
        m.patterns = vec!["TARGET".to_string()];
        let got_m = raw_path_search(&raw_path[..], &m).unwrap();
        let mb = &got_m[..];
        assert!(raw_path_has(mb, b"a\xffb.txt"));
        let mclean = !raw_path_has(mb, b"\xef\xbf\xbd");
        assert!(mclean);
    };
}

#[test]
fn issue_118_l_ancestor_ids_walk_non_utf_8_parent_names_by_raw_bytes() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        if !os::linux() {
            return;
        }
        let root = os::temp_dir("/tmp", "b2_hgrep_i118_anc").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let dir = os::DirFd::open_dir(&root).unwrap();

        dir.mkdir_at_bytes(b"par\xff", 493).unwrap();
        let child = raw_path_join(root.as_bytes(), b"par\xff");
        let ids = follow_ancestor_ids(&child[..]);
        // Both the non-UTF-8 directory and its parent are in the chain: the old lossy decode
        // turned \xff into U+FFFD, so `lstat` missed the directory and `-L` loop detection
        // could not see an ancestor above a non-UTF-8 root.
        let self_ok = match path_dev_ino_bytes(&child[..]) {
            Some(id) => ancestors_contain(&ids[..], id),
            None => false,
        };
        assert!(self_ok);
        let root_ok = match path_dev_ino_bytes(root.as_bytes()) {
            Some(id) => ancestors_contain(&ids[..], id),
            None => false,
        };
        assert!(root_ok);
    };
}

#[test]
fn issue_118_l_ancestor_ids_chain_a_relative_non_utf_8_root_into_cwd() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        // A relative root's raw parent chain ends at its first component, so everything it is
        // nested under is above the cwd: without chaining there, a symlink inside a relative
        // `pear\xff` could point above the root and escape `-L` loop detection.
        let ids = follow_ancestor_ids(b"pear\xff");
        let cwd = sys::Fs::resolve(".").unwrap();
        let cwd_ok = match path_dev_ino_bytes(cwd.as_bytes()) {
            Some(id) => ancestors_contain(&ids[..], id),
            None => false,
        };
        assert!(cwd_ok);
        let root_ok = match path_dev_ino_bytes(b"/") {
            Some(id) => ancestors_contain(&ids[..], id),
            None => false,
        };
        assert!(root_ok);
    };
}

#[test]
fn homebrew_tap_36_a_fifo_or_dev_fd_pipe_keeps_bgrep_s_own_stream_never_seeking_or_mapping_it() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        // Windows has no FIFOs to build.
        let declined = if os::target_os() == 2 {
            true
        } else {
            let root = os::temp_dir("/tmp", "b2_hgrep_n36_fifo").unwrap();
            let _later = Defer(|| {
                t_cleanup(&root);
            });
            let fifo = path::join(&root, "late.fifo");
            let mut mk = sys::command("/usr/bin/env");
            sys::arg(&mut mk, "mkfifo");
            sys::arg(&mut mk, &fifo);
            let _ = sys::Process::run_status(&mk).unwrap();
            // Non-blocking, so no writer is needed: only the descriptor's kind matters.
            let fd = os::open(&fifo, os::O_RDONLY | os::O_NONBLOCK, 0).unwrap();

            let o = named_opts(MmapMode::Always);
            let e = Engine::new(&o).unwrap();
            let paint = make_paint(fifo.as_bytes(), &o, false, Shape::Plain);
            let mut st = StreamState {
                base: 0,
                line_no: 1,
                remaining: None,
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
            let mut carry = Vec::new();
            let mut sink = Vec::new();
            let mut ctx = Ctx::new(0, 0);
            let at: usize = 118898;
            let left = finish_late_nul(
                fifo.as_bytes(),
                &o,
                &e,
                at,
                &mut st,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                Shape::Plain,
                &fd,
                SinkMode::Buffer,
                PathOrigin::Explicit,
            )
            .unwrap()
            .is_none();
            left && sink.is_empty() && st.base == 0
        };
        assert!(declined);
    };
}

pub fn assert_word_wins(argv: &[String]) -> Result<(), Fault> {
    let o = argv_opts(argv)?;
    assert!(o.word && !o.line_regexp);
    Ok(())
}

pub fn assert_line_wins(argv: &[String]) -> Result<(), Fault> {
    let o = argv_opts(argv)?;
    assert!(!o.word && o.line_regexp);
    Ok(())
}

pub fn cfg_opts(argv: &[String]) -> Result<Options, Fault> {
    let raw = roots_from_text(argv);
    let eff = expand_config_argv_bytes(&raw[..]);
    parse_argv_bytes(&eff[..])
}

#[test]
fn issue_1379_w_word_regexp_and_x_line_regexp_obey_last_flag_wins() {
    let sample = "foo\nfoo bar\nxfoo\n".to_string();
    // Singles, short pairs, repeats, long forms, and mixed short/long forms.
    assert_word_wins(&["-w".to_string(), "foo".to_string()]).unwrap();
    assert_word_wins(&["--word-regexp".to_string(), "foo".to_string()]).unwrap();
    assert_word_wins(&["-x".to_string(), "-w".to_string(), "foo".to_string()]).unwrap();
    assert_word_wins(&[
        "-w".to_string(),
        "-x".to_string(),
        "-w".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_word_wins(&[
        "-x".to_string(),
        "-x".to_string(),
        "-w".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_word_wins(&[
        "--line-regexp".to_string(),
        "--word-regexp".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_word_wins(&[
        "--line-regexp".to_string(),
        "-w".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_word_wins(&[
        "-x".to_string(),
        "--word-regexp".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_line_wins(&["-x".to_string(), "foo".to_string()]).unwrap();
    assert_line_wins(&["--line-regexp".to_string(), "foo".to_string()]).unwrap();
    assert_line_wins(&["-w".to_string(), "-x".to_string(), "foo".to_string()]).unwrap();
    assert_line_wins(&[
        "-x".to_string(),
        "-w".to_string(),
        "-x".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_line_wins(&[
        "-w".to_string(),
        "-w".to_string(),
        "-x".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_line_wins(&[
        "--word-regexp".to_string(),
        "--line-regexp".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_line_wins(&[
        "--word-regexp".to_string(),
        "-x".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_line_wins(&[
        "-w".to_string(),
        "--line-regexp".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    // Clustered short flags, repeated clusters, and trailing value flags.
    assert_word_wins(&["-xw".to_string(), "foo".to_string()]).unwrap();
    assert_word_wins(&["-xwxw".to_string(), "foo".to_string()]).unwrap();
    assert_word_wins(&["-xxw".to_string(), "foo".to_string()]).unwrap();
    assert_word_wins(&["-xwe".to_string(), "foo".to_string()]).unwrap();
    assert_word_wins(&["-xwefoo".to_string()]).unwrap();
    let ixw = argv_opts(&["-ixw".to_string(), "foo".to_string()]).unwrap();
    assert!(ixw.word && !ixw.line_regexp && ixw.ignore_case);
    assert_line_wins(&["-wx".to_string(), "foo".to_string()]).unwrap();
    assert_line_wins(&["-wxwx".to_string(), "foo".to_string()]).unwrap();
    assert_line_wins(&["-wwx".to_string(), "foo".to_string()]).unwrap();
    assert_line_wins(&["-wxe".to_string(), "foo".to_string()]).unwrap();
    assert_line_wins(&["-wxefoo".to_string()]).unwrap();
    let iwx = argv_opts(&["-iwx".to_string(), "foo".to_string()]).unwrap();
    assert!(!iwx.word && iwx.line_regexp && iwx.ignore_case);
    // Flags after the positional pattern override earlier ones; `--` and `-e` keep `-w`/`-x` as data.
    assert_word_wins(&["-x".to_string(), "foo".to_string(), "-w".to_string()]).unwrap();
    assert_line_wins(&["-w".to_string(), "foo".to_string(), "-x".to_string()]).unwrap();
    let dd_w = argv_opts(&["-x".to_string(), "--".to_string(), "-w".to_string()]).unwrap();
    assert!(!dd_w.word && dd_w.line_regexp && dd_w.query == "-w");
    let opt_w = argv_opts(&["-x".to_string(), "-e".to_string(), "-w".to_string()]).unwrap();
    assert!(!opt_w.word && opt_w.line_regexp && opt_w.query == "-w");
    let dd_x = argv_opts(&["-w".to_string(), "--".to_string(), "-x".to_string()]).unwrap();
    assert!(dd_x.word && !dd_x.line_regexp && dd_x.query == "-x");
    // ripgrep 15.2.0 rejects --no-word-regexp and --no-line-regexp.
    assert!(parse_fails(&[
        "--no-word-regexp".to_string(),
        "foo".to_string()
    ]));
    assert!(parse_fails(&[
        "--no-line-regexp".to_string(),
        "foo".to_string()
    ]));
    assert!(parse_fails(&[
        "-x".to_string(),
        "--no-line-regexp".to_string(),
        "foo".to_string()
    ]));
    assert!(parse_fails(&[
        "-w".to_string(),
        "--no-word-regexp".to_string(),
        "foo".to_string()
    ]));
    // Live search output matches ripgrep across default, -F, -P, and -U paths.
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-x".to_string(),
                "-w".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo bar\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-w".to_string(),
                "-x".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-xw".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo bar\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-wx".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "--line-regexp".to_string(),
                "--word-regexp".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo bar\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "--word-regexp".to_string(),
                "--line-regexp".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&["-I".to_string(), "-N".to_string(), "-xwefoo".to_string()]).unwrap()
        )
        .unwrap(),
        "foo\nfoo bar\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&["-I".to_string(), "-N".to_string(), "-wxefoo".to_string()]).unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-x".to_string(),
                "foo".to_string(),
                "-w".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo bar\n"
    );
    assert_eq!(
        whole_out(
            "-w\n-w x\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-x".to_string(),
                "--".to_string(),
                "-w".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "-w\n"
    );
    assert_eq!(
        whole_out(
            "-w\n-w x\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-x".to_string(),
                "-e".to_string(),
                "-w".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "-w\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-x".to_string(),
                "-w".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo bar\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-w".to_string(),
                "-x".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "-x".to_string(),
                "-w".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo bar\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "-w".to_string(),
                "-x".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            "-foo-\nfoo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "-w".to_string(),
                "-x".to_string(),
                "--".to_string(),
                "-foo-".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "-foo-\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-x".to_string(),
                "-w".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo bar\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-w".to_string(),
                "-x".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    // Config precedence: config args prepend CLI args, so CLI overrides config and later config lines win.
    {
        let _layers = layers(&["Tasks.Deterministic", "Env.Test", "Stdio.Capture"]);
        let root = t_fresh("hgrep_1379_cfg").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let word_only = t_text(&root, "word.txt", "foo bar\n").unwrap();
        let sub_only = t_text(&root, "sub.txt", "xfoo\n").unwrap();
        let dash_w = t_text(&root, "dash_w.txt", "-w x\n").unwrap();
        let cfg_x = t_text(&root, "cfg_x", "-x\n").unwrap();
        let cfg_w = t_text(&root, "cfg_w", "-w\n").unwrap();
        let cfg_xw = t_text(&root, "cfg_xw", "-x\n-w\n").unwrap();
        let cfg_wx = t_text(&root, "cfg_wx", "-w\n-x\n").unwrap();
        let cfg_lr = t_text(&root, "cfg_lr", "--line-regexp\n").unwrap();
        sys::EnvTest::set("RIPGREP_CONFIG_PATH", &cfg_x);
        let c_xw = cfg_opts(&["-w".to_string(), "foo".to_string()]).unwrap();
        assert!(c_xw.word && !c_xw.line_regexp);
        assert!(
            run_with_args(
                &[
                    "-q".to_string(),
                    "-w".to_string(),
                    "foo".to_string(),
                    word_only.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        assert!(
            !run_with_args(
                &[
                    "-q".to_string(),
                    "-w".to_string(),
                    "foo".to_string(),
                    sub_only.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        let c_cl_xw = cfg_opts(&["-xw".to_string(), "foo".to_string()]).unwrap();
        assert!(c_cl_xw.word && !c_cl_xw.line_regexp);
        let c_cl_wx = cfg_opts(&["-wx".to_string(), "foo".to_string()]).unwrap();
        assert!(!c_cl_wx.word && c_cl_wx.line_regexp);
        let c_nocfg = cfg_opts(&["--no-config".to_string(), "foo".to_string()]).unwrap();
        assert!(!c_nocfg.word && !c_nocfg.line_regexp);
        assert!(
            run_with_args(
                &[
                    "-q".to_string(),
                    "--no-config".to_string(),
                    "foo".to_string(),
                    sub_only.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        assert!(
            !run_with_args(
                &[
                    "-q".to_string(),
                    "--".to_string(),
                    "-w".to_string(),
                    dash_w.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        assert!(
            !run_with_args(
                &["-q".to_string(), "-e".to_string(), "-w".to_string(), dash_w],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        sys::EnvTest::set("RIPGREP_CONFIG_PATH", &cfg_w);
        let c_wx = cfg_opts(&["-x".to_string(), "foo".to_string()]).unwrap();
        assert!(!c_wx.word && c_wx.line_regexp);
        assert!(
            !run_with_args(
                &[
                    "-q".to_string(),
                    "-x".to_string(),
                    "foo".to_string(),
                    word_only.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        assert!(
            run_with_args(
                &["-q".to_string(), "foo".to_string(), word_only.clone()],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        sys::EnvTest::set("RIPGREP_CONFIG_PATH", &cfg_xw);
        assert!(
            run_with_args(
                &["-q".to_string(), "foo".to_string(), word_only.clone()],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        sys::EnvTest::set("RIPGREP_CONFIG_PATH", &cfg_wx);
        assert!(
            !run_with_args(
                &["-q".to_string(), "foo".to_string(), word_only.clone()],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        sys::EnvTest::set("RIPGREP_CONFIG_PATH", &cfg_lr);
        let c_long = cfg_opts(&["--word-regexp".to_string(), "foo".to_string()]).unwrap();
        assert!(c_long.word && !c_long.line_regexp);
        assert!(
            run_with_args(
                &[
                    "-q".to_string(),
                    "--word-regexp".to_string(),
                    "foo".to_string(),
                    word_only.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        // BGREP_CONFIG_PATH overrides RIPGREP_CONFIG_PATH; CLI still overrides BGREP_CONFIG_PATH.
        sys::EnvTest::set("RIPGREP_CONFIG_PATH", &cfg_w);
        sys::EnvTest::set("HGREP_CONFIG_PATH", &cfg_x);
        assert!(
            !run_with_args(
                &["-q".to_string(), "foo".to_string(), word_only.clone()],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        assert!(
            run_with_args(
                &[
                    "-q".to_string(),
                    "-w".to_string(),
                    "foo".to_string(),
                    word_only.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        sys::EnvTest::set("HGREP_CONFIG_PATH", "");
        assert!(
            !run_with_args(
                &[
                    "-q".to_string(),
                    "-x".to_string(),
                    "foo".to_string(),
                    word_only
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        assert!(
            !run_with_args(
                &["-q".to_string(), "foo".to_string(), sub_only],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
    };
}

/// The tree that Blood's in-memory `WalkSpyFs` holds, below a real directory.
fn walk_tree(name: &str) -> String {
    let root = t_fresh(name).unwrap();
    for d in ["/r/.git", "/r/a", "/r/b/sub", "/r/empty", "/a", "/b/dir"] {
        sys::Fs::make_dir_all(&format!("{root}{d}")).unwrap();
    }
    let write = |f: &str, text: &str| sys::write_text(&format!("{root}{f}"), text).unwrap();
    write("/r/.gitignore", "*.tmp\n");
    write("/r/a/.gitignore", "drop.txt\n");
    for f in [
        "/r/a/drop.txt",
        "/r/a/keep.txt",
        "/r/b/z.txt",
        "/r/b/a.txt",
        "/r/b/skip.tmp",
        "/r/b/sub/m.txt",
        "/b/real.txt",
        "/b/dir/inner.txt",
    ] {
        write(f, "needle\n");
    }
    for (link, target) in [
        ("/b/link2", "real.txt"),
        ("/a/chain", "../b/link2"),
        ("/link_dir", "b/dir"),
        ("/b/dir/nested_file", "../real.txt"),
        ("/b/dir/nested_cycle", ".."),
        ("/broken", "missing"),
        ("/loop_a", "loop_b"),
        ("/loop_b", "loop_a"),
    ] {
        test::make_dir_link(&format!("{root}{link}"), target).unwrap();
    }
    root
}

/// Blood also counts the calls to its file system here, which `heme-walk` does not let a test
/// replace.
#[test]
fn walk_skips_per_dir_exists_stat_probes_and_preserves_deterministic_sorted_order() {
    let _layers = layers(&["EmptyEnv"]);
    let root = walk_tree("b2_hgrep_walk_order");
    let _later = Defer(|| t_cleanup(&root));
    let mut got = vec![];
    let policy = walker::GitIgnorePolicy::RepoOnly;
    let bad = collect_files(&format!("{root}/r"), &Options::new(), policy, &mut got);
    assert!(bad.is_none());
    let want = [
        "/r/a/keep.txt",
        "/r/b/a.txt",
        "/r/b/sub/m.txt",
        "/r/b/z.txt",
    ];
    assert_eq!(got, want.map(|f| format!("{root}{f}")));
}

#[test]
fn explicit_cli_root_symlinks_are_followed_nested_symlinks_skipped_and_explicit_files_bypass_glob()
{
    let _layers = layers(&["EmptyEnv"]);
    let root = walk_tree("b2_hgrep_walk_links");
    let _later = Defer(|| t_cleanup(&root));
    let mut go = Options::new();
    go.globs.push(walker::Glob::parse("*.blood"));
    go.globs.push(walker::Glob::parse("!*.txt"));
    let run = |path: &str, opts: &Options| {
        let mut out = vec![];
        let policy = walker::GitIgnorePolicy::RepoOnly;
        let bad = collect_files(&format!("{root}{path}"), opts, policy, &mut out);
        (bad, out)
    };
    let one = |path: &str| (None, vec![format!("{root}{path}")]);
    assert_eq!(run("/a/chain", &go), one("/a/chain"));
    assert_eq!(run("/b/real.txt", &go), one("/b/real.txt"));
    let all = Options::new();
    assert_eq!(run("/link_dir", &all), one("/link_dir/inner.txt"));
    assert_eq!(run("/link_dir/", &all), one("/link_dir/inner.txt"));
    for bad in ["/broken", "/loop_a"] {
        assert_eq!(run(bad, &all), (Some(format!("{root}{bad}")), vec![]));
    }
}
