use super::*;

#[test]
fn prepared_values_binds_once_across_tuples_expressions_and_returning() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE CHECK(v>0), tag TEXT, b BLOB)",
        )?;
        let mut st = db.prepare("INSERT INTO t VALUES(?2,?3,?,?5),(?2+1,?3*2,'?1',x'') RETURNING id,v,tag,b,?1 AS tail,?+1;")?;
        let run = 'try_1: {
            assert_eq!(st.parameter_count(), 6);
            assert!(
                st.column_count() == 6
                    && mu_bytes(
                        match st.column_name(4) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        b"tail"
                    )
            );
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                0
            );
            match st.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(4, &OwnedVal::Text(vec![65, 0, 66])) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(5, &OwnedVal::Blob(vec![0, 255])) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(6, &OwnedVal::Real(0.5)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == 1
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 10
            );
            assert!(
                text_is(
                    match st.column(2) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    b"A\0B"
                ) && blob_is(
                    match st.column(3) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    &[0, 255]
                )
            );
            assert!(
                null_cell(match st.column(4) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) && (match real_bits(match st.column(5) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == 1.5f64.to_bits()
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == 2
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 20
            );
            assert!(
                text_is(
                    match st.column(2) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    b"?1"
                ) && blob_is(
                    match st.column(3) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    b""
                )
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Done
                    && (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(1, &OwnedVal::Blob(Vec::new())) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(3, &OwnedVal::Text(vec![51, 48])) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 30
            );
            assert!(blob_is(
                match st.column(4) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                b""
            ));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT sum(v) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                120
            );
            assert_eq!(db.session.pager.observed.compiles, 1);
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 4);
        Ok(())
    }
}

#[test]
fn prepared_update_and_delete_re_evaluate_comparisons_and_see_savepoint_rollback() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT UNIQUE,tag TEXT,b BLOB);BEGIN;INSERT INTO t VALUES(1,10,'a',x'00ff'),(2,20,'b',x'')")?;
        assert!(statement_run(db, "SAVEPOINT a")? == StepResult::Done);
        let mut st = db.prepare("UPDATE t SET v=v+?2 WHERE id>=?1 RETURNING id,v,?+id")?;
        let run = 'try_2: {
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(100)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            for id in 1u64..3 {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == id as i64
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) == 10 * id as i64 + 1
                );
                assert_eq!(
                    match test_integer(&st, 2) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    100 + id as i64
                );
            }
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match statement_run(db, "ROLLBACK TO a") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match statement_run(db, "RELEASE a") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            match st.bind(1, &OwnedVal::Blob(vec![49])) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match st.bind(1, &OwnedVal::Text(vec![50])) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 22
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(statement_run(db, "COMMIT")? == StepResult::Done);
        assert_eq!(connection_int(db, "SELECT sum(v) FROM t")?, 32);
        let mut del = db.prepare("DELETE FROM t WHERE id=? RETURNING *,?1")?;
        let deleted = 'try_3: {
            match del.bind(1, &OwnedVal::Text(vec![50])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match del.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&del, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }) == 22
            );
            assert!(
                blob_is(
                    match del.column(3) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    },
                    b""
                ) && text_is(
                    match del.column(4) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    },
                    b"2"
                )
            );
            Ok(())
        };
        checked_finish(del, db)?;
        if let Err(e) = deleted {
            return Err(e.into());
        }
        assert_eq!(connection_int(db, "SELECT v FROM t")?, 10);
        Ok(())
    }
}

#[test]
fn prepared_abort_returns_no_prefix_preserves_the_parent_and_reports_the_failure_once() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE q(k INTEGER PRIMARY KEY, v INT UNIQUE); BEGIN; INSERT INTO q VALUES(1,7)",
        )?;
        let mut st = db.prepare("INSERT INTO q VALUES(2,8),(3,?1) RETURNING k")?;
        let run = 'try_4: {
            match st.bind(1, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::Constraint)));
            assert!(invalid_column(&st, 0));
            assert!(matches!(st.step(db), Err(Error::Constraint)));
            assert!(matches!(st.reset(db), Err(Error::Constraint)));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM q") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                },
                1
            );
            assert!(matches!(st.step(db), Err(Error::Constraint)));
            Ok(())
        };
        assert!(matches!(checked_finish(st, db), Err(Error::Constraint)));
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(statement_run(db, "INSERT INTO q VALUES(4,9)")? == StepResult::Done);
        assert!(statement_run(db, "COMMIT")? == StepResult::Done);
        assert_eq!(connection_int(db, "SELECT sum(k) FROM q")?, 5);
        assert_eq!(connection_int(db, "SELECT sum(v) FROM q")?, 16);
        Ok(())
    }
}

#[test]
fn prepared_ddl_decodes_without_effects_index_rebuild_and_schema_rollback_invalidate_dml()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &bad in [
            "CREATE TABLE x(k INT CHECK(k>?1))",
            "CREATE TABLE x(k DEFAULT ?)",
            "CREATE TABLE x(k,)",
        ]
        .iter()
        {
            assert!(matches!(prepare_error(db, bad), Some(_)));
        }
        let mut ddl =
            db.prepare("CREATE TABLE t(k INTEGER PRIMARY KEY, v TEXT CHECK(v!='error'))")?;
        assert!(matches!(fs::exists("/db"), Ok(false)));
        let result = ddl.step(db);
        checked_finish(ddl, db)?;
        assert!(matches!(result, Ok(StepResult::Done)));
        assert!(statement_run(db, "INSERT INTO t VALUES(1,'a'),(2,'b')")? == StepResult::Done);
        for &bad in [
            "INSERT INTO t VALUES(?, )",
            "INSERT INTO t VALUES(?1,?2),",
            "INSERT INTO t VALUES(1,?) garbage",
            "INSERT INTO t VALUES(1,?+)",
            "INSERT INTO t SELECT ?",
            "INSERT INTO t SELECT * FROM no",
            "INSERT INTO t VALUES(1,(unknown))",
            "UPDATE t SET v=?1 WHERE nope=?2",
            "DELETE FROM t RETURNING nope",
        ]
        .iter()
        {
            assert!(matches!(prepare_error(db, bad), Some(_)));
        }
        let mut st = db.prepare("UPDATE t SET v=? WHERE k=? RETURNING *")?;
        let run = 'try_5: {
            match st.bind(1, &OwnedVal::Text(vec![99])) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match statement_run(db, "CREATE UNIQUE INDEX ix ON t(v)") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
                    && text_is(
                        match st.column(1) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        },
                        b"c"
                    )
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT k FROM t INDEXED BY ix WHERE v='c'") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                2
            );
            assert!(
                (match statement_run(db, "SAVEPOINT a") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match statement_run(db, "DROP INDEX ix") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match st.bind(1, &OwnedVal::Text(vec![97])) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match statement_run(db, "ROLLBACK TO a") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(matches!(st.step(db), Err(Error::Constraint)));
            assert!(matches!(st.reset(db), Err(Error::Constraint)));
            assert!(
                (match statement_run(db, "RELEASE a") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match statement_run(db, "DROP TABLE t") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(matches!(st.step(db), Err(Error::NotFound)));
            assert!(matches!(st.reset(db), Err(Error::NotFound)));
            assert!(
                (match statement_run(db, "CREATE TABLE t(v TEXT,extra INT,k INTEGER PRIMARY KEY)") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match statement_run(db, "INSERT INTO t VALUES('x',88,2)") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
                    && st.column_count() == 3
            );
            assert!(
                text_is(
                    match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    },
                    b"a"
                ) && (match test_integer(&st, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == 88
                    && (match test_integer(&st, 2) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    }) == 2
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
fn prepared_insert_select_freezes_the_original_rows_and_resolves_nested_slots_on_every_run()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY,k); INSERT INTO t VALUES(1,10),(2,20)")?;
        let mut st = db.prepare("INSERT INTO t WITH p(x) AS (SELECT ?) SELECT id+?2,(SELECT ?)+x+k FROM t,p WHERE id<=?4 ORDER BY id RETURNING id,k,?+k")?;
        let run = 'try_6: {
            assert!(st.column_count() == 3 && st.parameter_count() == 5);
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match st.bind(4, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match st.bind(5, &OwnedVal::Int(100)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            for step in 1u64..4 {
                match st.bind(2, &OwnedVal::Int(step as i64 * 2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                match st.bind(1, &OwnedVal::Int(step as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                for i in 1u64..3 {
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }) == StepResult::Row
                    );
                    let expected = i as i64 * 10 + step as i64 + 2;
                    assert_eq!(
                        match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        },
                        i as i64 + 2 * step as i64
                    );
                    assert!(
                        (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }) == expected
                            && (match test_integer(&st, 2) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            }) == 100 + expected
                    );
                }
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    }) == StepResult::Done
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
            }
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                },
                8
            );
            assert_eq!(db.session.pager.observed.compiles, 1);
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrainExit {
    All,
    Reset,
    Finish,
    Commit,
    Undo,
}

pub fn check_drain(
    db: &mut Database,
    st: &mut Statement,
    idle: &mut Statement,
) -> Result<(), Error> {
    st.bind(1, &OwnedVal::Int(1))?;
    st.bind(2, &OwnedVal::Blob(vec![0xff; 300]))?;
    assert!(st.step(db)? == StepResult::Row);
    assert!(db.session.draining.len() == 1 && db.session.draining[0].left == 256);
    assert!(matches!(db.session.draining[0].rows.span, Some(_)));
    assert!(db.session.pager.work.spool_top > 65_536);
    assert!(in_transaction(&db.session.pager));
    assert!(idle.step(db)? == StepResult::Row);
    idle.reset(db)?;
    assert_eq!(db.query("SELECT 1")?.rows.len() as u64, 1);
    assert!(matches!(db.exec("COMMIT"), Err(Error::Busy)));
    idle.bind(1, &OwnedVal::Int(8))
}

pub fn exercise_drain(db: &mut Database, st: &mut Statement, exit: DrainExit) -> Result<(), Error> {
    let mut idle = db.prepare("SELECT ?")?;
    let running = check_drain(db, st, &mut idle);
    checked_finish(idle, db)?;
    if let Err(e) = running {
        return Err(e);
    }
    assert!(test_integer(st, 0)? == 1 && test_integer(st, 1)? == 2);
    if exit == DrainExit::Reset || exit == DrainExit::Undo {
        st.reset(db)?;
        st.reset(db)?;
    } else if exit == DrainExit::All {
        for i in 2u64..258 {
            assert!(st.step(db)? == StepResult::Row);
            assert!(test_integer(st, 0)? == i as i64 && test_integer(st, 1)? == i as i64 + 1);
            assert_eq!(binding_bytes(st.column(2)?), 300);
        }
        assert!(st.step(db)? == StepResult::Done && st.step(db)? == StepResult::Done);
    };
    Ok(())
}

#[test]
fn prepared_spilled_returning_completes_257_updates_once_on_done_reset_and_finish() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(257))?;
        let mut plus = 0i64;
        for &exit in [
            DrainExit::All,
            DrainExit::Reset,
            DrainExit::Finish,
            DrainExit::Commit,
            DrainExit::Undo,
        ]
        .iter()
        {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let explicit = exit == DrainExit::Commit || exit == DrainExit::Undo;
            if explicit {
                let _ = db.exec("BEGIN")?;
            }
            let mut st = db.prepare("UPDATE t SET k=k+?1 RETURNING id,k-?3,?2")?;
            let run = 'try_7: {
                match st.bind(3, &OwnedVal::Int(plus)) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                match exercise_drain(db, &mut st, exit) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            assert!(db.session.pager.work.spool_top == 0 && db.session.draining.is_empty());
            assert!(in_transaction(&db.session.pager) == explicit);
            if exit == DrainExit::Commit {
                let _ = db.exec("COMMIT")?;
            }
            if exit == DrainExit::Undo {
                let _ = db.exec("ROLLBACK")?;
            } else {
                plus += 1;
            }
            assert_eq!(
                db.session.pager.observed.successors,
                (if exit == DrainExit::Undo { 0 } else { 1 })
            );
            assert_eq!(connection_int(db, "SELECT sum(k-id) FROM t")?, 257 * plus);
        }
        Ok(())
    }
}

pub fn abandon_write() -> Result<Statement, Error> {
    let db = Database::open_writer("/db", "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let mut st = db.prepare("UPDATE t SET k=k+1 RETURNING id,k")?;
    let run = st.step(db);
    if matches!(run, Ok(StepResult::Row)) {
        return Ok(st);
    }
    checked_finish(st, db)?;
    Err(Error::Corrupt)
}

#[test]
fn prepared_close_without_finalizing_abandons_every_pending_row() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(257))?;
        let orphan = abandon_write()?;
        release_orphan(orphan)?;
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(connection_int(db, "SELECT sum(k-id) FROM t")?, 0);
        Ok(())
    }
}

#[test]
fn prepared_finalize_reports_a_late_publish_error_leaves_the_connection_close_only() -> TestResult {
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ =
                db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(k INT); INSERT INTO t VALUES(1)")?;
            let mut st = db.prepare("UPDATE t SET k=k+1 RETURNING k")?;
            let row = st.step(db);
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
            let closed = checked_finish(st, db);
            assert!(matches!(row, Ok(StepResult::Row)) && matches!(closed, Err(Error::Io)));
            assert!(matches!(db.session.pager.phase, Phase::Poisoned));
            assert!(matches!(db.exec("ROLLBACK"), Err(Error::Io)));
            assert!(matches!(prepare_error(db, "SELECT 1"), Some(Error::Io)));
            Ok(())
        }
    }
}

pub fn step_and_rewind(st: &mut Statement, db: &mut Database) -> Result<(), Error> {
    assert!(st.step(db)? == StepResult::Done);
    st.reset(db)
}

pub fn repeated_steps(
    db: &mut Database,
    start: &mut Statement,
    edit: &mut Statement,
    stop: &mut Statement,
) -> Result<(), Error> {
    let seen = db.session.pager.observed;
    assert!(seen.admissions == 1 && seen.closed == 1 && seen.compiles == 3);
    assert!(seen.visits >= seen.claims && seen.claims > 3);
    for i in 0u64..32 {
        step_and_rewind(start, db)?;
        edit.bind(1, &OwnedVal::Int(1 + ((i * 7) % 32) as i64))?;
        step_and_rewind(edit, db)?;
        step_and_rewind(stop, db)?;
        let now = db.session.pager.observed;
        assert!(now.visits == seen.visits && now.claims == seen.claims);
        assert!(now.catalogs == seen.catalogs && now.compiles == seen.compiles);
        assert!(now.admissions == 1 && now.closed == 1 && now.successors == i + 1);
        assert!(vs_proven(&db.session.pager));
    }
    step_and_rewind(start, db)?;
    step_and_rewind(stop, db)?;
    assert_eq!(db.session.pager.observed.successors, 32);
    Ok(())
}

pub fn edit_repeatedly(
    db: &mut Database,
    start: &mut Statement,
    edit: &mut Statement,
) -> Result<(), Error> {
    let mut stop = db.prepare("COMMIT")?;
    let run = repeated_steps(db, start, edit, &mut stop);
    checked_finish(stop, db)?;
    if let Err(e) = run {
        return Err(e);
    };
    Ok(())
}

pub fn prepared_cycle(db: &mut Database, start: &mut Statement) -> Result<(), Error> {
    let mut edit = db.prepare("UPDATE t SET k=k+1 WHERE id=?1")?;
    let run = edit_repeatedly(db, start, &mut edit);
    checked_finish(edit, db)?;
    if let Err(e) = run {
        return Err(e);
    };
    Ok(())
}

#[test]
fn prepared_point_commits_transfer_admission_through_checkpoint_no_op_and_rebind() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(32))?;
        for &n in [0i64, 4].iter() {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&format!(
                "PRAGMA synchronous=FULL; PRAGMA wal_autocheckpoint={n}"
            ))?;
            let mut start = db.prepare("BEGIN IMMEDIATE")?;
            let run = prepared_cycle(db, &mut start);
            checked_finish(start, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            let expected = if n == 0 { 1i64 } else { 2 };
            assert_eq!(connection_int(db, "SELECT min(k-id) FROM t")?, expected);
            assert_eq!(connection_int(db, "SELECT max(k-id) FROM t")?, expected);
        }
        Ok(())
    }
}

#[test]
fn prepared_writes_cannot_escalate_a_reader_and_a_wal_writer_edits_its_pinned_files_under_a_replaced_name()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(3))?;
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for &sql in [
                "INSERT INTO t DEFAULT VALUES",
                "UPDATE t SET k=5",
                "DELETE FROM t",
                "DROP TABLE t",
            ]
            .iter()
            {
                assert!(matches!(prepare_error(db, sql), Some(Error::Transaction)));
            }
            assert!(matches!(
                statement_run(db, "BEGIN IMMEDIATE"),
                Err(Error::Transaction)
            ));
            assert_eq!(connection_int(db, "SELECT sum(k) FROM t")?, 6);
        }
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut st = db.prepare("UPDATE t SET k=? RETURNING id")?;
        let run = 'try_8: {
            match st.bind(1, &OwnedVal::Int(6)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(matches!(fs::rename("/db", "/old"), Ok(_)));
            assert!(matches!(fs::write("/db", &[]), Ok(_)));
            // Stock SQLite keeps to the held descriptors; the new name is untouched.
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Row
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            match st.clear_bindings() {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(!in_transaction(&db.session.pager));
            assert!(
                db.session.pager.observed.successors == 1
                    && matches!(fs::stat("/db"), Ok(meta) if meta.len == 0)
            );
            assert!(
                matches!(fs::remove("/db"), Ok(_)) && matches!(fs::rename("/old", "/db"), Ok(_))
            );
            assert_eq!(
                match connection_int(db, "SELECT sum(k) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                },
                18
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
fn prepared_late_check_failure_drops_spilled_rows_and_only_its_private_statement_level()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(257))?;
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE q(id INTEGER PRIMARY KEY,k INT CHECK(k<=257),s TEXT DEFAULT 'abc'); BEGIN; SAVEPOINT a")?;
        assert!(statement_run(db, "INSERT INTO q(id,k) SELECT id,k FROM t")? == StepResult::Done);
        let mut st = db.prepare("UPDATE q SET k=k+1 RETURNING k,?1")?;
        let run = 'try_9: {
            match st.bind(1, &OwnedVal::Blob(vec![0x44; 300])) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            for _ in 0u64..2 {
                assert!(matches!(st.step(db), Err(Error::Constraint)));
                assert!(matches!(st.reset(db), Err(Error::Constraint)));
                assert!(db.session.pager.work.spool_top == 0 && db.session.draining.is_empty());
                assert!(in_transaction(&db.session.pager));
                assert_eq!(
                    match connection_int(db, "SELECT count(*) FROM q WHERE k=id AND s='abc'") {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    },
                    257
                );
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(statement_run(db, "UPDATE OR IGNORE q SET k=k+1 RETURNING k")? == StepResult::Row);
        assert_eq!(connection_int(db, "SELECT sum(k-id) FROM q")?, 256);
        let _ = db.exec("ROLLBACK TO a; RELEASE a; COMMIT")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM q")?, 0);
        Ok(())
    }
}
