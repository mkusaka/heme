//! Behavior that needs a terminal, a pager, signals, special descriptors or a git repository.
//! Expected results were checked against the pinned Blood binary.
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn hbat(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hbat"));
    c.current_dir(dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", dir)
        .env("TERM", "xterm")
        .stdin(Stdio::null());
    c
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn run(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = hbat(dir).args(args).output().unwrap();
    (status.code().unwrap(), text(&stdout), text(&stderr))
}

/// Fail instead of hanging when the program does not notice that its pager is gone.
fn wait(child: &mut std::process::Child) -> std::process::ExitStatus {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        if let Some(s) = child.try_wait().unwrap() {
            return s;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    panic!("hbat did not exit");
}

fn script(dir: &Path, name: &str, body: &str) -> String {
    let p = dir.join(name);
    fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    p.to_str().unwrap().into()
}

struct Tty {
    master: File,
    slave: OwnedFd,
}

impl Tty {
    fn new(cols: u16) -> Self {
        use rustix::pty::*;
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();
        let name = ptsname(&master, Vec::new()).unwrap();
        let slave: OwnedFd = File::options()
            .read(true)
            .write(true)
            .open(name.to_str().unwrap())
            .unwrap()
            .into();
        let size = rustix::termios::Winsize {
            ws_row: 24,
            ws_col: cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        rustix::termios::tcsetwinsize(&slave, size).unwrap();
        Tty {
            master: master.into(),
            slave,
        }
    }

    fn end(&self) -> Stdio {
        self.slave.try_clone().unwrap().into()
    }

    /// Run with standard output on the terminal and return what it shows.
    fn output(mut self, c: &mut Command) -> (i32, String) {
        let mut child = c.stdout(self.end()).stderr(self.end()).spawn().unwrap();
        // The terminal buffers little, so read while the program runs.
        let mut master = self.master.try_clone().unwrap();
        let reader = std::thread::spawn(move || {
            let (mut all, mut buf) = (Vec::new(), [0; 4096]);
            while !all.ends_with(b"<end>") {
                let n = master.read(&mut buf).unwrap();
                all.extend_from_slice(&buf[..n]);
            }
            all.truncate(all.len() - 5);
            all
        });
        let status = wait(&mut child);
        // A marker written to the terminal ends the output without closing it early.
        File::from(self.slave.try_clone().unwrap())
            .write_all(b"<end>")
            .unwrap();
        let out = reader.join().unwrap();
        self.master.flush().unwrap();
        (status.code().unwrap_or(-1), text(&out))
    }
}

#[test]
fn terminal_gets_decorations_color_and_wrapping() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "0123456789abcdefghij\n").unwrap();
    let (code, out) =
        Tty::new(20).output(hbat(d.path()).args(["--paging=never", "--color=never", "a.txt"]));
    let want = "─────┬──────────────\r\n     │ File: a.txt\r\n─────┼──────────────\r\n   1 │ \
                0123456789abc\r\n     │ defghij\r\n─────┴──────────────\r\n";
    assert_eq!((code, out.as_str()), (0, want));
    fs::write(d.path().join("a.rs"), "fn\n").unwrap();
    let (_, out) = Tty::new(20).output(hbat(d.path()).args(["-pp", "a.rs"]));
    assert_eq!(out, "\x1b[0;38;2;249;38;114mfn\x1b[0m\r\n");
}

#[test]
fn plain_output_on_a_terminal_is_not_wrapped() {
    let d = tempfile::tempdir().unwrap();
    let long = "x".repeat(50);
    fs::write(d.path().join("a.txt"), format!("{long}\n")).unwrap();
    let (_, out) = Tty::new(20).output(hbat(d.path()).args(["-pp", "a.txt"]));
    assert_eq!(out, format!("{long}\r\n"));
    let args = ["-pp", "--wrap=character", "--color=never", "a.txt"];
    let (_, out) = Tty::new(20).output(hbat(d.path()).args(args));
    assert_eq!(out.lines().map(str::len).collect::<Vec<_>>(), [20, 20, 10]);
}

#[test]
fn terminal_output_is_paged_unless_the_input_is_a_terminal() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "x\n").unwrap();
    let args = ["--color=never", "--style=plain", "a.txt"];
    let paged = Tty::new(40).output(hbat(d.path()).args(args).env("PAGER", "sed s/^/P/"));
    assert_eq!(paged, (0, "Px\r\n".into()));

    let input = Tty::new(40);
    let mut c = hbat(d.path());
    c.args(["--color=never", "--style=plain"])
        .env("PAGER", "sed s/^/P/")
        .stdin(input.end());
    (&input.master).write_all(b"typed\n\x04").unwrap();
    assert_eq!(Tty::new(40).output(&mut c), (0, "typed\r\n".into()));
}

#[test]
fn quitting_the_pager_ends_an_idle_read() {
    let d = tempfile::tempdir().unwrap();
    let (r, mut w) = std::io::pipe().unwrap();
    let mut child = hbat(d.path())
        .args(["--paging=always", "--pager=head -n1"])
        .stdin(r)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // The pipe stays open and idle after the first line.
    w.write_all(b"first\n").unwrap();
    assert!(wait(&mut child).success());
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    assert_eq!(out, "first\n");
}

#[test]
fn quitting_the_pager_ends_the_wait_for_a_fifo_writer() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "x\n").unwrap();
    let fifo = d.path().join("fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let mut child = hbat(d.path())
        .args(["--paging=always", "--pager=head -n1", "a.txt", "fifo"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    assert!(wait(&mut child).success());

    let child = hbat(d.path())
        .args(["--paging=always", "--pager=cat", "a.txt", "fifo"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut w = File::options().write(true).open(&fifo).unwrap();
    w.write_all(b"late\n").unwrap();
    std::thread::sleep(Duration::from_millis(120));
    w.write_all(b"later\n").unwrap();
    drop(w);
    let out = child.wait_with_output().unwrap();
    assert_eq!(text(&out.stdout), "x\nlate\nlater\n");
}

#[test]
fn pager_exit_status_is_reported() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "x\n").unwrap();
    for (body, code) in [
        ("cat; exit 3", 1),
        ("kill -PIPE $$", 0),
        ("kill -TERM $$", 1),
        ("cat", 0),
    ] {
        let pager = script(d.path(), "pager", body);
        let mut c = hbat(d.path());
        c.args(["--paging=always", "--pager", &pager, "a.txt"]);
        assert_eq!(c.output().unwrap().status.code(), Some(code), "{body}");
        // An inherited SIG_IGN for SIGCHLD must not lose the status.
        // SAFETY: `signal` is async-signal-safe and only touches the forked child.
        unsafe {
            c.pre_exec(|| {
                libc::signal(libc::SIGCHLD, libc::SIG_IGN);
                Ok(())
            });
        }
        assert_eq!(c.output().unwrap().status.code(), Some(code), "{body}");
    }
}

#[test]
fn interrupt_is_left_to_the_pager_but_ends_an_idle_read() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "x\n").unwrap();
    let ready = d.path().join("ready");
    let pager = script(
        d.path(),
        "pager",
        &format!(
            "trap 'echo INT; exit 0' INT\ncat\n: > {}\nwhile :; do sleep 0.05; done",
            ready.display()
        ),
    );
    let mut child = hbat(d.path())
        .args(["--paging=always", "--pager", &pager, "a.txt"])
        .stdout(Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap();
    let interrupt = |group: u32| {
        let target = format!("-{group}");
        let mut kill = Command::new("/bin/kill");
        assert!(
            kill.args(["-INT", "--", &target])
                .status()
                .unwrap()
                .success()
        );
    };
    let start = Instant::now();
    while !ready.exists() {
        assert!(start.elapsed() < Duration::from_secs(20), "pager not ready");
        std::thread::sleep(Duration::from_millis(10));
    }
    interrupt(child.id());
    assert_eq!(wait(&mut child).code(), Some(0));
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    assert_eq!(out, "x\nINT\n");

    let (r, _w) = std::io::pipe().unwrap();
    let mut c = hbat(d.path());
    c.arg("--paging=always").stdin(r).stdout(Stdio::null());
    // SAFETY: `signal` is async-signal-safe and only touches the forked child. The test runner
    // may have been started with SIGINT ignored.
    unsafe {
        c.process_group(0).pre_exec(|| {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            Ok(())
        });
    }
    let mut child = c.spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    interrupt(child.id());
    assert_eq!(wait(&mut child).signal(), Some(libc::SIGINT));
}

#[test]
fn closed_reader_ends_the_run_quietly() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.rs"), "fn f() { \"x\"; }\n".repeat(200_000)).unwrap();
    for args in [
        &["a.rs", "missing"][..],
        &["--color=always", "a.rs", "missing"],
    ] {
        let mut child = hbat(d.path())
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdout
            .take()
            .unwrap()
            .read_exact(&mut [0; 10])
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(
            (out.status.code(), text(&out.stderr)),
            (Some(0), String::new())
        );
    }
}

fn with_unusable(dir: &Path, fd: i32, args: &[&str]) -> (i32, String, String) {
    let mut c = hbat(dir);
    c.args(args);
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
    (
        out.status.code().unwrap(),
        text(&out.stdout),
        text(&out.stderr),
    )
}

#[test]
fn unusable_descriptors_are_errors() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a"), "x\n").unwrap();
    let bad = |name: &str| format!("[hbat error]: {name}: Bad file descriptor\n");
    assert_eq!(
        with_unusable(d.path(), 0, &["-", "a"]),
        (1, "x\n".into(), bad("<stdin>"))
    );
    assert_eq!(
        with_unusable(d.path(), 0, &["/dev/fd/0"]),
        if cfg!(target_os = "linux") {
            // The name leads to `/dev/null`, which is opened anew.
            (0, String::new(), String::new())
        } else {
            let said = "[hbat error]: '/dev/fd/0': Permission denied\n";
            (1, String::new(), said.into())
        }
    );
    assert_eq!(
        with_unusable(d.path(), 1, &["--version"]),
        (1, String::new(), bad("<stdout>"))
    );
    assert_eq!(
        with_unusable(d.path(), 1, &["a", "a"]),
        (
            1,
            String::new(),
            "[hbat error]: 'a': cannot write the output\n".into()
        )
    );
    let read_only = File::open(d.path().join("a")).unwrap();
    let out = hbat(d.path()).arg("-V").stdout(read_only).output().unwrap();
    assert_eq!(
        (out.status.code(), text(&out.stderr)),
        (Some(1), bad("<stdout>"))
    );
}

#[test]
fn unreadable_files_do_not_stop_the_run() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a"), "x\n").unwrap();
    std::os::unix::fs::symlink("loop", d.path().join("loop")).unwrap();
    let (code, out, err) = run(d.path(), &["a/b", "loop", "a"]);
    assert_eq!((code, out.as_str()), (1, "x\n"));
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines[0], "[hbat error]: 'a/b': Not a directory");
    assert!(lines[1].starts_with("[hbat error]: 'loop': Too many levels of symbolic links"));
}

struct Repo(tempfile::TempDir);

impl Repo {
    fn git(&self, args: &[&str]) {
        let ok = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(self.0.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(ok.status.success(), "{}", text(&ok.stderr));
    }

    /// Lines 1 to 30, then: line 5 changed, 10 to 12 removed, and one line added at the end.
    fn new(name: &str) -> Self {
        let r = Repo(tempfile::tempdir().unwrap());
        let mut lines: Vec<String> = (1..=30).map(|i| format!("l{i}\n")).collect();
        let path = r.0.path().join(name);
        r.git(&["init", "-q"]);
        fs::write(&path, lines.concat()).unwrap();
        r.git(&["add", "-A"]);
        r.git(&["commit", "-qm", "x"]);
        lines[4] = "changed\n".into();
        lines.drain(9..12);
        lines.push("added\n".into());
        fs::write(&path, lines.concat()).unwrap();
        r
    }
}

#[test]
fn changes_are_marked_in_the_gutter() {
    let r = Repo::new("a.txt");
    let args = ["--decorations=always", "--style=numbers,changes", "a.txt"];
    let (code, out, _) = run(r.0.path(), &args);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!((code, lines.len()), (0, 28));
    assert_eq!(lines[3..5], ["   4   l4", "   5 ~ changed"]);
    assert_eq!(lines[8..10], ["   9 _ l9", "  10   l13"]);
    assert_eq!(lines[27], "  28 + added");
}

#[test]
fn diff_prints_only_changes_with_context() {
    let r = Repo::new("a.txt");
    let args = ["-d", "--diff-context=1", "--style=numbers,changes,snip"];
    let args = [
        &args[..],
        &["--decorations=always", "--terminal-width=20", "a.txt"],
    ]
    .concat();
    let (_, out, _) = run(r.0.path(), &args);
    let snip = " ...  ─ ─ ─ 8< ─ ─ ─";
    let want = format!(
        "   4   l4\n   5 ~ changed\n   6   l6\n{snip}\n   8   l8\n   9 _ l9\n  10   l13\n{snip}\n  \
         27   l30\n  28 + added\n"
    );
    assert_eq!(out, want);
    // An unchanged file prints nothing at all.
    r.git(&["add", "-A"]);
    assert_eq!(
        run(r.0.path(), &["-d", "a.txt"]),
        (0, String::new(), String::new())
    );
}

#[test]
fn git_treats_the_file_name_literally() {
    let r = Repo::new("w*.txt");
    fs::write(r.0.path().join("wx.txt"), "other\n").unwrap();
    let out = hbat(r.0.path())
        .args(["-d", "--diff-context=0", "w*.txt"])
        .env("GIT_GLOB_PATHSPECS", "1")
        .output()
        .unwrap();
    assert_eq!(text(&out.stdout), "changed\nl9\nadded\n");
}

#[test]
fn completion_scripts_use_the_program_name() {
    let d = tempfile::tempdir().unwrap();
    for shell in ["bash", "zsh", "fish"] {
        // Like the original, the hidden option reports its text as an error.
        let (code, out, err) = run(d.path(), &["--completions", shell]);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains(&format!("{shell} completion for hbat")));
        assert!(!err.contains("bbat"));
    }
}

/// xorshift: enough to vary inputs, and reproducible.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

const LANGUAGES: [&str; 23] = [
    "rust",
    "blood",
    "ts",
    "js",
    "python",
    "go",
    "c",
    "cpp",
    "json",
    "yaml",
    "toml",
    "md",
    "sh",
    "sql",
    "html",
    "xml",
    "css",
    "dockerfile",
    "diff",
    "make",
    "zig",
    "java",
    "ini",
];

const PIECES: [&str; 48] = [
    "\"", "'", "`", "\"\"\"", "/*", "*/", "//", "#", "<!--", "-->", "<", ">", "</a>", "{", "}",
    "(", ")", "${", "$(", "\\", "r#\"", "\"#", "<<EOF", "EOF", "```", "~~~js", "key: |", "$$",
    "[a](b)", "**", "fn ", "let ", "define X", "endef", "class ", "MAX_LEN", "Foo(", "0x1F",
    "1.5e3", " ", "  ", "\t", "\n", "\n", "\n\n", "é", "日本", "= ",
];

fn random_source(rng: &mut Rng, pieces: usize) -> String {
    (0..pieces)
        .map(|_| PIECES[rng.below(PIECES.len())])
        .collect()
}

fn colored(dir: &Path, args: &[&str], input: &str) -> Vec<u8> {
    fs::write(dir.join("in"), input).unwrap();
    let out = hbat(dir)
        .args(["--color=always", "--file-name=x", "in"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    out.stdout
}

fn without_colors(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = b;
    while let Some(at) = rest.windows(2).position(|w| w == b"\x1b[") {
        out.extend_from_slice(&rest[..at]);
        let end = rest[at..].iter().position(|c| *c == b'm').unwrap();
        rest = &rest[at + end + 1..];
    }
    out.extend_from_slice(rest);
    out
}

#[test]
fn highlighting_only_adds_colors() {
    let (d, mut rng) = (tempfile::tempdir().unwrap(), Rng(0x9E37_79B9_7F4A_7C15));
    for lang in LANGUAGES {
        for _ in 0..3 {
            let src = random_source(&mut rng, 300);
            let out = colored(d.path(), &["-p", "-l", lang], &src);
            // As in the original, an escape may color only the first byte of a scalar.
            assert_eq!(without_colors(&out), src.as_bytes(), "{lang}");
        }
    }
}

/// A line range turns the combined scan-and-print loops off, so both paths must agree.
#[test]
fn combined_loops_match_the_general_path() {
    let (d, mut rng) = (tempfile::tempdir().unwrap(), Rng(42));
    for lang in LANGUAGES {
        let src = random_source(&mut rng, 4000);
        for style in ["-p", "-n"] {
            let combined = colored(d.path(), &[style, "-l", lang], &src);
            let general = colored(d.path(), &[style, "-l", lang, "-r1:"], &src);
            assert!(combined == general, "{lang} {style}");
        }
    }
}
