//! The 89 cases of upstream's `bconform` suite for `bfd`, over its corpus of links, special
//! files, modes and dated files, which the shared conformance runner cannot build.
//!
//! `suite.golden` holds what Blood's `bfd` printed. With `HEME_BLOOD_BIN` set the oracle runs
//! again and must still agree; `HEME_RECORD=1` as well rewrites the file.
use std::fmt::Write as _;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FILES: &[(&str, &str)] = &[
    (".git/HEAD", "ref: refs/heads/main\n"),
    (
        ".gitignore",
        "/root_only.txt\ndir_only/\n*.ign\n!keep.ign\n",
    ),
    (".ignore", "from_ignore.txt\n"),
    (".fdignore", "fd_hidden.txt\n"),
    ("root_only.txt", "root\n"),
    ("keep.ign", "keep\n"),
    ("drop.ign", "drop\n"),
    ("dir_only/x.txt", "inside\n"),
    ("from_ignore.txt", "ignored\n"),
    ("fd_hidden.txt", "ignored\n"),
    ("a.txt", "plain\n"),
    ("b.rs", "rust\n"),
    ("A_UP.TXT", "upper text\n"),
    ("c.RS", "upper rust\n"),
    ("foo_lower.txt", "lower foo\n"),
    ("Foo_upper.txt", "upper foo\n"),
    ("a.tar.gz", "tarball\n"),
    ("-weird.txt", "dash\n"),
    ("foo/bar.rs", "nested\n"),
    ("foo/baz.txt", "nested text\n"),
    ("sub/deep/inner.rs", "deep rust\n"),
    ("sub/deep/deeper/deepest/leaf.txt", "deepest\n"),
    (".hid/inner.rs", "hidden rust\n"),
    (".hidden.RS", "hidden upper rust\n"),
    ("empty.txt", ""),
    ("exec.sh", "#!/bin/sh\n"),
    ("plain.sh", "#!/bin/sh\n"),
];

fn build(corpus: &Path) {
    for d in ["sub/deep/deeper/deepest", "empty_dir", "olds", "dated"] {
        std::fs::create_dir_all(corpus.join(d)).unwrap();
    }
    for (name, body) in FILES {
        let p = corpus.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    for n in [100, 1000, 1024, 1500, 2000] {
        std::fs::write(corpus.join(format!("size{n}")), vec![0; n]).unwrap();
    }
    for (name, mode) in [("exec.sh", 0o755), ("plain.sh", 0o644)] {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(corpus.join(name), mode).unwrap();
    }
    for (target, link) in [
        ("a.txt", "link_file"),
        ("sub", "link_dir"),
        ("nowhere", "link_broken"),
        ("loop_b", "loop_a"),
        ("loop_a", "loop_b"),
    ] {
        symlink(target, corpus.join(link)).unwrap();
    }
    let fifo = std::ffi::CString::new(corpus.join("fifo").as_os_str().as_bytes()).unwrap();
    // SAFETY: the path is NUL-terminated.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o644) }, 0);
    let now = SystemTime::now();
    let ago = |secs| now - Duration::from_secs(secs);
    let at = |secs| UNIX_EPOCH + Duration::from_secs(secs);
    for (name, time) in [
        ("olds/old90m", ago(5_400)),
        ("olds/old3d", ago(259_200)),
        ("olds/old40d", ago(3_456_000)),
        ("olds/old420d", ago(36_288_000)),
        ("dated/old2019", at(1_559_347_200)),
        ("dated/new2021", at(1_622_505_600)),
    ] {
        let f = std::fs::File::create(corpus.join(name)).unwrap();
        f.set_modified(time).unwrap();
    }
}

/// How upstream compares a case's output.
#[derive(Clone, Copy)]
enum By {
    Sorted,
    Nul,
    /// Only how many lines there are, because which ones is unspecified.
    Count,
    /// One line whose words come in any order.
    Batch,
}

fn cases() -> Vec<(&'static str, Vec<&'static str>, By)> {
    let sorted: &[(&str, &[&str])] = &[
        ("literal-any", &["foo"]),
        ("literal-none", &["zzzznotfound"]),
        ("fixed-strings", &["-F", "a.tar"]),
        ("regex-anchored", &["^b.*\\.rs$"]),
        ("glob-rust", &["-g", "*.rs"]),
        ("glob-full-path", &["-p", "-g", "**/*.rs"]),
        ("glob-full-path-deep", &["-p", "-g", "**/deep/**"]),
        ("smart-case-upper", &["Foo"]),
        ("ignore-case", &["-i", "Foo"]),
        ("case-sensitive-lower", &["-s", "foo"]),
        ("path-pattern-needs-full", &["sub/deep"]),
        ("path-pattern-full", &["-p", "sub/deep"]),
        ("full-path-absolute-glob", &["-p", "-g", "CORPUS/foo/*.rs"]),
        ("full-path-absolute-deep", &["-p", "CORPUS/sub/deep"]),
        (
            "full-path-absolute-literal",
            &["-p", "-F", "CORPUS/.hid/inner.rs", "-H"],
        ),
        ("full-path-relative-anchor", &["-p", "-g", "foo/*.rs"]),
        ("full-path-relative-dot", &["-p", "-F", "./a.txt"]),
        (
            "full-path-absolute-none",
            &["-p", "-F", "CORPUS/does-not-exist"],
        ),
        ("full-path-relative-root", &["-p", "-F", "sub/deep", "sub"]),
        (
            "full-path-relative-root-dir",
            &["-p", "-F", "sub/deep/", "sub"],
        ),
        (
            "full-path-dash-strip-never",
            &["--strip-cwd-prefix=never", "-p", "-F", "weird", "-d", "1"],
        ),
        ("type-file", &["-t", "f", ""]),
        ("type-dir", &["-t", "d", ""]),
        ("type-link", &["-t", "l", ""]),
        ("type-exec", &["-t", "x", ""]),
        ("type-empty", &["-t", "e", ""]),
        ("type-file-and-dir", &["-t", "f", "-t", "d", ""]),
        ("type-file-long", &["-t", "file", ""]),
        ("type-directory-long", &["-t", "directory", ""]),
        ("type-dir-long", &["-t", "dir", ""]),
        ("type-symlink-long", &["-t", "symlink", ""]),
        ("type-executable-long", &["-t", "executable", ""]),
        ("type-empty-long", &["-t", "empty", ""]),
        ("type-pipe-long", &["-t", "pipe", ""]),
        ("type-pipe-short", &["-t", "p", ""]),
        ("ext-rs", &["-e", "rs", ""]),
        ("ext-dot-rs", &["-e", ".rs", ""]),
        ("ext-compound", &["-e", "tar.gz", ""]),
        ("ext-upper", &["-e", "RS", ""]),
        ("exclude-glob", &["-E", "*.ign", ""]),
        ("exclude-dir", &["-E", "dir_only", ""]),
        ("hidden", &["-H", "inner"]),
        ("no-ignore", &["-I", "from_ignore"]),
        ("unrestricted", &["-u", "inner"]),
        ("depth-one", &["-d", "1", ""]),
        ("min-depth", &["--min-depth", "3", ""]),
        ("exact-depth", &["--exact-depth", "2", ""]),
        ("prune-dirs", &["--prune", "-t", "d", "sub"]),
        ("follow-links", &["-L", "-t", "f", ""]),
        ("size-exact", &["-S", "100b", ""]),
        ("size-exact-binary", &["-S", "1ki", ""]),
        ("size-min", &["-S", "+1k", ""]),
        ("size-max", &["-S", "-1k", ""]),
        ("size-two-filters", &["-S", "+100b", "-S", "-2k", ""]),
        ("size-dirs-never", &["-S", "+0b", "-t", "d", ""]),
        (
            "changed-within-hours",
            &["--changed-within", "2h", "-t", "f", ""],
        ),
        (
            "changed-within-days",
            &["--changed-within", "3d", "-t", "f", ""],
        ),
        (
            "changed-within-month",
            &["--changed-within", "1mo", "-t", "f", ""],
        ),
        (
            "changed-before-day",
            &["--changed-before", "1d", "-t", "f", ""],
        ),
        (
            "changed-before-days",
            &["--changed-before", "30d", "-t", "f", ""],
        ),
        (
            "changed-date-before",
            &["--changed-before", "2020-01-01", "-t", "f", ""],
        ),
        (
            "changed-date-within",
            &["--changed-within", "2020-01-01", "-t", "f", ""],
        ),
        (
            "changed-window",
            &[
                "--changed-within",
                "1y",
                "--changed-before",
                "30d",
                "-t",
                "f",
                "",
            ],
        ),
        (
            "changed-within-extension",
            &["--changed-within", "2h", "-e", "rs", ""],
        ),
        ("empty-and-extension", &["-t", "e", "-e", "rs", ""]),
        ("strip-always", &["--strip-cwd-prefix=always", ""]),
        ("strip-never", &["--strip-cwd-prefix=never", ""]),
        ("exec-path", &["-x", "echo", "{}", ";"]),
        ("exec-basename", &["-t", "f", "-x", "echo", "{/}", ";"]),
        ("exec-parent", &["-t", "f", "-x", "echo", "{//}", ";"]),
        ("exec-no-ext", &["-t", "f", "-x", "echo", "{.}", ";"]),
        (
            "exec-basename-no-ext",
            &["-t", "f", "-x", "echo", "{/.}", ";"],
        ),
        ("exec-inline", &["-t", "f", "-x", "echo", "pre{}post", ";"]),
        (
            "exec-repeat",
            &["-x", "echo", "A", ";", "-x", "echo", "B", ";"],
        ),
        ("bad-root", &["", "/nonexistent-bfd-root"]),
        ("mixed-roots", &["", ".", "/nonexistent-bfd-root"]),
        ("bad-size", &["-S", "nonsense", ""]),
        ("bad-duration", &["--changed-within", "nonsense", ""]),
        (
            "exact-and-min",
            &["--exact-depth", "2", "--min-depth", "1", ""],
        ),
    ];
    let counted: &[(&str, &[&str])] = &[
        ("max-results", &["--max-results", "3", ""]),
        ("first-result", &["-1", ""]),
        ("quiet-has-results", &["-q", "foobar"]),
        ("exec-failing", &["-t", "f", "-x", "false", ";"]),
        ("exec-dangling", &["-x", "echo", "A", ";", "-x"]),
        ("exec-batch-failing", &["-X", "false", ";"]),
    ];
    let batches: &[(&str, &[&str])] = &[
        ("exec-batch", &["-X", "echo", "{}", ";"]),
        ("exec-batch-args", &["-X", "echo", "pre", "{}", "post", ";"]),
        ("exec-batch-basename", &["-X", "echo", "{/}", ";"]),
    ];
    let with = |list: &[(&'static str, &'static [&'static str])], by: By| {
        list.iter()
            .map(move |(id, args)| (*id, args.to_vec(), by))
            .collect::<Vec<_>>()
    };
    let mut all = with(sorted, By::Sorted);
    all.extend(with(counted, By::Count));
    all.extend(with(batches, By::Batch));
    all.push(("print0", vec!["-0", ""], By::Nul));
    all
}

/// Replaces the tool's own name, leaving words such as `nonexistent-bfd-root` alone.
fn rename(s: &str) -> String {
    let own = |l: &str| match l.strip_prefix("bfd: ") {
        Some(rest) => format!("hfd: {}", rest.replace("`bfd ", "`hfd ")),
        None => l.to_string(),
    };
    s.lines().map(own).collect::<Vec<_>>().join("\n")
}

fn transcript(bin: &Path, corpus: &Path, home: &Path) -> String {
    let here = corpus.to_str().unwrap();
    let mut out = String::new();
    for (id, args, by) in cases() {
        let args = args.iter().map(|a| a.replace("CORPUS", here));
        let r = Command::new(bin)
            .args(args)
            .current_dir(corpus)
            .env_clear()
            .envs([("PATH", "/usr/bin:/bin"), ("LC_ALL", "C"), ("TZ", "UTC")])
            .envs([("TERM", "dumb"), ("NO_COLOR", "1")])
            .env("HOME", home)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8(r.stdout).unwrap().replace(here, "CORPUS");
        let split = match by {
            By::Nul => '\0',
            By::Batch => ' ',
            By::Sorted | By::Count => '\n',
        };
        let mut parts: Vec<&str> = text
            .split(split)
            .map(|p| p.trim_end_matches('\n'))
            .collect();
        parts.retain(|p| !p.is_empty());
        parts.sort_unstable();
        let body = match by {
            By::Count => format!("{} lines", parts.len()),
            _ => parts.join("\n"),
        };
        writeln!(out, "== {id}: exit {}", r.status.code().unwrap()).unwrap();
        for l in body.lines() {
            writeln!(out, "{l}").unwrap();
        }
        for l in rename(&String::from_utf8(r.stderr).unwrap()).lines() {
            writeln!(out, "stderr: {l}").unwrap();
        }
    }
    out
}

#[test]
fn bconform_suite_matches_blood() {
    assert_eq!(cases().len(), 89);
    let tmp = tempfile::tempdir().unwrap();
    let top = tmp.path().canonicalize().unwrap();
    let (corpus, home) = (top.join("corpus"), top.join("home"));
    std::fs::create_dir_all(home.join(".config/git")).unwrap();
    std::fs::write(home.join(".config/git/ignore"), "# empty\n").unwrap();
    std::fs::create_dir(&corpus).unwrap();
    build(&corpus);
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/suite.golden");
    if let Some(dir) = std::env::var_os("HEME_BLOOD_BIN") {
        let live = transcript(&Path::new(&dir).join("bfd"), &corpus, &home);
        if std::env::var_os("HEME_RECORD").is_some() {
            std::fs::write(&golden, &live).unwrap();
        }
        assert_eq!(live, std::fs::read_to_string(&golden).unwrap());
    }
    let ours = transcript(Path::new(env!("CARGO_BIN_EXE_hfd")), &corpus, &home);
    let want = std::fs::read_to_string(&golden).unwrap();
    for (a, b) in ours.split("== ").zip(want.split("== ")) {
        assert_eq!(a, b);
    }
    assert_eq!(ours, want);
}
