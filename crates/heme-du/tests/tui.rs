//! The interactive browser on a pseudo-terminal. Every tree it opens or deletes from is a
//! temporary directory made by the test itself.
#![cfg(unix)]
mod common;
use common::{Pty, agree, signal_of};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn hdu() -> PathBuf {
    env!("CARGO_BIN_EXE_hdu").into()
}

/// `root/{a/{b/z.rs,y.rs},c/,x.txt}` plus a symlink that leaves the tree.
fn tree() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    let r = t.path().join("root");
    std::fs::create_dir_all(r.join("a/b")).unwrap();
    std::fs::create_dir(r.join("c")).unwrap();
    std::fs::write(r.join("a/b/z.rs"), vec![b'z'; 9000]).unwrap();
    std::fs::write(r.join("a/y.rs"), vec![b'y'; 5000]).unwrap();
    std::fs::write(r.join("x.txt"), vec![b'x'; 100]).unwrap();
    std::fs::create_dir(t.path().join("outside")).unwrap();
    std::fs::write(t.path().join("outside/keep"), "keep").unwrap();
    std::os::unix::fs::symlink("../../outside", r.join("a/link")).unwrap();
    t
}

fn start_with(bin: &Path, dir: &Path, args: &[&str], size: (u16, u16)) -> Pty {
    let mut c = Command::new(bin);
    c.args(args).current_dir(dir);
    Pty::spawn(c, size.0, size.1)
}

fn start(dir: &Path, args: &[&str]) -> Pty {
    let mut p = start_with(&hdu(), dir, args, (100, 20));
    p.see(" Total ");
    p
}

/// The line that the selection marker is on.
fn selected(p: &Pty) -> String {
    let t = p.text();
    let line = t.lines().find(|l| l.starts_with('▍'));
    line.unwrap_or_default().to_owned()
}

#[test]
fn browsing_opens_sorts_and_filters() {
    let t = tree();
    let mut p = start(t.path(), &["-a", "root"]);
    let first = p.settled();
    assert!(
        first.contains("Files 3  ·  Symlinks 1  ·  Dirs 4"),
        "{first}"
    );
    assert!(selected(&p).ends_with("/a"));
    p.send("\r");
    p.see("y.rs");
    p.send("j");
    p.wait("the file to be selected", |s| {
        s.lines().any(|l| l.starts_with('▍') && l.ends_with("y.rs"))
    });
    p.send("h");
    p.see("x.txt");
    assert!(
        selected(&p).ends_with("/a"),
        "the directory we left is selected"
    );
    p.send("/X.");
    let s = p.wait("the filter", |s| s.contains(" /X.") && !s.contains("/c"));
    assert!(s.contains("x.txt"));
    p.send("\x1b");
    p.wait("the whole list", |s| {
        s.contains("/c") && !s.contains("Esc clear")
    });
    p.send("n");
    p.see("name↑");
    p.send("?");
    p.see("hdu keys");
    p.send("x");
    p.wait("the help to close", |s| !s.contains("hdu keys"));
    p.send("q");
    assert_eq!(p.exit().code(), Some(0));
    p.assert_restored();
}

#[test]
fn deleting_asks_first_and_never_follows_links() {
    let t = tree();
    let root = t.path().join("root");
    let mut p = start(t.path(), &["root"]);
    assert!(selected(&p).ends_with("/a"));
    p.send("d");
    p.see("Permanently delete");
    p.send("n");
    p.see("delete cancelled");
    assert!(root.join("a/y.rs").exists());
    p.send("dy");
    let s = p.see("deleted a");
    // As in Blood, the counts are those of the scan, while the size and the items follow.
    assert!(
        s.contains("Items 2  ·  Files 3  ·  Symlinks 1  ·  Dirs 4"),
        "{s}"
    );
    assert!(!root.join("a").exists() && root.join("x.txt").exists());
    assert_eq!(
        std::fs::read_to_string(t.path().join("outside/keep")).unwrap(),
        "keep"
    );
    p.send("q");
    assert_eq!(p.exit().code(), Some(0));
}

#[test]
fn deleting_is_refused_when_unsafe() {
    let t = tree();
    let root = t.path().join("root");
    let mut p = start(t.path(), &["-r", "root"]);
    p.see("[read-only]");
    p.send("d");
    p.see("read-only mode: delete disabled");
    p.send("q");
    p.exit();

    // Too small to show the question.
    let mut p = start_with(&hdu(), t.path(), &["root"], (45, 12));
    p.see(" Total ");
    p.send("d");
    p.see("delete refused");
    p.send("q");
    p.exit();

    // The directory was replaced by a symlink after the scan.
    let mut p = start(t.path(), &["root"]);
    p.send("\r");
    p.see("y.rs");
    std::fs::rename(root.join("a"), t.path().join("moved")).unwrap();
    std::os::unix::fs::symlink("../moved", root.join("a")).unwrap();
    p.send("dy");
    p.see("delete failed");
    assert!(t.path().join("moved/b/z.rs").exists());
    p.send("q");
    p.exit();
    assert!(root.join("x.txt").exists());
}

#[test]
fn rescanning_and_climbing_rebuild_the_tree() {
    let t = tree();
    let mut p = start(&t.path().join("root/a"), &["."]);
    p.see("y.rs");
    std::fs::write(t.path().join("root/a/new.bin"), "n").unwrap();
    p.send("r");
    p.see("new.bin");
    p.send("h");
    p.see("x.txt");
    p.wait("the child to be selected", |s| {
        s.lines().any(|l| l.starts_with('▍') && l.ends_with("/a"))
    });
    p.send("q");
    assert_eq!(p.exit().code(), Some(0));
}

#[test]
fn an_import_is_a_read_only_snapshot() {
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("x.json");
    let data = br#"[1,0,{},[{"name":"snap"},{"name":"f","dsize":4096}]]"#;
    std::fs::write(&f, data).unwrap();
    let mut p = start(t.path(), &["-f", "x.json"]);
    p.see("[snapshot]");
    p.send("r");
    p.see("rescan disabled");
    p.send("d");
    p.see("delete disabled");
    p.send("\x1b");
    assert_eq!(p.exit().code(), Some(0));
}

#[test]
fn resizing_repaints() {
    let t = tree();
    let mut p = start(t.path(), &["root"]);
    p.resize(60, 10);
    p.settled();
    let s = p.text();
    assert_eq!(s.lines().count(), 10, "{s}");
    assert!(s.lines().last().unwrap().starts_with(" j/k move"));
    p.send("q");
    p.exit();
}

#[test]
fn signals_restore_the_terminal() {
    let t = tree();
    for sig in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT, libc::SIGQUIT] {
        let mut p = start(t.path(), &["root"]);
        assert!(!p.line_mode() && p.screen.screen().alternate_screen());
        p.kill(sig);
        assert_eq!(signal_of(p.exit()), Some(sig));
        p.assert_restored();
    }
    let mut p = start(t.path(), &["root"]);
    p.send("\x03");
    assert_eq!(p.exit().code(), Some(0), "Ctrl-C is a key in raw mode");
    p.assert_restored();
}

#[test]
fn suspending_gives_the_terminal_back() {
    let t = tree();
    // Not under `sh -c 'set -m; ..'`: dash goes on when its job stops, ends, and takes it along.
    let mut c = Command::new(hdu());
    c.arg("root").current_dir(t.path());
    let mut p = Pty::spawn_job(c, 100, 20);
    p.see(" Total ");
    p.settled();
    let group = p.foreground();
    assert!(group > 1 && group != p.child.id() as i32, "group {group}");
    let signal = |sig| {
        // SAFETY: kill takes no pointers. The group holds only the program this test started.
        let sent = unsafe { libc::kill(-group, sig) };
        let e = std::io::Error::last_os_error();
        assert_eq!(sent, 0, "signal {sig} to group {group}: {e}");
    };
    signal(libc::SIGTSTP);
    for _ in 0..200 {
        if p.line_mode() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    p.settled();
    p.assert_restored();
    signal(libc::SIGCONT);
    p.wait("the browser to return", |s| s.contains("x.txt"));
    assert!(!p.line_mode() && p.screen.screen().alternate_screen());
    p.send("q");
    assert_eq!(p.exit().code(), Some(0));
    p.assert_restored();
}

#[test]
fn a_missing_root_reports_after_restoring() {
    let t = tree();
    let mut p = start_with(&hdu(), t.path(), &["missing"], (80, 24));
    assert_eq!(p.exit().code(), Some(1));
    p.assert_restored();
    let s = String::from_utf8_lossy(&p.raw).into_owned();
    assert!(s.contains("hdu: missing: No such file or directory"), "{s}");
}

/// Every screen of a scripted session must look the same as Blood's.
#[test]
fn screens_match_blood() {
    let Some(dir) = std::env::var_os("HEME_BLOOD_BIN") else {
        return;
    };
    let blood = PathBuf::from(dir).join("bdu");
    let t = tree();
    std::fs::write(t.path().join("root/n\nl \u{65e5}\u{672c}.txt"), "wide").unwrap();
    std::fs::hard_link(t.path().join("root/x.txt"), t.path().join("root/hard")).unwrap();
    let keys = [
        "j",
        "G",
        "\x1b[A",
        "\r",
        "g",
        "g",
        "g",
        "g",
        "a",
        "s",
        "s",
        "A",
        "C",
        "n",
        "t",
        "/",
        "y",
        "\x7f",
        "z",
        "\r",
        "\x1b",
        "h",
        "d",
        "x",
        "?",
        " ",
        "\x1b[B",
        "\x1b[6~",
        "\x1b[H",
        "\x1b[F",
        "\x1b[<0;5;5M",
        "\x1b[<65;5;5M",
        "k",
        "l",
        "\x7f",
    ];
    for size in [(100, 20), (80, 7), (47, 12), (30, 6)] {
        let mut ours = start_with(&hdu(), t.path(), &["root"], size);
        let mut theirs = start_with(&blood, t.path(), &["root"], size);
        for p in [&mut ours, &mut theirs] {
            p.wait("the scan", |s| {
                s.contains(" Total ") && (s.contains("ms)") || size.0 < 80) || size.0 < 40
            });
        }
        let mut last = "start";
        for k in keys {
            let look = |p: &Pty| {
                let mut s = p.text().replace("bdu", "hdu");
                // The scan time differs.
                if let Some(end) = s.find("ms)") {
                    let from = s[..end].rfind('(').unwrap();
                    s.replace_range(from..end, "(N");
                }
                s
            };
            let (o, b) = agree(&mut ours, &mut theirs, look);
            assert_eq!(
                o, b,
                "after {last:?} at {size:?}\n== heme\n{o}\n== blood\n{b}"
            );
            let colors = |p: &Pty| {
                let s = p.screen.screen();
                // Row 1 ends with the scan time, whose width varies.
                (0..size.1)
                    .filter(|y| *y != 1)
                    .flat_map(|y| (0..size.0).map(move |x| (y, x)))
                    .filter_map(|(y, x)| s.cell(y, x))
                    // The colour of a blank does not show.
                    .map(|c| match c.contents().trim() {
                        "" => (c.bgcolor(), None),
                        _ => (c.bgcolor(), Some((c.fgcolor(), c.bold()))),
                    })
                    .collect::<Vec<_>>()
            };
            let (oc, bc) = agree(&mut ours, &mut theirs, colors);
            if let Some(i) = oc.iter().zip(&bc).position(|(a, b)| a != b) {
                let w = size.0 as usize;
                panic!(
                    "colour after {last:?} at {size:?}, row {} column {}: {:?} != {:?}\n{o}",
                    i / w,
                    i % w,
                    oc[i],
                    bc[i]
                );
            }
            ours.send(k);
            theirs.send(k);
            last = k;
        }
    }
}

/// Every byte written to the terminal must be the same as Blood's. An imported tree has no scan
/// whose progress would vary.
#[test]
fn bytes_match_blood() {
    let Some(dir) = std::env::var_os("HEME_BLOOD_BIN") else {
        return;
    };
    let blood = PathBuf::from(dir).join("bdu");
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let keys = "j,G,\x1b[A,\r,g,g,g,g,a,s,s,A,C,n,t,/,y,\x7f,\x1b[D,z,\x1b,h,d,x,?, ,r,d,\x1b[B,\x1b[6~,\
                \x1b[H,\x1b[F,\x1b[<0;5;5M,\x1b[<35;5;6M,\x1b[<65;5;5M,k,l,\x7f,\x1b[107;1:1u,\x1b[107;1:3u,\
                \x1b[?1u,\x1b[?2027;2$y,\x1b[48;18;70;0;0t,j,j,\x1b[48;20;100;0;0t,\x1b[200~qj\x1b[201~,\
                \x1b]11;rgb:ff/ff/ff\x1b\\,\x1bOA,jjkjj";
    for size in [(100, 20), (80, 7), (47, 12), (19, 3), (160, 50)] {
        let run = |bin: &Path| {
            let mut p = start_with(bin, &here, &["-f", "snapshot.json"], size);
            p.settled();
            for k in keys.split(',') {
                p.send(k);
                // Two keys in one read are painted once.
                p.run_for(40);
            }
            p.resize(90, 15);
            p.run_for(60);
            p.send("q");
            assert_eq!(p.exit().code(), Some(0));
            String::from_utf8_lossy(&p.raw).into_owned()
        };
        let (ours, theirs) = std::thread::scope(|s| {
            let theirs = s.spawn(|| run(&blood).replace("bdu", "hdu"));
            (run(&hdu()), theirs.join().unwrap())
        });
        let split = |s: &str| s.replace("\x1b[?2026h", "\n").replace('\x1b', "~");
        for (i, (a, b)) in split(&ours).lines().zip(split(&theirs).lines()).enumerate() {
            assert_eq!(a, b, "frame {i} at {size:?}");
        }
        assert_eq!(ours.len(), theirs.len());
    }
}
