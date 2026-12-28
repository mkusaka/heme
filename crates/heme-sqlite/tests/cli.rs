//! Behavior on real database files: creation, atomicity, locking, spilling and pipes.
use rusqlite::Connection;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn cmd(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hsqlite"));
    c.args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c
}
fn run(dir: &Path, args: &[&str]) -> Output {
    cmd(dir, args).output().unwrap()
}
/// `(exit code, stdout, stderr)`.
fn go(dir: &Path, args: &[&str]) -> (i32, String, String) {
    parts(run(dir, args))
}
fn parts(o: Output) -> (i32, String, String) {
    let s = |b| String::from_utf8(b).unwrap();
    (o.status.code().unwrap(), s(o.stdout), s(o.stderr))
}
fn ok(out: &str) -> (i32, String, String) {
    (0, out.into(), String::new())
}
fn err(msg: &str) -> (i32, String, String) {
    (1, String::new(), format!("hsqlite: {msg}\n"))
}
fn feed(dir: &Path, args: &[&str], input: &[u8]) -> (i32, String, String) {
    let mut c = cmd(dir, args).stdin(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(input).unwrap();
    parts(c.wait_with_output().unwrap())
}
fn tmp() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}
fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

#[test]
fn only_writing_scripts_create_the_database() {
    let d = tmp();
    let d = d.path();
    assert_eq!(go(d, &["a.db", ""]), ok(""));
    assert_eq!(go(d, &["a.db", " ; -- x"]), ok(""));
    assert_eq!(
        go(d, &["a.db", "SELECT 1; PRAGMA journal_mode"]),
        ok("1\ndelete\n")
    );
    assert_eq!(go(d, &["a.db", "SELECT * FROM t"]), err("not found"));
    assert!(names(d).is_empty());
    assert_eq!(
        go(d, &["a.db", "CREATE TABLE t(x); INSERT INTO t VALUES(5)"]),
        ok("")
    );
    assert_eq!(names(d), ["a.db"]);
    assert_eq!(go(d, &["a.db", "SELECT x FROM t"]), ok("5\n"));
}

#[test]
fn a_failed_script_prints_nothing_and_keeps_earlier_commits() {
    let d = tmp();
    let d = d.path();
    let s = "CREATE TABLE t(x UNIQUE); INSERT INTO t VALUES(1); SELECT 'early'; BEGIN; INSERT INTO t VALUES(2); INSERT INTO t VALUES(1)";
    assert_eq!(go(d, &["a.db", s]), err("constraint failed"));
    assert_eq!(go(d, &["a.db", "SELECT x FROM t"]), ok("1\n"));
    // A transaction left open at the end of the script is rolled back.
    assert_eq!(
        go(
            d,
            &[
                "a.db",
                "BEGIN; INSERT INTO t VALUES(3); SELECT count(*) FROM t"
            ]
        ),
        ok("2\n")
    );
    assert_eq!(go(d, &["a.db", "SELECT x FROM t"]), ok("1\n"));
}

#[test]
fn files_that_are_not_databases() {
    let d = tmp();
    let d = d.path();
    std::fs::write(d.join("short"), "hello").unwrap();
    std::fs::write(d.join("long"), [b'x'; 5000]).unwrap();
    std::fs::write(d.join("empty"), "").unwrap();
    assert_eq!(go(d, &["short", "SELECT 1"]), err("unexpected end of file"));
    assert_eq!(go(d, &["long", "SELECT 1"]), err("not a SQLite 3 database"));
    assert_eq!(
        go(d, &["long", "CREATE TABLE t(x)"]),
        err("not a SQLite 3 database")
    );
    assert_eq!(go(d, &["empty", "SELECT 1"]), ok("1\n"));
    assert_eq!(go(d, &[".", "SELECT 1"]), err("i/o error"));
    assert_eq!(go(d, &["", "SELECT 1"]), err("i/o error"));
    assert_eq!(
        go(d, &["no/such.db", "CREATE TABLE t(x)"]),
        err("i/o error")
    );
}

#[test]
fn uri_like_names_are_plain_files() {
    let d = tmp();
    let d = d.path();
    let name = "file:a.db?mode=memory";
    assert_eq!(go(d, &[name, "CREATE TABLE t(x)"]), ok(""));
    assert_eq!(names(d), [name]);
    assert_eq!(go(d, &[name, "SELECT count(*) FROM t"]), ok("0\n"));
}

#[test]
fn scripts_arrive_on_stdin() {
    let d = tmp();
    let d = d.path();
    let m = ":memory:";
    assert_eq!(
        feed(d, &[m], b"SELECT 1;\nSELECT 'done';\n"),
        ok("1\ndone\n")
    );
    assert_eq!(feed(d, &["--header", m], b"SELECT 'x' AS c"), ok("c\nx\n"));
    let usage = (2, String::new(), "hsqlite: usage error\n".to_string());
    assert_eq!(feed(d, &[m], b"SELECT '\xff'"), usage);
    assert_eq!(feed(d, &[m], b"SELECT 1\0; SELECT 2"), usage);
}

#[test]
fn large_answers_spill_to_the_temporary_directory() {
    let d = tmp();
    let d = d.path();
    let spill = d.join("spill");
    std::fs::create_dir(&spill).unwrap();
    // 65,536 bytes stay in memory; one more needs the directory.
    let query =
        |n: usize| format!("SELECT printf('%*s', {n}, 'x'); SELECT printf('%*s', {n}, 'y')");
    let at = |dir: &Path, n: usize| {
        let mut c = cmd(d, &[":memory:", &query(n)]);
        parts(c.env("TMPDIR", dir).output().unwrap())
    };
    let missing = d.join("missing");
    let (code, out, _) = at(&missing, 32767);
    assert_eq!((code, out.len()), (0, 65536));
    assert_eq!(at(&missing, 32768), err("i/o error"));
    let (code, out, _) = at(&spill, 3_000_000);
    assert_eq!((code, out.len()), (0, 6_000_002));
    assert!(out.ends_with(" y\n") && out[..3_000_001].ends_with(" x\n"));
    assert!(names(&spill).is_empty());
}

#[test]
fn a_closed_stdout_is_a_quiet_success() {
    let d = tmp();
    for script in ["SELECT 1", "SELECT printf('%*s', 3000000, 'x')"] {
        let (r, w) = std::io::pipe().unwrap();
        drop(r);
        let o = cmd(d.path(), &[":memory:", script])
            .stdout(w)
            .output()
            .unwrap();
        assert_eq!((o.status.code(), o.stderr.len()), (Some(0), 0));
    }
}

#[test]
fn locks_are_reported_without_waiting() {
    let d = tmp();
    let d = d.path();
    let other = Connection::open(d.join("a.db")).unwrap();
    other
        .execute_batch(
            "CREATE TABLE t(x); INSERT INTO t VALUES(1); BEGIN IMMEDIATE; INSERT INTO t VALUES(2)",
        )
        .unwrap();
    let start = std::time::Instant::now();
    assert_eq!(
        go(d, &["a.db", "INSERT INTO t VALUES(3)"]),
        err("database is locked")
    );
    // Without a log, a pending writer also keeps readers out.
    assert_eq!(
        go(d, &["a.db", "SELECT count(*) FROM t"]),
        err("database is locked")
    );
    assert!(start.elapsed().as_secs() < 5);
    other.execute_batch("COMMIT").unwrap();
    assert_eq!(go(d, &["a.db", "SELECT count(*) FROM t"]), ok("2\n"));
}

#[test]
fn reading_a_wal_database_leaves_no_files_behind() {
    let d = tmp();
    let d = d.path();
    assert_eq!(
        go(d, &["a.db", "PRAGMA journal_mode=wal; CREATE TABLE t(x)"]),
        ok("wal\n")
    );
    assert_eq!(names(d), ["a.db"]);
    assert_eq!(
        go(d, &["a.db", "PRAGMA journal_mode; SELECT count(*) FROM t"]),
        ok("wal\n0\n")
    );
    assert_eq!(names(d), ["a.db"]);
}

#[test]
fn frames_still_in_the_log_are_visible() {
    let d = tmp();
    let d = d.path();
    let other = Connection::open(d.join("a.db")).unwrap();
    other
        .execute_batch("PRAGMA journal_mode=wal; CREATE TABLE t(x); INSERT INTO t VALUES(7)")
        .unwrap();
    assert_eq!(go(d, &["a.db", "SELECT x FROM t"]), ok("7\n"));
    assert_eq!(
        go(d, &["a.db", "INSERT INTO t VALUES(8); SELECT x FROM t"]),
        ok("7\n8\n")
    );
}

/// Copies taken in the middle of a transaction look like the aftermath of a crash.
#[test]
fn interrupted_transactions_are_not_visible() {
    let d = tmp();
    let d = d.path();
    let other = Connection::open(d.join("a.db")).unwrap();
    other
        .execute_batch(
            "CREATE TABLE t(x);
             INSERT INTO t WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500)
             SELECT hex(zeroblob(300)) FROM n;
             PRAGMA cache_size=2; BEGIN; UPDATE t SET x='lost'",
        )
        .unwrap();
    std::fs::copy(d.join("a.db"), d.join("b.db")).unwrap();
    std::fs::copy(d.join("a.db-journal"), d.join("b.db-journal")).unwrap();
    let sql = "SELECT count(*), sum(x = 'lost') FROM t";
    assert_eq!(go(d, &["b.db", sql]), ok("500\t0\n"));
}

/// A log without its shared-memory index, as left by a crash or a copy.
#[test]
fn an_orphaned_log_is_read() {
    let d = tmp();
    let d = d.path();
    let other = Connection::open(d.join("a.db")).unwrap();
    other
        .execute_batch("PRAGMA journal_mode=wal; CREATE TABLE t(x); INSERT INTO t VALUES(7)")
        .unwrap();
    std::fs::copy(d.join("a.db"), d.join("b.db")).unwrap();
    std::fs::copy(d.join("a.db-wal"), d.join("b.db-wal")).unwrap();
    assert_eq!(go(d, &["b.db", "SELECT x FROM t"]), ok("7\n"));
}

#[test]
fn double_quoted_text_is_never_a_string() {
    let d = tmp();
    assert_eq!(
        go(d.path(), &[":memory:", "SELECT \"abc\""]),
        err("not found")
    );
}

#[test]
fn dates_ignore_the_local_time_zone() {
    let d = tmp();
    let sql = "SELECT datetime(0,'unixepoch','localtime')";
    let o = cmd(d.path(), &[":memory:", sql])
        .env("TZ", "Asia/Tokyo")
        .output()
        .unwrap();
    assert_eq!(parts(o), ok("1970-01-01 00:00:00\n"));
}

#[test]
fn completions_name_this_binary() {
    let d = tmp();
    for sh in ["bash", "zsh", "fish"] {
        let (code, out, _) = go(d.path(), &["--completions", sh]);
        assert!(code == 0 && out.contains("hsqlite") && !out.contains("bsqlite"));
    }
}

/// Databases written by either tool are readable by the other.
#[test]
#[ignore = "needs HEME_BLOOD_BIN, a directory with the Blood binaries"]
fn files_are_interchangeable_with_blood() {
    let blood = Path::new(&std::env::var_os("HEME_BLOOD_BIN").unwrap()).join("bsqlite");
    let d = tmp();
    let d = d.path();
    let make = "CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT, c REAL); CREATE INDEX i ON t(b);
        INSERT INTO t WITH n(x) AS (VALUES(1),(2),(3),(4),(5),(6),(7),(8),(9))
        SELECT NULL, 'v'||(p.x*q.x), p.x/7.0 FROM n p, n q, n r;
        UPDATE t SET c=NULL WHERE a%5=0; DELETE FROM t WHERE a%7=0";
    let read = "SELECT * FROM t; SELECT a FROM t WHERE b='v12'; PRAGMA integrity_check";
    let ours = Path::new(env!("CARGO_BIN_EXE_hsqlite"));
    let mut answers = vec![];
    for (writer, db) in [(blood.as_path(), "blood.db"), (ours, "heme.db")] {
        for (bin, sql) in [(writer, make), (blood.as_path(), read), (ours, read)] {
            let o = Command::new(bin)
                .args([db, sql])
                .current_dir(d)
                .output()
                .unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            answers.push(o.stdout);
        }
    }
    assert!(
        answers[1].len() > 5000
            && answers[1..]
                .iter()
                .filter(|a| !a.is_empty())
                .all(|a| *a == answers[1])
    );
}

/// Every combination of standard descriptors.
const CLOSED: [&str; 7] = ["0", "1", "2", "01", "02", "12", "012"];

/// Runs the tool with the descriptors in `closed` closed from the start.
fn run_closed(dir: &Path, closed: &str, args: &[&str]) -> Output {
    run_redirected(dir, closed.chars().map(|fd| format!(" {fd}>&-")), args)
}

/// Runs the tool with the descriptors in `fds` open in the wrong direction only.
fn run_unusable(dir: &Path, fds: &str, args: &[&str]) -> Output {
    let wrong = |fd| format!(" {fd}{}/dev/null", if fd == '0' { '>' } else { '<' });
    run_redirected(dir, fds.chars().map(wrong), args)
}

fn run_redirected(dir: &Path, redirects: impl Iterator<Item = String>, args: &[&str]) -> Output {
    let mut script = String::from("exec \"$0\" \"$@\"");
    script.extend(redirects);
    Command::new("/bin/sh")
        .args(["-c", &script, env!("CARGO_BIN_EXE_hsqlite")])
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn unusable_descriptors_fail_only_when_needed() {
    let d = tmp();
    let m = ":memory:";
    for c in CLOSED {
        let check = |args: &[&str], code: i32, out: &str, err: &str| {
            let o = parts(run_unusable(d.path(), c, args));
            let shown = |fd: char, s: &str| {
                if c.contains(fd) {
                    "".into()
                } else {
                    s.to_string()
                }
            };
            assert_eq!(
                o,
                (code, shown('1', out), shown('2', err)),
                "closed {c}: {args:?}"
            );
        };
        let lost = c.contains('1');
        let io = if lost { "hsqlite: i/o error\n" } else { "" };
        let version = concat!("hsqlite ", env!("CARGO_PKG_VERSION"), "\n");
        check(&[m, "SELECT 1"], lost.into(), "1\n", io);
        check(&["--version"], lost.into(), version, "");
        check(&[m, "CREATE TABLE t(x)"], 0, "", "");
        check(&[m, "SELECT x"], 1, "", "hsqlite: not found\n");
        let usage = "error: use help, version or completions on its own\n";
        check(&["--help", "x"], 2, "", usage);
        let help = run_unusable(d.path(), c, &["--help"]);
        assert_eq!(help.status.code(), Some(lost.into()));
        // Without an SQL operand the script is standard input.
        let gone = c.contains('0');
        let io = if gone { "hsqlite: i/o error\n" } else { "" };
        check(&[m], gone.into(), "", io);
    }
}

/// A database opened as descriptor 1 or 2 would be overwritten by output or error messages.
#[test]
fn closed_descriptors_never_damage_a_database() {
    let d = tmp();
    let d = d.path();
    for mode in ["delete", "wal"] {
        let db = format!("{mode}.db");
        let make = format!("PRAGMA journal_mode={mode}; CREATE TABLE t(x UNIQUE)");
        assert_eq!(go(d, &[&db, &make]).0, 0);
        for (i, c) in CLOSED.into_iter().enumerate() {
            let ok =
                format!("INSERT INTO t VALUES({i}); SELECT 'OUTPUT', printf('%*s', 70000, 'x')");
            let o = run_closed(d, c, &["--plan", &db, &ok]);
            assert_eq!(o.status.code(), Some(0), "closed {c}");
            let o = run_closed(d, c, &[&db, "INSERT INTO t VALUES(0)"]);
            assert_eq!(o.status.code(), Some(1), "closed {c}");
            let before = std::fs::read(d.join(&db)).unwrap();
            run_closed(
                d,
                c,
                &["--plan", &db, "SELECT 'OUTPUT' FROM t; SELECT missing"],
            );
            run_closed(d, c, &["--plan", &db, "SELECT 'OUTPUT' FROM t"]);
            assert!(std::fs::read(d.join(&db)).unwrap() == before, "closed {c}");
            let check = "PRAGMA integrity_check; SELECT count(*) FROM t";
            assert_eq!(go(d, &[&db, check]), ok_rows(i + 1), "closed {c}");
        }
    }
}
fn ok_rows(n: usize) -> (i32, String, String) {
    ok(&format!("ok\n{n}\n"))
}
