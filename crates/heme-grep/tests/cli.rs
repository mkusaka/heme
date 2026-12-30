//! Behaviour the conformance runner cannot express: symlinks, file times, terminals, signals,
//! closed descriptors, timings, large files and the cache. Expected values were taken from the
//! pinned bgrep.
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, UNIX_EPOCH};
use tempfile::TempDir;

fn hgrep(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hgrep"));
    c.args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", dir)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null());
    c
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    shown(hgrep(dir, args).output().unwrap())
}

fn shown(o: Output) -> (Option<i32>, String, String) {
    let text = |v| String::from_utf8_lossy(v).into_owned();
    (o.status.code(), text(&o.stdout), text(&o.stderr))
}

fn tree(files: &[(&str, &str)]) -> TempDir {
    let t = tempfile::tempdir().unwrap();
    for (p, body) in files {
        let p = t.path().join(p);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
    t
}

fn ok(out: &str) -> (Option<i32>, String, String) {
    (Some(0), out.into(), String::new())
}

#[test]
fn named_binary_default_mapping_at_first_read_boundary() {
    let t = tree(&[("bin/p.bmp", "BM\n\0xyz\n")]);
    // The three-byte BOM probe can emit a complete line before the next
    // read finds NUL. A mapping sees the NUL before printing anything.
    let prefix = if cfg!(target_os = "macos") {
        "BM\n"
    } else {
        ""
    };
    let expected = format!("{prefix}binary file matches (found \"\\0\" byte around offset 3)\n");
    for args in [
        &["BM", "bin/p.bmp"][..],
        &["--binary", "BM", "bin/p.bmp"],
        &["-v", "needle", "bin/p.bmp"],
        &["--binary", "-v", "needle", "bin/p.bmp"],
    ] {
        assert_eq!(run(t.path(), args), ok(&expected), "{args:?}");
    }
}

fn links() -> TempDir {
    let t = tree(&[
        ("d/keep.txt", "needle keep\n"),
        ("par/sibling.txt", "SIBLINGHIT outside\n"),
        ("par/pear/p.txt", "PEARHIT inside\n"),
        ("other/o.txt", "OTHERHIT\n"),
    ]);
    let at = |p: &str| t.path().join(p);
    symlink("nowhere", at("d/.x")).unwrap();
    symlink("nowhere", at("d/gone")).unwrap();
    symlink("keep.txt", at("d/link")).unwrap();
    symlink("..", at("par/pear/up")).unwrap();
    symlink("../../other", at("par/pear/link_other")).unwrap();
    t
}

#[test]
fn symlinks_are_skipped_unless_followed_or_named() {
    let t = links();
    let d = t.path();
    assert_eq!(run(d, &["--files", "d"]), ok("d/keep.txt\n"));
    assert_eq!(run(d, &["needle", "d/link"]), ok("needle keep\n"));
    assert_eq!(
        run(d, &["--sort", "path", "-L", "needle", "d"]),
        (
            Some(2),
            "d/keep.txt:needle keep\nd/link:needle keep\n".into(),
            "hgrep: d/gone: No such file or directory\n".into()
        )
    );
    assert_eq!(
        run(d, &["needle", "d/gone"]),
        (
            Some(2),
            String::new(),
            "hgrep: d/gone: No such file or directory\n".into()
        )
    );
}

#[test]
fn followed_loops_are_reported_once_and_other_links_are_walked() {
    let t = links();
    let d = t.path();
    let looped = "hgrep: File system loop found: par/pear/up points to an ancestor\n";
    assert_eq!(
        run(d, &["--sort", "path", "-L", "--files", "par/pear"]),
        (
            Some(2),
            "par/pear/link_other/o.txt\npar/pear/p.txt\n".into(),
            looped.into()
        )
    );
    for root in ["par/pear", "par"] {
        let (code, out, err) = run(d, &["-L", "SIBLINGHIT", root]);
        let want = if root == "par" {
            "par/sibling.txt:SIBLINGHIT outside\n"
        } else {
            ""
        };
        assert_eq!((code, &*out, &*err), (Some(2), want, looped));
    }
}

#[test]
fn time_sorts_order_files_by_their_times() {
    let t = tree(&[
        ("m/a", "needle a\n"),
        ("m/b", "needle b\n"),
        ("m/c", "needle c\n"),
    ]);
    let d = t.path();
    for (name, modified, accessed) in [("a", 200, 10), ("b", 100, 30), ("c", 300, 20)] {
        let at = |s: u64| UNIX_EPOCH + Duration::from_secs(1_000_000_000 + s);
        let times = fs::FileTimes::new()
            .set_modified(at(modified))
            .set_accessed(at(accessed));
        let f = fs::File::options().write(true).open(d.join("m").join(name));
        f.unwrap().set_times(times).unwrap();
    }
    let order = |args: &[&str]| {
        let (code, out, _) = run(d, &[args, &["--files", "m"]].concat());
        assert_eq!(code, Some(0));
        out.lines().map(|l| &l[2..]).collect::<String>()
    };
    assert_eq!(order(&["--sort", "modified"]), "bac");
    assert_eq!(order(&["--sortr", "modified"]), "cab");
    assert_eq!(order(&["--sort", "accessed"]), "acb");
    assert_eq!(order(&["--sortr", "accessed"]), "bca");
    assert_eq!(order(&["--sort", "created"]).len(), 3);
    assert_eq!(
        run(d, &["--sort", "modified", "needle", "m"]),
        ok("m/b:needle b\nm/a:needle a\nm/c:needle c\n")
    );
}

/// APFS rejects these names, so only Linux can exercise them.
#[cfg(target_os = "linux")]
#[test]
fn non_utf8_names_print_raw_and_as_base64_in_json() {
    use std::os::unix::ffi::OsStrExt;
    let t = tempfile::tempdir().unwrap();
    let name = std::ffi::OsStr::from_bytes(b"bad\xff.txt");
    fs::write(t.path().join(name), "needle bad\n").unwrap();
    let o = hgrep(t.path(), &["-l", "needle", "."]).output().unwrap();
    assert_eq!(o.stdout, b"./bad\xff.txt\n");
    let o = hgrep(t.path(), &["needle"]).arg(name).output().unwrap();
    assert_eq!(o.stdout, b"needle bad\n");
    let (_, out, _) = run(t.path(), &["--json", "needle"]);
    assert!(out.contains(r#"{"path":{"bytes":"YmFk/y50eHQ="}"#), "{out}");
}

/// Replaces every digit run after `"nanos":`, `"secs":` and `"human":` and the `--stats` seconds.
fn without_times(s: &str) -> String {
    let mut out = String::new();
    for line in s.lines() {
        let mut line = line.to_string();
        for key in ["\"nanos\":", "\"secs\":", "\"human\":\"", "\"elapsed\":\""] {
            let mut from = 0;
            while let Some(k) = line[from..].find(key) {
                let a = from + k + key.len();
                let n = line[a..].find([',', '"', '}']).unwrap();
                line.replace_range(a..a + n, "T");
                from = a;
            }
        }
        for tail in [" seconds spent searching", " seconds total"] {
            if line.ends_with(tail) {
                line = format!("T{tail}");
            }
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[test]
fn stats_summarize_every_search() {
    let t = tree(&[
        ("m/a", "needle a\n"),
        ("m/b", "needle b needle\n"),
        ("m/c", "none\n"),
    ]);
    let (code, out, _) = run(t.path(), &["--sort", "path", "--stats", "needle", "m"]);
    assert_eq!(code, Some(0));
    assert_eq!(
        without_times(&out),
        "m/a:needle a\nm/b:needle b needle\n\n3 matches\n2 matched lines\n2 files contained \
         matches\n3 files searched\n33 bytes printed\n30 bytes searched\nT seconds spent \
         searching\nT seconds total\n"
    );
}

#[test]
fn json_records_match_ripgrep() {
    let t = tree(&[("a", "x\nHIT 2\n")]);
    let (code, out, _) = run(t.path(), &["--json", "-B1", "HIT 2", "a"]);
    assert_eq!(code, Some(0));
    let elapsed = r#""elapsed":{"secs":T,"nanos":T,"human":"T"}"#;
    let want = [
        r#"{"type":"begin","data":{"path":{"text":"a"}}}"#.to_string(),
        r#"{"type":"context","data":{"path":{"text":"a"},"lines":{"text":"x\n"},"line_number":1,"absolute_offset":0,"submatches":[]}}"#.into(),
        r#"{"type":"match","data":{"path":{"text":"a"},"lines":{"text":"HIT 2\n"},"line_number":2,"absolute_offset":2,"submatches":[{"match":{"text":"HIT 2"},"start":0,"end":5}]}}"#.into(),
        format!(r#"{{"type":"end","data":{{"path":{{"text":"a"}},"binary_offset":null,"stats":{{{elapsed},"searches":1,"searches_with_match":1,"bytes_searched":8,"bytes_printed":338,"matched_lines":1,"matches":1}}}}}}"#),
        r#"{"data":{"elapsed_total":{"human":"T","nanos":T,"secs":T},"stats":{"bytes_printed":338,"bytes_searched":8,"elapsed":{"human":"T","nanos":T,"secs":T},"matched_lines":1,"matches":1,"searches":1,"searches_with_match":1}},"type":"summary"}"#.into(),
    ];
    assert_eq!(without_times(&out), want.join("\n") + "\n");
}

#[test]
fn a_device_stdin_means_the_working_directory_and_a_pipe_means_stdin() {
    let t = tree(&[("1.txt", "HIT 1\n"), (".h", "HIT h\n")]);
    let d = t.path();
    assert_eq!(run(d, &["HIT"]), ok("1.txt:HIT 1\n"));
    assert_eq!(run(d, &["zzz"]).0, Some(1));
    assert_eq!(
        run(d, &["-g", "*.nope", "HIT"]),
        (
            Some(2),
            String::new(),
            "hgrep: No files were searched, which means hgrep probably applied a filter you \
             didn't expect.\nTry running with --no-ignore or --hidden.\n"
                .into()
        )
    );
    let mut c = hgrep(d, &["HIT"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(b"HIT in\n").unwrap();
    assert_eq!(shown(c.wait_with_output().unwrap()), ok("HIT in\n"));
}

/// Runs with a pseudo-terminal as standard input, output and error.
fn on_tty(mut c: Command) -> String {
    let (mut main, mut side) = (0, 0);
    let null = std::ptr::null_mut();
    // SAFETY: openpty stores two new descriptors through the valid pointers; the optional
    // arguments may be null.
    let r = unsafe { libc::openpty(&mut main, &mut side, null, null.cast(), null.cast()) };
    assert_eq!(r, 0);
    // SAFETY: both descriptors were just created and nothing else owns them.
    let (main, side) = unsafe { (OwnedFd::from_raw_fd(main), OwnedFd::from_raw_fd(side)) };
    let dup = || Stdio::from(side.try_clone().unwrap());
    let mut child = c.stdin(dup()).stdout(dup()).stderr(dup()).spawn().unwrap();
    let reader = std::thread::spawn(move || {
        let (mut out, mut buf) = (vec![], [0; 4096]);
        let mut f = fs::File::from(main);
        while let Ok(n @ 1..) = f.read(&mut buf) {
            out.extend_from_slice(&buf[..n]);
            if out.ends_with(b"<END>") {
                break;
            }
        }
        out
    });
    child.wait().unwrap();
    // The marker shows everything before it arrived; closing first may drop it on macOS.
    let mut side = fs::File::from(side);
    side.write_all(b"<END>").unwrap();
    let out = reader.join().unwrap();
    let out = String::from_utf8(out).unwrap().replace("\r\n", "\n");
    out.strip_suffix("<END>").unwrap().to_string()
}

#[test]
fn a_terminal_gets_headings_line_numbers_and_colors() {
    let t = tree(&[("1.txt", "HIT 1\nx\nHIT 2\n")]);
    let tty = |args: &[&str], term: &str, no_color: bool| {
        let mut c = hgrep(t.path(), args);
        c.env("TERM", term);
        if !no_color {
            c.env_remove("NO_COLOR");
        }
        on_tty(c)
    };
    let plain = "1.txt\n1:HIT 1\n3:HIT 2\n";
    assert_eq!(tty(&["HIT"], "xterm", true), plain);
    assert_eq!(tty(&["HIT"], "dumb", false), plain);
    let hit =
        |n, rest| format!("\x1b[0m\x1b[32m{n}\x1b[0m:\x1b[0m\x1b[1m\x1b[31mHIT\x1b[0m {rest}\n");
    let lines = hit(1, 1) + &hit(3, 2);
    let path = "\x1b[0m\x1b[35m1.txt\x1b[0m\n";
    assert_eq!(tty(&["HIT"], "xterm", false), format!("{path}{lines}"));
    assert_eq!(tty(&["HIT", "1.txt"], "xterm", false), lines);
    assert_eq!(tty(&["--files"], "xterm", false), path);
    assert_eq!(
        tty(
            &["--color=never", "--no-heading", "-N", "HIT"],
            "xterm",
            false
        ),
        "1.txt:HIT 1\n1.txt:HIT 2\n"
    );
}

#[test]
fn a_closed_pipe_kills_quietly_or_fails_when_the_signal_is_ignored() {
    let t = tree(&[("b", &"alpha beta\n".repeat(100_000))]);
    for ignored in [false, true] {
        let mut c = hgrep(t.path(), &["alpha", "b"]);
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        if ignored {
            // SAFETY: signal is async-signal-safe and touches no memory of the parent.
            unsafe {
                c.pre_exec(|| {
                    libc::signal(libc::SIGPIPE, libc::SIG_IGN);
                    Ok(())
                });
            }
        }
        let mut child = c.spawn().unwrap();
        child
            .stdout
            .take()
            .unwrap()
            .read_exact(&mut [0; 10])
            .unwrap();
        let mut err = String::new();
        child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut err)
            .unwrap();
        let status = child.wait().unwrap();
        if ignored {
            assert_eq!((status.code(), &*err), (Some(2), "hgrep: Broken pipe\n"));
        } else {
            assert_eq!((status.signal(), &*err), (Some(libc::SIGPIPE), ""));
        }
    }
}

#[test]
fn an_unwritable_stdout_is_an_error() {
    let t = tree(&[("a", "alpha\n")]);
    let sh = |redirect: &str| {
        let mut c = hgrep(t.path(), &[]);
        let script = format!("exec \"$0\" alpha a {redirect}");
        let bin = c.get_program().to_owned();
        let mut s = Command::new("/bin/sh");
        s.arg("-c").arg(script).arg(bin).current_dir(t.path());
        c = s;
        shown(c.output().unwrap())
    };
    let bad = (
        Some(2),
        String::new(),
        "hgrep: Bad file descriptor\n".to_string(),
    );
    assert_eq!(sh("1</dev/null"), bad);
    // `/dev/null` stands in the place of a closed stream.
    assert_eq!(sh(">&-"), (Some(0), String::new(), String::new()));
    #[cfg(target_os = "linux")]
    assert_eq!(sh(">/dev/full").0, Some(2));
    // Nothing is written without a match, so nothing can fail.
    assert_eq!(sh("-q >&-").0, Some(0));
}

#[test]
fn an_interrupt_ends_the_process_by_its_signal() {
    let t = tempfile::tempdir().unwrap();
    let mut c = hgrep(t.path(), &["alpha", "-"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    // SAFETY: the child has not been waited for, so its pid still names it.
    unsafe { libc::kill(c.id() as i32, libc::SIGINT) };
    assert_eq!(c.wait().unwrap().signal(), Some(libc::SIGINT));
}

/// A small deterministic generator; the tests need variety, not quality.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn lines(&mut self, count: usize) -> String {
        const WORDS: [&str; 8] = [
            "foo",
            "bar",
            "",
            "food fight",
            "é foo",
            "xx",
            "Foo",
            "a foo b",
        ];
        (0..count)
            .map(|_| format!("{}{}\n", WORDS[self.below(8)], "-".repeat(self.below(90))))
            .collect()
    }
}

/// What `-n -b foo` prints, computed the slow way.
fn reference(text: &str, needle: &str) -> String {
    let (mut out, mut at) = (String::new(), 0);
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if l.contains(needle) {
            out += &format!("{}:{at}:{l}", i + 1);
        }
        at += l.len();
    }
    out
}

#[test]
fn every_thread_count_prints_what_a_naive_search_finds() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    // Above and below the size at which one file is split between threads.
    for lines in [0, 1, 50, 3_000, 130_000] {
        let text = r.lines(lines);
        let t = tree(&[("f", &text)]);
        let want = reference(&text, "foo");
        for jobs in ["-j1", "-j2", "-j8"] {
            let (_, out, _) = run(t.path(), &[jobs, "-n", "-b", "foo", "f"]);
            assert!(out == want, "{lines} lines with {jobs}");
            let (_, n, _) = run(t.path(), &[jobs, "-c", "--include-zero", "foo", "f"]);
            assert_eq!(n, format!("{}\n", want.lines().count()));
            let (_, ctx, _) = run(t.path(), &[jobs, "-C2", "-n", "foo", "f"]);
            let (_, one, _) = run(t.path(), &["-j1", "-C2", "-n", "foo", "f"]);
            assert!(ctx == one, "context of {lines} lines with {jobs}");
        }
    }
}

#[test]
fn a_nul_deep_in_a_large_file_stops_every_thread_count_at_the_same_place() {
    let mut r = Rng(42);
    let mut text = r.lines(130_000).into_bytes();
    for at in [text.len() / 2, 70_000] {
        text[at] = 0;
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("f"), &text).unwrap();
        for flags in [&["-n"][..], &["-c"], &["-C1"], &["-a", "-c"], &["-v", "-c"]] {
            let with = |j| run(t.path(), &[&[j], flags, &["foo", "f"]].concat());
            let one = with("-j1");
            assert_eq!(one.0, Some(0));
            assert!(one == with("-j8"), "{flags:?} at {at}");
        }
    }
}

#[test]
fn a_parallel_walk_finds_what_a_sorted_one_does() {
    let mut r = Rng(7);
    let t = tempfile::tempdir().unwrap();
    for i in 0..400 {
        let dir = t.path().join(format!("d{}/e{}", i % 7, i % 5));
        fs::create_dir_all(&dir).unwrap();
        let n = r.below(40);
        fs::write(dir.join(format!("f{i}")), r.lines(n)).unwrap();
    }
    let lines = |args: &[&str]| -> BTreeSet<String> {
        let (_, out, _) = run(t.path(), &[args, &["-n", "foo"]].concat());
        out.lines().map(String::from).collect()
    };
    let sorted = lines(&["--sort", "path"]);
    assert!(sorted.len() > 500);
    assert_eq!(sorted, lines(&[]));
    assert_eq!(sorted, lines(&["-j1"]));
    // Files must not interleave.
    let (_, out, _) = run(t.path(), &["-j8", "foo"]);
    let mut seen = BTreeSet::new();
    let mut last = "";
    for path in out.lines().map(|l| l.split(':').next().unwrap()) {
        assert!(path == last || seen.insert(path), "{path} was split");
        last = path;
    }
}

#[test]
fn the_cache_never_changes_results() {
    let t = tree(&[("d/a", "foo\n"), ("d/b", "bar\n"), ("d/c", "baz\n")]);
    let cache = tempfile::tempdir().unwrap();
    let old = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let search = |pattern| {
        // Only an unsorted walk uses the cache.
        let mut c = hgrep(t.path(), &["--cache", pattern, "d"]);
        let (code, out, err) = shown(c.env("HGREP_CACHE_DIR", cache.path()).output().unwrap());
        let mut lines: Vec<&str> = out.split_inclusive('\n').collect();
        lines.sort_unstable();
        (code, lines.concat(), err)
    };
    // Entries are only learned once the change time is in the past.
    std::thread::sleep(Duration::from_millis(2100));
    assert_eq!(search("foo"), ok("d/a:foo\n"));
    assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 1);
    assert_eq!(search("foo"), ok("d/a:foo\n"));
    assert_eq!(search("ba"), ok("d/b:bar\nd/c:baz\n"));
    // Same size and a restored modification time: the change time still gives it away.
    fs::write(t.path().join("d/b"), "foo\n").unwrap();
    let f = fs::File::options().write(true).open(t.path().join("d/b"));
    f.unwrap().set_modified(old).unwrap();
    assert_eq!(search("foo"), ok("d/a:foo\nd/b:foo\n"));
    // A damaged cache is ignored.
    for e in fs::read_dir(cache.path()).unwrap() {
        let p = e.unwrap().path();
        let mut data = fs::read(&p).unwrap();
        *data.last_mut().unwrap() ^= 1;
        fs::write(&p, data).unwrap();
    }
    assert_eq!(search("ba"), ok("d/c:baz\n"));
}

#[test]
fn external_tools_decode_and_a_fifo_is_refused() {
    let t = tree(&[("a", "foo tool\n")]);
    let d = t.path();
    for (tool, ext) in [
        ("bzip2", "bz2"),
        ("xz", "xz"),
        ("lz4", "lz4"),
        ("zstd", "zst"),
    ] {
        let packed = Command::new(tool)
            .arg("-c")
            .stdin(fs::File::open(d.join("a")).unwrap())
            .stderr(Stdio::null())
            .output();
        // The tool may not be installed here; hgrep then has nothing to be tested against.
        let Ok(packed) = packed else { continue };
        let name = format!("x.{ext}");
        fs::write(d.join(&name), packed.stdout).unwrap();
        assert_eq!(run(d, &["-z", "foo", &name]), ok("foo tool\n"), "{tool}");
        let f = fs::File::open(d.join(&name)).unwrap();
        let o = hgrep(d, &["-z", "foo"]).stdin(f).output().unwrap();
        assert_eq!(shown(o), ok("foo tool\n"), "{tool} on stdin");
    }
    let missing = {
        fs::write(d.join("m.bz2"), "BZh9").unwrap();
        let mut c = hgrep(d, &["-z", "foo", "m.bz2"]);
        shown(c.env("PATH", "/nonexistent").output().unwrap())
    };
    let text = "hgrep: m.bz2: the decompression tool is not installed\n";
    assert_eq!(missing, (Some(2), String::new(), text.into()));
    let fifo = std::ffi::CString::new(d.join("fifo.gz").to_str().unwrap()).unwrap();
    // SAFETY: the path is a valid NUL-terminated string.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let text = "hgrep: fifo.gz: not a regular file\n";
    assert_eq!(
        run(d, &["-z", "foo", "fifo.gz"]),
        (Some(2), String::new(), text.into())
    );
}

#[test]
fn an_unreadable_directory_is_reported_and_the_rest_is_searched() {
    use std::os::unix::fs::PermissionsExt;
    let t = tree(&[("no/a", "foo\n"), ("yes/a", "foo\n")]);
    let no = t.path().join("no");
    fs::set_permissions(&no, fs::Permissions::from_mode(0o000)).unwrap();
    let got = run(t.path(), &["foo", "."]);
    // Root can read anything, so the error cannot be provoked there.
    let is_root = fs::read_dir(&no).is_ok();
    fs::set_permissions(&no, fs::Permissions::from_mode(0o700)).unwrap();
    if !is_root {
        let text = "hgrep: ./no: Permission denied\n";
        assert_eq!(got, (Some(2), "./yes/a:foo\n".into(), text.into()));
    }
}

/// Compares random patterns, flags and data with the pinned bgrep when `HEME_BLOOD_BIN` is set.
#[test]
fn random_searches_match_the_original() {
    let Some(dir) = std::env::var_os("HEME_BLOOD_BIN") else {
        return;
    };
    let blood = Path::new(&dir).join("bgrep");
    const PATTERNS: [&str; 16] = [
        "foo", "fo+", "^", "$", "", "o*", r"\bfoo\b", "(f)(o)", "[^o]+", "é|x", "(?i)FOO", r"\w+",
        "a.*b", r"\s", "bar|food", "-{3,}",
    ];
    const FLAGS: [&str; 20] = [
        "-n",
        "-o",
        "-c",
        "-v",
        "-w",
        "-x",
        "-i",
        "-b",
        "-l",
        "-A1",
        "-B2",
        "-m2",
        "-U",
        "-P",
        "--column",
        "--vimgrep",
        "--heading",
        "--null-data",
        "--passthru",
        "-r[$0]",
    ];
    let mut r = Rng(2024);
    let t = tempfile::tempdir().unwrap();
    for _ in 0..150 {
        let n = r.below(30);
        let mut data = r.lines(n).into_bytes();
        if r.below(4) == 0 && !data.is_empty() {
            let at = r.below(data.len());
            data[at] = [0, 0xFF, b'\r'][r.below(3)];
        }
        fs::write(t.path().join("f"), &data).unwrap();
        let mut args = vec![FLAGS[r.below(20)], FLAGS[r.below(20)]];
        args.extend(["-e", PATTERNS[r.below(16)], "f"]);
        let ours = hgrep(t.path(), &args).output().unwrap();
        let mut c = Command::new(&blood);
        c.args(&args).current_dir(t.path()).stdin(Stdio::null());
        let theirs = c
            .env("NO_COLOR", "1")
            .env("HOME", t.path())
            .output()
            .unwrap();
        assert_eq!(
            (ours.status.code(), ours.stdout),
            (theirs.status.code(), theirs.stdout),
            "{args:?} on {:?}",
            String::from_utf8_lossy(&data)
        );
    }
}

/// Runs with raw bytes as arguments and gives the exit code and the message.
fn raw(args: &[&[u8]]) -> (Option<i32>, String) {
    let t = tree(&[("t", "x\n")]);
    let o = hgrep(t.path(), &[])
        .args(args.iter().map(|a| OsStr::from_bytes(a)))
        .output()
        .unwrap();
    (o.status.code(), String::from_utf8(o.stderr).unwrap())
}

/// The byte that breaks a sequence is named, not the byte that starts it. Past the end it counts as zero.
#[test]
fn a_broken_argument_names_the_byte_that_does_not_fit() {
    for (arg, at, byte) in [
        (&b"-mab\xe3\x81"[..], 6, 0x00),
        (b"-m\xe3\x81z", 4, 0x7a),
        (b"-m\xe3\x28\xa1", 3, 0x28),
        (b"-m\xed\xa0\x80", 3, 0xa0),
        (b"-m\xf4\x90\x80\x80", 3, 0x90),
        (b"-m\xf0\x9f\x98", 5, 0x00),
        (b"-m\xc0\x80", 2, 0xc0),
        (b"-m\xff", 2, 0xff),
        (b"--color=\xf0\x9f(\x80", 10, 0x28),
    ] {
        let want = format!("hgrep: argument 1 is not valid UTF-8 (byte {at}: 0x{byte:02x})\n");
        assert_eq!(raw(&[arg, b"x"]), (Some(2), want));
    }
}

/// A path in a message keeps every byte readable, also where U+FFFD would hide the difference.
#[test]
fn a_path_that_is_not_utf8_is_shown_with_its_bytes() {
    let gone = |shown: &str| format!("hgrep: {shown}: No such file or directory\n");
    for (path, shown) in [
        (&b"\xff"[..], "\\xff"),
        (b"a\xffb", "a\\xffb"),
        (b"\xed\xa0\x80", "\\xed\\xa0\\x80"),
        (b"\xe3\x81z", "\\xe3\\x81z"),
        ("\u{fffd}é".as_bytes(), "\u{fffd}é"),
    ] {
        assert_eq!(raw(&[b"-f", path, b"x"]), (Some(2), gone(shown)));
        assert_eq!(raw(&[b"--ignore-file", path, b"x"]), (Some(0), gone(shown)));
    }
}
