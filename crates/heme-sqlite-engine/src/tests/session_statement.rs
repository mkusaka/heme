use super::*;

pub fn checked_finish(st: Statement, db: &mut Database) -> Result<(), Error> {
    match Statement::finish(st, db) {
        StatementEnd::Closed => Ok(()),
        StatementEnd::Failed(e) => Err(e),
        StatementEnd::WrongOwner(still_live) => {
            release_statement(still_live);
            Err(Error::Usage)
        }
    }
}

pub fn test_close_statement(st: Statement, db: &mut Database) {
    let result = checked_finish(st, db);
    assert!(matches!(result, Ok(_)));
}

pub fn prepare_error(db: &mut Database, sql: &str) -> Option<Error> {
    let attempt = db.prepare(sql);
    match attempt {
        Err(e) => Some(e),
        Ok(st) => {
            test_close_statement(st, db);
            None
        }
    }
}

pub fn test_integer(st: &Statement, column: u32) -> Result<i64, Error> {
    integer_cell(st.column(column)?)
}

pub fn integer_cell(value: &OwnedVal) -> Result<i64, Error> {
    if let OwnedVal::Int(n) = value {
        return Ok(*n);
    }
    Err(Error::Corrupt)
}

pub fn text_is(value: &OwnedVal, expected: &[u8]) -> bool {
    matches!(value, OwnedVal::Text(b) if mu_bytes(b, expected))
}

pub fn blob_is(value: &OwnedVal, expected: &[u8]) -> bool {
    matches!(value, OwnedVal::Blob(b) if mu_bytes(b, expected))
}

pub fn null_cell(value: &OwnedVal) -> bool {
    matches!(value, OwnedVal::Null)
}

#[test]
fn statement_owns_typed_slots_across_cte_and_limit_not_sql_substitutions() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let sql = "WITH q(x) AS (VALUES(?3)) SELECT ?1 AS a,x,? AS z,?1,'?2' FROM q /* ?42 */ LIMIT ?5; -- ?6";
        let mut st = db.prepare(sql)?;
        let run = 'try_1: {
            assert_eq!(st.parameter_count(), 5);
            assert_eq!(st.column_count(), 5);
            assert!(mu_bytes(
                match st.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                b"a"
            ));
            assert!(mu_bytes(
                match st.column_name(3) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                b"?1"
            ));
            let bytes: Vec<u8> = vec![65, 0, 66];
            let mut original = OwnedVal::Text(bytes);
            match st.bind(1, &original) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            original = OwnedVal::Null;
            match st.bind(3, &OwnedVal::Int(9007199254740993)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(4, &OwnedVal::Blob(vec![0, 255])) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(5, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            for _ in 0u64..2 {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == StepResult::Row
                );
                assert!(text_is(
                    match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    b"A\0B"
                ));
                assert_eq!(
                    match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    9007199254740993
                );
                assert!(blob_is(
                    match st.column(2) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    &[0, 255]
                ));
                assert!(text_is(
                    match st.column(3) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    b"A\0B"
                ));
                assert!(text_is(
                    match st.column(4) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    b"?2"
                ));
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == StepResult::Done
                );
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
            }
            match st.bind(5, &OwnedVal::Int(0)) {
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
            match st.clear_bindings() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(5, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
            );
            for i in 0u64..4 {
                assert!(null_cell(match st.column(i as u32) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }));
            }
            assert!(text_is(
                match st.column(4) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                b"?2"
            ));
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(db.session.pager.observed.compiles, 1);
        assert_eq!(db.session.reading.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn ctes_keep_source_slots_across_forward_references_repeated_reads_and_rebinding() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut st = db.prepare(
            "WITH a(k,v) AS NOT MATERIALIZED (SELECT x,? FROM b),
            unused AS (SELECT ? FROM missing), b(x) AS MATERIALIZED (VALUES(?))
            SELECT k,v,(SELECT x FROM b),? FROM a",
        )?;
        let run = 'try_2: {
            assert_eq!(st.parameter_count(), 4);
            for &n in [7i64, 19i64].iter() {
                match st.bind(1, &OwnedVal::Int(10 + n)) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                match st.bind(3, &OwnedVal::Int(n)) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                match st.bind(4, &OwnedVal::Int(20 + n)) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == StepResult::Row
                );
                assert_eq!(
                    match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    n
                );
                assert_eq!(
                    match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    10 + n
                );
                assert_eq!(
                    match test_integer(&st, 2) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    n
                );
                assert_eq!(
                    match test_integer(&st, 3) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    20 + n
                );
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
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(db.session.pager.observed.compiles, 1);
        assert!(matches!(
            prepare_error(db, "WITH a AS (SELECT * FROM a) SELECT * FROM a"),
            Some(Error::Unsupported)
        ));
        assert!(matches!(
            prepare_error(db, "WITH a AS (SELECT * FROM (SELECT 1 + )) SELECT 9"),
            Some(_)
        ));
        Ok(())
    }
}

pub fn invalid_column(st: &Statement, column: u32) -> bool {
    let result = st.column(column);
    matches!(result, Err(Error::Usage))
}

pub fn invalid_name(st: &Statement, column: u32) -> bool {
    let result = st.column_name(column);
    matches!(result, Err(Error::Usage))
}

pub fn statement_run(db: &mut Database, sql: &str) -> Result<StepResult, Error> {
    let mut st = db.prepare(sql)?;
    let result = st.step(db);
    checked_finish(st, db)?;
    match result {
        Ok(value) => Ok(value),
        Err(e) => Err(e),
    }
}

#[test]
fn statement_preparation_is_single_bound_unexecuted_and_checks_parameter_tokens() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &sql in [
            "",
            ";",
            "-- comment",
            "SELECT ?0",
            "SELECT ?32767",
            "SELECT ?99999999999999999999999",
            "SELECT ?2z",
            "SELECT :",
            "SELECT @",
            "SELECT $",
            "SELECT ?1.2",
            "SELECT 1\0;",
            "SELECT 1 /*",
            "SELECT 1; --a\n SELECT 2",
            "SELECT nope FROM missing",
            "SELECT (SELECT nope)",
            "BEGIN; COMMIT",
        ]
        .iter()
        {
            assert!(matches!(prepare_error(db, sql), Some(_)));
        }
        assert!(matches!(db.family, None));
        let cmd = db.prepare("BEGIN IMMEDIATE; -- ;")?;
        assert!(!in_transaction(&db.session.pager));
        assert_eq!(cmd.column_count(), 0);
        test_close_statement(cmd, db);
        assert!(!in_transaction(&db.session.pager));
        assert!(statement_run(db, "BEGIN IMMEDIATE")? == StepResult::Done);
        let mut ending = db.prepare("COMMIT")?;
        assert!(in_transaction(&db.session.pager));
        let done = ending.step(db);
        assert!(matches!(done, Ok(StepResult::Done)));
        assert!(!in_transaction(&db.session.pager));
        test_close_statement(ending, db);
        assert!(!fs::exists("/db")?);
        let mut stmt = db.prepare("SELECT ?32766 AS [??], 'x''?',x'3f',?1 /* ? */ LIMIT 0")?;
        let run = 'try_3: {
            assert_eq!(stmt.parameter_count(), 32766);
            assert_eq!(stmt.column_count(), 4);
            assert!(mu_bytes(
                match stmt.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                b"??"
            ));
            assert!(mu_bytes(
                match stmt.column_name(3) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                b"?1 /* ? */"
            ));
            assert!(invalid_name(&stmt, 4));
            assert!(invalid_column(&stmt, 0));
            assert!(matches!(stmt.bind(0, &OwnedVal::Int(3)), Err(Error::Usage)));
            assert!(matches!(
                stmt.bind(32767, &OwnedVal::Int(3)),
                Err(Error::Usage)
            ));
            match stmt.bind(32766, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match stmt.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            assert!(matches!(stmt.bind(1, &OwnedVal::Int(3)), Err(Error::Usage)));
            assert!(invalid_column(&stmt, 0));
            match stmt.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(invalid_column(&stmt, 0));
            Ok(())
        };
        checked_finish(stmt, db)?;
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn statement_nested_slots_keep_anonymous_occurrences_distinct_typed_and_value_sensitive()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut st = db.prepare("SELECT (SELECT ?) AS v, ? FROM (SELECT ? AS a) WHERE a = ?4 UNION ALL SELECT (SELECT ?), ? LIMIT ? OFFSET ?")?;
        let run = 'try_4: {
            assert_eq!(st.parameter_count(), 8);
            match st.bind(1, &OwnedVal::Text(Vec::new())) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(2, &OwnedVal::Blob(Vec::new())) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(4, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(5, &OwnedVal::Int(i64::MIN)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(6, &OwnedVal::Int(i64::MAX)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(7, &OwnedVal::Text(vec![50])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(8, &OwnedVal::Int(0)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
            );
            assert!(
                text_is(
                    match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    },
                    b""
                ) && blob_is(
                    match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    },
                    b""
                )
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == i64::MIN
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) == i64::MAX
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(8, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(5, &OwnedVal::Real(f64::from_bits(0x7ff8000000000000))) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(6, &OwnedVal::Blob(vec![65, 0, 66])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
                    && null_cell(match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    })
            );
            assert!(blob_is(
                match st.column(1) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                },
                b"A\0B"
            ));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match st.bind(4, &OwnedVal::Text(vec![49])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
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

pub fn check_sibling(db: &mut Database, scan: &mut Statement) -> Result<(), Error> {
    let mut sibling = db.prepare("SELECT ?")?;
    let outcome = sibling_checks(db, scan, &mut sibling);
    checked_finish(sibling, db)?;
    if let Err(e) = outcome {
        return Err(e);
    }
    assert_eq!(test_integer(scan, 0)?, 1);
    Ok(())
}

pub fn sibling_checks(
    db: &mut Database,
    scan: &mut Statement,
    sibling: &mut Statement,
) -> Result<(), Error> {
    assert!(scan.step(db)? == StepResult::Row);
    assert_eq!(test_integer(scan, 0)?, 1);
    sibling.bind(1, &OwnedVal::Int(99))?;
    assert!(sibling.step(db)? == StepResult::Row && test_integer(sibling, 0)? == 99);
    assert!(sibling.step(db)? == StepResult::Done);
    assert!(matches!(db.exec("COMMIT"), Err(Error::Busy)));
    assert!(matches!(db.exec("DROP TABLE t"), Err(Error::Busy)));
    assert_eq!(db.query("SELECT 1")?.rows.len() as u64, 1);
    assert!(matches!(db.exec("BEGIN"), Err(Error::Busy)));
    sibling.reset(db)?;
    assert!(matches!(scan.bind(1, &OwnedVal::Null), Err(Error::Usage)));
    assert!(matches!(scan.clear_bindings(), Err(Error::Usage)));
    assert!(invalid_column(scan, 2));
    Ok(())
}

/// The read-only-directory reader: a WAL reader that could not create an index
/// keeps the unlocked watch. MemFs cannot refuse the create, so the test drops
/// the index its open made and takes the watch that open would have kept.
pub fn watch_as_readonly_dir(db: &mut Database) -> Result<(), Error> {
    assert!(
        matches!(db.session.pager.lease.guard, Guard::Live(_)) && db.session.pager.files.made_shm
    );
    db.session.pager.lease.guard = Guard::Watch;
    db.session.pager.files.made_shm = false;
    db.session.pager.files.shm_rw = false;
    close_slot(&mut db.session.pager.files.shm);
    fs::remove(&db.session.pager.files.shm_name).map_err(|_| Error::Io)?;
    Ok(())
}

#[test]
fn a_live_prepared_reader_keeps_its_pinned_index_when_the_shm_name_is_replaced_or_removed()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(2))?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(db.session.pager.lease.guard, Guard::Live(_)) && fs::exists("/db-shm")?);
        let mut st = db.prepare("SELECT id FROM t ORDER BY id")?;
        let run = 'try_5: {
            assert!(matches!(fs::write("/db-shm", &[]), Ok(_)));
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    }) == 1
            );
            assert!(matches!(fs::remove("/db-shm"), Ok(_)));
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    }) == 2
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    }) == 1
            );
            Ok(())
        };
        test_close_statement(st, db);
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn a_prepared_reader_rejects_a_new_wal_index_both_before_and_between_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(2))?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        watch_as_readonly_dir(db)?;
        let mut st = db.prepare("SELECT id FROM t ORDER BY id")?;
        let run = 'try_6: {
            // A refusal before execution leaves no error for reset.
            assert!(matches!(fs::write("/db-shm", &[]), Ok(_)));
            assert!(matches!(st.step(db), Err(Error::Busy)));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(matches!(fs::remove("/db-shm"), Ok(_)));
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                },
                1
            );
            // Once a row has escaped, the failed step stays sticky until reset.
            assert!(matches!(fs::write("/db-shm", &[]), Ok(_)));
            assert!(matches!(st.step(db), Err(Error::Busy)));
            assert!(invalid_column(&st, 0));
            assert!(matches!(fs::remove("/db-shm"), Ok(_)));
            assert!(matches!(st.step(db), Err(Error::Busy)));
            assert!(matches!(st.reset(db), Err(Error::Busy)));
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                },
                1
            );
            Ok(())
        };
        test_close_statement(st, db);
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn the_completion_after_a_point_hit_or_a_singleton_still_observes_a_new_wal_index() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(2))?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        watch_as_readonly_dir(db)?;
        let reads: Vec<String> = vec![
            "SELECT id FROM t WHERE id=1".to_string(),
            "SELECT 1".to_string(),
        ];
        for sql in (&reads).iter() {
            let mut st = db.prepare(sql)?;
            let run = 'try_7: {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    }) == StepResult::Row
                );
                assert_eq!(
                    match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    1
                );
                assert!(matches!(fs::write("/db-shm", &[]), Ok(_)));
                assert!(matches!(st.step(db), Err(Error::Busy)));
                assert!(invalid_column(&st, 0));
                assert!(matches!(fs::remove("/db-shm"), Ok(_)));
                assert!(matches!(st.step(db), Err(Error::Busy)));
                assert!(matches!(st.reset(db), Err(Error::Busy)));
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    }) == StepResult::Row
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            test_close_statement(st, db);
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        Ok(())
    }
}

#[test]
fn statement_pulls_table_leaves_before_end_of_scan_and_excludes_siblings_while_yielding()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(1600))?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let before = db.session.pager.requests;
        let mut scan = db.prepare("SELECT id,v FROM t WHERE id >= ? ORDER BY id")?;
        assert_eq!(db.session.pager.requests, before);
        let run = 'try_8: {
            match scan.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            match check_sibling(db, &mut scan) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            let first = db.session.pager.requests;
            assert!(first > before && first - before < 10);
            assert!(
                db.session.reading.is_empty()
                    && db.session.frame.len() == 1
                    && db.session.frame[0].rows.is_empty()
            );
            for n in 2u64..1601 {
                assert!(
                    (match scan.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == StepResult::Row
                );
                assert_eq!(
                    match test_integer(&scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    },
                    n as i64
                );
                assert!(text_is(
                    match scan.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    },
                    b"seed"
                ));
            }
            assert!(
                (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Done
            );
            assert!(db.session.pager.requests > first + 20);
            assert!(db.session.pager.requests - before < 150);
            assert_eq!(db.session.reading.len() as u64, 0);
            match scan.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            match scan.bind(1, &OwnedVal::Int(1598)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == 1598
            );
            match scan.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            match scan.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(
                (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == 3
            );
            Ok(())
        };
        checked_finish(scan, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(db.session.reading.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn statement_point_rebinds_after_ddl_rollback_and_vacuum_but_not_an_ordinary_commit() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY,v);INSERT INTO t VALUES(2,77)")?;
        let mut st = db.prepare("SELECT * FROM t WHERE k=?1")?;
        let run = 'try_9: {
            match st.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }) == 77
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            let _ = match db.exec("UPDATE t SET v=88") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            match st.bind(1, &OwnedVal::Text(vec![50])) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }) == 88
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            match st.bind(1, &OwnedVal::Blob(vec![50])) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            match st.bind(1, &OwnedVal::Real(2.0)) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert_eq!(db.session.pager.observed.compiles, 1);
            let _ = match db.exec("SAVEPOINT a; DROP TABLE t;CREATE TABLE t(x, k INTEGER PRIMARY KEY, y); INSERT INTO t VALUES(10,2,20)") { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 2) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }) == 20
            );
            assert!(
                st.column_count() == 3
                    && mu_bytes(
                        match st.column_name(0) {
                            Ok(v) => v,
                            Err(e) => break 'try_9 Err(e),
                        },
                        b"x"
                    )
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            let _ = match db.exec("ROLLBACK TO a;RELEASE a") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }) == 88
            );
            assert!(
                st.column_count() == 2
                    && mu_bytes(
                        match st.column_name(1) {
                            Ok(v) => v,
                            Err(e) => break 'try_9 Err(e),
                        },
                        b"v"
                    )
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            let _ = match db.exec("VACUUM MAIN") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }) == 88
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert_eq!(db.session.pager.observed.compiles, 4);
            let _ = match db.exec("DROP TABLE t") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::NotFound)));
            assert!(matches!(st.reset(db), Err(Error::NotFound)));
            let _ = match db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY); INSERT INTO t VALUES(2)")
            {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Row
                    && st.column_count() == 1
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

pub fn reject_alien(mut st: Statement, other: &mut Database) -> Result<Statement, Error> {
    let step_result = st.step(other);
    let reset_result = st.reset(other);
    let rejected =
        matches!(step_result, Err(Error::Usage)) && matches!(reset_result, Err(Error::Usage));
    match Statement::finish(st, other) {
        StatementEnd::WrongOwner(back) => {
            if !rejected {
                release_statement(back);
                return Err(Error::Corrupt);
            }
            Ok(back)
        }
        StatementEnd::Closed | StatementEnd::Failed(_) => Err(Error::Corrupt),
    }
}

pub fn retain_live(st: Statement) -> Result<Statement, Error> {
    match Statement::release_closed(st) {
        None => Err(Error::Corrupt),
        Some(live) => Ok(live),
    }
}

pub fn release_orphan(st: Statement) -> Result<(), Error> {
    match Statement::release_closed(st) {
        None => Ok(()),
        Some(live) => {
            release_statement(live);
            Err(Error::Corrupt)
        }
    }
}

pub fn orphan_read(path: &str) -> Result<Statement, Error> {
    let a = Database::open_writer(path, "")?;
    let mut a_scope = Scoped::new(a, Database::close);
    let a = &mut *a_scope;
    let b = Database::open_writer("/other", "")?;
    let mut b_scope = Scoped::new(b, Database::close);
    let b = &mut *b_scope;
    let first = a.prepare("SELECT ?1")?;
    let second = reject_alien(first, b)?;
    let mut st = retain_live(second)?;
    let result = 'try_10: {
        match st.bind(1, &OwnedVal::Int(7)) {
            Ok(v) => v,
            Err(e) => break 'try_10 Err(e),
        };
        let row = match st.step(a) {
            Ok(v) => v,
            Err(e) => break 'try_10 Err(e),
        };
        Ok(row == StepResult::Row
            && (match test_integer(&st, 0) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            }) == 7)
    };
    if matches!(result, Ok(true)) {
        return Ok(st);
    }
    checked_finish(st, a)?;
    Err(Error::Corrupt)
}

#[test]
fn statement_owner_is_not_an_epoch_or_a_path_close_retires_live_reads() -> TestResult {
    {
        let _fs = MemRoot::new();

        let orphan = orphan_read("/db")?;
        let same = Database::open_writer("/db", "");
        let replacement = match same {
            Ok(db) => db,
            Err(e) => {
                release_orphan(orphan)?;
                return Err(e.into());
            }
        };
        let mut replacement_scope = Scoped::new(replacement, Database::close);
        let replacement = &mut *replacement_scope;
        let mut old = reject_alien(orphan, replacement)?;
        let bad_bind = old.bind(1, &OwnedVal::Int(8));
        let bad_clear = old.clear_bindings();
        let retired = invalid_column(&old, 0)
            && invalid_name(&old, 0)
            && old.parameter_count() == 1
            && old.column_count() == 1;
        release_orphan(old)?;
        assert!(
            retired
                && matches!(bad_bind, Err(Error::Usage))
                && matches!(bad_clear, Err(Error::Usage))
        );
        assert!(statement_run(replacement, "SELECT 1")? == StepResult::Row);
        Ok(())
    }
}

#[test]
fn statement_sticky_failed_step_reset_once_and_finalize_reporting() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut st = db.prepare("SELECT abs(?1)")?;
        let run = 'try_11: {
            match st.bind(1, &OwnedVal::Int(i64::MIN)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::IntegerOverflow)));
            assert!(matches!(st.step(db), Err(Error::IntegerOverflow)));
            assert!(matches!(st.bind(1, &OwnedVal::Int(1)), Err(Error::Usage)));
            assert!(matches!(st.reset(db), Err(Error::IntegerOverflow)));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(-1)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    }) == 1
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(i64::MIN)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::IntegerOverflow)));
            Ok(())
        };
        assert!(matches!(
            checked_finish(st, db),
            Err(Error::IntegerOverflow)
        ));
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(matches!(&db.family, Some(f) if f.children == 0 && db.active_serial == 0));
        Ok(())
    }
}

#[test]
fn statement_controls_and_pragmas_publish_only_on_step_and_return_typed_cells() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut cmd = db.prepare("PRAGMA journal_mode=WAL")?;
        let run = 'try_12: {
            assert!(matches!(fs::exists("/db"), Ok(false)));
            assert!(
                cmd.column_count() == 1
                    && mu_bytes(
                        match cmd.column_name(0) {
                            Ok(v) => v,
                            Err(e) => break 'try_12 Err(e),
                        },
                        b"journal_mode"
                    )
            );
            assert!(
                (match cmd.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                }) == StepResult::Row
                    && text_is(
                        match cmd.column(0) {
                            Ok(v) => v,
                            Err(e) => break 'try_12 Err(e),
                        },
                        b"wal"
                    )
            );
            assert!(
                (match cmd.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(cmd, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(statement_run(db, "PRAGMA user_version=15")? == StepResult::Done);
        let mut ver = db.prepare("PRAGMA user_version")?;
        let read = 'try_13: {
            Ok((match ver.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) == StepResult::Row
                && (match test_integer(&ver, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }) == 15)
        };
        checked_finish(ver, db)?;
        assert!(matches!(read, Ok(true)));
        let mut cp = db.prepare("PRAGMA wal_checkpoint(TRUNCATE)")?;
        let checkpoint = 'try_14: {
            assert!(
                cp.column_count() == 3
                    && mu_bytes(
                        match cp.column_name(2) {
                            Ok(v) => v,
                            Err(e) => break 'try_14 Err(e),
                        },
                        b"checkpointed"
                    )
            );
            assert!(
                (match cp.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                }) == StepResult::Row
            );
            for i in 0u64..3 {
                assert_eq!(
                    match test_integer(&cp, i as u32) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    },
                    0
                );
            }
            Ok(())
        };
        checked_finish(cp, db)?;
        if let Err(e) = checkpoint {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn statement_ordered_primary_and_secondary_cursors_aggregate_and_blocking_sort() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(300))?;
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE w(n INTEGER PRIMARY KEY, k INTEGER) WITHOUT ROWID;CREATE INDEX wx ON w(k DESC);INSERT INTO w SELECT id,k FROM t")?;
        for &sql in [
            "SELECT k FROM t ORDER BY id DESC",
            "SELECT k FROM t INDEXED BY desc_k WHERE k>=?",
            "SELECT k FROM w INDEXED BY wx WHERE k>=?",
            "SELECT k FROM w ORDER BY k DESC",
        ]
        .iter()
        {
            let mut st = db.prepare(sql)?;
            let run = 'try_15: {
                if st.parameter_count() > 0 {
                    match st.bind(1, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    };
                }
                for i in 0u64..300 {
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_15 Err(e),
                        }) == StepResult::Row
                    );
                    assert_eq!(
                        match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_15 Err(e),
                        },
                        300 - i as i64
                    );
                }
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        let mut scan = db.prepare("SELECT * FROM w NOT INDEXED")?;
        let read = 'try_16: {
            for n in 1u64..301 {
                assert!(
                    (match scan.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    }) == StepResult::Row
                );
                assert_eq!(
                    match test_integer(&scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    },
                    n as i64
                );
                assert!(db.session.reading.is_empty() && db.session.frame[0].rows.is_empty());
            }
            assert!(
                (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(scan, db)?;
        if let Err(e) = read {
            return Err(e.into());
        }
        let mut total = db.prepare("SELECT k%2 AS x,sum(k) FROM w GROUP BY x ORDER BY 1 DESC")?;
        let grouped = 'try_17: {
            assert!(
                (match total.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&total, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_17 Err(e),
                    }) == 22500
            );
            assert!(
                (match total.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&total, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_17 Err(e),
                    }) == 22650
            );
            assert!(
                (match total.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(total, db)?;
        if let Err(e) = grouped {
            return Err(e.into());
        };
        Ok(())
    }
}

pub fn real_bits(value: &OwnedVal) -> Result<u64, Error> {
    if let OwnedVal::Real(n) = value {
        return Ok((*n).to_bits());
    }
    Err(Error::Corrupt)
}

#[test]
fn statement_preserves_raw_text_and_non_nan_doubles_on_the_read_only_handle() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ =
            write_test_script("CREATE TABLE t(id INTEGER PRIMARY KEY); INSERT INTO t VALUES(1)")?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut st = db.prepare("SELECT ?,?2,?3,id FROM t WHERE id=?4")?;
        let run = 'try_18: {
            match st.bind(1, &OwnedVal::Text(vec![255, 0, 128])) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match st.bind(2, &OwnedVal::Blob(Vec::new())) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match st.bind(4, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            let patterns: Vec<u64> = vec![
                0,
                0x8000000000000000,
                0x7ff0000000000000,
                0xfff0000000000000,
                1,
                0x400921fb54442d18,
            ];
            for &pattern in patterns.iter() {
                match st.bind(3, &OwnedVal::Real(f64::from_bits(pattern))) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Row
                );
                assert!(text_is(
                    match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    },
                    &[255, 0, 128]
                ));
                assert!(blob_is(
                    match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    },
                    b""
                ));
                assert_eq!(
                    match real_bits(match st.column(2) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    },
                    pattern
                );
                assert_eq!(
                    match test_integer(&st, 3) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    },
                    1
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                };
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(statement_run(db, "BEGIN")? == StepResult::Done);
        assert!(in_transaction(&db.session.pager));
        assert!(statement_run(db, "COMMIT")? == StepResult::Done);
        assert!(!in_transaction(&db.session.pager));
        assert!(matches!(
            statement_run(db, "BEGIN IMMEDIATE"),
            Err(Error::Transaction)
        ));
        assert!(matches!(
            statement_run(db, "BEGIN EXCLUSIVE"),
            Err(Error::Transaction)
        ));
        assert!(matches!(
            statement_run(db, "PRAGMA user_version=10"),
            Err(Error::Transaction)
        ));
        Ok(())
    }
}

pub fn rowid_binding(i: u64) -> OwnedVal {
    match i {
        0 => OwnedVal::Int(670),
        1 => OwnedVal::Real(670.0),
        2 => OwnedVal::Text(own_bytes(b"670")),
        3 => OwnedVal::Real(670.5),
        4 => OwnedVal::Null,
        5 => OwnedVal::Blob(own_bytes(b"670")),
        6 => OwnedVal::Text(own_bytes(b"not-a-number")),
        7 => OwnedVal::Text(own_bytes(b"6.7e2")),
        8 => OwnedVal::Text(vec![54, 55, 48, 0, 122]),
        9 => OwnedVal::Text(vec![9, 32, 54, 55, 48, 46, 48, 10]),
        10 => OwnedVal::Text(own_bytes(b"+0670")),
        11 => OwnedVal::Int(i64::MIN),
        12 => OwnedVal::Int(i64::MAX),
        13 => OwnedVal::Int(9007199254740993),
        14 => OwnedVal::Real(1.0e300),
        15 => OwnedVal::Text(own_bytes(b"9223372036854775808")),
        16 => OwnedVal::Real(-0.5),
        _ => OwnedVal::Text(own_bytes(b"670x")),
    }
}

/// Which bindings find key 670, and which must be proven empty without a seek.
pub fn rowid_hits(i: u64) -> bool {
    i == 0 || i == 1 || i == 2 || (i >= 7 && i <= 10)
}

pub fn rowid_proven_empty(i: u64) -> bool {
    i == 3 || i == 4 || i == 5 || i == 6 || i >= 14
}

#[test]
fn rowid_equality_seeks_or_proves_empty_for_every_storage_class_in_both_orders_and_with_a_residual()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(1600))?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &sql in [
            "SELECT k FROM t WHERE id=?1",
            "SELECT k FROM t WHERE ?1=id",
            "SELECT k FROM t WHERE id=?1 AND k>=600",
        ]
        .iter()
        {
            let mut st = db.prepare(sql)?;
            let run = 'try_19: {
                for round in 0..2u64 {
                    for i in 0..18u64 {
                        match st.bind(1, &rowid_binding(i)) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                        let before = db.session.pager.requests;
                        let first = match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                        let spent = db.session.pager.requests - before;
                        if rowid_hits(i) {
                            assert!(
                                first == StepResult::Row
                                    && (match test_integer(&st, 0) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_19 Err(e),
                                    }) == 670
                            );
                            assert!(
                                (match st.step(db) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_19 Err(e),
                                }) == StepResult::Done
                            );
                            assert!(spent <= 8);
                        } else {
                            assert!(first == StepResult::Done);
                            if rowid_proven_empty(i) {
                                assert_eq!(spent, 0);
                            } else {
                                assert!(spent <= 8);
                            }
                        }
                        match st.reset(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                    }
                    assert!(round < 2);
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            // The direct caller derives the same bound from the same filter.
            for i in 0..18u64 {
                let rows = db.query_params(sql, &[rowid_binding(i)])?;
                assert_eq!(rows.rows.len() as u64, (if rowid_hits(i) { 1 } else { 0 }));
                if rowid_proven_empty(i) {
                    assert!(matches!(rows.outcome.plan, Plan::RowidRange(r) if r.lo > r.hi));
                }
            }
        }
        Ok(())
    }
}

#[test]
fn rowid_classification_stays_out_of_projections_disjunctions_is_joins_and_non_alias_keys()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, k); INSERT INTO t VALUES(3,30),(5,50);
            CREATE TABLE d(id INTEGER PRIMARY KEY DESC, v); INSERT INTO d VALUES(5,'d');
            CREATE TABLE w(id INTEGER PRIMARY KEY, v) WITHOUT ROWID; INSERT INTO w VALUES(5,'w');
            CREATE TABLE s(rowid TEXT, v); INSERT INTO s VALUES('x','s');
            CREATE TABLE u(id INTEGER PRIMARY KEY, x); INSERT INTO u VALUES(5,55)",
        )?;
        let projected = db.query_params("SELECT id=?1 FROM t WHERE id=5", &[OwnedVal::Null])?;
        assert!(projected.rows.len() == 1 && null_cell(&projected.rows[0].vals[0]));
        let truthy = db.query_params(
            "SELECT id=?1, ?1=id FROM t WHERE id=5",
            &[OwnedVal::Text(own_bytes(b"5"))],
        )?;
        assert!(
            integer_cell(&truthy.rows[0].vals[0])? == 1
                && integer_cell(&truthy.rows[0].vals[1])? == 1
        );
        let fraction = db.query_params("SELECT id=?1 FROM t WHERE id=5", &[OwnedVal::Real(5.5)])?;
        assert_eq!(integer_cell(&fraction.rows[0].vals[0])?, 0);
        let either = db.query_params(
            "SELECT k FROM t WHERE id=?1 OR k=?2",
            &[OwnedVal::Null, OwnedVal::Int(50)],
        )?;
        assert!(either.rows.len() == 1 && integer_cell(&either.rows[0].vals[0])? == 50);
        let null_is = db.query_params("SELECT k FROM t WHERE id IS ?1", &[OwnedVal::Null])?;
        assert_eq!(null_is.rows.len() as u64, 0);
        let text_is_key = db.query_params(
            "SELECT k FROM t WHERE id IS ?1",
            &[OwnedVal::Text(own_bytes(b"3"))],
        )?;
        assert!(text_is_key.rows.len() == 1 && integer_cell(&text_is_key.rows[0].vals[0])? == 30);
        let outer = db.query_params(
            "SELECT t.k, u.x FROM t LEFT JOIN u ON u.id=?1 WHERE t.id=3",
            &[OwnedVal::Null],
        )?;
        assert!(
            outer.rows.len() == 1
                && integer_cell(&outer.rows[0].vals[0])? == 30
                && null_cell(&outer.rows[0].vals[1])
        );
        let joined = db.query_params(
            "SELECT t.k, u.x FROM t LEFT JOIN u ON u.id=?1 WHERE t.id=3",
            &[OwnedVal::Text(own_bytes(b"5.0"))],
        )?;
        assert_eq!(integer_cell(&joined.rows[0].vals[1])?, 55);
        for &table in ["d", "w"].iter() {
            let sql = format!("SELECT v FROM {table} WHERE id=?1");
            assert_eq!(
                db.query_params(&sql, &[OwnedVal::Text(own_bytes(b"5"))])?
                    .rows
                    .len() as u64,
                1
            );
            assert_eq!(
                db.query_params(&sql, &[OwnedVal::Real(5.0)])?.rows.len() as u64,
                1
            );
            assert_eq!(
                db.query_params(&sql, &[OwnedVal::Real(5.5)])?.rows.len() as u64,
                0
            );
            assert_eq!(
                db.query_params(&sql, &[OwnedVal::Null])?.rows.len() as u64,
                0
            );
        }
        let shadow = db.query_params(
            "SELECT v FROM s WHERE rowid=?1",
            &[OwnedVal::Text(own_bytes(b"x"))],
        )?;
        assert!(shadow.rows.len() == 1 && text_is(&shadow.rows[0].vals[0], b"s"));
        let mut st = db.prepare("SELECT k FROM t WHERE id=?1 OR id=?2")?;
        let run = 'try_20: {
            match st.bind(1, &OwnedVal::Blob(own_bytes(b"3"))) {
                Ok(v) => v,
                Err(e) => break 'try_20 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(own_bytes(b"5"))) {
                Ok(v) => v,
                Err(e) => break 'try_20 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    }) == 50
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                }) == StepResult::Done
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

pub fn plan_access(st: &Statement) -> Option<PlanAccess> {
    if let PreparedBody::Single(fast) = &st.plan.body {
        return if matches!(fast.source, FastSource::Once) {
            Some(PlanAccess::Once)
        } else {
            Some(PlanAccess::RowidEq)
        };
    }
    if matches!(st.plan.body, PreparedBody::Point(_)) {
        return Some(PlanAccess::RowidEq);
    }
    if let PreparedBody::Select(plan) = &st.plan.body {
        return Some((&**plan).access);
    }
    None
}

#[test]
fn prepared_reads_bind_once_as_a_plan_only_where_the_frame_serves_every_operand() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v TEXT); CREATE INDEX tv ON t(v); INSERT INTO t VALUES(1,'x'),(2,'y')")?;
        for &sql in [
            "SELECT v FROM t WHERE k=?1",
            "SELECT v FROM t WHERE ?1=k AND v>'a'",
            "SELECT ?2, v FROM t WHERE rowid=?1",
        ]
        .iter()
        {
            let st = db.prepare(sql)?;
            let access = plan_access(&st);
            test_close_statement(st, db);
            assert!(access == Some(PlanAccess::RowidEq));
        }
        for &sql in ["SELECT ?1 AS v", "SELECT 1+2"].iter() {
            let st = db.prepare(sql)?;
            let access = plan_access(&st);
            test_close_statement(st, db);
            assert!(access == Some(PlanAccess::Once));
        }
        for &sql in [
            "SELECT k FROM t WHERE v>'a'",
            "SELECT v FROM t WHERE k>?1",
            "SELECT v FROM t WHERE k<=?1",
            "SELECT v FROM t WHERE k BETWEEN ?1 AND ?2",
        ]
        .iter()
        {
            let walk = db.prepare(sql)?;
            let walked = plan_access(&walk);
            test_close_statement(walk, db);
            assert!(walked == Some(PlanAccess::Walk));
        }
        for &sql in [
            "SELECT v FROM t WHERE k=?1 OR v=?2",
            "SELECT k=?1 FROM t",
            "SELECT v FROM t WHERE k!=?1",
            "SELECT v FROM t WHERE +k=?1",
            "SELECT v FROM t LIMIT ?1",
            "SELECT ?1 AS a FROM t WHERE a=1",
            "SELECT v FROM t INDEXED BY tv WHERE k=?1 AND v=?2",
            "SELECT count(*) FROM t WHERE k=?1",
            "SELECT v FROM t WHERE k=?1 ORDER BY v",
            "SELECT v FROM t WHERE k IN (SELECT ?1)",
        ]
        .iter()
        {
            let st = db.prepare(sql)?;
            let access = plan_access(&st);
            test_close_statement(st, db);
            assert!(matches!(access, None));
        }
        Ok(())
    }
}

#[test]
fn a_plan_reset_drops_bounds_and_position_keeps_bindings_and_survives_a_failed_execution()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v TEXT); INSERT INTO t VALUES(1,'x'),(2,'xyz'),(3,'x')")?;
        let mut st = db.prepare("SELECT k, ?2, 'fixed', ?2 FROM t WHERE k=?1")?;
        let run = 'try_21: {
            assert!(plan_access(&st) == Some(PlanAccess::RowidEq));
            match st.bind(1, &OwnedVal::Text(own_bytes(b"2"))) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            match st.bind(2, &OwnedVal::Blob(vec![0, 255])) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    }) == 2
            );
            assert!(
                blob_is(
                    match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    },
                    &[0, 255]
                ) && blob_is(
                    match st.column(3) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    },
                    &[0, 255]
                )
            );
            assert!(text_is(
                match st.column(2) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                },
                b"fixed"
            ));
            // Reset partway: the next execution sees new bindings, not the old bound.
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(matches!(db.session.frame[0].resume, ScanResume::End));
            match st.bind(1, &OwnedVal::Real(3.0)) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    }) == 3
            );
            assert!(blob_is(
                match st.column(1) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                },
                &[0, 255]
            ));
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            match st.bind(2, &OwnedVal::Real(f64::NAN)) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            match st.bind(1, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
                    && null_cell(match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    })
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            // Data changes between executions without a schema change.
            let _ = match db.exec("UPDATE t SET k=9 WHERE k=1") {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            match st.bind(1, &OwnedVal::Text(own_bytes(b"9.0"))) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    }) == 9
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            // A failed execution keeps the plan; reset reports it once.
            let _ = match db.exec("DROP TABLE t") {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::NotFound)));
            assert!(matches!(st.reset(db), Err(Error::NotFound)));
            let _ = match db
                .exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v); INSERT INTO t VALUES(9,'n')")
            {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(own_bytes(b"again"))) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    }) == 9
                    && text_is(
                        match st.column(3) {
                            Ok(v) => v,
                            Err(e) => break 'try_21 Err(e),
                        },
                        b"again"
                    )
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
fn two_plans_keep_independent_frames_and_see_ordinary_commits() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(k INTEGER PRIMARY KEY, v); INSERT INTO t VALUES(-1,10),(2,20),(3,30)",
        )?;
        let mut a = db.prepare("SELECT v FROM t WHERE ?1=k")?;
        let made = db.prepare("SELECT k FROM t WHERE k BETWEEN -5 AND 5 ORDER BY k DESC");
        let mut b = match made {
            Ok(next) => next,
            Err(err) => {
                test_close_statement(a, db);
                return Err(err.into());
            }
        };
        let run = 'try_22: {
            assert!(
                plan_access(&a) == Some(PlanAccess::RowidEq)
                    && plan_access(&b) == Some(PlanAccess::Walk)
            );
            match a.bind(1, &OwnedVal::Int(-1)) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(
                (match a.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&a, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 10
            );
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 3
            );
            assert_eq!(
                match test_integer(&a, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                },
                10
            );
            match a.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 2
            );
            match b.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            let _ = match db.exec("UPDATE t SET v=99 WHERE k=-1") {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(
                (match a.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&a, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 99
            );
            match a.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 3
            );
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 2
            );
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&b, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == -1
            );
            assert!(
                (match b.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Done
            );
            match a.bind(1, &OwnedVal::Text(vec![51])) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(
                (match a.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&a, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 30
            );
            match a.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            match a.bind(1, &OwnedVal::Blob(vec![51])) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(
                (match a.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        test_close_statement(b, db);
        test_close_statement(a, db);
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

pub fn same_rows(a: &RowSet, b: &RowSet) -> bool {
    if a.rows.len() != b.rows.len() || a.columns.len() != b.columns.len() {
        return false;
    }
    for i in 0..a.columns.len() as u64 {
        if a.columns[i as usize].name != b.columns[i as usize].name
            || !(a.columns[i as usize].affinity == b.columns[i as usize].affinity)
        {
            return false;
        }
    }
    for i in 0..a.rows.len() as u64 {
        if a.rows[i as usize].vals.len() != b.rows[i as usize].vals.len() {
            return false;
        }
        for k in 0..a.rows[i as usize].vals.len() as u64 {
            let same = match &a.rows[i as usize].vals[k as usize] {
                OwnedVal::Null => matches!(b.rows[i as usize].vals[k as usize], OwnedVal::Null),
                OwnedVal::Int(x) => {
                    matches!(&b.rows[i as usize].vals[k as usize], OwnedVal::Int(y) if *x == *y)
                }
                OwnedVal::Real(x) => {
                    matches!(&b.rows[i as usize].vals[k as usize], OwnedVal::Real(y) if (*x).to_bits() == (*y).to_bits())
                }
                OwnedVal::Text(x) => {
                    matches!(&b.rows[i as usize].vals[k as usize], OwnedVal::Text(y) if mu_bytes(x, y))
                }
                OwnedVal::Blob(x) => {
                    matches!(&b.rows[i as usize].vals[k as usize], OwnedVal::Blob(y) if mu_bytes(x, y))
                }
            };
            if !same {
                return false;
            }
        }
    }
    true
}

#[test]
fn a_cached_direct_read_answers_and_reports_exactly_what_its_first_general_execution_did()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(1600))?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &sql in [
            "SELECT k, ?2 AS b FROM t WHERE id=?1",
            "SELECT k, ?2 AS b FROM t WHERE ?1=id AND k>=600 AND id<1000",
        ]
        .iter()
        {
            for i in 0..18u64 {
                let args: [OwnedVal; 2] = [rowid_binding(i), OwnedVal::Text(own_bytes(b"bound"))];
                let _ = db.query_params("SELECT 1 FROM t WHERE id=?1", &[OwnedVal::Int(1)])?;
                let first = db.query_params(sql, &args)?;
                assert!(db.reads.len() == 1 && db.reads[0].sql == *sql);
                let again = db.query_params(sql, &args)?;
                assert!(same_rows(&first, &again));
                assert!(
                    first.outcome.rows == again.outcome.rows
                        && first.outcome.peak_rows == again.outcome.peak_rows
                );
                let plans = match first.outcome.plan {
                    Plan::RowidSeek(x) => {
                        matches!(again.outcome.plan, Plan::RowidSeek(y) if x == y)
                    }
                    Plan::RowidRange(x) => {
                        matches!(again.outcome.plan, Plan::RowidRange(y) if x.lo == y.lo && x.hi == y.hi)
                    }
                    _ => false,
                };
                assert!(plans);
            }
        }
        Ok(())
    }
}

#[test]
fn repeated_and_nested_rowid_keys_bind_as_one_bound_and_agree_on_the_sought_row() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(k INTEGER PRIMARY KEY, v); INSERT INTO t VALUES(1,10),(2,20),(3,30)",
        )?;
        let mut st = db.prepare("SELECT v FROM t WHERE v>5 AND (k=?1 AND ?2=rowid) AND v<99")?;
        let run = 'try_23: {
            assert!(plan_access(&st) == Some(PlanAccess::RowidEq));
            match st.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(own_bytes(b"2.0"))) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    }) == 20
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            match st.bind(1, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                }) == StepResult::Done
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
fn frameless_a_bound_scalar_lends_the_binding_only_while_the_row_is_active() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut st = db.prepare("SELECT ?3 AS payload LIMIT 1")?;
        let run = 'try_24: {
            match st.bind(3, &OwnedVal::Blob(vec![1, 0, 255])) {
                Ok(v) => v,
                Err(e) => break 'try_24 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                }) == StepResult::Row
                    && blob_is(
                        match st.column(0) {
                            Ok(v) => v,
                            Err(e) => break 'try_24 Err(e),
                        },
                        &[1, 0, 255]
                    )
            );
            assert_eq!(db.session.frame.len() as u64, 0);
            assert!(matches!(st.bind(3, &OwnedVal::Int(2)), Err(Error::Usage)));
            assert!(matches!(st.clear_bindings(), Err(Error::Usage)));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_24 Err(e),
            };
            assert!(matches!(test_integer(&st, 0), Err(Error::Usage)));
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                }) == StepResult::Row
                    && blob_is(
                        match st.column(0) {
                            Ok(v) => v,
                            Err(e) => break 'try_24 Err(e),
                        },
                        &[1, 0, 255]
                    )
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                }) == StepResult::Done
            );
            assert!(matches!(test_integer(&st, 0), Err(Error::Usage)));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_24 Err(e),
            };
            match st.bind(3, &OwnedVal::Real(f64::NAN)) {
                Ok(v) => v,
                Err(e) => break 'try_24 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                }) == StepResult::Row
                    && null_cell(match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_24 Err(e),
                    })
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

pub fn text_width(value: &OwnedVal) -> u64 {
    if let OwnedVal::Text(b) = value {
        return b.len() as u64;
    }
    0
}

#[test]
fn frameless_a_prepared_point_switches_between_local_rows_misses_and_overflow_on_rebind()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/db", &test_bytes(&FIXTURE_BASIC))?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut st = db.prepare("SELECT b FROM t WHERE ?2=rowid")?;
        let run = 'try_25: {
            match st.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(db.session.frame.len() as u64, 0);
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            };
            match st.bind(2, &OwnedVal::Real(7.5)) {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(own_bytes(b"7\0z"))) {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                text_width(match st.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }),
                2000
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(-3)) {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }) == StepResult::Row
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

pub fn st_has_fast_range(st: &Statement) -> bool {
    if let PreparedBody::Select(plan) = &st.plan.body {
        return (&**plan).range.count != 0;
    }
    false
}

#[test]
fn direct_point_prepare_matches_general_planner_across_shapes_casing_defaults_and_slot_spill()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE p(id INTEGER PRIMARY KEY, a INT, b INT, c INT); INSERT INTO p VALUES(1,10,20,30),(2,40,50,60); CREATE TABLE nr(x INT, y INT); INSERT INTO nr VALUES(7,8); CREATE TABLE dn(id INTEGER PRIMARY KEY, v INT DEFAULT NULL, w INT); INSERT INTO dn VALUES(1,9,11); CREATE TABLE dd(id INTEGER PRIMARY KEY, v INT DEFAULT 5); INSERT INTO dd VALUES(1,6); CREATE TABLE wr(id INT PRIMARY KEY, v INT) WITHOUT ROWID; INSERT INTO wr VALUES(1,99); CREATE TABLE wide(id INTEGER PRIMARY KEY, c1 INT, c2 INT, c3 INT, c4 INT, c5 INT, c6 INT, c7 INT, c8 INT); INSERT INTO wide VALUES(1,1,2,3,4,5,6,7,8); CREATE VIEW pv AS SELECT id, a FROM p;",
        )?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let cases: Vec<(String, u32, u32)> = vec![
            (
                "SELECT A FROM main.P WHERE ID = ?1; -- ok".to_string(),
                1,
                1,
            ),
            ("SELECT a FROM p WHERE ?2 = id".to_string(), 2, 1),
            ("SELECT id, a, b FROM p WHERE rowid = ?".to_string(), 1, 3),
            ("SELECT * FROM p WHERE oid = ?1;".to_string(), 1, 4),
            ("SELECT _rowid_ FROM nr WHERE rowid = ?1".to_string(), 1, 1),
            ("SELECT ?3 /* tail */".to_string(), 3, 1),
            ("SELECT v FROM dn WHERE id = ?1".to_string(), 1, 1),
            ("SELECT id, v FROM dn WHERE id = ?1".to_string(), 1, 2),
            ("SELECT v FROM dd WHERE id = ?1".to_string(), 1, 1),
            ("SELECT v FROM wr WHERE id = ?1".to_string(), 1, 1),
            ("SELECT * FROM wide WHERE id = ?1".to_string(), 1, 9),
            ("SELECT a FROM pv WHERE id = ?1".to_string(), 1, 1),
        ];
        for entry in (&cases).iter() {
            let (sql, arity, width) = entry;
            let st = db.prepare(sql)?;
            let ok = st.parameter_count() == *arity && st.column_count() == *width;
            checked_finish(st, db)?;
            assert!(ok);
        }
        // Uppercase SQL keeps declared column name; table without rowid alias uses "rowid".
        let s1 = db.prepare("SELECT A FROM P WHERE ID = ?1")?;
        let r1 = 'try_30: {
            Ok(bytes_to_str(match s1.column_name(0) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            })
            .unwrap_or_default())
        };
        checked_finish(s1, db)?;
        assert!(matches!(r1, Ok(text_31) if text_31 == "a"));
        let s2 = db.prepare("SELECT _rowid_ FROM nr WHERE rowid = ?1")?;
        let r2 = 'try_32: {
            Ok(bytes_to_str(match s2.column_name(0) {
                Ok(v) => v,
                Err(e) => break 'try_32 Err(e),
            })
            .unwrap_or_default())
        };
        checked_finish(s2, db)?;
        assert!(matches!(r2, Ok(text_33) if text_33 == "rowid"));
        for entry in [
            (
                "SELECT ?3 /* tail */".to_string(),
                "?3 /* tail */".to_string(),
            ),
            (
                "SELECT ?3 /* tail */  ; -- after".to_string(),
                "?3 /* tail */".to_string(),
            ),
            ("SELECT ?3 -- line\n".to_string(), "?3 -- line".to_string()),
            ("SELECT ?3   ".to_string(), "?3".to_string()),
        ]
        .iter()
        {
            let (sql, want) = entry;
            let s3 = db.prepare(sql)?;
            let single = matches!(s3.plan.body, PreparedBody::Single(_));
            let matched = 'try_34: {
                Ok(bytes_to_str(match s3.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_34 Err(e),
                })
                .unwrap_or_default()
                    == *want)
            };
            checked_finish(s3, db)?;
            assert!(single && matches!(matched, Ok(true)));
        }
        // Default-NULL single column stays on SelectPlan; 2-col uses FastPoint.
        let d1 = db.prepare("SELECT v FROM dn WHERE id = ?1")?;
        let d1_ok = matches!(d1.plan.body, PreparedBody::Select(_));
        checked_finish(d1, db)?;
        assert!(d1_ok);
        let d2 = db.prepare("SELECT id, v FROM dn WHERE id = ?1")?;
        let d2_ok = matches!(d2.plan.body, PreparedBody::Point(_));
        checked_finish(d2, db)?;
        assert!(d2_ok);
        // Reversed ?2 = id binds slot 1 and reads the right row.
        let mut rev = db.prepare("SELECT a FROM p WHERE ?2 = id")?;
        let rrun = 'try_35: {
            match rev.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_35 Err(e),
            };
            assert!(
                (match rev.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_35 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&rev, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_35 Err(e),
                    }) == 40
            );
            assert!(
                (match rev.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_35 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(rev, db)?;
        if let Err(e) = rrun {
            return Err(e.into());
        }
        // Malformed parameter slots and multi-statement strings still fail with Usage.
        for &bad in [
            "SELECT a FROM p WHERE id = ?0",
            "SELECT a FROM p WHERE id = ?32767",
            "SELECT a FROM p WHERE id = ?1; SELECT 1",
        ]
        .iter()
        {
            match db.prepare(bad) {
                Ok(st) => {
                    test_close_statement(st, db);
                    assert!(false);
                }
                Err(e) => {
                    assert!(matches!(e, Error::Usage));
                }
            }
        }
        for &bad in [
            "SELECT a FROM p WHERE id = ?1x",
            "SELECT a FROM p WHERE id = ?1 /* bad",
        ]
        .iter()
        {
            match db.prepare(bad) {
                Ok(st) => {
                    test_close_statement(st, db);
                    assert!(false);
                }
                Err(e) => {
                    assert!(matches!(e, Error::Sql(_)));
                }
            }
        }
        // InlineSlots spills cleanly past 4 parameter sites on the general read path.
        let mut many = db.prepare("SELECT ?1 + ? + ? + ? + ? + ?")?;
        let mrun = 'try_36: {
            assert_eq!(many.parameter_count(), 6);
            for i in 1u64..7 {
                match many.bind(i as u32, &OwnedVal::Int(i as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_36 Err(e),
                };
            }
            assert!(
                (match many.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_36 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&many, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_36 Err(e),
                    }) == 21
            );
            assert!(
                (match many.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_36 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(many, db)?;
        if let Err(e) = mrun {
            return Err(e.into());
        }
        // Watch reader still rejects a new WAL index on direct point prepare and resumed Pull steps.
        watch_as_readonly_dir(db)?;
        assert!(matches!(fs::write("/db-shm", &[]), Ok(_)));
        assert!(prepare_error(db, "SELECT a FROM p WHERE id = ?1") == Some(Error::Busy));
        assert!(matches!(fs::remove("/db-shm"), Ok(_)));
        let mut scan = db.prepare("SELECT id FROM p ORDER BY id")?;
        let srun = 'try_37: {
            assert!(
                (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&scan, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_37 Err(e),
                    }) == 1
            );
            assert!(matches!(fs::write("/db-shm", &[]), Ok(_)));
            assert!(matches!(scan.step(db), Err(Error::Busy)));
            assert!(matches!(fs::remove("/db-shm"), Ok(_)));
            assert!(matches!(scan.reset(db), Err(Error::Busy)));
            assert!(
                (match scan.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                }) == StepResult::Row
                    && (match scan.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_37 Err(e),
                    }) == StepResult::Row
                    && (match scan.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_37 Err(e),
                    }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(scan, db)?;
        if let Err(e) = srun {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn direct_point_prepare_rejects_unquoted_set_operators_as_column_table_or_key() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &ddl in ["CREATE TABLE kw(id INTEGER PRIMARY KEY, \"union\" INT, \"except\" INT, \"intersect\" INT); INSERT INTO kw VALUES(1, 10, 20, 30);", "CREATE TABLE \"union\"(id INTEGER PRIMARY KEY, a INT); INSERT INTO \"union\" VALUES(1, 40);", "CREATE TABLE \"except\"(id INTEGER PRIMARY KEY, a INT); INSERT INTO \"except\" VALUES(1, 50);", "CREATE TABLE \"intersect\"(id INTEGER PRIMARY KEY, a INT); INSERT INTO \"intersect\" VALUES(1, 60);", "CREATE TABLE uk(\"union\" INTEGER PRIMARY KEY, a INT); INSERT INTO uk VALUES(1, 70);", "CREATE TABLE ek(\"except\" INTEGER PRIMARY KEY, a INT); INSERT INTO ek VALUES(1, 80);", "CREATE TABLE ik(\"intersect\" INTEGER PRIMARY KEY, a INT); INSERT INTO ik VALUES(1, 90);"].iter() {
let _ = db.exec(ddl)?;
}
        for &bad in [
            "SELECT union FROM kw WHERE id = ?1",
            "SELECT UNION, id FROM kw WHERE id = ?1",
            "SELECT id, except FROM kw WHERE id = ?1",
            "SELECT intersect, id FROM kw WHERE id = ?1",
            "SELECT a FROM union WHERE id = ?1",
            "SELECT a FROM main.except WHERE id = ?1",
            "SELECT * FROM intersect WHERE id = ?1",
            "SELECT a FROM uk WHERE union = ?1",
            "SELECT a FROM uk WHERE ?1 = union",
            "SELECT a FROM ek WHERE except = ?1",
            "SELECT a FROM ik WHERE ?1 = INTERSECT",
        ]
        .iter()
        {
            match db.prepare(bad) {
                Ok(st) => {
                    test_close_statement(st, db);
                    assert!(false);
                }
                Err(e) => {
                    assert!(matches!(e, Error::Sql(_)));
                }
            }
        }
        for entry in [
            ("SELECT \"union\" FROM kw WHERE id = ?1".to_string(), 10i64),
            ("SELECT a FROM \"union\" WHERE id = ?1".to_string(), 40i64),
            ("SELECT a FROM uk WHERE \"union\" = ?1".to_string(), 70i64),
        ]
        .iter()
        {
            let (sql, want) = entry;
            let mut st = db.prepare(sql)?;
            let run = 'try_38: {
                match st.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_38 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_38 Err(e),
                        }) == *want
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_38 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        Ok(())
    }
}

pub fn fast_paths_val(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let mut st = db.prepare(sql)?;
    let res = 'try_39: {
        if st.column_count() != 1
            || !mu_bytes(
                match st.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                },
                b"bsqlite_fast_paths",
            )
        {
            break 'try_39 Err(Error::Corrupt);
        }
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_39 Err(e),
        }) != StepResult::Row
        {
            break 'try_39 Err(Error::Corrupt);
        }
        let v = match test_integer(&st, 0) {
            Ok(v) => v,
            Err(e) => break 'try_39 Err(e),
        };
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_39 Err(e),
        }) != StepResult::Done
        {
            break 'try_39 Err(Error::Corrupt);
        }
        Ok(v)
    };
    checked_finish(st, db)?;
    match res {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

pub fn run_single_int(db: &mut Database, sql: &str, params: &[OwnedVal]) -> Result<i64, Error> {
    let mut st = db.prepare(sql)?;
    let res = 'try_40: {
        for i in 0..params.len() as u64 {
            match st.bind((i + 1) as u32, &params[i as usize].clone()) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
        }
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_40 Err(e),
        }) != StepResult::Row
        {
            break 'try_40 Err(Error::Corrupt);
        }
        let v = match test_integer(&st, 0) {
            Ok(v) => v,
            Err(e) => break 'try_40 Err(e),
        };
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_40 Err(e),
        }) != StepResult::Done
        {
            break 'try_40 Err(Error::Corrupt);
        }
        Ok(v)
    };
    checked_finish(st, db)?;
    match res {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

pub fn run_int_rows(db: &mut Database, sql: &str) -> Result<Vec<i64>, Error> {
    let mut st = db.prepare(sql)?;
    let res = 'try_41: {
        let mut out: Vec<i64> = Vec::new();
        while (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_41 Err(e),
        }) == StepResult::Row
        {
            out.push(match test_integer(&st, 0) {
                Ok(v) => v,
                Err(e) => break 'try_41 Err(e),
            });
        }
        Ok(out)
    };
    checked_finish(st, db)?;
    match res {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

pub fn plan_tag(db: &mut Database, sql: &str) -> Result<u8, Error> {
    let st = db.prepare(sql)?;
    let tag: u8 = if matches!(st.plan.body, PreparedBody::Single(_)) {
        1
    } else if matches!(st.plan.body, PreparedBody::Point(_)) {
        2
    } else if let PreparedBody::Select(rp) = &st.plan.body {
        if (&**rp).range.count > 0 { 3 } else { 4 }
    } else if matches!(st.plan.fast, Some(_)) {
        5
    } else {
        6
    };
    checked_finish(st, db)?;
    Ok(tag)
}

pub fn run_done_params(db: &mut Database, sql: &str, params: &[OwnedVal]) -> Result<(), Error> {
    let mut st = db.prepare(sql)?;
    let res = 'try_42: {
        for i in 0..params.len() as u64 {
            match st.bind((i + 1) as u32, &params[i as usize].clone()) {
                Ok(v) => v,
                Err(e) => break 'try_42 Err(e),
            };
        }
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_42 Err(e),
        }) != StepResult::Done
        {
            break 'try_42 Err(Error::Corrupt);
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = res {
        return Err(e);
    };
    Ok(())
}

#[test]
fn pragma_bsqlite_fast_paths_toggles_pager_flag_plan_shapes_and_rebinds_prepared_statements()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, k INT, v INT); INSERT INTO t VALUES(1,10,100),(2,20,200),(3,10,300);")?;
        assert!(db.session.pager.fast_paths);
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths")?, 1);
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = 0")?, 0);
        assert!(!db.session.pager.fast_paths);
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths")?, 0);
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = on")?, 1);
        assert!(db.session.pager.fast_paths);
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = OFF")?, 0);
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = true")?, 1);
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = false")?, 0);
        assert_eq!(fast_paths_val(db, "PRAGMA main.bsqlite_fast_paths(1)")?, 1);
        assert!(matches!(
            prepare_error(db, "PRAGMA bsqlite_fast_paths = NULL"),
            Some(Error::Sql(..))
        ));
        // Fast plans attach when ON.
        assert_eq!(plan_tag(db, "SELECT v FROM t WHERE id = ?1")?, 1);
        assert_eq!(plan_tag(db, "SELECT id, v FROM t WHERE id = ?1")?, 2);
        assert_eq!(plan_tag(db, "SELECT id, v FROM t")?, 3);
        assert_eq!(plan_tag(db, "INSERT INTO t VALUES(?1, ?2, ?3)")?, 5);
        assert_eq!(plan_tag(db, "UPDATE t SET v = ?1 WHERE id = ?2")?, 5);
        assert_eq!(plan_tag(db, "DELETE FROM t WHERE id = ?1")?, 5);
        // Toggle OFF via exec while prepared statements stay live: stepping rebinds to canonical.
        let mut s1 = db.prepare("SELECT v FROM t WHERE id = ?1")?;
        let s1_was_single = matches!(s1.plan.body, PreparedBody::Single(_));
        let s1_run = 'try_43: {
            let _ = match db.exec("PRAGMA bsqlite_fast_paths = 0") {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            };
            match s1.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            };
            if (match s1.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            }) != StepResult::Row
                || (match test_integer(&s1, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_43 Err(e),
                }) != 200
            {
                break 'try_43 Err(Error::Corrupt);
            }
            if (match s1.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_43 Err(e),
            }) != StepResult::Done
            {
                break 'try_43 Err(Error::Corrupt);
            }
            Ok(matches!(s1.plan.body, PreparedBody::Select(_)))
        };
        checked_finish(s1, db)?;
        assert!(s1_was_single && matches!(s1_run, Ok(true)));
        assert!(!db.session.pager.fast_paths);
        // Also rebind a .Point statement after toggling OFF.
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = 1")?, 1);
        let mut p1 = db.prepare("SELECT id, v FROM t WHERE id = ?1")?;
        let p1_was_point = matches!(p1.plan.body, PreparedBody::Point(_));
        let p1_run = 'try_44: {
            let _ = match db.exec("PRAGMA bsqlite_fast_paths = 0") {
                Ok(v) => v,
                Err(e) => break 'try_44 Err(e),
            };
            match p1.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_44 Err(e),
            };
            if (match p1.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_44 Err(e),
            }) != StepResult::Row
                || (match test_integer(&p1, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_44 Err(e),
                }) != 3
                || (match test_integer(&p1, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_44 Err(e),
                }) != 300
            {
                break 'try_44 Err(Error::Corrupt);
            }
            if (match p1.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_44 Err(e),
            }) != StepResult::Done
            {
                break 'try_44 Err(Error::Corrupt);
            }
            Ok(matches!(p1.plan.body, PreparedBody::Select(_)))
        };
        checked_finish(p1, db)?;
        assert!(p1_was_point && matches!(p1_run, Ok(true)));
        // New prepares when OFF take canonical plans without Fast* shortcuts.
        assert_eq!(plan_tag(db, "SELECT v FROM t WHERE id = ?1")?, 4);
        assert_eq!(plan_tag(db, "SELECT id, v FROM t WHERE id = ?1")?, 4);
        assert_eq!(plan_tag(db, "SELECT id, v FROM t")?, 4);
        assert_eq!(plan_tag(db, "INSERT INTO t VALUES(?1, ?2, ?3)")?, 6);
        assert_eq!(plan_tag(db, "UPDATE t SET v = ?1 WHERE id = ?2")?, 6);
        assert_eq!(plan_tag(db, "DELETE FROM t WHERE id = ?1")?, 6);
        // count(*) skips Plan.CountStar when OFF and takes it when ON.
        let c0 = db.query("SELECT count(*) FROM t")?;
        assert!(!matches!(c0.outcome.plan, Plan::CountStar));
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = 1")?, 1);
        let c1 = db.query("SELECT count(*) FROM t")?;
        assert!(matches!(c1.outcome.plan, Plan::CountStar));
        // db.exec syncs pager.fast_paths immediately for db.query (no prepare/step in between).
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 0")?;
        assert!(!db.session.pager.fast_paths);
        let c2 = db.query("SELECT count(*) FROM t")?;
        assert!(!matches!(c2.outcome.plan, Plan::CountStar));
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 1")?;
        assert!(db.session.pager.fast_paths);
        let c3 = db.query("SELECT count(*) FROM t")?;
        assert!(matches!(c3.outcome.plan, Plan::CountStar));
        // Multi-statement db.exec updates pager.fast_paths mid-script.
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 0; UPDATE t SET v = v + 1 WHERE k = 10")?;
        assert!(!db.session.pager.fast_paths);
        assert_eq!(
            run_single_int(db, "SELECT v FROM t WHERE id = 1", &[])?,
            101
        );
        // Prepared INSERT ... SELECT over an index scan succeeds identically with fast_paths OFF.
        let _ =
            db.exec("CREATE INDEX idx_tk ON t(k); CREATE TABLE t2(id INTEGER PRIMARY KEY, v INT)")?;
        let _ = db.exec("INSERT INTO t2 SELECT id, v FROM t WHERE k = 10")?;
        assert_eq!(run_single_int(db, "SELECT count(*) FROM t2", &[])?, 2);
        assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = 1")?, 1);
        Ok(())
    }
}

#[test]
fn pragma_bsqlite_fast_paths_off_matches_on_across_select_agg_topk_and_dml() -> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/a", "")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/b", "")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        assert_eq!(fast_paths_val(a, "PRAGMA bsqlite_fast_paths = 1")?, 1);
        assert_eq!(fast_paths_val(b, "PRAGMA bsqlite_fast_paths = 0")?, 0);
        let ddl = "CREATE TABLE t(id INTEGER PRIMARY KEY, g INT, v INT)";
        assert!(
            statement_run(a, ddl)? == StepResult::Done
                && statement_run(b, ddl)? == StepResult::Done
        );
        assert!(
            statement_run(a, "BEGIN")? == StepResult::Done
                && statement_run(b, "BEGIN")? == StepResult::Done
        );
        for &row in [
            (1i64, 1i64, 50i64),
            (2, 2, 10),
            (3, 1, 30),
            (4, 2, 40),
            (5, 1, 20),
        ]
        .iter()
        {
            let (id, g, v) = row;
            let ins_sql = "INSERT INTO t VALUES(?1, ?2, ?3)";
            run_done_params(
                a,
                ins_sql,
                &[OwnedVal::Int(id), OwnedVal::Int(g), OwnedVal::Int(v)],
            )?;
            run_done_params(
                b,
                ins_sql,
                &[OwnedVal::Int(id), OwnedVal::Int(g), OwnedVal::Int(v)],
            )?;
        }
        assert!(statement_run(a, "UPDATE t SET v = v + 5 WHERE id = 2")? == StepResult::Done);
        assert!(statement_run(b, "UPDATE t SET v = v + 5 WHERE id = 2")? == StepResult::Done);
        assert!(statement_run(a, "UPDATE t SET v = v * 2 WHERE g = 1")? == StepResult::Done);
        assert!(statement_run(b, "UPDATE t SET v = v * 2 WHERE g = 1")? == StepResult::Done);
        assert!(statement_run(a, "DELETE FROM t WHERE id = 4")? == StepResult::Done);
        assert!(statement_run(b, "DELETE FROM t WHERE id = 4")? == StepResult::Done);
        assert!(
            statement_run(a, "COMMIT")? == StepResult::Done
                && statement_run(b, "COMMIT")? == StepResult::Done
        );
        assert!(
            a.changes() == b.changes()
                && a.total_changes() == b.total_changes()
                && a.last_insert_rowid() == b.last_insert_rowid()
        );
        assert_eq!(
            run_single_int(a, "SELECT ?1", &[OwnedVal::Int(77)])?,
            run_single_int(b, "SELECT ?1", &[OwnedVal::Int(77)])?
        );
        for &q in [
            "SELECT count(*) FROM t",
            "SELECT sum(v) FROM t",
            "SELECT min(v) FROM t",
            "SELECT max(v) FROM t",
            "SELECT sum(v) FROM t WHERE g = 1",
        ]
        .iter()
        {
            assert_eq!(run_single_int(a, q, &[])?, run_single_int(b, q, &[])?);
        }
        for &k in [1i64, 2, 3, 5].iter() {
            assert_eq!(
                run_single_int(a, "SELECT v FROM t WHERE id = ?1", &[OwnedVal::Int(k)])?,
                run_single_int(b, "SELECT v FROM t WHERE id = ?1", &[OwnedVal::Int(k)])?
            );
        }
        for &q in [
            "SELECT id FROM t ORDER BY v DESC, id ASC LIMIT 3",
            "SELECT sum(v) FROM t GROUP BY g ORDER BY g ASC",
            "SELECT v FROM t ORDER BY id ASC",
        ]
        .iter()
        {
            let va = run_int_rows(a, q)?;
            let vb = run_int_rows(b, q)?;
            assert_eq!(va.len() as u64, vb.len() as u64);
            for i in 0..va.len() as u64 {
                assert_eq!(va[i as usize], vb[i as usize]);
            }
        }
        Ok(())
    }
}

#[test]
fn pragma_trusted_schema_applies_at_prepare_ticks_on_step_config_and_validates_pragma_booleans()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/ts_prep.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(x INT);")?;
        // Default ON; prepare applies immediately without stepping, retained on finish.
        assert!(db.session.trusted_schema);
        let s1 = db.prepare("PRAGMA trusted_schema = OFF")?;
        assert!(!db.session.trusted_schema);
        checked_finish(s1, db)?;
        assert!(!db.session.trusted_schema);
        // Prepare ON then prepare OFF; stepping ON without prior expiration leaves OFF.
        let mut s_on = db.prepare("PRAGMA trusted_schema = ON")?;
        assert!(db.session.trusted_schema);
        let p_off = db.prepare("PRAGMA trusted_schema = OFF");
        match p_off {
            Err(e) => {
                test_close_statement(s_on, db);
                return Err(e.into());
            }
            Ok(mut s_off) => {
                assert!(!db.session.trusted_schema);
                let r_on = s_on.step(db);
                assert!(matches!(r_on, Ok(StepResult::Done)));
                assert!(!db.session.trusted_schema);
                let r_off = s_off.step(db);
                assert!(matches!(r_off, Ok(StepResult::Done)));
                assert!(!db.session.trusted_schema);
                test_close_statement(s_on, db);
                test_close_statement(s_off, db);
            }
        }
        // Prepare OFF then ON; stepping ON expires un-stepped OFF (OP_Expire), so stepping OFF flips back to OFF.
        let mut a_off = db.prepare("PRAGMA trusted_schema = OFF")?;
        assert!(!db.session.trusted_schema);
        let p_on = db.prepare("PRAGMA trusted_schema = ON");
        match p_on {
            Err(e) => {
                test_close_statement(a_off, db);
                return Err(e.into());
            }
            Ok(mut a_on) => {
                assert!(db.session.trusted_schema);
                let ra = a_on.step(db);
                assert!(matches!(ra, Ok(StepResult::Done)));
                assert!(db.session.trusted_schema);
                let rb = a_off.step(db);
                assert!(matches!(rb, Ok(StepResult::Done)));
                assert!(!db.session.trusted_schema);
                test_close_statement(a_off, db);
                test_close_statement(a_on, db);
            }
        }
        // Reset + intervening prepare ON + step OFF rebinds (matching SQLite 3.55.0).
        let mut r1 = db.prepare("PRAGMA trusted_schema = OFF")?;
        let rs1 = r1.step(db);
        let rr1 = r1.reset(db);
        let p_r2 = db.prepare("PRAGMA trusted_schema = ON");
        match p_r2 {
            Err(e) => {
                test_close_statement(r1, db);
                return Err(e.into());
            }
            Ok(r2) => {
                assert!(matches!(rs1, Ok(StepResult::Done)) && matches!(rr1, Ok(_)));
                assert!(db.session.trusted_schema);
                let rs2 = r1.step(db);
                assert!(matches!(rs2, Ok(StepResult::Done)));
                assert!(!db.session.trusted_schema);
                test_close_statement(r1, db);
                test_close_statement(r2, db);
            }
        }
        // Failed prepares never mutate trusted_schema.
        let _ = db.exec("PRAGMA trusted_schema = ON")?;
        assert!(matches!(
            prepare_error(db, "PRAGMA trusted_schema = 1_0"),
            Some(Error::Sql(..))
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA trusted_schema = 0x1_0"),
            Some(Error::Sql(..))
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA trusted_schema = SELECT"),
            Some(Error::Sql(..))
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA trusted_schema = WHERE"),
            Some(Error::Sql(..))
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA trusted_schema(SELECT)"),
            Some(Error::Sql(..))
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA trusted_schema = NULL"),
            Some(Error::Sql(..))
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA trusted_schema = OFF junk"),
            Some(Error::Sql(..))
        ));
        assert!(matches!(
            prepare_error(db, "EXPLAIN PRAGMA trusted_schema = OFF"),
            Some(Error::Unsupported)
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA foreign_keys = SELECT"),
            Some(Error::Sql(..))
        ));
        assert!(matches!(
            prepare_error(db, "PRAGMA foreign_keys = 1_0"),
            Some(Error::Sql(..))
        ));
        assert!(db.session.trusted_schema);
        // Bounded i32 prefix boolean parsing matching SQLite 3.55.0 sqlite3GetBoolean.
        let bool_cases: [(String, bool); 34] = [
            ("0".to_string(), false),
            ("1".to_string(), true),
            ("2".to_string(), true),
            ("-1".to_string(), false),
            ("+1".to_string(), true),
            ("0000000000000000000000002147483647".to_string(), true),
            ("0000000000000000000000002147483648".to_string(), false),
            ("2147483647".to_string(), true),
            ("2147483648".to_string(), false),
            ("4294967296".to_string(), false),
            ("999999999999".to_string(), false),
            ("+2147483647".to_string(), true),
            ("+2147483648".to_string(), false),
            ("0x7fffffff".to_string(), true),
            ("0x80000000".to_string(), false),
            ("+0x1".to_string(), true),
            ("-0x1".to_string(), false),
            ("'999999999999'".to_string(), false),
            ("'2147483647'".to_string(), true),
            ("'2147483648'".to_string(), false),
            ("'1abc'".to_string(), true),
            ("'0abc'".to_string(), false),
            ("'1_0'".to_string(), true),
            ("'0_1'".to_string(), false),
            ("'0x1xyz'".to_string(), true),
            ("'0x7fffffffg'".to_string(), true),
            ("'0x80000000g'".to_string(), false),
            ("'0x'".to_string(), false),
            ("'+1'".to_string(), false),
            ("'-1'".to_string(), false),
            ("' 1'".to_string(), false),
            ("'1 '".to_string(), true),
            ("''".to_string(), false),
            ("'SELECT'".to_string(), false),
        ];
        for pair in bool_cases.iter() {
            let _ = db.exec(&format!("PRAGMA trusted_schema = {}", pair.0))?;
            assert!(db.session.trusted_schema == pair.1);
        }
        // Quoted/bracketed reserved keywords and non-reserved SQLite keywords parse as false.
        for &kw in [
            "\"SELECT\"",
            "[SELECT]",
            "`SELECT`",
            "'NULL'",
            "ABORT",
            "END",
            "DEFAULT",
            "DELETE",
        ]
        .iter()
        {
            let _ = db.exec("PRAGMA trusted_schema = ON")?;
            let _ = db.exec(&format!("PRAGMA trusted_schema = {kw}"))?;
            assert!(!db.session.trusted_schema);
        }
        Ok(())
    }
}

pub fn test_swap_last_serial(family: &mut Option<StatementFamily>, next: u64) -> u64 {
    match family.take() {
        Some(mut f) => {
            let prev = f.last_serial;
            f.last_serial = next;
            *family = Some(f);
            prev
        }
        None => {
            *family = None;
            0
        }
    }
}

pub fn test_col_int(st: &Statement, want: i64) -> bool {
    let got = 'try_45: {
        Ok((match st.column(0) {
            Ok(v) => v,
            Err(e) => break 'try_45 Err(e),
        })
        .clone())
    };
    match got {
        Ok(OwnedVal::Int(x)) => x == want,
        _ => false,
    }
}

#[test]
fn pragma_trusted_schema_exec_expiration_getter_snapshot_and_prepare_publication_failure()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/ts_fixes.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Native exec ticks semantics unconditionally even when the flag is unchanged.
        let mut p = db.prepare("PRAGMA trusted_schema = OFF")?;
        let er = db.exec("PRAGMA trusted_schema = ON");
        let sr = p.step(db);
        test_close_statement(p, db);
        assert!(
            matches!(er, Ok(_)) && matches!(sr, Ok(StepResult::Done)) && !db.session.trusted_schema
        );
        // Same-value exec (ON -> ON) still ticks semantics and expires earlier unstepped OFF.
        let mut p2 = db.prepare("PRAGMA trusted_schema = OFF")?;
        let p3 = db.prepare("PRAGMA trusted_schema = ON");
        match p3 {
            Err(e) => {
                test_close_statement(p2, db);
                return Err(e.into());
            }
            Ok(s3) => {
                let er2 = db.exec("PRAGMA trusted_schema = ON");
                let sr2 = p2.step(db);
                test_close_statement(p2, db);
                test_close_statement(s3, db);
                assert!(
                    matches!(er2, Ok(_))
                        && matches!(sr2, Ok(StepResult::Done))
                        && !db.session.trusted_schema
                );
            }
        }
        // Multi-statement batch exec applies each statement and ticks semantics.
        let mut pm = db.prepare("PRAGMA trusted_schema = ON")?;
        let erm = db.exec("PRAGMA trusted_schema = OFF; PRAGMA TRUSTED_SCHEMA = ON; PRAGMA main.trusted_schema(OFF);");
        let srm = pm.step(db);
        test_close_statement(pm, db);
        assert!(
            matches!(erm, Ok(_))
                && matches!(srm, Ok(StepResult::Done))
                && db.session.trusted_schema
        );
        // Comment/string mentioning trusted_schema succeeds via exec during a paused SELECT;
        // setter returns Busy without mutating trusted_schema.
        let _ = db.exec("PRAGMA trusted_schema = ON")?;
        let mut sel = db.prepare("SELECT 1 UNION ALL SELECT 2")?;
        let srow = sel.step(db);
        let c1 = db.exec("/* trusted_schema */ PRAGMA foreign_keys");
        let c2 = db.exec("PRAGMA foreign_keys; SELECT 'trusted_schema'");
        let c3 = db.exec("PRAGMA trusted_schema = OFF");
        let still_on = db.session.trusted_schema;
        test_close_statement(sel, db);
        assert!(
            matches!(srow, Ok(StepResult::Row))
                && matches!(c1, Ok(_))
                && matches!(c2, Ok(_))
                && matches!(c3, Err(Error::Busy))
                && still_on
        );
        // Getter captures prepare-time snapshot with zero reprepares, self-expires on step,
        // and does not tick Session.semantics.
        let _ = db.exec("PRAGMA trusted_schema = ON")?;
        let mut q = db.prepare("PRAGMA trusted_schema")?;
        let po = db.prepare("PRAGMA trusted_schema = OFF");
        match po {
            Err(e) => {
                test_close_statement(q, db);
                return Err(e.into());
            }
            Ok(so) => {
                test_close_statement(so, db);
            }
        }
        assert!(!db.session.trusted_schema);
        let c0 = db.session.pager.observed.compiles;
        let sem0 = db.session.semantics;
        let q_r0 = q.reset(db);
        let q_s1 = q.step(db);
        let q_v1 = test_col_int(&q, 1);
        let c1_after = db.session.pager.observed.compiles;
        let sem1 = db.session.semantics;
        let q_s2 = q.step(db);
        let q_r1 = q.reset(db);
        let c2_after = db.session.pager.observed.compiles;
        let q_s3 = q.step(db);
        let q_v3 = test_col_int(&q, 0);
        let c3_after = db.session.pager.observed.compiles;
        test_close_statement(q, db);
        assert!(
            matches!(q_r0, Ok(_))
                && matches!(q_s1, Ok(StepResult::Row))
                && q_v1
                && c1_after == c0
                && sem1 == sem0
        );
        assert!(matches!(q_s2, Ok(StepResult::Done)) && matches!(q_r1, Ok(_)) && c2_after == c0);
        assert!(matches!(q_s3, Ok(StepResult::Row)) && q_v3 && c3_after == c0 + 1);
        // Statement-ID allocation failure does not commit PRAGMA trusted_schema.
        assert!(!db.session.trusted_schema);
        let saved_serial = test_swap_last_serial(&mut db.family, u64::MAX);
        assert!(saved_serial != 0);
        let fail_prep_ok = match db.prepare("PRAGMA trusted_schema = ON") {
            Err(Error::ResourceLimit) => true,
            Ok(st) => {
                test_close_statement(st, db);
                false
            }
            Err(_) => false,
        };
        let after_fail1 = db.session.trusted_schema;
        let mut tail = 0u64;
        let fail_next_ok =
            match prepare_owned_next(db, "PRAGMA trusted_schema = ON".to_string(), &mut tail) {
                Err(Error::ResourceLimit) => true,
                Ok(Some(st)) => {
                    test_close_statement(st, db);
                    false
                }
                Ok(None) => false,
                Err(_) => false,
            };
        let after_fail2 = db.session.trusted_schema;
        let _ = test_swap_last_serial(&mut db.family, saved_serial);
        assert!(fail_prep_ok && fail_next_ok && !after_fail1 && !after_fail2);
        Ok(())
    }
}

pub fn test_trusted_schema_expire_case(
    db: &mut Database,
    mid_sql: &str,
    want_expire: bool,
) -> Result<(), Error> {
    let _ = db.exec("PRAGMA trusted_schema = ON")?;
    let mut q = db.prepare("PRAGMA trusted_schema")?;
    let pr = db.prepare("PRAGMA trusted_schema = ON");
    let mut p = match pr {
        Err(e) => {
            test_close_statement(q, db);
            return Err(e);
        }
        Ok(st) => st,
    };
    let offr = db.prepare("PRAGMA trusted_schema = OFF");
    match offr {
        Err(e) => {
            test_close_statement(p, db);
            test_close_statement(q, db);
            return Err(e);
        }
        Ok(so) => {
            test_close_statement(so, db);
        }
    }
    let before_off = !db.session.trusted_schema;
    let mid = db.exec(mid_sql);
    let c0 = db.session.pager.observed.compiles;
    let q_step = q.step(db);
    let q_val = test_col_int(&q, if want_expire { 0 } else { 1 });
    let c1 = db.session.pager.observed.compiles;
    test_close_statement(q, db);
    let p_step = p.step(db);
    let c2 = db.session.pager.observed.compiles;
    let after_ts = db.session.trusted_schema;
    test_close_statement(p, db);
    assert!(before_off && matches!(mid, Ok(_)));
    assert!(matches!(q_step, Ok(StepResult::Row)) && q_val);
    assert_eq!(c1, if want_expire { c0 + 1 } else { c0 });
    assert!(
        matches!(p_step, Ok(StepResult::Done)) && c2 == (if want_expire { c1 + 1 } else { c1 })
    );
    assert!(after_ts == want_expire);
    Ok(())
}

#[test]
fn pragma_trusted_schema_ignores_layout_only_changes_and_expires_on_semantic_pragmas_and_vacuum()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/ts_expire.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Layout-only changes keep getter snapshots and avoid reapplying setters.
        test_trusted_schema_expire_case(db, "BEGIN; ROLLBACK", false)?;
        test_trusted_schema_expire_case(db, "CREATE TABLE t(x INTEGER)", false)?;
        // VACUUM and semantic pragma changes expire both getter and setter.
        test_trusted_schema_expire_case(db, "VACUUM MAIN", true)?;
        test_trusted_schema_expire_case(db, "PRAGMA foreign_keys = ON", true)?;
        test_trusted_schema_expire_case(db, "PRAGMA recursive_triggers = ON", true)?;
        test_trusted_schema_expire_case(db, "PRAGMA bsqlite_fast_paths = 0", true)?;
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 1")?;
        // refresh_session_state ticks semantics without ticking expire.
        let _ = db.exec("PRAGMA trusted_schema = ON")?;
        let mut q = db.prepare("PRAGMA trusted_schema")?;
        let pr = db.prepare("PRAGMA trusted_schema = ON");
        let mut p = match pr {
            Err(e) => {
                test_close_statement(q, db);
                return Err(e.into());
            }
            Ok(st) => st,
        };
        let offr = db.prepare("PRAGMA trusted_schema = OFF");
        match offr {
            Err(e) => {
                test_close_statement(p, db);
                test_close_statement(q, db);
                return Err(e.into());
            }
            Ok(so) => {
                test_close_statement(so, db);
            }
        }
        let sem_before = db.session.semantics;
        let exp_before = db.session.expire;
        let ref_res = {
            let access = db.session.pager.lease.access;
            refresh_session_state(&mut db.session, access, true)
        };
        let sem_after = db.session.semantics;
        let exp_after = db.session.expire;
        let c0 = db.session.pager.observed.compiles;
        let q_step = q.step(db);
        let q_val = test_col_int(&q, 1);
        let c1 = db.session.pager.observed.compiles;
        test_close_statement(q, db);
        let p_step = p.step(db);
        let c2 = db.session.pager.observed.compiles;
        let after_ts = db.session.trusted_schema;
        test_close_statement(p, db);
        assert!(matches!(ref_res, Ok(_)) && sem_after != sem_before && exp_after == exp_before);
        assert!(matches!(q_step, Ok(StepResult::Row)) && q_val && c1 == c0);
        assert!(matches!(p_step, Ok(StepResult::Done)) && c2 == c1 && !after_ts);
        // tick_semantics is atomic on Epoch overflow.
        let saved_sem = db.session.semantics;
        let saved_exp = db.session.expire;
        db.session.expire = Epoch { raw: u64::MAX };
        let ov1 = tick_semantics(&mut db.session);
        let sem_kept = db.session.semantics == saved_sem && db.session.expire.raw == u64::MAX;
        db.session.expire = saved_exp;
        db.session.semantics = Epoch { raw: u64::MAX };
        let ov2 = tick_semantics(&mut db.session);
        let exp_kept = db.session.expire == saved_exp && db.session.semantics.raw == u64::MAX;
        db.session.semantics = saved_sem;
        assert!(matches!(ov1, Err(Error::ResourceLimit)) && sem_kept);
        assert!(matches!(ov2, Err(Error::ResourceLimit)) && exp_kept);
        Ok(())
    }
}

#[test]
fn database_prepare_and_namedindex_propagate_per_connection_sipkey() -> TestResult {
    {
        let _fs = MemRoot::new();

        let key_a = SipKey::from_bytes(&[11; 16]);
        let key_b = SipKey::from_bytes(&[22; 16]);
        let probe: &[u8] = b"probe";
        let zero = default_hash_key().hash13(probe);
        let want_a = key_a.hash13(probe);
        let want_b = key_b.hash13(probe);
        assert!(want_a != zero && want_b != zero && want_a != want_b);
        let db_a = Database::open_memory_with_key(&[], Access::Exclusive, key_a)?;
        let mut db_a_scope = Scoped::new(db_a, Database::close);
        let db_a = &mut *db_a_scope;
        let db_b = Database::open_memory_with_key(&[], Access::Exclusive, key_b)?;
        let mut db_b_scope = Scoped::new(db_b, Database::close);
        let db_b = &mut *db_b_scope;
        let _ = db_a.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 10), (2, 20); CREATE VIEW tv AS SELECT id, v FROM t;")?;
        let _ = db_b.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        let sql24 = "SELECT :p0,:p1,:p2,:p3,:p4,:p5,:p6,:p7,:p8,:p9,:p10,:p11,:p12,:p13,:p14,:p15,:p16,:p17,:p18,:p19,:p20,:p21,:p22,:p23,:p0 FROM t";
        let st_select = db_a.prepare(sql24)?;
        let b_select = matches!(st_select.plan.body, PreparedBody::Select(_));
        let h_select = st_select.plan.hash_key.hash13(probe);
        test_close_statement(st_select, db_a);
        let st_point_a = db_a.prepare("SELECT v FROM t WHERE id = ?1")?;
        let b_point_a = matches!(st_point_a.plan.body, PreparedBody::Single(_));
        let h_point_a = st_point_a.plan.hash_key.hash13(probe);
        test_close_statement(st_point_a, db_a);
        let st_point2_a = db_a.prepare("SELECT id, v FROM t WHERE id = ?1")?;
        let b_point2_a = matches!(st_point2_a.plan.body, PreparedBody::Point(_));
        let h_point2_a = st_point2_a.plan.hash_key.hash13(probe);
        test_close_statement(st_point2_a, db_a);
        let st_insert_a = db_a.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let b_insert_a = matches!(st_insert_a.plan.body, PreparedBody::Data(_));
        let h_insert_a = st_insert_a.plan.hash_key.hash13(probe);
        test_close_statement(st_insert_a, db_a);
        let st_point_b = db_b.prepare("SELECT v FROM t WHERE id = ?1")?;
        let b_point_b = matches!(st_point_b.plan.body, PreparedBody::Single(_));
        let h_point_b = st_point_b.plan.hash_key.hash13(probe);
        test_close_statement(st_point_b, db_b);
        assert!(b_select && b_point_a && b_point2_a && b_insert_a && b_point_b);
        assert!(
            h_select == want_a
                && h_point_a == want_a
                && h_point2_a == want_a
                && h_insert_a == want_a
                && h_point_b == want_b
        );
        assert!(
            h_select != zero
                && h_point_a != zero
                && h_point2_a != zero
                && h_insert_a != zero
                && h_point_b != zero
        );
        let plan_a = number_slots_with_key(sql24.as_bytes(), key_a)?;
        let plan_b = number_slots_with_key(sql24.as_bytes(), key_b)?;
        assert!(plan_a.count == 24 && plan_b.count == 24);
        assert!(plan_a.uses.len() == 25 && plan_b.uses.len() == 25);
        for i in 0..plan_a.uses.len() as u64 {
            assert!(
                plan_a.uses[i as usize].at == plan_b.uses[i as usize].at
                    && plan_a.uses[i as usize].end == plan_b.uses[i as usize].end
                    && plan_a.uses[i as usize].slot.raw == plan_b.uses[i as usize].slot.raw
            );
        }
        assert_eq!(plan_a.uses[24].slot.raw, plan_a.uses[0].slot.raw);
        assert_eq!(plan_b.uses[24].slot.raw, plan_b.uses[0].slot.raw);
        let inline_a = inline_number_slots_with_key(sql24.as_bytes(), key_a)?;
        let inline_b = inline_number_slots_with_key(sql24.as_bytes(), key_b)?;
        let uses_a = inline_a.view();
        let uses_b = inline_b.view();
        assert!(inline_a.count == 24 && inline_b.count == 24);
        assert!(uses_a.len() == 25 && uses_b.len() == 25);
        for i in 0..uses_a.len() as u64 {
            assert!(
                uses_a[i as usize].at == uses_b[i as usize].at
                    && uses_a[i as usize].end == uses_b[i as usize].end
                    && uses_a[i as usize].slot.raw == uses_b[i as usize].slot.raw
            );
        }
        assert!(
            uses_a[24].slot.raw == uses_a[0].slot.raw && uses_b[24].slot.raw == uses_b[0].slot.raw
        );
        let mut sql40 = "SELECT ".to_string();
        for i in 0..40u64 {
            if i > 0 {
                sql40.push_str(",");
            }
            sql40.push_str(&format!(":q{i}"));
        }
        sql40.push_str(",:q0,:q39");
        let b40 = sql40.as_bytes();
        let p40_a = number_slots_with_key(b40, key_a)?;
        let p40_b = number_slots_with_key(b40, key_b)?;
        assert!(
            p40_a.count == 40
                && p40_b.count == 40
                && p40_a.uses.len() == 42
                && p40_a.uses[40].slot.raw == 0
                && p40_a.uses[41].slot.raw == 39
                && p40_b.uses[40].slot.raw == 0
                && p40_b.uses[41].slot.raw == 39
        );
        let uses40 = &p40_a.uses;
        let mut idx_a = named_index_with_key(key_a);
        let mut idx_b = named_index_with_key(key_b);
        for i in 0..40u64 {
            named_index_record(b40, uses40, i, &mut idx_a);
            named_index_record(b40, uses40, i, &mut idx_b);
        }
        assert!(
            idx_a.buckets.len() == 128
                && idx_b.buckets.len() == 128
                && idx_a.distinct == 40
                && idx_b.distinct == 40
        );
        assert!(idx_a.hash_key.hash13(probe) == want_a && idx_b.hash_key.hash13(probe) == want_b);
        for i in 0..40u64 {
            assert!(
                find_named_indexed(
                    b40,
                    uses40,
                    &idx_a.buckets,
                    &b40[uses40[i as usize].at as usize..uses40[i as usize].end as usize],
                    key_a
                ) == Some(i as u32 + 1)
            );
            assert!(
                find_named_indexed(
                    b40,
                    uses40,
                    &idx_b.buckets,
                    &b40[uses40[i as usize].at as usize..uses40[i as usize].end as usize],
                    key_b
                ) == Some(i as u32 + 1)
            );
        }
        let mut diffs: u64 = 0;
        for s in 0..128u64 {
            if idx_a.buckets[s as usize] != idx_b.buckets[s as usize] {
                diffs += 1;
            }
        }
        assert!(diffs > 0);
        let rules = rule_state_with_key(key_a);
        assert_eq!(rules.log.hash_key.hash13(probe), want_a);
        assert_eq!(rules.cache.hash_key.hash13(probe), want_a);
        let join_sql =
            "SELECT a.id FROM tv a JOIN t b ON a.id = b.id WHERE a.id IN (SELECT id FROM t)";
        let mut st_join = db_a.prepare(join_sql)?;
        let mut join_rows: u64 = 0;
        let join_run = 'try_46: {
            while (match st_join.step(db_a) {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            }) == StepResult::Row
            {
                join_rows += 1;
            }
            Ok(())
        };
        test_close_statement(st_join, db_a);
        if let Err(e) = join_run {
            return Err(e.into());
        }
        assert_eq!(join_rows, 2);
        assert_eq!(db_a.query(join_sql)?.rows.len() as u64, 2);
        let _ = db_a.exec("PRAGMA foreign_keys = ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(pid INT REFERENCES p(id)); DROP TABLE c; DROP TABLE p;")?;
        Ok(())
    }
}
