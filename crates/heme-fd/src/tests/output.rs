//! `output_tests.blood`: records, exit codes, raw bytes, and the commands of `-x` and `-X`.

use super::support::*;
use crate::exec::{BATCH_BYTES, BATCH_RESULTS, Exec, Token, expand, parse_template};
use crate::out::link;
use crate::paths::strip_dot_slash;
use crate::walk::keeps_cwd_prefix;
use heme_walk::{GitIgnorePolicy, RawOptions, RawWalk};

/// The most bytes that Blood hands to one child on Windows.
const BATCH_BYTES_WINDOWS: usize = 24_000;

/// One command word for `path`, without starting a child.
fn rendered(word: impl AsRef<[u8]>, path: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    expand(&parse_template(word.as_ref()), path, false, None, &mut out);
    out
}

fn render(word: &str, path: &str) -> String {
    String::from_utf8(rendered(word, path.as_bytes())).unwrap()
}

/// The words of the one line that `-X echo` prints, sorted.
fn batch_words() -> Words {
    probe_lines_sorted(stdout_text().replace(
        ' ', "
",
    ))
}

fn count_files(walk: RawWalk) -> usize {
    walk.filter(|e| e.kind == FileKind::File).count()
}

/// print0 ends every path with NUL and quiet keeps nothing
#[test]
fn print0_ends_every_path_with_nul_and_quiet_keeps_nothing() {
    let root = fresh("b2_bfd_out");
    fixture(&root);
    let mut words = words!["-0", "-t", "f"];
    words.extend(words!["", &root]);
    let opts = parse(words);
    let res = serial_search_capture(&opts);
    assert!(res.found);
    assert!(res.captured.len() > 0);
    assert!(res.captured[res.captured.len() - 1] == 0);
    let data = res.captured;
    assert!(!data.contains(&10));
    let mut words = words!["-q", "-t", "f"];
    words.extend(words!["", &root]);
    let quiet = parse(words);
    let qres = serial_search_capture(&quiet);
    assert!(qres.found && qres.count == 1 && qres.captured.len() == 0);
}

/// exec_words handles -h/-V, a missing root exits 1 alone and 0 beside a good one, no-match exit 1, quiet EPIPE 0 and ENOSPC 2
#[test]
fn exec_words_handles_h_v_a_missing_root_exits_1_alone_and_0_beside_a_good_one_no_match_exit_1_quiet_epipe_0_and_enospc_2()
 {
    let root = fresh("b2_bfd_exec");
    fs::write(join(&root, "alpha.txt"), "x");
    assert!(exec_words(words!["-h"]) == 0);
    assert!(exec_words(words!["--help"]) == 0);
    assert!(exec_words(words!["-V"]) == 0);
    assert!(exec_words(words!["--version"]) == 0);
    assert!(exec_words(words!["--bogus"]) == 2);
    assert!(exec_words(words!["[unclosed"]) == 2);
    let missing_root = join(tmp_root(), "bfd-test-definitely-missing-root");
    // `fd` exits 1 when no root could be searched, and 0 when a good root was: one bad root
    // beside it only warns on stderr.
    assert!(exec_words(words!["", &missing_root]) == 1);
    assert!(exec_words(words!["-t", "f", "", &root, &missing_root]) == 0);
    assert!(exec_words(words!["-q", "-t", "f", "zzz_no_match", &root, missing_root]) == 1);
    assert!(exec_words(words!["-t", "f", "zzz_no_match", &root]) == 0);
    assert!(exec_words(words!["-q", "-t", "f", "zzz_no_match", &root]) == 1);
    assert!(exec_words(words!["-t", "f", "alpha", &root]) == 0);
    assert!(exec_words(words!["-q", "-t", "f", "alpha", &root]) == 0);
    set_stdout(Stdout::Fails(libc::EPIPE));
    assert!(exec_words(words!["-h"]) == 0);
    assert!(exec_words(words!["-V"]) == 0);
    assert!(exec_words(words!["-t", "f", "", &root]) == 0);
    set_stdout(Stdout::Tape);
    set_stdout(Stdout::Fails(libc::ENOSPC));
    assert!(exec_words(words!["-h"]) == 2);
    assert!(exec_words(words!["-V"]) == 2);
    assert!(exec_words(words!["-t", "f", "", &root]) == 2);
    set_stdout(Stdout::Tape);
}

/// exec_words warns on stderr without failing exit code for walk errors and MAX_DEPTH
#[test]
fn exec_words_warns_on_stderr_without_failing_exit_code_for_walk_errors_and_max_depth() {
    let root = fresh("b2_bfd_walk_err");
    fs::write(join(&root, "ok.txt"), "x");
    // Directory in place of .gitignore warns on stderr and exits 0 (matching fd 10.5.2).
    fs::make_dir_all(join(&root, ".git"));
    fs::make_dir_all(join(&root, ".gitignore"));
    clear_stderr();
    assert!(exec_words(words!["--show-errors", "-t", "f", "", &root]) == 0);
    let ig_err = stderr_text();
    assert!(ig_err.contains("could not be read"));
    assert!(exec_words(words!["-t", "f", "zzz_no_match", &root]) == 0);
    assert!(exec_words(words!["-q", "-t", "f", "zzz_no_match", &root]) == 1);

    // A depth past the old 256 cap is no longer a diagnostic: 300 levels search cleanly and
    // quietly, and nothing about them reaches stderr.
    let deep = fresh("b2_bfd_deep_err");
    let mut cur = deep.clone();
    for _i in 0..300 {
        cur = join(&cur, "d")
    }
    fs::make_dir_all(&cur);
    clear_stderr();
    assert!(exec_words(words!["--show-errors", "-I", "zzz_no_match", &deep]) == 0);
    let deep_err = stderr_text();
    assert!(!deep_err.contains("maximum search depth") && !deep_err.contains("could not be read"));
    assert!(exec_words(words!["-q", "-I", "", &deep]) == 0);
}

/// raw non-UTF-8 argv never aliases U+FFFD twins, preserves bundled -HIe flags, and rejects non-UTF-8 regex/glob/-E
#[test]
fn raw_non_utf_8_argv_never_aliases_u_fffd_twins_preserves_bundled_hie_flags_and_rejects_non_utf_8_regex_glob_e()
 {
    let root = fresh("b2_bfd_raw_utf8");
    fs::write(format!("{root}/y\u{fffd}.txt"), "decoy");
    let raw_x = mk_raw_path(&root, "x", 0xff, ".txt");
    let raw_ext_file = mk_raw_path(&root, ".hid", 0x61, "");
    let mut raw_ext_path = raw_ext_file;
    raw_ext_path.push(b'.');
    raw_ext_path.push(0xee);
    if raw_write_file(&raw_x, b"") {
        let _ = raw_write_file(&raw_ext_path, b"");
        // A raw PATH resolves by its own bytes: the existing x\xff directory is searched,
        // while the missing y\xff directory never aliases the y\ufffd.txt decoy beside it
        // (and, as in fd, a run with no searchable root exits 1).
        let raw_x_dir = mk_raw_path(&root, "x", 0xff, "");
        let raw_y_dir = mk_raw_path(&root, "y", 0xff, "");
        assert!(raw_mkdir(&raw_x_dir));
        assert!(exec_words(words!["", raw_y_dir]) == 1);
        assert!(exec_words(words!["", &raw_x_dir]) == 0);
        fs::remove_tree(&raw_x_dir);
        // Raw literal pattern byte 0xFF matches inside fast walk.
        let mut pat_ff = Vec::new();
        pat_ff.push(0xff);
        assert!(exec_words(words!["-q", "-u", pat_ff, &root]) == 0);
        // Bundled `-HIe <non-utf8>` preserves `-H` (finds hidden `.hida.\xee`) and `-I`.
        let mut ext_ee = Vec::new();
        ext_ee.push(0xee);
        assert!(exec_words(words!["-q", "-HIe", ext_ee, "", &root]) == 0);
    }
    // Non-UTF-8 regex, glob and -E / -HE excludes fail cleanly with exit 2.
    let mut bad_re = Vec::new();
    bad_re.push(0xff);
    bad_re.extend_from_slice(".*".as_bytes());
    assert!(exec_words(words![bad_re, &root]) == 2);
    let mut bad_glob = Vec::new();
    bad_glob.push(0xff);
    assert!(exec_words(words!["-g", &bad_glob, &root]) == 2);
    assert!(exec_words(words!["-E", bad_glob, "", &root]) == 2);
    let mut bad_he = b"-HE".to_vec();
    bad_he.push(0xff);
    assert!(exec_words(words![bad_he, "", &root]) == 2);
}

/// default bfd finds non-UTF-8 files and honors .gitignore, ancestor .gitignore, info/exclude, global ignore, and -E inside non-UTF-8 subtrees and mixed roots
#[test]
fn default_bfd_finds_non_utf_8_files_and_honors_gitignore_ancestor_gitignore_info_exclude_global_ignore_and_e_inside_non_utf_8_subtrees_and_mixed_roots()
 {
    let root = fresh("b2_bfd_p1_4_raw");
    let xdg = join(&root, "xdg");
    let repo = join(&root, "repo");
    let repo2 = join(&root, "repo2");
    fs::make_dir_all(join(&xdg, "git"));
    fs::make_dir_all(join(&repo, ".git/info"));
    fs::make_dir_all(join(&repo2, ".git/info"));

    fs::write(join(&repo, ".git/info/exclude"), "*.excl\n");
    fs::write(join(&repo, ".gitignore"), "*.ign\n");
    fs::write(join(&repo2, ".git/info/exclude"), "*.excl\n");
    fs::write(join(&repo2, ".gitignore"), "*.ign\n");
    fs::write(join(&repo2, "drop2.ign"), "x");
    fs::write(join(&repo2, "drop2.excl"), "x");
    fs::write(join(&repo2, "keep2.txt"), "ok");

    let mut bad_dir_leaf = b"dir_".to_vec();
    bad_dir_leaf.push(0xfe);
    let bad_dir_path = join_path_bytes(repo.as_bytes(), &bad_dir_leaf);
    if !raw_mkdir(&bad_dir_path) {
        return;
    }

    // Local .gitignore inside non-UTF-8 dir + kept non-UTF-8 files + ignored files across all tiers.
    let p_gi = join_path_bytes(&bad_dir_path, b".gitignore");
    assert!(raw_write_file(&p_gi, b"*.loc\n"));
    let mut keep_leaf = b"keep_".to_vec();
    keep_leaf.push(0xfd);
    keep_leaf.extend_from_slice(".txt".as_bytes());
    let keep_path = join_path_bytes(&bad_dir_path, &keep_leaf);
    assert!(raw_write_file(&keep_path, b"ok"));

    let mut root_bad_leaf = b"top_".to_vec();
    root_bad_leaf.push(0xfb);
    root_bad_leaf.extend_from_slice(".txt".as_bytes());
    let root_bad_path = join_path_bytes(repo.as_bytes(), &root_bad_leaf);
    assert!(raw_write_file(&root_bad_path, b"ok"));

    let p_ign = join_path_bytes(&bad_dir_path, b"drop.ign");
    let p_excl = join_path_bytes(&bad_dir_path, b"drop.excl");
    let p_loc = join_path_bytes(&bad_dir_path, b"drop.loc");
    let p_ex = join_path_bytes(&bad_dir_path, b"drop.ex");
    assert!(raw_write_file(&p_ign, b"x"));
    assert!(raw_write_file(&p_excl, b"x"));
    assert!(raw_write_file(&p_loc, b"x"));
    assert!(raw_write_file(&p_ex, b"x"));
    let mut bad_loc_leaf = b"bad_".to_vec();
    bad_loc_leaf.push(0xfc);
    bad_loc_leaf.extend_from_slice(".loc".as_bytes());
    let p_bad_loc = join_path_bytes(&bad_dir_path, &bad_loc_leaf);
    assert!(raw_write_file(&p_bad_loc, b"x"));

    // (a) Default `bfd` (no `-I`, UTF-8 root `repo`) finds BOTH non-UTF-8 files while ignoring
    //     `.gitignore`, `.git/info/exclude`, local `.gitignore` inside `dir_\xfe`, and `-E *.ex`!
    let got_def = search_raw_entries(words!["-t", "f", "-E", "*.ex", "", &repo,]);
    assert!(got_def.len() == 2);
    assert!(has(&got_def, &keep_path));
    assert!(has(&got_def, &root_bad_path));

    // (b) Passing the non-UTF-8 CLI root `repo/dir_\xfe` alongside UTF-8 `repo2` STILL honors
    //     ancestor `.gitignore`, `.git/info/exclude`, local `.gitignore`, and `-E` on BOTH roots!
    let got_mixed = search_raw_entries(words!["-t", "f", "-E", "*.ex", "", &bad_dir_path, &repo2,]);
    let keep2_path = join(&repo2, "keep2.txt").into_bytes();
    assert!(got_mixed.len() == 2);
    assert!(has(&got_mixed, &keep_path));
    assert!(has(&got_mixed, &keep2_path));

    // (c) Global gitignore + ancestor `.gitignore` + `.git/info/exclude` + `GitIgnorePolicy.RepoOnly` vs `Always`
    //     verified end-to-end on `walk.RawWalk` with non-UTF-8 CLI root!
    let gfile = join(&xdg, "git/ignore");
    fs::write(&gfile, "*.glob\n");
    let p_glob = join_path_bytes(&bad_dir_path, b"drop.glob");
    assert!(raw_write_file(&p_glob, b"x"));
    fs::write(join(&repo2, "drop2.glob"), "x");

    let mut ro = RawOptions::new([&bad_dir_path[..], repo2.as_bytes()]);
    ro.gitignore = GitIgnorePolicy::RepoOnly;
    ro.global_ignore = Some(gfile.into_bytes());
    ro.excludes = vec![Glob::parse("*.ex")];
    let rw = RawWalk::new(ro);
    let rfiles: Words = rw
        .filter(|e| e.kind == FileKind::File)
        .map(|e| e.path)
        .collect();
    assert!(rfiles.len() == 2);
    assert!(has(&rfiles, &keep_path));
    assert!(has(&rfiles, &keep2_path));

    // Outside a git repo: `GitIgnorePolicy.RepoOnly` skips `.gitignore`, `GitIgnorePolicy.Always` applies it.
    let plain = join(&root, "plain");
    fs::make_dir_all(&plain);
    fs::write(join(&plain, ".gitignore"), "*.ign\n");
    fs::write(join(&plain, "a.ign"), "x");
    fs::write(join(&plain, "b.txt"), "x");

    let mut p_ro = RawOptions::new([plain.as_bytes()]);
    p_ro.gitignore = GitIgnorePolicy::RepoOnly;
    let w_ro = RawWalk::new(p_ro);
    let n_ro = count_files(w_ro);
    assert!(n_ro == 2);

    let mut p_alw = RawOptions::new([plain.as_bytes()]);
    p_alw.gitignore = GitIgnorePolicy::Always;
    let w_alw = RawWalk::new(p_alw);
    let n_alw = count_files(w_alw);
    assert!(n_alw == 1);
}

/// the -X splitter fills a child to its byte budget or argument cap and loses no result
#[test]
fn the_x_splitter_fills_a_child_to_its_byte_budget_or_argument_cap_and_loses_no_result() {
    let spec = Exec::parse(&words!["echo", "{}"], true).unwrap();
    let paths: Vec<String> = (0..8000)
        .map(|i| format!("results/path_{i}/abcdefghijklmnopqrstuvwxyz0123456789"))
        .collect();
    let view: Vec<&[u8]> = paths.iter().map(String::as_bytes).collect();
    // The 24,000 bytes that Blood allows on Windows and the 128,000 of POSIX split the same set
    // differently, and every result lands in exactly one child.
    for budget in [BATCH_BYTES_WINDOWS, BATCH_BYTES] {
        let (mut start, mut chunks, mut total) = (0, 0, 0);
        while start < view.len() {
            let last = spec.batch_end(&view, start, budget, BATCH_RESULTS);
            assert!(last > start);
            let argv = spec.argv(&view[start..last]);
            let bytes: usize = argv.iter().map(|word| word.len() + 1).sum();
            // Every child fits the budget, unless one path alone cannot (it runs alone).
            assert!(bytes <= budget || last - start == 1);
            chunks += 1;
            total += last - start;
            start = last;
        }
        assert_eq!(total, 8000);
        assert!(chunks >= 2);
    }
    // Short paths hit the 4,096-result cap before either byte budget does.
    let short = vec![&b"p"[..]; 8000];
    for budget in [BATCH_BYTES_WINDOWS, BATCH_BYTES] {
        assert_eq!(
            spec.batch_end(&short, 0, budget, BATCH_RESULTS),
            BATCH_RESULTS
        );
    }
}

/// -X runs one child per argv budget, covering every result and exiting 0
#[test]
fn x_runs_one_child_per_argv_budget_covering_every_result_and_exiting_0() {
    let root = fresh("b2_bfd_exec_batch");
    // 600 names of 200 bytes: one child's argv would pass the POSIX 128,000-byte budget, so
    // `-X` has to run the results as several children.
    let tail = "n".repeat(200);
    for i in 0..600 {
        fs::write(join(&root, format!("f{i}_{tail}")), "")
    }
    clear_stdout();
    clear_stderr();
    // No placeholder: the results are appended. `printf '%s\n' "$@"` writes one line per
    // positional argument, so the line count is the number of results that reached a child.
    assert!(
        exec_words(words![
            "-u",
            "",
            &root,
            "-X",
            "sh",
            "-c",
            "printf '%s\\n' \"$@\"",
            "_"
        ]) == 0
    );
    assert!(stderr_text() == "");
    let named = probe_lines_sorted(stdout_text());
    let mut reached = 0;
    for i in 0..named.len() {
        if named[i].len() > 0 {
            reached += 1
        };
    }
    assert!(reached == 600);
    // Each child prints one line of its own, so the batch split itself is visible.
    clear_stdout();
    assert!(exec_words(words!["-u", "", &root, "-X", "sh", "-c", "echo chunk", "_"]) == 0);
    assert!(stderr_text() == "");
    let lines = probe_lines_sorted(stdout_text());
    let mut chunks = 0;
    for i in 0..lines.len() {
        if lines[i].len() > 0 {
            chunks += 1
        };
    }
    assert!(chunks >= 2);
}

/// a literal --__invalid_non_utf8__ name is ordinary text as a pattern and as a path
#[test]
fn a_literal_invalid_non_utf8_name_is_ordinary_text_as_a_pattern_and_as_a_path() {
    let root = fresh("b2_bfd_flagword_text");
    let flag_word = "--__invalid_non_utf8__";
    fs::write(join(&root, flag_word), "x");
    fs::write(join(&root, "keep.txt"), "x");
    // After `--` a flag-looking word is a pattern, and it matches the file it names.
    let pos = words!["-F", "--", &flag_word, &root,];
    let found = search_raw_entries(pos);
    assert!(found.len() == 1 && found[0] == join(&root, flag_word).as_bytes());
    // The same word as an explicit root (after an empty pattern) is an ordinary path, so the
    // run reaches the file-PATH refusal (exit 1), never the unknown-flag refusal (exit 2).
    assert!(exec_words(words!["-q", "", join(&root, flag_word)]) == 1);
    // Before `--` it is an unknown long option, exactly as `fd` refuses it.
    let flagged = words![&flag_word, &root];
    assert!(exec_words(flagged) == 2);
    // A non-UTF-8 pattern ending in the same suffix is different bytes: no sentinel collision.
    let mut raw_pat = Vec::new();
    raw_pat.push(0xff);
    raw_pat.extend_from_slice("__invalid_non_utf8__".as_bytes());
    let neg = words!["-I", raw_pat, &root];
    let none = search_raw_entries(neg);
    assert!(none.len() == 0);
}

/// live -p -c always preserves host separator inside ANSI color span after multibyte UTF-8
#[test]
fn live_p_c_always_preserves_host_separator_inside_ansi_color_span_after_multibyte_utf_8() {
    let root = fresh("b2_bfd_ansi_utf8");
    fs::make_dir_all(join(&root, "日本語"));
    fs::write(join(&root, "日本語/café.rs"), "x");
    let sep = "/";
    let want = format!("{root}{sep}日本\x1b[1;32m語{sep}caf\x1b[0mé.rs\n");

    // Serial walk (-j 1)
    clear_stdout();
    assert!(
        exec_words(words![
            "-u", "-j", "1", "-p", "-c", "always", "語/caf", &root
        ]) == 0
    );
    assert!(stdout_text() == want);

    // Parallel walk (-j 2)
    clear_stdout();
    assert!(
        exec_words(words![
            "-u", "-j", "2", "-p", "-c", "always", "語/caf", &root
        ]) == 0
    );
    assert!(stdout_text() == want);
}

/// a stripped path beginning with a dash keeps its ./ so it never reads as a flag
#[test]
fn a_stripped_path_beginning_with_a_dash_keeps_its_so_it_never_reads_as_a_flag() {
    // fd's stripped_path: strip "./", unless that leaves a leading dash, then keep the original.
    assert_eq!(strip_dot_slash(b"./-weird.txt"), b"./-weird.txt");
    assert_eq!(strip_dot_slash(b"./plain.txt"), b"plain.txt");
}

/// command words read fd's placeholders, escapes, and the batch shape
#[test]
fn command_words_read_fds_placeholders_escapes_and_the_batch_shape() {
    let base = render("{/}", "./a.tar.gz");
    assert!(base == "a.tar.gz");
    assert!(render("{//}", "./a.tar.gz") == ".");
    assert!(render("{.}", "./a.tar.gz") == "a.tar");
    assert!(render("{/.}", "./a.tar.gz") == "a.tar");
    assert!(render("{}", "./a.tar.gz") == "./a.tar.gz");
    assert!(render("X{}Y", "./a.tar.gz") == "X./a.tar.gzY");
    assert!(render("{/.}.ext", "./a.tar.gz") == "a.tar.ext");
    // `{.}` of a nested path drops the `./` prefix and preserves the input's own separator.
    assert!(render("{.}", "./sub/deep/f.rs") == "sub/deep/f");
    assert!(render("{.}", "C:/root/sub/deep/file.tar.gz") == "C:/root/sub/deep/file.tar");
    assert!(render("{//}", "./sub/deep/f.rs") == "./sub/deep");
    assert!(render("{//}", "./sub/deep") == "./sub");
    assert!(render("{}", "sub/deep/f.rs") == "sub/deep/f.rs");
    assert!(render("{//}", "sub") == ".");
    assert!(render("{/.}", ".hidden.rs") == ".hidden");
    // A stem of `.` is fd's current-directory component, which normalizes away: `{.}` of
    // `..dots` is "", not ".", and a nested one keeps only its parent.
    assert!(render("{.}", "..dots") == "");
    assert!(render("{/.}", "..dots") == "");
    assert!(render("{.}", "./dir/..dots") == "dir");
    assert!(render("{.}", "..a.b") == "..a");
    assert!(render("{.}", "a..b") == "a.");
    // Literal braces, and a placeholder whose closing brace is escaped.
    assert!(render("{{}}", "x") == "{}");
    assert!(render("{.}}", "x") == "{.}");
    assert!(render("a{{b", "x") == "a{b");
    // `-x` needs an executable; `-X` needs a fixed one and at most one placeholder word.
    assert!(Exec::parse(&words!["echo", "{}"], false).is_some());
    assert!(Exec::parse(&words!["echo", "{}", "{/}"], false).is_some());
    assert!(Exec::parse(&words![], false).is_none());
    assert!(Exec::parse(&words!["echo", "{}"], true).is_some());
    assert!(Exec::parse(&words![], true).is_none());
    assert!(Exec::parse(&words!["{}"], true).is_none());
    assert!(Exec::parse(&words!["echo", "{}", "{/}"], true).is_none());
}

/// -x runs once per result and -X once for all, with fd's path forms and exit codes
#[test]
fn x_runs_once_per_result_and_x_once_for_all_with_fds_path_forms_and_exit_codes() {
    let root = fresh("b2_bfd_w2_exec");
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, "a.tar.gz"), "x");
    fs::write(join(&root, "noext"), "y");
    let a = join(&root, "a.tar.gz");
    let n = join(&root, "noext");
    let s = join(&root, "sub");
    clear_stdout();
    assert!(exec_words(words!["", &root, "-x", "echo", "{/}"]) == 0);
    assert_same(
        probe_lines_sorted(stdout_text()),
        words!["a.tar.gz", "noext", "sub"],
    );
    clear_stdout();
    assert!(exec_words(words!["", &root, "-x", "echo", "{}"]) == 0);
    assert_same(probe_lines_sorted(stdout_text()), words![&a, &n, &s]);
    clear_stdout();
    assert!(exec_words(words!["", &root, "-x", "echo", "pre{}post"]) == 0);
    assert_same(
        probe_lines_sorted(stdout_text()),
        words![
            format!("pre{a}post"),
            format!("pre{n}post"),
            format!("pre{s}post")
        ],
    );
    // A directory reaches the command without its printed trailing slash.
    clear_stdout();
    assert!(exec_words(words!["-t", "d", "", &root, "-x", "echo", "{}"]) == 0);
    assert_same(probe_lines_sorted(stdout_text()), words![&s]);
    // `-X` runs one child with every path in the placeholder's word.
    clear_stdout();
    assert!(exec_words(words!["", &root, "-X", "echo", "{}"]) == 0);
    assert_same(batch_words(), words![&a, &n, &s]);
    clear_stdout();
    assert!(exec_words(words!["", &root, "-X", "echo", "pre", "{}", "post"]) == 0);
    assert_same(batch_words(), words![&a, &n, &s, "post", "pre"]);
    // Any failing child, or a missing program, ends the search with `1`.
    clear_stdout();
    assert!(exec_words(words!["", &root, "-x", "false"]) == 1);
    assert!(exec_words(words!["", &root, "-X", "false"]) == 1);
    clear_stderr();
    assert!(exec_words(words!["", &root, "-x", "bfd-no-such-program"]) == 1);
    assert!(stderr_text().len() > 0);
    // Nothing matched: no child runs and the search still exits 0.
    assert!(exec_words(words!["zzz", &root, "-x", "false"]) == 0);
}

/// -x/--exec and -X/--exec-batch parse into Options and refuse fd's conflicts
#[test]
fn x_exec_and_x_exec_batch_parse_into_options_and_refuse_fds_conflicts() {
    assert!(parse(words!["-x", "echo", "{}"]).exec.len() == 1);
    assert!(parse(words!["-X", "echo", "{}"]).exec.len() == 1);
    assert!(parse(words!["--exec", "echo", "{}"]).exec.len() == 1);
    assert!(parse(words!["--exec-batch", "echo", "{}"]).exec.len() == 1);
    assert!(parse(words!["--exec=echo", "{}"]).exec.len() == 1);
    // A repeated command stacks instead of replacing the first, as fd keeps every run.
    assert!(
        parse(words!["-x", "echo", "a", ";", "-x", "echo", "b"])
            .exec
            .len()
            == 2
    );
    assert!(parse(words!["-x", "echo", "a"]).exec.len() == 1);
    // An open run at the end of argv is fd's command too; an -x with no word at all is refused.
    assert!(complains(words!["-x", "echo", "a", ";", "-x"]));
    assert!(complains(words!["-x", "echo", "a", ";", "-x", ";"]));
    // Everything after `-x` is the command, until a lone `;` hands the words back.
    assert!(parse(words!["-x", "echo", "-H", "{}"]).hidden == false);
    assert!(parse(words!["-x", "echo", "{}", ";", "-H"]).hidden == true);
    assert!(complains(words!["-x"]));
    assert!(complains(words!["-q", "-x", "echo", "{}"]));
    assert!(complains(words!["--max-results", "2", "-x", "echo", "{}"]));
    assert!(complains(words!["-1", "-x", "echo", "{}"]));
    assert!(complains(words![
        "-x", "echo", "{}", ";", "-X", "echo", "{}"
    ]));
    // `fd` hands `-x`/`-X` the walk's own path form, so `auto` keeps `./` there.
    assert!(keeps_cwd_prefix(&parse(words!["-x", "echo", "{}"])));
    assert!(!keeps_cwd_prefix(&parse(words![
        "--strip-cwd-prefix=always",
        "-x",
        "echo",
        "{}"
    ])));
}

/// repeated -x runs every command, and a dangling -x is a usage error
#[test]
fn repeated_x_runs_every_command_and_a_dangling_x_is_a_usage_error() {
    let root = fresh("b2_bfd_w2_exec_many");
    fs::write(join(&root, "one"), "1");
    fs::write(join(&root, "two"), "2");
    clear_stdout();
    assert!(
        exec_words(words![
            "", &root, "-x", "echo", "first", "{/}", ";", "-x", "echo", "second", "{/}"
        ]) == 0
    );
    // `fd 10.5.2` runs stacked `-x` commands one after another for each result and buffers that
    // result's output together: first-then-second for one result, then first-then-second for
    // the next. Sorted lines alone would hide that interleaving.
    let text = stdout_text();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.len() == 4);
    for i in 0..2 {
        let a = lines[i * 2];
        let b = lines[i * 2 + 1];
        assert!(a.starts_with("first ") && b.starts_with("second "));
        assert!(a[6..a.len()] == b[7..b.len()]);
    }
    assert_same(
        probe_lines_sorted(stdout_text()),
        words!["first one", "first two", "second one", "second two"],
    );
    // A run with no word at all is refused before anything is searched.
    assert!(complains(words!["-x", "echo", "a", ";", "-x"]));
}

/// -j 4 colours a -p match exactly as -j 1 does, inside the root prefix too
#[test]
fn j_4_colours_a_p_match_exactly_as_j_1_does_inside_the_root_prefix_too() {
    // `src/tests` is a relative root whose own prefix the record prints: a match inside that prefix
    // is visible in the record, so both engines must map the same span onto the same bytes.
    let root = "src/tests";
    let (rc1, out1, err1) = probe_run(words!["-j", "1", "-d", "1", "-p", "-F", &root, &root]);
    let (rc4, out4, err4) = probe_run(words!["-j", "4", "-d", "1", "-p", "-F", &root, &root]);
    assert!(rc1 == 0 && rc4 == 0 && err1 == "" && err4 == "");
    assert!(out1.len() > 0);
    assert!(out1 == out4);
    assert!(out1.contains("walk.rs"));
    // The same records with colour: the match lies in the root prefix the record prints, so
    // it must be coloured there, and both engines must colour it identically.
    let (crc1, cout1, cerr1) = probe_run(words![
        "-j", "1", "-d", "1", "-c", "always", "-p", "-F", &root, &root
    ]);
    let (crc4, cout4, cerr4) = probe_run(words![
        "-j", "4", "-d", "1", "-c", "always", "-p", "-F", &root, &root
    ]);
    assert!(crc1 == 0 && cerr1 == "" && crc4 == 0 && cerr4 == "");
    assert!(cout1 == cout4);
    assert!(cout1 != out1);
    // A literal that spans the prefix and the leaf agrees byte for byte as well.
    let leaf_pat = "src/tests/walk.rs";
    let (grc1, gout1, _) = probe_run(words![
        "-j", "1", "-d", "1", "-c", "always", "-p", "-F", &leaf_pat, &root
    ]);
    let (grc4, gout4, _) = probe_run(words![
        "-j", "4", "-d", "1", "-c", "always", "-p", "-F", &leaf_pat, &root
    ]);
    assert!(grc1 == 0 && grc4 == 0);
    assert!(gout1 == gout4);
    assert!(gout1.len() > 0);
}

/// -x and -X hand a raw non-UTF-8 path to the child instead of refusing
#[test]
fn x_and_x_hand_a_raw_non_utf_8_path_to_the_child_instead_of_refusing() {
    let root = fresh("b2_bfd_v012_execraw");
    fs::write(join(&root, "a.log"), "");
    let raw = mk_raw_path(&root, "", 0xff, ".log");
    if raw_write_file(&raw, b"") {
        // One child per result, then one child for the whole batch: both pass the path's own
        // bytes, so echo writes two records and the raw 0xff byte survives the round trip.
        clear_stdout();
        clear_stderr();
        assert!(exec_words(words!["-e", "log", "-x", "echo", ";", "", &root]) == 0);
        let one = stdout_bytes();
        assert!(line_count_in(&one) == 2);
        assert!(count_byte_in(&one, 0xff) == 1);
        clear_stdout();
        clear_stderr();
        assert!(exec_words(words!["-e", "log", "-X", "echo", ";", "", &root]) == 0);
        let batch = stdout_bytes();
        assert!(line_count_in(&batch) == 1);
        assert!(holds_bytes(&batch, b"a.log"));
        assert!(count_byte_in(&batch, 0xff) == 1);
    }
}

/// -x runs results across -j workers instead of one at a time
#[test]
fn x_runs_results_across_j_workers_instead_of_one_at_a_time() {
    let root = fresh("b2_bfd_v012_parx");
    // 24 children of 100 ms each: 2.4 s one at a time, ~0.3 s across 8 workers.
    for i in 0..24 {
        fs::write(join(&root, format!("f{i}.zz")), "")
    }
    clear_stdout();
    clear_stderr();
    let before = std::time::Instant::now();
    assert!(
        exec_words(words![
            "-e",
            "zz",
            "-j",
            "8",
            "-x",
            "sh",
            "-c",
            "sleep 0.1",
            ";",
            "",
            &root
        ]) == 0
    );
    let took_ms = before.elapsed().as_millis();
    assert!(took_ms < 1200);
}

/// -l lists details through ls, and refuses to run beside -x
#[test]
fn l_lists_details_through_ls_and_refuses_to_run_beside_x() {
    let root = fresh("b2_bfd_v012_details");
    fs::write(join(&root, "one.txt"), "xy");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-l", "", &root]) == 0);
    let out = stdout_bytes();
    assert!(holds_bytes(&out, b"one.txt"));
    assert!(holds_bytes(&out, b"-rw"));
    // A command cannot share the listing, exactly as fd refuses --list-details with --exec.
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-l", "-x", "echo", ";", "", &root]) == 2);
    let err = stderr_bytes();
    assert!(holds_bytes(&err, b"list-details"));
}

/// -l lists a directory once instead of expanding it, and survives an unreadable one
#[test]
fn l_lists_a_directory_once_instead_of_expanding_it_and_survives_an_unreadable_one() {
    let root = fresh("b2_bfd_v012_details_tree");
    let sub = join(&root, "sub");
    let locked = join(&root, "locked");
    fs::make_dir_all(&sub);
    fs::make_dir_all(&locked);
    fs::write(join(&sub, "kid.txt"), "xy");
    fs::write(join(&root, "top.txt"), "z");
    assert!(run_chmod_bfd("000", &locked));
    clear_stdout();
    clear_stderr();
    // `fd`'s -l is a batch `ls -l -h -d`: four matched entries, four rows. Without -d, `ls`
    // opened sub/ and locked/, so the directory rows vanished, sub/kid.txt printed twice,
    // `total N` headers leaked, and the unreadable directory made the run exit 1.
    assert!(exec_words(words!["-l", "", &root]) == 0);
    let out = stdout_bytes();
    assert!(line_count_in(&out) == 4);
    assert!(!holds_bytes(&out, b"total "));
    assert!(!holds_bytes(&out, b"dir:"));
    assert!(holds_bytes(&out, b"kid.txt"));
    assert!(holds_bytes(&out, b"locked"));
}

/// -0 with -x is accepted and leaves the child's argv alone, as fd does
#[test]
fn t_0_with_x_is_accepted_and_leaves_the_childs_argv_alone_as_fd_does() {
    let root = fresh("b2_bfd_v012_print0_exec");
    fs::write(join(&root, "one"), "1");
    fs::write(join(&root, "two"), "2");
    clear_stdout();
    clear_stderr();
    // `fd 10.5.2` takes -0 beside -x and ignores it: the child still receives one plain path,
    // and no NUL reaches either its argv or the forwarded output.
    assert!(exec_words(words!["-0", "-x", "echo", "{/}", ";", "", &root]) == 0);
    let out = stdout_bytes();
    assert!(line_count_in(&out) == 2);
    assert!(count_byte_in(&out, 0) == 0);
    assert!(holds_bytes(&out, b"one"));
    assert!(holds_bytes(&out, b"two"));
}

/// -x {/} hands a raw leaf to the child and traps nothing
#[test]
fn x_hands_a_raw_leaf_to_the_child_and_traps_nothing() {
    let root = fresh("b2_bfd_v012_rawleaf");
    let sub = join(&root, "dir");
    fs::make_dir_all(&sub);
    fs::write(join(&sub, "ok.txt"), "");
    let raw = mk_raw_path(&sub, "", 0xff, "");
    if raw_write_file(&raw, b"") {
        clear_stdout();
        clear_stderr();
        // The leaf placeholder is the path's own bytes, so the child echoes 0xff as itself;
        // no UTF-8 decode stands between the dirent and the child, and nothing traps.
        assert!(exec_words(words!["-j", "1", "-x", "echo", "{/}", ";", "", &root]) == 0);
        let out = stdout_bytes();
        assert!(line_count_in(&out) == 3);
        assert!(count_byte_in(&out, 0xff) == 1);
        let err = stderr_bytes();
        assert!(err.len() == 0);
    }
}

/// -x reports a command that cannot start, and the run exits 1
#[test]
fn x_reports_a_command_that_cannot_start_and_the_run_exits_1() {
    let root = fresh("b2_bfd_v012_spawnfail");
    // A plain file is no program: the path as a command cannot start, so the run says so and
    // exits 1 instead of trapping or exiting 0.
    fs::write(join(&root, "plain.txt"), "");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-j", "1", "-x", "{}", ";", "", &root]) == 1);
    let err = stderr_bytes();
    assert!(holds_bytes(&err, b"could not run"));
    assert!(holds_bytes(&err, b"plain.txt"));
    let silent = stdout_bytes();
    assert!(silent.len() == 0);
}

/// -x/-X command words preserve multi-byte UTF-8 and raw non-UTF-8 bytes without trapping
#[test]
fn x_x_command_words_preserve_multi_byte_utf_8_and_raw_non_utf_8_bytes_without_trapping() {
    // A template is split by bytes: it is never cut inside a scalar, and bytes that are not UTF-8
    // survive.
    let raw_plain = b"\xff\xfe";
    assert_eq!(parse_template(raw_plain), [Token::Text(raw_plain.to_vec())]);
    let raw_tpl = b"pre\xff{}post\xfe";
    assert_eq!(rendered(raw_tpl, b"a.txt"), b"pre\xffa.txtpost\xfe");
    assert_eq!(rendered("café{}🔥", b"a.txt"), "caféa.txt🔥".as_bytes());
    let root = fresh("b2_bfd_v012_exec_raw_word");
    fs::write(join(&root, "a.txt"), "x");
    let mut raw_arg = Vec::new();
    raw_arg.push(0xff);
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words![b"-x", b"echo", &raw_arg, b";", b"", &root,]) == 0);
    let out_x = stdout_bytes();
    assert!(count_byte_in(&out_x, 0xff) == 1);
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words![b"-X", b"echo", &raw_arg, b";", b"", &root,]) == 0);
    let out_xb = stdout_bytes();
    assert!(count_byte_in(&out_xb, 0xff) == 1);
    clear_stdout();
    assert!(exec_words(words!["-x", "echo", "café", ";", "", &root]) == 0);
    let out_u8 = stdout_bytes();
    assert!(holds_bytes(&out_u8, "café"));
}

/// a template word is OS bytes, so a placeholder beside a raw 0xff survives
#[test]
fn a_template_word_is_os_bytes_so_a_placeholder_beside_a_raw_0xff_survives() {
    let spec = Exec::parse(&words![b"\xff{}"], false).unwrap();
    assert_eq!(spec.words.len(), 1);
    let mut out = Vec::new();
    expand(&spec.words[0], b"a.txt", false, None, &mut out);
    assert_eq!(count_byte_in(&out, 0xff), 1);
    assert_eq!(out.len(), 6);
}

/// `-x` and `-X` carry a template word that is not UTF-8 to the child, even with no match
#[test]
fn x_and_x_carry_a_template_word_that_is_not_utf_8_to_the_child_even_with_no_match() {
    let root = fresh("b2_bfd_v013_xtpl");
    fs::write(join(&root, "a.txt"), "");
    // The command *template* is the caller's own bytes: `echo <0xff>` holds a byte no `str`
    // can carry, so a parser reading it as text traps on the slice (a byte read never does).
    for flag in ["-x", "-X"] {
        let words = words![flag, "echo", b"\xff", ";", "", &root];
        clear_stdout();
        clear_stderr();
        assert!(exec_words(words) == 0);
        let out = stdout_bytes();
        assert!(count_byte_in(&out, 0xff) == 1);
    }
    // A search that matches nothing still parses the command: no trap, exit 0, no output.
    let bare = words!["-x", "echo", b"\xff", ";", "zzzz-no-such-name", &root];
    clear_stdout();
    clear_stderr();
    assert!(exec_words(bare) == 0);
    assert!(stdout_bytes().len() == 0);
}

/// stacked -x runs one stage per result, short-circuits a failure, and forwards result-major
#[test]
fn stacked_x_runs_one_stage_per_result_short_circuits_a_failure_and_forwards_result_major() {
    let root = fresh("b2_bfd_v013_execstage");
    for name in ["one", "two", "three"] {
        fs::write(join(&root, name), "")
    }

    // Result-major and command order: one result's two lines print together.
    clear_stdout();
    clear_stderr();
    assert!(
        exec_words(words![
            "-j", "4", "-x", "echo", "first", "{/}", ";", "-x", "echo", "second", "{/}", ";", "",
            &root
        ]) == 0
    );
    let text = stdout_text();
    assert!(text.contains("first one\nsecond one") && text.contains("first two\nsecond two"));
    assert!(text.contains("first three\nsecond three"));

    // A failed first command stops that result's later commands, but not its siblings'.
    clear_stdout();
    clear_stderr();
    assert!(
        exec_words(words![
            "-j",
            "4",
            "-x",
            "sh",
            "-c",
            "echo first-{/}; test {/} = one",
            ";",
            "-x",
            "echo",
            "second-{/}",
            ";",
            "",
            &root
        ]) == 1
    );
    let cut = stdout_text();
    assert!(cut.contains("second-one"));
    assert!(!cut.contains("second-two") && !cut.contains("second-three"));

    // The second command must see the first one's side effect even with four workers: old
    // flattened waves spawned both commands for a result at once and raced here.
    clear_stdout();
    clear_stderr();
    assert!(
        exec_words(words![
            "-j",
            "4",
            "-x",
            "sh",
            "-c",
            "sleep 0.2; echo hello > {}.txt",
            ";",
            "-x",
            "sh",
            "-c",
            "grep -q hello {}.txt",
            ";",
            "",
            &root
        ]) == 0
    );
}

/// fd 10.5.2: --path-separator rewrites printed separators only
#[test]
fn fd_10_5_2_path_separator_rewrites_printed_separators_only() {
    let root = fresh("b2_bfd_p14_sep");
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, "sub/f.txt"), "x");
    let (rc, out, _err) = cli_test_capture(words!["-C", &root, "--path-separator", ":", ""]);
    assert!(rc == 0);
    assert!(holds_bytes(&out, b"sub:f.txt"));
    assert!(!holds_bytes(&out, b"sub/f.txt"));
}

/// fd 10.5.2: --format expands {}, {/}, {//}, {.}, {/.} and honours escapes
#[test]
fn fd_10_5_2_format_expands_and_honours_escapes() {
    let root = fresh("b2_bfd_p14_format");
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, "sub/file.tar.gz"), "");
    let (rc, out, _err) = cli_test_capture(words![
        "-C",
        &root,
        "--format",
        "{/}|{//}|{.}|{/.}|{{x}}",
        "file"
    ]);
    assert!(rc == 0);
    assert!(holds_bytes(
        &out,
        b"file.tar.gz|sub|sub/file.tar|file.tar|{x}"
    ));
    let (_rc2, dirs, _e2) = cli_test_capture(words!["-C", &root, "--format", "X{}X", ""]);
    assert!(holds_bytes(&dirs, b"XsubX"));
}

/// fd 10.5.2: --batch-size caps the results one -X child receives
#[test]
fn fd_10_5_2_batch_size_caps_the_results_one_x_child_receives() {
    let root = fresh("b2_bfd_p14_batch");
    for n in ["f0", "f1", "f2", "f3", "f4"] {
        fs::write(join(&root, n), "");
    }
    let log = join(&root, "counts.log");
    let script = format!("echo $# >> {log}");
    let (rc, _out, _err) = cli_test_capture(words![
        "-C",
        &root,
        "--batch-size",
        "2",
        "-X",
        "sh",
        "-c",
        &script,
        "sh",
        "{}"
    ]);
    assert!(rc == 0);
    let counts = std::fs::read_to_string(&log).unwrap();
    // Children run in parallel, so the log's lines arrive in no fixed order: what the cap
    // promises is three children, none over two results, together covering all five.
    let counts: Vec<usize> = counts.lines().map(|line| line.parse().unwrap()).collect();
    assert_eq!(counts.len(), 3);
    assert!(counts.iter().all(|&n| n <= 2));
    assert_eq!(counts.iter().sum::<usize>(), 5);
}

/// fd 10.5.2: --hyperlink wraps each record in an OSC 8 file:// link
#[test]
fn fd_10_5_2_hyperlink_wraps_each_record_in_an_osc_8_file_link() {
    let root = fresh("b2_bfd_p14_hyper");
    fs::write(join(&root, "a.txt"), "x");
    let (rc, linked, _err) = cli_test_capture(words!["-C", &root, "--hyperlink=always", ""]);
    assert!(rc == 0);
    assert!(holds_bytes(&linked, b"\x1b]8;;file://"));
    assert!(holds_bytes(&linked, b"\x1b]8;;\x1b\\"));
    // The bare flag is auto, and the tapes are not a terminal, so no link is drawn.
    let (_rc2, plain, _e2) = cli_test_capture(words!["-C", &root, "--hyperlink", ""]);
    assert!(!holds_bytes(&plain, b"\x1b]8;;"));
}

/// fd 10.5.2: hyperlink drops ./ and spells a Windows drive with three slashes
#[test]
fn fd_10_5_2_hyperlink_drops_and_spells_a_windows_drive_with_three_slashes() {
    // The part with a Windows drive is left out: `hfd` has no Windows build.
    let mut posix_link = Vec::new();
    link(&mut posix_link, b"/roots", b"./", b"a.txt");
    assert_eq!(posix_link, b"\x1b]8;;file:///roots/a.txt\x1b\\");
    let root = fresh("b2_bfd_p14_hlink");
    fs::write(join(&root, "a.txt"), "");
    let (rc, linked, _err) = cli_test_capture(words!["-C", &root, "--hyperlink=always", "", "."]);
    assert!(rc == 0);
    assert!(holds_bytes(&linked, b"./a.txt"));
    assert!(!holds_bytes(&linked, b"/./"));
}

/// FmtTemplate.parse and parse_word_bytes share one placeholder parser with exact parity
#[test]
fn fmttemplate_parse_and_parse_word_bytes_share_one_placeholder_parser_with_exact_parity() {
    // `-x` and `--format` share one parser in `hfd`, so what is left to compare is their two ways
    // to expand a path.
    let templates = [
        "",
        "plain",
        "{}",
        "{/}",
        "{//}",
        "{.}",
        "{/.}",
        "{}|{/}|{//}|{.}|{/.}",
        "{{}}",
        "{.}}",
        "{//}}",
        "{{}",
        "}}",
        "a{{b}}c",
        "{",
        "}",
        "{x}",
        "{{{}}}",
        "{/a}",
        "pre{}mid{/}post",
        "café{}🔥",
    ];
    for template in templates {
        let tokens = parse_template(template.as_bytes());
        // A template without a placeholder is one run of text, or nothing.
        if tokens.iter().all(|token| matches!(token, Token::Text(_))) {
            assert!(tokens.len() <= 1, "{template}");
        }
        for path in ["./sub/file.tar.gz", "a", ".hidden.rs", "..dots"] {
            let mut formatted = Vec::new();
            expand(&tokens, path.as_bytes(), true, None, &mut formatted);
            assert_eq!(
                formatted,
                rendered(template, path.as_bytes()),
                "{template} {path}"
            );
        }
    }
    // Only `--format` drops the trailing separator of a directory.
    let mut dir = Vec::new();
    expand(&parse_template(b"{/}"), b"sub/dir/", true, None, &mut dir);
    assert_eq!(dir, b"dir");
    assert_eq!(rendered("{/}", b"sub/dir/"), b"");
    // An escaped closing brace beside bytes that are not UTF-8 stays text with those bytes.
    assert_eq!(
        parse_template(b"\xff{/.}}\xfe"),
        [Token::Text(b"\xff{/.}\xfe".to_vec())]
    );
}
