//! Trees and files of a real file system, and the report about them.
use super::*;
use crate::report::{Report, sort_files};
use crate::walk::{Job, Pool, Walk, Worker, count_root_file, count_tree};
use heme_walk::{
    DirFd, DirIgnore, Errno, FileKind, MAX_DEPTH, RawDirItem, RawListConfig, RootIgnore,
    join_path_cstr, new_cstr, publish_dig,
};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::AtomicUsize;

#[test]
fn real_walk_respects_gitignore_rgignore_no_ignore_hidden_e_t_json_decode_and_missing_path_exit_2()
{
    let d = Dir::new();
    d.write(".gitignore", "ignored/\n*.gen.rs\n");
    d.write(".rgignore", "rg_skip.go\n");
    d.write("app.blood", "// hi\nlet x = 1\n\n");
    d.write("lib.rs", "fn a() {}\n");
    d.write("skip.gen.rs", "fn b() {}\nfn c() {}\n");
    d.write("rg_skip.go", "package p\n");
    d.write(".hidden.py", "# hidden\nx = 1\n");
    d.write("ignored/dead.py", "x = 1\ny = 2\n");
    d.write("bin.blood", "a\0\n");
    let root = &d.root()[..];
    let run = |args: &[&str], path: &str| {
        let ran = execute(&[args, &[path]].concat());
        assert_eq!(ran.code, 0);
        ran
    };
    let lines = |v: &Value| ["lines", "code", "comments", "blanks"].map(|k| number(v, k));

    let ran = run(&["--json", "--files"], root);
    assert_eq!(ran.files(), 2);
    let doc = ran.json();
    let total = lines(&doc["total"]);
    assert_eq!(total, [4, 2, 1, 1]);
    let langs = doc["languages"].as_array().unwrap();
    assert_eq!(langs.len(), 2);
    let mut sum = 0;
    for l in langs {
        let [all, code, comments, blanks] = lines(l);
        assert_eq!(all, code + comments + blanks);
        let files = l["reports"].as_array().unwrap().iter();
        assert_eq!(files.map(|f| number(f, "lines")).sum::<u64>(), all);
        sum += all;
    }
    assert_eq!(sum, total[0]);

    let ran = run(&["--json", "--no-ignore"], root);
    assert_eq!(ran.files(), 5);
    assert_eq!(number(&ran.json()["total"], "lines"), 9);
    assert_eq!(run(&["--json", "--hidden", "-t", "py"], root).files(), 1);
    assert_eq!(run(&["--json", "-e", "*.rs"], root).files(), 1);

    let table = run(&["--compact", "--sort", "name"], root).stdout;
    for name in ["Blood", "Rust", "Total"] {
        assert!(table.contains(name));
    }
    assert!(!table.contains("==="));
    let ran = run(&["--json", "-t", "blood,rs", "--sort", "lines"], root);
    assert_eq!(ran.files(), 2);

    // A file as the root.
    let ran = run(&["--json"], &d.at("app.blood"));
    assert_eq!(ran.files(), 1);
    assert_eq!(number(&ran.json()["total"], "lines"), 3);
    assert_eq!(execute(&[&d.at("does-not-exist")]).code, 2);
}

#[test]
fn json_report_pins_compact_field_order_language_grouping_and_omitted_empty_reports() {
    let d = Dir::new();
    d.write("a.rs", "fn a() {}\n");
    d.write("b.py", "# c\nx = 1\n");
    let ran = execute(&["--json", "--files", "--sort", "code", &d.root()]);
    assert_eq!(ran.code, 0);
    let want = concat!(
        r#"{"total":{"files":2,"lines":3,"code":2,"comments":1,"blanks":0,"bytes":20},"languages":["#,
        r#"{"name":"Python","files":1,"lines":2,"code":1,"comments":1,"blanks":0,"bytes":10,"reports":["#,
        r#"{"path":"b.py","lines":2,"code":1,"comments":1,"blanks":0,"bytes":10}]},"#,
        r#"{"name":"Rust","files":1,"lines":1,"code":1,"comments":0,"blanks":0,"bytes":10,"reports":["#,
        r#"{"path":"a.rs","lines":1,"code":1,"comments":0,"blanks":0,"bytes":10}]}]}"#,
        "\n"
    );
    assert_eq!(ran.stdout, want);
    let ran = execute(&["--json", "--sort", "name", &d.root()]);
    assert_eq!(ran.code, 0);
    let want = concat!(
        r#"{"total":{"files":2,"lines":3,"code":2,"comments":1,"blanks":0,"bytes":20},"languages":["#,
        r#"{"name":"Python","files":1,"lines":2,"code":1,"comments":1,"blanks":0,"bytes":10},"#,
        r#"{"name":"Rust","files":1,"lines":1,"code":1,"comments":0,"blanks":0,"bytes":10}]}"#,
        "\n"
    );
    assert_eq!(ran.stdout, want);
}

/// Whether something with a name that may be no UTF-8 could be made. File systems of macOS refuse
/// such names, but those of Linux never do.
fn made(result: std::io::Result<()>) -> bool {
    if cfg!(target_os = "linux") {
        result.as_ref().unwrap();
    }
    result.is_ok()
}

fn write_raw(d: &Dir, name: &[u8], text: &str) -> bool {
    made(std::fs::write(d.path().join(OsStr::from_bytes(name)), text))
}

#[test]
fn non_utf_8_file_and_directory_roots_are_counted_through_raw_argv_and_ospath_walking() {
    let d = Dir::new();
    let raw = |name: &[u8]| d.path().join(OsStr::from_bytes(name));
    if !made(std::fs::create_dir(raw(b"\x80dir"))) {
        return;
    }
    assert!(write_raw(&d, b"\x80dir/a.rs", "fn a() {}\n"));
    assert!(write_raw(&d, b"\x81.rs", "fn b() {}\n"));
    let bytes = |name: &[u8]| raw(name).as_os_str().as_bytes().to_vec();
    let args = [b"--json".to_vec(), bytes(b"\x80dir"), bytes(b"\x81.rs")];
    let ran = captured(None, || crate::exec(&args));
    assert_eq!(ran.code, 0);
    assert_eq!(ran.files(), 2);
    assert_eq!(number(&ran.json()["total"], "lines"), 2);
}

#[test]
fn walk_failures_preserve_readable_files_malformed_ignore_and_direct_traversal_depth_limit() {
    let d = Dir::new();
    d.write("ok.rs", "fn main() {}\n");
    // Rules that are no UTF-8 cannot be read, but the files are counted all the same.
    d.write(".gitignore", b"*.none\n\xff");
    let ran = execute(&["--json", &d.root()]);
    assert_eq!((ran.code, ran.files()), (2, 1));

    // One step above the limit. That many directories would not fit into a path.
    d.make_dir("child");
    let mut out = Results::new();
    count_tree(d.path(), MAX_DEPTH - 1, &settings(true, false), 1, &mut out);
    let want = format!("{}: could not be read", d.at("child"));
    assert_eq!(out.errors, [want]);
    assert_eq!(out.totals[index("Rust")].files, 1);
}

#[test]
fn repeated_sort_uses_last_wins_and_multi_root_keeps_counting_valid_roots_when_one_is_missing() {
    let o = parse(&["--sort", "code", "--sort", "lines", "."]);
    assert_eq!(o.ok().unwrap().sort, Sort::Lines);
    let d = Dir::new();
    d.write("ok.rs", "fn main() {}\n");
    let missing = d.at("missing");
    let ran = execute(&["--json", &missing, &d.root()]);
    assert_eq!((ran.code, ran.files()), (2, 1));
    let ran = execute(&["--json", &missing]);
    assert_eq!((ran.code, ran.files()), (2, 0));
}

#[test]
fn parallel_subtrees_inherit_ignore_rules_and_produce_the_serial_file_report() {
    let d = Dir::new();
    d.write(".gitignore", "src/*/generated.rs\n");
    for i in 0..12 {
        let sub = format!("src/d{i}");
        d.write(&format!("{sub}/.ignore"), "*.go\n");
        d.write(&format!("{sub}/generated.rs"), "// generated\n");
        d.write(&format!("{sub}/skipped.go"), "package skipped\n");
        for j in 0..4 {
            d.write(&format!("{sub}/{j}.rs"), "// hi\nfn main() {}\n");
        }
    }
    for mode in ["--json", "--no-ignore"] {
        let run = |j| execute(&[mode, "--files", "--sort", "lines", j, &d.root()]);
        let serial = run("-j1");
        assert_eq!(serial.code, 0);
        assert_eq!(run("-j4"), serial);
        if mode == "--json" {
            assert_eq!(serial.files(), 48);
        }
    }
}

#[test]
fn execute_skips_fifo_and_dev_zero_gitignore_without_hanging_or_oom_while_counting_sibling_files() {
    let d = Dir::new();
    d.write("fifo/d.c", "int d;\n");
    d.fifo("fifo/.gitignore");
    d.write("zero/e.c", "int e;\n");
    std::os::unix::fs::symlink("/dev/zero", d.path().join("zero/.gitignore")).unwrap();
    for dir in ["fifo", "zero"] {
        let ran = execute(&["--json", &d.at(dir)]);
        assert_eq!((ran.code, ran.files()), (0, 1), "{dir}");
    }
}

#[test]
fn nested_ignore_dirs_publish_and_resolve_digbank_across_child_subtrees_without_leaking_to_siblings_or_parent()
 {
    let d = Dir::new();
    d.write("root.go", "package root\n");
    d.write("a/.gitignore", "*.go\n!keep.go\n");
    d.write("a/top.go", "package top\n");
    d.write("a/keep.go", "package keep\n");
    d.write("a/sub/.ignore", "*.py\n");
    d.write("a/sub/child.go", "package child\n");
    d.write("a/sub/keep.go", "package keep\n");
    d.write("a/sub/child.rs", "fn child() {}\n");
    d.write("a/sub/deep/leaf.go", "package leaf\n");
    d.write("a/sub/deep/drop.py", "x = 1\n");
    d.write("a/sub/deep/leaf.rs", "fn leaf() {}\n");
    d.write("a/other/skip.go", "package skip\n");
    d.write("a/other/stay.py", "y = 2\n");
    d.write("a/other/c1/drop1.go", "package d1\n");
    d.write("a/other/c2/drop2.go", "package d2\n");
    d.write("sibling/sib.go", "package sib\n");
    d.write("sibling/sib.py", "z = 3\n");
    d.write("sibling/nested/nest.go", "package nest\n");

    let run = |j| execute(&["--json", "--files", "--sort", "name", "-j", j, &d.root()]);
    let ran = run("4");
    assert_eq!((ran.code, &ran.stderr[..]), (0, ""));
    assert_eq!(run("1"), ran);
    assert_eq!(ran.files(), 9);
    let mut paths = ran.paths();
    paths.sort();
    let want = [
        "a/keep.go",
        "a/other/stay.py",
        "a/sub/child.rs",
        "a/sub/deep/leaf.rs",
        "a/sub/keep.go",
        "root.go",
        "sibling/nested/nest.go",
        "sibling/sib.go",
        "sibling/sib.py",
    ];
    assert_eq!(paths, want);
    let ran = execute(&["--json", "--no-ignore", "-j", "4", &d.root()]);
    assert_eq!((ran.code, ran.files()), (0, 16));
}

#[test]
fn walk_skips_in_tree_source_directory_dangling_and_cyclic_symlinks_while_root_symlinks_follow_and_loops_fail_exit_2()
 {
    let d = Dir::new();
    d.write("outside/ext.rs", "fn ext() {}\n");
    d.write("outside_dir/deep.rs", "fn deep() {}\n");
    d.write("tree/real.rs", "fn real() {}\n");
    d.write("tree/sub/in.rs", "fn inside() {}\n");
    for (to, name) in [
        ("tree/real.rs", "tree/link_in.rs"),
        ("outside/ext.rs", "tree/link_out.rs"),
        ("outside_dir", "tree/link_dir"),
        ("tree/missing.rs", "tree/dangling.rs"),
        ("outside/ext.rs", "tree/.hidden_link.rs"),
        ("tree/self_loop", "tree/self_loop"),
        ("tree", "tree/sub/back"),
        ("tree/cyc_b", "tree/cyc_a"),
        ("tree/cyc_a", "tree/cyc_b"),
        ("tree/.git", "tree/.git"),
    ] {
        d.link(to, name);
    }
    for mode in [&["-j", "1"][..], &["--no-ignore", "--hidden", "-j", "4"]] {
        let tree = d.at("tree");
        let ran = execute(&[&["--json", "--files"], mode, &[&tree]].concat());
        assert_eq!((ran.code, &ran.stderr[..]), (0, ""));
        assert_eq!(ran.files(), 2);
        let mut paths = ran.paths();
        paths.sort();
        assert_eq!(paths, ["real.rs", "sub/in.rs"]);
    }

    // A link on the command line is followed. If that fails, there is a message.
    d.link("outside/ext.rs", "root_file.rs");
    d.link("tree", "root_dir");
    d.link("root_loop", "root_loop");
    d.link("no_target.rs", "root_dead.rs");
    for (name, files) in [("root_file.rs", 1), ("root_dir", 2)] {
        let ran = execute(&["--json", &d.at(name)]);
        assert_eq!((ran.code, &ran.stderr[..]), (0, ""));
        assert_eq!(ran.files(), files);
    }
    for name in ["root_loop", "root_dead.rs"] {
        let ran = execute(&["--json", &d.at(name)]);
        assert_eq!((ran.code, ran.files()), (2, 0));
        assert!(ran.stderr.contains(name));
    }
}

#[test]
fn count_root_file_keeps_path_and_closes_fd_on_open_first_read_second_read_and_mid_stream_fs_errors()
 {
    let d = Dir::new();
    let path = d.write("f.rs", "");
    let count = |open, read, chunks: &[&[u8]]| {
        faults::arm(open, read, chunks);
        let mut out = Results::new();
        count_root_file(Path::new(&path), &settings(false, true), &mut out);
        (out, faults::disarm(&path))
    };
    let fails = |open, read, chunks: &[&[u8]], message: &str| {
        let (out, calls) = count(open, read, chunks);
        assert_eq!(out.errors, [format!("{path}: {message}")]);
        assert_eq!(out.totals[index("Rust")].files, 0);
        assert!(out.rows.is_empty());
        calls
    };
    let (denied, io) = ("Permission denied", "Input/output error");
    let calls = fails(Some(libc::EACCES), None, &[], denied);
    assert_eq!(calls, (0, 0, 0));
    let calls = fails(None, Some((1, libc::EIO)), &[], io);
    assert_eq!(calls, (1, 1, 1));
    let chunks: [&[u8]; 1] = [b"fn a() {}\n"];
    let calls = fails(None, Some((2, libc::EACCES)), &chunks, denied);
    assert_eq!(calls, (1, 1, 2));
    // After a byte order mark that comes byte by byte.
    let chunks: [&[u8]; 3] = [b"\xef", b"\xbb", b"\xbf// c\n"];
    let calls = fails(None, Some((4, libc::EIO)), &chunks, io);
    assert_eq!(calls, (1, 1, 4));

    // Without an error it is fine.
    let chunks: [&[u8]; 4] = [b"\xef", b"\xbb", b"\xbf", b"// c\nfn ok() {}\n"];
    let (out, calls) = count(None, None, &chunks);
    assert!(out.errors.is_empty());
    let want = Counts {
        files: 1,
        lines: 2,
        blanks: 0,
        comments: 1,
        code: 1,
        bytes: 19,
    };
    assert_eq!(out.totals[index("Rust")], want);
    assert_eq!(out.rows.len(), 1);
    assert_eq!(out.rows[0].path, path);
    assert_eq!(calls, (1, 1, 5));

    faults::arm(None, Some((1, libc::EIO)), &[]);
    let ran = execute(&["--json", "--no-ignore", &path]);
    assert_eq!(faults::disarm(&path), (1, 1, 1));
    assert_eq!((ran.code, ran.files()), (2, 0));
    let want = format!("hloc: {path}: Input/output error");
    assert!(ran.stderr.contains(&want));
}

/// The walk of `root`, before anything was listed.
fn walk_of<'a>(root: &Path, s: &'a Settings) -> (Vec<u8>, Walk<'a>) {
    let raw = root.as_os_str().as_bytes();
    let path = new_cstr(raw);
    let list = RawListConfig {
        scan_ignore_dots: !s.no_ignore,
        sort_entries: false,
        files_and_dirs_only: true,
        drop_hidden: s.no_ignore,
        drop_hidden_dirs: false,
        nul_terminate: true,
        filter_files: true,
        follow: false,
        want_meta: false,
    };
    let walk = Walk {
        s,
        list,
        root: DirFd::open_path_bytes(raw, true).unwrap(),
        rules: RootIgnore::empty(),
        rel: join_path_cstr(&path, b"x").len() - 2,
        local: None,
    };
    (path, walk)
}

/// A worker that is about to count these files.
fn worker_with(files: &[&str]) -> Worker {
    let mut worker = Worker::default();
    for file in files {
        let item = RawDirItem {
            off: worker.names.len() as u32,
            len: file.len() as u32,
            kind: FileKind::File,
            ino: 0,
            meta: Default::default(),
        };
        worker.names.extend_from_slice(file.as_bytes());
        worker.names.push(0);
        worker.kept.push((item, index("Rust")));
    }
    worker
}

#[test]
fn count_kept_open_list_and_digbank_release_handle_errors_cleanly_without_dropping_siblings_or_leaking()
 {
    let d = Dir::new();
    d.make_dir("as_dir.rs");
    d.write("ok.rs", "fn ok() {}\n");
    d.write("sub/.gitignore", "*.go\n");
    d.write("sub/plain.txt", "hi\n");
    d.write("sub/keep/a.rs", "fn a() {}\n");
    d.write("sub/keep/skip.go", "package skip\n");
    d.link("sub/keep", "sub/dir_link");

    // Files that are gone or that are directories by now.
    let s = settings(false, true);
    let (path, w) = walk_of(d.path(), &s);
    let mut out = Results::new();
    let mut worker = worker_with(&["missing.rs", "as_dir.rs", "ok.rs"]);
    worker.count(&w, &w.root, &path, &mut out);
    assert_eq!(out.totals[index("Rust")].files, 1);
    assert_eq!(out.rows.len(), 1);
    assert_eq!(out.rows[0].path, "ok.rs");
    let want = [
        format!("{}: No such file or directory", d.at("missing.rs")),
        format!("{}: Is a directory", d.at("as_dir.rs")),
    ];
    assert_eq!(out.errors, want);

    // The same for directories.
    let mut open = |name: &str| {
        let opened = worker.open(&w, &join_path_cstr(&path, name.as_bytes()));
        opened.map(|_| ()).map_err(|Errno(e)| e)
    };
    assert_eq!(open("no_such"), Err(libc::ENOENT));
    assert_eq!(open("sub/plain.txt"), Err(libc::ENOTDIR));
    assert!(matches!(
        open("sub/dir_link"),
        Err(libc::ELOOP | libc::ENOTDIR)
    ));
    assert_eq!(open("sub/keep"), Ok(()));

    // A directory that cannot be opened gives its rules back all the same.
    let mut pool = Pool::new();
    pool.live = AtomicUsize::new(2);
    let rules = publish_dig(&pool.bank, DirIgnore::root(true), 2);
    assert_ne!(rules, 0);
    for name in ["sub/gone", "sub/keep"] {
        pool.jobs.lock().unwrap().push_back(Job {
            path: join_path_cstr(&path, name.as_bytes()),
            depth: 2,
            rules,
        });
    }
    let mut out = Results::new();
    worker.run(&w, &pool, &mut out);
    let want = format!("{}: No such file or directory", d.at("sub/gone"));
    assert_eq!(out.errors, [want]);
    assert_eq!(out.totals[index("Rust")].files, 1);
    assert_eq!(pool.bank.into_inner().unwrap().live_slots(), 0);

    // What may not be read. Root may read everything.
    d.write("sub/locked_dir/secret.rs", "fn secret() {}\n");
    d.write("sub/locked.rs", "fn locked() {}\n");
    let mode = |name: &str, mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(d.at(name), mode).unwrap();
    };
    mode("sub/locked_dir", 0);
    mode("sub/locked.rs", 0);
    let may_read = std::fs::File::open(d.at("sub/locked.rs")).is_ok();
    let ran = execute(&["--json", "-j", "2", &d.root()]);
    mode("sub/locked_dir", 0o755);
    if !may_read {
        assert_eq!((ran.code, ran.files()), (2, 2));
        for name in ["sub/locked.rs", "sub/locked_dir"] {
            let want = format!("{}: Permission denied", d.at(name));
            assert!(ran.stderr.contains(&want));
        }
    }
}

#[test]
fn count_kept_rejects_replaced_symlinks_and_skips_fifos_without_blocking() {
    let d = Dir::new();
    d.write("target.rs", "fn t() {}\n");
    d.link("target.rs", "sym.rs");
    d.fifo("pipe.rs");
    let s = settings(true, true);
    let (path, w) = walk_of(d.path(), &s);
    let mut out = Results::new();
    worker_with(&["sym.rs", "pipe.rs", "target.rs"]).count(&w, &w.root, &path, &mut out);
    assert_eq!(out.totals[index("Rust")].files, 1);
    assert_eq!(out.rows.len(), 1);
    assert_eq!(out.rows[0].path, "target.rs");
    assert_eq!(out.errors.len(), 1);
    assert!(out.errors[0].contains("sym.rs"));
}

/// The paths of `--json --files`, which are the same for one thread and for four.
fn paths_in(d: &Dir) -> Vec<String> {
    let run = |j| execute(&["--json", "--files", "-j", j, &d.root()]);
    let ran = run("1");
    assert_eq!(ran.code, 0);
    assert_eq!(run("4"), ran);
    ran.paths()
}

#[test]
fn non_utf_8_sibling_paths_stay_distinct_and_table_output_escapes_control_bytes() {
    assert_eq!(shown(b"\x80.rs"), "\\x80.rs");
    assert_eq!(shown(b"\x81.rs"), "\\x81.rs");
    let counts = Counts {
        files: 1,
        lines: 1,
        code: 1,
        bytes: 2,
        ..Default::default()
    };
    let lang = index("Rust");
    let row = FileRow {
        path: "a\x1bb\nc.rs".into(),
        lang,
        counts,
    };
    let mut totals = [Counts::default(); LANGS.len()];
    totals[lang] = counts;
    let table = Report::new(&totals, vec![row], Sort::Code).table(true);
    assert!(table.contains("  a\\x1bb\\x0ac.rs") && !table.contains('\x1b'));

    let d = Dir::new();
    if !write_raw(&d, b"\x80.rs", "fn a() {}\n") {
        return;
    }
    assert!(write_raw(&d, b"\x81.rs", "fn b() {}\n"));
    assert_eq!(paths_in(&d), ["\\x80.rs", "\\x81.rs"]);
}

#[test]
fn posix_path_display_is_injective_across_raw_bytes_literal_backslashes_and_escapes() {
    let all = [
        (&b"\x80.rs"[..], "\\x80.rs"),
        (b"\x81.rs", "\\x81.rs"),
        (b"\\x80.rs", "\\\\x80.rs"),
        (b"\\\\x80.rs", "\\\\\\\\x80.rs"),
        (b"\\\x80.rs", "\\\\\\x80.rs"),
    ];
    for (i, (path, want)) in all.into_iter().enumerate() {
        assert_eq!(shown(path), want);
        assert!(all[..i].iter().all(|(_, other)| *other != want));
    }
    assert_eq!(shown(b"src/main.rs"), "src/main.rs");
    assert_eq!(shown(b"caf\xc3\xa9\\x.rs"), "café\\\\x.rs");

    // The order of the rows does not depend on the order in which they came.
    let counts = Counts {
        files: 1,
        lines: 1,
        code: 1,
        bytes: 10,
        ..Default::default()
    };
    let row = |(_, path): &(&[u8], &str)| FileRow {
        path: path.to_string(),
        lang: index("Rust"),
        counts,
    };
    let mut forward: Vec<_> = all.iter().map(row).collect();
    let mut backward: Vec<_> = all.iter().rev().map(row).collect();
    sort_files(&mut forward, Sort::Code);
    sort_files(&mut backward, Sort::Code);
    assert!(
        forward
            .iter()
            .map(|r| &r.path)
            .eq(backward.iter().map(|r| &r.path))
    );

    let d = Dir::new();
    if !write_raw(&d, b"\x80.rs", "fn a() {}\n") {
        return;
    }
    assert!(write_raw(&d, b"\x81.rs", "fn b() {}\n"));
    assert!(write_raw(&d, b"\\x80.rs", "fn c() {}\n"));
    assert!(write_raw(&d, b"\\\\x80.rs", "fn d() {}\n"));
    let want = ["\\\\\\\\x80.rs", "\\\\x80.rs", "\\x80.rs", "\\x81.rs"];
    assert_eq!(paths_in(&d), want);
}
