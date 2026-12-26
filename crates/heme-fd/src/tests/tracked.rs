//! `tracked_tests.blood`: `--tracked` against repositories that `git` made.

use super::support::*;
use std::process::{Command, Output};

/// Runs git in `dir` without the settings of the user, and expects it to succeed.
pub(super) fn trk_ok(dir: impl AsRef<str>, words: Words) -> Output {
    let program = std::env::var_os("GIT").unwrap_or_else(|| "git".into());
    let out = Command::new(program)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-C", dir.as_ref()])
        .args(words.iter().map(|w| std::str::from_utf8(w).unwrap()))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git failed: {err}");
    out
}

/// Writes `text` to `dir/rel` and creates the directories above it.
pub(super) fn trk_write(dir: impl AsRef<str>, rel: impl AsRef<str>, text: &str) {
    let path = join(dir, rel);
    fs::make_dir_all(&path[..path.rfind('/').unwrap()]);
    fs::write(path, text);
}

/// The lines of `text` without `prefix` and its separator, sorted.
fn trk_below(text: String, prefix: impl AsRef<str>) -> Words {
    let cut = prefix.as_ref().len() + 1;
    let lines = text.lines().map(|l| l.as_bytes()[cut..].to_vec());
    walk_test_sorted(lines.collect())
}

pub(super) fn trk_without(all: &Words, drop: &str) -> Words {
    let kept = all.iter().filter(|line| *line != drop.as_bytes());
    kept.cloned().collect()
}

/// What `git ls-files` lists, sorted.
fn ls_files(root: &str) -> Words {
    let out = trk_ok(root, words!["ls-files"]).stdout;
    probe_lines_sorted(String::from_utf8(out).unwrap())
}

/// A repository with tracked files three levels deep, a `.gitignore`, an ignored file and an
/// untracked one, so that the index names four paths.
fn trk_seed(repo: &str) {
    trk_ok(repo, words!["init", "-q"]);
    trk_write(repo, "a.txt", "a\n");
    trk_write(repo, "sub/b.rs", "bb\n");
    trk_write(repo, "sub/deep/c.txt", "ccc\n");
    trk_write(repo, ".gitignore", "*.log\n");
    trk_write(repo, "ignored.log", "log\n");
    trk_write(repo, "stray.txt", "stray\n");
    trk_ok(repo, words!["add", "-A"]);
    trk_ok(repo, words!["rm", "--cached", "-q", "stray.txt"]);
}

/// A repository whose index names files under `dir`, `dir/deep`, `other` and the root itself.
fn trk_seed_dirs(repo: &str) {
    trk_ok(repo, words!["init", "-q"]);
    trk_write(repo, "dir/a.txt", "a\n");
    trk_write(repo, "dir/deep/b.txt", "b\n");
    trk_write(repo, "other/c.txt", "c\n");
    trk_write(repo, "top.txt", "t\n");
    trk_ok(repo, words!["add", "-A"]);
}

/// Whether `-E glob` leaves the walk and `--tracked` with the same files under `root`, none of
/// them below `dir`, and `top.txt` among them.
fn trk_excl_parity(glob: &str, root: &str) -> bool {
    clear_stdout();
    if exec_words(words!["-t", "f", "-E", glob, "", root]) != 0 {
        return false;
    }
    let walked = trk_below(stdout_text(), root);
    clear_stdout();
    if exec_words(words!["--tracked", "-t", "f", "-E", glob, "", root]) != 0 {
        return false;
    }
    let tracked = trk_below(stdout_text(), root);
    same(&tracked, &walked)
        && !has(&tracked, "dir/a.txt")
        && !has(&tracked, "dir/deep/b.txt")
        && has(&tracked, "top.txt")
}

/// The number of lines when each one ends and starts with `prefix`, and none holds a NUL.
fn trk_count_prefixed_lines(raw: &[u8], prefix: &[u8]) -> Option<usize> {
    if raw.contains(&0) {
        return None;
    }
    let lines: Vec<&[u8]> = raw.split_inclusive(|&b| b == b'\n').collect();
    let good = |line: &&[u8]| line.starts_with(prefix) && line.ends_with(b"\n");
    lines.iter().all(good).then_some(lines.len())
}

/// --tracked lists exactly what git ls-files names: no untracked file, ignored or not
#[test]
fn tracked_lists_exactly_what_git_ls_files_names_no_untracked_file_ignored_or_not() {
    let root = fresh("b2_bfd_tracked_ls");
    trk_seed(&root);
    // A staged intent-to-add entry has no worktree copy of its blob but is still tracked.
    trk_write(&root, "new.txt", "n\n");
    trk_ok(&root, words!["add", "-N", "new.txt"]);
    let listed = ls_files(&root);
    assert!(has(&listed, "new.txt"));
    assert!(has(&listed, ".gitignore"));

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "", &root]) == 0);
    let all = trk_below(stdout_text(), &root);
    assert_same(&all, &listed);
    assert!(!has(&all, "stray.txt"));
    assert!(!has(&all, "ignored.log"));

    // `-H` off: the dot-entry goes, everything else stays.
    clear_stdout();
    assert!(exec_words(words!["--tracked", "", &root]) == 0);
    let shown = trk_below(stdout_text(), &root);
    assert_same(shown, trk_without(&listed, ".gitignore"));
}

/// --tracked applies -e, -d, --min-depth, --exact-depth and a path pattern
#[test]
fn tracked_applies_e_d_min_depth_exact_depth_and_a_path_pattern() {
    let root = fresh("b2_bfd_tracked_filters");
    trk_seed(&root);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-e", "rs", "", &root]) == 0);
    assert_same(trk_below(stdout_text(), &root), words!["sub/b.rs"]);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-d", "1", "", &root]) == 0);
    assert_same(
        trk_below(stdout_text(), &root),
        words![".gitignore", "a.txt"],
    );

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "--min-depth", "2", "", &root]) == 0);
    assert_same(
        trk_below(stdout_text(), &root),
        words!["sub/b.rs", "sub/deep/c.txt"],
    );

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "--exact-depth", "2", "", &root]) == 0);
    assert_same(trk_below(stdout_text(), &root), words!["sub/b.rs"]);

    // A leaf pattern never reaches a directory name; `-p` does.
    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-p", "deep/", "", &root]) == 0);
    assert_same(trk_below(stdout_text(), &root), words!["sub/deep/c.txt"]);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-E", "*.rs", "", &root]) == 0);
    assert_same(
        trk_below(stdout_text(), &root),
        words![".gitignore", "a.txt", "sub/deep/c.txt"],
    );
}

/// --tracked from a subdirectory lists that subtree, named under the root given
#[test]
fn tracked_from_a_subdirectory_lists_that_subtree_named_under_the_root_given() {
    let root = fresh("b2_bfd_tracked_sub");
    trk_seed(&root);
    let sub = join(&root, "sub");

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "", &sub]) == 0);
    assert_same(trk_below(stdout_text(), &sub), words!["b.rs", "deep/c.txt"]);
}

/// --tracked reads only the index: a deleted path still lists until a filter stats it
#[test]
fn tracked_reads_only_the_index_a_deleted_path_still_lists_until_a_filter_stats_it() {
    let root = fresh("b2_bfd_tracked_del");
    trk_seed(&root);
    fs::remove(join(&root, "sub/b.rs"));

    // The index still names it, and plain `--tracked` never asks the worktree.
    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "", &root]) == 0);
    let all = trk_below(stdout_text(), &root);
    assert!(has(&all, "sub/b.rs"));

    // `-S` asks the worktree, so a missing file is not a match.
    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-S", "+0b", "", &root]) == 0);
    let sized = trk_below(stdout_text(), &root);
    assert!(!has(&sized, "sub/b.rs"));
    assert!(has(&sized, "a.txt"));
}

/// --tracked answers -t f, -t l, -t x, -t e and -t d from the index's own kinds
#[test]
fn tracked_answers_t_f_t_l_t_x_t_e_and_t_d_from_the_indexs_own_kinds() {
    let root = fresh("b2_bfd_tracked_types");
    // `ln -s` and `chmod +x` are POSIX programs, so Windows creates neither a symlink entry
    // nor an execute bit and the expectations below follow what the host can hold.
    let posix = true;
    trk_ok(&root, words!["init", "-q"]);
    trk_write(&root, "a.txt", "a\n");
    trk_write(&root, "empty.txt", "");
    trk_write(&root, "run.sh", "#!/bin/sh\n");
    trk_ok(&root, words!["add", "-A"]);
    if posix {
        assert!(trk_run_proc(words![
            "ln",
            "-s",
            "a.txt",
            join(&root, "link.txt")
        ]));
        trk_ok(&root, words!["add", "-A"]);
        assert!(trk_run_proc(words!["chmod", "+x", join(&root, "run.sh")]));
    }
    // A submodule entry: the index names a commit at `vendor/lib`, a directory in the worktree.
    trk_ok(
        &root,
        words![
            "update-index",
            "--add",
            "--cacheinfo",
            "160000,1111111111111111111111111111111111111111,vendor/lib"
        ],
    );

    assert_same(
        ls_files(&root),
        probe_lines_sorted(if posix {
            "a.txt\nempty.txt\nlink.txt\nrun.sh\nvendor/lib\n"
        } else {
            "a.txt\nempty.txt\nrun.sh\nvendor/lib\n"
        }),
    );

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-t", "l", "", &root]) == 0);
    assert_same(
        trk_below(stdout_text(), &root),
        probe_lines_sorted(if posix { "link.txt\n" } else { "" }),
    );

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-t", "x", "", &root]) == 0);
    assert_same(
        trk_below(stdout_text(), &root),
        probe_lines_sorted(if posix { "run.sh\n" } else { "" }),
    );

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-t", "e", "", &root]) == 0);
    assert_same(trk_below(stdout_text(), &root), words!["empty.txt"]);

    // The submodule entry is the one directory the index can name, and a printed directory
    // keeps the separator `bfd` puts on every directory.
    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-t", "d", "", &root]) == 0);
    assert_same(trk_below(stdout_text(), &root), words!["vendor/lib/"]);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-t", "f", "", &root]) == 0);
    assert_same(
        trk_below(stdout_text(), &root),
        words!["a.txt", "empty.txt", "run.sh"],
    );
}

/// --tracked -t x probes a worktree path past the 256-byte stack buffer
#[test]
fn tracked_t_x_probes_a_worktree_path_past_the_256_byte_stack_buffer() {
    let root = fresh("b2_bfd_tracked_longpath");
    trk_ok(&root, words!["init", "-q"]);
    // `--tracked` joins the root with the index path, so nesting real directories until the
    // worktree path itself is past 256 bytes makes the `-t x` probe take `access_bytes`'s
    // heap branch; that buffer must stay live through `faccessat`.
    let mut rel = "d0123456789abcdef0123456789abcdef".to_string();
    while rel.len() < 280 {
        rel = join(&rel, "d0123456789abcdef0123456789abcdef");
    }
    let rel_exec = join(&rel, "exec_target");
    let rel_plain = join(&rel, "plain_target");
    trk_write(&root, &rel_exec, "");
    trk_write(&root, &rel_plain, "");
    let abs_exec = join(&root, &rel_exec);
    let abs_plain = join(&root, &rel_plain);
    assert!(abs_exec.len() >= 256);
    assert!(trk_run_proc(words!["chmod", "0755", &abs_exec]));
    assert!(trk_run_proc(words!["chmod", "0644", &abs_plain]));
    trk_ok(&root, words!["add", "-A"]);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-t", "x", "", &root]) == 0);
    let listed = stdout_text();
    assert!(listed.contains("exec_target") && !listed.contains("plain_target"));
}

/// --tracked honours -0, --max-results, -1, -q, -a and --strip-cwd-prefix
#[test]
fn tracked_honours_0_max_results_1_q_a_and_strip_cwd_prefix() {
    let root = fresh("b2_bfd_tracked_output");
    trk_seed(&root);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-0", "", &root]) == 0);
    let nul = stdout_bytes();
    assert!(nul.len() > 0);
    let mut commas = 0;
    for i in 0..nul.len() {
        if nul[i] == 0 {
            commas += 1
        };
    }
    assert!(commas == 4);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "--max-results", "2", "", &root]) == 0);
    assert!(probe_lines_sorted(stdout_text()).len() == 2);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-1", "", &root]) == 0);
    assert_same(trk_below(stdout_text(), &root), words![".gitignore"]);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-q", "", &root]) == 0);
    assert!(probe_lines_sorted(stdout_text()).len() == 0);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-q", "no-such-name", &root]) == 1);

    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-a", "-d", "1", "", &root]) == 0);
    let abs = probe_lines_sorted(stdout_text());
    assert!(has(&abs, join(&root, "a.txt")));

    // The prefix rule is the walk's own: `--strip-cwd-prefix` beside an explicit PATH is
    // refused, because the PATH's prefix is the one that would have to go.
    clear_stdout();
    assert!(
        exec_words(words![
            "--tracked",
            "-H",
            "--strip-cwd-prefix=never",
            "",
            &root
        ]) == 2
    );
}

/// --tracked --changed-within and --changed-before ask the worktree's clock
#[test]
fn tracked_changed_within_and_changed_before_ask_the_worktrees_clock() {
    let root = fresh("b2_bfd_tracked_time");
    trk_seed(&root);

    clear_stdout();
    assert!(
        exec_words(words![
            "--tracked",
            "-H",
            "--changed-within",
            "1h",
            "",
            &root
        ]) == 0
    );
    assert!(trk_below(stdout_text(), &root).len() == 4);

    // Every file here was just written, so none predates an hour ago.
    clear_stdout();
    assert!(
        exec_words(words![
            "--tracked",
            "-H",
            "--changed-before",
            "1h",
            "",
            &root
        ]) == 0
    );
    assert!(trk_below(stdout_text(), &root).len() == 0);
}

/// --tracked -x hands the tracked paths to one command run per result
#[test]
fn tracked_x_hands_the_tracked_paths_to_one_command_run_per_result() {
    // `touch` is a POSIX program; the `-x` capture itself is host-independent.
    let root = fresh("b2_bfd_tracked_exec");
    trk_seed(&root);

    clear_stdout();
    assert!(
        exec_words(words![
            "--tracked",
            "-H",
            "-d",
            "1",
            "",
            &root,
            "-x",
            "touch",
            "{}.hit"
        ]) == 0
    );
    // The command owns the records, so nothing is printed, and one run per result touched it.
    assert!(probe_lines_sorted(stdout_text()).len() == 0);
    let hit = std::fs::metadata(join(&root, "a.txt.hit")).unwrap();
    assert!(hit.is_file());
    // Only the depth-one results ran, so nothing deeper was touched.
    let deeper = std::fs::exists(join(&root, "sub/b.rs.hit")).unwrap();
    assert!(!deeper);
}

/// --tracked outside a repository fails with a clear message and exit 1
#[test]
fn tracked_outside_a_repository_fails_with_a_clear_message_and_exit_1() {
    let root = fresh("b2_bfd_tracked_norepo");
    trk_write(&root, "a.txt", "a\n");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--tracked", "", &root]) == 1);
    assert!(stdout_text().len() == 0);
    assert!(stderr_text().contains("not a git repository"));
}

/// --tracked -x and -X exit 1 outside a repository and 0 with no matches inside one
#[test]
fn tracked_x_and_x_exit_1_outside_a_repository_and_0_with_no_matches_inside_one() {
    let norepo = fresh("b2_bfd_tracked_norepo_exec");
    trk_write(&norepo, "a.txt", "a\n");

    let (rc_x, out_x, err_x) =
        cli_test_capture(words!["--tracked", "", &norepo, "-x", "echo", "{}"]);
    assert!(rc_x == 1 && out_x.len() == 0);
    assert!(holds_bytes(&err_x, b"not a git repository"));
    assert!(!holds_bytes(&err_x, b"could not run"));

    let (rc_batch, out_batch, err_batch) =
        cli_test_capture(words!["--tracked", "", &norepo, "-X", "echo", "{}"]);
    assert!(rc_batch == 1 && out_batch.len() == 0);
    assert!(holds_bytes(&err_batch, b"not a git repository"));
    assert!(!holds_bytes(&err_batch, b"could not run"));

    let repo = fresh("b2_bfd_tracked_nomatch_exec");
    trk_ok(&repo, words!["init", "-q"]);

    // Fresh repository with no staged entries yet: searched, zero matches, exit 0.
    let (rc_ex, out_ex, err_ex) =
        cli_test_capture(words!["--tracked", "", &repo, "-x", "echo", "{}"]);
    assert!(rc_ex == 0 && out_ex.len() == 0 && err_ex.len() == 0);
    let (rc_eb, out_eb, err_eb) =
        cli_test_capture(words!["--tracked", "", &repo, "-X", "echo", "{}"]);
    assert!(rc_eb == 0 && out_eb.len() == 0 && err_eb.len() == 0);

    // Populated repository whose index has no entries matching the pattern: exit 0.
    trk_write(&repo, "a.txt", "a\n");
    trk_ok(&repo, words!["add", "-A"]);
    let (rc_0, out_0, err_0) = cli_test_capture(words!["--tracked", "no-such-name", &repo]);
    assert!(rc_0 == 0 && out_0.len() == 0 && err_0.len() == 0);
    let (rc_0x, out_0x, err_0x) = cli_test_capture(words![
        "--tracked",
        "no-such-name",
        &repo,
        "-x",
        "echo",
        "{}"
    ]);
    assert!(rc_0x == 0 && out_0x.len() == 0 && err_0x.len() == 0);
    let (rc_0b, out_0b, err_0b) = cli_test_capture(words![
        "--tracked",
        "no-such-name",
        &repo,
        "-X",
        "echo",
        "{}"
    ]);
    assert!(rc_0b == 0 && out_0b.len() == 0 && err_0b.len() == 0);
}

/// --tracked is one option, and the help says so
#[test]
fn tracked_is_one_option_and_the_help_says_so() {
    let on = parse(words!["--tracked", ""]);
    assert!(on.tracked);
    let off = parse(words!["", ""]);
    assert!(!off.tracked);
    assert!(crate::USAGE.contains("--tracked"));
    // A short bundle never invents a `-t`-style meaning for it.
    let typed = parse(words!["--tracked", "-t", "f", ""]);
    assert!(typed.tracked && typed.wants.len() == 1);
}

/// --tracked -E shuts out a directory's files exactly as the walk does
#[test]
fn tracked_e_shuts_out_a_directorys_files_exactly_as_the_walk_does() {
    let root = fresh("b2_bfd_tracked_excl");
    trk_seed_dirs(&root);
    assert!(trk_excl_parity("dir", &root));
    assert!(trk_excl_parity("/dir", &root));
    assert!(trk_excl_parity("dir/", &root));
    assert!(trk_excl_parity("{dir,other}", &root));
    assert!(trk_excl_parity("dir/*", &root));
}

/// --tracked follows a symlinked directory root the way the walk does
#[test]
fn tracked_follows_a_symlinked_directory_root_the_way_the_walk_does() {
    // Creating a symlink needs `ln -s` here.
    let root = fresh("b2_bfd_tracked_linkroot");
    let fence = fresh("b2_bfd_tracked_linkfence");
    trk_seed(&root);
    let link = join(&fence, "repo");
    assert!(trk_run_proc(words!["ln", "-s", &root, &link]));
    let listed = ls_files(&root);

    // `/tmp` is a symlink on macOS and so is this root: the PATH is a directory once its one
    // link is followed, and the index above it is the repository it names.
    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "", &link]) == 0);
    assert_same(trk_below(stdout_text(), &link), &listed);
}

/// --tracked -p prints the relative record under a relative root, not an absolute one
#[test]
fn tracked_p_prints_the_relative_record_under_a_relative_root_not_an_absolute_one() {
    let root = fresh("b2_bfd_tracked_p_prefix");
    trk_seed(&root);
    // `-p` resolves the current directory for its subject; that must never change what the
    // record prints. A root named relatively is the shape that tells the two apart.
    let cwd = fs::resolve(".");
    let rel_root =
        String::from_utf8(crate::paths::relative(cwd.as_bytes(), root.as_bytes())).unwrap();
    clear_stdout();
    assert!(
        exec_words(words![
            "--tracked",
            "-H",
            "-p",
            "-F",
            format!("{cwd}/"),
            &rel_root
        ]) == 0
    );
    let got = probe_lines_sorted(stdout_text());
    let mut want = vec![];
    want.push(join(&rel_root, ".gitignore").into_bytes());
    want.push(join(&rel_root, "a.txt").into_bytes());
    want.push(join(&rel_root, "sub/b.rs").into_bytes());
    want.push(join(&rel_root, "sub/deep/c.txt").into_bytes());
    assert_same(got, &want);
    // A pattern the printed path could hold but the absolute subject cannot selects nothing:
    // the subject `-p` matches is still `$PWD/`-rooted under a relative root.
    clear_stdout();
    assert!(exec_words(words!["--tracked", "-H", "-p", "-g", "^\\.", &rel_root]) == 0);
    assert!(probe_lines_sorted(stdout_text()).len() == 0);
}

/// --tracked prints records relative to --base-directory's base, not to the caller
#[test]
fn tracked_prints_records_relative_to_base_directorys_base_not_to_the_caller() {
    let root = fresh("b2_bfd_tracked_base");
    trk_seed(&root);
    // The base is the repository itself, and PATH names a directory inside it: the index is
    // read under the base and the record prints the way the walk prints it, `sub/b.rs`.
    clear_stdout();
    assert!(exec_words(words!["-C", &root, "--tracked", "-H", "", "sub"]) == 0);
    let shown = probe_lines_sorted(stdout_text());
    assert_same(shown, words!["sub/b.rs", "sub/deep/c.txt"]);
}

/// --tracked -x/-X captures >=64 KiB without leaking to stdout and routes stacked -x via run_many
#[test]
fn tracked_x_x_captures_64_kib_without_leaking_to_stdout_and_routes_stacked_x_via_run_many() {
    let root = fresh("b2_bfd_tracked_64k_exec");
    let seed = r#"set -e
cd "$1"
git init -q
blob=$(printf '' | git hash-object -w --stdin)
awk -v b="$blob" 'BEGIN {
  pad = "0123456789012345678901234567890123456789"
  for (i = 0; i < 2100; i++) printf "100644 blob %s\td_%s/entry_%04d.txt\n", b, pad, i
  xpad = pad pad pad pad "01234567890123456789"
  for (i = 0; i < 400; i++) printf "100644 blob %s\tx_%s_%04d.txt\n", b, xpad, i
  for (i = 1; i <= 3; i++) printf "100644 blob %s\ts_%d.txt\n", b, i
}' | git update-index --index-info
"#;
    assert!(trk_run_proc(words!["sh", "-c", seed, "sh", &root]));

    // Zero matches: neither -x nor -X prints or fails.
    let (rc0x, out0x, _e0x) = cli_test_capture(words![
        "-C",
        &root,
        "--tracked",
        "^no_such_entry$",
        "-x",
        "echo",
        "M:{}"
    ]);
    assert!(rc0x == 0 && out0x.len() == 0);
    let (rc0batch, out0batch, _e0batch) = cli_test_capture(words![
        "-C",
        &root,
        "--tracked",
        "^no_such_entry$",
        "-X",
        "echo",
        "M:{}"
    ]);
    assert!(rc0batch == 0 && out0batch.len() == 0);

    // Single match: exact single invocation for both -x and -X (`-x`/`-X` keeps `./`).
    let (rc1x, out1x, _e1x) = cli_test_capture(words![
        "-C",
        &root,
        "--tracked",
        "^entry_0000\\.txt$",
        "-x",
        "echo",
        "M:{}"
    ]);
    assert!(rc1x == 0 && trk_count_prefixed_lines(&out1x, b"M:./d_") == Some(1));
    let (rc1batch, out1batch, _e1batch) = cli_test_capture(words![
        "-C",
        &root,
        "--tracked",
        "^entry_0000\\.txt$",
        "-X",
        "echo",
        "M:{}"
    ]);
    assert!(rc1batch == 0 && trk_count_prefixed_lines(&out1batch, b"M:./d_") == Some(1));

    // >= 64 KiB with -X: 2,100 entries (~121 KiB relative blob, well over 64 KiB std.io.STDOUT_BUFFER_BYTES).
    // Every stdout line must be a `B:<count>` line from the child; zero raw paths or NULs leak.
    let (rcbatch, outbatch, _ebatch) = cli_test_capture(words![
        "-C",
        &root,
        "--tracked",
        "^entry_",
        "-X",
        "sh",
        "-c",
        r#"echo "B:$#""#,
        "sh",
        "{}"
    ]);
    assert!(rcbatch == 0);
    assert!(trk_count_prefixed_lines(&outbatch, b"B:").is_some());
    let x_text = String::from_utf8_lossy(&outbatch);
    let x_lines = probe_lines_sorted(&x_text);
    let mut x_total = 0;
    for i in 0..x_lines.len() {
        let ln = &x_lines[i];
        x_total += std::str::from_utf8(&ln[2..ln.len()])
            .unwrap()
            .parse::<usize>()
            .unwrap();
    }
    assert!(x_total == 2100);

    // >= 64 KiB with -x: 400 entries x ~192 bytes (~76.8 KiB relative blob, over 64 KiB).
    let (rcx, outx, _ex) = cli_test_capture(words![
        "-C",
        &root,
        "--tracked",
        "-j",
        "8",
        "^x_",
        "-x",
        "echo",
        "M:{}"
    ]);
    assert!(rcx == 0);
    assert!(trk_count_prefixed_lines(&outx, b"M:./x_") == Some(400));

    // Stacked -x must run through Exec.run_many: result-major order and failure short-circuit.
    let (rcs, outs, _es) = cli_test_capture(words![
        "-C",
        &root,
        "--tracked",
        "-j",
        "1",
        "^s_",
        "-x",
        "echo",
        "1-{/}",
        ";",
        "-x",
        "echo",
        "2-{/}",
    ]);
    assert!(rcs == 0);
    let s_text = String::from_utf8_lossy(&outs);
    assert!(s_text == "1-s_1.txt\n2-s_1.txt\n1-s_2.txt\n2-s_2.txt\n1-s_3.txt\n2-s_3.txt\n");

    let (rcf, outf, _ef) = cli_test_capture(words![
        "-C",
        &root,
        "--tracked",
        "-j",
        "2",
        "^s_",
        "-x",
        "sh",
        "-c",
        "echo 1-{/}; test {/} = s_1.txt",
        ";",
        "-x",
        "echo",
        "2-{/}",
    ]);
    assert!(rcf == 1);
    let f_text = String::from_utf8_lossy(&outf);
    assert!(f_text.contains("1-s_1.txt\n2-s_1.txt"));
    assert!(!f_text.contains("2-s_2.txt") && !f_text.contains("2-s_3.txt"));
}
