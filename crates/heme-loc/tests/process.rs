//! Behavior that depends on links, permissions, special files and descriptors.
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn hloc(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hloc"));
    c.args(args)
        .current_dir(dir)
        .env("HOME", dir.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .stdin(Stdio::null());
    c
}

fn text(o: &Output) -> (Option<i32>, String, String) {
    let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (o.status.code(), s(&o.stdout), s(&o.stderr))
}

fn paths(o: &Output) -> Vec<String> {
    let out = text(o).1;
    let parts = out.split("\"path\":\"").skip(1);
    parts.map(|p| p.split('"').next().unwrap().into()).collect()
}

const FILES: [&str; 3] = ["--files", "--json", "--sort=name"];

#[test]
fn links_are_followed_only_on_the_command_line() {
    let d = tempfile::tempdir().unwrap();
    let real = d.path().join("real");
    std::fs::create_dir(&real).unwrap();
    std::fs::write(real.join("a.rs"), "x\n").unwrap();
    symlink("a.rs", real.join("b.rs")).unwrap();
    symlink(".", real.join("loop")).unwrap();
    symlink("real", d.path().join("dir")).unwrap();
    symlink("real/a.rs", d.path().join("file.rs")).unwrap();
    let run = |arg: &str| {
        paths(
            &hloc(d.path(), &[&FILES[..], &[arg]].concat())
                .output()
                .unwrap(),
        )
    };
    assert_eq!(run("real"), ["a.rs"]);
    assert_eq!(run("dir"), ["a.rs"]);
    assert_eq!(run("file.rs"), ["file.rs"]);
}

#[test]
fn unreadable_entries_are_reported_and_the_rest_is_counted() {
    let d = tempfile::tempdir().unwrap();
    for name in ["ok.rs", "no.rs", "z/a.rs"] {
        let p = d.path().join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "x\n").unwrap();
    }
    let mode = |name: &str, mode| {
        let p = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(d.path().join(name), p).unwrap();
    };
    mode("no.rs", 0);
    mode("z", 0);
    // Root ignores permissions.
    let as_root = std::fs::read(d.path().join("no.rs")).is_ok();
    let o = hloc(d.path(), &FILES).output().unwrap();
    mode("z", 0o755);
    if as_root {
        return;
    }
    let want = "hloc: ./no.rs: Permission denied\nhloc: ./z: Permission denied\n";
    assert_eq!((text(&o).0, text(&o).2), (Some(2), want.into()));
    assert_eq!(paths(&o), ["ok.rs"]);
}

#[test]
fn a_fifo_never_blocks() {
    let d = tempfile::tempdir().unwrap();
    for name in ["f.rs", ".gitignore"] {
        let made = Command::new("mkfifo").arg(d.path().join(name)).status();
        assert!(made.unwrap().success());
    }
    for args in [&FILES[..], &["f.rs"]] {
        let o = hloc(d.path(), args).output().unwrap();
        assert_eq!(text(&o).0, Some(0), "{o:?}");
    }
}

#[test]
fn stdout_errors() {
    let d = tempfile::tempdir().unwrap();
    let mut c = hloc(d.path(), &[]);
    // SAFETY: the calls are async-signal-safe and touches only the child.
    unsafe {
        c.pre_exec(|| {
            libc::dup2(libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY), 1);
            Ok(())
        });
    }
    let want = "hloc: stdout: Bad file descriptor\n";
    assert_eq!(text(&c.output().unwrap()).2, want);
    let (r, w) = std::io::pipe().unwrap();
    drop(r);
    let code = hloc(d.path(), &[]).stdout(w).status().unwrap().code();
    assert_eq!(code, Some(0), "a reader that leaves is not an error");
}

#[test]
fn every_thread_count_gives_the_same_report() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..300 {
        let p = d.path().join(format!("d{}/e{}/f{i}.rs", i % 7, i % 13));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "// c\nx\n\n".repeat(i % 5)).unwrap();
    }
    let run = |j: &str| {
        let args = [&FILES[..], &[j]].concat();
        text(&hloc(d.path(), &args).output().unwrap())
    };
    let one = run("-j1");
    assert!(one.1.starts_with("{\"total\":{\"files\":300,"));
    for j in ["-j0", "-j3", "-j64"] {
        assert_eq!(run(j), one);
    }
}

/// A test of Blood, which needs an environment of its own.
#[test]
fn execute_honors_userprofile_global_gitignore_via_walk_resolve_global_ignore_env_when_home_is_unset()
 {
    let d = tempfile::tempdir().unwrap();
    for (name, text) in [
        ("profile/.config/git/ignore", "*.skip.rs\n"),
        ("work/.git/HEAD", ""),
        ("work/keep.rs", "fn keep() {}\n"),
        ("work/drop.skip.rs", "fn drop() {}\n"),
    ] {
        let p = d.path().join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let mut c = hloc(d.path(), &[&FILES[..], &["work"]].concat());
    c.env_remove("HOME")
        .env("USERPROFILE", d.path().join("profile"));
    let o = c.output().unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(paths(&o), ["keep.rs"]);
}
