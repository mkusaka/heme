use super::*;

// Frozen public consumer tests, with their same-file helpers. Preserve each
// case by name. Former unsupported features below pair the exact old script
// with a positive assertion and a still-invalid neighbor as the language
// expands.
// Adapted helper (frozen test bodies stay verbatim): keep WAL sidecars on
// close so frozen tests inspecting `/db-wal` between scripts keep their exact
// expectations.
pub fn write_test_script(sql: &str) -> Result<String, Error> {
    let fd = fs::open("/out", OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.0;
    if let Err(e) = 'try_1: {
        let _ = match execute_script_with("/db", sql, false, raw, "", WalClose::Keep) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(())
    } {
        close_quiet(Fd(raw));
        return Err(e);
    }
    close_quiet(Fd(raw));
    let bytes = fs::read("/out").map_err(|_| Error::Io)?;
    Ok(bytes_to_str(&bytes).unwrap_or_default())
}

#[test]
fn transaction_preserve_delete_drain_wal_on_explicit_switch_and_retain_counters() -> TestResult {
    {
        let _fs = MemRoot::new();
        assert_eq!(
            &*write_test_script("CREATE TABLE t(x); INSERT INTO t VALUES(7); PRAGMA journal_mode")?,
            "delete\n"
        );
        assert!(!fs::exists("/db-journal")? && !fs::exists("/db-wal")?);
        assert_eq!(
            &*write_test_script("PRAGMA journal_mode=WAL; INSERT INTO t VALUES(9)")?,
            "wal\n"
        );
        assert!(fs::read("/db-wal")?.len() as u64 > WAL_HEADER_LEN);
        assert!(matches!(
            write_test_script("BEGIN; PRAGMA journal_mode=DELETE"),
            Err(_)
        ));
        assert_eq!(
            &*write_test_script("PRAGMA journal_mode=DELETE; SELECT sum(x) FROM t")?,
            "delete\n16\n"
        );
        assert!(!fs::exists("/db-journal")? && !fs::exists("/db-wal")?);
        let main = fs::read("/db")?;
        assert!(main[18] == 1 && main[19] == 1);
        assert_eq!(be32(&main, 24)?, be32(&main, 92)?);
        assert_eq!(be32(&main, 28)?, 2);
        assert_eq!(
            &*write_test_script("PRAGMA main.journal_mode=DELETE; SELECT sum(x) FROM t")?,
            "delete\n16\n"
        );
        let unchanged = fs::read("/db")?;
        assert!(&unchanged == &main);
        Ok(())
    }
}

#[test]
fn transaction_ignore_restores_every_live_key_and_returns_only_accepted_candidates() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "CREATE TABLE t(a INT PRIMARY KEY, b TEXT COLLATE NOCASE UNIQUE, c INT UNIQUE CHECK(c>0) NOT NULL) WITHOUT ROWID; INSERT INTO t VALUES(1,'A',10),(2,'B',20),(3,'C',30)",
        )?;
        assert_eq!(
            &*write_test_script("UPDATE OR IGNORE t SET a=4,b='b',c=40 WHERE a=1 RETURNING a")?,
            ""
        );
        assert_eq!(
            &*write_test_script("UPDATE OR IGNORE t SET c=0; UPDATE OR IGNORE t SET c=NULL")?,
            ""
        );
        assert_eq!(
            &*write_test_script("UPDATE OR IGNORE t SET c=c-10 RETURNING c")?,
            ""
        );
        assert_eq!(
            &*write_test_script("UPDATE OR IGNORE t SET a=4,c=40 WHERE a=2 RETURNING b")?,
            "B\n"
        );
        assert_eq!(
            &*write_test_script("SELECT a,b,c FROM t ORDER BY a")?,
            "1\tA\t10\n3\tC\t30\n4\tB\t40\n"
        );
        Ok(())
    }
}

#[test]
fn snapshot_composite_primary_locator_spans_declared_terms_and_collation_sensitive_suffix()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "CREATE TABLE w(a TEXT COLLATE NOCASE, v INT, b INT, data TEXT, PRIMARY KEY(b DESC,a)) WITHOUT ROWID; CREATE INDEX ix ON w(v,a); CREATE INDEX other ON w(v,a COLLATE BINARY); INSERT INTO w VALUES('a',1,4,'x'),('A',1,3,'y'),('z',2,3,'z')",
        )?;
        assert_eq!(
            &*write_test_script("SELECT data FROM w INDEXED BY ix WHERE v=1")?,
            "x\ny\n"
        );
        assert_eq!(
            &*write_test_script("SELECT data FROM w INDEXED BY other WHERE v=1")?,
            "y\nx\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_rollback_named_marks_defaults_and_read_your_writes() -> TestResult {
    {
        let _fs = MemRoot::new();
        let sql = "BEGIN IMMEDIATE; CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INT NOT NULL DEFAULT 5 CHECK(v>0)); INSERT INTO t(k) VALUES('a;1'),('b') RETURNING id,v; SAVEPOINT s; UPDATE t SET v=v+3 WHERE id=2; SAVEPOINT other; DROP TABLE t; ROLLBACK TO s; RELEASE s; SELECT k,v FROM t ORDER BY id; COMMIT".to_string();
        assert_eq!(&*write_test_script(&sql)?, "1\t5\n2\t5\na;1\t5\nb\t5\n");
        assert_eq!(
            &*write_test_script("BEGIN; DELETE FROM t; ROLLBACK; SELECT count(*) FROM t")?,
            "2\n"
        );
        assert_eq!(
            &*write_test_script(
                "SAVEPOINT x; CREATE INDEX by_v ON t(v); UPDATE t SET v=6 WHERE id=1; RELEASE x"
            )?,
            ""
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM t INDEXED BY by_v WHERE v=6")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("BEGIN EXCLUSIVE; DROP INDEX by_v; DROP TABLE t")?,
            ""
        );
        assert_eq!(&*write_test_script("SELECT count(*) FROM t")?, "2\n");
        Ok(())
    }
}

#[test]
fn transaction_failed_multi_row_statements_never_publish_a_prefix_or_returning_rows() -> TestResult
{
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT UNIQUE NOT NULL, n INT CHECK(n>=0))",
        )?;
        let _ = write_test_script("INSERT INTO t VALUES(1,'a',3)")?;
        for &sql in [
            "INSERT INTO t VALUES(2,'b',4),(3,'a',5) RETURNING id",
            "UPDATE t SET n=-1",
            "INSERT INTO t VALUES(2,NULL,1)",
        ]
        .iter()
        {
            let failed = match 'try_2: {
                let _ = match write_test_script(sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Constraint),
            };
            assert!(failed);
            assert_eq!(fs::read("/out")?.len() as u64, 0);
            assert_eq!(&*write_test_script("SELECT id,k,n FROM t")?, "1\ta\t3\n");
        }
        assert_eq!(
            &*write_test_script("INSERT OR IGNORE INTO t VALUES(1,'b',2),(2,'b',2) RETURNING id")?,
            "2\n"
        );
        assert_eq!(
            &*write_test_script("INSERT OR REPLACE INTO t VALUES(2,'a',9) RETURNING *")?,
            "2\ta\t9\n"
        );
        assert_eq!(&*write_test_script("SELECT id,k,n FROM t")?, "2\ta\t9\n");
        Ok(())
    }
}

#[test]
fn transaction_without_rowid_insert_select_and_wal_tail_recovery() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE w(v TEXT, k INTEGER PRIMARY KEY) WITHOUT ROWID; INSERT INTO w VALUES('two',2),('one',1)",
        )?;
        let old = fs::read("/db-wal")?;
        let _ = write_test_script("INSERT INTO w SELECT v||'!', k+2 FROM w")?;
        assert_eq!(
            &*write_test_script("SELECT * FROM w ORDER BY k")?,
            "one\t1\ntwo\t2\none!\t3\ntwo!\t4\n"
        );
        let mut log = fs::read("/db-wal")?;
        assert!(log.len() > old.len());
        log.truncate(log.len() - 1);
        fs::write("/db-wal", &log)?;
        assert_eq!(&*write_test_script("SELECT count(*) FROM w")?, "2\n");
        assert_eq!(
            &*write_test_script(
                "INSERT INTO w VALUES('three',3); PRAGMA wal_checkpoint(TRUNCATE)"
            )?,
            "0\t0\t0\n"
        );
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        assert_eq!(
            &*write_test_script("SELECT * FROM w ORDER BY k")?,
            "one\t1\ntwo\t2\nthree\t3\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_numeric_affinity_strict_any_and_immediate_key_checks() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "BEGIN; CREATE TABLE r(id INTEGER PRIMARY KEY,k TEXT UNIQUE,n ANY) STRICT; INSERT INTO r VALUES(1,'a','010'),(2,'b',12); CREATE TABLE e(n NUMERIC); INSERT INTO e VALUES(-9223372036854775808.0),('-9223372036854775808'); COMMIT",
        )?;
        for &sql in [
            "UPDATE r SET id=id+1",
            "UPDATE r SET k='b' WHERE id=1",
            "INSERT INTO r VALUES(3,x'ff',9)",
        ]
        .iter()
        {
            let failed = match 'try_3: {
                let _ = match write_test_script(sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Constraint),
            };
            assert!(failed);
        }
        assert_eq!(
            &*write_test_script(
                "SELECT id,k,n,typeof(n) FROM r ORDER BY id;SELECT typeof(n) FROM e ORDER BY rowid"
            )?,
            "1\ta\t010\ttext\n2\tb\t12\tinteger\ninteger\ninteger\n"
        );
        Ok(())
    }
}

#[test]
fn numeric_affinity_preserves_negative_real_zero_and_the_source_of_the_lower_bound() -> TestResult {
    {
        let _fs = MemRoot::new();
        assert_eq!(
            &*write_test_script(
                "CREATE TABLE z(n NUMERIC);
            INSERT INTO z VALUES(CAST(x'2d3000' AS TEXT)),(CAST(x'2d302e3000' AS TEXT)),
                ('-0e0'),(-0.0),('-9223372036854775808.0'),(-9223372036854775808.0);
            SELECT typeof(n) FROM z ORDER BY rowid"
            )?,
            "integer\nreal\nreal\nreal\nreal\ninteger\n"
        );
        assert!(matches!(
            write_test_script("SELECT 1 LIMIT '-0.0'"),
            Err(Error::Sql(_))
        ));
        assert_eq!(
            &*write_test_script("SELECT 1 LIMIT -0.0;SELECT 1 LIMIT CAST(x'2d3000' AS TEXT)")?,
            ""
        );
        assert_eq!(
            &*write_test_script(
                "SELECT typeof(sum(CAST(x'3300' AS TEXT))),typeof(CAST(x'3300' AS TEXT)+1)"
            )?,
            "integer\treal\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_checkpoint_threshold_and_append_fallback_remain_readable() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;CREATE TABLE t(id INTEGER PRIMARY KEY,k INT);INSERT INTO t VALUES(1,2);INSERT INTO t VALUES(2,1)",
        )?;
        assert!(fs::read("/db-wal")?.len() > 32);
        assert_eq!(
            &*write_test_script(
                "PRAGMA wal_autocheckpoint=1;INSERT INTO t VALUES(0,3);INSERT INTO t VALUES(3,4)"
            )?,
            "1\n"
        );
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        assert_eq!(
            &*write_test_script("SELECT id,k FROM t ORDER BY id")?,
            "0\t3\n1\t2\n2\t1\n3\t4\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_rejected_scripts_rollback_and_empty_commits_never_create_files() -> TestResult {
    {
        let _fs = MemRoot::new();
        for &sql in [
            "BOGUS SQL",
            "CREATE TABLE bad(a INT DEFAULT)",
            "CREATE TABLE c(a INT REFERENCES t(id,missing))",
            "BEGIN; CREATE TABLE t(a); ALTER TABLE t ADD COLUMN b UNIQUE",
            "CREATE VIEW v AS SELECT FROM",
        ]
        .iter()
        {
            assert!(matches!(write_test_script(sql), Err(_)));
            assert!(!fs::exists("/db")?);
            assert!(!fs::exists("/db-wal")?);
        }
        assert_eq!(
            &*write_test_script("BEGIN; CREATE TABLE t(a); ALTER TABLE t ADD COLUMN b")?,
            ""
        );
        assert!(!fs::exists("/db")?);
        assert_eq!(
            &*write_test_script("BEGIN; CREATE TABLE t(a); ROLLBACK; BEGIN; END")?,
            ""
        );
        assert!(!fs::exists("/db")?);
        assert!(!fs::exists("/db-wal")?);
        fs::write("/db", &[])?;
        assert!(matches!(write_test_script("CREATE TRIGGER t"), Err(_)));
        assert_eq!(fs::read("/db")?.len() as u64, 0);
        assert!(!fs::exists("/db-wal")?);
        assert_eq!(&*write_test_script("CREATE VIEW v AS SELECT 1")?, "");
        assert_eq!(&*write_test_script("SELECT * FROM v")?, "1\n");
        assert_eq!(
            &*write_test_script("CREATE TABLE c(a INT REFERENCES t(id))")?,
            ""
        );
        assert_eq!(
            &*write_test_script("INSERT INTO c VALUES(5); PRAGMA foreign_key_check")?,
            "c\t1\tt\t0\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_only_transaction_verbs_can_report_a_transaction_state_error() -> TestResult {
    {
        let _fs = MemRoot::new();
        for &sql in [
            "ALTER TABLE t ADD COLUMN z INT",
            "BEGIN; ALTER TABLE t RENAME TO u",
            "CREATE TRIGGER tr AFTER INSERT ON t BEGIN SELECT 1; END",
        ]
        .iter()
        {
            assert!(matches!(write_test_script(sql), Err(Error::NotFound)));
        }
        for &sql in [
            "ATTACH 'other.db' AS other",
            "DETACH other",
            "EXPLAIN SELECT 1",
            "VACUUM INTO 'x'",
            "ANALYZE",
            "CREATE VIEW v AS SELECT 1 FROM other.t",
        ]
        .iter()
        {
            let refused = match 'try_4: {
                let _ = match write_test_script(sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Unsupported),
            };
            assert!(refused);
        }
        for &sql in [
            "BOGUS SQL",
            "BEGIN; TYPO",
            "BEGN",
            "123",
            "CREATE TRIGGER tr AFTER INSERT ON t BEGIN COMMIT; END",
        ]
        .iter()
        {
            let bad = match 'try_5: {
                let _ = match write_test_script(sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Sql(_)),
            };
            assert!(bad);
        }
        for &sql in ["COMMIT", "END", "RELEASE x", "ROLLBACK", "BEGIN; BEGIN"].iter() {
            let state = match 'try_6: {
                let _ = match write_test_script(sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Transaction),
            };
            assert!(state);
        }
        assert!(!fs::exists("/db")?);
        assert!(!fs::exists("/db-wal")?);
        assert_eq!(&*write_test_script("CREATE VIEW v AS SELECT 1")?, "");
        assert_eq!(&*write_test_script("SELECT * FROM v")?, "1\n");
        Ok(())
    }
}

pub fn write_test_script_header(sql: &str) -> Result<String, Error> {
    let fd = fs::open("/out", OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.0;
    if let Err(e) = 'try_7: {
        let _ = match execute_script("/db", sql, true, raw) {
            Ok(v) => v,
            Err(e) => break 'try_7 Err(e),
        };
        Ok(())
    } {
        close_quiet(Fd(raw));
        return Err(e);
    }
    close_quiet(Fd(raw));
    let bytes = fs::read("/out").map_err(|_| Error::Io)?;
    Ok(bytes_to_str(&bytes).unwrap_or_default())
}

#[test]
fn transaction_malformed_or_unsupported_pragma_queries_never_emit_partial_output_or_touch_disk()
-> TestResult {
    {
        let _fs = MemRoot::new();
        for &sql in [
            "PRAGMA synchronous(1",
            "PRAGMA synchronous garbage",
            "PRAGMA main.synchronous junk",
            "PRAGMA journal_mode=WAL garbage",
            "PRAGMA journal_mode garbage",
            "PRAGMA wal_autocheckpoint garbage",
            "PRAGMA wal_autocheckpoint=-",
            "PRAGMA",
            "PRAGMA user_version garbage",
            "SELECT 1; PRAGMA synchronous garbage",
            "PRAGMA journal_mode; SELECT 1 FROM",
            "PRAGMA synchronous=1; PRAGMA synchronous garbage",
        ]
        .iter()
        {
            let failed = match 'try_8: {
                let _ = match write_test_script(sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Sql(_)),
            };
            assert!(failed);
            assert_eq!(fs::read("/out")?.len() as u64, 0);
            assert!(!fs::exists("/db")?);
            assert!(!fs::exists("/db-wal")?);
        }
        for &sql in [
            "PRAGMA not_supported",
            "PRAGMA temp.journal_mode",
            "PRAGMA journal_mode=PERSIST",
            "PRAGMA synchronous=FAST",
            "PRAGMA wal_checkpoint(UNKNOWN)",
            "SELECT 1; PRAGMA not_supported",
            "PRAGMA journal_mode; PRAGMA wal_checkpoint(UNKNOWN)",
        ]
        .iter()
        {
            let unsupported = match 'try_9: {
                let _ = match write_test_script(sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Unsupported),
            };
            assert!(unsupported);
            assert_eq!(fs::read("/out")?.len() as u64, 0);
            assert!(!fs::exists("/db")?);
            assert!(!fs::exists("/db-wal")?);
        }
        assert_eq!(
            &*write_test_script("PRAGMA synchronous; PRAGMA main.wal_autocheckpoint")?,
            "2\n1000\n"
        );
        assert!(!fs::exists("/db")?);
        assert_eq!(
            &*write_test_script("PRAGMA synchronous; PRAGMA synchronous=1; PRAGMA synchronous")?,
            "2\n1\n"
        );
        assert!(!fs::exists("/db")?);
        assert_eq!(
            &*write_test_script(
                "PRAGMA journal_mode = 'wal'; PRAGMA synchronous = 'normal'; PRAGMA synchronous"
            )?,
            "wal\n1\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_pragma_journal_mode_wal_updates_sqlite_header_counters_preserves_legacy_page_counts_and_is_idempotent()
-> TestResult {
    {
        let _fs = MemRoot::new();
        assert_eq!(&*write_test_script("PRAGMA journal_mode=WAL")?, "wal\n");
        assert!(!fs::exists("/db-wal")?);
        let created = fs::read("/db")?;
        assert_eq!(created.len() as u64, 4096);
        assert!(created[18] == 2 && created[19] == 2);
        assert_eq!(be32(&created, 24)?, 1);
        assert_eq!(be32(&created, 28)?, 1);
        assert_eq!(be32(&created, 92)?, 1);
        assert_eq!(be32(&created, 96)?, 3_055_000);
        assert_eq!(
            &*write_test_script("PRAGMA journal_mode=WAL; PRAGMA main.journal_mode=WAL")?,
            "wal\nwal\n"
        );
        let repeated = fs::read("/db")?;
        assert!(&repeated == &created);
        fs::remove("/db")?;
        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(41); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        fs::remove("/db-wal")?;
        let mut legacy = fs::read("/db")?;
        assert_eq!(legacy.len() as u64, 8192);
        legacy[18] = 1;
        legacy[19] = 1;
        put_be32(&mut legacy, 24, 5);
        put_be32(&mut legacy, 28, 0);
        put_be32(&mut legacy, 92, 0);
        put_be32(&mut legacy, 96, 0);
        fs::write("/db", &legacy)?;
        assert_eq!(
            &*write_test_script("PRAGMA journal_mode; PRAGMA wal_checkpoint(TRUNCATE)")?,
            "delete\n0\t-1\t-1\n"
        );
        let untouched = fs::read("/db")?;
        assert!(&untouched == &legacy);
        assert!(!fs::exists("/db-wal")?);
        let tx_err = match 'try_10: {
            let _ = match write_test_script("BEGIN; PRAGMA journal_mode=WAL") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Transaction),
        };
        assert!(tx_err);
        let still_untouched = fs::read("/db")?;
        assert!(&still_untouched == &legacy);
        assert_eq!(&*write_test_script("PRAGMA journal_mode=WAL")?, "wal\n");
        let upgraded = fs::read("/db")?;
        assert!(upgraded[18] == 2 && upgraded[19] == 2);
        assert_eq!(be32(&upgraded, 24)?, 6);
        assert_eq!(be32(&upgraded, 28)?, 2);
        assert_eq!(be32(&upgraded, 92)?, 6);
        assert_eq!(be32(&upgraded, 96)?, 3_055_000);
        assert_eq!(&*write_test_script("SELECT x FROM t")?, "41\n");
        assert_eq!(
            &*write_test_script(
                "PRAGMA journal_mode=WAL; INSERT INTO t VALUES(42); PRAGMA wal_checkpoint(TRUNCATE)"
            )?,
            "wal\n0\t0\t0\n"
        );
        // A WAL commit that leaves page 1 alone moves no counter (stock SQLite).
        let after_write = fs::read("/db")?;
        assert_eq!(be32(&after_write, 24)?, 6);
        assert_eq!(be32(&after_write, 28)?, 2);
        assert_eq!(be32(&after_write, 92)?, 6);
        assert_eq!(&*write_test_script("SELECT sum(x) FROM t")?, "83\n");
        Ok(())
    }
}

#[test]
fn transaction_a_result_over_64_kib_stays_private_across_late_binding_and_evaluation_errors()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let mut pad = String::new();
        for _ in 0u64..1024 {
            pad.push_str("X");
        }
        let _ = write_test_script(
            "CREATE TABLE big(id INTEGER PRIMARY KEY, pad TEXT); CREATE TABLE w(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID; CREATE INDEX wx ON w(v)",
        )?;
        let mut ins = "BEGIN;".to_string();
        for i in 1u64..90 {
            ins.push_str(&format!("INSERT INTO big VALUES({i}, '{pad}');"));
        }
        ins.push_str("COMMIT;");
        let _ = write_test_script(&ins)?;
        let ok_out = write_test_script_header("PRAGMA journal_mode; SELECT id, pad FROM big")?;
        assert!(ok_out.len() > 90_000);
        for &script in ["SELECT id, pad FROM big; SELECT abs(-9223372036854775808)", "SELECT pad, CASE WHEN id=85 THEN abs(-9223372036854775808) END FROM big", "BEGIN; UPDATE big SET pad=pad||'z' RETURNING pad; INSERT INTO big VALUES(1,'duplicate')", "SELECT pad FROM big; BEGIN; PRAGMA synchronous=FULL"].iter() {
assert!(matches!(write_test_script_header(script), Err(_)));
assert_eq!(fs::read("/out")?.len() as u64, 0);
}
        assert_eq!(
            &*write_test_script("SELECT sum(length(pad)) FROM big")?,
            "91136\n"
        );
        for (bad_sql, want_not_found) in [
            (
                "SELECT id, pad FROM big; SELECT nosuch_col FROM big".to_string(),
                true,
            ),
            (
                "PRAGMA journal_mode; SELECT id, pad FROM big; SELECT * FROM nosuch_tbl"
                    .to_string(),
                true,
            ),
            (
                "SELECT id, pad FROM big; WITH c AS (SELECT id FROM big) SELECT missing FROM c"
                    .to_string(),
                true,
            ),
            (
                "SELECT id, pad FROM big; SELECT id FROM big UNION ALL SELECT id, pad FROM big"
                    .to_string(),
                false,
            ),
            (
                "SELECT id, pad FROM big; SELECT k FROM w INDEXED BY missing_ix WHERE v = 1"
                    .to_string(),
                true,
            ),
        ]
        .iter()
        {
            let matched = match 'try_11: {
                let _ = match write_test_script(bad_sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => {
                    if *want_not_found {
                        matches!(e, Error::NotFound)
                    } else {
                        matches!(e, Error::Unsupported)
                    }
                }
            };
            assert!(matched);
            assert_eq!(fs::read("/out")?.len() as u64, 0);
        }
        Ok(())
    }
}

pub fn race_w2_exec(sql: &str) -> bool {
    let ok = match 'try_12: {
        let fd = match fs::open("/out_w2", OpenHow::Truncate) {
            Ok(v) => v,
            Err(e) => break 'try_12 Err(Error::Io),
        };
        let raw = fd.0;
        let result: Result<_, Error> = (|| {
            let _ = execute_script_with("/db", sql, false, raw, "", WalClose::Keep)?;
            Ok(Ok(()))
        })();
        close_quiet(Fd(raw));
        result
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    };
    ok.is_ok()
}

#[derive(Clone, Copy, Debug)]
pub struct CreateRaceState {
    pub mode: u8,
    pub fired: bool,
    pub remove_db_calls: u64,
    pub held_raw: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdMask {
    Passthrough,
    AllZero(u64),
    StatZeroOnly,
    StatFdZeroOnly,
    SidecarsZero(u64),
    NameLinksZero,
    FdLinksZero,
    FdLinksOne,
    HighOnly,
    DifferentHigh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdRace {
    None,
    ReplaceDbOnOpen,
    ReplaceWalOnOpen,
    LinkSidecarOnOpen,
    LinkShmOnMainExclusive,
    LinkShmOnMarkExclusive,
}

#[derive(Clone, Copy, Debug)]
pub struct MissingIdState {
    pub mask: IdMask,
    pub race: IdRace,
    pub fired: bool,
    pub main_fd: i32,
}

#[test]
fn local_pragmas_empty_pages_setting_rollback_and_all_checkpoint_modes() -> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/db", &[])?;
        assert_eq!(
            &*write_test_script(
                "PRAGMA page_count; PRAGMA page_size; PRAGMA schema_version; PRAGMA main.encoding"
            )?,
            "0\n4096\n0\nUTF-8\n"
        );
        assert_eq!(
            &*write_test_script(
                "PRAGMA main.synchronous(1); PRAGMA synchronous; PRAGMA wal_autocheckpoint(-1); PRAGMA wal_autocheckpoint"
            )?,
            "1\n0\n0\n"
        );
        assert_eq!(fs::read("/db")?.len() as u64, 0);
        assert_eq!(
            &*write_test_script(
                "PRAGMA journal_mode('wal'); PRAGMA user_version=-7; PRAGMA application_id=44; BEGIN; PRAGMA user_version=9; PRAGMA user_version; ROLLBACK; PRAGMA user_version"
            )?,
            "wal\n9\n-7\n"
        );
        let len = fs::read("/db-wal")?.len() as u64;
        for &kind in ["PASSIVE", "FULL", "RESTART"].iter() {
            let output = write_test_script(&format!(
                "PRAGMA main.wal_checkpoint({kind}); PRAGMA application_id"
            ))?;
            assert_eq!(&*output, "0\t2\t2\n44\n");
            assert_eq!(fs::read("/db-wal")?.len() as u64, len);
        }
        assert_eq!(
            &*write_test_script(
                "PRAGMA wal_checkpoint(RESTART); PRAGMA user_version=10; PRAGMA wal_checkpoint; PRAGMA user_version"
            )?,
            "0\t2\t2\n0\t1\t1\n10\n"
        );
        assert_eq!(
            &*write_test_script("PRAGMA wal_checkpoint=TRUNCATE")?,
            "0\t0\t0\n"
        );
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn ignored_composite_collisions_preserve_every_row_and_issue_no_commit_or_header() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "CREATE TABLE w(a INT, b TEXT, c INT UNIQUE, PRIMARY KEY(a,a DESC,b COLLATE NOCASE,b COLLATE RTRIM)) WITHOUT ROWID; INSERT INTO w VALUES (1,'x',11),(2,'y',22)",
        )?;
        let before = fs::read("/db")?;
        assert_eq!(
            &*write_test_script_header(
                "UPDATE OR IGNORE w SET a=1,b='x' WHERE a=2 RETURNING c; SELECT c FROM w WHERE 0"
            )?,
            ""
        );
        let after = fs::read("/db")?;
        assert!(&after == &before);
        assert_eq!(
            &*write_test_script("SELECT a,b,c FROM w INDEXED BY sqlite_autoindex_w_1")?,
            "1\tx\t11\n2\ty\t22\n"
        );
        assert_eq!(
            &*write_test_script("SELECT c FROM w INDEXED BY sqlite_autoindex_w_2")?,
            "11\n22\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_sparse_integer_indexes_keep_duplicate_rowids_in_order_across_edits() -> TestResult {
    {
        let _fs = MemRoot::new();
        let mut sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER, v INTEGER); CREATE INDEX ix ON t(k DESC); BEGIN; INSERT INTO t VALUES ".to_string();
        for i in 0..129u64 {
            if i != 0 {
                sql.push_str(",");
            }
            let k = (i % 4) as i64 * 1_000_000_000 - 2_000_000_000;
            sql.push_str(&format!("({i},{k},0)"));
        }
        sql.push_str("; COMMIT");
        let _ = write_test_script(&sql)?;
        // These queries re-open the physical index, including its implicit
        // rowid suffix, rather than reading the in-memory transaction.
        assert_eq!(
            &*write_test_script("SELECT id FROM t INDEXED BY ix WHERE k=-1000000000 LIMIT 4")?,
            "1\n5\n9\n13\n"
        );
        assert_eq!(
            &*write_test_script(
                "BEGIN; UPDATE t SET k=0 WHERE k=-1000000000; DELETE FROM t WHERE k=1000000000; UPDATE t SET v=v+1 WHERE k=0; COMMIT; SELECT count(*),sum(v) FROM t"
            )?,
            "97\t64\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM t INDEXED BY ix WHERE k=0 LIMIT 5")?,
            "1\n2\n5\n6\n9\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_equality_probes_exclude_nulls_and_keep_signed_extremes_distinct() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER); CREATE INDEX ix ON t(k); INSERT INTO t VALUES(1,NULL),(2,9223372036854775807),(3,-9223372036854775808),(4,9223372036854775807),(5,NULL)",
        )?;
        assert_eq!(
            &*write_test_script("DELETE FROM t WHERE k=9223372036854775807 RETURNING id")?,
            "2\n4\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id,k FROM t ORDER BY id")?,
            "1\t\n3\t-9223372036854775808\n5\t\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_wide_integer_indexes_fall_back_before_packing_rank_and_row_position() -> TestResult {
    {
        let _fs = MemRoot::new();
        // Enough rows to take the sparse-integer path and cross index pages.
        // No NULL on the first pass: the full signed span must reject packing.
        let mut sql = "CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER); CREATE INDEX ix ON t(k DESC); INSERT INTO t VALUES (1,9223372036854775807),(2,-9223372036854775808)".to_string();
        for i in 3..643u64 {
            let k = i % 13;
            sql.push_str(&format!(",({i},{k})"));
        }
        sql.push_str(",(643,9223372036854775807),(644,-9223372036854775808)");
        let _ = write_test_script(&sql)?;
        assert_eq!(
            &*write_test_script("SELECT id FROM t INDEXED BY ix WHERE k=9223372036854775807")?,
            "1\n643\n"
        );
        assert_eq!(
            &*write_test_script("UPDATE t SET k=NULL WHERE k=9223372036854775807 RETURNING id")?,
            "1\n643\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM t INDEXED BY ix WHERE k=-9223372036854775808")?,
            "2\n644\n"
        );
        assert_eq!(
            &*write_test_script(
                "BEGIN; UPDATE t SET k=99 WHERE k=-9223372036854775808; DELETE FROM t WHERE k=99 RETURNING id; COMMIT"
            )?,
            "2\n644\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*),count(k) FROM t INDEXED BY ix")?,
            "642\t640\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_one_inline_update_commits_just_its_leaf_which_carries_the_commit_size() -> TestResult
{
    {
        let _fs = MemRoot::new();
        let mut sql = "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,k INTEGER,v TEXT CHECK(v!='bad')); CREATE INDEX ix ON t(k,id); INSERT INTO t VALUES (1,1,'one')".to_string();
        for i in 2..501u64 {
            sql.push_str(&format!(",({i},{i},'old')"));
        }
        sql.push_str("; PRAGMA wal_checkpoint(TRUNCATE)");
        let _ = write_test_script(&sql)?;
        let before = fs::read("/db")?;
        assert_eq!(
            &*write_test_script("BEGIN; UPDATE t SET v='new' WHERE id=364 RETURNING v; COMMIT")?,
            "new\n"
        );
        let wal = fs::read("/db-wal")?;
        assert_eq!(wal.len() as u64, 32 + 24 + 512);
        assert!(be32(&wal, 32)? > 1);
        assert!((be32(&wal, 36)? * 512) as u64 == before.len() as u64);
        let main = fs::read("/db")?;
        assert!(&main == &before);
        assert_eq!(
            &*write_test_script("SELECT v FROM t INDEXED BY ix WHERE k=364")?,
            "new\n"
        );
        assert_eq!(
            &*write_test_script("BEGIN; UPDATE t SET v='one' WHERE rowid=364; ROLLBACK")?,
            ""
        );
        assert!(matches!(
            write_test_script("UPDATE t SET v='bad' WHERE id=364 RETURNING id").ok(),
            None
        ));
        assert_eq!(
            &*write_test_script("UPDATE t SET v='not' WHERE id=777")?,
            ""
        );
        let untouched = fs::read("/db-wal")?;
        assert!(&untouched == &wal);
        assert_eq!(
            &*write_test_script("SELECT v FROM t WHERE id=364")?,
            "new\n"
        );
        let _ = write_test_script("PRAGMA wal_checkpoint(TRUNCATE)")?;
        let after = fs::read("/db")?;
        assert_eq!(after.len() as u64, before.len() as u64);
        let mut changed: u64 = 0;
        for i in 0..(before.len() as u64 / 512) {
            let at = i * 512;
            if !(&(&before)[at as usize..(at + 512) as usize]
                == &(&after)[at as usize..(at + 512) as usize])
            {
                changed += 1;
            }
        }
        assert_eq!(changed, 1);
        Ok(())
    }
}

#[test]
fn transaction_growing_records_other_edits_and_restored_savepoints_rebuild_consistently()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, v INT); CREATE INDEX ix ON t(a, b DESC); INSERT INTO t VALUES (1,2,3,127),(2,2,4,42); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let _ = write_test_script("UPDATE t SET v=v+1 WHERE id=1; UPDATE t SET b=5 WHERE id=2")?;
        assert_eq!(
            &*write_test_script("SELECT id,v FROM t INDEXED BY ix WHERE a=2")?,
            "2\t42\n1\t128\n"
        );
        let _ = write_test_script(
            "BEGIN; UPDATE t SET v=129 WHERE id=1; SAVEPOINT x; UPDATE t SET v=130 WHERE id=1; ROLLBACK TO x; COMMIT",
        )?;
        assert_eq!(&*write_test_script("SELECT v FROM t WHERE id=1")?, "129\n");
        let _ = write_test_script(
            "BEGIN; UPDATE t SET v=130 WHERE id=1; UPDATE t SET v=41 WHERE id=2; COMMIT",
        )?;
        assert_eq!(
            &*write_test_script("SELECT id,v FROM t ORDER BY id")?,
            "1\t130\n2\t41\n"
        );
        let _ = write_test_script(
            "BEGIN; UPDATE t SET v=131 WHERE id=1; PRAGMA user_version=51; COMMIT",
        )?;
        assert_eq!(
            &*write_test_script("PRAGMA user_version; SELECT v FROM t WHERE id=1")?,
            "51\n131\n"
        );
        Ok(())
    }
}

/// The page stock SQLite 3.54 writes for `PRAGMA page_size=512; VACUUM;` on a
/// new file: schema format 0, text encoding 0, 12 reserved bytes, empty leaf.
pub fn unformatted_512() -> Vec<u8> {
    let mut page: Vec<u8> = Vec::new();
    page.extend_from_slice(b"SQLite format 3\x00\x02\x00\x01\x01\x0c@  \x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00.\x99\xb0\x0d\x00\x00\x00\x00\x01\xf4");
    while page.len() < 512 {
        page.push(0);
    }
    page
}

#[test]
fn transaction_the_first_create_table_formats_an_empty_stock_512_byte_database_and_its_schema_row_spills_off_page_1()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/db", &unformatted_512())?;
        // A rolled-back CREATE leaves the file unformatted, as stock does.
        assert_eq!(
            &*write_test_script("BEGIN; CREATE TABLE a(x); ROLLBACK")?,
            ""
        );
        let kept = fs::read("/db")?;
        let stock = unformatted_512();
        assert!(&kept == &stock);
        let mut sql = "CREATE TABLE wide(c0 TEXT".to_string();
        for i in 1u64..42 {
            sql = format!("{sql},c{i} TEXT");
        }
        sql = format!("{sql})");
        assert_eq!(&*write_test_script(&sql)?, "");
        // Stock's result: format 4, UTF-8, cookie 2, and a 410-byte schema
        // cell that no longer fits beside page 1's header, so page 1 becomes
        // an interior page over one leaf (3 pages).
        let main = fs::read("/db")?;
        assert_eq!(main.len() as u64, 1536);
        assert_eq!(be32(&main, 28)?, 3);
        assert_eq!(be32(&main, 40)?, 2);
        assert_eq!(be32(&main, 44)?, 4);
        assert_eq!(be32(&main, 56)?, SQLITE_TEXT_UTF8);
        assert_eq!(main[100], PAGE_INTERIOR_TABLE);
        // A new writer admits the whole graph and reads the row back.
        assert_eq!(
            &*write_test_script(
                "INSERT INTO wide(c0, c41) VALUES('a', 'z'); SELECT c0, c41 FROM wide; SELECT length(sql), rootpage FROM sqlite_schema"
            )?,
            "a\tz\n386\t2\n"
        );
        assert_eq!(
            &*write_test_script(
                "CREATE TABLE more(x); SELECT count(*) FROM sqlite_schema; PRAGMA page_count"
            )?,
            "2\n4\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_pragma_journal_mode_wal_keeps_synchronous_at_2_until_the_first_page_access_as_stock()
-> TestResult {
    {
        let _fs = MemRoot::new();
        // Apple's SQLite adopts synchronous=1 for WAL when it next reads
        // page 1; other builds stay at 2.
        let wal = if cfg!(target_os = "macos") { "1" } else { "2" };
        // A database without pages takes the WAL level at once.
        assert_eq!(
            &*write_test_script("PRAGMA journal_mode=WAL; PRAGMA synchronous")?,
            &*format!("wal\n{wal}\n")
        );
        assert_eq!(
            &*write_test_script(
                "PRAGMA journal_mode=DELETE; CREATE TABLE t(v); PRAGMA synchronous"
            )?,
            "delete\n2\n"
        );
        assert_eq!(
            &*write_test_script(
                "PRAGMA journal_mode=DELETE; PRAGMA synchronous; PRAGMA journal_mode=WAL; PRAGMA synchronous; PRAGMA wal_checkpoint; PRAGMA synchronous; PRAGMA page_count; PRAGMA synchronous; PRAGMA journal_mode=DELETE; PRAGMA synchronous"
            )?,
            &*format!("delete\n2\nwal\n2\n0\t0\t0\n{wal}\n2\n{wal}\ndelete\n2\n")
        );
        // Reads with a table, checkpoints, DML and an immediate BEGIN are page
        // accesses; constant SELECTs and connection settings are not.
        assert_eq!(
            &*write_test_script(
                "PRAGMA journal_mode=WAL; SELECT 1; PRAGMA synchronous; SELECT count(*) FROM t; PRAGMA synchronous"
            )?,
            &*format!("wal\n1\n2\n0\n{wal}\n")
        );
        assert_eq!(
            &*write_test_script(
                "PRAGMA journal_mode=DELETE; PRAGMA journal_mode=WAL; INSERT INTO t VALUES(1); PRAGMA synchronous"
            )?,
            &*format!("delete\nwal\n{wal}\n")
        );
        assert_eq!(
            &*write_test_script(
                "PRAGMA journal_mode=DELETE; PRAGMA journal_mode=WAL; BEGIN IMMEDIATE; PRAGMA synchronous; COMMIT"
            )?,
            &*format!("delete\nwal\n{wal}\n")
        );
        // An existing WAL opens at the WAL level; an explicit level survives switches.
        assert_eq!(
            &*write_test_script("PRAGMA synchronous")?,
            &*format!("{wal}\n")
        );
        assert_eq!(
            &*write_test_script(
                "PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA journal_mode=WAL; SELECT count(*) FROM t; PRAGMA synchronous"
            )?,
            "delete\nwal\n1\n2\n"
        );
        Ok(())
    }
}

#[test]
fn transaction_failed_create_unique_index_rolls_back_its_schema_row_in_begin_and_auto() -> TestResult
{
    {
        let _fs = MemRoot::new();
        let _ = write_test_script("CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT)")?;
        let s = write_session("/db", "/")?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let mut out = Output::memory();
        let result: Result<_, AnyError> = (|| {
            let _ = execute_one(s, "BEGIN", false, &mut out)?;
            let _ = execute_one(
                s,
                "INSERT INTO t VALUES(1,'dup'),(2,'dup')",
                false,
                &mut out,
            )?;
            let bad = execute_one(s, "CREATE UNIQUE INDEX idx ON t(v)", false, &mut out);
            assert!(matches!(bad, Err(Error::Constraint)));
            assert!(in_transaction(&s.pager));
            let _ = execute_one(s, "INSERT INTO t VALUES(3,'ok')", false, &mut out)?;
            let _ = execute_one(s, "COMMIT", false, &mut out)?;
            out.buf.clear();
            let _ = execute_one(s, "SELECT id,v FROM t ORDER BY id", false, &mut out)?;
            assert_eq!(&*bytes_to_str(&out.buf)?, "1\tdup\n2\tdup\n3\tok\n");
            out.buf.clear();
            let _ = execute_one(
                s,
                "SELECT count(*) FROM sqlite_schema WHERE name='idx'",
                false,
                &mut out,
            )?;
            assert_eq!(&*bytes_to_str(&out.buf)?, "0\n");
            let auto_bad = execute_one(s, "CREATE UNIQUE INDEX idx2 ON t(v)", false, &mut out);
            assert!(matches!(auto_bad, Err(Error::Constraint)));
            assert!(!in_transaction(&s.pager));
            out.buf.clear();
            let _ = execute_one(
                s,
                "SELECT count(*) FROM sqlite_schema WHERE name='idx2'",
                false,
                &mut out,
            )?;
            assert_eq!(&*bytes_to_str(&out.buf)?, "0\n");
            let _ = execute_one(s, "CREATE INDEX ok_idx ON t(v)", false, &mut out)?;
            assert!(!in_transaction(&s.pager));
            out.buf.clear();
            let _ = execute_one(
                s,
                "SELECT name FROM sqlite_schema WHERE type='index' AND tbl_name='t'",
                false,
                &mut out,
            )?;
            assert_eq!(&*bytes_to_str(&out.buf)?, "ok_idx\n");
            out.buf.clear();
            let _ = execute_one(s, "SELECT count(*),sum(length(v)) FROM t", false, &mut out)?;
            assert_eq!(&*bytes_to_str(&out.buf)?, "3\t8\n");
            Ok(())
        })();
        out.release();
        result
    }
}

#[test]
fn transaction_shallow_1000x_savepoint_rollback_keeps_catalog_layout_and_trigger_cache_valid()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); CREATE TABLE log(x INT); CREATE TRIGGER tr AFTER INSERT ON t BEGIN INSERT INTO log VALUES(new.v); END",
        )?;
        let s = write_session("/db", "/")?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let mut out = Output::memory();
        let result: Result<_, AnyError> = (|| {
            let _ = execute_one(s, "BEGIN", false, &mut out)?;
            let _ = execute_one(s, "INSERT INTO t VALUES(1, 10)", false, &mut out)?;
            let cats = s.pager.observed.catalogs;
            let layout = s.layout;
            let epoch = s.pager.schema_epoch;
            let units = s.rules.cache.units.len() as u64;
            assert_eq!(units, 1);
            for i in 0u64..1000 {
                let _ = execute_one(s, "SAVEPOINT sp", false, &mut out)?;
                let _ = execute_one(
                    s,
                    &format!("INSERT INTO t VALUES({}, {i})", i + 2),
                    false,
                    &mut out,
                )?;
                let _ = execute_one(s, "ROLLBACK TO sp", false, &mut out)?;
                let _ = execute_one(s, "RELEASE sp", false, &mut out)?;
            }
            assert_eq!(s.pager.observed.catalogs, cats);
            assert!(s.layout == layout);
            assert!(s.pager.schema_epoch == epoch);
            assert_eq!(s.rules.cache.units.len() as u64, units);
            assert!(s.pager.edits.named_marks == 0 && s.pager.edits.levels.len() == 1);
            let _ = execute_one(s, "SAVEPOINT keep", false, &mut out)?;
            let _ = execute_one(s, "INSERT INTO t VALUES(2000, 90)", false, &mut out)?;
            let _ = execute_one(s, "RELEASE keep", false, &mut out)?;
            let _ = execute_one(s, "COMMIT", false, &mut out)?;
            out.buf.clear();
            let _ = execute_one(s, "SELECT count(*), sum(v) FROM t", false, &mut out)?;
            assert_eq!(&*bytes_to_str(&out.buf)?, "2\t100\n");
            out.buf.clear();
            let _ = execute_one(s, "SELECT count(*), sum(x) FROM log", false, &mut out)?;
            assert_eq!(&*bytes_to_str(&out.buf)?, "2\t100\n");
            Ok(())
        })();
        out.release();
        result
    }
}

#[test]
fn transaction_deep_savepoint_index_duplicates_case_folding_statement_marks_and_cap() -> TestResult
{
    {
        let _fs = MemRoot::new();
        let _ = write_test_script("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        let s = write_session("/db", "/")?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let mut out = Output::memory();
        let result: Result<_, AnyError> = (|| {
            let _ = execute_one(s, "BEGIN", false, &mut out)?;
            // Push 200 internal statement marks interleaved with 64 named marks.
            for _ in 0u64..10 {
                let _ = push_mark(&mut s.pager, LevelName::Statement)?;
            }
            let d0 = push_mark(&mut s.pager, LevelName::Named("dup".to_string()))?;
            let mut m1 = LevelId { raw: 0 };
            for i in 1u64..20 {
                let mk = push_mark(&mut s.pager, LevelName::Named(format!("m{i}")))?;
                if i == 1 {
                    m1 = mk;
                }
                for _ in 0u64..5 {
                    let _ = push_mark(&mut s.pager, LevelName::Statement)?;
                }
            }
            assert_eq!(s.pager.edits.named_heads.len() as u64, VS_NAME_BUCKETS);
            let d1 = push_mark(&mut s.pager, LevelName::Named("DUP".to_string()))?;
            for i in 21u64..63 {
                let _ = push_mark(&mut s.pager, LevelName::Named(format!("m{i}")))?;
                for _ in 0u64..3 {
                    let _ = push_mark(&mut s.pager, LevelName::Statement)?;
                }
            }
            let d2 = push_mark(&mut s.pager, LevelName::Named("dUp".to_string()))?;
            assert!(s.pager.edits.named_marks == 64 && s.pager.edits.levels.len() > 250);
            let lvl_at_cap = s.pager.edits.levels.len() as u64;
            assert!(matches!(
                push_mark(&mut s.pager, LevelName::Named("overflow".to_string())),
                Err(Error::ResourceLimit)
            ));
            assert!(
                s.pager.edits.named_marks == 64 && s.pager.edits.levels.len() as u64 == lvl_at_cap
            );
            assert!(mark_named(&s.pager, "dup")? == d2 && mark_named(&s.pager, "M1")? == m1);
            assert!(matches!(
                mark_named(&s.pager, "missing"),
                Err(Error::Transaction)
            ));
            // ROLLBACK TO d1 keeps d1 on the stack while popping d2 and younger marks.
            rollback_to(&mut s.pager, d1)?;
            assert!(
                s.pager.edits.named_marks == 21
                    && s.pager.edits.levels.len() as u64 == d1.raw as u64 + 1
            );
            assert!(mark_named(&s.pager, "DUP")? == d1);
            assert!(matches!(
                mark_named(&s.pager, "m21"),
                Err(Error::Transaction)
            ));
            // RELEASE d1 removes d1 itself so lookup falls back to outer d0.
            assert!(matches!(
                release_to(&mut s.pager, d1)?,
                ReleaseAction::Continue
            ));
            assert!(s.pager.edits.named_marks == 20 && mark_named(&s.pager, "dUp")? == d0);
            // Re-pushing works after freeing slots below the cap.
            let _ = execute_one(s, "SAVEPOINT again", false, &mut out)?;
            assert_eq!(s.pager.edits.named_marks, 21);
            assert!(matches!(
                {
                    let level = mark_named(&s.pager, "AGAIN")?;
                    release_to(&mut s.pager, level)
                }?,
                ReleaseAction::Continue
            ));
            assert_eq!(s.pager.edits.named_marks, 20);
            let _ = execute_one(s, "ROLLBACK", false, &mut out)?;
            assert!(
                s.pager.edits.named_marks == 0
                    && s.pager.edits.named_heads.is_empty()
                    && s.pager.edits.levels.is_empty()
            );
            // COMMIT with open indexed savepoints also clears counters and index cleanly.
            let _ = execute_one(s, "BEGIN", false, &mut out)?;
            for i in 0u64..30 {
                let _ = execute_one(s, &format!("SAVEPOINT c{i}"), false, &mut out)?;
            }
            assert!(
                s.pager.edits.named_marks == 30
                    && s.pager.edits.named_heads.len() as u64 == VS_NAME_BUCKETS
            );
            let _ = execute_one(s, "COMMIT", false, &mut out)?;
            assert!(
                s.pager.edits.named_marks == 0
                    && s.pager.edits.named_heads.is_empty()
                    && s.pager.edits.levels.is_empty()
            );
            Ok(())
        })();
        out.release();
        result
    }
}

#[test]
fn transaction_savepoint_rollback_across_ddl_invalidates_catalog_layout_and_trigger_cache()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); CREATE TABLE log(x INT); CREATE TRIGGER trig_a AFTER INSERT ON t BEGIN INSERT INTO log VALUES(new.v); END")?;
        let mut st = db.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let run = 'try_58: {
            let _ = match db.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_58 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert_eq!(db.session.rules.cache.units.len() as u64, 1);
            let _ = match db.exec("SAVEPOINT s; DROP TRIGGER trig_a; CREATE TABLE extra(a INT); CREATE TRIGGER trig_b AFTER INSERT ON t BEGIN INSERT INTO log VALUES(new.v * 10); END") { Ok(v) => v, Err(e) => break 'try_58 Err(e) };
            let before_layout = db.session.layout;
            let before_epoch = db.session.pager.schema_epoch;
            match st.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_58 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT sum(x) FROM log") {
                    Ok(v) => v,
                    Err(e) => break 'try_58 Err(e),
                },
                80
            );
            let _ = match db.exec("ROLLBACK TO s") {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert!(db.session.layout != before_layout);
            assert!(db.session.pager.schema_epoch != before_epoch);
            assert_eq!(db.session.rules.cache.units.len() as u64, 0);
            assert!(matches!(
                db.exec("SELECT count(*) FROM extra"),
                Err(Error::NotFound)
            ));
            // Original trigger trig_a is restored and trig_b is gone.
            match st.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_58 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT sum(x) FROM log") {
                    Ok(v) => v,
                    Err(e) => break 'try_58 Err(e),
                },
                15
            );
            // A subsequent data-only ROLLBACK TO the same savepoint s does not re-invalidate.
            let layout2 = db.session.layout;
            let epoch2 = db.session.pager.schema_epoch;
            let cats2 = db.session.pager.observed.catalogs;
            let _ = match db.exec("ROLLBACK TO s") {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert!(
                db.session.layout == layout2
                    && db.session.pager.schema_epoch == epoch2
                    && db.session.pager.observed.catalogs == cats2
            );
            let _ = match db.exec("RELEASE s") {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            // Nested DDL across two savepoints unwinds cleanly one level at a time.
            let _ = match db.exec("SAVEPOINT outer_sp; CREATE TABLE a(x); SAVEPOINT inner_sp; CREATE TABLE b(x); ROLLBACK TO inner_sp") { Ok(v) => v, Err(e) => break 'try_58 Err(e) };
            assert!(matches!(
                db.exec("SELECT count(*) FROM b"),
                Err(Error::NotFound)
            ));
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM a") {
                    Ok(v) => v,
                    Err(e) => break 'try_58 Err(e),
                },
                0
            );
            let _ = match db.exec("ROLLBACK TO outer_sp; RELEASE outer_sp; COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            assert!(matches!(
                db.exec("SELECT count(*) FROM a"),
                Err(Error::NotFound)
            ));
            assert_eq!(
                match connection_int(db, "SELECT sum(x) FROM log") {
                    Ok(v) => v,
                    Err(e) => break 'try_58 Err(e),
                },
                10
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn transaction_read_only_savepoints_preserve_cap_duplicates_and_index_cleanup() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script("CREATE TABLE t(x INT); INSERT INTO t VALUES(42)")?;
        let s = read_session(acquire("/db", Access::Reader, "")?)?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let mut out = Output::memory();
        let result: Result<_, AnyError> = (|| {
            let _ = execute_one(s, "BEGIN", false, &mut out)?;
            let _ = execute_one(s, "SAVEPOINT ro0", false, &mut out)?;
            for i in 1u64..30 {
                let _ = execute_one(s, &format!("SAVEPOINT ro{i}"), false, &mut out)?;
            }
            assert!(
                s.pager.edits.named_marks == 30
                    && s.pager.edits.named_heads.len() as u64 == VS_NAME_BUCKETS
            );
            let _ = execute_one(s, "SAVEPOINT RO0", false, &mut out)?;
            assert_eq!(s.pager.edits.named_marks, 31);
            let _ = execute_one(s, "ROLLBACK TO ro0", false, &mut out)?;
            assert_eq!(s.pager.edits.named_marks, 31);
            let _ = execute_one(s, "RELEASE SAVEPOINT ro0", false, &mut out)?;
            assert_eq!(s.pager.edits.named_marks, 30);
            let _ = execute_one(s, "ROLLBACK TO ro10", false, &mut out)?;
            assert_eq!(s.pager.edits.named_marks, 11);
            let _ = execute_one(s, "RELEASE ro0", false, &mut out)?;
            assert!(s.pager.edits.named_marks == 0 && in_transaction(&s.pager));
            let _ = execute_one(s, "COMMIT", false, &mut out)?;
            assert!(!in_transaction(&s.pager) && s.pager.edits.named_heads.is_empty());
            // Standalone outer savepoint on a read-only connection and 64-mark cap.
            let _ = execute_one(s, "SAVEPOINT o0", false, &mut out)?;
            for i in 1u64..64 {
                let _ = execute_one(s, &format!("SAVEPOINT o{i}"), false, &mut out)?;
            }
            assert!(matches!(
                execute_one(s, "SAVEPOINT o64", false, &mut out),
                Err(Error::ResourceLimit)
            ));
            assert_eq!(s.pager.edits.named_marks, 64);
            let _ = execute_one(s, "RELEASE o0", false, &mut out)?;
            assert!(
                !in_transaction(&s.pager)
                    && s.pager.edits.named_marks == 0
                    && s.pager.edits.named_heads.is_empty()
            );
            Ok(())
        })();
        out.release();
        result
    }
}

#[test]
fn transaction_parse_control_fast_path_matches_full_lexer_on_edge_cases_and_errors() -> TestResult {
    assert!(matches!(parse_control(b"SAVEPOINT sp1")?, Control::Save(text_59) if text_59 == "sp1"));
    assert!(
        matches!(parse_control(b"  savepoint\t_A9\n\x0c")?, Control::Save(text_60) if text_60 == "_A9")
    );
    assert!(
        matches!(parse_control(b"SAVEPOINT SAVEPOINT")?, Control::Save(text_61) if text_61 == "SAVEPOINT")
    );
    assert!(
        matches!(parse_control(b"RELEASE sp1")?, Control::Release(text_62) if text_62 == "sp1")
    );
    assert!(
        matches!(parse_control(b"release savepoint Sp_2 ")?, Control::Release(text_63) if text_63 == "Sp_2")
    );
    assert!(
        matches!(parse_control(b"RELEASE SAVEPOINT SAVEPOINT")?, Control::Release(text_64) if text_64 == "SAVEPOINT")
    );
    assert!(matches!(parse_control(b"ROLLBACK")?, Control::Rollback));
    assert!(matches!(
        parse_control(b"rollback transaction")?,
        Control::Rollback
    ));
    assert!(
        matches!(parse_control(b"ROLLBACK TO sp1")?, Control::RollbackTo(text_65) if text_65 == "sp1")
    );
    assert!(
        matches!(parse_control(b"ROLLBACK TO SAVEPOINT sp1")?, Control::RollbackTo(text_66) if text_66 == "sp1")
    );
    assert!(
        matches!(parse_control(b"ROLLBACK TRANSACTION TO sp1")?, Control::RollbackTo(text_67) if text_67 == "sp1")
    );
    assert!(
        matches!(parse_control(b"rollback transaction to savepoint TO")?, Control::RollbackTo(text_68) if text_68 == "TO")
    );
    assert!(matches!(
        parse_control(b"BEGIN")?,
        Control::Begin(BeginMode::Deferred)
    ));
    assert!(matches!(
        parse_control(b"BEGIN TRANSACTION")?,
        Control::Begin(BeginMode::Deferred)
    ));
    assert!(matches!(
        parse_control(b"BEGIN DEFERRED TRANSACTION")?,
        Control::Begin(BeginMode::Deferred)
    ));
    assert!(matches!(
        parse_control(b"begin immediate")?,
        Control::Begin(BeginMode::Immediate)
    ));
    assert!(matches!(
        parse_control(b"BEGIN EXCLUSIVE TRANSACTION")?,
        Control::Begin(BeginMode::Exclusive)
    ));
    assert!(matches!(parse_control(b"COMMIT")?, Control::Commit));
    assert!(matches!(
        parse_control(b"COMMIT TRANSACTION")?,
        Control::Commit
    ));
    assert!(matches!(parse_control(b"END")?, Control::Commit));
    assert!(matches!(
        parse_control(b"END TRANSACTION")?,
        Control::Commit
    ));
    // Fallback forms: quotes, escapes, brackets, backticks, comments, $, named tx, long padding.
    assert!(
        matches!(parse_control(b"SAVEPOINT \"a\"\"b\"")?, Control::Save(text_69) if text_69 == "a\"b")
    );
    assert!(
        matches!(parse_control(b"SAVEPOINT [a b]")?, Control::Save(text_70) if text_70 == "a b")
    );
    assert!(
        matches!(parse_control(b"RELEASE `a``b`")?, Control::Release(text_71) if text_71 == "a`b")
    );
    assert!(
        matches!(parse_control(b"ROLLBACK /* c */ TO -- note\nsp1")?, Control::RollbackTo(text_72) if text_72 == "sp1")
    );
    assert!(
        matches!(parse_control(b"SAVEPOINT a\x24b")?, Control::Save(text_73) if text_73 == "a$b")
    );
    assert!(matches!(
        parse_control(b"ROLLBACK TRANSACTION txname")?,
        Control::Rollback
    ));
    assert!(
        matches!(parse_control(b"ROLLBACK TRANSACTION txname TO sp")?, Control::RollbackTo(text_74) if text_74 == "sp")
    );
    assert!(matches!(
        parse_control(b"BEGIN TRANSACTION txname")?,
        Control::Begin(BeginMode::Deferred)
    ));
    let mut pad = Bytes::new();
    for _ in 0u64..270 {
        pad.push(b' ');
    }
    pad.extend_from_slice(b"SAVEPOINT long_ok");
    assert!(matches!(parse_control(&pad)?, Control::Save(text_75) if text_75 == "long_ok"));
    // Invalid syntax and trailing tokens keep exact byte offsets from the full parser.
    assert!(matches!(parse_control(b""), Err(Error::Sql(0))));
    assert!(matches!(parse_control(b"   "), Err(Error::Sql(3))));
    assert!(matches!(parse_control(b"SAVEPOINT"), Err(Error::Sql(9))));
    assert!(matches!(
        parse_control(b"SAVEPOINT sp;"),
        Err(Error::Sql(12))
    ));
    assert!(matches!(
        parse_control(b"SAVEPOINT sp extra"),
        Err(Error::Sql(13))
    ));
    assert!(matches!(
        parse_control(b"SAVEPOINT 123"),
        Err(Error::Sql(10))
    ));
    assert!(matches!(
        parse_control(b"SAVEPOINT x'00'"),
        Err(Error::Sql(10))
    ));
    assert!(matches!(
        parse_control(b"RELEASE SAVEPOINT"),
        Err(Error::Sql(17))
    ));
    assert!(matches!(
        parse_control(b"RELEASE sp extra"),
        Err(Error::Sql(11))
    ));
    assert!(matches!(parse_control(b"ROLLBACK TO"), Err(Error::Sql(11))));
    assert!(matches!(
        parse_control(b"ROLLBACK TO SAVEPOINT"),
        Err(Error::Sql(21))
    ));
    assert!(matches!(
        parse_control(b"ROLLBACK TO sp extra"),
        Err(Error::Sql(15))
    ));
    assert!(matches!(parse_control(b"BEGIN foo"), Err(Error::Sql(6))));
    assert!(matches!(parse_control(b"COMMIT foo"), Err(Error::Sql(7))));
    assert!(matches!(
        parse_control(b"SAVEPOINT sp\x0b"),
        Err(Error::Sql(12))
    ));
    // End-to-end quoted/bracketed/commented savepoints via execute_script.
    {
        let _fs = MemRoot::new();
        let sql = "CREATE TABLE t(x INT); BEGIN; SAVEPOINT \"My\"\"Sp\"; INSERT INTO t VALUES(1); SAVEPOINT [My\"Sp]; INSERT INTO t VALUES(2); ROLLBACK /* ok */ TO `my\"sp`; RELEASE [MY\"SP]; SELECT count(*), sum(x) FROM t; COMMIT";
        assert_eq!(&*write_test_script(sql)?, "1\t1\n");
        Ok(())
    }
}
