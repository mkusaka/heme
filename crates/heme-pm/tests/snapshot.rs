//! Snapshots of the real process table. Every assertion is about processes started here.
#![cfg(any(target_os = "linux", target_os = "macos"))]
use serde_json::Value;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

struct Kid(Child);

impl Drop for Kid {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A sleeping process whose arguments identify it: `sleep 600 ARG...` under another name.
fn sleeper(name: &str) -> Kid {
    let mut c = Command::new("/bin/sleep");
    c.arg0(name).arg("600").stdin(Stdio::null());
    Kid(c.spawn().unwrap())
}

fn hpm() -> PathBuf {
    env!("CARGO_BIN_EXE_hpm").into()
}

fn blood() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("HEME_BLOOD_BIN")?).join("bpm");
    p.exists().then_some(p)
}

fn run(bin: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(bin).args(args).output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (o.status.code(), text(o.stdout), text(o.stderr))
}

fn json(bin: &Path, args: &[&str]) -> Vec<Value> {
    let (code, out, err) = run(bin, &[&["--json"], args].concat());
    assert_eq!((code, &err[..]), (Some(0), ""));
    serde_json::from_str(&out).unwrap()
}

fn find(rows: &[Value], pid: u32) -> &Value {
    let r = rows.iter().find(|r| r["pid"] == pid);
    r.unwrap_or_else(|| panic!("pid {pid} is not listed"))
}

fn position(rows: &[Value], pid: u32) -> usize {
    rows.iter().position(|r| r["pid"] == pid).unwrap()
}

#[test]
fn a_child_is_described() {
    let kid = sleeper("hpm-test-described");
    let rows = json(&hpm(), &[]);
    let r = find(&rows, kid.0.id());
    assert_eq!(r["ppid"], std::process::id());
    assert_eq!(r["args"], serde_json::json!(["hpm-test-described", "600"]));
    assert_eq!(r["command"], "hpm-test-described 600");
    assert_eq!((&r["kernel"], &r["depth"]), (&false.into(), &0.into()));
    assert_eq!(r["state"], "sleeping");
    assert!(r["rss_bytes"].as_u64().unwrap() > 0 && r["threads"] == 1);
    assert!(r["elapsed_secs"].as_u64().unwrap() < 60);
    // SAFETY: getuid cannot fail and touches no memory.
    assert_eq!(r["uid"], unsafe { libc::getuid() });
}

#[test]
fn filters_select_by_command_and_pid() {
    let name = format!("hpm-Test-{}-filter", std::process::id());
    let (a, b) = (sleeper(&name), sleeper("hpm-test-unrelated"));
    let rows = json(&hpm(), &["--filter", &name.to_uppercase()]);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["pid"], a.0.id());
    let rows = json(&hpm(), &["--filter", &b.0.id().to_string()]);
    assert_eq!(find(&rows, b.0.id())["args"][0], "hpm-test-unrelated");
    assert!(rows.iter().all(|r| r["pid"] != a.0.id()));
}

#[test]
fn sorting_orders_and_reverses() {
    // Started in sequence, so pids and start times both differ.
    let names = ["hpm-sort-b", "hpm-sort-a"];
    let kids = names.map(|n| {
        std::thread::sleep(std::time::Duration::from_millis(30));
        sleeper(n)
    });
    let (old, new) = (kids[0].0.id(), kids[1].0.id());
    let before = |args: &[&str], x, y| {
        let rows = json(&hpm(), &[&["--filter", "hpm-sort-"], args].concat());
        position(&rows, x) < position(&rows, y)
    };
    assert!(before(&["--sort", "start"], new, old));
    assert!(before(&["--sort", "start", "--reverse"], old, new));
    assert_eq!(before(&["--sort=pid"], old, new), old < new);
    assert_eq!(before(&["--sort=pid", "--reverse"], old, new), old > new);
    for key in ["cpu", "mem", "name", "pid"] {
        let rows = json(&hpm(), &["--sort", key]);
        let ok = rows.is_sorted_by(|a, b| match key {
            "cpu" => a["cpu_percent"].as_f64() >= b["cpu_percent"].as_f64(),
            "mem" => a["rss_bytes"].as_u64() >= b["rss_bytes"].as_u64(),
            "pid" => a["pid"].as_u64() <= b["pid"].as_u64(),
            _ => {
                let fold = |v: &Value| v["name"].as_str().unwrap().to_ascii_lowercase();
                fold(a) <= fold(b)
            }
        });
        assert!(ok, "sorted by {key}");
    }
}

#[test]
fn trees_put_children_below_their_parents() {
    let kid = sleeper("hpm-test-tree");
    let rows = json(&hpm(), &["--tree", "--filter", "hpm-test-tree"]);
    let (me, it) = (
        position(&rows, std::process::id()),
        position(&rows, kid.0.id()),
    );
    assert!(me < it);
    let depth = |i: usize| rows[i]["depth"].as_u64().unwrap();
    assert_eq!(depth(me) + 1, depth(it));
    assert_eq!(depth(0), 0);
    let (_, out, _) = run(&hpm(), &["--once", "--tree", "--filter", "hpm-test-tree"]);
    let line = out
        .lines()
        .find(|l| l.contains("hpm-test-tree 600"))
        .unwrap();
    assert!(line.contains("─hpm-test-tree 600"), "{line}");
}

#[test]
fn hostile_arguments_cannot_reach_the_terminal() {
    let mut c = Command::new("/bin/sleep");
    c.arg0("hpm-evil\u{1b}[2J\n\u{202e}\\\"x").arg("600");
    let kid = Kid(c.spawn().unwrap());
    let (_, out, _) = run(&hpm(), &["--once", "--filter", "hpm-evil"]);
    assert!(
        out.contains("hpm-evil\\e[2J\\n\\u{202e}\\\\\"x 600"),
        "{out:?}"
    );
    let (_, raw, _) = run(&hpm(), &["--json", "--filter", "hpm-evil"]);
    assert!(raw.contains(r#"hpm-evil\u001b[2J\n\u202e\\\"x"#), "{raw:?}");
    let rows: Vec<Value> = serde_json::from_str(&raw).unwrap();
    let args = &find(&rows, kid.0.id())["args"];
    assert_eq!(args[0], "hpm-evil\u{1b}[2J\n\u{202e}\\\"x");
}

#[test]
fn cpu_use_is_measured_between_two_readings() {
    let mut c = Command::new("/bin/sh");
    c.args(["-c", "while :; do :; done"]);
    let kid = Kid(c.spawn().unwrap());
    // A busy machine may not schedule the loop at once.
    let busy = (0..20).any(|_| {
        let rows = json(&hpm(), &["--filter", "while :; do"]);
        let cpu = rows.iter().find(|r| r["pid"] == kid.0.id());
        cpu.unwrap()["cpu_percent"].as_f64().unwrap() > 1.0
    });
    assert!(busy);
}

#[test]
fn the_plain_table_is_aligned() {
    let kid = sleeper("hpm-test-plain");
    let (code, out, _) = run(&hpm(), &["--filter", "hpm-test-plain"]);
    assert_eq!(code, Some(0));
    let mut lines = out.lines();
    let head = lines.next().unwrap();
    let row = lines.find(|l| l.contains("hpm-test-plain")).unwrap();
    assert!(row.trim_start().starts_with(&kid.0.id().to_string()));
    assert_eq!(head.find("COMMAND"), row.find("hpm-test-plain"));
}

#[test]
fn a_closed_reader_is_not_an_error() {
    let cmd = format!(
        "{} --json | head -c1; exit ${{PIPESTATUS[0]}}",
        hpm().display()
    );
    let o = Command::new("bash").args(["-c", &cmd]).output().unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert!(
        o.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    #[cfg(target_os = "linux")]
    {
        let full = std::fs::File::create("/dev/full").unwrap();
        let o = Command::new(hpm()).stdout(full).output().unwrap();
        assert_eq!(o.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&o.stderr).starts_with("hpm: <stdout>: "));
    }
}

/// Runs with the given descriptors open in the wrong direction only.
fn run_unusable(bin: &Path, args: &[&str], fds: &'static [i32]) -> (Option<i32>, String, String) {
    let mut c = Command::new(bin);
    c.args(args);
    // SAFETY: the calls are async-signal-safe and runs only in the new process.
    unsafe {
        c.pre_exec(move || {
            for fd in fds {
                let how = if *fd == 0 {
                    libc::O_WRONLY
                } else {
                    libc::O_RDONLY
                };
                libc::dup2(libc::open(c"/dev/null".as_ptr(), how), *fd);
            }
            Ok(())
        });
    }
    let o = c.output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (o.status.code(), text(o.stdout), text(o.stderr))
}

#[test]
fn output_lost_to_an_unwritable_stdout_is_an_error() {
    let bash = ["--completions", "bash"];
    let prints: [&[&str]; 7] = [
        &["--json"],
        &["--once"],
        &["--once", "--tree"],
        &[],
        &["--help"],
        &["--version"],
        &bash,
    ];
    let lost = "hpm: <stdout>: Bad file descriptor\n";
    for args in prints {
        for fds in [&[1][..], &[0, 1]] {
            let got = run_unusable(&hpm(), args, fds);
            assert_eq!(
                got,
                (Some(1), String::new(), lost.into()),
                "{args:?} {fds:?}"
            );
        }
        assert_eq!(
            run_unusable(&hpm(), args, &[0, 1, 2]).0,
            Some(1),
            "{args:?}"
        );
        // Neither stdin nor stderr is needed.
        for fds in [&[0][..], &[2], &[0, 2]] {
            let (code, out, err) = run_unusable(&hpm(), args, fds);
            assert_eq!((code, &err[..]), (Some(0), ""), "{args:?} {fds:?}");
            assert!(!out.is_empty());
        }
    }
    let errors: [&[&str]; 2] = [&["--bogus"], &["--tui"]];
    for args in errors {
        for fds in [&[0][..], &[1], &[0, 1], &[0, 1, 2]] {
            assert_eq!(
                run_unusable(&hpm(), args, fds).0,
                Some(2),
                "{args:?} {fds:?}"
            );
        }
    }
    let Some(blood) = blood() else { return };
    for args in prints.into_iter().chain(errors) {
        for fds in [&[0][..], &[1], &[2], &[0, 1], &[0, 2], &[1, 2], &[0, 1, 2]] {
            let (code, out, err) = run_unusable(&hpm(), args, fds);
            let (bcode, bout, berr) = run_unusable(&blood, args, fds);
            let err = err.replace("hpm", "bpm");
            assert_eq!((code, err), (bcode, berr), "{args:?} {fds:?}");
            assert_eq!(out.is_empty(), bout.is_empty());
        }
    }
}

/// Fields that do not change between two runs must agree with Blood for every process that is
/// alive in both, whoever owns it.
#[test]
fn stable_fields_match_blood() {
    let Some(blood) = blood() else { return };
    let kid = sleeper("hpm-test-oracle");
    let theirs = json(&blood, &["--kernel", "--sort=pid"]);
    let ours = json(&hpm(), &["--kernel", "--sort=pid"]);
    let mut same = 0;
    for b in &theirs {
        let key = |r: &&Value| r["pid"] == b["pid"] && r["start_time"] == b["start_time"];
        let Some(o) = ours.iter().find(key) else {
            continue;
        };
        for f in [
            "ppid", "user", "uid", "ruid", "kernel", "name", "args", "command", "depth",
        ] {
            // A process may exec or lose its parent between the two snapshots.
            let moved = o["name"] != b["name"] || o["ppid"] != b["ppid"];
            assert!(o[f] == b[f] || moved, "{f}: {} != {}", o[f], b[f]);
        }
        let fields = |r: &Value| r.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        assert_eq!(fields(o), fields(b));
        same += 1;
    }
    assert!(
        same * 10 > theirs.len() * 8,
        "{same} of {} compared",
        theirs.len()
    );
    let strip = |bin: &Path| {
        let (_, out, _) = run(bin, &["--once", "--filter", "hpm-test-oracle"]);
        let line = out.lines().find(|l| l.contains("hpm-test-oracle"));
        let words: Vec<_> = line
            .unwrap()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        // CPU, memory, and age vary.
        [&words[..2], &words[5..7], &words[8..]].concat()
    };
    assert_eq!(strip(&hpm()), strip(&blood));
    assert_eq!(strip(&hpm())[0], kid.0.id().to_string());
}
