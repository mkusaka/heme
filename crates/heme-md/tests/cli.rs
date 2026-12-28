//! Behavior that needs a real process: pipes, chunk boundaries, replay and scratch files, plus
//! properties over generated documents. Expected text for single documents lives in
//! `conformance/`.
#![cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn hmd<S: AsRef<OsStr>>(args: &[S]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hmd"));
    c.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c
}

/// Runs `cmd` with `input` written in pieces of `step` bytes.
fn feed(mut cmd: Command, input: &[u8], step: usize) -> Output {
    let mut child = cmd.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    let writer = std::thread::spawn(move || {
        for piece in input.chunks(step) {
            // The child may stop reading early, for example on malformed input.
            if stdin.write_all(piece).is_err() {
                return;
            }
        }
    });
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    out
}

fn ok(args: &[&str], input: &[u8]) -> Vec<u8> {
    let out = feed(hmd(args), input, 1 << 20);
    assert!(out.status.success(), "{out:?}");
    out.stdout
}

fn on_file(args: &[&str], path: &Path) -> Output {
    hmd(args).arg(path).stdin(Stdio::null()).output().unwrap()
}

/// xorshift64, enough to vary documents reproducibly.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn document(&mut self, parts: usize) -> String {
        const PARTS: [&str; 52] = [
            "a",
            "word ",
            "é",
            "漢字",
            "👩‍👩‍👧",
            " ",
            "  ",
            "    ",
            "\t",
            "\n",
            "\n",
            "\n\n",
            "\r\n",
            "\r",
            "\\",
            "*",
            "**",
            "_",
            "~~",
            "`",
            "```\n",
            "[",
            "]",
            "(",
            ")",
            "](/u)",
            "![",
            "<",
            ">",
            "\n> ",
            "\n- ",
            "\n1. ",
            "\n# ",
            "\n---\n",
            "|",
            "\n|-|\n",
            "&amp;",
            "&#27;",
            "\"",
            "'",
            "<script>",
            "</script>",
            "<b x='y'>",
            "\n<div>\n",
            "<!--",
            "[a]: javascript:x\n",
            "[a](javascript:x)",
            "\x1b[31m",
            "\x1b]0;t\x07",
            "\u{9b}2J",
            "\u{202e}",
            "\0",
        ];
        (0..parts).map(|_| PARTS[self.below(PARTS.len())]).collect()
    }
}

#[test]
fn a_closed_output_pipe_is_quiet_success() {
    let mut child = hmd(&["--html"]).spawn().unwrap();
    drop(child.stdout.take());
    let mut stdin = child.stdin.take().unwrap();
    // More than a pipe buffer: the writes fail once the child has gone.
    for _ in 0..200 {
        if stdin.write_all(&b"para\n\n".repeat(1000)).is_err() {
            break;
        }
    }
    drop(stdin);
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    assert_eq!((child.wait().unwrap().code(), err.as_str()), (Some(0), ""));
}

#[test]
fn finished_blocks_are_written_before_the_input_ends() {
    let mut child = hmd(&["--html"]).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    stdin.write_all(b"# One\n\ntwo\n\nthree").unwrap();
    let want = b"<h1 id=\"one\">One</h1>\n<p>two</p>\n";
    let mut got = vec![0; want.len()];
    stdout.read_exact(&mut got).unwrap();
    assert_eq!(got, want);
    drop(stdin);
    let mut rest = String::new();
    stdout.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "<p>three</p>\n");
    assert!(child.wait().unwrap().success());
}

#[test]
fn output_does_not_depend_on_read_boundaries() {
    let mut rng = Rng(7);
    for round in 0..24 {
        let doc = rng.document(60) + "\n\n[late]: /x\n";
        for args in [
            &["--html"][..],
            &["--gfm", "--unsafe-html"],
            &["--width", "20"],
        ] {
            let whole = ok(args, doc.as_bytes());
            let split = feed(hmd(args), doc.as_bytes(), 1 + round % 5);
            assert_eq!(split.stdout, whole, "{args:?} {doc:?}");
        }
    }
}

/// A document over 64 KiB whose first paragraph needs a definition from its last line, with
/// scalars and CRLF pairs that straddle read boundaries.
fn forward_reference() -> (String, String) {
    let n = 12_000;
    let doc = format!("[top]\r\n\r\n{}[top]: /é\r\n", "あいう é\r\n\r\n".repeat(n));
    let html = format!(
        "<p><a href=\"/%C3%A9\">top</a></p>\n{}",
        "<p>あいう é</p>\n".repeat(n)
    );
    (doc, html)
}

#[test]
fn large_input_is_replayed_for_a_definition_at_its_end() {
    let (doc, html) = forward_reference();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    fs::write(&path, &doc).unwrap();
    let from_file = on_file(&["--commonmark"], &path);
    assert!(from_file.status.success());
    assert!(from_file.stdout == html.as_bytes());

    let scratch = dir.path().join("tmp");
    fs::create_dir(&scratch).unwrap();
    let mut cmd = hmd(&["--commonmark"]);
    cmd.env("TMPDIR", &scratch);
    let from_pipe = feed(cmd, doc.as_bytes(), 4093);
    assert!(from_pipe.status.success());
    assert!(from_pipe.stdout == html.as_bytes());
    assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
}

#[test]
fn a_pipe_that_needs_a_scratch_file_reports_when_it_has_none() {
    let (doc, _) = forward_reference();
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    let mut cmd = hmd(&["--commonmark"]);
    cmd.env("TMPDIR", &missing);
    let out = feed(cmd, doc.as_bytes(), 1 << 16);
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(
        err.starts_with(&format!("hmd: {}/.hmd.heme-tmp-", missing.display())),
        "{err}"
    );
    assert!(err.ends_with(": No such file or directory\n"), "{err}");
}

#[test]
fn malformed_input_keeps_the_output_of_earlier_reads() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.md");
    let mut doc = b"x\n\n".repeat(30_000);
    doc.extend_from_slice(b"\xff\n");
    fs::write(&path, &doc).unwrap();
    let out = on_file(&["--html"], &path);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(out.stderr, b"hmd: the input is not UTF-8\n");
    // One 64 KiB read was accepted; its last line may still be open.
    assert_eq!(out.stdout, b"<p>x</p>\n".repeat(65_536 / 3));
}

#[test]
fn an_unreadable_file_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("secret.md");
    fs::write(&path, "x").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    // Root ignores permission bits.
    if fs::read(&path).is_ok() {
        return;
    }
    let out = on_file(&[], &path);
    assert_eq!(out.status.code(), Some(2));
    let want = format!("hmd: {}: Permission denied\n", path.display());
    assert_eq!(String::from_utf8(out.stderr).unwrap(), want);
}

#[test]
fn pathological_nesting_stays_linear_and_off_the_call_stack() {
    let n = 50_000;
    for doc in [
        ">".repeat(n) + "a",
        "- ".repeat(n) + "a",
        "[".repeat(n) + "a" + &"]".repeat(n) + "(/x)",
        "*a **b ".repeat(n) + "c" + &"** *".repeat(n),
        "![".repeat(n) + "a" + &"](/x)".repeat(n),
        "[a](".repeat(n),
        "<!--".repeat(n),
        "`a``b".repeat(n),
        "www.a_".repeat(n),
        "- ".repeat(n) + "\n" + &"x\n".repeat(100),
    ] {
        for args in [&["--gfm", "--unsafe-html"][..], &["--ansi"]] {
            assert!(!ok(args, doc.as_bytes()).is_empty());
        }
    }
}

/// Every `<` in escaped output must start a tag the renderer itself writes.
fn assert_only_own_tags(html: &str, doc: &str) {
    const TAGS: [&str; 26] = [
        "a",
        "blockquote",
        "br",
        "code",
        "del",
        "em",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "hr",
        "img",
        "input",
        "li",
        "ol",
        "p",
        "pre",
        "strong",
        "table",
        "tbody",
        "td",
        "th",
        "thead",
        "tr",
    ];
    for part in html.split('<').skip(1) {
        let name = part.trim_start_matches('/');
        let end = name
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(name.len());
        assert!(
            TAGS.contains(&&name[..end]) || &name[..end] == "ul",
            "{part:?} in {doc:?}"
        );
        let tag = part.split('>').next().unwrap();
        assert!(!tag.contains("=\"javascript:"), "{tag:?} in {doc:?}");
    }
}

#[test]
fn html_never_passes_markup_or_script_urls_through() {
    let mut rng = Rng(11);
    for _ in 0..60 {
        let doc = rng.document(80);
        for flavor in ["--html", "--commonmark", "--gfm"] {
            let html = String::from_utf8(ok(&[flavor], doc.as_bytes())).unwrap();
            assert_only_own_tags(&html, &doc);
        }
    }
}

#[test]
fn ansi_output_carries_only_its_own_escapes() {
    let mut rng = Rng(13);
    for _ in 0..60 {
        let doc = rng.document(80);
        let text = String::from_utf8(ok(&["--width", "30"], doc.as_bytes())).unwrap();
        let mut rest = text.as_str();
        while let Some(k) = rest.find('\x1b') {
            let seq = &rest[k + 1..];
            let end = seq.find('m').expect("an SGR sequence");
            let body = seq[..end].strip_prefix('[').expect("an SGR sequence");
            // The document tries SGR 31; the renderer never uses it.
            assert!(
                [
                    "0", "1", "2", "3", "4", "9", "22", "23", "24", "29", "36", "39"
                ]
                .contains(&body),
                "{body:?} in {doc:?}"
            );
            rest = &seq[end + 1..];
        }
        let forbidden =
            |c: char| (c.is_control() && !matches!(c, '\n' | '\t' | '\x1b')) || c == '\u{202e}';
        assert!(!text.contains(forbidden), "{text:?} from {doc:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_output_device_is_an_error() {
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let mut cmd = hmd(&["--html"]);
    cmd.stdout(full);
    let out = feed(cmd, b"x\n", 16);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(out.stderr, b"hmd: <stdout>: No space left on device\n");
}

/// Runs `hmd` with standard descriptor `fd` open in the wrong direction only, and returns its exit code, output and errors.
fn with_unusable(fd: i32, args: &[&str]) -> (Option<i32>, String, String) {
    let mut c = hmd(args);
    c.stdin(Stdio::null());
    // SAFETY: the calls are async-signal-safe and only touches the forked child.
    unsafe {
        c.pre_exec(move || {
            let how = if fd == 0 {
                libc::O_WRONLY
            } else {
                libc::O_RDONLY
            };
            libc::dup2(libc::open(c"/dev/null".as_ptr(), how), fd);
            Ok(())
        });
    }
    let out = c.output().unwrap();
    let text = |b| String::from_utf8(b).unwrap();
    (out.status.code(), text(out.stdout), text(out.stderr))
}

/// Expected results were checked against the pinned Blood binary.
#[test]
fn unusable_descriptors_are_errors_only_when_used() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.md");
    fs::write(&file, "a\n").unwrap();
    let file = file.to_str().unwrap();
    let bad = |name: &str| {
        let error = format!("hmd: {name}: Bad file descriptor\n");
        (Some(2), String::new(), error)
    };
    for args in [&[file][..], &["--html", file], &["-V"], &["--help"]] {
        assert_eq!(with_unusable(1, args), bad("<stdout>"), "{args:?}");
    }
    let quiet = (Some(0), String::new(), String::new());
    assert_eq!(with_unusable(1, &["/dev/null"]), quiet);

    assert_eq!(with_unusable(0, &[]), bad("<stdin>"));
    assert_eq!(with_unusable(0, &["-"]), bad("<stdin>"));
    // Linux opens `/dev/null` anew under this name, macOS asks for the rights of the descriptor.
    let closed = |name: &str| {
        if cfg!(target_os = "linux") {
            return quiet.clone();
        }
        let error = format!("hmd: {name}: Permission denied\n");
        (Some(2), String::new(), error)
    };
    assert_eq!(with_unusable(0, &["/dev/stdin"]), closed("/dev/stdin"));
    assert_eq!(with_unusable(0, &["/dev/fd/0"]), closed("/dev/fd/0"));
    let html = (Some(0), "<p>a</p>\n".into(), String::new());
    assert_eq!(with_unusable(0, &["--commonmark", file]), html);
}
