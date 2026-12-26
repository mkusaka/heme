//! `-i`: temporaries, backups, permissions, and what is left when a step fails.
use super::*;
use crate::io::InPlace;
use disk::{Files, cuts};
use std::fs::{self, File, Permissions};
use std::os::fd::FromRawFd;
use std::os::unix::fs::{PermissionsExt, symlink};
use world::StepFault;

#[track_caller]
fn assert_in_place_pair_code(
    script: &str,
    prefix: &str,
    inputs: [&str; 2],
    code: u8,
    wants: [&str; 2],
) {
    let files = [1, 2].map(|n| format!("{prefix}{n}.txt"));
    for (f, input) in files.iter().zip(inputs) {
        write_text(f, input);
    }
    let got = exec_in_fs(&["-i", script, &files[0], &files[1]], "");
    assert_eq!(got, (code, String::new(), String::new()));
    assert_eq!(files.map(read_text), wants);
}

#[track_caller]
fn assert_in_place_pair(script: &str, tag: &str, in1: &str, in2: &str, want1: &str, want2: &str) {
    let prefix = format!("/re/{tag}");
    assert_in_place_pair_code(script, &prefix, [in1, in2], 0, [want1, want2]);
}

fn begin(path: &str) -> (InPlace, Output) {
    InPlace::begin(path).unwrap_or_else(|e| panic!("{path}: {}", e.msg))
}

/// The exit code of an operation: 0, or the one of its error.
fn code_of<T>(r: Res<T>) -> u8 {
    r.err().map_or(0, |e| e.code)
}

/// Edits a file through a temporary that was opened before.
fn edit(script: &str, path: &str, open: (InPlace, Output), suffix: &str) -> u8 {
    let mut s = parse_prog(script, cfg());
    let mut files = WriteFiles::open(&s.write_files, false).unwrap();
    edit_with(&mut s, path, open, suffix, &mut files)
}

fn edit_with(
    s: &mut Script,
    path: &str,
    open: (InPlace, Output),
    suffix: &str,
    files: &mut WriteFiles,
) -> u8 {
    let c = Cfg {
        separate: true,
        ..cfg()
    };
    let (mode, mut shared) = (mode_of(s, c), Shared::new(s));
    let path = path.to_string();
    let r = crate::edit_in_place(s, mode, &path, open, suffix, files, &mut shared);
    code_of(r)
}

/// An output on a descriptor nothing is open on.
fn stale_output() -> Output {
    // SAFETY: closing or writing to an unused descriptor fails; no other owner is affected.
    Output::to_file(unsafe { File::from_raw_fd(9999) })
}

fn mode_bits(path: &str) -> u32 {
    let meta = fs::symlink_metadata(world::path(path.as_ref())).unwrap();
    meta.permissions().mode() & 0o777
}

fn set_mode(path: &str, mode: u32) {
    fs::set_permissions(world::path(path.as_ref()), Permissions::from_mode(mode)).unwrap();
}

#[test]
fn in_place_editing_handles_backups_stdin_rejection_shared_w_and_quit_stopping() {
    {
        let _world = world::enter();
        make_dir_all("/work");
        write_text("/work/a.txt", "hello\nworld\n");
        write_text("/work/b.txt", "hello\nagain");
        assert_exec_in_fs_ok(
            &["-i.bak", "1s/hello/HI/", "/work/a.txt", "/work/b.txt"],
            "",
            "",
        );
        assert_eq!(read_text("/work/a.txt"), "HI\nworld\n");
        assert_eq!(read_text("/work/a.txt.bak"), "hello\nworld\n");
        assert_eq!(read_text("/work/b.txt"), "HI\nagain");
        assert_eq!(read_text("/work/b.txt.bak"), "hello\nagain");
        assert!(!has_temp_files("/work"));

        assert_exec_in_fs_err(
            &[
                "--in-place=*.orig",
                "s/HI/BYE/",
                "/work/nope.txt",
                "/work/a.txt",
            ],
            "",
            2,
            "",
            "can't read /work/nope.txt",
        );
        assert_eq!(read_text("/work/a.txt"), "BYE\nworld\n");
        assert_eq!(read_text("/work/a.txt.orig"), "HI\nworld\n");
        assert!(!has_temp_files("/work"));

        make_dir_all("/stdin");
        write_text("/stdin/a.txt", "aaa\n");
        write_text("/stdin/b.txt", "bbb\n");
        let (cs1, os1, es1) = exec_in_fs(&["-i", "s/a/b/", "/stdin/a.txt", "-"], "stdin\n");
        assert_eq!(cs1, 2);
        assert_eq!(os1, "");
        assert!(es1.starts_with("hsed: "));
        assert!(es1.contains("cannot use -i with standard input"));
        assert_eq!(read_text("/stdin/a.txt"), "aaa\n");
        assert!(!has_temp_files("/stdin"));

        assert_exec_in_fs_err(
            &["-i.bak", "s/a/b/", "/stdin/a.txt", "/stdin/b.txt", "-"],
            "",
            2,
            "",
            "cannot use -i with standard input",
        );
        assert_eq!(read_text("/stdin/a.txt"), "aaa\n");
        assert_eq!(read_text("/stdin/b.txt"), "bbb\n");
        assert!(!exists("/stdin/a.txt.bak"));
        assert!(!has_temp_files("/stdin"));
        assert_exec_in_fs_err(
            &["--in-place", "s/a/b/", "-", "/stdin/a.txt"],
            "",
            2,
            "",
            "cannot use -i with standard input",
        );
        assert_eq!(read_text("/stdin/a.txt"), "aaa\n");
        assert_exec_in_fs_err(
            &["-i", "s/a/b/", "--", "/stdin/a.txt", "-"],
            "",
            2,
            "",
            "cannot use -i with standard input",
        );
        assert_eq!(read_text("/stdin/a.txt"), "aaa\n");

        write_text("/i1.txt", "a1\na2\n");
        write_text("/i2.txt", "b1\nb2\n");
        assert_exec_in_fs_ok(
            &[
                "-i",
                "-e",
                "s/1/X/",
                "-e",
                "w /wout.txt",
                "/i1.txt",
                "/i2.txt",
            ],
            "",
            "",
        );
        assert_eq!(read_text("/i1.txt"), "aX\na2\n");
        assert_eq!(read_text("/i2.txt"), "bX\nb2\n");
        assert_eq!(read_text("/wout.txt"), "aX\na2\nbX\nb2\n");

        write_text("/c1.txt", "a1");
        write_text("/c2.txt", "b1");
        assert_exec_in_fs_ok(&["-i", "-e", "w /wc.txt", "/c1.txt", "/c2.txt"], "", "");
        assert_eq!(read_text("/wc.txt"), "a1\nb1");
        let (cm, _, _) = exec_in_fs(&["-i", "-e", "w /wmissing.txt", "/no_such.txt"], "");
        assert_eq!(cm, 2);
        assert_eq!(read_text("/wmissing.txt"), "");

        write_text("/q1.txt", "a1\na2\n");
        write_text("/q2.txt", "b1\nb2\n");
        assert_exec_in_fs_ok(&["-i.bak", "1q", "/q1.txt", "/q2.txt"], "", "");
        assert_eq!(read_text("/q1.txt"), "a1\n");
        assert_eq!(read_text("/q1.txt.bak"), "a1\na2\n");
        assert_eq!(read_text("/q2.txt"), "b1\nb2\n");
        assert!(!exists("/q2.txt.bak"));

        assert_in_place_pair_code(
            "1q 7",
            "/qq",
            ["a1\na2\n", "b1\nb2\n"],
            7,
            ["a1\n", "b1\nb2\n"],
        );
        assert_in_place_pair_code("1Q 3", "/qs", ["a1\na2\n", "b1\nb2\n"], 3, ["", "b1\nb2\n"]);

        write_text("/qw1.txt", "a1\na2\n");
        write_text("/qw2.txt", "b1\nb2\n");
        assert_exec_in_fs_ok(
            &["-i", "-e", "w /wq.txt", "-e", "1q", "/qw1.txt", "/qw2.txt"],
            "",
            "",
        );
        assert_eq!(read_text("/qw1.txt"), "a1\n");
        assert_eq!(read_text("/qw2.txt"), "b1\nb2\n");
        assert_eq!(read_text("/wq.txt"), "a1\n");

        write_text("/qm1.txt", "a1\na2\n");
        write_text("/qm2.txt", "b1\nb2\n");
        let (cqm, _, _) = exec_in_fs(&["-i", "1q 5", "/missing.txt", "/qm1.txt", "/qm2.txt"], "");
        assert_eq!(cqm, 2);
        assert_eq!(read_text("/qm1.txt"), "a1\n");
        assert_eq!(read_text("/qm2.txt"), "b1\nb2\n");

        write_text("/s1.txt", "a1\n");
        write_text("/s2.txt", "b1\nb2\nb3\n");
        write_text("/s3.txt", "c1\nc2\n");
        assert_exec_in_fs_ok(&["-i", "2q", "/s1.txt", "/s2.txt", "/s3.txt"], "", "");
        assert_eq!(read_text("/s1.txt"), "a1\n");
        assert_eq!(read_text("/s2.txt"), "b1\nb2\n");
        assert_eq!(read_text("/s3.txt"), "c1\nc2\n");
    }
}

#[test]
fn multi_file_i_and_s_share_regex_state_across_files_while_isolating_per_file_vm_state() {
    {
        let _world = world::enter();
        make_dir_all("/re");
        let warm = "/foo/{$!s//foo/;$s//\\1/;}";

        write_text("/re/s1.txt", "foo\nbar\n");
        write_text("/re/s2.txt", "foo\n");
        assert_exec_in_fs_ok(
            &["-s", warm, "/re/s1.txt", "/re/s2.txt"],
            "",
            "foo\nbar\n\n",
        );

        assert_in_place_pair(warm, "f", "foo\nbar\n", "foo\n", "foo\nbar\n", "\n");

        write_text("/re/fp1.txt", "foo\nbar\n");
        write_text("/re/fp2.txt", "foo\n");
        assert_exec_in_fs_ok(
            &["--posix", "-i", warm, "/re/fp1.txt", "/re/fp2.txt"],
            "",
            "",
        );
        assert_eq!(read_text("/re/fp1.txt"), "foo\nbar\n");
        assert_eq!(read_text("/re/fp2.txt"), "\n");

        write_text("/re/m1.txt", "foo\nbar\n");
        write_text("/re/m_empty.txt", "");
        write_text("/re/m2.txt", "foo\n");
        assert_exec_in_fs_ok(
            &["-i", warm, "/re/m1.txt", "/re/m_empty.txt", "/re/m2.txt"],
            "",
            "",
        );
        assert_eq!(read_text("/re/m1.txt"), "foo\nbar\n");
        assert_eq!(read_text("/re/m_empty.txt"), "");
        assert_eq!(read_text("/re/m2.txt"), "\n");

        write_text("/re/only.txt", "foo\n");
        assert_exec_in_fs_err(
            &["-i", warm, "/re/only.txt"],
            "",
            2,
            "",
            "invalid reference",
        );
        assert_eq!(read_text("/re/only.txt"), "foo\n");

        write_text("/re/p1.txt", "foo\nfoo\n");
        write_text("/re/p2.txt", "foo\n");
        assert_exec_in_fs_ok(
            &["-s", "/foo/p;2s//x/;$s//\\1/", "/re/p1.txt", "/re/p2.txt"],
            "",
            "foo\nfoo\nfoo\nx\nfoo\n\n",
        );
        assert_exec_in_fs_ok(
            &["-i", "/foo/p;2s//x/;$s//\\1/", "/re/p1.txt", "/re/p2.txt"],
            "",
            "",
        );
        assert_eq!(read_text("/re/p1.txt"), "foo\nfoo\nfoo\nx\n");
        assert_eq!(read_text("/re/p2.txt"), "foo\n\n");

        let carry = "$!s/foo/X/;1{$s//Y/;}";
        write_text("/re/l1.txt", "foo\nbar\n");
        write_text("/re/l2.txt", "foo\n");
        assert_exec_in_fs_ok(
            &["-s", carry, "/re/l1.txt", "/re/l2.txt"],
            "",
            "X\nbar\nY\n",
        );
        assert_exec_in_fs_ok(&["-i", carry, "/re/l1.txt", "/re/l2.txt"], "", "");
        assert_eq!(read_text("/re/l1.txt"), "X\nbar\n");
        assert_eq!(read_text("/re/l2.txt"), "Y\n");

        write_text("/re/le1.txt", "");
        write_text("/re/le2.txt", "foo\n");
        assert_exec_in_fs_err(
            &["-i", carry, "/re/le1.txt", "/re/le2.txt"],
            "",
            2,
            "",
            "no previous regular expression",
        );
        assert_eq!(read_text("/re/le2.txt"), "foo\n");

        assert_in_place_pair(
            "$!s/\\(foo\\)/[\\1]/;1{$s//<\\1>/;}",
            "c",
            "foo1\nbar\n",
            "foo2\n",
            "[foo]1\nbar\n",
            "<foo>2\n",
        );
        assert_in_place_pair(
            "$!s/foo/X/;1{$ {//s/o/O/g;};}",
            "a",
            "foo\nbar\n",
            "foo\n",
            "X\nbar\n",
            "fOO\n",
        );

        write_text("/re/g1.txt", "foo\nbar\n");
        write_text("/re/g2.txt", "foo\n");
        assert_exec_in_fs_err(
            &["-i", carry, "/re/g1.txt", "/re/missing.txt", "/re/g2.txt"],
            "",
            2,
            "",
            "can't read /re/missing.txt",
        );
        assert_eq!(read_text("/re/g1.txt"), "X\nbar\n");
        assert_eq!(read_text("/re/g2.txt"), "Y\n");

        write_text("/re/e1.txt", "foo\n");
        write_text("/re/e2.txt", "bar\n");
        assert_exec_in_fs_err(
            &["-i", "/bar/s//\\1/;s/foo/X/", "/re/e1.txt", "/re/e2.txt"],
            "",
            2,
            "",
            "invalid reference",
        );
        assert_eq!(read_text("/re/e1.txt"), "X\n");
        assert_eq!(read_text("/re/e2.txt"), "bar\n");

        assert_in_place_pair("/H/h;/S/x", "h", "H\n", "S\n", "H\n", "\n");
        assert_in_place_pair("=", "n", "a\nb\n", "c\nd\n", "1\na\n2\nb\n", "1\nc\n2\nd\n");
        assert_in_place_pair(
            "t hit;s/foo/X/;b;:hit s/.*/HIT/",
            "t",
            "foo\n",
            "bar\n",
            "X\n",
            "bar\n",
        );
        assert_in_place_pair(
            "/start/,/end/s/.*/IN/",
            "r",
            "start\nmid\n",
            "next\nend\n",
            "IN\nIN\n",
            "next\nend\n",
        );
        assert_in_place_pair(
            "1{s/foo/X/;q;};s//Y/",
            "q",
            "foo\nbar\n",
            "foo\n",
            "X\n",
            "foo\n",
        );
        assert!(!has_temp_files("/re"));
    }
}

#[test]
fn in_place_editing_aborts_cleanly_on_begin_close_commit_and_shared_w_errors() {
    assert!(is_fast_script("1,2d"));
    assert!(!is_fast_script("x;d"));

    let _world = world::enter();
    make_dir_all("/work");
    write_text("/work/seed.txt", "seed\n");
    // The temporary's descriptor goes away before the edit closes it.
    let (target, out) = begin("/work/seed.txt");
    drop(out);
    let mut stale = stale_output();
    stale.write(b"updated\n").unwrap();
    assert_eq!(code_of(InPlace::finish(stale)), 4);
    drop(target);
    assert_eq!(read_text("/work/seed.txt"), "seed\n");
    assert!(!has_temp_files("/work"));

    for (i, script) in ["1,2d", "x;d"].into_iter().enumerate() {
        let path = format!("/work/in_{i}.txt");
        write_text(&path, "a1\na2\n");
        let (target, mut out) = begin(&path);
        out.write(b"clobbered\n").unwrap();
        InPlace::finish(out).unwrap();
        assert_eq!(edit(script, &path, (target, stale_output()), ".bak"), 4);
        assert_eq!(read_text(&path), "a1\na2\n");
        assert!(!exists(format!("{path}.bak")));
        assert!(!has_temp_files("/work"));
    }

    // The temporary is gone when it is time to rename it.
    write_text("/work/orig.txt", "keep-original\n");
    let (target, out) = begin("/work/orig.txt");
    InPlace::finish(out).unwrap();
    fs::remove_file(world::path(&target.tmp)).unwrap();
    assert_eq!(code_of(target.commit(".bak")), 4);
    assert_eq!(read_text("/work/orig.txt"), "keep-original\n");
    assert!(!exists("/work/orig.txt.bak"));

    // A `w` file that cannot be written keeps the edit from being committed.
    write_text("/work/file.txt", "a\n");
    write_text("/work/ro.txt", "");
    let mut s = parse_prog("s/a/b/\nw /work/ro.txt", cfg());
    let read_only = File::open(world::path("/work/ro.txt".as_ref())).unwrap();
    let mut files = WriteFiles::of(read_only);
    let open = begin("/work/file.txt");
    let code = edit_with(&mut s, "/work/file.txt", open, ".bak", &mut files);
    assert_eq!(code, 4);
    assert_eq!(read_text("/work/file.txt"), "a\n");
    assert!(!exists("/work/file.txt.bak"));
    assert!(!has_temp_files("/work"));

    write_text("/work/first.txt", "a\n");
    write_text("/work/second.txt", "b\nc\n");
    let words = ["-i", "-e", "w /work/out.txt", "-e", "2s//x/"];
    let words = [&words[..], &["/work/first.txt", "/work/second.txt"]].concat();
    assert_exec_in_fs_err(&words, "", 2, "", "no previous regular expression");
    assert_eq!(read_text("/work/first.txt"), "a\n");
    assert_eq!(read_text("/work/second.txt"), "b\nc\n");
    assert_eq!(read_text("/work/out.txt"), "a\nb\nc\n");
    assert!(!has_temp_files("/work"));

    // What the files share survives an error in one of them.
    let mut s = parse_prog("/b/s//\\1/\nw /work/wp.txt", cfg());
    let mut files = WriteFiles::open(&s.write_files, false).unwrap();
    let (mode, mut shared) = (mode_of(&s, cfg()), Shared::new(&s));
    *files.pending(0) = true;
    let names = ["/work/second.txt".to_string()];
    let reader = Reader::new(&names, mode.sep, mode.separate, s.uses_last);
    let mut out = Output::stdout();
    let r = vm::run(&mut s, mode, reader, &mut out, &mut files, &mut shared);
    assert_eq!(code_of(r), 2);
    assert!(*files.pending(0));
    assert!(shared.last_regex.is_some());
    assert_eq!(shared.checked.len(), 1);

    make_dir_all("/begin/dir");
    write_text("/begin/a.txt", "a1\n");
    write_text("/begin/b.txt", "b1\n");
    let words = ["-i", "s/1/X/", "/begin/a.txt", "/begin/dir", "/begin/b.txt"];
    assert_exec_in_fs_err(&words, "", 4, "", "couldn't edit /begin/dir");
    write_text("/begin/a.txt", "a1\n");
    assert_exec_in_fs_err(&words, "", 4, "", "cannot edit a directory");
    assert_eq!(read_text("/begin/a.txt"), "aX\n");
    assert_eq!(read_text("/begin/b.txt"), "b1\n");
    assert!(!has_temp_files("/begin"));

    let words = ["-i", "s/1/X/", "/begin/b.txt/", "/begin/b.txt"];
    assert_exec_in_fs_err(&words, "", 4, "", "couldn't edit /begin/b.txt/");
    assert_eq!(read_text("/begin/b.txt"), "b1\n");

    let words = [
        "-i",
        "s/1/X/",
        "/begin/missing.txt",
        "/begin/dir",
        "/begin/b.txt",
    ];
    let (code, out, err) = exec_in_fs(&words, "");
    assert_eq!((code, &out[..]), (4, ""));
    assert!(err.contains("can't read /begin/missing.txt"));
    assert!(err.contains("couldn't edit /begin/dir"));
    assert_eq!(read_text("/begin/b.txt"), "b1\n");

    write_text("/begin/c.txt", "c1\n");
    let words = ["-i", "-e", "w /begin/w.txt", "-e", "s/1/X/"];
    let words = [&words[..], &["/begin/c.txt", "/begin/dir", "/begin/b.txt"]].concat();
    assert_exec_in_fs_err(&words, "", 4, "", "couldn't edit /begin/dir");
    assert_eq!(read_text("/begin/c.txt"), "cX\n");
    assert_eq!(read_text("/begin/w.txt"), "c1\n");
    assert_eq!(read_text("/begin/b.txt"), "b1\n");
    assert!(!has_temp_files("/begin"));

    let words = ["-i", "s/1/X/", "/begin/missing.txt", "/begin/b.txt"];
    assert_exec_in_fs_err(&words, "", 2, "", "can't read /begin/missing.txt");
    assert_eq!(read_text("/begin/b.txt"), "bX\n");
}

#[test]
fn in_place_mode_forwarding_and_host_chmod_temp_preserve_zero_and_masked_permission_bits() {
    let _world = world::enter();
    let path = "/mode_in.txt";
    write_text(path, "hello\n");
    // Blood's virtual file systems may not know a mode at all, and then it changes nothing. A
    // real `stat` always knows, so that third case has no counterpart.
    for mode in [0, 0o640] {
        world::with(|w| w.stat_mode = Some(libc::S_IFREG as u32 | mode));
        let (target, out) = begin(path);
        assert_ne!(target.tmp, Path::new(path));
        drop((out, target));
        assert_eq!(world::with(|w| std::mem::take(&mut w.modes)), [mode]);
    }

    write_text("/tmp.txt", "");
    let f = File::open(world::path("/tmp.txt".as_ref())).unwrap();
    assert_ne!(mode_bits("/tmp.txt"), 0);
    for mode in [0, 0o640] {
        crate::sys::chmod_temp(&f, mode);
        assert_eq!(mode_bits("/tmp.txt"), mode);
    }
}

#[test]
fn in_place_editing_preserves_originals_on_host_write_failures_and_commits_clean_writes() {
    assert!(is_fast_script("s/a/b/g"));
    assert!(!is_fast_script("G"));
    let _world = world::enter();
    make_dir_all("/work");
    write_text("/read-only.txt", "");
    for script in ["s/a/b/g", "G"] {
        for text in ["a1\na2\n", make_big_text()] {
            write_text("/work/fail.txt", text);
            let (target, out) = begin("/work/fail.txt");
            drop(out);
            let read_only = File::open(world::path("/read-only.txt".as_ref())).unwrap();
            let open = (target, Output::to_file(read_only));
            assert_eq!(edit(script, "/work/fail.txt", open, ""), 4);
            assert!(read_text("/work/fail.txt") == text);
            assert!(!has_temp_files("/work"));

            write_text("/work/ok.txt", text);
            let open = begin("/work/ok.txt");
            assert_eq!(edit(script, "/work/ok.txt", open, ""), 0);
            assert!(read_text("/work/ok.txt") == run_vm_str(script, text, cfg()));
            assert!(!has_temp_files("/work"));
        }
    }
}

#[test]
fn in_place_editing_respects_host_permissions_symlinks_read_only_dirs_and_quit_codes() {
    let _world = world::enter();
    write_text("/lines.txt", "hello\nworld\n");
    assert_eq!(exec_code(&["-i", "q 3", "/lines.txt"]), 3);
    assert_eq!(read_text("/lines.txt"), "hello\n");
    assert!(!has_temp_files("/"));

    // Root may read and create anyway, and then there is nothing to check.
    make_dir_all("/unreadable");
    let secret = "/unreadable/secret.txt";
    write_text(secret, "keep-me\n");
    set_mode(secret, 0);
    if File::open(world::path(secret.as_ref())).is_err() {
        assert_ne!(exec_code(&["-i", "s/keep/gone/", secret]), 0);
        assert!(!has_temp_files("/unreadable"));
        set_mode(secret, 0o600);
        assert_eq!(read_text(secret), "keep-me\n");
    }

    let kind = |name: &str| {
        let meta = fs::symlink_metadata(world::path(name.as_ref())).unwrap();
        meta.file_type()
    };
    make_dir_all("/links/subdir");
    let link = |to: &Path, name: &str| symlink(to, world::path(name.as_ref())).unwrap();
    link(Path::new("/nonexistent/hsed-target"), "/links/dangling");
    assert_ne!(exec_code(&["-i", "s/x/y/", "/links/dangling"]), 0);
    assert!(kind("/links/dangling").is_symlink());
    assert!(!has_temp_files("/links"));
    assert_ne!(exec_code(&["-i", "s/x/y/", "/links/subdir"]), 0);
    assert!(kind("/links/subdir").is_dir());
    assert!(!has_temp_files("/links"));

    // A link is replaced by a file with the permissions of its target.
    write_text("/links/target.txt", "x\n");
    set_mode("/links/target.txt", 0o600);
    let target = world::path("/links/target.txt".as_ref());
    link(&target, "/links/link.txt");
    assert_eq!(exec_code(&["-i", "s/x/y/", "/links/link.txt"]), 0);
    assert!(kind("/links/link.txt").is_file());
    assert_eq!(mode_bits("/links/link.txt"), 0o600);
    assert_eq!(read_text("/links/link.txt"), "y\n");
    assert_eq!(read_text("/links/target.txt"), "x\n");

    make_dir_all("/ro");
    write_text("/ro/f.txt", "r1\n");
    write_text("/rw.txt", "w1\n");
    set_mode("/ro", 0o555);
    let probe = world::path("/ro/probe.tmp".as_ref());
    if File::create(probe).is_err() {
        assert_eq!(exec_code(&["-i", "s/1/X/", "/ro/f.txt", "/rw.txt"]), 4);
        assert_eq!(read_text("/ro/f.txt"), "r1\n");
        assert_eq!(read_text("/rw.txt"), "w1\n");
        assert!(!has_temp_files("/ro") && !has_temp_files("/"));
    }
    set_mode("/ro", 0o755);
}

#[test]
fn in_place_editing_syncs_temp_file_before_rename_and_survives_power_loss_cuts() {
    assert!(is_fast_script("s/old/new/"));
    assert!(!is_fast_script("G"));

    let path = Path::new("/work/n.txt");
    for (flag, script, before, after, backup) in [
        ("-i", "s/old/new/", "old\n", "new\n", None),
        ("-i", "G", "a1\na2\n", "a1\n\na2\n\n", None),
        (
            "-i.bak",
            "s/old/new/",
            "old\n",
            "new\n",
            Some("/work/n.txt.bak"),
        ),
        (
            "-i/bak*",
            "s/old/new/",
            "old\n",
            "new\n",
            Some("/bak/work/n.txt"),
        ),
    ] {
        let _world = world::enter();
        make_dir_all("/work");
        make_dir_all("/bak/work");
        write_text(path, before);
        assert_exec_in_fs_ok(&[flag, script, "/work/n.txt"], "", "");
        let disk: Files = [(path.into(), before.into())].into();
        let log = world::with(|w| w.log.clone());
        assert!(log.len() >= 3);
        for files in cuts(&disk, &log) {
            let has =
                |name: &Path, text: &str| files.get(name).is_some_and(|t| t == text.as_bytes());
            let saved = backup.is_some_and(|b| has(b.as_ref(), before));
            let fine = match files.get(path) {
                Some(t) if t == before.as_bytes() => true,
                Some(_) => has(path, after) && (backup.is_none() || saved),
                None => saved,
            };
            assert!(fine, "{flag} {script}: {files:?}");
        }
    }

    // After a successful run the new text is there, whatever was not synced.
    let _world = world::enter();
    let big = make_big_text();
    assert!(big.len() > crate::io::BUF);
    make_dir_all("/work");
    write_text("/work/big.txt", big);
    assert_exec_in_fs_ok(&["-i", "s/a/b/g", "/work/big.txt"], "", "");
    let log = world::with(|w| w.log.clone());
    let want = run_vm_str("s/a/b/g", big, cfg());
    let disk: Files = [("/work/big.txt".into(), big.into())].into();
    let after_all = cuts(&disk, &log).pop().unwrap();
    assert_eq!(after_all.len(), 1);
    assert!(after_all[Path::new("/work/big.txt")] == want.as_bytes());
    assert!(read_text("/work/big.txt") == want);
    assert!(!has_temp_files("/work"));
}

/// Runs with a failing step: exit code, messages, and the steps taken.
fn run_sync_probe(fault: StepFault, words: &[&str]) -> (u8, String, Vec<String>) {
    world::with(|w| {
        w.step_fault = fault;
        w.restart_steps();
    });
    let (code, _, err) = exec_in_fs(words, "");
    let steps = world::with(|w| {
        w.step_fault = StepFault::None;
        std::mem::take(&mut w.steps)
    });
    (code, err, steps)
}

#[test]
fn in_place_editing_orders_sync_before_close_and_rename_and_handles_sync_faults() {
    let _world = world::enter();
    make_dir_all("/work");
    make_dir_all("/bak/work");

    let written = ["write", "sync:stable", "close", "rename", "sync_dir:/work"];
    for (script, input, want) in [
        ("s/old/new/", "old\n", "new\n"),
        ("G", "a1\na2\n", "a1\n\na2\n\n"),
        ("d", "drop\n", ""),
    ] {
        write_text("/work/ok.txt", input);
        let words = ["-i", script, "/work/ok.txt"];
        let (code, err, steps) = run_sync_probe(StepFault::None, &words);
        assert_eq!((code, &err[..]), (0, ""));
        assert_eq!(steps, written[usize::from(want.is_empty())..]);
        assert_eq!(read_text("/work/ok.txt"), want);
        assert!(!has_temp_files("/work"));
    }

    // The same without a script.
    write_text("/work/direct.txt", "old\n");
    world::with(|w| w.restart_steps());
    let (target, mut out) = begin("/work/direct.txt");
    out.write(b"new\n").unwrap();
    InPlace::finish(out).unwrap();
    target.commit("").unwrap();
    assert_eq!(world::with(|w| std::mem::take(&mut w.steps)), written);
    assert_eq!(read_text("/work/direct.txt"), "new\n");

    // A failed write skips the sync, and the file is still closed.
    world::with(|w| w.step_fault = StepFault::Write);
    let (target, mut out) = begin("/work/direct.txt");
    out.write(b"hi\n").unwrap();
    let e = InPlace::finish(out).unwrap_err();
    drop(target);
    assert_eq!((e.code, &e.msg[..]), (4, "write error"));
    assert_eq!(
        world::with(|w| std::mem::take(&mut w.steps)),
        ["write", "close"]
    );

    // A bare name syncs the working directory, which Blood's log shows as an empty name.
    write_text("rel.txt", "old\n");
    let (code, err, steps) = run_sync_probe(StepFault::None, &["-i", "s/old/new/", "rel.txt"]);
    assert_eq!((code, &err[..]), (0, ""));
    let want = ["write", "sync:stable", "close", "rename", "sync_dir:."];
    assert_eq!(steps, want);
    assert_eq!(read_text("rel.txt"), "new\n");

    for script in ["s/old/new/", "G"] {
        for (fault, message) in [
            (StepFault::Sync, "sync error"),
            (StepFault::Close, "close error"),
        ] {
            write_text("/work/sf.txt", "old\n");
            let (code, err, steps) = run_sync_probe(fault, &["-i.bak", script, "/work/sf.txt"]);
            assert!(code == 4 && err.contains(message), "{err}");
            assert_eq!(steps, ["write", "sync:stable", "close"]);
            assert_eq!(read_text("/work/sf.txt"), "old\n");
            assert!(!exists("/work/sf.txt.bak"));
            assert!(!has_temp_files("/work"));
        }
    }

    write_text("/work/df.txt", "old\n");
    let words = ["-i", "s/old/new/", "/work/df.txt"];
    let (code, err, _) = run_sync_probe(StepFault::SyncDir("/work"), &words);
    assert!(code == 4 && err.contains("cannot sync directory"), "{err}");
    assert_eq!(read_text("/work/df.txt"), "new\n");
    assert!(!has_temp_files("/work"));

    write_text("/work/sb.txt", "old\n");
    let words = ["-i.bak", "s/old/new/", "/work/sb.txt"];
    let (code, err, steps) = run_sync_probe(StepFault::None, &words);
    assert_eq!((code, &err[..]), (0, ""));
    let want = [
        "write",
        "sync:stable",
        "close",
        "rename",
        "rename",
        "sync_dir:/work",
    ];
    assert_eq!(steps, want);

    // A backup elsewhere is synced between the renames. If that fails the original comes back.
    let start = [
        "write",
        "sync:stable",
        "close",
        "rename",
        "sync_dir:/bak/work",
    ];
    let elsewhere = |fault, name: &str, message: &str, rest: &[&str]| {
        write_text(name, "old\n");
        let (code, err, steps) = run_sync_probe(fault, &["-i/bak*", "s/old/new/", name]);
        assert!(code == 4 && err.contains(message), "{err}");
        assert_eq!(steps, [&start[..], rest].concat());
        assert!(!has_temp_files("/work"));
        err
    };
    let sync = "cannot sync directory";
    elsewhere(
        StepFault::SyncDir("/bak/work"),
        "/work/xb.txt",
        sync,
        &["rename", "sync_dir:/work", "sync_dir:/bak/work"],
    );
    assert_eq!(read_text("/work/xb.txt"), "old\n");
    assert!(!exists("/bak/work/xb.txt"));

    // Once the new file is in place, a failed sync leaves it and the backup alone.
    elsewhere(
        StepFault::SyncDir("/work"),
        "/work/xb.txt",
        sync,
        &["rename", "sync_dir:/work"],
    );
    assert_eq!(read_text("/work/xb.txt"), "new\n");
    assert_eq!(read_text("/bak/work/xb.txt"), "old\n");
    assert!(!has_temp_files("/bak/work"));

    // The second rename fails: the backup is renamed back.
    elsewhere(
        StepFault::RenameAt(2),
        "/work/rr.txt",
        "cannot rename file",
        &["rename", "rename", "sync_dir:/work", "sync_dir:/bak/work"],
    );
    assert_eq!(read_text("/work/rr.txt"), "old\n");
    assert!(!exists("/bak/work/rr.txt"));

    // Not even that works: the message says where the original is.
    let err = elsewhere(
        StepFault::RenameFrom(2),
        "/work/rf.txt",
        "cannot rename file",
        &["rename", "rename", "sync_dir:/bak/work"],
    );
    assert!(err.contains("failed to restore backup /bak/work/rf.txt"));
    assert!(!exists("/work/rf.txt"));
    assert_eq!(read_text("/bak/work/rf.txt"), "old\n");

    // A read-only file is replaced and stays read-only.
    write_text("/ro.txt", "old\n");
    set_mode("/ro.txt", 0o444);
    assert_eq!(exec_code(&["-i", "s/old/new/", "/ro.txt"]), 0);
    assert_eq!(read_text("/ro.txt"), "new\n");
    assert_eq!(mode_bits("/ro.txt"), 0o444);
    assert!(!has_temp_files("/"));
}
