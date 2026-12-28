//! Exit codes, signals, and scanning properties. The first part ports the manifest that Blood's
//! own conformance suite uses for bdu.
#![cfg(unix)]
mod common;
use common::{Pty, signal_of};
use std::io::Read;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const LIST: [&str; 3] = ["--paths-only", "--apparent", "."];

fn bin() -> PathBuf {
    env!("CARGO_BIN_EXE_hdu").into()
}

fn hdu(dir: &Path, args: &[&str]) -> Output {
    let mut c = Command::new(bin());
    c.args(args).current_dir(dir).stdin(Stdio::null());
    c.output().unwrap()
}

fn out(dir: &Path, args: &[&str]) -> String {
    let o = hdu(dir, args);
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success() && err.is_empty(), "{args:?}: {err}");
    String::from_utf8(o.stdout).unwrap()
}

/// Enough long names to overflow any pipe.
fn file_tree() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    for d in 0..20 {
        let d = t.path().join(format!("directory-{d}"));
        std::fs::create_dir(&d).unwrap();
        for f in 0..100 {
            std::fs::write(d.join(format!("{f}-{}", "x".repeat(200))), "x").unwrap();
        }
    }
    t
}

/// A command whose SIGPIPE action is the one a shell or a daemon would give it.
fn with_sigpipe(action: libc::sighandler_t) -> Command {
    let mut c = Command::new(bin());
    c.args(LIST).stdin(Stdio::null()).stderr(Stdio::piped());
    // SAFETY: signal is async-signal-safe and only affects the new process.
    unsafe {
        c.pre_exec(move || {
            libc::signal(libc::SIGPIPE, action);
            Ok(())
        });
    }
    c
}

#[test]
fn no_input_missing_paths_and_directories() {
    let t = file_tree();
    assert_eq!(hdu(t.path(), &[]).status.code(), Some(0));
    assert_eq!(hdu(t.path(), &["missing"]).status.code(), Some(1));
    assert_eq!(hdu(t.path(), &["directory-0"]).status.code(), Some(0));
    assert_eq!(hdu(t.path(), &["--help"]).status.code(), Some(0));
    assert_eq!(hdu(t.path(), &["--version"]).status.code(), Some(0));
    assert_eq!(hdu(t.path(), &["--no-such-flag"]).status.code(), Some(2));
}

#[test]
fn a_reader_that_leaves_early() {
    let t = file_tree();
    for (action, code, signal) in [
        (libc::SIG_IGN, Some(1), None),
        (libc::SIG_DFL, None, Some(libc::SIGPIPE)),
    ] {
        let mut c = with_sigpipe(action);
        let mut c = c
            .current_dir(t.path())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdout.take().unwrap().read_exact(&mut [0]).unwrap();
        let o = c.wait_with_output().unwrap();
        assert_eq!((o.status.code(), o.status.signal()), (code, signal));
        let err = String::from_utf8_lossy(&o.stderr);
        let want = if code.is_some() {
            "hdu: stdout: Broken pipe\n"
        } else {
            ""
        };
        assert_eq!(err, want);
    }
}

#[test]
fn an_interrupt_while_writing() {
    let t = file_tree();
    let mut c = with_sigpipe(libc::SIG_DFL);
    let mut c = c
        .current_dir(t.path())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // The pipe is full, so the child is blocked until the signal arrives.
    c.stdout.as_mut().unwrap().read_exact(&mut [0]).unwrap();
    // SAFETY: the child has not been waited for, so the pid is still its own.
    unsafe { libc::kill(c.id() as i32, libc::SIGINT) };
    assert_eq!(c.wait().unwrap().signal(), Some(libc::SIGINT));
}

#[test]
fn an_unwritable_or_full_stdout() {
    let t = file_tree();
    let mut c = with_sigpipe(libc::SIG_DFL);
    // SAFETY: the calls are async-signal-safe and runs only in the new process.
    unsafe {
        c.pre_exec(|| {
            libc::dup2(libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY), 1);
            Ok(())
        });
    }
    let o = c.current_dir(t.path()).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).starts_with("hdu: stdout: "));
    if let Ok(full) = std::fs::File::options().write(true).open("/dev/full") {
        let mut c = with_sigpipe(libc::SIG_DFL);
        let o = c.current_dir(t.path()).stdout(full).output().unwrap();
        assert_eq!(o.status.code(), Some(1));
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(err, "hdu: stdout: No space left on device\n");
    }
}

#[test]
fn an_unreadable_stdin_matters_only_to_an_import() {
    let t = file_tree();
    let run = |bin: &Path, args: &[&str]| {
        let mut c = Command::new(bin);
        c.args(args).current_dir(t.path());
        // SAFETY: the calls are async-signal-safe and runs only in the new process.
        unsafe {
            c.pre_exec(|| {
                libc::dup2(libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY), 0);
                Ok(())
            });
        }
        let o = c.output().unwrap();
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        (o.status.code(), text(o.stdout), text(o.stderr))
    };
    let lost = "hdu: <stdin>: Bad file descriptor\n";
    for args in [&["-f-"][..], &["-f", "-", "-s"], &["-f-", "--json"]] {
        assert_eq!(run(&bin(), args), (Some(1), String::new(), lost.into()));
    }
    let list = run(&bin(), &LIST);
    assert_eq!((list.0, &list.2[..]), (Some(0), ""));
    assert_eq!(list.1, out(t.path(), &LIST));
    if let Some(dir) = std::env::var_os("HEME_BLOOD_BIN") {
        let blood = PathBuf::from(dir).join("bdu");
        for args in [
            &["-f-"][..],
            &["-f-", "--json"],
            &LIST,
            &["-bs"],
            &["-0", "none"],
        ] {
            let (code, text, err) = run(&blood, args);
            let want = (code, text, err.replace("bdu", "hdu"));
            assert_eq!(run(&bin(), args), want, "{args:?}");
        }
    }
}

#[test]
fn a_terminal_gets_the_browser_only_when_nothing_else_was_asked() {
    let t = file_tree();
    let start = |args: &[&str]| {
        let mut c = Command::new(bin());
        c.args(args).current_dir(t.path());
        Pty::spawn(c, 100, 30)
    };
    let mut p = start(&[]);
    p.see("j/k move");
    p.kill(libc::SIGTERM);
    assert_eq!(signal_of(p.exit()), Some(libc::SIGTERM));
    let mut p = start(&["-h", "."]);
    assert_eq!(p.exit().code(), Some(0));
    let raw = String::from_utf8_lossy(&p.raw).into_owned();
    assert!(raw.contains("Largest directories:") && !raw.contains("j/k move"));
    // An input that is already at its end, as with `script </dev/null`.
    let mut p = start(&[]);
    p.send("\x04");
    assert_eq!(p.exit().code(), Some(0));
    assert!(!p.text().contains("j/k move"));
}

#[test]
fn names_that_are_not_utf8_survive() {
    use std::os::unix::ffi::OsStrExt;
    let t = tempfile::tempdir().unwrap();
    let name = std::ffi::OsStr::from_bytes(b"bad\xff");
    // Some filesystems, such as APFS, refuse such names.
    if std::fs::write(t.path().join(name), "1").is_err() {
        return;
    }
    let o = hdu(t.path(), &["-0", "."]);
    assert_eq!(o.stdout, b"./bad\xff\0");
    assert!(out(t.path(), &["--json"]).contains("\"name_raw_hex\":\"626164ff\""));
}

#[test]
fn shared_inodes_are_counted_once() {
    let t = tempfile::tempdir().unwrap();
    let r = t.path();
    for d in ["a", "b"] {
        std::fs::create_dir(r.join(d)).unwrap();
    }
    std::fs::write(r.join("a/x"), vec![0; 700]).unwrap();
    std::fs::hard_link(r.join("a/x"), r.join("b/y")).unwrap();
    // The bytes belong to the directory that holds both names.
    assert_eq!(sorted(&out(r, &["-b"])), ["0\t./a", "0\t./b", "700\t."]);
    assert_eq!(
        sorted(&out(r, &["-bl"])),
        ["1400\t.", "700\t./a", "700\t./b"]
    );
    assert_eq!(
        out(r, &["-bsc", "a/x", "b"]),
        "700\ta/x\n0\tb\n700\ttotal\n"
    );
    let inodes = out(r, &["--inodes", "-s"]);
    assert_eq!(inodes, "4\t.\n");
}

fn sorted(s: &str) -> Vec<&str> {
    let mut v: Vec<&str> = s.lines().collect();
    v.sort_unstable();
    v
}

#[test]
fn symlink_cycles_end() {
    let t = tempfile::tempdir().unwrap();
    let r = t.path();
    std::fs::create_dir_all(r.join("a/b")).unwrap();
    std::fs::write(r.join("a/f"), "12345").unwrap();
    symlink("..", r.join("a/b/up")).unwrap();
    symlink("a", r.join("again")).unwrap();
    symlink("a/f", r.join("file")).unwrap();
    assert_eq!(out(r, &["-bsL"]), "5\t.\n");
    let twice: u64 = out(r, &["-bsLl"])
        .split('\t')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(twice, 15, "the file, its link, and the directory link");
    assert_eq!(
        out(r, &["-bsH", "again"]),
        "7\tagain\n",
        "the inner link stays a link"
    );
}

#[test]
fn every_worker_count_agrees() {
    let t = tempfile::tempdir().unwrap();
    let mut dirs = vec![t.path().to_owned()];
    for i in 0..300usize {
        let d = dirs[i / 3].join(format!("d{i}"));
        std::fs::create_dir(&d).unwrap();
        std::fs::write(d.join("f.rs"), vec![0; i * 7]).unwrap();
        dirs.push(d);
    }
    for args in [&["-b"][..], &["-0a"], &["-ak", "--separate-dirs"], &["-o-"]] {
        let run = |j: &str| {
            let s = out(t.path(), &[args, &[j]].concat());
            // The export states when it was made.
            s.split_once("\"timestamp\"")
                .map_or(s.clone(), |p| p.1[12..].to_owned())
        };
        let one = run("-j1");
        for j in ["-j2", "-j8", "-j64", "-j0"] {
            assert_eq!(run(j), one, "{args:?} {j}");
        }
    }
}

#[test]
fn few_descriptors_are_enough() {
    let t = file_tree();
    let mut deep = t.path().join("deep");
    for i in 0..60 {
        for s in 0..3 {
            std::fs::create_dir_all(deep.join(format!("side{s}"))).unwrap();
        }
        deep.push(format!("n{i}"));
    }
    std::fs::create_dir_all(&deep).unwrap();
    let mut c = Command::new(bin());
    c.args(["--inodes", "-s", "."]).current_dir(t.path());
    // SAFETY: setrlimit only affects the new process.
    unsafe {
        c.pre_exec(|| {
            let lim = libc::rlimit {
                rlim_cur: 17,
                rlim_max: 17,
            };
            libc::setrlimit(libc::RLIMIT_NOFILE, &lim);
            Ok(())
        });
    }
    let o = c.output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stderr), "");
    let want = 1 + 20 * 101 + 1 + 60 * 4;
    assert_eq!(String::from_utf8_lossy(&o.stdout), format!("{want}\t.\n"));
}

#[test]
fn paths_longer_than_the_system_limit() {
    let t = tempfile::tempdir().unwrap();
    // Built one level at a time, because no single path can name the deepest directory.
    let script = "n=$(printf 'd%.0s' $(seq 200)); for i in $(seq 24); do mkdir $n; cd -P $n || exit 1; done; \
                  printf 12345 > leaf";
    let ok = Command::new("bash")
        .args(["-c", script])
        .current_dir(t.path())
        .status();
    assert!(ok.unwrap().success());
    let s = out(t.path(), &["-0", "-a", "--sort=size"]);
    assert_eq!(s.split('\0').filter(|p| p.ends_with("/leaf")).count(), 1);
    assert!(s.split('\0').any(|p| p.len() > 4800));
    // One worker, so that no parent descriptor is shared, must agree.
    assert_eq!(out(t.path(), &["-0", "-a", "-j1"]), s);
}

#[test]
fn unreadable_directories_are_reported_and_kept() {
    // SAFETY: geteuid cannot fail and touches no memory.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let t = tempfile::tempdir().unwrap();
    let locked = t.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::write(t.path().join("f"), "123").unwrap();
    std::fs::set_permissions(&locked, PermissionsExt::from_mode(0o000)).unwrap();
    let o = hdu(t.path(), &["-b", "."]);
    let root = hdu(t.path(), &["--json", "locked"]);
    std::fs::set_permissions(&locked, PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "0\t./locked\n3\t.\n");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(err, "hdu: cannot access './locked': Permission denied\n");
    assert_eq!(root.status.code(), Some(1));
    let json = String::from_utf8_lossy(&root.stdout).into_owned();
    assert!(json.starts_with("{\"root\":\"locked\",\"error\":\"Permission denied\""));
}
