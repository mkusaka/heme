use super::*;

// Prepared single-row INSERT inside an open transaction appends at the cached
// right edge without a statement mark. Every other shape, and every row the
// edge cannot prove, takes ordinary DML with its exact error and counters.
pub fn fi_row(
    st: &mut Statement,
    db: &mut Database,
    id: &OwnedVal,
    v: i64,
) -> Result<StepResult, Error> {
    st.bind(1, id)?;
    st.bind(2, &OwnedVal::Int(v))?;
    let result = st.step(db);
    let reset = st.reset(db);
    match result {
        Ok(r) => {
            if let Err(e) = reset {
                return Err(e);
            }
            Ok(r)
        }
        Err(e) => Err(e),
    }
}

pub fn fi_rows(st: &mut Statement, db: &mut Database, from: i64, to: i64) -> Result<(), Error> {
    let mut k = from;
    while k <= to {
        if fi_row(st, db, &OwnedVal::Int(k), k * 3)? != StepResult::Done {
            return Err(Error::Corrupt);
        }
        if db.changes() != 1 || db.last_insert_rowid() != k {
            return Err(Error::Corrupt);
        }
        k += 1;
    }
    Ok(())
}

pub fn fi_plan(db: &mut Database, sql: &str) -> Result<bool, Error> {
    let st = db.prepare(sql)?;
    let fast = matches!(st.plan.fast, Some(FastDml::Insert(_)));
    checked_finish(st, db)?;
    Ok(fast)
}

#[test]
fn fast_insert_appends_across_splits_and_agrees_with_reads_commit_and_reopen() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE w(id INTEGER PRIMARY KEY, val INT, kind INT); BEGIN")?;
        let mut st = db.prepare("INSERT INTO w VALUES(?1, ?2, ?3)")?;
        let run = 'try_1: {
            assert!(matches!(st.plan.fast, Some(_)));
            let total = db.total_changes();
            let mut fast = 0u64;
            for k in 1u64..10001 {
                let n = k as i64;
                match st.bind(1, &OwnedVal::Int(n)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match st.bind(2, &OwnedVal::Int(n * 17)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match st.bind(3, &OwnedVal::Int(n % 8)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == StepResult::Done
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                if matches!(db.session.insert.mark, Some(_)) {
                    fast += 1;
                }
                assert!(
                    db.changes() == 1
                        && db.last_insert_rowid() == n
                        && db.total_changes() == total + n
                );
                if n % 2500 == 0 {
                    assert_eq!(
                        match connection_int(db, "SELECT count(*) FROM w") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        n
                    );
                    assert_eq!(
                        match connection_int(db, "SELECT sum(val) FROM w") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        17 * n * (n + 1) / 2
                    );
                    assert_eq!(
                        match connection_int(db, "SELECT kind FROM w WHERE id = 2499") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        3
                    );
                }
            }
            // A row that fills its leaf splits it through a fresh descent and
            // leaves no cached edge; the next row descends again.
            assert!(fast > 9800);
            assert_eq!(db.session.pager.observed.compiles, 1);
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM w")?, 10000);
        assert_eq!(connection_int(db, "SELECT max(id) - min(id) FROM w")?, 9999);
    }
    {
        let _fs = MemRoot::new();

        fi_fill("/db")?;
        // A writer reopening the file proves the whole tree before use.
        let again = Database::open_writer("/db", "")?;
        let mut again_scope = Scoped::new(again, Database::close);
        let again = &mut *again_scope;
        assert_eq!(connection_int(again, "SELECT count(*) FROM w")?, 3000);
        assert_eq!(connection_int(again, "SELECT sum(val) FROM w")?, 4501500);
        assert_eq!(
            connection_int(again, "SELECT count(*) FROM w WHERE kind IS NULL")?,
            3000
        );
        Ok(())
    }
}

#[test]
fn ascending_secondary_keys_fill_old_leaves_and_keep_promoted_records_searchable() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_rw("/asc")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); CREATE INDEX ix ON t(v); BEGIN")?;
        let mut st = db.prepare("INSERT INTO t VALUES(?, ?)")?;
        let run = fi_rows(&mut st, db, 1, 4096);
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        // The table and index each need about 80 packed leaves. Half-full
        // index splits alone would consume about 160 pages.
        assert!(connection_int(db, "PRAGMA page_count")? < 190);
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM t INDEXED BY ix WHERE v BETWEEN 3 AND 12288"
            )?,
            4096
        );
        assert_eq!(
            connection_int(db, "SELECT sum(k) FROM t INDEXED BY ix WHERE v >= 3")?,
            8390656
        );
        Ok(())
    }
}

pub fn fi_fill(path: &str) -> Result<(), Error> {
    let db = Database::open_writer(path, "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    fi_fill_rows(db)
}

pub fn fi_fill_rows(db: &mut Database) -> Result<(), Error> {
    let _ = db.exec("CREATE TABLE w(id INTEGER PRIMARY KEY, val INT, kind INT); BEGIN")?;
    let mut st = db.prepare("INSERT INTO w VALUES(?1, ?2, ?3)")?;
    let run = 'try_2: {
        for k in 1u64..3001 {
            match st.bind(1, &OwnedVal::Int(k as i64)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(k as i64)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            if (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }) != StepResult::Done
            {
                break 'try_2 Err(Error::Corrupt);
            }
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = run {
        return Err(e);
    }
    let _ = db.exec("COMMIT")?;
    Ok(())
}

#[test]
fn fast_insert_assigns_rowids_defaults_and_affinity_like_ordinary_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE a(id INTEGER PRIMARY KEY, t TEXT, n NUMERIC, d INT DEFAULT 7, s TEXT DEFAULT 'x', r REAL); INSERT INTO a VALUES(1,'a',1,1,'a',1); BEGIN")?;
        let mut st = db.prepare("INSERT INTO a(t, n, r) VALUES(?1, ?2, 5)")?;
        let run = 'try_3: {
            assert!(matches!(st.plan.fast, Some(_)));
            for _ in 0u64..3 {
                match st.bind(1, &OwnedVal::Int(5)) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                match st.bind(2, &OwnedVal::Text(vec![49, 50])) {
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
            }
            assert!(db.last_insert_rowid() == 4 && db.changes() == 1);
            assert!(matches!(db.session.insert.mark, Some(_)));
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let where_ok = "SELECT count(*) FROM a WHERE typeof(t)='text' AND t='5' AND typeof(n)='integer' AND n=12 AND d=7 AND s='x' AND typeof(r)='real'";
        assert_eq!(connection_int(db, where_ok)?, 3);
        let mut rowid = db.prepare("INSERT INTO a(rowid, t) VALUES(?1, ?2)")?;
        let named = 'try_4: {
            assert!(matches!(rowid.plan.fast, Some(_)));
            assert!(
                (match fi_row(&mut rowid, db, &OwnedVal::Real(10.0), 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.last_insert_rowid(), 10);
            assert!(
                (match fi_row(&mut rowid, db, &OwnedVal::Null, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.last_insert_rowid(), 11);
            assert!(
                (match fi_row(&mut rowid, db, &OwnedVal::Text(vec![50, 48]), 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.last_insert_rowid(), 20);
            Ok(())
        };
        checked_finish(rowid, db)?;
        if let Err(e) = named {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(
            connection_int(db, "SELECT sum(id) FROM a")?,
            1 + 2 + 3 + 4 + 10 + 11 + 20
        );
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM a WHERE id >= 10 AND t = '0'")?,
            3
        );
        Ok(())
    }
}

#[test]
fn fast_insert_respects_savepoints_rollback_to_and_rollback() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); BEGIN")?;
        let mut st = db.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let run = 'try_5: {
            match fi_rows(&mut st, db, 1, 100) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match statement_run(db, "SAVEPOINT s1") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match fi_rows(&mut st, db, 101, 400) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                400
            );
            assert!(
                (match statement_run(db, "ROLLBACK TO s1") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                100
            );
            assert!(
                (match fi_row(&mut st, db, &OwnedVal::Null, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.last_insert_rowid(), 101);
            match fi_rows(&mut st, db, 102, 150) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match statement_run(db, "SAVEPOINT s2") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match fi_rows(&mut st, db, 151, 160) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match statement_run(db, "RELEASE s2") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match statement_run(db, "RELEASE s1") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match statement_run(db, "COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                160
            );
            assert_eq!(
                match connection_int(db, "SELECT sum(v) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                3 * (160 * 161 / 2) - 3 * 101 + 1
            );
            assert!(
                (match statement_run(db, "BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match fi_rows(&mut st, db, 161, 900) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                900
            );
            assert!(
                (match statement_run(db, "ROLLBACK") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                160
            );
            assert!(
                (match statement_run(db, "BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match fi_rows(&mut st, db, 161, 170) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match statement_run(db, "COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 170);
        assert_eq!(connection_int(db, "SELECT max(id) FROM t")?, 170);
        Ok(())
    }
}

#[test]
fn fast_insert_interleaves_with_reads_update_delete_ddl_and_another_table() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE a(id INTEGER PRIMARY KEY, v INT); CREATE TABLE b(id INTEGER PRIMARY KEY, v INT); BEGIN")?;
        let mut ia = db.prepare("INSERT INTO a VALUES(?1, ?2)")?;
        let mut ib = match db.prepare("INSERT INTO b VALUES(?1, ?2)") {
            Ok(st) => st,
            Err(e) => {
                checked_finish(ia, db)?;
                return Err(e.into());
            }
        };
        let run = 'try_6: {
            match fi_rows(&mut ia, db, 1, 50) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            let _ = match db.exec("UPDATE a SET v = v + 1 WHERE id = 50") {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match fi_rows(&mut ia, db, 51, 60) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            let _ = match db.exec("DELETE FROM a WHERE id = 60") {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match fi_row(&mut ia, db, &OwnedVal::Null, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.last_insert_rowid(), 60);
            for k in 1u64..41 {
                let n = k as i64;
                assert!(
                    (match fi_row(&mut ib, db, &OwnedVal::Int(n), n) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    }) == StepResult::Done
                );
                assert!(
                    (match fi_row(&mut ia, db, &OwnedVal::Int(60 + n), 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    }) == StepResult::Done
                );
                assert_eq!(db.last_insert_rowid(), 60 + n);
            }
            let _ = match db.exec("CREATE TABLE c(x); INSERT INTO c VALUES(1)") {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match fi_rows(&mut ia, db, 101, 300) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            let _ = match db.exec("DROP TABLE c") {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match fi_rows(&mut ib, db, 41, 60) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM a") {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                },
                300
            );
            let _ = match db.exec("DELETE FROM a WHERE id > 250") {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match fi_row(&mut ia, db, &OwnedVal::Null, 7) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.last_insert_rowid(), 251);
            Ok(())
        };
        let fa = checked_finish(ia, db);
        let fb = checked_finish(ib, db);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fa {
            return Err(e.into());
        }
        if let Err(e) = fb {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM a")?, 251);
        assert_eq!(
            connection_int(db, "SELECT sum(v) FROM a WHERE id <= 60")?,
            3 * (59 * 60 / 2) + 1 + 1
        );
        assert_eq!(connection_int(db, "SELECT count(*) FROM b")?, 60);
        assert_eq!(
            connection_int(db, "SELECT sum(v) FROM b")?,
            (40 * 41 / 2) + 3 * (41 + 60) * 20 / 2
        );
        Ok(())
    }
}

#[test]
fn fast_insert_falls_back_to_ordinary_dml_with_exact_errors_and_counters() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL); BEGIN")?;
        let mut st = db.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let run = 'try_7: {
            match fi_rows(&mut st, db, 1, 3) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            let total = db.total_changes();
            assert!(matches!(
                fi_row(&mut st, db, &OwnedVal::Int(2), 1),
                Err(Error::Constraint)
            ));
            assert!(
                db.changes() == 0 && db.total_changes() == total && db.last_insert_rowid() == 3
            );
            match st.bind(1, &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match st.bind(2, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::Constraint)));
            let _ = st.reset(db);
            assert!(
                db.changes() == 0 && db.total_changes() == total && db.last_insert_rowid() == 3
            );
            assert!(matches!(
                fi_row(&mut st, db, &OwnedVal::Text(vec![97]), 1),
                Err(Error::Mismatch)
            ));
            assert!(db.changes() == 0 && db.last_insert_rowid() == 3);
            assert!(
                (match fi_row(&mut st, db, &OwnedVal::Int(-5), 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            assert!(
                db.changes() == 1
                    && db.total_changes() == total + 1
                    && db.last_insert_rowid() == -5
            );
            match fi_rows(&mut st, db, 4, 5) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(matches!(db.session.insert.mark, Some(_)));
            assert!(
                (match fi_row(&mut st, db, &OwnedVal::Int(i64::MAX), 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.last_insert_rowid(), i64::MAX);
            assert!(
                (match fi_row(&mut st, db, &OwnedVal::Null, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            let random = db.last_insert_rowid();
            assert!(db.changes() == 1 && random != i64::MAX && random > 0);
            assert_eq!(db.total_changes(), total + 5);
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                },
                8
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("ROLLBACK")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 0);
        Ok(())
    }
}

#[test]
fn fast_insert_plans_only_plain_shapes_and_leaves_the_rest_to_ordinary_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY, v INT); CREATE TABLE s(id INTEGER PRIMARY KEY, v INT) STRICT")?;
        let _ = db.exec("CREATE TABLE ai(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT); CREATE TABLE ck(id INTEGER PRIMARY KEY, v INT CHECK(v > 0))")?;
        let _ = db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY, v INT UNIQUE); CREATE TABLE g(id INTEGER PRIMARY KEY, v INT, w INT AS (v * 2))")?;
        let _ = db.exec("CREATE TABLE ts(id INTEGER PRIMARY KEY, v INT, at TEXT DEFAULT CURRENT_TIMESTAMP); CREATE TABLE wr(id INT PRIMARY KEY, v INT) WITHOUT ROWID")?;
        let _ = db.exec("CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id)); CREATE TABLE lg(x INT); CREATE TABLE tr(id INTEGER PRIMARY KEY, v INT)")?;
        let _ = db.exec(
            "CREATE TRIGGER tr_log AFTER INSERT ON tr BEGIN INSERT INTO lg VALUES(new.v); END",
        )?;
        assert!(fi_plan(db, "INSERT INTO p VALUES(?1, ?2)")?);
        assert!(fi_plan(db, "INSERT OR IGNORE INTO p VALUES(?1, ?2)")?);
        assert!(fi_plan(db, "INSERT INTO s VALUES(?1, ?2)")?);
        assert!(fi_plan(db, "INSERT INTO c VALUES(?1, ?2)")?);
        assert!(fi_plan(db, "INSERT INTO tr VALUES(?1, ?2)")?);
        for &sql in [
            "INSERT OR REPLACE INTO p VALUES(?1, ?2)",
            "INSERT INTO p VALUES(?1, ?2) RETURNING id",
            "INSERT INTO p VALUES(?1, ?2 + 1)",
            "INSERT INTO p VALUES(?1, ?2), (?1 + 1, ?2)",
            "INSERT INTO p VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET v = 0",
            "INSERT INTO p SELECT ?1, ?2",
            "INSERT INTO ai VALUES(?1, ?2)",
            "INSERT INTO ck VALUES(?1, ?2)",
            "INSERT INTO u VALUES(?1, ?2)",
            "INSERT INTO g(id, v) VALUES(?1, ?2)",
            "INSERT INTO ts(id, v) VALUES(?1, ?2)",
            "INSERT INTO wr VALUES(?1, ?2)",
            "INSERT OR FAIL INTO p VALUES(?1, ?2)",
        ]
        .iter()
        {
            assert!(!fi_plan(db, sql)?);
        }
        let _ = db.exec("PRAGMA foreign_keys = ON; BEGIN; INSERT INTO p VALUES(1, 1)")?;
        let mut ign = db.prepare("INSERT OR IGNORE INTO p VALUES(?1, ?2)")?;
        let ignored = 'try_8: {
            assert!(
                (match fi_row(&mut ign, db, &OwnedVal::Int(2), 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.changes(), 1);
            assert!(
                (match fi_row(&mut ign, db, &OwnedVal::Int(2), 9) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Done
            );
            assert!(db.changes() == 0 && db.last_insert_rowid() == 2);
            Ok(())
        };
        checked_finish(ign, db)?;
        if let Err(e) = ignored {
            return Err(e.into());
        }
        let mut strict = db.prepare("INSERT INTO s VALUES(?1, ?2)")?;
        let typed = 'try_9: {
            assert!(
                (match fi_row(&mut strict, db, &OwnedVal::Int(1), 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match fi_row(&mut strict, db, &OwnedVal::Int(2), 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Done
            );
            match st_text(&mut strict, db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            }
            Ok(())
        };
        checked_finish(strict, db)?;
        if let Err(e) = typed {
            return Err(e.into());
        }
        let mut child = db.prepare("INSERT INTO c VALUES(?1, ?2)")?;
        let referenced = 'try_10: {
            assert!(
                (match fi_row(&mut child, db, &OwnedVal::Int(1), 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                }) == StepResult::Done
            );
            assert!(matches!(
                fi_row(&mut child, db, &OwnedVal::Int(2), 99),
                Err(Error::Constraint)
            ));
            Ok(())
        };
        checked_finish(child, db)?;
        if let Err(e) = referenced {
            return Err(e.into());
        }
        let mut fired = db.prepare("INSERT INTO tr VALUES(?1, ?2)")?;
        let triggered = 'try_11: {
            assert!(
                (match fi_row(&mut fired, db, &OwnedVal::Int(1), 5) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match fi_row(&mut fired, db, &OwnedVal::Int(2), 6) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT sum(x) FROM lg") {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                },
                11
            );
            Ok(())
        };
        checked_finish(fired, db)?;
        if let Err(e) = triggered {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(connection_int(db, "SELECT sum(v) FROM p")?, 3);
        assert_eq!(connection_int(db, "SELECT count(*) FROM s")?, 2);
        assert_eq!(connection_int(db, "SELECT count(*) FROM c")?, 1);
        Ok(())
    }
}

pub fn st_text(st: &mut Statement, db: &mut Database) -> Result<(), Error> {
    st.bind(1, &OwnedVal::Int(3))?;
    st.bind(2, &OwnedVal::Text(vec![120]))?;
    let failed = st.step(db);
    let _ = st.reset(db);
    if !matches!(failed, Err(Error::Constraint)) {
        return Err(Error::Corrupt);
    }
    if db.changes() != 0 {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn fi_wal_seed(path: &str) -> Result<(), Error> {
    let db = Database::open_writer(path, "/")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
    Ok(())
}

#[test]
fn fast_insert_on_wal_writers_sees_the_other_connection_s_commits() -> TestResult {
    {
        let _fs = MemRoot::new();

        fi_wal_seed("/db")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let mut ia = a.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let mut ib = match b.prepare("INSERT INTO t VALUES(?1, ?2)") {
            Ok(st) => st,
            Err(e) => {
                checked_finish(ia, a)?;
                return Err(e.into());
            }
        };
        let run = 'try_12: {
            let _ = match a.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            match fi_rows(&mut ia, a, 1, 300) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            assert!(matches!(a.session.insert.mark, Some(_)));
            assert_eq!(
                match connection_int(b, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                },
                0
            );
            let _ = match a.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            let _ = match b.exec("BEGIN IMMEDIATE") {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            assert!(
                (match fi_row(&mut ib, b, &OwnedVal::Null, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(b.last_insert_rowid(), 301);
            match fi_rows(&mut ib, b, 302, 600) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            let _ = match b.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            let _ = match a.exec("BEGIN IMMEDIATE") {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            assert!(
                (match fi_row(&mut ia, a, &OwnedVal::Null, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(a.last_insert_rowid(), 601);
            match fi_rows(&mut ia, a, 602, 700) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            let _ = match a.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            assert_eq!(
                match connection_int(b, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                },
                700
            );
            assert_eq!(
                match connection_int(b, "SELECT max(id) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                },
                700
            );
            Ok(())
        };
        let fa = checked_finish(ia, a);
        let fb = checked_finish(ib, b);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fa {
            return Err(e.into());
        }
        if let Err(e) = fb {
            return Err(e.into());
        }
        let again = Database::open_writer("/db", "/")?;
        let mut again_scope = Scoped::new(again, Database::close);
        let again = &mut *again_scope;
        assert_eq!(connection_int(again, "SELECT count(*) FROM t")?, 700);
        assert_eq!(
            connection_int(again, "SELECT sum(id) FROM t")?,
            700 * 701 / 2
        );
        Ok(())
    }
}

pub fn fi_scratch_clear(db: &Database) -> bool {
    db.session.insert.row.vals.is_empty()
        && (db.session.insert.record.bytes.capacity() as u64) <= SS_KEEP_BYTES
}

#[test]
fn fast_insert_stays_off_while_the_database_file_is_absent_and_a_racing_creator_fails_the_step()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fresh", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("BEGIN; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        assert!(matches!(db.session.pager.lease.guard, Guard::Absent));
        let mut st = db.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let run = 'try_13: {
            assert!(matches!(st.plan.fast, Some(_)));
            match fi_rows(&mut st, db, 1, 40) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            // The closing lease check could fail after an unmarked row.
            assert!(matches!(db.session.insert.mark, None) && fi_scratch_clear(db));
            assert!(matches!(fs::write("/fresh", &[1, 2, 3]), Ok(_)));
            let total = db.total_changes();
            assert!(matches!(
                fi_row(&mut st, db, &OwnedVal::Int(41), 1),
                Err(Error::Busy)
            ));
            assert!(db.total_changes() == total && db.last_insert_rowid() == 40);
            Ok(())
        };
        let _ = checked_finish(st, db);
        let _ = db.exec("ROLLBACK");
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn fast_insert_measures_operands_before_copying_and_leaves_outsized_rows_to_ordinary_dml()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE b(id INTEGER PRIMARY KEY, x, y); BEGIN")?;
        let mut st = db.prepare("INSERT INTO b VALUES(?1, ?2, ?2)")?;
        let run = 'try_14: {
            assert!(matches!(st.plan.fast, Some(_)));
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            match st.bind(2, &OwnedVal::Blob(vec![7; 10])) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(matches!(db.session.insert.mark, Some(_)) && fi_scratch_clear(db));
            // Two 3000-byte copies overflow the leaf: ordinary DML chains them.
            match st.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            match st.bind(2, &OwnedVal::Blob(vec![8; 3000])) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(db.changes() == 1 && db.last_insert_rowid() == 2);
            // Ordinary DML moved the pager past the cached edge.
            assert!(
                matches!(db.session.insert.mark, Some(m) if m.edge.revision != db.session.pager.mutation)
            );
            assert!(fi_scratch_clear(db));
            // One 34 MiB slot named twice exceeds the record budget.
            let total = db.total_changes();
            match st.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            match st.bind(2, &OwnedVal::Blob(vec![9; (34 * 1_048_576) as usize])) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::ResourceLimit)));
            let _ = st.reset(db);
            assert!(db.changes() == 0 && db.total_changes() == total);
            assert!(fi_scratch_clear(db));
            match st.bind(2, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM b")?, 2);
        assert_eq!(
            connection_int(db, "SELECT sum(length(x)) + sum(length(y)) FROM b")?,
            6020
        );
        Ok(())
    }
}

#[test]
fn fast_insert_keeps_the_original_error_and_resets_changes_when_a_spill_poisons_the_pager()
-> TestResult {
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "CREATE TABLE s(id INTEGER PRIMARY KEY, t TEXT); PRAGMA cache_size = 10; BEGIN",
            )?;
            let mut st = db.prepare("INSERT INTO s VALUES(?1, ?2)")?;
            let run = 'try_15: {
                let text = vec![97u8; 900];
                match st.bind(2, &OwnedVal::Text(text.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                match fi_rows_text(&mut st, db, 1, 20) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                assert!(matches!(db.session.insert.mark, Some(_)));
                // Every write is now a private-page spill inside a fast row.
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at: 1,
                        space: 0,
                        eintr_mask: 0,
                        read_eio_at: 0,
                        meta_eio_at: 0,
                        short_write_at: 0,
                        drop_dirty_on_sync_eio: false,
                        ordered_volatile: false,
                        subsector_tear: false,
                    });
                    got
                };
                let mut failed: Option<Error> = None;
                let mut k = 21i64;
                while k < 3000 && matches!(failed, None) {
                    match st.bind(1, &OwnedVal::Int(k)) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    };
                    let r = st.step(db);
                    let _ = st.reset(db);
                    if let Err(e) = r {
                        failed = Some(e);
                    }
                    k += 1;
                }
                assert!(matches!(failed, Some(Error::Io)));
                assert!(matches!(db.session.pager.phase, Phase::Poisoned));
                assert!(db.changes() == 0 && fi_scratch_clear(db));
                Ok(())
            };
            let _ = checked_finish(st, db);
            if let Err(e) = run {
                return Err(e.into());
            };
            Ok(())
        }
    }
}

pub fn fi_rows_text(
    st: &mut Statement,
    db: &mut Database,
    from: i64,
    to: i64,
) -> Result<(), Error> {
    let mut k = from;
    while k <= to {
        st.bind(1, &OwnedVal::Int(k))?;
        if st.step(db)? != StepResult::Done {
            return Err(Error::Corrupt);
        }
        st.reset(db)?;
        k += 1;
    }
    Ok(())
}

/// A SimDisk whose fault counts reads: eio_at=k fails the k-th ReadAt after
/// the request once, as a transient media error does. Writes never fail.
#[derive(Debug)]
pub struct ReadFaults {
    pub sim: SimFs,
    pub left: u64,
}

pub fn fi_read_run(s: &mut ReadFaults, op: &SimOp) -> Result<SimOut, IoError> {
    if matches!(op, SimOp::ReadAt { .. }) && s.left != 0 {
        s.left -= 1;
        if s.left == 0 {
            return Err(io_error(IoKind::Other(libc::EIO), ""));
        }
    }
    sim_fs_run(&mut s.sim, op)
}

pub struct ReadFaultDisk {
    st: Rc<RefCell<ReadFaults>>,
}
impl ReadFaultDisk {
    pub fn provide() -> Rc<Self> {
        let st = Rc::new(RefCell::new(ReadFaults {
            sim: sim_fs(SimFsFaults {
                eio_at: 0,
                space: 0,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            }),
            left: 0,
        }));
        Rc::new(Self { st })
    }
}
impl Disk for ReadFaultDisk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        let mut got: Result<SimOut, IoError> = Err(io_error(IoKind::Invalid, ""));
        (|m: &mut ReadFaults| -> () {
            got = fi_read_run(m, op);
        })(&mut *self.st.borrow_mut());
        match got {
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        }
    }
    fn crash(&self, seed: u64) {
        (|m: &mut ReadFaults| sim_fs_crash(&mut m.sim, seed))(&mut *self.st.borrow_mut());
    }
    fn crash_from(&self, t: &mut Tape) {
        (|m: &mut ReadFaults| sim_fs_crash_from(&mut m.sim, t))(&mut *self.st.borrow_mut());
    }
    fn faults(&self, f: SimFsFaults) {
        (|m: &mut ReadFaults| -> () {
            m.left = f.eio_at;
        })(&mut *self.st.borrow_mut());
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        let f = sim_fs_faults_from(t, max_eio_op, max_space);
        (|m: &mut ReadFaults| -> () {
            m.left = f.eio_at;
        })(&mut *self.st.borrow_mut());
    }
}

#[test]
fn fast_insert_reports_a_transient_read_error_in_its_descent_and_leaves_the_transaction_live()
-> TestResult {
    {
        let _layer_0 = provide(&DISK, ReadFaultDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fi_fill_rows(db)?;
            let _ = db.exec("CREATE TABLE z(id INTEGER PRIMARY KEY, v INT, k INT); INSERT INTO z SELECT id, val, kind FROM w")?;
            let _ = db.exec("PRAGMA cache_size = 10; BEGIN; UPDATE z SET v = 0 WHERE id = 1")?;
            assert!(matches!(db.session.pager.lease.guard, Guard::Private));
            let mut st = db.prepare("INSERT INTO w VALUES(?1, ?2, ?3)")?;
            let run = 'try_16: {
                assert!(matches!(st.plan.fast, Some(_)));
                // Point reads across z evict the committed right edge of w.
                for k in 1u64..30 {
                    let _ = match connection_int(
                        db,
                        &format!("SELECT v FROM z WHERE id = {}", k * 100),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    };
                }
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at: 1,
                        space: 0,
                        eintr_mask: 0,
                        read_eio_at: 0,
                        meta_eio_at: 0,
                        short_write_at: 0,
                        drop_dirty_on_sync_eio: false,
                        ordered_volatile: false,
                        subsector_tear: false,
                    });
                    got
                };
                let total = db.total_changes();
                assert!(matches!(
                    fi_row(&mut st, db, &OwnedVal::Int(3001), 1),
                    Err(Error::Io)
                ));
                assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
                assert!(db.changes() == 0 && db.total_changes() == total && fi_scratch_clear(db));
                assert!(
                    (match fi_row(&mut st, db, &OwnedVal::Int(3001), 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    }) == StepResult::Done
                );
                assert!(
                    matches!(db.session.insert.mark, Some(_)) && db.total_changes() == total + 1
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            let _ = db.exec("COMMIT")?;
            assert_eq!(connection_int(db, "SELECT count(*) FROM w")?, 3001);
            Ok(())
        }
    }
}

#[test]
fn fast_insert_leaves_an_idlelocked_index_lease_to_ordinary_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut seed = Database::open_writer("/db", "")?;
        let made = seed.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)");
        Database::close(seed);
        if let Err(e) = made {
            return Err(e.into());
        }
        // An idle index beside an exclusive writer is held, not live.
        fs::write("/db-shm", &[])?;
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("BEGIN; INSERT INTO t VALUES(1, 3)")?;
        assert!(matches!(db.session.pager.lease.guard, Guard::IdleLocked));
        let mut st = db.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let run = 'try_17: {
            assert!(matches!(st.plan.fast, Some(_)));
            match fi_rows(&mut st, db, 2, 20) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(matches!(db.session.insert.mark, None));
            assert_eq!(
                match connection_int(db, "SELECT sum(id) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                },
                20 * 21 / 2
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
fn fast_insert_keeps_8_byte_lazy_header_mark_across_wal_autocommits_and_invalidates_on_rollback_or_peer_write()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fi_wal_seed("/db")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let mut ia = a.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let run = 'try_18: {
            assert!(matches!(ia.plan.fast, Some(_)));
            let mut hits = 0u64;
            let mut lazy_hits = 0u64;
            let mut prev_snap = a.session.pager.snap.id.raw;
            for k in 1..421u64 {
                assert!(
                    (match fi_row(&mut ia, a, &OwnedVal::Int(k as i64), (k * 3) as i64) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Done
                );
                if let Some(m) = a.session.insert.mark {
                    hits += 1;
                    assert_eq!(m.snapshot.raw, a.session.pager.snap.id.raw);
                    assert!(m.snapshot.raw != prev_snap);
                    assert!(matches!(m.edge.ticket, None));
                    if a.session.insert.image.len() == 8 {
                        lazy_hits += 1;
                    }
                }
                prev_snap = a.session.pager.snap.id.raw;
            }
            // Non-split autocommits keep the mark and the 8-byte header-only image.
            assert!(hits >= 400 && lazy_hits >= 400);
            // Opening a fresh transaction hits fast_edge() directly on the carried mark,
            // and rollback clears it.
            let _ = match a.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            let _ = match a.exec("SELECT 1") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            if let Some(cm) = a.session.insert.mark {
                if let Some(cat) = &a.session.catalog {
                    assert!(matches!(
                        fast_edge(&a.session, cm.table, cat.epoch),
                        Some(_)
                    ));
                } else {
                    break 'try_18 Err(Error::Corrupt);
                }
            } else {
                break 'try_18 Err(Error::Corrupt);
            }
            assert!(
                (match fi_row(&mut ia, a, &OwnedVal::Int(999), 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Done
            );
            assert!(matches!(a.session.insert.mark, Some(_)));
            let _ = match a.exec("ROLLBACK") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(matches!(a.session.insert.mark, None));
            // Re-arm on a clean autocommit, then verify a peer commit invalidates it.
            assert!(
                (match fi_row(&mut ia, a, &OwnedVal::Int(421), 1263) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Done
            );
            let Some(armed) = a.session.insert.mark else {
                break 'try_18 Err(Error::Corrupt);
            };
            let armed_snap = armed.snapshot.raw;
            let _ = match b.exec("INSERT INTO t VALUES(422, 1266)") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(
                (match fi_row(&mut ia, a, &OwnedVal::Null, 77) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(a.last_insert_rowid(), 423);
            assert!(a.session.pager.snap.id.raw != armed_snap);
            // Fragment the rightmost leaf and verify the lazy 8-byte header reloads for the slow path.
            let _ = match a.exec("DELETE FROM t WHERE id = 420") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(
                (match fi_row(&mut ia, a, &OwnedVal::Int(424), 1272) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(b, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                },
                423
            );
            assert_eq!(
                match connection_int(b, "SELECT max(id) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                },
                424
            );
            Ok(())
        };
        let fin = checked_finish(ia, a);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fin {
            return Err(e.into());
        };
        Ok(())
    }
}
