use super::*;

// Regression tests for SQLite 3.55.0 changes(), total_changes(), and
// last_insert_rowid() semantics across failed DML, triggers, and FK actions.
pub fn dc_assert_counters(db: &mut Database, ch: i64, tot: i64, rid: i64) -> Result<(), Error> {
    assert_eq!(Database::changes(db), ch);
    assert_eq!(Database::total_changes(db), tot);
    assert_eq!(Database::last_insert_rowid(db), rid);
    let rows = db.query("SELECT changes(), total_changes(), last_insert_rowid()")?;
    assert_eq!(rows.rows.len() as u64, 1);
    assert!(matches!(&rows.rows[0].vals[0], OwnedVal::Int(a) if *a == ch));
    assert!(matches!(&rows.rows[0].vals[1], OwnedVal::Int(b) if *b == tot));
    assert!(matches!(&rows.rows[0].vals[2], OwnedVal::Int(c) if *c == rid));
    Ok(())
}

pub fn dc_step_all(st: &mut Statement, db: &mut Database) -> Result<(), Error> {
    loop {
        if st.step(db)? == StepResult::Done {
            return Ok(());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DcMode {
    ExecFast,
    ExecSlow,
    PrepFast,
    PrepSlow,
}

pub fn dc_case_one(
    mode: DcMode,
    setup: &str,
    stmt: &str,
    expect_ok: bool,
    ch: i64,
    tot: i64,
    rid: i64,
) -> Result<(), Error> {
    let fast = matches!(mode, DcMode::ExecFast | DcMode::PrepFast);
    let prepared = matches!(mode, DcMode::PrepFast | DcMode::PrepSlow);
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(if fast {
            "PRAGMA bsqlite_fast_paths=1"
        } else {
            "PRAGMA bsqlite_fast_paths=0"
        })?;
        if !setup.is_empty() {
            let _ = db.exec(setup)?;
        }
        let res = if prepared {
            let mut st = db.prepare(stmt)?;
            let stepped = dc_step_all(&mut st, db);
            dropin_finish_quiet(st, db);
            stepped
        } else {
            'try_1: {
                let _ = match db.exec(stmt) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(())
            }
        };
        if matches!(res, Ok(_)) != expect_ok {
            return Err(Error::Corrupt);
        }
        dc_assert_counters(db, ch, tot, rid)
    }
}

pub fn dc_case(
    setup: &str,
    stmt: &str,
    expect_ok: bool,
    ch: i64,
    tot: i64,
    rid: i64,
) -> Result<(), Error> {
    dc_case_one(DcMode::ExecFast, setup, stmt, expect_ok, ch, tot, rid)?;
    dc_case_one(DcMode::ExecSlow, setup, stmt, expect_ok, ch, tot, rid)?;
    dc_case_one(DcMode::PrepFast, setup, stmt, expect_ok, ch, tot, rid)?;
    dc_case_one(DcMode::PrepSlow, setup, stmt, expect_ok, ch, tot, rid)
}

#[test]
fn dml_counters_failed_multi_row_insert_retains_last_insert_rowid() -> TestResult {
    // Reproducer 05: row 1 (8) succeeds, row 2 (5) hits UNIQUE.
    dc_case(
        "CREATE TABLE t0(id INTEGER PRIMARY KEY, k INTEGER, v INTEGER, r REAL, s TEXT, b BLOB); INSERT INTO t0 VALUES(5, 32768, NULL, 1.0, '12', X'deadbeef')",
        "INSERT INTO t0 VALUES(8, 7, NULL, 1e20, 'ABC', X''), (5, X'ff', NULL, 1.5, 'hello', X'0102')",
        false,
        0,
        1,
        8,
    )?;
    // Reproducer 05b: row 1 (10) succeeds, row 2 (1e20) hits datatype mismatch.
    dc_case(
        "CREATE TABLE t0(id INTEGER PRIMARY KEY, k INTEGER, v INTEGER, r REAL, s TEXT, b BLOB)",
        "INSERT INTO t0 VALUES(10, 11, -1.0, 1.5, 'ABC', X'00'), (1e20, 11, 8, 1e20, NULL, NULL)",
        false,
        0,
        0,
        10,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)",
        "INSERT INTO t VALUES(10, 1), ('bad', 2)",
        false,
        0,
        0,
        10,
    )?;
    // 3 rows failing on row 3 (IPK and hidden rowid).
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5)",
        "INSERT INTO t VALUES(8), (9), (5)",
        false,
        0,
        1,
        9,
    )?;
    dc_case(
        "CREATE TABLE t(a INT UNIQUE); INSERT INTO t VALUES(10)",
        "INSERT INTO t VALUES(20), (30), (10)",
        false,
        0,
        1,
        3,
    )?;
    // Row 1 failure leaves prior last_insert_rowid untouched.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, u INT UNIQUE); INSERT INTO t VALUES(5, 50)",
        "INSERT INTO t VALUES(5, 51)",
        false,
        0,
        1,
        5,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, u INT UNIQUE); INSERT INTO t VALUES(5, 50)",
        "INSERT INTO t VALUES(8, 50)",
        false,
        0,
        1,
        5,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL); INSERT INTO t VALUES(5, 50)",
        "INSERT INTO t VALUES(8, NULL)",
        false,
        0,
        1,
        5,
    )?;
    // NOT NULL, CHECK, STRICT, FK failures on row 2.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL); INSERT INTO t VALUES(5, 50)",
        "INSERT INTO t VALUES(8, 80), (9, NULL)",
        false,
        0,
        1,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT CHECK(v > 0)); INSERT INTO t VALUES(5, 50)",
        "INSERT INTO t VALUES(8, 80), (9, -1)",
        false,
        0,
        1,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT) STRICT; INSERT INTO t VALUES(1,1),(2,2),(3,3)",
        "INSERT INTO t VALUES(8, 8), (9, 'bad')",
        false,
        0,
        3,
        8,
    )?;
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id)); INSERT INTO p VALUES(1)",
        "INSERT INTO c VALUES(10, 1), (11, 999)",
        false,
        0,
        1,
        11,
    )?;
    // AUTOINCREMENT row 2 failure retains row 1's allocated id.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT NOT NULL); INSERT INTO t(v) VALUES(1)",
        "INSERT INTO t(v) VALUES(2), (NULL)",
        false,
        0,
        1,
        2,
    )?;
    // WITHOUT ROWID never alters last_insert_rowid.
    dc_case(
        "CREATE TABLE r(id INTEGER PRIMARY KEY); INSERT INTO r VALUES(5); CREATE TABLE w(k INT PRIMARY KEY, v INT) WITHOUT ROWID; INSERT INTO w VALUES(1, 10)",
        "INSERT INTO w VALUES(2, 20), (1, 11)",
        false,
        0,
        2,
        5,
    )?;
    // INSERT ... SELECT and INSERT ... RETURNING failing on row 2.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5); CREATE TABLE s(x INT); INSERT INTO s VALUES(8), (5)",
        "INSERT INTO t SELECT x FROM s",
        false,
        0,
        3,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(1), (2), (5)",
        "INSERT INTO t VALUES(8), (9), (5) RETURNING id",
        false,
        0,
        3,
        9,
    )?;
    // UPDATE and DELETE failures leave last_insert_rowid untouched.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE); INSERT INTO t VALUES(5, 50), (6, 60)",
        "UPDATE t SET v = 55",
        false,
        0,
        2,
        6,
    )?;
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(pid INT REFERENCES p(id)); INSERT INTO p VALUES(1), (2); INSERT INTO c VALUES(2)",
        "DELETE FROM p",
        false,
        0,
        3,
        1,
    )?;
    Ok(())
}

#[test]
fn dml_counters_conflict_policies_upsert_and_transactions() -> TestResult {
    // OR ROLLBACK / OR FAIL / OR IGNORE / OR REPLACE.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(1), (2), (5)",
        "INSERT OR ROLLBACK INTO t VALUES(8), (5)",
        false,
        0,
        3,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5); BEGIN; INSERT INTO t VALUES(6)",
        "INSERT OR ROLLBACK INTO t VALUES(8), (5)",
        false,
        0,
        2,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(1), (2), (5)",
        "INSERT OR FAIL INTO t VALUES(8), (5), (9)",
        false,
        1,
        4,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5)",
        "INSERT OR FAIL INTO t VALUES(8), (9), (5), (10)",
        false,
        2,
        3,
        9,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(1), (2)",
        "INSERT OR FAIL INTO t VALUES(8), ('bad'), (9)",
        false,
        0,
        2,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5)",
        "INSERT OR IGNORE INTO t VALUES(8), (5)",
        true,
        1,
        2,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, u INT UNIQUE, v INT NOT NULL); INSERT INTO t VALUES(5, 50, 1)",
        "INSERT OR REPLACE INTO t VALUES(9, 50, 2), (6, 60, NULL)",
        false,
        0,
        1,
        9,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL); INSERT INTO t VALUES(5, 50)",
        "INSERT INTO t VALUES(8, 80), (5, NULL) ON CONFLICT(id) DO UPDATE SET v = excluded.v",
        false,
        0,
        1,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, u INT UNIQUE); INSERT INTO t VALUES(5, 50), (6, 60)",
        "INSERT INTO t VALUES(5, 55), (6, 55) ON CONFLICT(id) DO UPDATE SET u = excluded.u",
        false,
        0,
        2,
        6,
    )?;
    // UPDATE OR FAIL keeps prefix count and leaves last_insert_rowid unchanged.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE); INSERT INTO t VALUES(1, 10), (2, 20), (3, 30)",
        "UPDATE OR FAIL t SET v = CASE id WHEN 1 THEN 15 WHEN 2 THEN 30 ELSE 35 END",
        false,
        1,
        4,
        3,
    )?;
    // Explicit ROLLBACK / SAVEPOINT ROLLBACK TO preserve counters.
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5); BEGIN")?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(8), (5)"),
            Err(Error::Constraint)
        ));
        dc_assert_counters(db, 0, 1, 8)?;
        let _ = db.exec("ROLLBACK")?;
        dc_assert_counters(db, 0, 1, 8)?;
        let _ = db.exec("SAVEPOINT s1")?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(12), (5)"),
            Err(Error::Constraint)
        ));
        dc_assert_counters(db, 0, 1, 12)?;
        let _ = db.exec("ROLLBACK TO s1; RELEASE s1")?;
        dc_assert_counters(db, 0, 1, 12)?;
        let _ = db.exec("BEGIN; INSERT INTO t VALUES(15); ROLLBACK")?;
        dc_assert_counters(db, 1, 2, 15)?;
        // A subsequent 0-row UPDATE preserves total_changes and last_insert_rowid.
        let _ = db.exec("UPDATE t SET id = 99 WHERE id = 77")?;
        dc_assert_counters(db, 0, 2, 15)?;
    }
    // Deferred FK failing on autocommit vs explicit COMMIT.
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED); CREATE TABLE log(x INT); CREATE TRIGGER ai AFTER INSERT ON c BEGIN INSERT INTO log VALUES(1); END",
        "INSERT INTO c VALUES(10, 999)",
        false,
        0,
        1,
        10,
    )?;
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED); INSERT INTO p VALUES(1)",
        "INSERT INTO c VALUES(10, 1), (11, 999)",
        false,
        0,
        1,
        11,
    )?;
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED); CREATE TABLE log(x INT); CREATE TRIGGER ai AFTER INSERT ON c BEGIN INSERT INTO log VALUES(1); END; BEGIN; INSERT INTO c VALUES(10, 999)")?;
        dc_assert_counters(db, 1, 2, 10)?;
        assert!(matches!(db.exec("COMMIT"), Err(Error::Constraint)));
        dc_assert_counters(db, 1, 2, 10)?;
        Ok(())
    }
}

#[test]
fn dml_counters_triggers_and_completed_sub_statement_total_changes() -> TestResult {
    // Reproducer 07: BEFORE INSERT completes, outer fails NOT NULL on STRICT table.
    dc_case(
        "CREATE TABLE t1(id INT NOT NULL, k INT NOT NULL, v INT DEFAULT 7, PRIMARY KEY(id, k)) STRICT; CREATE TABLE tlog(id INTEGER PRIMARY KEY, x INT); CREATE TRIGGER trg1 BEFORE INSERT ON t1 BEGIN INSERT INTO tlog(x) VALUES(NEW.v); END",
        "INSERT INTO t1 VALUES(1, NULL, NULL)",
        false,
        0,
        1,
        0,
    )?;
    // Reproducer 07b: row 1 inserts + AFTER INSERT completes, row 2 fails NOT NULL.
    dc_case(
        "CREATE TABLE t1(id INTEGER PRIMARY KEY, k INT NOT NULL, v INT); CREATE TABLE tlog(id INTEGER PRIMARY KEY, x INT); CREATE TRIGGER trg1 AFTER INSERT ON t1 BEGIN INSERT INTO tlog(x) VALUES(NEW.v); END",
        "INSERT INTO t1 VALUES(2, 8, -1), (1, NULL, 0)",
        false,
        0,
        1,
        2,
    )?;
    // BEFORE + AFTER triggers across multi-row INSERT failing on row 2.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE); CREATE TABLE log(id INTEGER PRIMARY KEY, x INT); INSERT INTO t VALUES(5, 50); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log(id, x) VALUES(900 + new.id, new.id); END; CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO log(id, x) VALUES(950 + new.id, new.id); END",
        "INSERT INTO t VALUES(8, 80), (5, 51)",
        false,
        0,
        4,
        8,
    )?;
    // BEFORE trigger on CHECK, UNIQUE, MISMATCH, STRICT, and WITHOUT ROWID.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT CHECK(v > 0)); CREATE TABLE log(x INT); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(new.id); END",
        "INSERT INTO t VALUES(10, -1)",
        false,
        0,
        1,
        0,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); CREATE TABLE log(x INT); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(1); END",
        "INSERT INTO t VALUES('bad', 1)",
        false,
        0,
        0,
        0,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT) STRICT; CREATE TABLE log(x INT); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(1); END",
        "INSERT INTO t VALUES(10, 'bad')",
        false,
        0,
        0,
        0,
    )?;
    dc_case(
        "CREATE TABLE r(id INTEGER PRIMARY KEY); INSERT INTO r VALUES(5); CREATE TABLE w(k INT PRIMARY KEY, v INT NOT NULL) WITHOUT ROWID; CREATE TABLE log(id INTEGER PRIMARY KEY); CREATE TRIGGER bi BEFORE INSERT ON w BEGIN INSERT INTO log VALUES(99); END",
        "INSERT INTO w VALUES(1, NULL)",
        false,
        0,
        2,
        5,
    )?;
    // Multi-row INSERT, UPDATE, and DELETE completing inside BEFORE trigger.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL); CREATE TABLE log(x INT); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(1), (2), (3); END",
        "INSERT INTO t VALUES(10, NULL)",
        false,
        0,
        3,
        0,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL); CREATE TABLE log(x INT); INSERT INTO log VALUES(1), (2), (3); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN UPDATE log SET x = x + 10 WHERE x <= 2; DELETE FROM log WHERE x = 3; END",
        "INSERT INTO t VALUES(10, NULL)",
        false,
        0,
        6,
        3,
    )?;
    // Inner multi-row INSERT/UPDATE failing mid-statement does NOT add its partial count.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); CREATE TABLE log(x INT UNIQUE); INSERT INTO log VALUES(2); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(1), (2); END",
        "INSERT INTO t VALUES(10, 1)",
        false,
        0,
        1,
        1,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); CREATE TABLE log(x INT UNIQUE); INSERT INTO log VALUES(2); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(1); INSERT INTO log VALUES(2); END",
        "INSERT INTO t VALUES(10, 1)",
        false,
        0,
        2,
        1,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(x INT UNIQUE); CREATE TABLE log2(y INT); INSERT INTO log VALUES(2); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(1), (2); END; CREATE TRIGGER la AFTER INSERT ON log BEGIN INSERT INTO log2 VALUES(new.x); END",
        "INSERT INTO t VALUES(10)",
        false,
        0,
        2,
        1,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE u(id INTEGER PRIMARY KEY, v INT UNIQUE); INSERT INTO u VALUES(1, 10), (2, 20); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN UPDATE u SET v = 99; END",
        "INSERT INTO t VALUES(5)",
        false,
        0,
        2,
        2,
    )?;
    // Inner INSERT OR FAIL failing on row 2 still does not add its partial inner count.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(x INT UNIQUE); INSERT INTO t VALUES(1); INSERT INTO log VALUES(2); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT OR FAIL INTO log VALUES(1), (2); END",
        "INSERT INTO t VALUES(10)",
        false,
        0,
        2,
        1,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(x INT UNIQUE); INSERT INTO t VALUES(1); INSERT INTO log VALUES(2); CREATE TRIGGER bi BEFORE INSERT ON t WHEN new.id = 10 BEGIN INSERT OR FAIL INTO log VALUES(1), (2); END",
        "INSERT OR FAIL INTO t VALUES(8), (10), (12)",
        false,
        1,
        3,
        8,
    )?;
    // RAISE(ABORT / ROLLBACK / FAIL / IGNORE) and trigger last_insert_rowid restoration.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(999); SELECT RAISE(ABORT, 'x'); END",
        "INSERT INTO t VALUES(8)",
        false,
        0,
        2,
        5,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO log VALUES(999); SELECT RAISE(ABORT, 'x'); END",
        "INSERT INTO t VALUES(8)",
        false,
        0,
        2,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(x INT); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(1); SELECT RAISE(ROLLBACK, 'x'); END",
        "INSERT INTO t VALUES(10)",
        false,
        0,
        1,
        0,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(x INT); INSERT INTO t VALUES(1), (2); CREATE TRIGGER ai AFTER INSERT ON t WHEN new.id = 8 BEGIN INSERT INTO log VALUES(1); SELECT RAISE(FAIL, 'x'); END",
        "INSERT INTO t VALUES(8), (9)",
        false,
        1,
        4,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(x INT); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(1); SELECT RAISE(IGNORE); END",
        "INSERT INTO t VALUES(10)",
        true,
        0,
        1,
        0,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5); INSERT INTO log VALUES(20); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO log VALUES(10), (20); END",
        "INSERT INTO t VALUES(8)",
        false,
        0,
        2,
        8,
    )?;
    // Outer INSERT OR FAIL with BEFORE/AFTER triggers.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE); CREATE TABLE log(x INT); INSERT INTO t VALUES(5, 50); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(new.id); END",
        "INSERT OR FAIL INTO t VALUES(8, 80), (5, 51)",
        false,
        1,
        4,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE); CREATE TABLE log(x INT); INSERT INTO t VALUES(5, 50); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO log VALUES(new.id); END",
        "INSERT OR FAIL INTO t VALUES(8, 80), (5, 51)",
        false,
        1,
        3,
        8,
    )?;
    // Nested triggers (B completes, A fails) and UPDATE/DELETE/INSTEAD OF triggers.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE a(id INTEGER PRIMARY KEY); CREATE TABLE b(id INTEGER PRIMARY KEY); CREATE TRIGGER ta BEFORE INSERT ON t BEGIN INSERT INTO a VALUES(100); SELECT RAISE(ABORT, 'a'); END; CREATE TRIGGER tb BEFORE INSERT ON a BEGIN INSERT INTO b VALUES(200), (201); END",
        "INSERT INTO t VALUES(10)",
        false,
        0,
        3,
        0,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE a(id INTEGER PRIMARY KEY, v INT NOT NULL); CREATE TABLE b(id INTEGER PRIMARY KEY); CREATE TRIGGER ta BEFORE INSERT ON t BEGIN INSERT INTO a VALUES(100, NULL); END; CREATE TRIGGER tb BEFORE INSERT ON a BEGIN INSERT INTO b VALUES(200); END",
        "INSERT INTO t VALUES(10)",
        false,
        0,
        1,
        0,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE); CREATE TABLE log(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(1, 10), (2, 20); CREATE TRIGGER bu BEFORE UPDATE ON t BEGIN INSERT INTO log VALUES(999); END",
        "UPDATE t SET v = 20 WHERE id = 1",
        false,
        0,
        3,
        2,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE); CREATE TABLE log(x INT); INSERT INTO t VALUES(1, 10), (2, 20); CREATE TRIGGER au AFTER UPDATE ON t BEGIN INSERT INTO log VALUES(new.id); END",
        "UPDATE t SET v = 15",
        false,
        0,
        3,
        2,
    )?;
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(pid INT REFERENCES p(id)); CREATE TABLE log(x INT); INSERT INTO p VALUES(1); INSERT INTO c VALUES(1); CREATE TRIGGER bd BEFORE DELETE ON p BEGIN INSERT INTO log VALUES(old.id); END",
        "DELETE FROM p",
        false,
        0,
        3,
        1,
    )?;
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(pid INT REFERENCES p(id)); CREATE TABLE log(x INT); INSERT INTO p VALUES(1); INSERT INTO c VALUES(1); CREATE TRIGGER ad AFTER DELETE ON p BEGIN INSERT INTO log VALUES(old.id); END",
        "DELETE FROM p",
        false,
        0,
        3,
        1,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL); CREATE TABLE log(x INT); CREATE VIEW v AS SELECT id, v FROM t; CREATE TRIGGER io INSTEAD OF INSERT ON v BEGIN INSERT INTO log VALUES(new.id); INSERT INTO t VALUES(new.id, new.v); END",
        "INSERT INTO v VALUES(1, 10), (2, NULL)",
        false,
        0,
        3,
        0,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL); CREATE TABLE log(x INT); INSERT INTO t VALUES(5, 50); CREATE TRIGGER bu BEFORE UPDATE ON t BEGIN INSERT INTO log VALUES(1); END",
        "INSERT INTO t VALUES(5, 60) ON CONFLICT(id) DO UPDATE SET v = NULL",
        false,
        0,
        2,
        5,
    )?;
    // INSERT OR REPLACE victim with recursive_triggers=ON: only trigger insert counts.
    dc_case(
        "PRAGMA recursive_triggers=ON; CREATE TABLE t(id INTEGER PRIMARY KEY, u INT UNIQUE, v INT NOT NULL); INSERT INTO t VALUES(1, 10, 1); CREATE TABLE log(x INT); CREATE TRIGGER bd BEFORE DELETE ON t BEGIN INSERT INTO log VALUES(1); END",
        "INSERT OR REPLACE INTO t VALUES(2, 10, 2), (3, 30, NULL)",
        false,
        0,
        2,
        2,
    )?;
    // INSERT ... RETURNING with AFTER INSERT trigger failing on row 2, plus RAISE(IGNORE) and OR IGNORE with BI trigger.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO log VALUES(new.id); END",
        "INSERT INTO t VALUES(8), (5) RETURNING id",
        false,
        0,
        2,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(x INT); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO log VALUES(1); SELECT RAISE(IGNORE); END",
        "INSERT INTO t VALUES(10)",
        true,
        1,
        2,
        10,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE); CREATE TABLE log(x INT); INSERT INTO t VALUES(5, 50); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(new.id); END",
        "INSERT OR IGNORE INTO t VALUES(5, 51)",
        true,
        0,
        2,
        5,
    )?;
    // Two BEFORE triggers (newest-first): first finishes (+1), second raises ABORT.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(x INT); CREATE TRIGGER bi_old BEFORE INSERT ON t BEGIN SELECT RAISE(ABORT, 'old'); END; CREATE TRIGGER bi_new BEFORE INSERT ON t BEGIN INSERT INTO log VALUES(1); END",
        "INSERT INTO t VALUES(10)",
        false,
        0,
        1,
        0,
    )?;
    // UPSERT DO UPDATE / DO NOTHING succeeding.
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(5, 50)",
        "INSERT INTO t VALUES(8, 80), (5, 55) ON CONFLICT(id) DO UPDATE SET v = excluded.v",
        true,
        2,
        3,
        8,
    )?;
    dc_case(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(5, 50)",
        "INSERT INTO t VALUES(8, 80), (5, 55) ON CONFLICT(id) DO NOTHING",
        true,
        1,
        2,
        8,
    )?;
    Ok(())
}

#[test]
fn dml_counters_fk_cascade_completion_and_live_trigger_total_changes() -> TestResult {
    // Completed FK cascade counts when AFTER DELETE or later parent row fails.
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON DELETE CASCADE); INSERT INTO p VALUES(1); INSERT INTO c VALUES(10, 1), (11, 1); CREATE TRIGGER pd AFTER DELETE ON p BEGIN SELECT RAISE(ABORT, 'x'); END",
        "DELETE FROM p",
        false,
        0,
        5,
        11,
    )?;
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON DELETE SET NULL); INSERT INTO p VALUES(1), (2); INSERT INTO c VALUES(10, 1), (11, 1); CREATE TRIGGER pd BEFORE DELETE ON p WHEN old.id = 2 BEGIN SELECT RAISE(ABORT, 'x'); END",
        "DELETE FROM p",
        false,
        0,
        6,
        11,
    )?;
    // Aborted mid-cascade does NOT count the first child's delete, only its finished trigger.
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON DELETE CASCADE); INSERT INTO p VALUES(1); INSERT INTO c VALUES(10, 1), (11, 1); CREATE TRIGGER cd BEFORE DELETE ON c WHEN old.id = 11 BEGIN SELECT RAISE(ABORT, 'c11'); END",
        "DELETE FROM p",
        false,
        0,
        3,
        11,
    )?;
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON DELETE CASCADE); CREATE TABLE log(x INT); INSERT INTO p VALUES(1); INSERT INTO c VALUES(10, 1), (11, 1); CREATE TRIGGER cd1 AFTER DELETE ON c WHEN old.id = 10 BEGIN INSERT INTO log VALUES(old.id); END; CREATE TRIGGER cd2 BEFORE DELETE ON c WHEN old.id = 11 BEGIN SELECT RAISE(ABORT, 'c11'); END",
        "DELETE FROM p",
        false,
        0,
        4,
        11,
    )?;
    dc_case(
        "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON UPDATE CASCADE); INSERT INTO p VALUES(1); INSERT INTO c VALUES(10, 1), (11, 1); CREATE TRIGGER cu BEFORE UPDATE ON c WHEN old.id = 11 BEGIN SELECT RAISE(ABORT, 'u11'); END",
        "UPDATE p SET id = 2 WHERE id = 1",
        false,
        0,
        3,
        11,
    )?;
    // Live total_changes() only increments when a nested command finishes (not per row).
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE a(id INTEGER PRIMARY KEY); CREATE TABLE log(k TEXT, c INT, tc INT); CREATE TRIGGER bi BEFORE INSERT ON t BEGIN INSERT INTO a VALUES(10),(11); INSERT INTO log VALUES('after-a', changes(), total_changes()); END; CREATE TRIGGER a_ai AFTER INSERT ON a BEGIN INSERT INTO log VALUES('ai-'||new.id, changes(), total_changes()); END; INSERT INTO t VALUES(1); SELECT k, c, tc FROM log ORDER BY rowid;",
        )?;
        assert_eq!(&*got, "ai-10\t0\t0\nai-11\t0\t1\nafter-a\t2\t4\n");
    }
    // Live total_changes() inside child AFTER DELETE does not yet include the cascade itself.
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id) ON DELETE CASCADE); CREATE TABLE log(k TEXT, c INT, tc INT); INSERT INTO p VALUES(1); INSERT INTO c VALUES(10,1),(11,1); CREATE TRIGGER cd AFTER DELETE ON c BEGIN INSERT INTO log VALUES('cd-'||old.id, changes(), total_changes()); END; CREATE TRIGGER pd AFTER DELETE ON p BEGIN INSERT INTO log VALUES('pd', changes(), total_changes()); END; DELETE FROM p WHERE id=1; SELECT k, c, tc FROM log ORDER BY rowid;",
        )?;
        assert_eq!(&*got, "cd-10\t2\t3\ncd-11\t2\t4\npd\t2\t7\n");
    }
    // Prior stale attempt is never leaked when a later statement fails before execute_dml.
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(5)")?;
        assert!(matches!(
            db.exec("INSERT INTO missing_table VALUES(1)"),
            Err(_)
        ));
        dc_assert_counters(db, 0, 1, 5)?;
        Ok(())
    }
}

#[test]
fn dml_counters_parked_concurrent_reader_does_not_clobber_aborted_counters() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE r(id INTEGER PRIMARY KEY); INSERT INTO r VALUES(1), (2); CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL); CREATE TABLE log(x INT); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO log VALUES(new.id); END")?;
        let mut rd = db.prepare("SELECT id FROM r ORDER BY id")?;
        let run = 'try_2: {
            assert!(
                (match rd.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
            );
            let mut wr = match db.prepare("INSERT INTO t VALUES(8, 80), (9, NULL)") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let wres = dc_step_all(&mut wr, db);
            dropin_finish_quiet(wr, db);
            assert!(matches!(wres, Err(Error::Constraint)));
            match dc_assert_counters(db, 0, 3, 8) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match rd.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match rd.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            match dc_assert_counters(db, 0, 3, 8) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }
            Ok(())
        };
        dropin_finish_quiet(rd, db);
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn dml_counters_cancelled_returning_drain_publishes_aborted_total_and_last_insert_rowid()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-ret-cancel", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY); CREATE TABLE log(x INT); CREATE TRIGGER ai AFTER INSERT ON t BEGIN INSERT INTO log VALUES(new.id); END")?;
        let mut st = db.prepare("INSERT INTO t VALUES(8), (9) RETURNING id")?;
        let stepped = st.step(db);
        let closed = match Statement::cancel(st, db) {
            StatementEnd::Closed => true,
            StatementEnd::Failed(_) => false,
            StatementEnd::WrongOwner(s) => {
                release_statement(s);
                false
            }
        };
        assert!(matches!(stepped, Ok(StepResult::Row)));
        assert!(closed);
        dc_assert_counters(db, 0, 2, 9)?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 0);
        assert_eq!(connection_int(db, "SELECT count(*) FROM log")?, 0);
        Ok(())
    }
}

#[test]
fn dml_counters_fast_inside_insert_saturates_total_changes_at_i64_max() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-sat-inside", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(10, 1)")?;
        let _ = db.exec("BEGIN")?;
        let mut st = db.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        db.session.pager.sql.total_changes = i64::MAX;
        let r = 'try_3: {
            match st.bind(1, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        dropin_finish_quiet(st, db);
        if let Err(e) = r {
            return Err(e.into());
        }
        assert_eq!(db.total_changes(), i64::MAX);
        let _ = db.exec("COMMIT")?;
        assert_eq!(db.total_changes(), i64::MAX);
        Ok(())
    }
}

#[test]
fn sqlite_sequence_rename_and_drop_update_every_duplicate_row_including_case_equal_rename()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-seq-dup", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT); INSERT INTO t(v) VALUES(1); INSERT INTO sqlite_sequence VALUES('t', 99)")?;
        let _ = db.exec("ALTER TABLE t RENAME TO t2")?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM sqlite_sequence WHERE name = 't'")?,
            0
        );
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM sqlite_sequence WHERE name = 't2'")?,
            2
        );
        assert_eq!(
            connection_int(db, "SELECT sum(seq) FROM sqlite_sequence WHERE name = 't2'")?,
            100
        );
        // Direct case-equal seq_rename must terminate and update every matching row.
        let _ = db.exec("BEGIN IMMEDIATE")?;
        fresh_catalog(&mut db.session)?;
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let snap_cat = cat.clone();
        seq_rename(&mut db.session.pager, &snap_cat, "t2", "T2")?;
        let _ = db.exec("COMMIT")?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM sqlite_sequence WHERE name = 'T2'")?,
            2
        );
        assert_eq!(
            connection_int(db, "SELECT sum(seq) FROM sqlite_sequence WHERE name = 'T2'")?,
            100
        );
        let _ = db.exec("DROP TABLE t2")?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM sqlite_sequence")?,
            0
        );
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT); INSERT INTO t(v) VALUES(7)")?;
        assert_eq!(connection_int(db, "SELECT max(id) FROM t")?, 1);
        Ok(())
    }
}

pub fn dml_check_keyed_body(db: &mut Database, key: SipKey) -> Result<(), Error> {
    let probe: &[u8] = b"p4c-membership-key-check";
    let want_h = key.hash13(probe);
    assert_eq!(db.session.hash_key.hash13(probe), want_h);
    assert_eq!(db.session.exec.hash_key.hash13(probe), want_h);
    let _ = db.exec("CREATE TABLE dict(s TEXT); INSERT INTO dict VALUES ('k0'),('k1'),('k2'),('k3'),('k4'),('k5'),('k6'),('k7'),('k2'),(NULL);")?;
    let _ =
        db.exec("CREATE TABLE items(id INTEGER PRIMARY KEY, s TEXT, a INT, b TEXT, hit INT);")?;
    let _ = db.exec("CREATE TABLE pairs(a INT, b TEXT);")?;
    // >16 row-value pairs so index_row_in enters its hashed SecureMap path (threshold 16).
    for i in 0i64..18 {
        let _ = db.exec(&Str::from(format!(
            "INSERT INTO pairs VALUES ({i}, 'p{i}')"
        )))?;
    }
    let _ = db.exec("INSERT INTO pairs VALUES (2, 'p2'), (NULL, 'p0')")?;
    for i in 0i64..24 {
        let s = if i == 23 {
            Str::lit("NULL")
        } else {
            Str::from(format!("'k{}'", i % 12))
        };
        let _ = db.exec(&Str::from(format!(
            "INSERT INTO items VALUES ({i}, {s}, {i}, 'p{i}', 0)"
        )))?;
    }
    // 1. index_set past small mode (>4 distinct non-integer keys, duplicates, NULL).
    assert_eq!(
        connection_int(
            db,
            "SELECT count(*) FROM items WHERE s IN (SELECT s FROM dict)"
        )?,
        16
    );
    assert_eq!(
        connection_int(
            db,
            "SELECT count(*) FROM items WHERE s NOT IN (SELECT s FROM dict WHERE s IS NOT NULL)"
        )?,
        7
    );
    assert_eq!(
        connection_int(
            db,
            "SELECT count(*) FROM items WHERE s NOT IN (SELECT s FROM dict)"
        )?,
        0
    );
    // 2. index_row_in past 16-row linear threshold (duplicates + NULL + eval_row_set UNKNOWN path).
    assert_eq!(
        connection_int(
            db,
            "SELECT count(*) FROM items WHERE (a, b) IN (SELECT a, b FROM pairs)"
        )?,
        18
    );
    assert_eq!(
        connection_int(
            db,
            "SELECT count(*) FROM items WHERE (a, b) NOT IN (SELECT a, b FROM pairs WHERE a IS NOT NULL)"
        )?,
        6
    );
    assert_eq!(
        connection_int(
            db,
            "SELECT count(*) FROM (SELECT 99 AS a, 'p0' AS b) WHERE (a, b) NOT IN (SELECT a, b FROM pairs)"
        )?,
        0
    );
    assert_eq!(
        connection_int(
            db,
            "SELECT count(*) FROM (SELECT 99 AS a, 'p99' AS b) WHERE (a, b) NOT IN (SELECT a, b FROM pairs)"
        )?,
        1
    );
    assert_eq!(
        connection_int(
            db,
            "SELECT count(*) FROM (SELECT NULL AS a, 'p0' AS b) WHERE (a, b) NOT IN (SELECT a, b FROM pairs)"
        )?,
        0
    );
    // 3. Direct resolve_dml_subset_with_key pin: SipKey stamping and SecureMap promotion
    //    for both want_filter = true (index_set) and false (index_row_in + cached resolved_write).
    let upd_sql = Str::lit(
        "UPDATE items SET hit = CASE WHEN (a, b) IN (SELECT a, b FROM pairs) THEN 2 ELSE 1 END WHERE s IN (SELECT s FROM dict)",
    );
    {
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt);
        };
        let prog = compile_session(&upd_sql, cat, &[], &[])?;
        let ProgramBody::Update(m) = &prog.body else {
            return Err(Error::Corrupt);
        };
        assert!(m.deferred);
        let ChangeTarget::Table(tid) = m.target else {
            return Err(Error::Corrupt);
        };
        let t = &cat.schema.tables[tid.raw as usize];
        let flags = validate_deferred_query(&mut db.session.pager, cat, t, &m.alias, &m.query)?;
        let mut cache = init_sub_cache(&flags);
        let in_filter = filter_mask(&m.query);
        let row = WriteRow {
            id: 0,
            vals: Vec::new(),
        };
        let q_flt = resolve_dml_subset_with_key(
            &mut db.session.pager,
            cat,
            t,
            &m.alias,
            &m.query,
            &row,
            &mut cache,
            true,
            &in_filter,
            key,
        )?;
        assert_eq!(q_flt.sets.len() as u64, 1);
        assert_eq!(q_flt.sets[0].hash_key.hash13(probe), want_h);
        assert!(!q_flt.sets[0].int_set.active && q_flt.sets[0].index.len() == 8);
        let cloned = clone_between_membership(&q_flt.sets[0], BetweenMode::CondTrue);
        assert!(cloned.hash_key.hash13(probe) == want_h && cloned.index.len() == 0);
        let q_set = resolve_dml_subset_with_key(
            &mut db.session.pager,
            cat,
            t,
            &m.alias,
            &m.query,
            &row,
            &mut cache,
            false,
            &in_filter,
            key,
        )?;
        assert_eq!(q_set.sets.len() as u64, 1);
        assert_eq!(q_set.sets[0].hash_key.hash13(probe), want_h);
        assert!(!q_set.sets[0].int_set.active && q_set.sets[0].index.len() == 18);
        // Second call hits cache[0].resolved_write and preserves stamped hash_key + index.
        let q_set2 = resolve_dml_subset_with_key(
            &mut db.session.pager,
            cat,
            t,
            &m.alias,
            &m.query,
            &row,
            &mut cache,
            false,
            &in_filter,
            key,
        )?;
        assert_eq!(q_set2.sets.len() as u64, 1);
        assert_eq!(q_set2.sets[0].hash_key.hash13(probe), want_h);
        assert_eq!(q_set2.sets[0].index.len(), 18);
    }
    // 4. Deferred DML UPDATE WHERE + SET subqueries end-to-end.
    let _ = db.exec(&upd_sql)?;
    assert_eq!(
        connection_int(db, "SELECT count(*) FROM items WHERE hit = 2")?,
        14
    );
    assert_eq!(
        connection_int(db, "SELECT count(*) FROM items WHERE hit = 1")?,
        2
    );
    assert_eq!(
        connection_int(db, "SELECT count(*) FROM items WHERE hit = 0")?,
        8
    );
    // 5. DELETE with IN subquery (SubqueryKind.Membership, not ExprKind.InList).
    let _ = db.exec("DELETE FROM items WHERE s IN (SELECT s FROM dict)")?;
    assert_eq!(connection_int(db, "SELECT count(*) FROM items")?, 8);
    Ok(())
}

pub fn dml_run_keyed_subquery_probe(key: SipKey) -> Result<(), Error> {
    let mut db = Database::open_memory_rw_with_key(key)?;
    let res: Result<(), Error> = dml_check_keyed_body(&mut db, key);
    Database::close(db);
    if let Err(e) = res {
        return Err(e);
    };
    Ok(())
}

#[test]
fn membership_index_stamps_sipkey_and_promotes_hashed_text_row_value_in_across_dml_and_select()
-> TestResult {
    let k1 = SipKey::from_bytes([
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        0x10,
    ]);
    let k2 = SipKey::from_bytes([
        0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd,
        0xef,
    ]);
    let probe: &[u8] = b"p4c-membership-key-check";
    let z = default_hash_key().hash13(probe);
    assert!(k1.hash13(probe) != z && k2.hash13(probe) != z && k1.hash13(probe) != k2.hash13(probe));
    {
        let _fs = MemRoot::new();

        dml_run_keyed_subquery_probe(k1)?;
        dml_run_keyed_subquery_probe(k2)?;
        Ok(())
    }
}

#[test]
fn dml_counters_failed_insert_foreign_key_updates_last_insert_rowid_per_sqlite_3_55() -> TestResult
{
    let base = "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id)); INSERT INTO p VALUES(1); INSERT INTO c VALUES(10, 1)";
    // Single-row VALUES / DEFAULT VALUES without statement-journal features preserve prior rowid.
    // Immediate vs deferred FK on the same table, and PRAGMA defer_foreign_keys = ON in autocommit.
    // Multi-row VALUES (including ignored first row), INSERT ... SELECT, OR REPLACE, RETURNING,
    // ON CONFLICT DO UPDATE, and INSERT triggers (even WHEN 0) run OP_Insert first and advance rowid.
    // OR REPLACE and UPSERT only defer the FK check past OP_Insert when an active unique
    // constraint's winning handler is OR REPLACE or a DO UPDATE that fires an UPDATE trigger
    // or assigns a child FK column or referenced parent key.
    let cases: &[(Str, Str, bool, i64, i64, i64)] = &[
        (
            Str::new(),
            Str::lit("INSERT INTO c VALUES(20, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c VALUES(NULL, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c VALUES(10 + 10, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit("CREATE TABLE c2(id INTEGER PRIMARY KEY, pid INT UNIQUE REFERENCES p(id))"),
            Str::lit("INSERT INTO c2 VALUES(20, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE x(id INTEGER PRIMARY KEY, v INT UNIQUE); CREATE TABLE c2(id INTEGER PRIMARY KEY, pid INT REFERENCES x(v))",
            ),
            Str::lit("INSERT INTO c2 VALUES(20, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit("INSERT OR ROLLBACK INTO c VALUES(20, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit("INSERT OR FAIL INTO c VALUES(20, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit("INSERT OR IGNORE INTO c VALUES(20, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c VALUES(20, 999) ON CONFLICT DO NOTHING"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c VALUES(20, 999) ON CONFLICT(id) DO NOTHING"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit("CREATE TABLE c2(pid INT REFERENCES p(id))"),
            Str::lit("INSERT INTO c2 VALUES(999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE c2(id INTEGER PRIMARY KEY AUTOINCREMENT, pid INT REFERENCES p(id))",
            ),
            Str::lit("INSERT INTO c2 VALUES(20, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE c2(id INTEGER PRIMARY KEY, pid INT DEFAULT 999 REFERENCES p(id))",
            ),
            Str::lit("INSERT INTO c2 DEFAULT VALUES"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit("CREATE TABLE s(id INTEGER PRIMARY KEY, pid INT REFERENCES s(id))"),
            Str::lit("INSERT INTO s VALUES(20, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit("CREATE TABLE s(id INTEGER PRIMARY KEY, pid INT REFERENCES s(id))"),
            Str::lit("INSERT INTO s VALUES(20, 20)"),
            true,
            1,
            3,
            20,
        ),
        (
            Str::lit(
                "CREATE TRIGGER cd AFTER DELETE ON c BEGIN SELECT 1; END; CREATE TRIGGER pi AFTER INSERT ON p BEGIN SELECT 1; END",
            ),
            Str::lit("INSERT INTO c VALUES(20, 999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit("BEGIN; INSERT INTO c VALUES(15, 1)"),
            Str::lit("INSERT INTO c VALUES(20, 999)"),
            false,
            0,
            3,
            15,
        ),
        (
            Str::lit(
                "CREATE TABLE m(id INTEGER PRIMARY KEY, a INT REFERENCES p(id), b INT REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED)",
            ),
            Str::lit("INSERT INTO m VALUES(20, 999, 1)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE m(id INTEGER PRIMARY KEY, a INT REFERENCES p(id), b INT REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED)",
            ),
            Str::lit("INSERT INTO m VALUES(20, 1, 999)"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit("PRAGMA defer_foreign_keys=ON"),
            Str::lit("INSERT INTO c VALUES(20, 999)"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c VALUES(30, 1), (40, 999)"),
            false,
            0,
            2,
            40,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c VALUES(30, 999), (40, 1)"),
            false,
            0,
            2,
            40,
        ),
        (
            Str::new(),
            Str::lit("INSERT OR IGNORE INTO c VALUES(10, 1), (20, 999)"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c SELECT 20, 999"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::new(),
            Str::lit("INSERT OR REPLACE INTO c VALUES(20, 999)"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c VALUES(20, 999) RETURNING id"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c VALUES(20, 999) ON CONFLICT(id) DO UPDATE SET pid=1"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit(
                "CREATE TABLE l(x INT); CREATE TRIGGER bi BEFORE INSERT ON c WHEN 0 BEGIN INSERT INTO l VALUES(1); END",
            ),
            Str::lit("INSERT INTO c VALUES(20, 999)"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit(
                "CREATE TABLE l(x INT); CREATE TRIGGER ai AFTER INSERT ON c WHEN 0 BEGIN INSERT INTO l VALUES(1); END",
            ),
            Str::lit("INSERT INTO c VALUES(20, 999)"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::new(),
            Str::lit("INSERT OR REPLACE INTO c(pid) VALUES(999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit("INSERT OR REPLACE INTO c(id, pid) VALUES(NULL, 999)"),
            false,
            0,
            2,
            11,
        ),
        (
            Str::lit("CREATE TABLE c2(pid INT REFERENCES p(id))"),
            Str::lit("INSERT OR REPLACE INTO c2 VALUES(999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit("CREATE INDEX ix ON c(pid)"),
            Str::lit("INSERT OR REPLACE INTO c(pid) VALUES(999)"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE c2(id INTEGER PRIMARY KEY, u INT UNIQUE, pid INT REFERENCES p(id))",
            ),
            Str::lit("INSERT OR REPLACE INTO c2(pid) VALUES(999)"),
            false,
            0,
            2,
            1,
        ),
        (
            Str::lit(
                "CREATE TABLE c2(id INTEGER PRIMARY KEY, u INT, pid INT REFERENCES p(id)); CREATE UNIQUE INDEX ux ON c2(u) WHERE u > 0",
            ),
            Str::lit("INSERT OR REPLACE INTO c2(pid) VALUES(999)"),
            false,
            0,
            2,
            1,
        ),
        (
            Str::lit(
                "CREATE TABLE c2(id INTEGER PRIMARY KEY, pid INT DEFAULT 999 REFERENCES p(id))",
            ),
            Str::lit("INSERT OR REPLACE INTO c2 DEFAULT VALUES"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE c2(id INTEGER PRIMARY KEY, u INT UNIQUE, pid INT DEFAULT 999 REFERENCES p(id))",
            ),
            Str::lit("INSERT OR REPLACE INTO c2 DEFAULT VALUES"),
            false,
            0,
            2,
            1,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c(pid) VALUES(999) ON CONFLICT(id) DO UPDATE SET pid=1"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit(
                "INSERT INTO c(id, pid) VALUES(NULL, 999) ON CONFLICT(id) DO UPDATE SET pid=1",
            ),
            false,
            0,
            2,
            11,
        ),
        (
            Str::new(),
            Str::lit("INSERT INTO c(pid) VALUES(999) ON CONFLICT DO UPDATE SET pid=1"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit("INSERT OR REPLACE INTO c VALUES(20, 999) ON CONFLICT(id) DO NOTHING"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE c2(id INTEGER PRIMARY KEY, u INT UNIQUE, pid INT REFERENCES p(id))",
            ),
            Str::lit(
                "INSERT OR REPLACE INTO c2(id, u, pid) VALUES(20, 1, 999) ON CONFLICT(id) DO NOTHING",
            ),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit(
                "CREATE TABLE c2(id INTEGER PRIMARY KEY, u INT UNIQUE, pid INT REFERENCES p(id))",
            ),
            Str::lit(
                "INSERT OR REPLACE INTO c2(id, u, pid) VALUES(20, 1, 999) ON CONFLICT(u) DO NOTHING",
            ),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit(
                "CREATE TABLE c2(id INTEGER PRIMARY KEY, u INT UNIQUE, pid INT REFERENCES p(id))",
            ),
            Str::lit(
                "INSERT OR REPLACE INTO c2(id, u, pid) VALUES(20, 1, 999) ON CONFLICT DO NOTHING",
            ),
            false,
            0,
            2,
            10,
        ),
        (
            Str::new(),
            Str::lit(
                "INSERT INTO c(id, pid) VALUES(20, 999) ON CONFLICT(id) DO NOTHING ON CONFLICT DO UPDATE SET pid=1",
            ),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit("CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT)"),
            Str::lit("INSERT INTO cx VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET x=1"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit("CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT)"),
            Str::lit(
                "INSERT OR REPLACE INTO cx VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET x=1",
            ),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), u INT UNIQUE, x INT)",
            ),
            Str::lit(
                "INSERT OR REPLACE INTO cx VALUES(20, 999, 5, 1) ON CONFLICT(id) DO UPDATE SET x=1",
            ),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit("CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT)"),
            Str::lit("INSERT INTO cx VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET id=21"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT); CREATE TABLE g(cid INT REFERENCES cx(id))",
            ),
            Str::lit("INSERT INTO cx VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET id=21"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit(
                "CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT); CREATE TABLE g(cid INT REFERENCES cx(id))",
            ),
            Str::lit("INSERT INTO cx VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET rowid=21"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit(
                "CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT); CREATE TRIGGER au AFTER UPDATE OF pid ON cx BEGIN SELECT 1; END",
            ),
            Str::lit("INSERT INTO cx VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET x=1"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT); CREATE TRIGGER au AFTER UPDATE OF X ON cx BEGIN SELECT 1; END",
            ),
            Str::lit("INSERT INTO cx VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET x=1"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit(
                "CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT); CREATE TRIGGER au AFTER UPDATE ON cx BEGIN SELECT 1; END",
            ),
            Str::lit("INSERT INTO cx VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET x=1"),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit(
                "CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT); CREATE TRIGGER au AFTER UPDATE OF id ON cx BEGIN SELECT 1; END",
            ),
            Str::lit("INSERT INTO cx VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET rowid=21"),
            false,
            0,
            2,
            10,
        ),
        (
            Str::lit(
                "CREATE TABLE cx(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), x INT, g INT GENERATED ALWAYS AS (x + 1) VIRTUAL REFERENCES p(id))",
            ),
            Str::lit(
                "INSERT INTO cx(id, pid, x) VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET x=1",
            ),
            false,
            0,
            2,
            20,
        ),
        (
            Str::lit(
                "CREATE TABLE m(id INTEGER PRIMARY KEY, a INT REFERENCES p(id), b INT REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED)",
            ),
            Str::lit("INSERT INTO m VALUES(20, 999, 1) ON CONFLICT(id) DO UPDATE SET b=1"),
            false,
            0,
            2,
            20,
        ),
    ];
    for (extra, stmt, expect_ok, ch, tot, rid) in cases.iter() {
        if extra.is_empty() {
            dc_case(base, stmt, *expect_ok, *ch, *tot, *rid)?;
        } else {
            dc_case(
                &Str::from(format!("{base}; {extra}")),
                stmt,
                *expect_ok,
                *ch,
                *tot,
                *rid,
            )?;
        }
    }
    // Verify extended error code and row rollback directly on the eager-FK failure path.
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-fk-err", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(base)?;
        assert!(matches!(
            db.exec("INSERT INTO c VALUES(20, 999)"),
            Err(Error::Constraint)
        ));
        assert_eq!(db.session.pager.err_ext, EXT_CONSTRAINT_FOREIGNKEY);
        assert_eq!(
            db.query("SELECT id FROM c ORDER BY id")?.rows.len() as u64,
            1
        );
        dc_assert_counters(db, 0, 2, 10)?;
        Ok(())
    }
}
