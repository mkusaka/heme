//! `apps/bbat/detect_git_tests.blood`: `compute_git_changes` and `--diff` on names that git would
//! read as patterns.
use super::child;
use super::support::*;
use crate::detect::{compute_git_changes, git_diff_child_env};
use crate::types::ChangeKind;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// Change this process's environment.
fn set_env(name: &str, value: Option<&str>) {
    // SAFETY: only bodies running in a process of their own call this, while no other thread
    // uses the environment.
    unsafe {
        match value {
            Some(v) => std::env::set_var(name, v),
            None => std::env::remove_var(name),
        }
    }
}

/// Start the body without inherited `GIT_*` variables and without system or user configuration.
fn isolated_child(name: &str, root: &Path) -> Command {
    let mut cmd = child::command(name, root);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            cmd.env_remove(key);
        }
    }
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0");
    cmd
}

/// Run git in `dir` with a minimal environment, so that nothing inherited escapes the fixture.
fn dg_git_ok(dir: &Path, root: &Path, home: &Path, args: &[&str]) {
    let path = std::env::var_os("PATH").unwrap_or("/usr/bin:/bin".into());
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", path)
        .env("HOME", home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CEILING_DIRECTORIES", root)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn star_of(root: &Path) -> String {
    path_of(&root.join("repo/*.txt"))
}

fn sibling_of(root: &Path) -> String {
    path_of(&root.join("repo/sibling.txt"))
}

/// A repository with `*.txt` and `sibling.txt` staged, and `sibling.txt` modified afterward.
fn setup_staged_fixture(root: &Path) {
    let (repo, home) = (root.join("repo"), root.join("home"));
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    dg_git_ok(&repo, root, &home, &["init", "-q"]);
    write_file(star_of(root).as_ref(), "keep\n");
    write_file(sibling_of(root).as_ref(), "orig\n");
    let add = ["--literal-pathspecs", "add", "--", "*.txt", "sibling.txt"];
    dg_git_ok(&repo, root, &home, &add);
    write_file(sibling_of(root).as_ref(), "edited\n");
}

fn dg_run(flags: &[&str], path: &str) -> String {
    let base = ["--color=never", "--paging=never"];
    let flags = [&base, flags].concat();
    bt_run_file(&TestEnv::default(), false, &flags, path.into())
}

const GUTTER: [&str; 2] = ["--decorations=always", "--style=changes"];

fn check_staged_diff_outputs(root: &Path) -> bool {
    let (star, sibling) = (star_of(root), sibling_of(root));
    if !compute_git_changes(&star).is_empty() {
        return false;
    }
    let changes = compute_git_changes(&sibling);
    if changes.len() != 2 || changes[1] != ChangeKind::Modified {
        return false;
    }
    let both = [&GUTTER[..], &["--diff"]].concat();
    dg_run(&GUTTER, &star) == "keep\n"
        && dg_run(&["--diff"], &star).is_empty()
        && dg_run(&both, &star).is_empty()
        && dg_run(&GUTTER, &sibling) == "~ edited\n"
        && dg_run(&["--diff"], &sibling) == "edited\n"
}

fn check_star_edited_outputs(root: &Path) -> bool {
    let star = star_of(root);
    write_file(star.as_ref(), "keep edited\n");
    let changes = compute_git_changes(&star);
    changes.len() == 2
        && changes[1] == ChangeKind::Modified
        && dg_run(&GUTTER, &star) == "~ keep edited\n"
        && dg_run(&["--diff"], &star) == "keep edited\n"
}

pub fn verify_wildcard_child(root: &Path) -> i32 {
    if !check_staged_diff_outputs(root) {
        return 2;
    }
    // Editing the literal wildcard file itself still reports its own change.
    if !check_star_edited_outputs(root) {
        return 3;
    }
    0
}

pub fn verify_pathspec_env_child(root: &Path) -> i32 {
    // Variables of the caller must not leak into the isolated commands of the fixture.
    let (repo, home) = (root.join("iso-repo"), root.join("iso-home"));
    let (index, git) = (root.join("caller.index"), root.join("caller.git"));
    set_env("GIT_INDEX_FILE", index.to_str());
    set_env("GIT_DIR", git.to_str());
    set_env("GIT_WORK_TREE", root.join("caller-wt").to_str());
    set_env("GIT_GLOB_PATHSPECS", Some("1"));
    set_env("GIT_ICASE_PATHSPECS", Some("1"));
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    write_file(&index, "sentinel\n");
    dg_git_ok(&repo, root, &home, &["init", "-q"]);
    write_file(&repo.join("a.txt"), "ok\n");
    let add = ["--literal-pathspecs", "add", "--", "a.txt"];
    dg_git_ok(&repo, root, &home, &add);
    if std::fs::read(&index).unwrap() != b"sentinel\n" || git.exists() {
        return 7;
    }
    for name in ["GIT_INDEX_FILE", "GIT_DIR", "GIT_WORK_TREE"] {
        set_env(name, None);
    }

    // `GIT_GLOB_PATHSPECS=1` and `GIT_ICASE_PATHSPECS=1` together, then each alone.
    if !check_staged_diff_outputs(root) {
        return 11;
    }
    set_env("GIT_ICASE_PATHSPECS", None);
    if !check_staged_diff_outputs(root) {
        return 13;
    }
    set_env("GIT_GLOB_PATHSPECS", None);
    set_env("GIT_ICASE_PATHSPECS", Some("1"));
    if !check_staged_diff_outputs(root) {
        return 16;
    }
    // All three conflicting variables at once.
    set_env("GIT_GLOB_PATHSPECS", Some("1"));
    set_env("GIT_NOGLOB_PATHSPECS", Some("1"));
    if !check_staged_diff_outputs(root) {
        return 19;
    }
    0
}

#[test]
fn git_diff_child_env_strips_only_conflicting_pathspec_keys_and_skips_malformed_entries() {
    let env = |entries: &[&str]| git_diff_child_env(entries.iter().map(OsString::from).collect());
    assert_eq!(env(&["PATH=/usr/bin", "GIT_DIR=/repo/.git"]), None);
    let posix = env(&[
        "PATH=/usr/bin",
        "GIT_GLOB_PATHSPECS=1",
        "GIT_NOGLOB_PATHSPECS=1",
        "GIT_ICASE_PATHSPECS=1",
        "GIT_LITERAL_PATHSPECS=0",
        "GIT_GLOB_PATHSPECS_EXTRA=keep",
        "git_glob_pathspecs=lower",
        "GIT_DIR=/repo/.git",
        "=C:=C:\\",
        "NOEQUALS",
    ])
    .unwrap();
    let want = [
        ("PATH", "/usr/bin"),
        ("GIT_LITERAL_PATHSPECS", "0"),
        ("GIT_GLOB_PATHSPECS_EXTRA", "keep"),
        ("git_glob_pathspecs", "lower"),
        ("GIT_DIR", "/repo/.git"),
    ];
    assert_eq!(posix, want.map(|(k, v)| (k.into(), v.into())));
}

#[test]
fn compute_git_changes_and_diff_treat_wildcard_filenames_literally() {
    let td = tempdir();
    setup_staged_fixture(td.path());
    let status = isolated_child("wildcard", td.path()).status().unwrap();
    child::assert_exit(status, 0);
}

#[test]
fn compute_git_changes_and_diff_neutralize_conflicting_git_pathspec_env_vars_and_isolate_fixture_git()
 {
    let td = tempdir();
    setup_staged_fixture(td.path());
    let status = isolated_child("pathspec_env", td.path()).status().unwrap();
    child::assert_exit(status, 0);
}
