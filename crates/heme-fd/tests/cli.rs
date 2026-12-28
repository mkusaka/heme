//! Behavior that depends on the system: signals, terminals, descriptors, links, permissions and
//! absolute paths.
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Tree {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
}

impl Tree {
    fn new(files: &[&str]) -> Tree {
        let tmp = tempfile::tempdir().unwrap();
        let top = tmp.path().canonicalize().unwrap();
        let t = Tree {
            root: top.join("tree"),
            home: top.join("home"),
            _tmp: tmp,
        };
        std::fs::create_dir(&t.home).unwrap();
        std::fs::create_dir(&t.root).unwrap();
        files.iter().for_each(|f| t.write(f, ""));
        t
    }

    fn write(&self, name: &str, body: &str) {
        let p = self.root.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_hfd"));
        c.args(args)
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.home)
            .stdin(Stdio::null());
        c
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    /// The printed lines in sorted order, after a successful run.
    fn lines(&self, args: &[&str]) -> Vec<String> {
        let o = self.run(args);
        assert!(o.status.success(), "{args:?}: {o:?}");
        sorted(&o.stdout)
    }
}

fn sorted(out: &[u8]) -> Vec<String> {
    let mut v: Vec<_> = String::from_utf8_lossy(out)
        .lines()
        .map(str::to_string)
        .collect();
    v.sort();
    v
}

fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).unwrap()
}

/// A tree wide and deep enough to leave the single-threaded phase.
fn big_tree() -> Tree {
    let t = Tree::new(&[]);
    for a in 0..40 {
        for b in 0..5 {
            for c in 0..4 {
                t.write(&format!("d{a}/e{b}/file{c}.txt"), "");
            }
        }
    }
    t.write(".ignore", "e3\n");
    t.write("d7/.ignore", "!e3\nfile1.txt\n");
    t
}

#[test]
fn every_thread_count_finds_the_same_entries() {
    let t = big_tree();
    for args in [
        &[][..],
        &["-I"],
        &["file2"],
        &["-t", "d"],
        &["-p", "e1/"],
        &["-L"],
    ] {
        let with = |j: &str| t.lines(&[args, &["-j", j]].concat());
        let serial = with("1");
        assert!(serial.len() > 100);
        for j in ["0", "2", "7"] {
            assert_eq!(with(j), serial, "{args:?} -j {j}");
        }
    }
}

#[test]
fn a_result_cap_is_shared_by_all_workers() {
    let t = big_tree();
    for n in ["1", "17", "300"] {
        let lines = t.lines(&["-j", "8", "--max-results", n]);
        assert_eq!(lines.len().to_string(), n);
    }
}

#[test]
fn a_reader_that_leaves_early_ends_the_search_quietly() {
    let t = big_tree();
    for j in ["1", "8"] {
        let mut child = t
            .command(&["-j", j, "-a"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let o = child.wait_with_output().unwrap();
        assert_eq!((o.status.code(), text(&o.stderr)), (Some(0), ""));
    }
}

#[test]
fn an_unwritable_stdout_is_an_error() {
    let t = Tree::new(&["a"]);
    for args in [&[][..], &["--help"]] {
        let mut c = t.command(args);
        c.stdout(Stdio::inherit()).stderr(Stdio::piped());
        // SAFETY: the calls are async-signal-safe.
        unsafe {
            c.pre_exec(|| {
                libc::dup2(libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY), 1);
                Ok(())
            });
        }
        let o = c.output().unwrap();
        assert_eq!(o.status.code(), Some(2));
        assert_eq!(text(&o.stderr), "hfd: <stdout>: Bad file descriptor\n");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn a_full_disk_is_an_error() {
    let t = Tree::new(&["a"]);
    let full = std::fs::File::options()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let o = t.command(&[]).stdout(full).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn an_interrupt_kills_the_process() {
    let t = Tree::new(&["a"]);
    // The child command blocks, so the signal always finds the search still running.
    let child = t
        .command(&["a", "-x", "sh", "-c", "sleep 20"])
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let pid = child.id() as libc::pid_t;
    // SAFETY: the pid is a child that has not been waited for.
    unsafe { libc::kill(pid, libc::SIGINT) };
    let o = child.wait_with_output().unwrap();
    assert_eq!(o.status.signal(), Some(libc::SIGINT));
}

#[test]
fn a_terminal_turns_color_on() {
    let t = Tree::new(&["abc"]);
    let show = |env: Option<(&str, &str)>| {
        let (mut master, mut slave) = (0, 0);
        let null = std::ptr::null_mut();
        // SAFETY: both descriptors are live out-parameters and the rest may be null.
        let ok = unsafe { libc::openpty(&mut master, &mut slave, null, null.cast(), null.cast()) };
        assert_eq!(ok, 0);
        // SAFETY: `openpty` returned both descriptors open and unowned.
        let (master, slave) =
            unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
        let mut c = t.command(&["b"]);
        // This side stays open until all is read: macOS can drop what is unread when the last copy closes.
        c.envs(env).stdout(slave.try_clone().unwrap());
        let mut child = c.spawn().unwrap();
        assert!(child.wait().unwrap().success());
        std::fs::File::from(slave).write_all(b"<END>").unwrap();
        let mut out = vec![];
        let mut buf = [0; 256];
        let mut from = std::fs::File::from(master);
        while let Ok(n @ 1..) = from.read(&mut buf) {
            out.extend_from_slice(&buf[..n]);
            if out.ends_with(b"<END>") {
                break;
            }
        }
        let out = String::from_utf8(out).unwrap();
        out.strip_suffix("<END>").unwrap().to_string()
    };
    assert_eq!(show(None), "a\x1b[1;32mb\x1b[0mc\r\n");
    assert_eq!(show(Some(("TERM", "dumb"))), "abc\r\n");
    assert_eq!(show(Some(("NO_COLOR", "1"))), "abc\r\n");
}

#[test]
fn absolute_paths_keep_the_root_as_written() {
    let t = Tree::new(&["sub/x"]);
    let at = |s: &str| format!("{}{s}", t.root.display());
    assert_eq!(t.lines(&["-a", "x"]), [at("/sub/x")]);
    assert_eq!(t.lines(&["-a", "x", "./sub"]), [at("/sub/x")]);
    assert_eq!(t.lines(&["-a", "x", "sub/../sub"]), [at("/sub/../sub/x")]);
    assert_eq!(t.lines(&["-a", "--relative-path", "x"]), ["sub/x"]);
    assert_eq!(t.lines(&["x", &at("/sub")]), [at("/sub/x")]);
    assert_eq!(t.lines(&["-p", &at("/sub/x")]), ["sub/x"]);
    assert_eq!(t.lines(&["-p", "-g", &at("/*/x")]), ["sub/x"]);
    assert_eq!(t.lines(&["-C", "sub", "-a"]), [at("/sub/x")]);
}

#[test]
fn base_directory_paths_match_blood_in_both_engines() {
    let t = Tree::new(&["sub/x"]);
    let whole = format!("{}/sub/x", t.root.display());
    assert_eq!(t.lines(&["-C", "sub", "-p", &whole]), ["x"]);
    // Upstream's serial engine resolves the subject against the caller's directory instead.
    assert_eq!(t.lines(&["-j1", "-C", "sub", "-p", &whole]), [""; 0]);
}

#[test]
fn hyperlinks_wrap_the_absolute_path() {
    let t = Tree::new(&["a b"]);
    let url = format!("file://{}/a%20b", t.root.display());
    let link = |shown: &str| format!("\x1b]8;;{url}\x1b\\{shown}\x1b]8;;\x1b\\");
    assert_eq!(t.lines(&["--hyperlink=always"]), [link("a b")]);
    assert_eq!(t.lines(&["--hyperlink=always", "", "."]), [link("./a b")]);
    assert_eq!(t.lines(&["--hyperlink"]), ["a b"]);
}

#[test]
fn followed_links_never_loop() {
    let t = Tree::new(&["d/f"]);
    symlink("..", t.root.join("d/up")).unwrap();
    symlink("d", t.root.join("again")).unwrap();
    symlink("gone", t.root.join("broken")).unwrap();
    let want = ["again/", "again/f", "broken", "d/", "d/f"];
    assert_eq!(t.lines(&["-L"]), want);
    assert_eq!(t.lines(&["-L", "-j1"]), want);
    assert_eq!(t.lines(&["-L", "-t", "l"]), ["broken"]);
    let o = t.run(&["-L", "--show-errors"]);
    let err = sorted(&o.stderr);
    assert_eq!(err.len(), 2);
    assert!(err[0].starts_with("hfd: File system loop found: ./"));
}

#[test]
fn links_are_sized_and_run_by_their_target() {
    let t = Tree::new(&[]);
    t.write("run", "#!/bin/sh\n");
    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(t.root.join("run"), mode).unwrap();
    symlink("run", t.root.join("link")).unwrap();
    symlink("gone", t.root.join("broken")).unwrap();
    assert_eq!(t.lines(&["-t", "x"]), ["run"]);
    assert_eq!(t.lines(&["-t", "x", "-t", "l"]), ["link", "run"]);
    // A link counts with its own length, but only when it leads to a file.
    assert_eq!(t.lines(&["-S", "-9b"]), ["link"]);
}

#[test]
fn special_files_are_told_apart() {
    let t = Tree::new(&["file"]);
    let fifo = std::ffi::CString::new(t.root.join("fifo").as_os_str().as_bytes()).unwrap();
    // SAFETY: the path is NUL-terminated.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o644) }, 0);
    let _socket = std::os::unix::net::UnixListener::bind(t.root.join("sock")).unwrap();
    assert_eq!(t.lines(&["-t", "p"]), ["fifo"]);
    assert_eq!(t.lines(&["-t", "s"]), ["sock"]);
    assert_eq!(
        t.lines(&["-t", "s", "-t", "p", "-t", "f"]),
        ["fifo", "file", "sock"]
    );
    assert_eq!(t.lines(&["-t", "c", "null", "/dev"]), ["/dev/null"]);
}

#[test]
fn an_ignore_file_that_is_a_fifo_does_not_block() {
    let t = Tree::new(&["a"]);
    let fifo = std::ffi::CString::new(t.root.join(".ignore").as_os_str().as_bytes()).unwrap();
    // SAFETY: the path is NUL-terminated.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o644) }, 0);
    assert_eq!(t.lines(&[]), ["a"]);
}

#[test]
fn unreadable_directories_are_reported_only_on_request() {
    let t = Tree::new(&["locked/x", "open/y"]);
    let locked = t.root.join("locked");
    let set = |m| std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(m)).unwrap();
    set(0);
    if std::fs::read_dir(&locked).is_ok() {
        // Permission bits do not stop the superuser.
        return set(0o755);
    }
    let quiet = t.run(&[]);
    let loud = t.run(&["--show-errors"]);
    let root = t.run(&["", "locked"]);
    set(0o755);
    assert_eq!(sorted(&quiet.stdout), ["locked/", "open/", "open/y"]);
    assert_eq!((quiet.status.code(), text(&quiet.stderr)), (Some(0), ""));
    assert_eq!(text(&loud.stderr), "hfd: ./locked could not be read\n");
    assert_eq!(root.status.code(), Some(1));
    assert_eq!(text(&root.stderr), "hfd: locked: Permission denied\n");
}

#[test]
fn global_git_ignores_come_from_the_home_directory() {
    let t = Tree::new(&[".git/x", "a.o", "b.p", "c"]);
    let home = |name: &str, body: &str| {
        let p = t.home.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    };
    home(".config/git/ignore", "*.o\n");
    assert_eq!(t.lines(&[]), ["b.p", "c"]);
    home("mine", "*.p\n");
    home(
        ".gitconfig",
        "[core]\n\texcludesFile = \"~/mine\" ; comment\n",
    );
    assert_eq!(t.lines(&[]), ["a.o", "c"]);
    assert_eq!(t.lines(&["--no-ignore-vcs"]), ["a.o", "b.p", "c"]);
}

#[test]
fn depth_is_not_limited_by_path_length_or_descriptors() {
    let t = Tree::new(&[]);
    let depth = 120;
    let name = "x".repeat(40);
    // Built from the inside out, because the whole path is too long to name.
    std::fs::write(t.root.join("leaf"), "").unwrap();
    for i in 0..depth {
        let up = t.root.join(format!("n{i}"));
        std::fs::create_dir(&up).unwrap();
        let from = if i == 0 { "leaf".into() } else { name.clone() };
        std::fs::rename(t.root.join(&from), up.join(&from)).unwrap();
        std::fs::rename(&up, t.root.join(&name)).unwrap();
    }
    for args in [&["-j1"][..], &["-j4"], &["-L"]] {
        for limit in [None, Some(20)] {
            let mut c = t.command(args);
            if let Some(n) = limit {
                // SAFETY: `setrlimit` is async-signal-safe and reads a live struct.
                unsafe {
                    c.pre_exec(move || {
                        let lim = libc::rlimit {
                            rlim_cur: n,
                            rlim_max: n,
                        };
                        libc::setrlimit(libc::RLIMIT_NOFILE, &lim);
                        Ok(())
                    });
                }
            }
            let o = c.output().unwrap();
            assert_eq!(sorted(&o.stdout).len(), depth + 1, "{args:?} {limit:?}");
        }
    }
    // The standard library cannot remove a tree this deep on every system.
    for _ in 0..depth {
        let (top, next) = (t.root.join(&name), t.root.join("next"));
        std::fs::rename(&top, &next).unwrap();
        for e in std::fs::read_dir(&next).unwrap() {
            let e = e.unwrap();
            std::fs::rename(e.path(), t.root.join(e.file_name())).unwrap();
        }
        std::fs::remove_dir(next).unwrap();
    }
}

#[test]
fn names_that_are_not_utf8_are_found_and_passed_on() {
    let t = Tree::new(&["plain"]);
    let raw = OsStr::from_bytes(b"r\xffw");
    if std::fs::write(t.root.join(raw), "").is_err() {
        // APFS refuses such names.
        return;
    }
    assert_eq!(t.run(&["r"]).stdout, b"r\xffw\n");
    assert_eq!(t.run(&["-g", "r*"]).stdout, b"r\xffw\n");
    assert_eq!(t.run(&["r", "-x", "echo", "{}"]).stdout, b"./r\xffw\n");
    let o = t.command(&[]).arg(raw).output().unwrap();
    assert_eq!(o.stdout, b"r\xffw\n");
}

#[test]
fn raw_bytes_are_only_accepted_where_they_make_sense() {
    let t = Tree::new(&["a"]);
    let fail = |args: &[&[u8]]| {
        let o = t
            .command(&[])
            .args(args.iter().map(|a| OsStr::from_bytes(a)))
            .output()
            .unwrap();
        (o.status.code(), String::from_utf8(o.stderr).unwrap())
    };
    let not_text = "hfd: a path, pattern, or ignore file is not UTF-8\n";
    let usage = "hfd: bad command line; try `hfd -h`\n";
    assert_eq!(fail(&[b"\xff."]), (Some(2), not_text.into()));
    assert_eq!(fail(&[b"-g", b"\xff"]), (Some(2), not_text.into()));
    assert_eq!(fail(&[b"-E", b"\xff"]), (Some(2), not_text.into()));
    assert_eq!(fail(&[b"-t", b"\xff"]), (Some(2), usage.into()));
    assert_eq!(fail(&[b"--\xff"]), (Some(2), usage.into()));
    assert_eq!(fail(&[b"\xff"]), (Some(0), String::new()));
    assert_eq!(fail(&[b"-HIe", b"\xff"]), (Some(0), String::new()));
    assert_eq!(
        fail(&[b"a", b"\xff"]),
        (Some(1), "hfd: \u{fffd}: No such file or directory\n".into())
    );
}

#[test]
fn owners_can_be_named() {
    let t = Tree::new(&["a"]);
    // SAFETY: this call only reads the process's own id.
    let uid = unsafe { libc::getuid() };
    // The group comes from the file: on macOS it is the directory's, not the process's.
    let meta = std::fs::metadata(t.root.join("a")).unwrap();
    let group = std::os::unix::fs::MetadataExt::gid(&meta);
    assert_eq!(t.lines(&["-o", &format!("{uid}:{group}")]), ["a"]);
    assert_eq!(t.lines(&["-o", &format!("!{uid}")]), [""; 0]);
    let name = Command::new("id").arg("-un").output().unwrap();
    assert_eq!(t.lines(&["-o", text(&name.stdout).trim()]), ["a"]);
}

fn git(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let o = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .ok()?;
    o.status.success().then_some(o.stdout)
}

#[test]
fn tracked_lists_what_git_ls_files_lists() {
    let t = Tree::new(&[".dot/a", "b", "dir/c", "dir/é", "dir/deep/d", "ignored"]);
    t.write(".gitignore", "ignored\n");
    if git(&t.root, &["init", "-q"]).is_none() {
        return;
    }
    git(&t.root, &["add", "."]).unwrap();
    std::fs::remove_file(t.root.join("b")).unwrap();
    for version in ["2", "4"] {
        git(&t.root, &["update-index", "--index-version", version]).unwrap();
        for dir in [".", "dir"] {
            let list = git(&t.root.join(dir), &["ls-files", "-z"]).unwrap();
            let o = t.run(&["--tracked", "-H", "-0", "--strip-cwd-prefix", "-C", dir]);
            let set = |b: &[u8]| -> BTreeSet<Vec<u8>> {
                b.split(|b| *b == 0).map(<[u8]>::to_vec).collect()
            };
            assert_eq!(set(&o.stdout), set(&list), "v{version} in {dir}");
        }
    }
}
