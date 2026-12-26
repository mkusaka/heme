//! The tests of Blood's `apps/bsqlite/main_tests.blood`, one for one: the argument shape, the exact
//! answer bytes, and exit codes 0 (ok or a reader that hung up), 1 (query or I/O failure) and 2
//! (usage). docs/tools/hsqlite.md lists the ones that cannot be carried over.
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// `kind` for the three `nums` rows with `score > 0.5`.
const KINDS_SQL: &str =
    "SELECT kind AS k, count(*) AS n FROM nums WHERE score > 0.5 GROUP BY kind ORDER BY kind";

/// A private directory with `t.db`, and a temporary directory that does not exist unless a test
/// creates it.
struct Env {
    root: tempfile::TempDir,
}

impl Env {
    fn empty() -> Env {
        Env {
            root: tempfile::tempdir().unwrap(),
        }
    }
    /// With Blood's `fixture_basic` as `t.db`.
    fn new() -> Env {
        let e = Env::empty();
        std::fs::write(e.at("t.db"), include_bytes!("fixtures/basic.db")).unwrap();
        e
    }
    fn at(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }
    fn exists(&self, name: &str) -> bool {
        self.at(name).exists()
    }
    fn make_tmp(&self) {
        std::fs::create_dir(self.at("tmp")).unwrap();
    }
    fn tmp_is_empty(&self) -> bool {
        std::fs::read_dir(self.at("tmp")).unwrap().next().is_none()
    }
    fn command<S: AsRef<OsStr>>(&self, args: &[S]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_hsqlite"));
        c.args(args)
            .current_dir(self.root.path())
            .env("TMPDIR", self.at("tmp"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    }
    fn run<S: AsRef<OsStr>>(&self, args: &[S]) -> Out {
        self.command(args).output().unwrap().into()
    }
    fn code(&self, args: &[&str]) -> i32 {
        self.run(args).code
    }
    fn feed(&self, args: &[&str], stdin: &[u8]) -> Out {
        let mut child = self.command(args).stdin(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(stdin).unwrap();
        child.wait_with_output().unwrap().into()
    }
    /// Exit code when nobody reads standard output.
    fn hung_up(&self, args: &[&str]) -> i32 {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        self.command(args)
            .stdout(writer)
            .status()
            .unwrap()
            .code()
            .unwrap()
    }
    /// Exit code when every write to standard output fails.
    fn unwritable(&self, args: &[&str]) -> i32 {
        let full = Path::new("/dev/full");
        let out = if full.exists() {
            std::fs::File::options().write(true).open(full)
        } else {
            // No full device here: a descriptor that is not open for writing fails as well.
            std::fs::File::open("/dev/null")
        };
        self.command(args)
            .stdout(out.unwrap())
            .status()
            .unwrap()
            .code()
            .unwrap()
    }
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl From<Output> for Out {
    fn from(o: Output) -> Out {
        Out {
            code: o.status.code().unwrap(),
            stdout: String::from_utf8(o.stdout).unwrap(),
            stderr: String::from_utf8(o.stderr).unwrap(),
        }
    }
}

impl Out {
    #[track_caller]
    fn is(&self, code: i32, stdout: &str, stderr: &str) {
        assert_eq!(
            (self.code, self.stdout.as_str(), self.stderr.as_str()),
            (code, stdout, stderr)
        );
    }
    /// A failure that names the tool and prints no partial answer.
    #[track_caller]
    fn failed(&self) {
        assert_eq!((self.code, self.stdout.as_str()), (1, ""));
        assert!(self.stderr.starts_with("hsqlite: "), "{}", self.stderr);
    }
}

#[test]
fn help_and_version_print_and_exit_0_and_a_broken_stdout_is_a_quiet_success() {
    let e = Env::empty();
    for flag in ["-h", "--help", "-V", "--version"] {
        assert_eq!(e.code(&[flag]), 0);
    }
    assert_eq!((e.hung_up(&["-h"]), e.hung_up(&["-V"])), (0, 0));
}

#[test]
fn help_prints_the_user_facing_description_without_the_internal_switch_comment() {
    let e = Env::empty();
    for flag in ["-h", "--help", "--help-all"] {
        let o = e.run(&[flag]);
        assert_eq!((o.code, o.stderr.as_str()), (0, ""));
        let first = "Run a SQL script against a SQLite database or :memory:.\n";
        assert!(o.stdout.starts_with(first), "{}", o.stdout);
        assert!(o.stdout.contains("Usage: hsqlite [OPTIONS] <DB> [SQL]"));
        assert!(!o.stdout.contains("counts, not bools"));
        assert!(!o.stdout.contains("parser total"));
    }
}

#[test]
fn a_failed_help_or_version_write_is_an_io_failure() {
    let e = Env::empty();
    assert_eq!((e.unwritable(&["-h"]), e.unwritable(&["-V"])), (1, 1));
}

#[test]
fn duplicate_malformed_and_unknown_flags_and_missing_or_extra_operands_are_usage() {
    let e = Env::new();
    let q = "SELECT * FROM empty";
    for args in [
        &["-hX"][..],
        &["-Vx"],
        &["--help", "--unknown"],
        &["--version", "--plan=1"],
        &[],
        &["--header=true", "t.db", q],
        &["--plan=1", "t.db", q],
        &["--bogus", "t.db", q],
        &["--header", "--header", "t.db", q],
        &["--plan", "--plan", "t.db", q],
        &["t.db", q, "extra"],
        &["t.db", q, "and", "more"],
    ] {
        assert_eq!(e.code(args), 2, "{args:?}");
    }
}

#[test]
fn empty_stdin_and_empty_sql_are_silent_and_do_not_create_a_database() {
    let e = Env::empty();
    for args in [
        &["t.db"][..],
        &["--header", "t.db"],
        &["t.db", ""],
        &["t.db", "  \n"],
    ] {
        e.run(args).is(0, "", "");
    }
    assert!(!e.exists("t.db") && !e.exists("t.db-wal"));
}

#[test]
fn each_memory_script_gets_a_fresh_private_database() {
    let e = Env::empty();
    let sql = "BEGIN; CREATE TABLE t(x); INSERT INTO t VALUES (37); COMMIT; SELECT x FROM t;";
    e.run(&[":memory:", sql]).is(0, "37\n", "");
    assert!(!e.exists(":memory:"));
    let sql = b"PRAGMA journal_mode; SELECT count(*) FROM sqlite_master WHERE name='t';";
    e.feed(&[":memory:"], sql).is(0, "memory\n0\n", "");
}

#[test]
fn two_positionals_run_one_query_and_double_dash_keeps_them_positional() {
    let e = Env::new();
    assert_eq!(e.code(&["t.db", "SELECT * FROM empty"]), 0);
    assert_eq!(e.code(&["--", "t.db", "SELECT * FROM empty"]), 0);
}

#[test]
fn a_query_error_and_an_unreadable_database_exit_1() {
    let e = Env::new();
    assert_eq!(e.code(&["t.db", "SELECT"]), 1);
    assert_eq!(e.code(&["missing.db", "SELECT * FROM empty"]), 1);
}

#[test]
fn plan_writes_exactly_one_plan_line_to_stderr_and_nothing_to_stdout() {
    let o = Env::new().run(&["--plan", "t.db", "SELECT * FROM empty"]);
    o.is(0, "", "plan: full table scan\n");
}

#[test]
fn plan_stays_silent_on_empty_scripts_without_opening_the_database() {
    let e = Env::empty();
    e.run(&["--plan", "t.db"]).is(0, "", "");
    e.feed(&["--plan", "t.db"], b"-- comment from stdin\n")
        .is(0, "", "");
    for args in [
        &["--plan", "t.db", ""][..],
        &["--plan", "t.db", "  \t\r\n"],
        &["--plan", "--", "t.db", "-- comment only"],
        &["--plan", "t.db", "/* block comment */"],
        &["--plan", "t.db", " ; -- note\n /* c */ ; "],
    ] {
        e.run(args).is(0, "", "");
    }
    assert!(!e.exists("t.db") && !e.exists("t.db-wal"));

    let e = Env::new();
    let plan = "plan: constant row (no FROM)\n";
    for (sql, out) in [
        ("/* lead */ ; SELECT 1", "1\n"),
        ("SELECT 1 WHERE 0", ""),
        ("CREATE TABLE ptest(x INT)", ""),
        ("SELECT 1; -- done ; ", "1\n"),
    ] {
        e.run(&["--plan", "t.db", sql]).is(0, out, plan);
    }
}

#[test]
fn a_multi_row_answer_reaches_stdout_byte_for_byte() {
    let e = Env::new();
    e.run(&["t.db", KINDS_SQL]).is(0, "1\t1\n3\t1\n4\t1\n", "");
    e.run(&["t.db", "SELECT 'a'; SELECT 'b'"])
        .is(0, "a\nb\n", "");
}

#[test]
fn a_normal_answer_goes_from_memory_to_stdout_and_never_touches_the_temp_directory() {
    let e = Env::new();
    let o = e.run(&["--header", "t.db", KINDS_SQL]);
    o.is(0, "k\tn\n1\t1\n3\t1\n4\t1\n", "");
    assert!(!e.exists("tmp"));
}

/// Two columns of 40,000 bytes each, past the 64 KiB block.
fn spilling() -> (String, String) {
    let part = "x".repeat(40_000);
    (
        format!("SELECT '{part}', '{part}'"),
        format!("{part}\t{part}\n"),
    )
}

#[test]
fn an_answer_past_64_kib_spills_under_the_temp_directory_and_replays_byte_for_byte() {
    let (sql, answer) = spilling();
    let e = Env::new();
    e.make_tmp();
    e.run(&["t.db", &sql]).is(0, &answer, "");
    assert!(e.tmp_is_empty());
    let e = Env::new();
    e.run(&["t.db", &sql]).is(1, "", "hsqlite: i/o error\n");
}

#[test]
fn header_puts_the_column_names_first() {
    let e = Env::new();
    let o = e.run(&["--header", "t.db", KINDS_SQL]);
    o.is(0, "k\tn\n1\t1\n3\t1\n4\t1\n", "");
    let o = e.run(&["--header", "--", "t.db", "SELECT 'x' AS c"]);
    o.is(0, "c\nx\n", "");
}

#[test]
fn with_no_sql_operand_the_script_is_read_from_stdin() {
    let e = Env::new();
    let sql = b"SELECT kind FROM nums WHERE score > 0.5 ORDER BY kind;\nSELECT 'done';\n";
    e.feed(&["t.db"], sql).is(0, "1\n3\n4\ndone\n", "");
    e.feed(&["--header", "t.db"], b"SELECT 'x' AS c")
        .is(0, "c\nx\n", "");
}

#[test]
fn sql_that_is_not_utf8_or_carries_a_nul_is_usage_and_exits_2() {
    let e = Env::new();
    for sql in [&b"SELECT '\xff'"[..], b"SELECT 1\x00; SELECT 2"] {
        e.feed(&["t.db"], sql).is(2, "", "hsqlite: usage error\n");
    }
}

#[test]
fn a_sql_or_runtime_failure_exits_1_says_why_and_prints_no_partial_answer() {
    let e = Env::new();
    e.run(&["t.db", "SELECT 'early'; SELECT * FROM missing_table"])
        .failed();
    e.run(&["missing.db", KINDS_SQL]).failed();
}

#[test]
fn a_broken_stdout_ends_a_query_quietly_and_a_full_one_is_an_io_failure() {
    let e = Env::new();
    assert_eq!(e.hung_up(&["t.db", KINDS_SQL]), 0);
    assert_eq!(e.unwritable(&["t.db", KINDS_SQL]), 1);
}

#[test]
fn an_answer_of_up_to_64_kib_ending_in_a_number_never_needs_the_temp_directory() {
    let e = Env::new();
    // The second answer is exactly 65,536 bytes.
    for (n, last) in [(65_510, "1"), (65_532, "12")] {
        let x = "x".repeat(n);
        let o = e.run(&["t.db", &format!("SELECT '{x}', {last}")]);
        o.is(0, &format!("{x}\t{last}\n"), "");
    }
    assert!(!e.exists("tmp"));
}

#[test]
fn engine_usage_from_sql_semantics_exits_1_not_the_clis_usage_2() {
    let e = Env::new();
    for sql in ["INSERT INTO t SELECT 1, 2", "SELECT ?", "SELECT ?1"] {
        e.run(&["t.db", sql]).failed();
    }
}

#[test]
fn a_spilled_answer_to_a_broken_stdout_is_a_quiet_success_that_leaves_nothing_behind() {
    let e = Env::new();
    e.make_tmp();
    assert_eq!(e.hung_up(&["t.db", &spilling().0]), 0);
    assert!(e.tmp_is_empty());
}

#[test]
fn a_repeated_flag_is_refused_once_with_the_standard_duplicate_block() {
    let o = Env::empty().run(&["--header", "--header", "t.db", "SELECT 1"]);
    assert_eq!((o.code, o.stdout.as_str()), (2, ""));
    let head = "error: the argument '--header' cannot be used multiple times";
    assert!(o.stderr.starts_with(head), "{}", o.stderr);
}

#[test]
fn entry_fails_closed_on_non_utf8_argv_before_creating_a_replacement_character_database() {
    use std::os::unix::ffi::OsStringExt;
    let e = Env::empty();
    let db = OsString::from_vec(b"db-\xff.sqlite".to_vec());
    let sql = OsString::from("CREATE TABLE t(x INT);");
    for (args, n) in [
        (vec![db.clone(), sql.clone()], 1),
        (vec!["--help".into(), db.clone()], 2),
        (vec!["--".into(), db, sql], 2),
    ] {
        let o = e.run(&args);
        assert_eq!(o.code, 2);
        assert!(!e.exists("db-\u{fffd}.sqlite"));
        let why = format!("argument {n} is not valid UTF-8");
        assert!(o.stderr.contains(&why), "{}", o.stderr);
        assert!(!o.stderr.contains('\u{fffd}'));
    }
}

#[test]
fn an_exact_65536_byte_select_followed_by_a_0_byte_dml_statement_needs_no_temp_dir() {
    let e = Env::new();
    let x = "x".repeat(65_533);
    let sql = format!("SELECT '{x}', 1; INSERT INTO empty VALUES (1, 2);");
    let o = e.run(&["t.db", &sql]);
    assert_eq!((o.code, o.stdout.len(), o.stderr.as_str()), (0, 65_536, ""));
    assert!(!e.exists("tmp"));
}

#[test]
fn read_only_batches_allow_begin_and_savepoint_without_taking_a_writer_lease() {
    let e = Env::new();
    // An open read transaction, so that any attempt to write is refused.
    let held = rusqlite::Connection::open(e.at("t.db")).unwrap();
    held.execute_batch("BEGIN").unwrap();
    let n: i64 = held
        .query_row("SELECT count(*) FROM nums", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 4);
    for sql in [
        "BEGIN; SELECT count(*) FROM nums; COMMIT;",
        "BEGIN DEFERRED; SAVEPOINT s1; SELECT count(*) FROM nums; ROLLBACK TO s1; RELEASE s1; COMMIT;",
        "SAVEPOINT s1; SELECT count(*) FROM nums; RELEASE s1;",
    ] {
        e.run(&["t.db", sql]).is(0, "4\n", "");
    }
    let sql = "BEGIN IMMEDIATE; SELECT count(*) FROM nums; COMMIT;";
    e.run(&["t.db", sql]).failed();
}
