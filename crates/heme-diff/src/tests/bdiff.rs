//! `bdiff_tests.blood`.
use super::*;
use crate::compare::Space;
use crate::content::same_without_cr;
use crate::content::{BATCH, SCAN_CHUNK, compare, equal_lines, loaded, open, parallel_prefix};
use crate::fold::same_lines;
use crate::patch::{Refusal, apply};
use std::ffi::OsString;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStringExt;
use tempfile::TempDir;

/// The exit code and the output for two texts named `a` and `b`.
fn captured(a: &str, b: &str, flags: &[&str]) -> (i32, String) {
    captured_bytes(a.as_bytes(), b.as_bytes(), flags)
}

fn captured_bytes(a: &[u8], b: &[u8], flags: &[&str]) -> (i32, String) {
    take_output();
    let code = loaded(a, b, &parse(flags), &fixed_pair()).unwrap();
    (code, String::from_utf8(take_output()).unwrap())
}

fn rendered(a: &str, b: &str, flags: &[&str]) -> String {
    captured(a, b, flags).1
}

struct Files(TempDir);

impl Files {
    fn new() -> Files {
        Files(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> String {
        self.0.path().join(name).to_str().unwrap().into()
    }

    fn write(&self, name: &str, data: impl AsRef<[u8]>) -> String {
        std::fs::write(self.0.path().join(name), data).unwrap();
        self.path(name)
    }
}

#[track_caller]
fn assert_output(want: &str) {
    assert_text(&take_output(), want);
}

#[test]
fn colors_reset_before_each_newline_and_a_header_shaped_edit_stays_red_or_green() {
    let got = rendered(
        "  same\n-- old",
        "  same\n++ new",
        &["-u", "-La", "-Lb", "--color=always"],
    );
    assert_eq!(
        got,
        "\x1b[1m--- a\x1b[0m\n\x1b[1m+++ b\x1b[0m\n\x1b[36m@@ -1,2 +1,2 @@\x1b[0m\n   same\n\x1b[31m--- old\x1b[0m\n\\ No newline at end of file\n\x1b[32m+++ new\x1b[0m\n\\ No newline at end of file\n"
    );
    assert_eq!(
        rendered("x\n", "y\n", &["--color=always"]),
        "\x1b[36m1c1\x1b[0m\n\x1b[31m< x\x1b[0m\n---\n\x1b[32m> y\x1b[0m\n"
    );
}

#[test]
fn normal_is_the_default_and_unified_and_context_use_different_timestamp_layouts() {
    assert_eq!(rendered("a\n", "b\n", &[]), "1c1\n< a\n---\n> b\n");
    assert_eq!(
        rendered("", "x\n", &["-u", "-Lold"]),
        "--- old\n+++ b\t1970-01-01 00:00:00.000000000 +0000\n@@ -0,0 +1 @@\n+x\n"
    );
    assert_eq!(
        rendered("a\nc\n", "a\nb\nc\n", &["-c"]),
        "*** a\tThu Jan  1 00:00:00 1970\n--- b\tThu Jan  1 00:00:00 1970\n***************\n*** 1,2 ****\n--- 1,3 ----\n  a\n+ b\n  c\n"
    );
    assert_eq!(
        rendered("a\nb\n", "x\nb\n", &["-C0", "-LO", "-LN"]),
        "*** O\n--- N\n***************\n*** 1 ****\n! a\n--- 1 ----\n! x\n"
    );
}

#[test]
fn reverse_ed_escapes_its_own_terminator_and_rcs_preserves_a_partial_final_line() {
    assert_eq!(
        rendered("a\nb\nc\n", "x\nb\n.\ntail\n", &["-e"]),
        "3c\n..\n.\ns/.//\na\ntail\n.\n1c\nx\n.\n"
    );
    assert_eq!(
        rendered("a\nb\nc\n", "x\nb\ny", &["-n"]),
        "d1 1\na1 1\nx\nd3 1\na3 1\ny"
    );
    assert_eq!(captured("a", "a\n", &["-e"]), (2, String::new()));
}

#[test]
fn apply_distinguishes_ok_mismatch_bad_and_multi_file_patches() {
    let patch = b"--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+B\n";
    assert_eq!(apply(b"a\nb\n", patch).unwrap(), b"a\nB\n");
    assert_eq!(apply(b"x\ny\n", patch), Err(Refusal::Mismatch));
    assert_eq!(apply(b"a\n", b"not a patch at all\n"), Err(Refusal::Bad));
    assert_eq!(apply(b"a\n", b"@@ -1 +1\n-a\n+b\n"), Err(Refusal::Bad));
    let two = b"--- a/1\n+++ b/1\n@@ -1 +1 @@\n-a\n+A\n--- a/2\n+++ b/2\n@@ -1 +1 @@\n-x\n+X\n";
    assert_eq!(apply(b"a\n", two), Err(Refusal::MultiFile));
}

#[test]
fn runs_cover_identical_empty_binary_dash_prefixed_files_and_epipe() {
    let d = Files::new();
    let fa = d.write("-a.txt", "one\ntwo\nthree\n");
    let fb = d.write("-b.txt", "one\nTWO\nthree\n");
    let (empty1, empty2) = (d.write("e1.txt", ""), d.write("e2.txt", ""));
    let (bin1, bin2) = (d.write("b1.bin", [0, 1, 2]), d.write("b2.bin", [0, 1, 3]));
    let missing = d.path("missing.txt");
    for (args, code) in [
        (&["--", &fa, &fa][..], 0),
        (&["-q", "--", &fa, &fb], 1),
        (&["--stat", &fa, &fa], 0),
        (&["--stat", &fa, &fb], 1),
        (&["--color=always", &fa, &fb], 1),
        (&[&empty1, &empty2], 0),
        (&[&empty1, &fa], 1),
        (&[&fa, &empty1], 1),
        (&[&bin1, &bin1], 0),
        (&[&bin1, &bin2], 1),
        (&["-a", &bin1, &bin2], 1),
        (&[&fa, &missing], 2),
        (&["only_one"], 2),
        (&["-h"], 0),
        (&["-V"], 0),
    ] {
        assert_eq!(exec(args), code, "{args:?}");
    }
    let patch = unified(b"one\ntwo\nthree\n", b"one\nTWO\nthree\n", &fa, &fb, 3);
    let (patch, out) = (d.write("p.diff", patch), d.path("out.txt"));
    assert_eq!(exec(&["--apply", "--check", &patch, &fa]), 0);
    assert_eq!(exec(&["--apply", "-o", &out, &patch, &fa]), 0);
    assert_eq!(std::fs::read(out).unwrap(), b"one\nTWO\nthree\n");
    capture::with(|s| s.fault = Some(libc::EPIPE));
    assert_eq!((exec(&["-h"]), exec(&["-V"])), (2, 2));
    capture::with(|s| s.fault = Some(libc::ENOSPC));
    assert_eq!(exec(&["-V"]), 2);
}

const LONG_LINE: &str = "same line padding across 128 KiB streaming chunk boundary 0123456789\n";

#[test]
fn streaming_compare_covers_multi_chunk_identical_late_mismatch_and_directory_error() {
    let d = Files::new();
    let text = LONG_LINE.repeat(2000).into_bytes();
    let n = text.len();
    assert!(n > SCAN_CHUNK && n < BATCH);
    let with = |changes: &[(usize, u8)]| {
        let mut text = text.clone();
        changes.iter().for_each(|(at, b)| text[*at] = *b);
        text
    };
    let (fa, fb) = (d.write("a.txt", &text), d.write("b.txt", &text));
    let fc = d.write("c.txt", with(&[(n - 2, b'X')]));
    let sub = d.path("sub");
    std::fs::create_dir(&sub).unwrap();
    for (args, code) in [
        (&[&fa[..], &fb][..], 0),
        (&["-q", &fa, &fb], 0),
        (&[&fa, &fc], 1),
        (&["-q", &fa, &fc], 1),
        (&[&fa, &sub], 2),
        (&[&sub, &fa], 2),
    ] {
        assert_eq!(exec(args), code, "{args:?}");
    }
    let bin_a = d.write("bin_a.bin", with(&[(10, 0)]));
    let bin_b = d.write("bin_b.bin", with(&[(10, 0), (n - 2, b'Y')]));
    assert_eq!(exec(&[&bin_a, &bin_a]), 0);
    assert_eq!(exec(&["-q", &bin_a, &bin_b]), 1);
    assert_eq!(exec(&[&bin_a, &bin_b]), 1);
}

#[test]
fn equal_binary_bytes_are_identical_and_a_and_q_override_binary_notices() {
    let (a, b) = ([0, 1, 2, 255], [0, 1, 3, 255]);
    assert_eq!(captured_bytes(&a, &a, &[]), (0, String::new()));
    assert_eq!(
        captured_bytes(&a, &b, &[]),
        (1, "Binary files a and b differ\n".into())
    );
    assert_eq!(captured_bytes(&a, &b, &["-q"]).1, "Files a and b differ\n");
    assert_eq!(
        rendered("a\0\n", "b\0\n", &["-a"]),
        "1c1\n< a\0\n---\n> b\0\n"
    );
}

#[test]
fn stdin_dash_operand_works_for_diff_stat_and_apply_and_rejects_apply_dash_dash() {
    let d = Files::new();
    let (same, other) = (d.write("same.txt", "a\nb\n"), d.write("diff.txt", "a\nc\n"));
    let text = "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+c\n";
    let patch = d.write("p.patch", text);
    let cut = d.write("trunc.patch", text.trim_end());
    let (out, out2) = (d.path("out.txt"), d.path("out2.txt"));
    for (args, code) in [
        (&["-", &same[..]][..], 0),
        (&[&same, "-"], 0),
        (&["-", &other], 1),
        (&[&other, "-"], 1),
        (&["-", "-"], 0),
        (&["--stat", "-", &other], 1),
        (&["--stat", "-", "-"], 0),
        (&["--apply", "-o", &out, &patch, "-"], 0),
        (&["--apply", "-", "-"], 2),
        (&["--apply", &cut, &same], 2),
    ] {
        feed("a\nb\n");
        assert_eq!(exec(args), code, "{args:?}");
    }
    assert_eq!(std::fs::read(out).unwrap(), b"a\nc\n");
    feed(text);
    assert_eq!(exec(&["--apply", "-o", &out2, "-", &same]), 0);
    assert_eq!(std::fs::read(out2).unwrap(), b"a\nc\n");
}

#[test]
fn s_q_binary_parity_empty_o_rejection_and_streaming_stat_match_gnu_diff() {
    let d = Files::new();
    let (fa, fb) = (
        d.write("a.txt", "one\ntwo\n"),
        d.write("b.txt", "one\ntwo\n"),
    );
    let b1 = d.write("b1.bin", [0, 1, 2]);
    let b2 = d.write("b2.bin", [0, 1, 3]);
    let b3 = d.write("b3.bin", [0, 1, 3, 4]);
    let patch = d.write(
        "p.diff",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n one\n-two\n+three\n",
    );
    let identical = |a: &str, b: &str| format!("Files {a} and {b} are identical\n");
    let labels = [
        "--report-identical-files",
        "--label",
        "LA",
        "--label",
        "LB",
        &fa,
        &fa,
    ];
    for (args, code, want) in [
        (&["-s", &fa, &fb][..], 0, identical(&fa, &fb)),
        (&labels, 0, identical("LA", "LB")),
        (&["-s", "-", "-"], 0, identical("-", "-")),
        (&["-s", "-q", &b1, &b1], 0, identical(&b1, &b1)),
        (&["--stat", "-s", &b1, &b1], 0, identical(&b1, &b1)),
        (
            &["-q", &b1, &b2],
            1,
            format!("Files {b1} and {b2} differ\n"),
        ),
        (
            &["-q", &b1, &b3],
            1,
            format!("Files {b1} and {b3} differ\n"),
        ),
        (
            &["-u", &b1, &b2],
            1,
            format!("Binary files {b1} and {b2} differ\n"),
        ),
        (&["--apply", "-o", "", &patch, &fa], 2, String::new()),
    ] {
        assert_eq!(exec(args), code, "{args:?}");
        assert_output(&want);
    }
    let big = LONG_LINE.repeat(2000);
    let (big_a, big_b) = (d.write("big_a.txt", &big), d.write("big_b.txt", &big));
    assert_eq!(exec(&["--stat", &big_a, &big_b]), 0);
    assert_output(&format!("{big_a} -> {big_b}: +0 -0 (2000 unchanged)\n"));
    let cr_a = d.write("cr_a.txt", "x\n".repeat(65_536));
    let cr_b = d.write("cr_b.txt", "x\r\n".to_string() + &"x\n".repeat(65_536));
    assert_eq!(exec(&["--strip-trailing-cr", &cr_a, &cr_b]), 1);
    assert_output("65536a65537\n> x\n");
}

#[test]
fn ignore_modes_align_normalized_lines_but_print_original_bytes() {
    for (a, b, flags, want) in [
        (
            "A\nX\n",
            "a\nY\n",
            &["-ui", "-La", "-Lb"][..],
            "--- a\n+++ b\n@@ -1,2 +1,2 @@\n A\n-X\n+Y\n",
        ),
        ("a b\n", "a\tb\n", &["-w"], ""),
        ("a \n", "a\n", &["-b"], ""),
        ("a\n\nb\n", "a\nb\n", &["-B"], ""),
        (
            "a\n\nb\n",
            "a\nx\nb\n",
            &["-uB", "-La", "-Lb"],
            "--- a\n+++ b\n@@ -1,3 +1,3 @@\n a\n-\n+x\n b\n",
        ),
        (
            "a\n\nb\n",
            "a\nx\nb\n",
            &["--normal", "-B"],
            "2c2\n< \n---\n> x\n",
        ),
        (
            "a\nx\nb\n\nc\n",
            "a\ny\nb\nc\n",
            &["-uB", "-La", "-Lb"],
            "--- a\n+++ b\n@@ -1,5 +1,4 @@\n a\n-x\n+y\n b\n-\n c\n",
        ),
        (
            "a\nx\nb\n\nc\n",
            "a\ny\nb\nc\n",
            &["--normal", "-B"],
            "2c2\n< x\n---\n> y\n",
        ),
        ("a", "a\n", &["-b"], ""),
        ("a", "a\n", &["-w"], ""),
        ("a\nb\n", "a\nc\n", &["--normal"], "2c2\n< b\n---\n> c\n"),
        (
            "A\nX\n",
            "a\nY\n",
            &["--normal", "-i"],
            "2c2\n< X\n---\n> Y\n",
        ),
        ("a\n", "x\na\n", &[], "0a1\n> x\n"),
        ("a\n", "a\nx\n", &[], "1a2\n> x\n"),
        ("x\na\n", "a\n", &[], "1d0\n< x\n"),
    ] {
        assert_eq!(rendered(a, b, flags), want, "{a:?} {b:?} {flags:?}");
    }
    assert_ne!(rendered("A\n", " A\n", &["-b"]), "");
    assert!(rendered("a\n\nb\n", "a\nc\n", &["-uB"]).contains("-\n-b\n+c\n"));
    assert_ne!(rendered("a", "a\n", &["-i"]), "");
    assert_ne!(rendered("a\n\n", "a", &["-b"]), "");
}

#[test]
fn b_stat_omits_only_wholly_blank_changes_even_next_to_a_visible_replacement() {
    let (a, b) = (
        "top\n\nhere\nold\nkeep\nend\n",
        "top\nhere\nnew\nkeep\n\nend\n",
    );
    let summary = "a -> b: +1 -1 (5 unchanged)\n";
    assert_eq!(captured(a, b, &["-B", "--stat"]), (1, summary.into()));
    assert_eq!(rendered(a, b, &["--stat"]), "a -> b: +2 -2 (4 unchanged)\n");
    assert_eq!(rendered(a, b, &["-uB", "--stat"]), summary);
    // The blank line belongs to the same replacement as "new".
    let got = rendered("a\nold\nb\n", "a\nnew\n\nb\n", &["-B", "--stat"]);
    assert_eq!(got, "a -> b: +2 -1 (2 unchanged)\n");
    let got = captured("a\n \t\nb\n", "a\nb\n", &["-bB", "--stat"]);
    assert_eq!(got, (0, "a -> b: +0 -0 (3 unchanged)\n".into()));
    // Blank lines count while the texts are aligned.
    for (a, b) in [
        ("x\n\n\na\ny\n", "x\na\n\n\ny\n"),
        ("\n\nx\n", "x\n\n\n"),
        ("\n\n\na\n", "a\n\n\n"),
    ] {
        assert_ne!(rendered(a, b, &["-B"]), "");
        for flags in [
            &["-B"][..],
            &["-B", "-d"],
            &["-B", "-q"],
            &["-B", "--stat"],
            &["-B", "-y", "--suppress-common-lines"],
        ] {
            assert_eq!(captured(a, b, flags).0, 1, "{a:?} {flags:?}");
        }
    }
}

#[test]
fn a_recursive_comparison_merges_sorted_names_preserves_options_and_includes_absent_files_with_n() {
    let d = Files::new();
    let (a, b) = (d.path("a"), d.path("b"));
    for dir in [&a, &b] {
        std::fs::create_dir_all(format!("{dir}/sub")).unwrap();
    }
    d.write("a/sub/z", "old\n");
    d.write("b/sub/z", "new\n");
    d.write("a/first", "gone\n");
    d.write("b/z", "new\n");
    assert_eq!(exec(&["-q", &a, &b]), 1);
    assert_output(&format!(
        "Only in {a}: first\nCommon subdirectories: {a}/sub and {b}/sub\nOnly in {b}: z\n"
    ));
    assert_eq!(exec(&["-rN", "-L", "A", "-L", "B", &a, &b]), 1);
    assert_output(
        "diff -rN -L A -L B A B\n1d0\n< gone\ndiff -rN -L A -L B A B\n1c1\n< old\n---\n> new\ndiff -rN -L A -L B A B\n0a1\n> new\n",
    );
    assert_eq!(exec(&[&format!("{a}/sub/z"), &b]), 1);
    assert_output("1c1\n< old\n---\n> new\n");
}

fn raw(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

#[test]
fn raw_non_utf8_operands_labels_and_o_output_path_preserve_exact_bytes() {
    // Other systems may refuse such names.
    if !cfg!(target_os = "linux") {
        return;
    }
    let d = Files::new();
    let root = d.path("").into_bytes();
    let [a, b, out, patch] = [
        &b"bad_\xff_a"[..],
        b"bad_\xfe_b",
        b"bad_\x80_o",
        b"bad_\xc3_p",
    ]
    .map(|name| raw(&[&root, name]));
    let os = |path: &[u8]| OsString::from_vec(path.to_vec());
    std::fs::write(os(&a), "one\ntwo\n").unwrap();
    std::fs::write(os(&b), "one\nthree\n").unwrap();
    let word = |w: &str| w.as_bytes().to_vec();
    let args = [
        word("-u"),
        word("-L"),
        a.clone(),
        word("-L"),
        b.clone(),
        a.clone(),
        b.clone(),
    ];
    assert_eq!(exec_raw(&args), 1);
    let text = take_output();
    let header = raw(&[b"--- ", &a, b"\n+++ ", &b, b"\n"]);
    assert!(text.len() > header.len() && text.starts_with(&header));
    std::fs::write(os(&patch), text).unwrap();
    assert_eq!(
        exec_raw(&[word("--apply"), word("-o"), out.clone(), patch, a]),
        0
    );
    assert_eq!(std::fs::read(os(&out)).unwrap(), b"one\nthree\n");
}

#[test]
fn linux_proc_pseudo_files_with_zero_size_are_read_instead_of_assumed_identical() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let d = Files::new();
    let empty = d.write("empty", "");
    let version = std::fs::read("/proc/version").unwrap();
    assert!(!version.is_empty());
    let copy = d.write("proc_version", version);
    for (flag, other, code) in [
        ("-q", &empty, 1),
        ("-u", &empty, 1),
        ("-q", &copy, 0),
        ("-s", &copy, 0),
        ("-u", &copy, 0),
    ] {
        assert_eq!(
            exec(&[flag, "/proc/version", other]),
            code,
            "{flag} {other}"
        );
    }
}

#[test]
fn apply_rejects_eof_append_on_unterminated_base_check_usage_lists_codes_and_stat_rejects_o() {
    assert!(crate::HELP.contains("exit 0, 1, or 2"));
    let d = Files::new();
    let base = d.write("base", "a");
    let patch = d.write("p.diff", "--- a\n+++ b\n@@ -1,0 +2 @@\n+b\n");
    let out = d.path("out.txt");
    for args in [
        &["--apply", &patch, &base][..],
        &["--apply", "--check", &patch, &base],
        &["--apply", "-o", &out, &patch, &base],
        &["--stat", "-o", &out, &base, &base],
        &["-o", &out, &base, &base],
    ] {
        assert_eq!(exec(args), 2, "{args:?}");
    }
    assert_eq!(std::fs::read(base).unwrap(), b"a");
}

#[test]
fn columns_clip_to_the_page_preserve_tabs_and_mark_mismatched_terminators() {
    for (a, b, flags, want) in [
        (
            "a\nabcdefghij\n\n",
            "a\nABCDEFGHIJ\n\n",
            &["-yW20"][..],
            "a\ta\nabcde |\tABCDE\n\n",
        ),
        ("x\n", "y", &["-yW20"], "x     /\ty\n"),
        ("x", "y\n", &["-yW20"], "x     \\\ty\n"),
        (
            "abcdefg\tX\n",
            "abcdefg\tY\n",
            &["-ytW20"],
            "abcdefg  |  abcdefg \n",
        ),
        ("abc\n", "abc\n", &["-yW20", "--left-column"], "abc   (\n"),
        (
            "a\n",
            "a\nb\n",
            &["-yW20", "--suppress-common-lines"],
            "      >\tb\n",
        ),
    ] {
        assert_eq!(rendered(a, b, flags), want, "{a:?} {flags:?}");
    }
}

#[test]
fn no_dereference_distinguishes_non_utf8_symlink_targets_on_linux() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let d = Files::new();
    let [a, b, c] = [
        ("link_a", b"target_\xff"),
        ("link_b", b"target_\xfe"),
        ("link_c", b"target_\xff"),
    ]
    .map(|(name, target)| {
        let path = d.path(name);
        std::os::unix::fs::symlink(OsString::from_vec(target.to_vec()), &path).unwrap();
        path
    });
    assert_eq!(exec(&["--no-dereference", &a, &b]), 1);
    assert_output(&format!("Symbolic links {a} and {b} differ\n"));
    assert_eq!(exec(&["--no-dereference", &a, &c]), 0);
    assert_output("");
    assert_eq!(exec(&["--no-dereference", "-s", &a, &c]), 0);
    assert_output(&format!("Files {a} and {c} are identical\n"));
}

#[test]
fn parallel_prefix_stops_at_the_earliest_changed_chunk_and_never_skips_a_short_read() {
    let d = Files::new();
    let n = 9 * SCAN_CHUNK + 17;
    let mut data = vec![b'a'; n];
    let a = d.write("a", &data);
    data[7 * SCAN_CHUNK] = b'x';
    data[3 * SCAN_CHUNK - 1] = b'y';
    let b = d.write("b", data);
    let (a, b) = (open(a.as_bytes()).unwrap(), open(b.as_bytes()).unwrap());
    let (x, y) = (a.as_raw_fd(), b.as_raw_fd());
    assert_eq!(parallel_prefix(x, y, SCAN_CHUNK, n, 4), 2 * SCAN_CHUNK);
    assert_eq!(parallel_prefix(x, y, 3 * SCAN_CHUNK, n, 3), 7 * SCAN_CHUNK);
    assert_eq!(parallel_prefix(x, x, SCAN_CHUNK, n, 4), n);
    assert_eq!(parallel_prefix(x, x, SCAN_CHUNK, n + 1, 4), 9 * SCAN_CHUNK);
}

#[test]
fn diff_headers_preserve_c_quoting_and_posix_backslashes() {
    let shown = |path: &[u8]| {
        let mut out = Out::new();
        crate::files::push_name(&mut out, path);
        String::from_utf8(out.buf).unwrap()
    };
    assert_eq!(shown(b"a/dir\\name.txt"), "\"a/dir\\\\name.txt\"");
    assert_eq!(
        shown("a/sub\\ą.txt".as_bytes()),
        "\"a/sub\\\\\\304\\205.txt\""
    );
    let joined = crate::files::entry(b"a\\\\", b"f.txt");
    assert_eq!(shown(&joined), "\"a\\\\\\\\/f.txt\"");
}

#[test]
fn color_follows_always_never_auto_the_terminal_and_env_vars() {
    let d = Files::new();
    let (fa, fb) = (d.write("a.txt", "x\n"), d.write("b.txt", "y\n"));
    let names = [
        "FORCE_COLOR",
        "CLICOLOR_FORCE",
        "TERM",
        "CLICOLOR",
        "NO_COLOR",
    ];
    names.iter().for_each(|n| set_env(n, None));
    #[track_caller]
    fn check(fa: &str, fb: &str, flag: &str, colored: bool) {
        let flags: &[&str] = if flag.is_empty() { &[] } else { &[flag] };
        assert_eq!(exec(&[flags, &[fa, fb]].concat()), 1);
        assert_output(if colored {
            "\x1b[36m1c1\x1b[0m\n\x1b[31m< x\x1b[0m\n---\n\x1b[32m> y\x1b[0m\n"
        } else {
            "1c1\n< x\n---\n> y\n"
        });
    }
    let check = |flag: &str, colored| check(&fa, &fb, flag, colored);
    let (auto, always, never) = ("--color=auto", "--color=always", "--color=never");
    // A pipe.
    for flag in ["", auto, "--color", never] {
        check(flag, false);
    }
    check(always, true);
    set_env("FORCE_COLOR", Some("0"));
    check(auto, false);
    set_env("FORCE_COLOR", Some("1"));
    check(auto, true);
    check("--color", true);
    check(never, false);
    check("", false);
    set_env("FORCE_COLOR", None);
    set_env("CLICOLOR_FORCE", Some("1"));
    check(auto, true);
    check(never, false);
    set_env("CLICOLOR_FORCE", None);
    // A terminal.
    capture::with(|s| s.tty = true);
    check(auto, true);
    check(never, false);
    check("", false);
    set_env("TERM", Some("dumb"));
    check(auto, false);
    check(always, true);
    set_env("FORCE_COLOR", Some("1"));
    check(auto, true);
    set_env("FORCE_COLOR", None);
    set_env("TERM", Some("xterm-256color"));
    check(auto, true);
    set_env("CLICOLOR", Some("0"));
    check(auto, false);
    check(always, true);
    set_env("CLICOLOR_FORCE", Some("1"));
    check(auto, true);
    set_env("CLICOLOR_FORCE", None);
    set_env("CLICOLOR", Some("1"));
    check(auto, true);
    // An empty NO_COLOR does not count.
    set_env("NO_COLOR", Some(""));
    check(auto, true);
    set_env("NO_COLOR", Some("1"));
    check(auto, false);
    set_env("FORCE_COLOR", Some("1"));
    check(auto, false);
    set_env("CLICOLOR_FORCE", Some("1"));
    check(auto, false);
    check(always, true);
}

#[test]
fn qi_compares_unequal_length_lf_filled_files_past_the_brief_probe_without_underflow() {
    let d = Files::new();
    let (a, b) = (
        d.write("a.txt", [b'\n'; 8192]),
        d.write("b.txt", [b'\n'; 8193]),
    );
    for (a, b) in [(&a, &b), (&b, &a)] {
        assert_eq!(exec(&["-qi", a, b]), 1);
        assert_output(&format!("Files {a} and {b} differ\n"));
    }
}

#[test]
fn compare_files_refreshes_descriptor_lengths_when_a_file_grows_after_inspect() {
    let d = Files::new();
    let (fa, fb) = (d.write("a.txt", "same\n"), d.write("b.txt", "same\n"));
    let (normal, brief) = (parse(&[&fa, &fb]), parse(&["-q", &fa, &fb]));
    let inspect = || Pair {
        a: File::inspect(fa.clone().into_bytes(), &normal),
        b: File::inspect(fb.clone().into_bytes(), &normal),
        child: false,
    };
    let append = |path: &str, text: &str| {
        let mut f = std::fs::File::options().append(true).open(path).unwrap();
        f.write_all(text.as_bytes()).unwrap();
    };
    let check = |pair: &Pair, want: &str| {
        assert_eq!(compare(&normal, pair).unwrap(), 1);
        assert_output(want);
        assert_eq!(compare(&brief, pair).unwrap(), 1);
        assert_output(&format!("Files {fa} and {fb} differ\n"));
    };
    let pair = inspect();
    assert_eq!((pair.a.len, pair.b.len), (5, 5));
    append(&fb, "extra\n");
    check(&pair, "1a2\n> extra\n");
    append(&fa, "extra\n");
    let pair = inspect();
    assert_eq!((pair.a.len, pair.b.len), (11, 11));
    append(&fa, "more\n");
    check(&pair, "3d2\n< more\n");
}

#[test]
fn fast_scan_whitespace_crlf_and_column_helpers_match_exact_semantics() {
    let pad = "abcdefghijklmnopqrstuvwxyz0123456789";
    // The result under -w, -b and -Z, without and with -i.
    for (a, b, want) in [
        ("", "", [[true; 2]; 3]),
        ("", "\n", [[false; 2]; 3]),
        ("foo", "foo\n", [[true; 2]; 3]),
        ("foo\n", "foo\n\n", [[false; 2]; 3]),
        ("foo  \n", "foo\n", [[true; 2]; 3]),
        (
            "a  b\tc\r\n",
            "a\tb c\n",
            [[true; 2], [true; 2], [false; 2]],
        ),
        ("  lead\n", "lead\n", [[true; 2], [false; 2], [false; 2]]),
        ("foo\n  ", "foo\n", [[false; 2]; 3]),
        (
            &format!("{pad}  tok\n{pad}\tEND   \n"),
            &format!("{pad} tok\n{pad} end\n"),
            [[false, true], [false, true], [false; 2]],
        ),
        (
            &format!("{pad}a  "),
            &format!("{pad}a   \n"),
            [[true; 2]; 3],
        ),
    ] {
        for (space, want) in [Space::All, Space::Change, Space::Trailing]
            .into_iter()
            .zip(want)
        {
            for (ignore_case, want) in [false, true].into_iter().zip(want) {
                let r = Rules {
                    space,
                    ignore_case,
                    ..PLAIN
                };
                for (x, y) in [(a, b), (b, a)] {
                    let got = same_lines(x.as_bytes(), y.as_bytes(), r);
                    assert_eq!(got, want, "{x:?} {y:?} {space:?} {ignore_case}");
                }
            }
        }
    }
    let same = |a: &str, b: &str| same_without_cr(a.as_bytes(), b.as_bytes());
    assert!(same(
        &format!("{pad}\r\n{pad}\n"),
        &format!("{pad}\n{pad}\r\n")
    ));
    assert!(!same(&format!("{pad}\r\r\n"), &format!("{pad}\r\n")) && !same("a\r", "a"));
    let big = format!("{pad}\n").repeat(300).into_bytes();
    assert_eq!(equal_lines(&big, &big), Some(300));
    let mut other = big.clone();
    other[170] = b'Z';
    assert_eq!(equal_lines(&big, &other), None);
    let mut out = vec![];
    crate::columns::pad(&mut out, 3, 16, true);
    assert_eq!(out, b"\t\t");
    let printable = |s: &str| crate::columns::printable(s.as_bytes());
    assert!(printable(pad) && !printable(&format!("{pad}\t")) && !printable(&format!("{pad}\x7f")));
    assert!(!printable("short\0"));
}

fn parse_fails(args: &[&str]) -> bool {
    options::parse(&words(args)).is_err()
}

#[test]
fn parse_words_reads_flags_attached_context_labels_color_output_help_and_version() {
    let o = parse(&[
        "-u",
        "-U5",
        "--label",
        "old",
        "--label",
        "new",
        "-q",
        "--stat",
        "-a",
        "--color=always",
        "-o",
        "out.txt",
        "a.txt",
        "b.txt",
    ]);
    assert_eq!(o.context, 5);
    assert!(o.style == Style::Unified && !o.ignores());
    assert_eq!(o.labels, words(&["old", "new"]));
    assert!(o.brief && o.stat && o.text);
    assert!(o.look.color);
    assert_eq!(o.out.as_deref(), Some(&b"out.txt"[..]));
    assert_eq!(o.operands, words(&["a.txt", "b.txt"]));

    let a = parse(&[
        "--unified=0",
        "--color=never",
        "--apply",
        "--check",
        "p",
        "base",
    ]);
    assert!(a.context == 0 && !a.look.color && a.apply && a.check);

    let fault = |arg: &str| options::parse(&words(&[arg])).err();
    assert!(matches!(fault("-h"), Some(Fault::Help)));
    assert!(matches!(fault("--help"), Some(Fault::Help)));
    let version = format!("hdiff {}\n", env!("CARGO_PKG_VERSION"));
    for arg in ["-V", "--version"] {
        assert!(matches!(fault(arg), Some(Fault::Version(v)) if v == version));
    }
    assert_eq!(parse(&["--unified", "a", "b"]).operands.len(), 2);
}

#[test]
fn parse_words_reads_normal_and_the_four_ignore_modes_alone_and_in_one_cluster() {
    let o = parse(&["-i", "-w", "-b", "-B", "--normal", "a", "b"]);
    assert!(o.rules.ignore_case && o.rules.space == Space::All && o.rules.ignore_blank);
    assert!(o.style == Style::Normal);
    let c = parse(&[
        "-iwbB",
        "--ignore-case",
        "--ignore-all-space",
        "--ignore-space-change",
        "--ignore-blank-lines",
        "a",
        "b",
    ]);
    assert!(c.rules.ignore_case && c.rules.space == Space::All && c.rules.ignore_blank);
    assert!(c.style == Style::Normal);
    assert_eq!(parse(&["-U0", "-u"]).context, 3);
    assert!(parse(&["-C2"]).style == Style::Context);
    assert!(parse(&["-rN"]).new_file);
}

#[test]
fn parse_words_honors_double_dash_so_dash_prefixed_filenames_stay_operands() {
    let o = parse(&["-U", "2", "--", "-left.txt", "--right.txt"]);
    assert_eq!(o.context, 2);
    assert_eq!(o.operands, words(&["-left.txt", "--right.txt"]));
    let hv = parse(&["--", "-h", "-V"]);
    assert_eq!(hv.operands, words(&["-h", "-V"]));
    let clustered = parse(&["-qo", "--unified", "--", "--unified", "-x"]);
    assert!(clustered.brief);
    assert_eq!(clustered.out.as_deref(), Some(&b"--unified"[..]));
    assert_eq!(clustered.operands, words(&["--unified", "-x"]));
}

#[test]
fn parse_words_rejects_unknown_flags_and_missing_or_invalid_option_values() {
    assert!(parse_fails(&["--nope"]));
    assert!(parse_fails(&["--unified-flag"]));
    assert!(parse_fails(&["-J"]));
    assert!(parse_fails(&["-uc"]));
    assert!(parse_fails(&["-U"]));
    assert!(parse_fails(&["-U", "abc"]));
    assert!(parse_fails(&["--label"]));
    assert!(parse_fails(&["-o"]));
    assert!(parse_fails(&["--color=rainbow"]));
    assert!(parse_fails(&["--color=neon"]));
}

#[test]
fn empty_label_is_preserved_and_3_label_flags_fail_with_exit_2() {
    let e = parse(&["--label", "", "--label", "", "a.txt", "b.txt"]);
    assert_eq!(e.labels, words(&["", ""]));
    let one = parse(&["--label", "", "a.txt", "b.txt"]);
    assert_eq!(one.labels, words(&[""]));
    let three = [
        "--label", "x", "--label", "y", "--label", "z", "a.txt", "b.txt",
    ];
    assert!(parse_fails(&three));
    assert_eq!(exec(&three), 2);
}
