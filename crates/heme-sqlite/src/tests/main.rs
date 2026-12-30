//! `apps/bsqlite/main_tests.blood`.
use crate::*;

/// Seed a rollback-mode database at `/t.db` with the tables and `nums` rows the CLI tests query.
/// `MemFs` starts with only the roots, so there is no temp directory: an answer under 64 KiB must
/// never need one.
pub(crate) fn mem_db() -> Result<(), crate::engine::Error> {
let db: crate::engine::Database = crate::engine::Database::open_writer("/t.db", "/")?;
let mut db_scope = Scoped::new(db, crate::engine::Database::close);
let db = &mut *db_scope;
let sql: Str = Str::lit("    BEGIN;
    CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT, c REAL, d BLOB);
    CREATE TABLE empty(x INTEGER, y TEXT);
    CREATE TABLE nums(id INTEGER PRIMARY KEY, val INTEGER, score REAL, kind INTEGER);
    INSERT INTO nums VALUES (1, 10, 50.5, 3), (2, -4, 99.0, 4), (3, NULL, 0.0, 3), (4, 9223372036854775807, 1.0, 1);
    COMMIT;");
let _ = db.exec(&sql)?;
Ok(())
}

/// `n` copies of `x`, to size an answer against the 64 KiB block.
pub(crate) fn x_run(n: u64) -> Result<Str, Malformed> {
let bytes: Vec<u8> = vec![b'x'; n as usize];
bytes_to_str(&bytes)
}

/// `kind` for the three `nums` rows with `score > 0.5`, pinned against real `sqlite3`.
pub(crate) const KINDS_SQL: &str = "SELECT kind AS k, count(*) AS n FROM nums WHERE score > 0.5 GROUP BY kind ORDER BY kind";

#[test]
fn help_and_version_print_and_exit_0_and_a_broken_stdout_is_a_quiet_success() {
rt::testing::check(|| {
{
let _layer_1 = rt::sys::MemFs::provide();
let _layer_2 = rt::sys::env::Test::provide();
let _layer_3 = rt::sys::stdio::Null::provide();
let _layer_4 = rt::sys::clock::Fixed::provide();
let _layer_5 = rt::sys::random::Fixed::provide();

assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--help")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
}
{
let _layer_7 = rt::sys::MemFs::provide();
let _layer_8 = rt::sys::env::Test::provide();
let _layer_9 = rt::sys::stdio::Capture::provide();
let _layer_10 = rt::sys::clock::Fixed::provide();
let _layer_11 = rt::sys::random::Fixed::provide();

for &flag in ["-V", "--version"].iter() {
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![rt::owned(&flag)]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&"hsqlite ", &VERSION_TRIPLE, &"\n"]));
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
}
}
{
let _layer_12 = rt::sys::MemFs::provide();
let _layer_13 = rt::sys::env::Test::provide();
let _layer_14 = rt::sys::stdio::BrokenPipe::provide();
let _layer_15 = rt::sys::clock::Fixed::provide();
let _layer_16 = rt::sys::random::Fixed::provide();

assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
Ok(())
}
});
}

#[test]
fn help_prints_the_user_facing_description_without_the_internal_switch_comment() {
rt::testing::check(|| {
{
let _layer_18 = rt::sys::MemFs::provide();
let _layer_19 = rt::sys::env::Test::provide();
let _layer_20 = rt::sys::stdio::Capture::provide();
let _layer_21 = rt::sys::clock::Fixed::provide();
let _layer_22 = rt::sys::random::Fixed::provide();

let flags: Vec<Str> = vec![Str::lit("-h"), Str::lit("--help"), Str::lit("--help-all")];
for flag in flags.iter() {
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![rt::owned(&flag)]), 0);
let out: Str = rt::sys::stdio::Capture::stdout_text()?;
assert!(out.starts_with("Run a SQL script against a SQLite database or :memory:.\n"));
assert!(out.contains("Usage: hsqlite [OPTIONS] <DB> [SQL]"));
assert!(!out.contains("counts, not bools"));
assert!(!out.contains("parser total"));
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
}
Ok(())
}
});
}

#[test]
fn a_failed_help_or_version_write_is_an_i_o_failure() {
rt::testing::check(|| {
{
let _layer_23 = rt::sys::MemFs::provide();
let _layer_24 = rt::sys::env::Test::provide();
let _layer_25 = rt::sys::stdio::Full::provide();
let _layer_26 = rt::sys::clock::Fixed::provide();
let _layer_27 = rt::sys::random::Fixed::provide();

assert_eq!(exec_words(&vec![Str::lit("-h")]), 1);
assert_eq!(exec_words(&vec![Str::lit("-V")]), 1);
Ok(())
}
});
}

#[test]
fn duplicate_malformed_and_unknown_flags_and_missing_or_extra_operands_are_usage() {
rt::testing::check(|| {
{
let _layer_28 = rt::sys::MemFs::provide();
let _layer_29 = rt::sys::env::Test::provide();
let _layer_30 = rt::sys::stdio::Null::provide();
let _layer_31 = rt::sys::clock::Fixed::provide();
let _layer_32 = rt::sys::random::Fixed::provide();

mem_db()?;
let no_words: Vec<Str> = Vec::new();
assert_eq!(exec_words(&vec![Str::lit("-hX")]), 2);
assert_eq!(exec_words(&vec![Str::lit("-Vx")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--help"), Str::lit("--unknown")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--version"), Str::lit("--plan=1")]), 2);
assert_eq!(exec_words(&no_words), 2);
assert_eq!(exec_words(&vec![Str::lit("--header=true"), Str::lit("/t.db"), Str::lit("SELECT * FROM empty")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--plan=1"), Str::lit("/t.db"), Str::lit("SELECT * FROM empty")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--bogus"), Str::lit("/t.db"), Str::lit("SELECT * FROM empty")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--header"), Str::lit("--header"), Str::lit("/t.db"), Str::lit("SELECT * FROM empty")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("--plan"), Str::lit("/t.db"), Str::lit("SELECT * FROM empty")]), 2);
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("SELECT * FROM empty"), Str::lit("extra")]), 2);
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("SELECT * FROM empty"), Str::lit("and"), Str::lit("more")]), 2);
Ok(())
}
});
}

#[test]
fn empty_stdin_and_empty_sql_are_silent_and_do_not_create_a_database() {
rt::testing::check(|| {
{
let _layer_33 = rt::sys::MemFs::provide();
let _layer_34 = rt::sys::env::Test::provide();
let _layer_35 = rt::sys::stdio::Capture::provide();
let _layer_36 = rt::sys::clock::Fixed::provide();
let _layer_37 = rt::sys::random::Fixed::provide();

assert_eq!(exec_words(&vec![Str::lit("/t.db")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--header"), Str::lit("/t.db")]), 0);
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::new()]), 0);
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("  \n")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
assert!(!rt::sys::fs::exists("/t.db")?);
assert!(!rt::sys::fs::exists("/t.db-wal")?);
Ok(())
}
});
}

#[test]
fn each_memory_script_gets_a_fresh_private_database() {
rt::testing::check(|| {
{
let _layer_38 = rt::sys::MemFs::provide();
let _layer_39 = rt::sys::env::Test::provide();
let _layer_40 = rt::sys::stdio::Capture::provide();
let _layer_41 = rt::sys::clock::Fixed::provide();
let _layer_42 = rt::sys::random::Fixed::provide();

let sql = "BEGIN; CREATE TABLE t(x); INSERT INTO t VALUES (37); COMMIT; SELECT x FROM t;";
assert_eq!(exec_words(&vec![Str::lit(":memory:"), rt::owned(&sql)]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "37\n");
assert!(!rt::sys::fs::exists(":memory:")?);
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::feed_text("PRAGMA journal_mode; SELECT count(*) FROM sqlite_master WHERE name='t';");
assert_eq!(exec_words(&vec![Str::lit(":memory:")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "memory\n0\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
Ok(())
}
});
}

#[test]
fn sql_dates_use_the_time_each_run_starts() {
rt::testing::check(|| {
{
let _layer_43 = rt::sys::MemFs::provide();
let _layer_44 = rt::sys::env::Test::provide();
let _layer_45 = rt::sys::stdio::Capture::provide();
let _layer_46 = rt::sys::clock::Test::provide();
let _layer_47 = rt::sys::random::Fixed::provide();

// 2024-05-06 07:08:09 UTC
rt::sys::clock::Test::advance(rt::time::seconds(1_714_979_289));
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, at TEXT DEFAULT CURRENT_TIMESTAMP); INSERT INTO t(id) VALUES (1)")]), 0);
rt::sys::clock::Test::advance(rt::time::seconds(61));
// Each reading adds 5 seconds, so a second one in the same script would show.
rt::sys::clock::Test::set_step(rt::time::seconds(5));
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("INSERT INTO t(id) VALUES (2); SELECT at FROM t; SELECT datetime('now')")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "2024-05-06 07:08:09\n2024-05-06 07:09:10\n2024-05-06 07:09:10\n");
assert_eq!(rt::sys::clock::Test::reading(), 1_714_979_355_000_000_000);
Ok(())
}
});
}

#[test]
fn two_positionals_run_one_query_and_keeps_them_positional() {
rt::testing::check(|| {
{
let _layer_48 = rt::sys::MemFs::provide();
let _layer_49 = rt::sys::env::Test::provide();
let _layer_50 = rt::sys::stdio::Null::provide();
let _layer_51 = rt::sys::clock::Fixed::provide();
let _layer_52 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("SELECT * FROM empty")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--"), Str::lit("/t.db"), Str::lit("SELECT * FROM empty")]), 0);
Ok(())
}
});
}

#[test]
fn a_query_error_and_an_unreadable_database_exit_1() {
rt::testing::check(|| {
{
let _layer_53 = rt::sys::MemFs::provide();
let _layer_54 = rt::sys::env::Test::provide();
let _layer_55 = rt::sys::stdio::Null::provide();
let _layer_56 = rt::sys::clock::Fixed::provide();
let _layer_57 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("SELECT")]), 1);
assert_eq!(exec_words(&vec![Str::lit("/missing.db"), Str::lit("SELECT * FROM empty")]), 1);
Ok(())
}
});
}

#[test]
fn plan_writes_exactly_one_plan_line_to_stderr_and_nothing_to_stdout() {
rt::testing::check(|| {
{
let _layer_58 = rt::sys::MemFs::provide();
let _layer_59 = rt::sys::env::Test::provide();
let _layer_60 = rt::sys::stdio::Capture::provide();
let _layer_61 = rt::sys::clock::Fixed::provide();
let _layer_62 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db"), Str::lit("SELECT * FROM empty")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "plan: full table scan\n");
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
Ok(())
}
});
}

#[test]
fn plan_stays_silent_on_empty_comment_only_and_semicolon_only_scripts_without_opening_the_database() {
rt::testing::check(|| {
{
let _layer_63 = rt::sys::MemFs::provide();
let _layer_64 = rt::sys::env::Test::provide();
let _layer_65 = rt::sys::stdio::Capture::provide();
let _layer_66 = rt::sys::clock::Fixed::provide();
let _layer_67 = rt::sys::random::Fixed::provide();

assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db")]), 0);
rt::sys::stdio::Capture::feed_text("-- comment from stdin\n");
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db"), Str::new()]), 0);
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db"), Str::lit("  \t\r\n")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("--"), Str::lit("/t.db"), Str::lit("-- comment only")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db"), Str::lit("/* block comment */")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db"), Str::lit(" ; -- note\n /* c */ ; ")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
assert!(!rt::sys::fs::exists("/t.db")?);
assert!(!rt::sys::fs::exists("/t.db-wal")?);
}
{
let _layer_68 = rt::sys::MemFs::provide();
let _layer_69 = rt::sys::env::Test::provide();
let _layer_70 = rt::sys::stdio::Capture::provide();
let _layer_71 = rt::sys::clock::Fixed::provide();
let _layer_72 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db"), Str::lit("/* lead */ ; SELECT 1")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "1\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "plan: constant row (no FROM)\n");
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db"), Str::lit("SELECT 1 WHERE 0")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "plan: constant row (no FROM)\n");
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db"), Str::lit("CREATE TABLE ptest(x INT)")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "plan: constant row (no FROM)\n");
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("--plan"), Str::lit("/t.db"), Str::lit("SELECT 1; -- done ; ")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "1\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "plan: constant row (no FROM)\n");
Ok(())
}
});
}

#[test]
fn a_multi_row_answer_reaches_stdout_through_stdio_byte_for_byte_and_its_stage_leaves_nothing_behind() {
rt::testing::check(|| {
{
let _layer_73 = rt::sys::MemFs::provide();
let _layer_74 = rt::sys::env::Test::provide();
let _layer_75 = rt::sys::stdio::Capture::provide();
let _layer_76 = rt::sys::clock::Fixed::provide();
let _layer_77 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::from(KINDS_SQL)]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "1\t1\n3\t1\n4\t1\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("SELECT 'a'; SELECT 'b'")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "a\nb\n");
Ok(())
}
});
}

#[test]
fn a_normal_answer_goes_from_memory_to_stdout_and_never_touches_the_temp_directory() {
rt::testing::check(|| {
{
let _layer_78 = rt::sys::MemFs::provide();
let _layer_79 = rt::sys::env::Test::provide();
let _layer_80 = rt::sys::stdio::Capture::provide();
let _layer_81 = rt::sys::clock::Fixed::provide();
let _layer_82 = rt::sys::random::Fixed::provide();

mem_db()?;
let tmp: Str = rt::sys::temp_dir();
assert!(!rt::sys::fs::exists(&tmp)?);
assert_eq!(exec_words(&vec![Str::lit("--header"), Str::lit("/t.db"), Str::from(KINDS_SQL)]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "k\tn\n1\t1\n3\t1\n4\t1\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
assert!(!rt::sys::fs::exists(&tmp)?);
Ok(())
}
});
}

#[test]
fn an_answer_past_64_kib_spills_under_the_temp_directory_and_replays_byte_for_byte() {
rt::testing::check(|| {
// Two 40,000-byte columns: past the 64 KiB block, so the answer spills.
let part: Str = x_run(40_000)?;
let sql: Str = rt::text(&[&"SELECT '", &part, &"', '", &part, &"'"]);
{
let _layer_83 = rt::sys::MemFs::provide();
let _layer_84 = rt::sys::env::Test::provide();
let _layer_85 = rt::sys::stdio::Capture::provide();
let _layer_86 = rt::sys::clock::Fixed::provide();
let _layer_87 = rt::sys::random::Fixed::provide();

mem_db()?;
let tmp: Str = rt::sys::temp_dir();
rt::sys::fs::make_dir_all(&tmp)?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), sql.clone()]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&part, &"\t", &part, &"\n"]));
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
assert_eq!(rt::sys::fs::list(&tmp)?.len() as u64, 0);
}
{
let _layer_88 = rt::sys::MemFs::provide();
let _layer_89 = rt::sys::env::Test::provide();
let _layer_90 = rt::sys::stdio::Capture::provide();
let _layer_91 = rt::sys::clock::Fixed::provide();
let _layer_92 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), sql.clone()]), 1);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "hsqlite: i/o error\n");
Ok(())
}
});
}

#[test]
fn header_puts_the_column_names_first() {
rt::testing::check(|| {
{
let _layer_93 = rt::sys::MemFs::provide();
let _layer_94 = rt::sys::env::Test::provide();
let _layer_95 = rt::sys::stdio::Capture::provide();
let _layer_96 = rt::sys::clock::Fixed::provide();
let _layer_97 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("--header"), Str::lit("/t.db"), Str::from(KINDS_SQL)]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "k\tn\n1\t1\n3\t1\n4\t1\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("--header"), Str::lit("--"), Str::lit("/t.db"), Str::lit("SELECT 'x' AS c")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "c\nx\n");
Ok(())
}
});
}

#[test]
fn with_no_sql_operand_the_script_is_read_from_stdin() {
rt::testing::check(|| {
{
let _layer_98 = rt::sys::MemFs::provide();
let _layer_99 = rt::sys::env::Test::provide();
let _layer_100 = rt::sys::stdio::Capture::provide();
let _layer_101 = rt::sys::clock::Fixed::provide();
let _layer_102 = rt::sys::random::Fixed::provide();

mem_db()?;
rt::sys::stdio::Capture::feed_text("SELECT kind FROM nums WHERE score > 0.5 ORDER BY kind;\nSELECT 'done';\n");
assert_eq!(exec_words(&vec![Str::lit("/t.db")]), 0);
assert_eq!(rt::sys::stdio::Capture::stdin_left(), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "1\n3\n4\ndone\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
}
{
let _layer_103 = rt::sys::MemFs::provide();
let _layer_104 = rt::sys::env::Test::provide();
let _layer_105 = rt::sys::stdio::Capture::provide();
let _layer_106 = rt::sys::clock::Fixed::provide();
let _layer_107 = rt::sys::random::Fixed::provide();

mem_db()?;
rt::sys::stdio::Capture::feed_text("SELECT 'x' AS c");
assert_eq!(exec_words(&vec![Str::lit("--header"), Str::lit("/t.db")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "c\nx\n");
Ok(())
}
});
}

#[test]
fn sql_that_is_not_utf_8_or_carries_a_nul_is_usage_and_exits_2() {
rt::testing::check(|| {
{
let _layer_108 = rt::sys::MemFs::provide();
let _layer_109 = rt::sys::env::Test::provide();
let _layer_110 = rt::sys::stdio::Capture::provide();
let _layer_111 = rt::sys::clock::Fixed::provide();
let _layer_112 = rt::sys::random::Fixed::provide();

mem_db()?;
rt::sys::stdio::Capture::feed(b"SELECT '\xff'");
assert_eq!(exec_words(&vec![Str::lit("/t.db")]), 2);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "hsqlite: usage error\n");
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
}
{
let _layer_113 = rt::sys::MemFs::provide();
let _layer_114 = rt::sys::env::Test::provide();
let _layer_115 = rt::sys::stdio::Capture::provide();
let _layer_116 = rt::sys::clock::Fixed::provide();
let _layer_117 = rt::sys::random::Fixed::provide();

mem_db()?;
rt::sys::stdio::Capture::feed(b"SELECT 1\x00; SELECT 2");
assert_eq!(exec_words(&vec![Str::lit("/t.db")]), 2);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "hsqlite: usage error\n");
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
Ok(())
}
});
}

#[test]
fn a_sql_or_runtime_failure_exits_1_says_why_on_stderr_and_prints_no_partial_answer() {
rt::testing::check(|| {
{
let _layer_118 = rt::sys::MemFs::provide();
let _layer_119 = rt::sys::env::Test::provide();
let _layer_120 = rt::sys::stdio::Capture::provide();
let _layer_121 = rt::sys::clock::Fixed::provide();
let _layer_122 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("SELECT 'early'; SELECT * FROM missing_table")]), 1);
assert!(rt::sys::stdio::Capture::stderr_text()?.starts_with("hsqlite: "));
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("/missing.db"), Str::from(KINDS_SQL)]), 1);
assert!(rt::sys::stdio::Capture::stderr_text()?.starts_with("hsqlite: "));
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
Ok(())
}
});
}

#[test]
fn a_broken_stdout_ends_a_query_quietly_and_a_full_one_is_an_i_o_failure() {
rt::testing::check(|| {
{
let _layer_123 = rt::sys::MemFs::provide();
let _layer_124 = rt::sys::env::Test::provide();
let _layer_125 = rt::sys::stdio::BrokenPipe::provide();
let _layer_126 = rt::sys::clock::Fixed::provide();
let _layer_127 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::from(KINDS_SQL)]), 0);
}
{
let _layer_128 = rt::sys::MemFs::provide();
let _layer_129 = rt::sys::env::Test::provide();
let _layer_130 = rt::sys::stdio::Full::provide();
let _layer_131 = rt::sys::clock::Fixed::provide();
let _layer_132 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::from(KINDS_SQL)]), 1);
Ok(())
}
});
}

#[test]
fn an_answer_of_up_to_64_kib_ending_in_a_number_never_needs_the_temp_directory() {
rt::testing::check(|| {
// 65,510 + tab + `1` + newline = 65,513 bytes; 65,532 + tab + `12` + newline = 65,536.
let near: Str = x_run(65_510)?;
let full: Str = x_run(65_532)?;
{
let _layer_133 = rt::sys::MemFs::provide();
let _layer_134 = rt::sys::env::Test::provide();
let _layer_135 = rt::sys::stdio::Capture::provide();
let _layer_136 = rt::sys::clock::Fixed::provide();
let _layer_137 = rt::sys::random::Fixed::provide();

mem_db()?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), rt::text(&[&"SELECT '", &near, &"', 1"])]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&near, &"\t1\n"]));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("/t.db"), rt::text(&[&"SELECT '", &full, &"', 12"])]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&full, &"\t12\n"]));
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
assert!(!rt::sys::fs::exists(&rt::sys::temp_dir())?);
Ok(())
}
});
}

#[test]
fn engine_usage_from_sql_semantics_exits_1_not_the_cli_s_usage_2() {
rt::testing::check(|| {
{
let _layer_139 = rt::sys::MemFs::provide();
let _layer_140 = rt::sys::env::Test::provide();
let _layer_141 = rt::sys::stdio::Capture::provide();
let _layer_142 = rt::sys::clock::Fixed::provide();
let _layer_143 = rt::sys::random::Fixed::provide();

mem_db()?;
for &sql in ["INSERT INTO t SELECT 1, 2", "SELECT ?", "SELECT ?1"].iter() {
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_words(&vec![Str::lit("/t.db"), rt::owned(&sql)]), 1);
assert!(rt::sys::stdio::Capture::stderr_text()?.starts_with("hsqlite: "));
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
}
Ok(())
}
});
}

#[test]
fn a_spilled_answer_to_a_broken_stdout_is_a_quiet_success_that_leaves_nothing_behind() {
rt::testing::check(|| {
let part: Str = x_run(40_000)?;
{
let _layer_144 = rt::sys::MemFs::provide();
let _layer_145 = rt::sys::env::Test::provide();
let _layer_146 = rt::sys::stdio::BrokenPipe::provide();
let _layer_147 = rt::sys::clock::Fixed::provide();
let _layer_148 = rt::sys::random::Fixed::provide();

mem_db()?;
let tmp: Str = rt::sys::temp_dir();
rt::sys::fs::make_dir_all(&tmp)?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), rt::text(&[&"SELECT '", &part, &"', '", &part, &"'"])]), 0);
assert_eq!(rt::sys::fs::list(&tmp)?.len() as u64, 0);
Ok(())
}
});
}

#[test]
fn a_repeated_flag_is_refused_once_with_the_standard_duplicate_block() {
rt::testing::check(|| {
{
let _layer_149 = rt::sys::MemFs::provide();
let _layer_150 = rt::sys::env::Test::provide();
let _layer_151 = rt::sys::stdio::Capture::provide();
let _layer_152 = rt::sys::clock::Fixed::provide();
let _layer_153 = rt::sys::random::Fixed::provide();

assert_eq!(exec_words(&vec![Str::lit("--header"), Str::lit("--header"), Str::lit("/t.db"), Str::lit("SELECT 1")]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.starts_with("error: the argument '--header' cannot be used multiple times"));
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
Ok(())
}
});
}

#[test]
fn the_public_typed_and_descriptor_apis_agree_on_binary_binds_and_descriptor_ownership() {
rt::testing::check(|| {
{
let _layer_157 = rt::sys::MemFs::provide();

mem_db()?;
let db: crate::engine::Database = crate::engine::Database::open("/t.db")?;
let mut db_scope = Scoped::new(db, crate::engine::Database::close);
let db = &mut *db_scope;
let raw: i32 = rt::os::into_raw(rt::sys::fs::open("/rows", OpenHow::CreateNew)?);
let end_154__ = 'defer_154: {
let mut bytes: Vec<u8> = Vec::new();
for _ in 0..70_000u64 {
bytes.push(0x41);
}
bytes[12] = 0;
let params: Vec<crate::engine::OwnedVal> = vec![crate::engine::OwnedVal::Blob(bytes)];
let sql: Str = Str::lit("SELECT ? AS x, 'tail' AS y");
let typed: crate::engine::RowSet = match db.query_params(&sql, &params) { Ok(v) => v, Err(e) => break 'defer_154 Err(e.into()) };
assert_eq!(&*typed.columns[0].name, "x");
assert!(matches!(typed.cell(0, 0), Some(_)));
assert!(matches!(&typed.rows[0].vals[0], crate::engine::OwnedVal::Blob(b) if b.len() == 70_000));
let done: crate::engine::Outcome = match db.write_tsv_params(&sql, &params, true, raw) { Ok(v) => v, Err(e) => break 'defer_154 Err(e.into()) };
assert!(done.rows == 1 && done.peak_rows == 0);
let _ = match db.write_tsv("SELECT '!'", false, raw) { Ok(v) => v, Err(e) => break 'defer_154 Err(e.into()) };
let output: Vec<u8> = match rt::sys::fs::read("/rows") { Ok(v) => v, Err(e) => break 'defer_154 Err(e.into()) };
assert_eq!(output.len() as u64, 70_012);
assert!(&(&output)[..4] == b"x\ty\n");
assert_eq!(output[16], 0);
assert!(&(&output)[70_004..70_012] == b"\ttail\n!\n");
let failed: bool = match 'try_156: {
let _ = match db.write_tsv("SELECT 1", true, 99999) { Ok(v) => v, Err(e) => break 'try_156 Err(e) };
Ok(false)
} { Ok(v) => v, Err(e) => matches!(e, crate::engine::Error::Io), };
assert!(failed);
Ok(())
};
rt::sys::close_quiet(rt::os::from_raw(raw));
end_154__
}
});
}

#[test]
fn bsqlite_entry_fails_closed_on_non_utf_8_argv_via_env_test_before_creating_or_touching_u_fffd_sibling_db() {
rt::testing::check(|| {
// Read the host temp root before entering empty Env.Test so Windows uses the runner's
// TEMP directory instead of falling back to %SystemRoot%\Temp.
let tmp_base: Str = {
let _layer_158 = rt::sys::SystemEnv::provide();

rt::sys::temp_dir()
};
let flavor: PathFlavor = rt::path::host_flavor();
{
let _layer_159 = rt::sys::SystemFs::provide();
let _layer_160 = rt::sys::env::Test::provide();
let _layer_161 = rt::sys::stdio::Capture::provide();
let _layer_162 = rt::sys::clock::Fixed::provide();
let _layer_163 = rt::sys::random::Fixed::provide();

let td = rt::TempDir::new_in(&tmp_base, "bsqlite-raw-pf")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let fffd_db: Str = rt::path::join_in(flavor, &dir, "db-\u{FFFD}.sqlite");
let raw_prefix: Str = rt::path::join_in(flavor, &dir, "db-");
let mut raw_db: Bytes = Bytes::with_capacity(raw_prefix.len() + 8);
rt::push_bytes(&mut raw_db, raw_prefix.as_bytes());
rt::push_byte(&mut raw_db, 0xff);
rt::push_bytes(&mut raw_db, ".sqlite".as_bytes());
let mut sql_arg: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut sql_arg, "CREATE TABLE t(x INT);".as_bytes());
rt::sys::env::Test::push_arg_bytes(&raw_db);
rt::sys::env::Test::push_arg_bytes(&sql_arg);
let env_raw: Vec<Bytes> = rt::os::args_bytes();
assert_eq!(exec_raw_words(&env_raw), 2);
assert!(!rt::sys::fs::exists(&fffd_db)?);
let err: Str = rt::sys::stdio::Capture::stderr_text()?;
assert!(err.contains("argument 1 is not valid UTF-8") && !err.contains("\u{FFFD}"));
rt::sys::stdio::Capture::clear_stderr();
let mut help_arg: Bytes = Bytes::with_capacity(6);
rt::push_bytes(&mut help_arg, "--help".as_bytes());
assert_eq!(exec_raw_words(&[help_arg, rt::clone_vec(&raw_db)]), 2);
assert!(!rt::sys::fs::exists(&fffd_db)?);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("argument 2 is not valid UTF-8"));
rt::sys::stdio::Capture::clear_stderr();
let mut dd_arg: Bytes = Bytes::with_capacity(2);
rt::push_bytes(&mut dd_arg, "--".as_bytes());
assert_eq!(exec_raw_words(&[dd_arg, raw_db, sql_arg]), 2);
assert!(!rt::sys::fs::exists(&fffd_db)?);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains("argument 2 is not valid UTF-8"));
Ok(())
}
});
}

#[test]
fn an_exact_65536_byte_select_followed_by_a_0_byte_dml_statement_needs_no_temp_dir() {
rt::testing::check(|| {
let exact: Str = x_run(65_533)?;
{
let _layer_164 = rt::sys::MemFs::provide();
let _layer_165 = rt::sys::env::Test::provide();
let _layer_166 = rt::sys::stdio::Capture::provide();
let _layer_167 = rt::sys::clock::Fixed::provide();
let _layer_168 = rt::sys::random::Fixed::provide();

mem_db()?;
let script: Str = rt::text(&[&"SELECT '", &exact, &"', 1; INSERT INTO empty VALUES (1, 2);"]);
assert_eq!(exec_words(&vec![Str::lit("/t.db"), script]), 0);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 65_536);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
assert!(!rt::sys::fs::exists(&rt::sys::temp_dir())?);
Ok(())
}
});
}

#[test]
fn read_only_cli_batches_allow_begin_and_savepoint_without_taking_a_writer_lease() {
rt::testing::check(|| {
{
let _layer_169 = rt::sys::MemFs::provide();
let _layer_170 = rt::sys::env::Test::provide();
let _layer_171 = rt::sys::stdio::Capture::provide();
let _layer_172 = rt::sys::clock::Fixed::provide();
let _layer_173 = rt::sys::random::Fixed::provide();

mem_db()?;
// Hold a shared rollback-mode reader lock via an active read transaction so any write
// lease fails Busy (an idle rollback-mode Database releases its lock on POSIX).
let held: crate::engine::Database = crate::engine::Database::open("/t.db")?;
let mut held_scope = Scoped::new(held, crate::engine::Database::close);
let held = &mut *held_scope;
let _ = held.exec("BEGIN; SELECT count(*) FROM nums;")?;
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("BEGIN; SELECT count(*) FROM nums; COMMIT;")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "4\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("BEGIN DEFERRED; SAVEPOINT s1; SELECT count(*) FROM nums; ROLLBACK TO s1; RELEASE s1; COMMIT;")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "4\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("SAVEPOINT s1; SELECT count(*) FROM nums; RELEASE s1;")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "4\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
// BEGIN IMMEDIATE still requests a writer lease and refuses under the held reader lock.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("BEGIN IMMEDIATE; SELECT count(*) FROM nums; COMMIT;")]), 1);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
assert!(rt::sys::stdio::Capture::stderr_text()?.starts_with("hsqlite: "));
Ok(())
}
});
}

#[test]
fn a_full_disk_prints_database_or_disk_is_full_on_stderr_and_exits_1() {
rt::testing::check(|| {
{
let _layer_179 = rt::sim::SimDisk::provide();

{
let _layer_174 = rt::sys::SimFs::provide();
let _layer_175 = rt::sys::env::Test::provide();
let _layer_176 = rt::sys::stdio::Capture::provide();
let _layer_177 = rt::sys::clock::Fixed::provide();
let _layer_178 = rt::sys::random::Fixed::provide();

rt::sys::fs::make_dir_all("/small")?;
rt::sim::disk::faults(SimFsFaults { eio_at: 0, space: 200_000, eintr_mask: 0, read_eio_at: 0, meta_eio_at: 0, short_write_at: 0, drop_dirty_on_sync_eio: false, ordered_volatile: false, subsector_tear: false });
assert_eq!(exec_words(&vec![Str::lit("/small/app.db"), Str::lit("CREATE TABLE t(body TEXT); INSERT INTO t VALUES (hex(zeroblob(300000)))")]), 1);
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "hsqlite: database or disk is full\n");
Ok(())
}
}
});
}

#[test]
fn on_disk_wal_script_crlf_stdin_and_spill_clean_up_in_spaced_host_paths() {
rt::testing::check(|| {
let tmp_base: Str = {
let _layer_180 = rt::sys::SystemEnv::provide();

rt::sys::temp_dir()
};
let flavor: PathFlavor = rt::path::host_flavor();
let part: Str = x_run(40_000)?;
{
let _layer_181 = rt::sys::SystemFs::provide();
let _layer_182 = rt::sys::env::Test::provide();
let _layer_183 = rt::sys::stdio::Capture::provide();
let _layer_184 = rt::sys::clock::Fixed::provide();
let _layer_185 = rt::sys::random::Fixed::provide();

let td = rt::TempDir::new_in(&tmp_base, "bsqlite-host")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
let db_dir: Str = rt::path::join_in(flavor, &root, "db dir");
let spill_dir: Str = rt::path::join_in(flavor, &root, "spill dir");
rt::sys::fs::make_dir_all(&db_dir)?;
rt::sys::fs::make_dir_all(&spill_dir)?;
rt::sys::env::Test::set("TEMP", &spill_dir);
rt::sys::env::Test::set("TMP", &spill_dir);
rt::sys::env::Test::set("TMPDIR", &spill_dir);
let db: Str = rt::path::join_in(flavor, &db_dir, "my app.db");
let init_sql: Str = Str::lit("PRAGMA journal_mode=WAL; BEGIN; CREATE TABLE t(id INTEGER PRIMARY KEY, name TEXT); INSERT INTO t VALUES (1, 'alpha'), (2, 'beta'); COMMIT;");
assert_eq!(exec_words(&vec![db.clone(), init_sql]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "wal\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
assert!(!rt::sys::fs::exists(&rt::text(&[&db, &"-wal"]))?);
assert!(!rt::sys::fs::exists(&rt::text(&[&db, &"-shm"]))?);
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::feed_text("-- leading comment\r\nSELECT id, name FROM t\r\nORDER BY id;\r\n");
assert_eq!(exec_words(&vec![Str::lit("--header"), db.clone()]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "id\tname\n1\talpha\n2\tbeta\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![db, rt::text(&[&"SELECT '", &part, &"', '", &part, &"'"])]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*rt::text(&[&part, &"\t", &part, &"\n"]));
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
assert_eq!(rt::sys::fs::list(&spill_dir)?.len() as u64, 0);
// Removing both directories verifies every database and spill handle is closed.
rt::sys::fs::remove_tree(&db_dir)?;
rt::sys::fs::remove_tree(&spill_dir)?;
Ok(())
}
});
}

#[test]
fn exec_words_seeds_random_and_randomblob_per_script() {
rt::testing::check(|| {
{
let _layer_186 = rt::sys::MemFs::provide();
let _layer_187 = rt::sys::env::Test::provide();
let _layer_188 = rt::sys::stdio::Capture::provide();
let _layer_189 = rt::sys::clock::Fixed::provide();
let _layer_190 = rt::sys::random::Fixed::provide();

mem_db()?;
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(exec_words(&vec![Str::lit("/t.db"), Str::lit("SELECT length(randomblob(16)), random() != random()")]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "16\t1\n");
Ok(())
}
});
}
