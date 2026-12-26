use super::*;
use crate::cli::{Command, Options, Target, parse, parse_flags};
use std::fs;
use std::os::unix::fs::MetadataExt;

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn flags_i_c_w_combine_accurately_for_both_regex_and_fixed_strings() {
    let run = |find, repl, input, fixed, letters: &[&str]| {
        let letters: Vec<String> = letters.iter().map(|l| l.to_string()).collect();
        run_fixed(find, repl, input, fixed, parse_flags(&letters).unwrap(), 0)
    };
    let foo = run("foo", "X", "foo FOO FoO bar", false, &["i"]);
    assert_eq!(foo, ("X X X bar".into(), 3));
    let undone = run("foo", "X", "foo FOO", false, &["i", "c"]);
    assert_eq!(undone, ("X FOO".into(), 1));
    let words = run("foo", "X", "foo foobar _foo foo.", false, &["w"]);
    assert_eq!(words, ("X foobar _foo X.".into(), 2));
    let both = run("a.b", "$$", "A.B a.b xa.b aXb", true, &["iw"]);
    assert_eq!(both, ("$$ $$ xa.b aXb".into(), 2));
    let anchored = run("^hello", "HI", "HELLO world", false, &["i"]);
    assert_eq!(anchored, ("HI world".into(), 1));
    let unicode = run("café", "tea", "CAFÉ café", true, &["i"]);
    assert_eq!(unicode, ("tea tea".into(), 2));
    assert!(parse_flags(&["z".into()]).is_err());
}

#[test]
fn max_replacements_caps_literal_and_regex_replacements_per_file() {
    let literal = run_fixed("x", "Y", "x-x-x-x", true, Flags::default(), 2);
    assert_eq!(literal, ("Y-Y-x-x".into(), 2));
    for (input, max, want, count) in [
        ("1 22 333 4444", 1, "N 22 333 4444", 1),
        ("1 22 333 4444", 2, "N N 333 4444", 2),
        ("1 22 333", 0, "N N N", 3),
    ] {
        assert_eq!(run_str("[0-9]+", "N", input, max), (want.into(), count));
    }
}

#[test]
fn invalid_utf8_bytes_are_preserved_verbatim_in_both_fixed_and_regex_modes() {
    let raw = b"\xfffoo\xfe 12\x80foo";
    let literal = engine_with("foo", "Z", true, Flags::default());
    let want = (b"\xffZ\xfe 12\x80Z".to_vec(), 2);
    assert_eq!(replace_bytes(&literal, raw, 0), want);
    let want = (b"\xffX\xfe X\x80X".to_vec(), 3);
    assert_eq!(replace_bytes(&engine("foo|[0-9]+", "X"), raw, 0), want);

    let json = crate::preview::format_json(1, 1, 1, Some(b"\xff"));
    let want =
        "{\"files_scanned\":1,\"files_changed\":1,\"replacements\":1,\"preview\":\"\\ufffd\"}\n";
    assert_eq!(String::from_utf8(json).unwrap(), want);
}

#[test]
fn stdin_mode_explicit_dash_help_version_dash_args_and_quiet_epipe() {
    let ok = |words: &[&str], stdin, want: &str| {
        let got = run_cap(words, stdin);
        assert_eq!(got, (0, want.into(), String::new()), "{words:?}");
    };
    ok(&["-F", "old", "new"], "old one old\n", "new one new\n");
    ok(&["-s", "cat", "dog"], "cat!\n", "dog!\n");
    ok(&["cat", "dog", "-"], "cat!\n", "dog!\n");
    let (code, out, _) = run_cap(&["-h"], "");
    assert!(code == 0 && out.contains("usage: hsd"));
    ok(&["-V"], "", "hsd 0.1.0\n");
    ok(&["only-find", "--version"], "", "hsd 0.1.0\n");
    ok(&["-F", "--", "-old", "-new"], "-old -old\n", "-new -new\n");
    let twice = ["-F", "-n", "1", "--max-replacements=2", "x", "Y"];
    ok(&twice, "x-x-x\n", "Y-Y-x\n");
    let reset = ["-F", "-n", "1", "-n", "0", "x", "Y"];
    ok(&reset, "x-x-x\n", "Y-Y-Y\n");
    assert_eq!(Tape::epipe().run(&["-F", "a", "b"]), 0);
}

#[test]
fn completions_prints_shell_scripts_rejects_unknown_shells_and_handles_broken_pipe() {
    let (code, help, err) = run_cap(&["--help"], "");
    assert!(code == 0 && err.is_empty() && help.contains("--completions SHELL"));
    assert!(help.contains("bash, zsh, or fish"));
    for shell in ["bash", "zsh", "fish"] {
        let (code, out, err) = run_cap(&["--completions", shell], "");
        assert!(code == 0 && err.is_empty() && !out.is_empty());
        assert!(out.contains("hsd") && out.contains(shell));
        assert!(out != help && !out.starts_with("usage:"));
    }
    let (code, out, err) = run_cap(&["--completions", "bogus"], "");
    assert!(code == 2 && out.is_empty() && !err.is_empty());
    assert_eq!(Tape::epipe().run(&["--completions", "bash"]), 0);
}

#[test]
fn broken_pipe_after_an_io_error_still_exits_2_in_preview_and_json_modes() {
    let dir = tempfile::tempdir().unwrap();
    let (ok, missing) = (dir.path().join("ok.txt"), dir.path().join("missing.txt"));
    fs::write(&ok, "aaa\n").unwrap();
    let (ok, missing) = (text(&ok), text(&missing));
    let run = |words: &[&str]| Tape::epipe().run(words);
    assert_eq!(run(&["-F", "-p", "a", "b", ok]), 0);
    assert_eq!(run(&["-F", "-p", "a", "b", missing, ok]), 2);
    assert_eq!(run(&["-F", "--json", "-p", "a", "b", ok]), 0);
    assert_eq!(run(&["-F", "--json", "a", "b", missing]), 2);
}

#[test]
fn preview_leaves_file_untouched_untouched_file_skips_rewrite_and_atomic_replace_works() {
    let dir = tempfile::tempdir().unwrap();
    let (changed, same) = (dir.path().join("mod.txt"), dir.path().join("same.txt"));
    fs::write(&changed, "line1\nhello world\nline3\n").unwrap();
    fs::write(&same, "nothing here\n").unwrap();
    let (same_before, changed_before) = (
        fs::metadata(&same).unwrap(),
        fs::metadata(&changed).unwrap(),
    );
    let (f, g) = (text(&changed), text(&same));

    let (code, out, err) = run_cap(&["-p", "hello", "goodbye", f, g], "");
    assert_eq!((code, &err[..]), (0, ""));
    assert!(out.contains(&format!("--- {f}\n+++ {f}\n")));
    assert!(out.contains("-hello world\n+goodbye world\n"));
    assert!(!out.contains(g));
    assert_eq!(read(&changed), "line1\nhello world\nline3\n");
    let after = fs::metadata(&changed).unwrap();
    assert_eq!(after.ino(), changed_before.ino());

    let (code, out, err) = run_cap(&["--json", "hello", "goodbye", f, g], "");
    assert_eq!((code, &err[..]), (0, ""));
    let want = "{\"files_scanned\":2,\"files_changed\":1,\"replacements\":1}\n";
    assert_eq!(out, want);
    assert_eq!(read(&changed), "line1\ngoodbye world\nline3\n");
    let after = fs::metadata(&same).unwrap();
    assert_eq!(after.ino(), same_before.ino());
    assert_eq!(after.modified().unwrap(), same_before.modified().unwrap());

    let (code, out, _) = run_cap(&["-p", "--json", "goodbye", "hi\nthere", f], "");
    assert_eq!(code, 0);
    let head = "\"files_scanned\":1,\"files_changed\":1,\"replacements\":1,\"preview\":\"";
    assert!(out.contains(head));
    assert!(out.contains(r"-goodbye world\n+hi\n+there world\n"));
    assert_eq!(read(&changed), "line1\ngoodbye world\nline3\n");
}

#[test]
fn exit_2_on_missing_file_invalid_regex_missing_capture_bad_flag_and_missing_args() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("definitely-missing-999999.txt");
    for (words, stdin, message) in [
        (
            &["foo", "bar", text(&missing)][..],
            "",
            "No such file or directory",
        ),
        (&["[unclosed", "bar"], "abc", "invalid regex"),
        (&["(foo)", "$2"], "foo", "invalid replacement"),
        (&["-f", "q", "foo", "bar"], "foo", "unknown flag"),
        (&["only-one"], "", ""),
        (&["-s", "a", "b", "file.txt"], "", ""),
    ] {
        let (code, _, err) = run_cap(words, stdin);
        assert!(code == 2 && err.contains(message), "{words:?}: {err}");
    }
}

#[test]
fn preview_handles_far_apart_hunks_with_line_count_delta_and_missing_trailing_newline() {
    let input = "1\n2\n3\naaa\n5\n6\n7\n8\n9\n10\nbbb";
    let (found, diff) = preview(&engine("aaa|bbb", "x\ny"), input, 0);
    assert_eq!(found.spans.len(), 2);
    assert!(diff.contains("@@ -2,5 +2,6 @@\n"));
    assert!(diff.contains("@@ -9,3 +10,4 @@\n"));
    assert!(diff.contains("\\ No newline at end of file\n"));
}

#[test]
fn directory_path_returns_exit_2_and_multi_file_run_still_updates_valid_files_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.txt");
    fs::write(&good, "old value\n").unwrap();
    let words = ["--json", "old", "new", text(dir.path()), text(&good)];
    let (code, out, err) = run_cap(&words, "");
    assert!(code == 2 && err.contains("is_dir"));
    let want = "{\"files_scanned\":1,\"files_changed\":1,\"replacements\":1}\n";
    assert_eq!(out, want);
    assert_eq!(read(&good), "new value\n");
}

#[test]
fn preview_on_empty_file_empty_pattern_insertion_emits_a_zero_hunk() {
    let (found, diff) = preview(&engine_with("", "hi", true, Flags::default()), "", 0);
    assert_eq!(found.spans.len(), 1);
    assert!(diff.contains("@@ -0,0 +1,1 @@\n+hi\n"));
}

#[test]
fn parse_words_distinguishes_stdin_from_a_literal_dash_file_and_rejects_stdin_with_it() {
    let parse_words = |words: &[&str]| -> Option<Options> {
        match parse(words.iter().map(|w| w.as_bytes().to_vec()).collect()) {
            Ok(Command::Run(o)) => Some(o),
            _ => None,
        }
    };
    let targets = |words: &[&str]| -> Vec<Option<Vec<u8>>> {
        let named = |t| match t {
            Target::Stdin => None,
            Target::File(p) => Some(p),
        };
        let targets = parse_words(words).unwrap().targets;
        targets.into_iter().map(named).collect()
    };
    let dash = || Some(b"-".to_vec());
    assert_eq!(targets(&["foo", "bar", "-"]), [None]);
    assert_eq!(targets(&["foo", "bar", "--", "-"]), [dash()]);
    let both = ["-f", "i", "-Fn1", "foo", "bar", "-", "--", "-"];
    assert_eq!(targets(&both), [None, dash()]);
    let operands = ["--", "-find", "-repl", "-"];
    let o = parse_words(&operands).unwrap();
    assert_eq!((&o.find[..], &o.replace[..]), ("-find", "-repl"));
    assert_eq!(targets(&operands), [dash()]);
    assert_eq!(targets(&["--stdin", "foo", "bar", "-"]), [None]);
    assert!(parse_words(&["--stdin", "foo", "bar", "--", "-"]).is_none());
}

#[test]
fn unsafe_file_reason_blocks_symlinks_and_special_files_on_write_allows_them_in_preview_and_blocks_dirs_always()
 {
    let dir = tempfile::tempdir().unwrap();
    let at = |n: &str| dir.path().join(n);
    fs::write(at("file"), "").unwrap();
    std::os::unix::fs::symlink("file", at("link")).unwrap();
    let refused = |p: &Path, preview| {
        let kind = fs::symlink_metadata(p).unwrap().file_type();
        crate::unsafe_file_reason(kind, preview).is_some()
    };
    for (path, on_write, on_preview) in [
        (&*at("file"), false, false),
        (dir.path(), true, true),
        (Path::new("/dev/null"), true, false),
        (&at("link"), true, false),
    ] {
        assert_eq!(refused(path, false), on_write, "{path:?}");
        assert_eq!(refused(path, true), on_preview, "{path:?}");
    }
}

#[test]
fn preview_allows_special_device_files_and_dev_null_while_in_place_write_refuses_them() {
    // Blood fakes an empty device in its file system layer. A FIFO whose writer has gone away is
    // a special file that reads as empty, too.
    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("special-null-dev");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    assert!(made.unwrap().success());
    let name = fifo.clone();
    let writer = std::thread::spawn(move || drop(fs::File::create(name)));
    for path in [text(&fifo), "/dev/null"] {
        let got = run_cap(&["-p", "foo", "bar", path], "");
        assert_eq!(got, (0, String::new(), String::new()));
        let (code, out, _) = run_cap(&["foo", "bar", path], "");
        assert_eq!((code, &out[..]), (2, ""));
    }
    writer.join().unwrap();
}

#[test]
fn append_preview_handles_many_matches_on_a_single_long_line_accurately_in_linear_time() {
    let line = "foo bar baz ".repeat(2000) + "\n";
    let e = engine_with("foo", "qux", true, Flags::default());
    let (found, diff) = preview(&e, &line, 0);
    assert_eq!(found.spans.len(), 2000);
    assert!(diff.contains("@@ -1,1 +1,1 @@\n-foo bar baz "));
    assert!(diff.contains("\n+qux bar baz "));
}
