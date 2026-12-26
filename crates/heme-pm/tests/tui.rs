//! The interactive list on a pseudo-terminal. Signals go only to children of the test itself.
#![cfg(any(target_os = "linux", target_os = "macos"))]
mod common;
use common::{Pty, agree, signal_of};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Kid(Child);

impl Drop for Kid {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn sleeper(name: &str) -> Kid {
    let mut c = Command::new("/bin/sleep");
    c.arg0(name).arg("600").stdin(Stdio::null());
    Kid(c.spawn().unwrap())
}

/// A name no other test or process uses.
fn unique(tag: &str) -> String {
    format!("hpm-{tag}-{}", std::process::id())
}

fn start_with(bin: &Path, args: &[&str], size: (u16, u16)) -> Pty {
    let mut c = Command::new(bin);
    c.args(args).env("HOME", "/nonexistent");
    Pty::spawn(c, size.0, size.1)
}

fn start(args: &[&str]) -> Pty {
    start_with(env!("CARGO_BIN_EXE_hpm").as_ref(), args, (120, 30))
}

fn quit(mut p: Pty) {
    p.send("q");
    assert_eq!(p.exit().code(), Some(0));
    p.assert_restored();
}

fn died_from(k: &mut Kid) -> Option<i32> {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Some(s) = k.0.try_wait().unwrap() {
            return s.signal();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

#[test]
fn filtering_and_details() {
    let name = unique("detail");
    let kid = sleeper(&name);
    let mut p = start(&[]);
    let s = p.see("↑↓ move");
    assert!(s.trim_start().starts_with("pid  user"), "{s}");
    p.send(&format!("/{name}"));
    p.see("keep");
    p.wait("one match", |s| s.contains("1/1"));
    p.send("\r\r");
    let s = p.see("listening");
    assert!(s.contains(&format!("parent {}", std::process::id())), "{s}");
    assert!(s.contains(&format!("command    {name} 600")));
    assert!(s.contains("exe        /bin/sleep") || s.contains("sleep"));
    assert!(s.contains(&kid.0.id().to_string()));
    p.send("d");
    p.wait("the pane to close", |s| !s.contains("listening"));
    p.send("\x1b");
    p.wait("the whole list", |s| {
        !s.contains("1/1") && s.contains("signal")
    });
    quit(p);
}

#[test]
fn the_picker_signals_only_the_chosen_child() {
    let name = unique("victim");
    let (mut a, mut b) = (sleeper(&name), sleeper(&unique("bystander")));
    let mut p = start(&["--filter", &name]);
    p.see("1/1");
    // Cancelled: nothing happens.
    p.send("x");
    p.see(" TERM ");
    p.send("\x1b");
    p.see("filter");
    assert!(a.0.try_wait().unwrap().is_none());
    // The third signal is INT.
    p.send("x3\r");
    p.see(&format!("sent INT to {}", a.0.id()));
    assert_eq!(died_from(&mut a), Some(libc::SIGINT));
    p.see("nothing matches");
    assert!(b.0.try_wait().unwrap().is_none());
    quit(p);
}

#[test]
fn a_target_that_exited_gets_nothing() {
    let name = unique("gone");
    let mut a = sleeper(&name);
    // The list does not refresh by itself during this test.
    let mut p = start(&["--filter", &name, "--interval", "600000"]);
    p.see("1/1");
    std::thread::sleep(Duration::from_millis(600));
    p.send("x");
    p.see(" TERM ");
    a.0.kill().unwrap();
    a.0.wait().unwrap();
    p.send("\r");
    p.see("process exited, nothing sent");
    quit(p);
}

#[test]
fn stopping_and_continuing_show_in_the_state() {
    let name = unique("stop");
    let kid = sleeper(&name);
    let mut p = start(&["--filter", &name, "--interval", "100"]);
    p.see("1/1");
    p.send("x5\r");
    p.see("sent STOP");
    let line = |s: &str| {
        let pid = kid.0.id().to_string();
        let l = s.lines().find(|l| l.contains(&pid) && l.contains("600"));
        l.unwrap_or_default().to_owned()
    };
    p.wait("the stopped state", |s| line(s).contains("  T  "));
    p.send("x6\r");
    p.wait("the sleeping state", |s| line(s).contains("  S  "));
    quit(p);
}

#[test]
fn sorting_trees_and_movement() {
    let tag = unique("many");
    let kids: Vec<Kid> = (0..3).map(|i| sleeper(&format!("{tag}-{i}"))).collect();
    let mut p = start(&["--filter", &tag, "--sort", "pid"]);
    let s = p.see("1/3");
    assert!(s.contains("pid ↑"));
    p.send("G");
    p.see("3/3");
    p.send("k");
    p.see("2/3");
    p.send("r");
    p.see("pid ↓");
    p.see("2/3");
    p.send("ss");
    p.see("age ↓");
    p.send("t");
    p.wait("the tree", |s| s.contains("├─") && s.contains("└─"));
    p.send("g");
    p.wait("the first line", |s| s.contains(" 1/"));
    drop(kids);
    quit(p);
}

#[test]
fn small_windows_and_resizes() {
    let mut p = start_with(env!("CARGO_BIN_EXE_hpm").as_ref(), &[], (30, 5));
    p.see("bigger window");
    p.resize(80, 24);
    p.see("command");
    // The rest of the wide frame may still be on its way.
    p.resize(50, 10);
    p.settled();
    assert_eq!(p.text().lines().count(), 10, "{}", p.text());
    quit(p);
}

#[test]
fn colours_follow_the_terminal() {
    let run = |set: &[(&str, &str)], reply: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_hpm"));
        c.arg("--sort=pid");
        let mut p = {
            // Applied after the harness's own defaults.
            let mut w = Command::new("/usr/bin/env");
            w.args(set.iter().map(|(k, v)| format!("{k}={v}")));
            w.arg(c.get_program()).args(c.get_args());
            Pty::spawn(w, 80, 24)
        };
        p.see("move");
        p.send(reply);
        p.settled();
        let raw = String::from_utf8_lossy(&p.raw).into_owned();
        quit(p);
        raw
    };
    let dark = run(&[], "");
    assert!(dark.contains("48;2;31;41;55") && dark.contains("\x1b]11;?"));
    let light = run(&[], "\x1b]11;rgb:ffff/ffff/ffff\x1b\\");
    assert!(light.contains("48;2;229;231;235"));
    let c256 = run(&[("COLORTERM", "")], "");
    assert!(c256.contains("48;5;") && !c256.contains("48;2;"));
    let upgraded = run(&[("COLORTERM", "")], "\x1bP1+r524742=382f382f38\x1b\\");
    assert!(upgraded.contains("48;2;"));
    let mono = run(&[("NO_COLOR", "1")], "");
    assert!(mono.contains(";7m") && !mono.contains("38;"));
}

#[test]
fn signals_restore_the_terminal() {
    for sig in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        let mut p = start(&[]);
        p.see("move");
        p.kill(sig);
        assert_eq!(signal_of(p.exit()), Some(sig));
        p.assert_restored();
    }
    let mut p = start(&[]);
    p.see("move");
    p.send("\x03");
    assert_eq!(p.exit().code(), Some(0));
    p.assert_restored();
}

/// With a typed filter that lists only children of this test, both tools must draw the same screens.
#[test]
fn screens_match_blood() {
    let Some(dir) = std::env::var_os("HEME_BLOOD_BIN") else {
        return;
    };
    let blood = PathBuf::from(dir).join("bpm");
    let tag = unique("same");
    let kids: Vec<Kid> = (0..3)
        .map(|i| {
            sleeper(&format!(
                "/Users/someone/very/long/path/to/bin/{tag}-{i} -x --y"
            ))
        })
        .collect();
    // Drops totals and ages, which change between two moments.
    let look = |p: &Pty| {
        let s = p.text().replace("bpm", "hpm");
        let cut = |l: &str| {
            let l = l.split("cpu ").next().unwrap_or(l);
            let words = l.split(' ').map(|w| {
                let timed = w.len() < 7
                    && w.ends_with(['s', 'K', 'M'])
                    && w.starts_with(|c: char| c.is_ascii_digit());
                if timed { "N" } else { w }
            });
            let l = words.collect::<Vec<_>>().join(" ");
            let up = l.find("up ").filter(|_| l.contains("process"));
            up.map_or(l.clone(), |i| l[..i].to_owned())
        };
        // The header is kept whole apart from the sorted column.
        s.lines().skip(1).map(cut).collect::<Vec<_>>().join("\n")
    };
    let keys = [
        "j",
        "\x1b[B",
        "k",
        "G",
        "g",
        "r",
        "s",
        "s",
        "s",
        "\r",
        "j",
        "\r",
        "x",
        "\x1b[C",
        "\t",
        "2",
        "h",
        "n",
        "x",
        "\x1b",
        "/",
        "Z",
        "\x7f",
        "\r",
        "\x1b[<0;5;3M",
        "\x1b[<65;5;5M",
        " ",
    ];
    for size in [(140, 30), (100, 24), (74, 24), (60, 21), (41, 9)] {
        let args = ["--sort", "pid", "--interval", "600000"];
        let mut ours = start_with(env!("CARGO_BIN_EXE_hpm").as_ref(), &args, size);
        let mut theirs = start_with(&blood, &args, size);
        for p in [&mut ours, &mut theirs] {
            p.see("command");
            // The second reading replaces the list once.
            p.run_for(500);
            // A command-line filter would also match the other tool.
            p.send(&format!("/{tag}\r"));
            p.see("1/3");
        }
        let mut last = "start";
        for k in keys {
            let (o, b) = agree(&mut ours, &mut theirs, look);
            assert_eq!(
                o, b,
                "after {last:?} at {size:?}\n== heme\n{o}\n== blood\n{b}"
            );
            ours.send(k);
            theirs.send(k);
            last = k;
        }
    }
    drop(kids);
}

/// Every byte written to the terminal must be the same as Blood's. The filter matches nothing, so
/// that no figure changes between two moments.
#[test]
fn bytes_match_blood() {
    let Some(dir) = std::env::var_os("HEME_BLOOD_BIN") else {
        return;
    };
    let blood = PathBuf::from(dir).join("bpm");
    let answers = "\x1b[?1u,\x1b[?2026;2$y,\x1b[?2027;2$y,\x1b[?2031;1$y,\x1b[?1016;2$y,\x1b[?62c";
    let keys = "j,s,s,r,t,/,x,\x7f,\x1b[13u,x,\x1b[107;1:3u,\x1b[I,\x1b[48;18;70;180;700t,\
                \x1b[48;18;70;180;700t,\x1b]11;rgb:ff/ff/ff\x1b\\,/,\u{65e5}\u{672c},\r,\x1b[O,\
                \x1bP1+r524742=382f382f38\x1b\\,\x1bP>|ghostty 1.3.0\x1b\\,s,K,\x1b[<0;5;5M,x,s,\
                \x1bP>|kitty(0.40.1)\x1b\\,\x1bP>|tmux 3.6\x1b\\,/,abc";
    let kinds: [&[(&str, &str)]; 4] = [
        &[],
        &[("COLORTERM", ""), ("TERM", "xterm")],
        &[("TERM_PROGRAM", "ghostty"), ("COLORTERM", "")],
        &[("NO_COLOR", "1")],
    ];
    for (i, set) in kinds.into_iter().enumerate() {
        let size = [(70, 18), (60, 10), (75, 40), (45, 8)][i];
        let run = |bin: &Path| {
            let mut c = Command::new("/usr/bin/env");
            c.args(set.iter().map(|(k, v)| format!("{k}={v}")));
            c.arg(bin)
                .args(["--filter", "\u{1}none", "--interval", "600000"]);
            let mut p = Pty::spawn(c, size.0, size.1);
            // The first figures come after 200 ms.
            p.run_for(600);
            for k in answers.split(',').chain(keys.split(',')) {
                p.send(k);
                p.run_for(40);
            }
            p.resize(74, 15);
            p.run_for(60);
            p.send("\x03");
            assert_eq!(p.exit().code(), Some(0));
            String::from_utf8_lossy(&p.raw).into_owned()
        };
        // One after the other, because the filter would match the other tool's arguments.
        let theirs = run(&blood).replace("bpm", "hpm");
        let ours = run(env!("CARGO_BIN_EXE_hpm").as_ref());
        let split = |s: &str| s.replace("\x1b[?2026h", "\n").replace('\x1b', "~");
        for (n, (a, b)) in split(&ours).lines().zip(split(&theirs).lines()).enumerate() {
            assert_eq!(a, b, "frame {n} with {set:?}");
        }
        assert_eq!(ours.len(), theirs.len());
    }
}
