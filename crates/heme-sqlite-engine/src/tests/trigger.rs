use super::*;

#[test]
fn trigger_boundaries_and_schema_names_survive_reload_vacuum_and_drop() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(a INT,b INT); CREATE TABLE log(s TEXT);
            CREATE TRIGGER tr AFTER INSERT ON t BEGIN SELECT 1; END;
            CREATE TRIGGER log BEFORE INSERT ON t WHEN NEW.b>0 BEGIN /* ; END */
                INSERT INTO log VALUES('B;'||NEW.b); END;
            CREATE TRIGGER t AFTER INSERT ON t BEGIN UPDATE t SET b=b+10 WHERE rowid=NEW.rowid;
                INSERT INTO log VALUES('A'||CASE WHEN NEW.b>0 THEN NEW.b ELSE 0 END); END;
            CREATE TRIGGER other AFTER DELETE ON log BEGIN SELECT 2; END;
            INSERT INTO t VALUES(1,2); VACUUM main",
        )?;
        assert_eq!(
            &*write_test_script(
                "INSERT INTO t VALUES(2,4) RETURNING b; SELECT * FROM t ORDER BY a;
            SELECT s FROM log ORDER BY rowid"
            )?,
            "4\n1\t12\n2\t14\nB;2\nA2\nB;4\nA4\n"
        );
        assert_eq!(
            &*write_test_script(
                "DROP TRIGGER tr; DROP TABLE t;
            SELECT name,tbl_name FROM sqlite_schema WHERE type='trigger'"
            )?,
            "other\tlog\n"
        );
        assert!(matches!(
            write_test_script("DROP TRIGGER t"),
            Err(Error::NotFound)
        ));
        Ok(())
    }
}

#[test]
fn trigger_grammar_refuses_unsafe_bodies_and_delays_column_binding_to_matching_events() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let _ = write_test_script("CREATE TABLE t(i INTEGER PRIMARY KEY,x); CREATE TABLE a(x)")?;
        for &sql in ["CREATE TRIGGER z AFTER INSERT ON t BEGIN INSERT INTO a VALUES(1);", "CREATE TRIGGER z AFTER INSERT ON t BEGIN INSERT INTO a VALUES(1); COMMIT; END", "CREATE TRIGGER z AFTER INSERT ON t BEGIN SELECT ?; END", "CREATE TRIGGER z AFTER INSERT ON t BEGIN SELECT CASE WHEN (SELECT ?) THEN RAISE(IGNORE) END; END", "CREATE TRIGGER z AFTER INSERT ON t BEGIN INSERT INTO main.a VALUES(1); END", "CREATE TRIGGER z AFTER INSERT ON t BEGIN INSERT INTO a VALUES(1) RETURNING x; END", "CREATE TRIGGER z AFTER INSERT ON t BEGIN INSERT INTO a DEFAULT VALUES; END", "CREATE TRIGGER z BEFORE INSERT ON t BEGIN WITH x AS (SELECT 1) INSERT INTO a SELECT * FROM x; END", "CREATE TRIGGER z INSTEAD OF INSERT ON t BEGIN SELECT 2; END"].iter() {
assert!(matches!(write_test_script(sql), Err(_)));
}
        for &body in [
            "SELECT CASE WHEN 1 THEN RAISE(IGNORE) END FROM a",
            "SELECT RAISE(IGNORE) FROM (SELECT x FROM a)",
            "SELECT RAISE(IGNORE) FROM a WHERE x IN (SELECT x FROM t)",
        ]
        .iter()
        {
            assert!(matches!(
                write_test_script(&Str::from(format!(
                    "CREATE TRIGGER z AFTER INSERT ON t BEGIN {body}; END"
                ))),
                Err(Error::Unsupported)
            ));
        }
        assert_eq!(
            &*write_test_script(
                "SELECT count(*) FROM a; SELECT count(*) FROM sqlite_schema WHERE type='trigger'"
            )?,
            "0\n0\n"
        );
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TRIGGER z AFTER UPDATE OF missing,x ON t WHEN 0 BEGIN SELECT NEW.absent; END;
            INSERT INTO t VALUES(1,1); UPDATE t SET i=i",
        )?;
        assert!(matches!(
            statement_run(db, "UPDATE t SET x=1 WHERE 0"),
            Err(Error::NotFound)
        ));
        let _ =
            db.exec("DROP TRIGGER z; CREATE TRIGGER z AFTER INSERT ON t BEGIN SELECT OLD.i; END")?;
        assert!(matches!(
            statement_run(db, "INSERT INTO t VALUES(2,1)"),
            Err(Error::NotFound)
        ));
        Ok(())
    }
}

#[test]
fn trigger_old_new_are_detached_typed_registers_and_update_of_compares_assigned_spellings()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let sql = "CREATE TABLE t(id INTEGER PRIMARY KEY,x TEXT COLLATE NOCASE,y INT,z REAL); CREATE TABLE a(b);
            CREATE TRIGGER b BEFORE INSERT ON t BEGIN
                INSERT INTO a VALUES(NEW.id),(NEW.rowid),(NEW.x='A'),(NEW.y='1'),(typeof(NEW.z)); END;
            CREATE TRIGGER u AFTER UPDATE OF rowid,absent ON t BEGIN INSERT INTO a VALUES(999); END;
            CREATE TRIGGER v AFTER UPDATE OF id ON t BEGIN
                INSERT INTO a SELECT OLD.id+NEW.id FROM t WHERE id=NEW.rowid; END;
            INSERT INTO t(x,y,z) VALUES('a',1,1); UPDATE t SET id=id; UPDATE t SET x='b'; SELECT b FROM a ORDER BY rowid";
        assert_eq!(&*write_test_script(sql)?, "-1\n-1\n1\n0\nreal\n2\n");
        Ok(())
    }
}

#[test]
fn prepared_upsert_runs_insert_before_arbitration_then_the_correct_update_or_insert_programs()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(i INTEGER PRIMARY KEY,v INT UNIQUE); CREATE TABLE a(s INT); INSERT INTO t VALUES(1,7)")?;
        let mut st = db.prepare(
            "INSERT INTO t VALUES(?1,?2) ON CONFLICT(i) DO UPDATE SET v=excluded.v RETURNING v",
        )?;
        let run = 'try_1: {
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let _ = match db.exec(
                "CREATE TRIGGER b BEFORE INSERT ON t BEGIN INSERT INTO a VALUES(NEW.v); END;
                CREATE TRIGGER u AFTER UPDATE OF v ON t BEGIN INSERT INTO a VALUES(OLD.v); END;
                CREATE TRIGGER i AFTER INSERT ON t BEGIN UPDATE t SET v=v+10 WHERE i=NEW.i; END",
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 2
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT sum(s) FROM a") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                9
            );
            match st.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 4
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
            assert_eq!(
                match connection_int(db, "SELECT v FROM t WHERE i=3") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                14
            );
            assert_eq!(
                match connection_int(db, "SELECT sum(s) FROM a") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                17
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
fn conditional_raise_evaluates_only_the_selected_case_arm_after_where() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(i INTEGER PRIMARY KEY,g INT,v INT);
            CREATE TABLE a(i INT);
            CREATE TRIGGER cut AFTER INSERT ON t BEGIN
                SELECT CASE WHEN NEW.g THEN RAISE(IGNORE) ELSE abs(NEW.v) END WHERE NEW.i<>0;
                INSERT INTO a VALUES(NEW.i);
            END;
            INSERT INTO t VALUES(0,NULL,-9223372036854775808),(1,1,-9223372036854775808),(2,0,2)",
        )?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 3);
        assert_eq!(connection_int(db, "SELECT count(*) FROM a")?, 2);
        assert_eq!(connection_int(db, "SELECT sum(i) FROM a")?, 2);
        let failed = db.exec("INSERT INTO t VALUES(3,0,3),(4,NULL,-9223372036854775808)");
        assert!(matches!(failed, Err(Error::IntegerOverflow)));
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 3);
        assert_eq!(connection_int(db, "SELECT count(*) FROM a")?, 2);
        Ok(())
    }
}

#[test]
fn raise_checks_correlated_subqueries_for_each_row_after_reopening_the_database() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE seats(id INTEGER PRIMARY KEY, room INTEGER);
            CREATE TRIGGER capacity BEFORE INSERT ON seats BEGIN
                SELECT CASE WHEN (SELECT count(*) FROM seats WHERE room = NEW.room) >= 2
                    THEN RAISE(ABORT, 'room is full') END;
            END",
        )?;
        let db = Database::open_rw("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("INSERT INTO seats(room) VALUES(1),(2)")?;
        assert!(matches!(
            db.exec("INSERT INTO seats(room) VALUES(1),(1)"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM seats")?, 2);
        let _ = db.exec("INSERT INTO seats(room) VALUES(2),(1)")?;
        assert!(matches!(
            db.exec("INSERT INTO seats(room) VALUES(2)"),
            Err(Error::Constraint)
        ));
        Ok(())
    }
}

#[test]
fn open_rw_enforces_a_case_raise_trigger_stored_by_sqlite() -> TestResult {
    if !b8_has_stock() {
        return Ok(());
    }
    let tmp = TempDir::with_prefix("trigger-raise")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let path = Str::from(format!("{}/seats.db", tmp.path()));
    let _ = b8_stock(
        &path,
        "CREATE TABLE seats(room); INSERT INTO seats VALUES(1),(2);
            CREATE TABLE locked(room); INSERT INTO locked VALUES(1);
            CREATE TRIGGER protect BEFORE DELETE ON seats BEGIN
                SELECT CASE WHEN OLD.room IN (SELECT room FROM locked)
                    THEN RAISE(ABORT, 'locked') END;
            END",
    )?;
    let db = Database::open_rw(&path)?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec("DELETE FROM seats WHERE room=2")?;
    assert!(matches!(
        db.exec("DELETE FROM seats WHERE room=1"),
        Err(Error::Constraint)
    ));
    let _ = db.exec("DELETE FROM locked; DELETE FROM seats")?;
    assert_eq!(connection_int(db, "SELECT count(*) FROM seats")?, 0);
    Ok(())
}

#[test]
fn raise_from_uses_only_the_first_matching_row_and_respects_trigger_registers() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE seats(room);
            CREATE TRIGGER taken BEFORE INSERT ON seats BEGIN
                SELECT RAISE(ABORT, 'room is taken') FROM seats WHERE room = NEW.room;
            END",
        )?;
        let db = Database::open_rw("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("INSERT INTO seats VALUES(1),(2)")?;
        assert!(matches!(
            db.exec("INSERT INTO seats VALUES(2)"),
            Err(Error::Constraint)
        ));
        let _ = db.exec(
            "CREATE TRIGGER keep BEFORE DELETE ON seats BEGIN
            SELECT RAISE(IGNORE) FROM seats AS s WHERE s.room = OLD.room + 1;
            END; DELETE FROM seats WHERE room=1",
        )?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM seats")?, 2);
        let _ = db.exec("DELETE FROM seats WHERE room=2")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM seats")?, 1);
        // The second message would overflow if the read ran past the first match.
        let _ = db.exec(
            "CREATE TABLE hits(x); INSERT INTO hits VALUES(1),(-9223372036854775808);
            CREATE TRIGGER stop BEFORE UPDATE ON seats BEGIN
                SELECT RAISE(ABORT, abs(h.x)) FROM hits AS h;
            END",
        )?;
        assert!(matches!(
            db.exec("UPDATE seats SET room=3"),
            Err(Error::Constraint)
        ));
        Ok(())
    }
}

#[test]
fn raise_from_resolves_explicit_local_columns_before_trigger_columns_and_implicit_rowids_last()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_rw("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(x,y);
            CREATE TABLE u(x); INSERT INTO u VALUES(3);
            CREATE TRIGGER stop BEFORE INSERT ON t BEGIN
                SELECT RAISE(ABORT, 'blocked') FROM u AS new
                    WHERE new.rowid=7 AND new.x=3 AND new.y=8;
            END; INSERT INTO t(rowid,x,y) VALUES(6,5,8)",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t(rowid,x,y) VALUES(7,5,8)"),
            Err(Error::Constraint)
        ));
        let _ = db.exec(
            "CREATE TABLE v(rowid); INSERT INTO v VALUES(9);
            CREATE TRIGGER keep BEFORE DELETE ON t BEGIN
                SELECT RAISE(IGNORE) FROM v AS old WHERE old.rowid=9 AND old.oid=6;
            END; DELETE FROM t",
        )?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 1);
        let _ = db.exec(
            "CREATE TABLE tw(k PRIMARY KEY) WITHOUT ROWID;
            CREATE TRIGGER ambiguous BEFORE INSERT ON tw BEGIN
                SELECT RAISE(IGNORE) FROM u AS new WHERE new.rowid=1;
            END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO tw VALUES(1)"),
            Err(Error::Ambiguous)
        ));
        Ok(())
    }
}

#[test]
fn raise_from_treats_old_on_insert_and_new_on_delete_as_local_aliases() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_rw("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(x); CREATE TABLE u(x); INSERT INTO u VALUES(3);
            CREATE TRIGGER skip BEFORE INSERT ON t BEGIN
                SELECT RAISE(IGNORE) FROM u AS old WHERE old.x=NEW.x;
            END;
            CREATE TRIGGER keep BEFORE DELETE ON t BEGIN
                SELECT RAISE(IGNORE) FROM u AS new, u AS old WHERE new.rowid=1 AND old.rowid=2;
            END;
            INSERT INTO t VALUES(1),(2),(3)",
        )?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 2);
        let _ = db.exec("DELETE FROM t")?;
        assert_eq!(connection_int(db, "SELECT x FROM t")?, 2);
        Ok(())
    }
}

#[test]
fn raise_skips_the_upper_between_subquery_when_the_lower_bound_is_false_or_null() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_rw("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(x);
            CREATE TRIGGER check_x BEFORE INSERT ON t BEGIN
                SELECT CASE WHEN NEW.x BETWEEN 1 AND (SELECT abs(-9223372036854775808))
                    THEN RAISE(IGNORE) END;
            END; INSERT INTO t VALUES(0),(NULL)",
        )?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 2);
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(1)"),
            Err(Error::IntegerOverflow)
        ));
        Ok(())
    }
}

#[test]
fn raise_reports_a_nested_case_subquery_overflow_only_when_its_arm_is_selected() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_rw("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(x);
            CREATE TRIGGER check_x BEFORE INSERT ON t BEGIN
                SELECT CASE WHEN CASE WHEN NEW.x=1 THEN 0 ELSE (SELECT abs(-9223372036854775808)) END
                    THEN RAISE(IGNORE) END;
            END; INSERT INTO t VALUES(1)")?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(2)"),
            Err(Error::IntegerOverflow)
        ));
        assert_eq!(connection_int(db, "SELECT x FROM t")?, 1);
        Ok(())
    }
}

#[test]
fn trigger_delete_preserves_the_error_from_a_failing_between_bound() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_rw("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(a); CREATE TABLE u(x); INSERT INTO u VALUES(2);
            CREATE TRIGGER tr AFTER INSERT ON t BEGIN
                DELETE FROM u WHERE x BETWEEN 1 AND (SELECT abs(-9223372036854775808));
            END",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(1)"),
            Err(Error::IntegerOverflow)
        ));
        Ok(())
    }
}

#[test]
fn raise_checks_where_before_case_and_evaluates_only_the_selected_subquery() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_rw("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(x);
            CREATE TRIGGER check_x BEFORE INSERT ON t BEGIN
                SELECT CASE WHEN (SELECT abs(NEW.x)) = 1 THEN RAISE(IGNORE)
                    ELSE (SELECT abs(-9223372036854775808)) END
                    WHERE EXISTS (SELECT 1 WHERE NEW.x > 0);
            END; INSERT INTO t VALUES(-9223372036854775808),(1)",
        )?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 1);
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(2)"),
            Err(Error::IntegerOverflow)
        ));
        Ok(())
    }
}

#[test]
fn raise_distinguishes_statement_prefix_row_and_root_boundaries() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(i INTEGER PRIMARY KEY); CREATE TABLE a(j INT)")?;
        let mut st = db.prepare("INSERT INTO t VALUES(1),(2),(3) RETURNING i")?;
        let run = 'try_2: {
            for &action in [
                "ABORT,'bad' || NEW.i",
                "FAIL,'bad'",
                "IGNORE",
                "ROLLBACK,'bad'",
            ]
            .iter()
            {
                let _ = match db.exec(&Str::from(format!("CREATE TRIGGER cut BEFORE INSERT ON t WHEN NEW.i=2 BEGIN
                    INSERT INTO a VALUES(NEW.i); SELECT RAISE({action}); END; BEGIN; INSERT INTO t VALUES(9); SAVEPOINT inner1"))) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
                if action == "IGNORE" {
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) == StepResult::Row
                            && (match test_integer(&st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            }) == 1
                    );
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) == StepResult::Row
                            && (match test_integer(&st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            }) == 3
                    );
                    match st.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                } else {
                    assert!(matches!(st.step(db), Err(Error::Constraint)));
                    assert!(matches!(st.reset(db), Err(Error::Constraint)));
                    match st.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                }
                if action == "ROLLBACK,'bad'" {
                    assert!(matches!(
                        statement_run(db, "COMMIT"),
                        Err(Error::Transaction)
                    ));
                    assert_eq!(
                        match connection_int(db, "SELECT count(*) FROM t") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        },
                        0
                    );
                } else {
                    let _ = match db.exec("COMMIT") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    let total: i64 = if action == "IGNORE" {
                        13
                    } else if action == "FAIL,'bad'" {
                        10
                    } else {
                        9
                    };
                    assert_eq!(
                        match connection_int(db, "SELECT sum(i) FROM t") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        },
                        total
                    );
                }
                let count: i64 = if action == "IGNORE" || action == "FAIL,'bad'" {
                    1
                } else {
                    0
                };
                assert_eq!(
                    match connection_int(db, "SELECT count(*) FROM a") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    count
                );
                let _ = match db.exec("DROP TRIGGER cut; DELETE FROM t; DELETE FROM a") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
            }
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
fn failed_or_ignored_cascade_work_cannot_publish_an_untracked_orphan() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA foreign_keys=ON; CREATE TABLE p(i INTEGER PRIMARY KEY);
            CREATE TABLE c(id INTEGER PRIMARY KEY,k INT REFERENCES p ON DELETE CASCADE);
            INSERT INTO p VALUES(1); INSERT INTO c VALUES(2,1),(3,1); CREATE TABLE a(n INT);
            CREATE TRIGGER pb BEFORE DELETE ON p BEGIN INSERT INTO a VALUES(10); END;
            CREATE TRIGGER ca AFTER DELETE ON c BEGIN INSERT INTO a VALUES(OLD.id); END;
            CREATE TRIGGER pa AFTER DELETE ON p BEGIN INSERT INTO a VALUES(20); END; BEGIN",
        )?;
        for &action in ["ABORT,'x'", "FAIL,'x'", "IGNORE"].iter() {
            let _ = db.exec(&Str::from(format!("CREATE TRIGGER cb BEFORE DELETE ON c WHEN OLD.id=3 BEGIN SELECT RAISE({action}); END")))?;
            assert!(matches!(
                statement_run(db, "DELETE FROM p RETURNING i"),
                Err(Error::Constraint)
            ));
            assert_eq!(connection_int(db, "SELECT count(*) FROM c")?, 2);
            assert_eq!(connection_int(db, "SELECT count(*) FROM a")?, 0);
            assert!(statement_run(db, "PRAGMA foreign_key_check")? == StepResult::Done);
            let _ = db.exec("DROP TRIGGER cb")?;
        }
        let _ = db.exec("DELETE FROM p; COMMIT")?;
        assert_eq!(connection_int(db, "SELECT sum(n*rowid) FROM a")?, 103);
        Ok(())
    }
}

#[test]
fn explicit_trigger_stack_unwinds_at_depth_and_rechecks_schema_and_recursion_stamps() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(i INTEGER PRIMARY KEY,v INT); INSERT INTO t VALUES(1,0);
            CREATE TRIGGER z AFTER UPDATE ON t BEGIN UPDATE t SET v=v+1; END; BEGIN",
        )?;
        let mut st = db.prepare("UPDATE t SET v=1")?;
        let run = 'try_3: {
            let _ = match db.exec("PRAGMA recursive_triggers=ON") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::Sql(_))));
            assert!(matches!(st.reset(db), Err(Error::Sql(_))));
            assert_eq!(
                match connection_int(db, "SELECT v FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                0
            );
            let _ = match db.exec("PRAGMA recursive_triggers=OFF; SAVEPOINT s; DROP TRIGGER z") {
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
            assert_eq!(
                match connection_int(db, "SELECT v FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                1
            );
            let _ = match db.exec("ROLLBACK TO s; RELEASE s") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT v FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                2
            );
            let _ = match db.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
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
fn physical_trigger_admission_requires_root_zero_matching_header_and_a_real_owner() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(i INT)")?;
        for &bad in [
            "root",
            "null",
            "owner",
            "name",
            "body",
            "missing",
            "duplicate",
        ]
        .iter()
        {
            let base: Vec<OwnedVal> = vec![
                ss_text("table"),
                ss_text("t"),
                ss_text("t"),
                OwnedVal::Int(2),
                ss_text("CREATE TABLE t(i INT)"),
            ];
            let mut row: Vec<OwnedVal> = vec![
                ss_text("trigger"),
                ss_text("x"),
                ss_text("t"),
                OwnedVal::Int(0),
                ss_text("CREATE TRIGGER x AFTER INSERT ON t BEGIN SELECT 1; END"),
            ];
            if bad == "root" {
                row[3] = OwnedVal::Int(2);
            }
            if bad == "null" {
                row[3] = OwnedVal::Null;
            }
            if bad == "owner" {
                row[2] = ss_text("z");
            }
            if bad == "name" {
                row[1] = ss_text("other");
            }
            if bad == "body" {
                row[4] = ss_text("CREATE TRIGGER x AFTER INSERT ON t BEGIN SELECT 1;");
            }
            if bad == "missing" {
                row[2] = ss_text("z");
                row[4] = ss_text("CREATE TRIGGER x AFTER INSERT ON z BEGIN SELECT 1; END");
            }
            let mut rows: Vec<Vec<OwnedVal>> = vec![base, row];
            let mut ids: Vec<i64> = vec![1, 3];
            if bad == "duplicate" {
                rows.push(vec![
                    ss_text("trigger"),
                    ss_text("x"),
                    ss_text("t"),
                    OwnedVal::Int(0),
                    ss_text("CREATE TRIGGER x AFTER INSERT ON t BEGIN SELECT 1; END"),
                ]);
                ids.push(4);
            }
            assert!(matches!(
                physical_catalog(&db.session.pager, &rows, &ids),
                Err(Error::Corrupt)
            ));
        }
        Ok(())
    }
}

pub fn trig_seq_text(db: &mut Database, sql: &str) -> Result<Str, Error> {
    let res = db.query(sql)?;
    let mut out = Bytes::new();
    for r in res.rows.iter() {
        for c in 0..r.vals.len() as u64 {
            if c > 0 {
                out.push(b'|');
            }
            match &r.vals[c as usize] {
                OwnedVal::Null => out.extend_from_slice(b"NULL"),
                OwnedVal::Int(n) => push_i64_text(&mut out, *n),
                OwnedVal::Real(_) => out.extend_from_slice(b"R"),
                OwnedVal::Text(b) => out.extend_from_slice(b),
                OwnedVal::Blob(_) => out.extend_from_slice(b"B"),
            }
        }
        out.push(b'\n');
    }
    Ok(bytes_to_str(&out).unwrap_or_default().to_text())
}

pub fn trig_integrity_ok(path: &str) -> Result<Str, Error> {
    let out = Str::from(format!("{path}.ic-out"));
    let fd = fs::open(&out, OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.raw;
    if let Err(e) = 'try_4: {
        let _ = match execute_script(path, "PRAGMA integrity_check", false, raw) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(())
    } {
        close_quiet(Fd { raw });
        return Err(e);
    }
    close_quiet(Fd { raw });
    let bytes = fs::read(&out).map_err(|_| Error::Io)?;
    Ok(bytes_to_str(&bytes).unwrap_or_default().to_text())
}

#[test]
fn autoincrement_tx_cache_tracks_serial_width_growth_explicit_ids_rollback_and_savepoint()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db-seq-1", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT CHECK(v >= 0), u TEXT UNIQUE);
            CREATE TABLE a(id INTEGER PRIMARY KEY AUTOINCREMENT, x INT);
            CREATE TABLE b(id INTEGER PRIMARY KEY AUTOINCREMENT, x INT);")?;
            // Cross 1->2 (serial 9->1) and 127->128 (serial 1->2) inside one tx.
            let _ = db.exec("BEGIN")?;
            let mut st = db.prepare("INSERT INTO t(v, u) VALUES(?1, ?2)")?;
            let fill = 'try_5: {
                for i in 1u64..151 {
                    match st.bind(1, &OwnedVal::Int(i as i64)) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    match st.bind(2, &ss_text(&Str::from(format!("k{i}")))) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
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
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = fill {
                return Err(e.into());
            }
            assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 150);
            assert_eq!(connection_int(db, "SELECT max(id) FROM t")?, 150);
            assert_eq!(
                &*trig_seq_text(
                    db,
                    "SELECT typeof(seq), seq FROM sqlite_sequence WHERE name='t'"
                )?,
                "integer|150\n"
            );
            // Explicit higher id then NULL -> 501; explicit lower id leaves seq at 501.
            let _ = db.exec("INSERT INTO t(id, v, u) VALUES(500, 1, 'hi'); INSERT INTO t(id, v, u) VALUES(NULL, 2, 'next'); INSERT INTO t(id, v, u) VALUES(200, 3, 'lo')")?;
            assert_eq!(connection_int(db, "SELECT id FROM t WHERE u='next'")?, 501);
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='t'")?,
                501
            );
            // Failed CHECK and UNIQUE statements must invalidate/rollback sqlite_sequence cache.
            assert!(matches!(
                db.exec("INSERT INTO t(v, u) VALUES(-1, 'badchk')"),
                Err(Error::Constraint)
            ));
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='t'")?,
                501
            );
            assert!(matches!(
                db.exec("INSERT INTO t(v, u) VALUES(4, 'k1')"),
                Err(Error::Constraint)
            ));
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='t'")?,
                501
            );
            let _ = db.exec("INSERT INTO t(v, u) VALUES(5, 'ok1')")?;
            assert_eq!(connection_int(db, "SELECT id FROM t WHERE u='ok1'")?, 502);
            // Savepoint rollback across a serial-width boundary (1..200).
            let _ = db.exec("SAVEPOINT sp1")?;
            for i in 1u64..140 {
                let _ = db.exec(&Str::from(format!("INSERT INTO a(x) VALUES({i})")))?;
            }
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='a'")?,
                139
            );
            let _ = db.exec("ROLLBACK TO sp1; RELEASE sp1")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM sqlite_sequence WHERE name='a'")?,
                0
            );
            let _ = db.exec("INSERT INTO a(x) VALUES(7); INSERT INTO a(x) VALUES(8)")?;
            assert_eq!(
                &*trig_seq_text(db, "SELECT id FROM a ORDER BY id")?,
                "1\n2\n"
            );
            // Interleave multiple AUTOINCREMENT tables while one changes serial width.
            for i in 1u64..140 {
                let _ = db.exec(&Str::from(format!(
                    "INSERT INTO a(x) VALUES({i}); INSERT INTO b(x) VALUES({i})"
                )))?;
            }
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='a'")?,
                141
            );
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='b'")?,
                139
            );
            let _ = db.exec("COMMIT")?;
            // Full transaction ROLLBACK restores sqlite_sequence and clears cache.
            let _ = db.exec(
                "BEGIN; INSERT INTO b(x) VALUES(999); INSERT INTO b(x) VALUES(1000); ROLLBACK",
            )?;
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='b'")?,
                139
            );
            let _ = db.exec("INSERT INTO b(x) VALUES(1001)")?;
            assert_eq!(connection_int(db, "SELECT max(id) FROM b")?, 140);
        }
        assert_eq!(&*trig_integrity_ok("/db-seq-1")?, "ok\n");
        Ok(())
    }
}

#[test]
fn autoincrement_tx_cache_invalidates_on_direct_sqlite_sequence_dml_triggers_nocase_drop_and_i64_max()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db-seq-2", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "CREATE TABLE items(id INTEGER PRIMARY KEY, v INT);
            CREATE TABLE audit(id INTEGER PRIMARY KEY AUTOINCREMENT, cid INT, ov INT, nv INT);
            CREATE TABLE bump(k INT);
            CREATE TABLE log2(id INTEGER PRIMARY KEY AUTOINCREMENT, k INT);
            CREATE TRIGGER tr_upd AFTER UPDATE ON items BEGIN
                INSERT INTO audit(cid, ov, nv) VALUES(NEW.id, OLD.v, NEW.v);
            END;
            CREATE TRIGGER tr_bump BEFORE INSERT ON bump BEGIN
                UPDATE sqlite_sequence SET seq = 900 WHERE name = 'log2';
            END;",
            )?;
            // Seed 140 items and update inside one tx (audit crosses serial 1 -> 2).
            let _ = db.exec("BEGIN")?;
            for i in 1u64..141 {
                let _ = db.exec(&Str::from(format!("INSERT INTO items VALUES({i}, {i})")))?;
            }
            let _ = db.exec("UPDATE items SET v = v + 10")?;
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='audit'")?,
                140
            );
            assert_eq!(connection_int(db, "SELECT count(*) FROM audit")?, 140);
            // Direct UPDATE and DELETE on sqlite_sequence mid-tx.
            let _ = db.exec("UPDATE sqlite_sequence SET seq = 900 WHERE name = 'audit'")?;
            let _ = db.exec("UPDATE items SET v = v + 1 WHERE id = 1")?;
            assert_eq!(connection_int(db, "SELECT max(id) FROM audit")?, 901);
            let _ =
                db.exec("DELETE FROM audit; DELETE FROM sqlite_sequence WHERE name = 'audit'")?;
            let _ = db.exec("UPDATE items SET v = v + 1 WHERE id = 1")?;
            assert_eq!(connection_int(db, "SELECT max(id) FROM audit")?, 1);
            // Trigger mutating sqlite_sequence mid-tx invalidates cache.
            let _ = db.exec("INSERT INTO log2(k) VALUES(1); INSERT INTO log2(k) VALUES(2); INSERT INTO log2(k) VALUES(3)")?;
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='log2'")?,
                3
            );
            let _ = db.exec("INSERT INTO bump VALUES(1); INSERT INTO log2(k) VALUES(4)")?;
            assert_eq!(connection_int(db, "SELECT max(id) FROM log2")?, 901);
            // NOCASE mismatch and non-integer seq in sqlite_sequence stay canonical.
            let _ = db.exec(
                "UPDATE sqlite_sequence SET name = 'LOG2', seq = '950' WHERE name = 'log2'",
            )?;
            let _ = db.exec("INSERT INTO log2(k) VALUES(5)")?;
            assert_eq!(
                &*trig_seq_text(
                    db,
                    "SELECT name, typeof(seq), seq FROM sqlite_sequence WHERE name = 'log2'"
                )?,
                "log2|integer|951\n"
            );
            // Non-text name in sqlite_sequence alone bails out cleanly to seq_scan (complete = false).
            let _ = db.exec("INSERT INTO sqlite_sequence(name, seq) VALUES(123, 50)")?;
            let _ = db.exec("INSERT INTO log2(k) VALUES(6)")?;
            assert_eq!(connection_int(db, "SELECT max(id) FROM log2")?, 952);
            assert!(!db.session.pager.edits.seq.complete);
            // Explicit lower id avoids change_cell write, leaving the uncacheable marker intact.
            let _ = db.exec("INSERT INTO log2(id, k) VALUES(10, 60)")?;
            assert!(db.session.pager.edits.seq.root != 0 && !db.session.pager.edits.seq.complete);
            let _ = db.exec("DELETE FROM sqlite_sequence WHERE typeof(name) != 'text'")?;
            // Cache resumes cleanly once the non-text row is removed.
            let _ = db.exec("INSERT INTO log2(k) VALUES(7)")?;
            assert_eq!(connection_int(db, "SELECT max(id) FROM log2")?, 953);
            assert!(db.session.pager.edits.seq.root != 0 && db.session.pager.edits.seq.complete);
            // Duplicate-name row alone bails out cleanly to seq_scan (complete = false), matching first row.
            let _ = db.exec("INSERT INTO sqlite_sequence(name, seq) VALUES('log2', 1000)")?;
            let _ = db.exec("INSERT INTO log2(k) VALUES(8)")?;
            assert_eq!(connection_int(db, "SELECT max(id) FROM log2")?, 954);
            assert!(!db.session.pager.edits.seq.complete);
            let _ = db.exec("INSERT INTO log2(id, k) VALUES(11, 80)")?;
            assert!(db.session.pager.edits.seq.root != 0 && !db.session.pager.edits.seq.complete);
            let _ = db.exec("DELETE FROM sqlite_sequence WHERE name = 'log2' AND seq = 1000")?;
            // DROP TABLE with an existing cached sqlite_sequence row removes it and clears the cache.
            let _ = db.exec("INSERT INTO log2(k) VALUES(9)")?;
            assert_eq!(connection_int(db, "SELECT max(id) FROM log2")?, 955);
            assert!(db.session.pager.edits.seq.complete);
            let _ = db.exec("DROP TABLE log2")?;
            assert_eq!(db.session.pager.edits.seq.root, 0);
            assert_eq!(
                connection_int(
                    db,
                    "SELECT count(*) FROM sqlite_sequence WHERE name = 'log2'"
                )?,
                0
            );
            let _ = db.exec("CREATE TABLE log2(id INTEGER PRIMARY KEY AUTOINCREMENT, k INT); INSERT INTO log2(k) VALUES(1)")?;
            assert_eq!(connection_int(db, "SELECT max(id) FROM log2")?, 1);
            // i64::MAX must fail with SQLITE_FULL (Error.Full), never wrap.
            let _ = db.exec("CREATE TABLE top(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT); INSERT INTO top(id, v) VALUES(9223372036854775807, 1)")?;
            assert!(matches!(
                db.exec("INSERT INTO top(v) VALUES(2)"),
                Err(Error::Full)
            ));
            assert_eq!(
                connection_int(db, "SELECT seq FROM sqlite_sequence WHERE name='top'")?,
                9223372036854775807
            );
            // TEMP tables remain unsupported in bsqlite.
            assert!(matches!(
                db.exec("CREATE TEMP TABLE tmp_ai(id INTEGER PRIMARY KEY AUTOINCREMENT)"),
                Err(Error::Unsupported)
            ));
            let _ = db.exec("COMMIT")?;
        }
        assert_eq!(&*trig_integrity_ok("/db-seq-2")?, "ok\n");
        // ALTER TABLE RENAME mid-tx invalidates seq cache (tested without triggers).
        {
            let rdb = Database::open_writer("/db-seq-rename", "")?;
            let mut rdb_scope = Scoped::new(rdb, Database::close);
            let rdb = &mut *rdb_scope;
            let _ = rdb.exec("CREATE TABLE r1(id INTEGER PRIMARY KEY AUTOINCREMENT, k INT); BEGIN; INSERT INTO r1(k) VALUES(1),(2),(3);")?;
            assert_eq!(
                connection_int(rdb, "SELECT seq FROM sqlite_sequence WHERE name='r1'")?,
                3
            );
            let _ =
                rdb.exec("ALTER TABLE r1 RENAME TO r2; INSERT INTO r2(k) VALUES(4); COMMIT;")?;
            assert_eq!(connection_int(rdb, "SELECT max(id) FROM r2")?, 4);
            assert_eq!(
                connection_int(rdb, "SELECT seq FROM sqlite_sequence WHERE name='r2'")?,
                4
            );
        }
        assert_eq!(&*trig_integrity_ok("/db-seq-rename")?, "ok\n");
        Ok(())
    }
}

#[test]
fn trigger_direct_single_row_insert_preserves_semantics_nesting_recursion_raise_and_counters()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db-trig-fast", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA foreign_keys = ON;
            CREATE TABLE parent(id INTEGER PRIMARY KEY);
            INSERT INTO parent VALUES(1), (2);
            CREATE TABLE src(id INTEGER PRIMARY KEY, v INT, note TEXT);
            CREATE TABLE log(
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                tag TEXT,
                rid INT,
                ov INT,
                nv INT,
                dflt TEXT DEFAULT 'def',
                gen INT GENERATED ALWAYS AS (coalesce(ov, 0) + coalesce(nv, 0)) STORED,
                vgen INT GENERATED ALWAYS AS (coalesce(nv, 0) * 2) VIRTUAL
            );
            CREATE TABLE counters(c INT, lr INT);
            CREATE TABLE t1(x INT);
            CREATE TABLE t2(x INT);
            CREATE TABLE t3(x INT);
            CREATE TABLE uniq_log(k INT UNIQUE);
            CREATE TABLE fk_log(pid INT REFERENCES parent(id), v INT NOT NULL CHECK(v > 0));
            CREATE TRIGGER tr_ins AFTER INSERT ON src BEGIN
                INSERT INTO log(tag, rid, ov, nv) VALUES('I', NEW.rowid, NULL, NEW.v);
                INSERT INTO counters(c, lr) VALUES(changes(), last_insert_rowid());
            END;
            CREATE TRIGGER tr_upd AFTER UPDATE ON src WHEN NEW.v != 99 BEGIN
                INSERT INTO log(tag, rid, ov, nv) VALUES('U', OLD.rowid, OLD.v, NEW.v);
            END;
            CREATE TRIGGER tr_skip BEFORE UPDATE ON src WHEN NEW.v = 77 BEGIN
                SELECT RAISE(IGNORE);
            END;
            CREATE TRIGGER tr_del AFTER DELETE ON src BEGIN
                INSERT INTO log(tag, rid, ov, nv) VALUES('D', OLD.rowid, OLD.v, NULL);
            END;
            CREATE TRIGGER tr_expr AFTER INSERT ON src BEGIN
                INSERT INTO log(tag, rid, ov, nv) VALUES('E:' || coalesce(NEW.note, ''), NEW.id, NEW.v, NEW.v + 5);
            END;
            CREATE TRIGGER n1 AFTER INSERT ON t1 BEGIN INSERT INTO t2(x) VALUES(NEW.x + 1); END;
            CREATE TRIGGER n2 AFTER INSERT ON t2 BEGIN INSERT INTO t3(x) VALUES(NEW.x * 10); END;")?;
            // Outer last_insert_rowid and changes must ignore trigger inserts, while inner counters sees them.
            let _ = db.exec("INSERT INTO src(id, v, note) VALUES(10, 3, 'hi')")?;
            assert_eq!(
                &*trig_seq_text(db, "SELECT changes(), last_insert_rowid()")?,
                "1|10\n"
            );
            assert_eq!(connection_int(db, "SELECT count(*) FROM log")?, 2);
            assert_eq!(&*trig_seq_text(db, "SELECT c, lr FROM counters")?, "1|2\n");
            assert_eq!(
                &*trig_seq_text(
                    db,
                    "SELECT tag, rid, ov, nv, dflt, gen, vgen FROM log WHERE tag='I'"
                )?,
                "I|10|NULL|3|def|3|6\n"
            );
            assert_eq!(
                &*trig_seq_text(
                    db,
                    "SELECT tag, rid, ov, nv, dflt, gen, vgen FROM log WHERE tag='E:hi'"
                )?,
                "E:hi|10|3|8|def|11|16\n"
            );
            // WHEN false skips tr_upd; BEFORE RAISE(IGNORE) skips update and AFTER trigger.
            let _ = db.exec("UPDATE src SET v = 99 WHERE id = 10")?;
            assert_eq!(
                connection_int(db, "SELECT count(*) FROM log WHERE tag='U'")?,
                0
            );
            let _ = db.exec("UPDATE src SET v = 77 WHERE id = 10")?;
            assert_eq!(connection_int(db, "SELECT v FROM src WHERE id = 10")?, 99);
            let _ = db.exec("UPDATE src SET v = 4 WHERE id = 10")?;
            assert_eq!(
                &*trig_seq_text(db, "SELECT tag, rid, ov, nv FROM log WHERE tag='U'")?,
                "U|10|99|4\n"
            );
            let _ = db.exec("DELETE FROM src WHERE id = 10")?;
            assert_eq!(
                &*trig_seq_text(db, "SELECT tag, rid, ov, nv FROM log WHERE tag='D'")?,
                "D|10|4|NULL\n"
            );
            // Nested 2-level trigger (t1 -> t2 -> t3).
            let _ = db.exec("INSERT INTO t1 VALUES(4), (5)")?;
            assert_eq!(
                &*trig_seq_text(db, "SELECT x FROM t3 ORDER BY x")?,
                "50\n60\n"
            );
            // Conflict clauses and multi-row VALUES fallback inside triggers.
            let _ = db.exec(
                "CREATE TABLE ev(k INT);
            CREATE TABLE multi(a INT);
            INSERT INTO uniq_log VALUES(1);
            CREATE TRIGGER tr_ign AFTER INSERT ON ev BEGIN
                INSERT OR IGNORE INTO uniq_log VALUES(NEW.k);
                INSERT INTO multi VALUES(NEW.k), (NEW.k + 100);
            END;
            INSERT INTO ev VALUES(1), (2);",
            )?;
            assert_eq!(
                &*trig_seq_text(db, "SELECT k FROM uniq_log ORDER BY k")?,
                "1\n2\n"
            );
            assert_eq!(
                &*trig_seq_text(db, "SELECT a FROM multi ORDER BY a")?,
                "1\n2\n101\n102\n"
            );
            // OR REPLACE, OR FAIL, and INSERT ... SELECT inside triggers.
            let _ = db.exec(
                "CREATE TABLE rep_log(k INT UNIQUE, v INT);
            CREATE TABLE ev_rep(k INT, v INT);
            CREATE TRIGGER tr_rep AFTER INSERT ON ev_rep BEGIN
                INSERT OR REPLACE INTO rep_log VALUES(NEW.k, NEW.v);
            END;
            INSERT INTO ev_rep VALUES(1, 10), (1, 20), (2, 30);
            CREATE TABLE ev_fail(k INT);
            CREATE TABLE fail_log(k INT UNIQUE);
            INSERT INTO fail_log VALUES(1);
            CREATE TRIGGER tr_fail AFTER INSERT ON ev_fail BEGIN
                INSERT OR FAIL INTO fail_log VALUES(NEW.k);
            END;
            CREATE TABLE sel_log(v INT);
            CREATE TABLE ev_sel(v INT);
            CREATE TRIGGER tr_sel AFTER INSERT ON ev_sel BEGIN
                INSERT INTO sel_log SELECT NEW.v + 7;
            END;
            INSERT INTO ev_sel VALUES(3);",
            )?;
            assert_eq!(
                &*trig_seq_text(db, "SELECT k, v FROM rep_log ORDER BY k")?,
                "1|20\n2|30\n"
            );
            assert!(matches!(
                db.exec("INSERT INTO ev_fail VALUES(1)"),
                Err(Error::Constraint)
            ));
            assert_eq!(&*trig_seq_text(db, "SELECT v FROM sel_log")?, "10\n");
            // Target table CHECK / NOT NULL / FK errors from direct trigger insert.
            let _ = db.exec("CREATE TABLE bad_ev(pid INT, v INT);
            CREATE TRIGGER tr_fk AFTER INSERT ON bad_ev BEGIN INSERT INTO fk_log VALUES(NEW.pid, NEW.v); END;")?;
            assert!(matches!(
                db.exec("INSERT INTO bad_ev VALUES(99, 1)"),
                Err(Error::Constraint)
            ));
            assert!(matches!(
                db.exec("INSERT INTO bad_ev VALUES(1, NULL)"),
                Err(Error::Constraint)
            ));
            assert!(matches!(
                db.exec("INSERT INTO bad_ev VALUES(1, 0)"),
                Err(Error::Constraint)
            ));
            let _ = db.exec("INSERT INTO bad_ev VALUES(2, 5)")?;
            assert_eq!(connection_int(db, "SELECT count(*) FROM fk_log")?, 1);
            // RAISE(ABORT) and RAISE(ROLLBACK).
            let _ = db.exec("CREATE TABLE r(k INT);
            CREATE TRIGGER tr_ab AFTER INSERT ON r WHEN NEW.k = 1 BEGIN SELECT RAISE(ABORT, 'ab'); END;
            CREATE TRIGGER tr_rb AFTER INSERT ON r WHEN NEW.k = 2 BEGIN SELECT RAISE(ROLLBACK, 'rb'); END;
            BEGIN; INSERT INTO r VALUES(0);")?;
            assert!(matches!(
                db.exec("INSERT INTO r VALUES(1)"),
                Err(Error::Constraint)
            ));
            assert_eq!(connection_int(db, "SELECT count(*) FROM r")?, 1);
            assert!(matches!(
                db.exec("INSERT INTO r VALUES(2)"),
                Err(Error::Constraint)
            ));
            assert!(!in_transaction(&db.session.pager));
            assert_eq!(connection_int(db, "SELECT count(*) FROM r")?, 0);
            // Bounded recursive trigger + overflow check.
            let _ = db.exec("PRAGMA recursive_triggers = ON;
            CREATE TABLE rec(n INT);
            CREATE TRIGGER tr_rec AFTER INSERT ON rec WHEN NEW.n < 5 BEGIN INSERT INTO rec VALUES(NEW.n + 1); END;
            INSERT INTO rec VALUES(1);")?;
            assert_eq!(
                &*trig_seq_text(db, "SELECT n FROM rec ORDER BY n")?,
                "1\n2\n3\n4\n5\n"
            );
            let _ = db.exec("CREATE TABLE inf(n INT);
            CREATE TRIGGER tr_inf AFTER INSERT ON inf BEGIN INSERT INTO inf VALUES(NEW.n + 1); END;")?;
            assert!(matches!(
                db.exec("INSERT INTO inf VALUES(1)"),
                Err(Error::Sql(_))
            ));
            assert_eq!(connection_int(db, "SELECT count(*) FROM inf")?, 0);
        }
        assert_eq!(&*trig_integrity_ok("/db-trig-fast")?, "ok\n");
        Ok(())
    }
}

#[test]
fn trigger_and_autoincrement_fast_paths_match_fast_paths_disabled() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut out_fast = Str::new();
        let mut out_slow = Str::new();
        for run in 0u64..2 {
            let db = Database::open_writer(&Str::from(format!("/db-parity-{run}")), "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            if run == 1 {
                db.session.pager.fast_paths = false;
            }
            let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY);
                CREATE TABLE c(id INTEGER PRIMARY KEY, pid INT REFERENCES p(id), v INT);
                CREATE TABLE l(id INTEGER PRIMARY KEY AUTOINCREMENT, cid INT, ov INT, nv INT, tag TEXT);
                CREATE TRIGGER tu AFTER UPDATE ON c BEGIN
                    INSERT INTO l(cid, ov, nv, tag) VALUES(NEW.id, OLD.v, NEW.v, 'x' || NEW.v);
                END;
                INSERT INTO p VALUES(1);
                BEGIN;")?;
            for i in 1u64..20 {
                let _ = db.exec(&Str::from(format!("INSERT INTO c VALUES({i}, 1, {i})")))?;
            }
            let _ = db.exec(
                "UPDATE c SET v = v + 2;
                SAVEPOINT s; UPDATE c SET v = v + 5 WHERE id <= 5; ROLLBACK TO s; RELEASE s;
                UPDATE sqlite_sequence SET seq = 130 WHERE name = 'l';
                UPDATE c SET v = v + 1 WHERE id = 1;
                COMMIT;",
            )?;
            let snap = trig_seq_text(db, "SELECT id, cid, ov, nv, tag FROM l ORDER BY id")?;
            let seq = trig_seq_text(db, "SELECT name, seq FROM sqlite_sequence ORDER BY name")?;
            if run == 0 {
                out_fast = Str::from(format!("{snap}--{seq}"));
            } else {
                out_slow = Str::from(format!("{snap}--{seq}"));
            }
        }
        assert_eq!(&*out_fast, &*out_slow);
        Ok(())
    }
}

#[test]
fn trigger_direct_insert_kind_1_matches_fast_paths_disabled() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut out_fast = Str::new();
        let mut out_slow = Str::new();
        for run in 0u64..2 {
            let path = Str::from(format!("/db-parity-k1-{run}"));
            {
                let db = Database::open_writer(&path, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                let _ = db.exec("CREATE TABLE src(id INTEGER PRIMARY KEY, v INT, r REAL, s TEXT);
                    CREATE TABLE dst(id INTEGER PRIMARY KEY AUTOINCREMENT, rid INT, ov INT, nv INT, rv REAL, sv TEXT, tag TEXT, flg INT, dflt TEXT DEFAULT 'd');
                    CREATE TABLE dst_id(id INTEGER PRIMARY KEY, v INT);
                    CREATE TRIGGER ti AFTER INSERT ON src BEGIN
                        INSERT INTO dst(rid, ov, nv, rv, sv, tag, flg) VALUES(NEW.id, NULL, NEW.v, NEW.r, NEW.s, 'ins', 1);
                        INSERT INTO dst_id(id, v) VALUES(NEW.id, NEW.v);
                    END;
                    CREATE TRIGGER tu AFTER UPDATE ON src BEGIN
                        INSERT INTO dst(rid, ov, nv, rv, sv, tag, flg) VALUES(NEW.id, OLD.v, NEW.v, NEW.r, NEW.s, 'upd', 0);
                    END;
                    BEGIN;
                    INSERT INTO src VALUES(1, 10, 2.5, 'a'), (2, 20, 3, NULL);
                    UPDATE src SET v = 11, s = 'b' WHERE id = 1;
                    COMMIT;")?;
                let snap = trig_seq_text(
                    db,
                    "SELECT id, rid, ov, nv, typeof(rv), sv, tag, flg, dflt FROM dst ORDER BY id",
                )?;
                let snap2 = trig_seq_text(db, "SELECT id, v FROM dst_id ORDER BY id")?;
                if run == 0 {
                    out_fast = Str::from(format!("{snap}--{snap2}"));
                } else {
                    out_slow = Str::from(format!("{snap}--{snap2}"));
                }
            }
            assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        }
        assert_eq!(&*out_fast, &*out_slow);
        Ok(())
    }
}

#[test]
fn prepared_drop_direct_trigger_insert_refreshes_injected_clock() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut out_fast = Str::new();
        let mut out_slow = Str::new();
        for run in 0u64..2 {
            let path = Str::from(format!("/db-drop-clk-{run}"));
            {
                let db = Database::open_writer(&path, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                db.set_clock_wall_ns(0);
                let _ = db.exec(
                    "PRAGMA foreign_keys=ON;
                    CREATE TABLE p(id INTEGER PRIMARY KEY);
                    CREATE TABLE c(pid REFERENCES p(id) ON DELETE CASCADE);
                    CREATE TABLE audit(pid, ts TEXT DEFAULT CURRENT_TIMESTAMP, ts2 TEXT);
                    CREATE TRIGGER cd AFTER DELETE ON c BEGIN
                        INSERT INTO audit(pid) VALUES(OLD.pid);
                        INSERT INTO audit(pid, ts2) VALUES(OLD.pid, datetime('now'));
                    END;
                    INSERT INTO p VALUES(1);
                    INSERT INTO c VALUES(1);",
                )?;
                let mut st = db.prepare("DROP TABLE p")?;
                db.set_clock_wall_ns(86_400_000_000_000);
                let stepped = st.step(db);
                checked_finish(st, db)?;
                let Ok(res) = stepped else {
                    return Err(Error::Corrupt.into());
                };
                assert!(res == StepResult::Done);
                let got = trig_seq_text(db, "SELECT pid, ts, ts2 FROM audit ORDER BY rowid")?;
                if run == 0 {
                    out_fast = got;
                } else {
                    out_slow = got;
                }
            }
            assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        }
        assert_eq!(&*out_fast, &*out_slow);
        assert_eq!(
            &*out_fast,
            "1|1970-01-02 00:00:00|NULL\n1|1970-01-02 00:00:00|1970-01-02 00:00:00\n"
        );
        Ok(())
    }
}

#[test]
fn prepared_drop_standalone_kind_2_direct_trigger_insert_refreshes_injected_clock() -> TestResult {
    let ttmp = TempDir::with_prefix("trig-drop-k2")?;
    let mut ttmp_scope = Scoped::new(ttmp, TempDir::close_quiet);
    let ttmp = &mut *ttmp_scope;
    let tdir = ttmp.path();
    let mut out_fast = Str::new();
    let mut out_slow = Str::new();
    for run in 0u64..2 {
        let path = Str::from(format!("{tdir}/db-drop-clk-k2-{run}"));
        {
            let db = Database::open_writer(&path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            db.session.pager.fast_paths = run == 0;
            db.set_clock_wall_ns(0);
            let _ = db.exec(
                "PRAGMA foreign_keys=ON;
                    CREATE TABLE p(id INTEGER PRIMARY KEY);
                    CREATE TABLE c(pid REFERENCES p(id) ON DELETE CASCADE);
                    CREATE TABLE audit(pid, ts2 TEXT);
                    CREATE TRIGGER cd AFTER DELETE ON c BEGIN
                        INSERT INTO audit(pid, ts2) VALUES(OLD.pid, datetime('now'));
                    END;
                    INSERT INTO p VALUES(1);
                    INSERT INTO c VALUES(1);",
            )?;
            assert_eq!(trig_step_kind(db, "cd")?, 2);
            let mut st = db.prepare("DROP TABLE p")?;
            db.set_clock_wall_ns(86_400_000_000_000);
            let stepped = st.step(db);
            checked_finish(st, db)?;
            let Ok(res) = stepped else {
                return Err(Error::Corrupt.into());
            };
            assert!(res == StepResult::Done);
            let got = trig_seq_text(db, "SELECT pid, ts2 FROM audit ORDER BY rowid")?;
            if run == 0 {
                out_fast = got;
            } else {
                out_slow = got;
            }
        }
        assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
    }
    assert_eq!(&*out_fast, &*out_slow);
    assert_eq!(&*out_fast, "1|1970-01-02 00:00:00\n");
    Ok(())
}

#[test]
fn trigger_direct_insert_kind_2_enforces_cumulative_row_scratch_limit() -> TestResult {
    {
        let _fs = MemRoot::new();

        for run in 0u64..2 {
            let path = Str::from(format!("/db-trig-k2-scratch-{run}"));
            {
                let db = Database::open_writer(&path, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                let _ = db.exec("CREATE TABLE src(x INT);
                    CREATE TABLE dst(a INT, b INT);
                    CREATE TRIGGER ai AFTER INSERT ON src BEGIN
                        INSERT INTO dst VALUES(length(zeroblob(33554433)), length(zeroblob(33554433)));
                    END;")?;
                assert!(matches!(
                    db.exec("INSERT INTO src VALUES(1)"),
                    Err(Error::ResourceLimit)
                ));
                assert_eq!(connection_int(db, "SELECT count(*) FROM src")?, 0);
                assert_eq!(connection_int(db, "SELECT count(*) FROM dst")?, 0);
            }
            assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        }
        Ok(())
    }
}

#[test]
fn trigger_direct_insert_kind_1_preserves_resourcelimit_precedence_over_mismatch() -> TestResult {
    {
        let _fs = MemRoot::new();

        for run in 0u64..2 {
            let path = Str::from(format!("/db-trig-k1-prec-{run}"));
            {
                let db = Database::open_writer(&path, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                let _ = db.exec(
                    "CREATE TABLE src(v BLOB);
                    CREATE TABLE dst(id INTEGER PRIMARY KEY, a, b);
                    CREATE TRIGGER bi BEFORE INSERT ON src BEGIN
                        INSERT INTO dst VALUES('bad', NEW.v, NEW.v);
                    END;",
                )?;
                assert!(matches!(
                    db.exec("INSERT INTO src VALUES(zeroblob(33554433))"),
                    Err(Error::ResourceLimit)
                ));
                assert_eq!(connection_int(db, "SELECT count(*) FROM src")?, 0);
                assert_eq!(connection_int(db, "SELECT count(*) FROM dst")?, 0);
            }
            assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        }
        Ok(())
    }
}

#[test]
fn failed_prepared_drop_does_not_leak_injected_clock_before_operand_resolution() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut out_fast = -1i64;
        let mut out_slow = -1i64;
        for run in 0u64..2 {
            let path = Str::from(format!("/db-drop-clk-leak-{run}"));
            {
                let db = Database::open_writer(&path, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                db.set_clock_wall_ns(0);
                let _ = db.exec(
                    "PRAGMA foreign_keys=ON;
                    CREATE TABLE p(id INTEGER PRIMARY KEY);
                    CREATE TABLE q(id INTEGER PRIMARY KEY);
                    CREATE TABLE c(pid REFERENCES p(id) ON DELETE SET NULL,
                                   qid REFERENCES q(id) ON DELETE CASCADE, v BLOB);
                    CREATE TABLE audit(a, b);
                    CREATE TRIGGER u BEFORE UPDATE ON c BEGIN
                        INSERT INTO audit VALUES(length(OLD.v), length(NEW.v));
                    END;
                    CREATE TRIGGER d AFTER DELETE ON c
                    WHEN date('now')='1970-01-02' BEGIN
                        INSERT INTO audit VALUES(1, 1);
                    END;
                    INSERT INTO p VALUES(1);
                    INSERT INTO q VALUES(1);
                    INSERT INTO c VALUES(1, 1, zeroblob(33554433));",
                )?;
                let mut st_p = db.prepare("DROP TABLE p")?;
                let mut st_q = match db.prepare("DROP TABLE q") {
                    Ok(st) => st,
                    Err(e) => {
                        checked_finish(st_p, db)?;
                        return Err(e.into());
                    }
                };
                db.set_clock_wall_ns(86_400_000_000_000);
                let r_p = st_p.step(db);
                let f_p = checked_finish(st_p, db);
                db.set_clock_wall_ns(0);
                let r_q = st_q.step(db);
                let f_q = checked_finish(st_q, db);
                assert!(matches!(r_p, Err(Error::ResourceLimit)));
                assert!(matches!(f_p, Err(Error::ResourceLimit)));
                assert!(matches!(f_q, Ok(_)));
                let Ok(res_q) = r_q else {
                    return Err(Error::Corrupt.into());
                };
                assert!(res_q == StepResult::Done);
                let cnt = connection_int(db, "SELECT count(*) FROM audit")?;
                if run == 0 {
                    out_fast = cnt;
                } else {
                    out_slow = cnt;
                }
            }
            assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        }
        assert_eq!(out_fast, out_slow);
        assert_eq!(out_fast, 0);
        Ok(())
    }
}

#[test]
fn trigger_direct_insert_preserves_resourcelimit_precedence_near_retained_stack_limit() -> TestResult
{
    {
        let _fs = MemRoot::new();

        for mode in 0u64..2 {
            let expr = if mode == 0 {
                "NEW.x"
            } else {
                "coalesce(NEW.x, X'')"
            };
            for run in 0u64..2 {
                let path = Str::from(format!("/db-trig-stack-prec-{mode}-{run}"));
                {
                    let db = Database::open_writer(&path, "")?;
                    let mut db_scope = Scoped::new(db, Database::close);
                    let db = &mut *db_scope;
                    db.session.pager.fast_paths = run == 0;
                    let _ = db.exec(&Str::from(format!("CREATE TABLE s(x BLOB, pad BLOB GENERATED ALWAYS AS (zeroblob(67043328)) VIRTUAL);
                        INSERT INTO s(x) VALUES(zeroblob(32768));
                        CREATE TABLE d(id INTEGER PRIMARY KEY, a, b);
                        CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                            INSERT INTO d VALUES('bad', {expr}, NEW.x);
                        END;")))?;
                    assert!(matches!(
                        db.exec("UPDATE s SET x = x"),
                        Err(Error::ResourceLimit)
                    ));
                    assert_eq!(connection_int(db, "SELECT count(*) FROM s")?, 1);
                    assert_eq!(connection_int(db, "SELECT count(*) FROM d")?, 0);
                }
                assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
            }
        }
        Ok(())
    }
}

#[test]
fn failed_prepared_drop_kind_1_does_not_leak_injected_clock_before_operand_resolution() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let mut out_fast = -1i64;
        let mut out_slow = -1i64;
        for run in 0u64..2 {
            let path = Str::from(format!("/db-drop-clk-leak-k1-{run}"));
            {
                let db = Database::open_writer(&path, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                db.set_clock_wall_ns(0);
                let _ = db.exec(
                    "PRAGMA foreign_keys=ON;
                    CREATE TABLE p(id INTEGER PRIMARY KEY);
                    CREATE TABLE q(id INTEGER PRIMARY KEY);
                    CREATE TABLE c(pid REFERENCES p(id) ON DELETE SET NULL,
                                   qid REFERENCES q(id) ON DELETE CASCADE, v BLOB);
                    CREATE TABLE audit(a, b);
                    CREATE TRIGGER u BEFORE UPDATE ON c BEGIN
                        INSERT INTO audit VALUES(OLD.v, NEW.v);
                    END;
                    CREATE TRIGGER d AFTER DELETE ON c
                    WHEN date('now')='1970-01-02' BEGIN
                        INSERT INTO audit VALUES(1, 1);
                    END;
                    INSERT INTO p VALUES(1);
                    INSERT INTO q VALUES(1);
                    INSERT INTO c VALUES(1, 1, zeroblob(33554433));",
                )?;
                let mut st_p = db.prepare("DROP TABLE p")?;
                let mut st_q = match db.prepare("DROP TABLE q") {
                    Ok(st) => st,
                    Err(e) => {
                        checked_finish(st_p, db)?;
                        return Err(e.into());
                    }
                };
                db.set_clock_wall_ns(86_400_000_000_000);
                let r_p = st_p.step(db);
                let f_p = checked_finish(st_p, db);
                db.set_clock_wall_ns(0);
                let r_q = st_q.step(db);
                let f_q = checked_finish(st_q, db);
                assert!(matches!(r_p, Err(Error::ResourceLimit)));
                assert!(matches!(f_p, Err(Error::ResourceLimit)));
                assert!(matches!(f_q, Ok(_)));
                let Ok(res_q) = r_q else {
                    return Err(Error::Corrupt.into());
                };
                assert!(res_q == StepResult::Done);
                let cnt = connection_int(db, "SELECT count(*) FROM audit")?;
                if run == 0 {
                    out_fast = cnt;
                } else {
                    out_slow = cnt;
                }
            }
            assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        }
        assert_eq!(out_fast, out_slow);
        assert_eq!(out_fast, 0);
        Ok(())
    }
}

#[test]
fn trigger_direct_insert_accounts_for_64_to_240_spool_slab_doubling_near_retained_limit()
-> TestResult {
    let ttmp = TempDir::with_prefix("trig-slab")?;
    let mut ttmp_scope = Scoped::new(ttmp, TempDir::close_quiet);
    let ttmp = &mut *ttmp_scope;
    let tdir = ttmp.path();
    let s55 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    // width=1, payload=55 -> need=65 -> spool_retained=240 (plain/scrub) or 128 (BLOOD_RT_GUARD=1).
    // Case 0: headroom=200 (Mismatch under guard vs ResourceLimit under plain/scrub), Kind 1 and Kind 2.
    for mode in 0u64..2 {
        let expr = if mode == 0 {
            "NEW.xx"
        } else {
            "coalesce(NEW.xx, '')"
        };
        let mut res_fast = 3u8;
        let mut res_slow = 3u8;
        let mut cnt_fast = -1i64;
        let mut cnt_slow = -1i64;
        for run in 0u64..2 {
            let path = Str::from(format!("{tdir}/db-trig-slab-mm-{mode}-{run}"));
            {
                let db = Database::open_writer(&path, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                let _ = db.exec(&Str::from(format!("CREATE TABLE s(xx TEXT, pad BLOB GENERATED ALWAYS AS (zeroblob(67107788)) VIRTUAL);
                        INSERT INTO s(xx) VALUES('{s55}');
                        CREATE TABLE d(id INTEGER PRIMARY KEY);
                        CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                            INSERT INTO d(id) VALUES({expr});
                        END;")))?;
                let res = trig_exec_outcome(db, "UPDATE s SET xx = xx");
                let cnt = connection_int(db, "SELECT count(*) FROM d")?;
                if run == 0 {
                    res_fast = res;
                    cnt_fast = cnt;
                } else {
                    res_slow = res;
                    cnt_slow = cnt;
                }
            }
            assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        }
        assert_eq!(res_fast, res_slow);
        assert!((res_fast == 1 || res_fast == 2));
        assert!(cnt_fast == 0 && cnt_slow == 0);
    }
    Ok(())
}

#[test]
fn trigger_direct_insert_accounts_for_64_to_240_spool_slab_doubling_ok_case() -> TestResult {
    let ttmp = TempDir::with_prefix("trig-slab-ok")?;
    let mut ttmp_scope = Scoped::new(ttmp, TempDir::close_quiet);
    let ttmp = &mut *ttmp_scope;
    let tdir = ttmp.path();
    let s55 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    // Case 1: headroom=1860 (Ok under guard [1655+128=1783] vs ResourceLimit under plain/scrub [1655+240=1895]).
    for mode in 0u64..2 {
        let expr = if mode == 0 {
            "NEW.xx"
        } else {
            "coalesce(NEW.xx, '')"
        };
        let mut res_fast = 3u8;
        let mut res_slow = 3u8;
        let mut cnt_fast = -1i64;
        let mut cnt_slow = -1i64;
        for run in 0u64..2 {
            let path = Str::from(format!("{tdir}/db-trig-slab-ok-{mode}-{run}"));
            {
                let db = Database::open_writer(&path, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                let _ = db.exec(&Str::from(format!("CREATE TABLE s(xx TEXT, pad BLOB GENERATED ALWAYS AS (zeroblob(67106958)) VIRTUAL);
                        INSERT INTO s(xx) VALUES('{s55}');
                        CREATE TABLE d(x TEXT);
                        CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                            INSERT INTO d(x) VALUES({expr});
                        END;")))?;
                let res = trig_exec_outcome(db, "UPDATE s SET xx = xx");
                let cnt = connection_int(db, "SELECT count(*) FROM d")?;
                if run == 0 {
                    res_fast = res;
                    cnt_fast = cnt;
                } else {
                    res_slow = res;
                    cnt_slow = cnt;
                }
            }
            assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        }
        assert_eq!(res_fast, res_slow);
        assert!((res_fast == 0 || res_fast == 2));
        assert_eq!(cnt_fast, cnt_slow);
        assert_eq!(cnt_fast, if res_fast == 0 { 1 } else { 0 });
    }
    Ok(())
}

#[test]
fn trigger_direct_insert_accounts_for_64_to_240_spool_slab_doubling_width_2_case() -> TestResult {
    let ttmp = TempDir::with_prefix("trig-slab-w2")?;
    let mut ttmp_scope = Scoped::new(ttmp, TempDir::close_quiet);
    let ttmp = &mut *ttmp_scope;
    let tdir = ttmp.path();
    // Case 2: width=2, ('bad', zeroblob(51)) -> payload=54, need=65 -> spool_retained=240 (plain) or 128 (guard).
    let mut w2_fast = 3u8;
    let mut w2_slow = 3u8;
    let mut w2_cf = -1i64;
    let mut w2_cs = -1i64;
    for run in 0u64..2 {
        let path = Str::from(format!("{tdir}/db-trig-slab-w2-{run}"));
        {
            let db = Database::open_writer(&path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            db.session.pager.fast_paths = run == 0;
            let _ = db.exec(
                "CREATE TABLE s(x BLOB, pad BLOB GENERATED ALWAYS AS (zeroblob(67107781)) VIRTUAL);
                    INSERT INTO s(x) VALUES(zeroblob(51));
                    CREATE TABLE d(id INTEGER PRIMARY KEY, b BLOB);
                    CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                        INSERT INTO d VALUES('bad', NEW.x);
                    END;",
            )?;
            let res = trig_exec_outcome(db, "UPDATE s SET x = x");
            let cnt = connection_int(db, "SELECT count(*) FROM d")?;
            if run == 0 {
                w2_fast = res;
                w2_cf = cnt;
            } else {
                w2_slow = res;
                w2_cs = cnt;
            }
        }
        assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
    }
    assert_eq!(w2_fast, w2_slow);
    assert!((w2_fast == 1 || w2_fast == 2));
    assert!(w2_cf == 0 && w2_cs == 0);
    Ok(())
}

#[test]
fn trigger_direct_insert_enforces_guard_mode_128_byte_spool_boundary() -> TestResult {
    let ttmp = TempDir::with_prefix("trig-guard")?;
    let mut ttmp_scope = Scoped::new(ttmp, TempDir::close_quiet);
    let ttmp = &mut *ttmp_scope;
    let tdir = ttmp.path();
    let s55 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    // pad=67107828 -> headroom=120 < 128 (unconditional ResourceLimit in plain, scrub, and guard).
    for mode in 0u64..2 {
        let expr = if mode == 0 {
            "NEW.xx"
        } else {
            "coalesce(NEW.xx, '')"
        };
        for run in 0u64..2 {
            let p_mm = Str::from(format!("{tdir}/db-trig-guard-mm-{mode}-{run}"));
            {
                let db = Database::open_writer(&p_mm, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                let _ = db.exec(&Str::from(format!("CREATE TABLE s(xx TEXT, pad BLOB GENERATED ALWAYS AS (zeroblob(67107828)) VIRTUAL);
                        INSERT INTO s(xx) VALUES('{s55}');
                        CREATE TABLE d(id INTEGER PRIMARY KEY);
                        CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                            INSERT INTO d(id) VALUES({expr});
                        END;")))?;
                assert_eq!(trig_exec_outcome(db, "UPDATE s SET xx = xx"), 2);
                assert_eq!(connection_int(db, "SELECT count(*) FROM d")?, 0);
            }
            assert_eq!(&*trig_integrity_ok(&p_mm)?, "ok\n");
        }
    }
    Ok(())
}

#[test]
fn trigger_direct_insert_enforces_guard_mode_128_byte_spool_frame_boundary() -> TestResult {
    let ttmp = TempDir::with_prefix("trig-guard-fr")?;
    let mut ttmp_scope = Scoped::new(ttmp, TempDir::close_quiet);
    let ttmp = &mut *ttmp_scope;
    let tdir = ttmp.path();
    let s55 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    // pad=67106997 -> headroom=1782 < 1655+128=1783 (unconditional ResourceLimit in plain, scrub, and guard).
    for mode in 0u64..2 {
        let expr = if mode == 0 {
            "NEW.xx"
        } else {
            "coalesce(NEW.xx, '')"
        };
        for run in 0u64..2 {
            let p_ok = Str::from(format!("{tdir}/db-trig-guard-ok-{mode}-{run}"));
            {
                let db = Database::open_writer(&p_ok, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                let _ = db.exec(&Str::from(format!("CREATE TABLE s(xx TEXT, pad BLOB GENERATED ALWAYS AS (zeroblob(67106997)) VIRTUAL);
                        INSERT INTO s(xx) VALUES('{s55}');
                        CREATE TABLE d(x TEXT);
                        CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                            INSERT INTO d(x) VALUES({expr});
                        END;")))?;
                assert_eq!(trig_exec_outcome(db, "UPDATE s SET xx = xx"), 2);
                assert_eq!(connection_int(db, "SELECT count(*) FROM d")?, 0);
            }
            assert_eq!(&*trig_integrity_ok(&p_ok)?, "ok\n");
        }
    }
    Ok(())
}

#[test]
fn trigger_direct_insert_falls_back_for_nested_triggers_to_preserve_cursor_retained() -> TestResult
{
    let ttmp = TempDir::with_prefix("trig-nest")?;
    let mut ttmp_scope = Scoped::new(ttmp, TempDir::close_quiet);
    let ttmp = &mut *ttmp_scope;
    let tdir = ttmp.path();
    // Case 0: Mismatch vs ResourceLimit (P=67041559, x=16384, headroom=100001).
    // Outer trigger u passes headroom (65672 + 17984 = 83656 <= 100001), isolating
    // trigger_target_has_trigger: after #5871, u2's 70000-byte row spills immediately
    // to BK_STREAM_BUF (65536), so skipping cursor1 (32768) leaves 82017 >= 65536 and
    // returns Mismatch; charging cursor1 leaves 49249 < 65536 and fails with ResourceLimit.
    for run in 0u64..2 {
        let path = Str::from(format!("{tdir}/db-trig-nest-mm-{run}"));
        {
            let db = Database::open_writer(&path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            db.session.pager.fast_paths = run == 0;
            let _ = db.exec(
                "CREATE TABLE s(x BLOB, pad BLOB GENERATED ALWAYS AS (zeroblob(67041559)) VIRTUAL);
                    INSERT INTO s(x) VALUES(zeroblob(16384));
                    CREATE TABLE d(a BLOB);
                    CREATE TABLE d2(id INTEGER PRIMARY KEY, b BLOB);
                    CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                        INSERT INTO d VALUES(NEW.x);
                    END;
                    CREATE TRIGGER u2 BEFORE INSERT ON d BEGIN
                        INSERT INTO d2 VALUES('bad', zeroblob(70000));
                    END;",
            )?;
            assert!(matches!(
                db.exec("UPDATE s SET x = x"),
                Err(Error::ResourceLimit)
            ));
            assert_eq!(connection_int(db, "SELECT count(*) FROM d")?, 0);
            assert_eq!(connection_int(db, "SELECT count(*) FROM d2")?, 0);
        }
        assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
    }
    // Case 1: Ok vs ResourceLimit (P=66992000, headroom=166351; fits without cursor1.retained, overflows with it).
    for run in 0u64..2 {
        let path = Str::from(format!("{tdir}/db-trig-nest-ok-{run}"));
        {
            let db = Database::open_writer(&path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            db.session.pager.fast_paths = run == 0;
            let _ = db.exec(
                "CREATE TABLE s(x BLOB, pad BLOB GENERATED ALWAYS AS (zeroblob(66992000)) VIRTUAL);
                    INSERT INTO s(x) VALUES(zeroblob(32768));
                    CREATE TABLE d(a BLOB);
                    CREATE TABLE d2(id INTEGER PRIMARY KEY, b BLOB);
                    CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                        INSERT INTO d VALUES(NEW.x);
                    END;
                    CREATE TRIGGER u2 BEFORE INSERT ON d BEGIN
                        INSERT INTO d2(b) VALUES(NEW.a);
                    END;",
            )?;
            assert!(matches!(
                db.exec("UPDATE s SET x = x"),
                Err(Error::ResourceLimit)
            ));
            assert_eq!(connection_int(db, "SELECT count(*) FROM d")?, 0);
            assert_eq!(connection_int(db, "SELECT count(*) FROM d2")?, 0);
        }
        assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
    }
    Ok(())
}

#[test]
fn trigger_direct_insert_falls_back_for_replace_default_expansion_and_generated_target_columns()
-> TestResult {
    let ttmp = TempDir::with_prefix("trig-rep")?;
    let mut ttmp_scope = Scoped::new(ttmp, TempDir::close_quiet);
    let ttmp = &mut *ttmp_scope;
    let tdir = ttmp.path();
    let d260 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    // Case 0: inner INSERT OR REPLACE NOT NULL DEFAULT expansion near retained limit.
    // Case 1: outer UPDATE OR REPLACE inherited via trigger_mode.
    for outer in 0u64..2 {
        let ins_kw = if outer == 0 {
            "INSERT OR REPLACE"
        } else {
            "INSERT"
        };
        let upd_kw = if outer == 0 {
            "UPDATE"
        } else {
            "UPDATE OR REPLACE"
        };
        for run in 0u64..2 {
            let path = Str::from(format!("{tdir}/db-trig-rep-dflt-{outer}-{run}"));
            {
                let db = Database::open_writer(&path, "")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                db.session.pager.fast_paths = run == 0;
                let _ = db.exec(&Str::from(format!("CREATE TABLE s(x INT, pad BLOB GENERATED ALWAYS AS (zeroblob(67106968)) VIRTUAL);
                        INSERT INTO s(x) VALUES(1);
                        CREATE TABLE d(id INTEGER PRIMARY KEY, v TEXT NOT NULL DEFAULT '{d260}');
                        CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                            {ins_kw} INTO d(id, v) VALUES(1, NULL);
                        END;")))?;
                assert!(matches!(
                    db.exec(&Str::from(format!("{upd_kw} s SET x = x"))),
                    Err(Error::ResourceLimit)
                ));
                assert_eq!(connection_int(db, "SELECT count(*) FROM d")?, 0);
            }
            assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        }
    }
    // Case 2: generated column on target expanding after automatic rowid assignment.
    for run in 0u64..2 {
        let path = Str::from(format!("{tdir}/db-trig-gen-target-{run}"));
        {
            let db = Database::open_writer(&path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            db.session.pager.fast_paths = run == 0;
            let _ = db.exec("CREATE TABLE s(x INT, pad BLOB GENERATED ALWAYS AS (zeroblob(67106853)) VIRTUAL);
                    INSERT INTO s(x) VALUES(1);
                    CREATE TABLE d(id INTEGER PRIMARY KEY, g BLOB GENERATED ALWAYS AS (zeroblob(CASE WHEN id > 0 THEN 500 ELSE 0 END)) VIRTUAL);
                    CREATE TRIGGER u BEFORE UPDATE ON s BEGIN
                        INSERT INTO d(id) VALUES(NULL);
                    END;")?;
            assert!(matches!(
                db.exec("UPDATE s SET x = x"),
                Err(Error::ResourceLimit)
            ));
            assert_eq!(connection_int(db, "SELECT count(*) FROM d")?, 0);
        }
        assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
    }
    // Case 3: UNIQUE conflict REPLACE victim deletion parity + DDL UNIQUE ON CONFLICT REPLACE rejected.
    let mut out_fast = Str::new();
    let mut out_slow = Str::new();
    for run in 0u64..2 {
        let path = Str::from(format!("{tdir}/db-trig-uniq-rep-{run}"));
        {
            let db = Database::open_writer(&path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            db.session.pager.fast_paths = run == 0;
            assert!(matches!(
                db.exec("CREATE TABLE bad_u(a INT UNIQUE ON CONFLICT REPLACE)"),
                Err(Error::Unsupported)
            ));
            let _ = db.exec(
                "CREATE TABLE s(x INT);
                    CREATE TABLE d(id INTEGER PRIMARY KEY, u INT UNIQUE);
                    INSERT INTO d VALUES(1, 10);
                    CREATE TRIGGER ti AFTER INSERT ON s BEGIN
                        INSERT OR REPLACE INTO d VALUES(NEW.x, 10);
                    END;
                    INSERT INTO s VALUES(2);",
            )?;
            let got = trig_seq_text(db, "SELECT id, u FROM d ORDER BY id")?;
            if run == 0 {
                out_fast = got;
            } else {
                out_slow = got;
            }
        }
        assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
    }
    assert_eq!(&*out_fast, &*out_slow);
    assert_eq!(&*out_fast, "2|10\n");
    Ok(())
}

pub fn trig_step_kind(db: &mut Database, trig_name: &str) -> Result<u8, Error> {
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let mut cache = trigger_cache_with_key(default_hash_key());
    for rule in objects.triggers.iter() {
        if rule.name == *trig_name {
            if rule.body.len() != 1 {
                return Err(Error::Corrupt);
            }
            let step =
                compile_trigger_step(&mut db.session.pager, cat, rule, &mut cache, &rule.body[0])?;
            return Ok(trigger_single_values_kind(&step));
        }
    }
    Err(Error::NotFound)
}

pub fn trig_exec_outcome(db: &mut Database, sql: &str) -> u8 {
    match db.exec(sql) {
        Ok(_) => 0,
        Err(Error::Mismatch) => 1,
        Err(Error::ResourceLimit) => 2,
        _ => 3,
    }
}

#[test]
fn trigger_direct_insert_excludes_volatile_calls_from_kind_2() -> TestResult {
    let ttmp = TempDir::with_prefix("trig-vol")?;
    let mut ttmp_scope = Scoped::new(ttmp, TempDir::close_quiet);
    let ttmp = &mut *ttmp_scope;
    let tdir = ttmp.path();
    {
        let db = Database::open_writer(&Str::from(format!("{tdir}/db-trig-vol-kind")), "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE s(x);
                CREATE TABLE d(v);
                CREATE TRIGGER ai_rand AFTER INSERT ON s BEGIN
                    INSERT INTO d VALUES(CASE WHEN random()<0 THEN zeroblob(33554432) ELSE 1 END);
                END;
                CREATE TRIGGER ai_rblob AFTER INSERT ON s BEGIN
                    INSERT INTO d VALUES(randomblob(4));
                END;
                CREATE TRIGGER ai_det AFTER INSERT ON s BEGIN
                    INSERT INTO d VALUES(coalesce(NEW.x, 0));
                END;",
        )?;
        assert_eq!(trig_step_kind(db, "ai_rand")?, 0);
        assert_eq!(trig_step_kind(db, "ai_rblob")?, 0);
        assert_eq!(trig_step_kind(db, "ai_det")?, 2);
    }
    assert_eq!(
        &*trig_integrity_ok(&Str::from(format!("{tdir}/db-trig-vol-kind")))?,
        "ok\n"
    );
    for run in 0u64..2 {
        let path = Str::from(format!("{tdir}/db-trig-vol-run-{run}"));
        {
            let mut db = Database::open_writer(&path, "")?;
            db.set_random_seed([0x11; 32])?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            db.session.pager.fast_paths = run == 0;
            let _ = db.exec("CREATE TABLE s(x);
                    CREATE TABLE d(v);
                    CREATE TRIGGER ai AFTER INSERT ON s BEGIN
                        INSERT INTO d VALUES(CASE WHEN random()<0 THEN zeroblob(33554432) ELSE 1 END);
                    END;
                    INSERT INTO s VALUES(1);")?;
            let got = trig_seq_text(
                db,
                "SELECT typeof(v), CASE WHEN typeof(v)='blob' THEN length(v) ELSE v END FROM d",
            )?;
            assert!((got == "blob|33554432\n" || got == "integer|1\n"));
        }
        assert_eq!(&*trig_integrity_ok(&path)?, "ok\n");
        let rpath = Str::from(format!("{tdir}/db-trig-rblob-run-{run}"));
        {
            let mut db = Database::open_writer(&rpath, "")?;
            db.set_random_seed([0x12; 32])?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            db.session.pager.fast_paths = run == 0;
            let _ = db.exec(
                "CREATE TABLE s(x);
                    CREATE TABLE d(v);
                    CREATE TRIGGER ai AFTER INSERT ON s BEGIN
                        INSERT INTO d VALUES(randomblob(4));
                    END;
                    INSERT INTO s VALUES(1);",
            )?;
            assert_eq!(
                &*trig_seq_text(db, "SELECT typeof(v), length(v) FROM d")?,
                "blob|4\n"
            );
        }
        assert_eq!(&*trig_integrity_ok(&rpath)?, "ok\n");
    }
    Ok(())
}

#[derive(Debug)]
pub struct TrigLeaseState {
    pub mode: u8,
    pub on_probe: u64,
    pub probes: u64,
    pub target: Str,
}

pub trait TrigLeaseCtrl {
    fn arm(&self, mode: u8, path: &str, on_probe: u64);
    fn disarm(&self) -> u64;
    fn on_stat(&self, path: &str) -> u8;
}
pub static TRIG_LEASE_CTRL: Service<dyn TrigLeaseCtrl> = Service::new();

pub struct TrigLeaseCtrlMem {
    state: Rc<RefCell<TrigLeaseState>>,
}
impl TrigLeaseCtrlMem {
    pub fn provide() -> Rc<Self> {
        let state = Rc::new(RefCell::new(TrigLeaseState {
            mode: 0,
            on_probe: 0,
            probes: 0,
            target: Str::new(),
        }));
        Rc::new(Self { state })
    }
}
impl TrigLeaseCtrl for TrigLeaseCtrlMem {
    fn arm(&self, mode: u8, path: &str, on_probe: u64) {
        (|s: &mut TrigLeaseState| -> () {
            s.mode = mode;
            s.on_probe = on_probe;
            s.probes = 0;
            s.target = path.to_text();
        })(&mut *self.state.borrow_mut());
    }
    fn disarm(&self) -> u64 {
        (|s: &mut TrigLeaseState| -> u64 {
            let n = s.probes;
            s.mode = 0;
            s.on_probe = 0;
            s.target = Str::new();
            n
        })(&mut *self.state.borrow_mut())
    }
    fn on_stat(&self, path: &str) -> u8 {
        (|s: &mut TrigLeaseState| -> u8 {
            if s.target.is_empty() || *path != s.target {
                return 0;
            }
            s.probes += 1;
            if s.mode == 1 && s.probes >= s.on_probe {
                return 1;
            }
            if s.mode == 2 && s.probes >= s.on_probe {
                return 2;
            }
            0
        })(&mut *self.state.borrow_mut())
    }
}

pub struct TrigLeaseFs {}
impl TrigLeaseFs {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self {})
    }
}
impl FsLayer for TrigLeaseFs {
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        let act = {
            let got = service(&TRIG_LEASE_CTRL).on_stat(path);
            got
        };
        if act == 1 {
            return fs::stat("/__trig_lease_ref");
        }
        if act == 2 {
            return Err(io_error(IoKind::NotFound, path));
        }
        fs::stat(path)
    }
}

pub fn trig_lease_absent_probe(
    path: &str,
    fast: bool,
    mode: u8,
    on_probe: u64,
) -> Result<(u8, u64), Error> {
    let db = Database::open_writer(path, "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    db.session.pager.fast_paths = fast;
    let _ = db.exec(
        "BEGIN;
        CREATE TABLE s(x);
        CREATE TABLE d(id INTEGER PRIMARY KEY);
        CREATE TRIGGER bi BEFORE INSERT ON s BEGIN
            INSERT INTO d VALUES('bad');
        END;",
    )?;
    if !matches!(db.session.pager.lease.guard, Guard::Absent) {
        return Err(Error::Corrupt);
    }
    let mut st = db.prepare("INSERT INTO s VALUES(1)")?;
    {
        let got = service(&TRIG_LEASE_CTRL).arm(mode, path, on_probe);
        got
    };
    let stepped = st.step(db);
    let probes = {
        let got = service(&TRIG_LEASE_CTRL).disarm();
        got
    };
    let _ = checked_finish(st, db);
    let code: u8 = match stepped {
        Err(Error::Busy) => 1,
        Err(Error::Mismatch) => 2,
        _ => 3,
    };
    Ok((code, probes))
}

pub fn trig_lease_watch_probe(
    path: &str,
    fast: bool,
    mode: u8,
    on_probe: u64,
) -> Result<(u8, u64), Error> {
    {
        let setup = Database::open_writer(path, "")?;
        let mut setup_scope = Scoped::new(setup, Database::close);
        let setup = &mut *setup_scope;
        let _ = setup.exec(
            "CREATE TABLE s(x);
            CREATE TABLE d(id INTEGER PRIMARY KEY);
            CREATE TRIGGER bi BEFORE INSERT ON s BEGIN
                INSERT INTO d VALUES('bad');
            END;",
        )?;
    }
    let db = Database::open_writer(path, "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    db.session.pager.fast_paths = fast;
    let _ = db.exec("BEGIN; INSERT INTO d VALUES(99);")?;
    let mut st = db.prepare("INSERT INTO s VALUES(1)")?;
    let saved = db.session.pager.lease.guard;
    db.session.pager.lease.guard = Guard::Watch;
    {
        let got = service(&TRIG_LEASE_CTRL).arm(mode, path, on_probe);
        got
    };
    let stepped = st.step(db);
    let probes = {
        let got = service(&TRIG_LEASE_CTRL).disarm();
        got
    };
    db.session.pager.lease.guard = saved;
    let _ = checked_finish(st, db);
    let code: u8 = match stepped {
        Err(Error::Busy) => 1,
        Err(Error::Mismatch) => 2,
        _ => 3,
    };
    Ok((code, probes))
}

#[test]
fn trigger_direct_insert_falls_back_on_absent_and_watch_lease_guards() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _layer_1 = provide(&TRIG_LEASE_CTRL, TrigLeaseCtrlMem::provide());

        fs::write("/__trig_lease_ref", &[])?;
        {
            let _layer_0 = provide_fs(TrigLeaseFs::provide());

            // Fresh named writer (.Absent): absent at step entry, appears on probe.
            let (slow_code, slow_n) = trig_lease_absent_probe("/db-tl-abs-cnt-s", false, 0, 0)?;
            let (fast_code, fast_n) = trig_lease_absent_probe("/db-tl-abs-cnt-f", true, 0, 0)?;
            assert!(slow_code == 2 && fast_code == 2);
            assert!(slow_n >= 2 && fast_n == slow_n);
            for k in 1u64..(slow_n + 2) {
                let (sc, sp) =
                    trig_lease_absent_probe(&Str::from(format!("/db-tl-abs-s-{k}")), false, 1, k)?;
                let (fc, fp) =
                    trig_lease_absent_probe(&Str::from(format!("/db-tl-abs-f-{k}")), true, 1, k)?;
                assert!(fc == sc && fp == sp);
                if k <= slow_n {
                    assert!(fc == 1 && fp == k);
                } else {
                    assert!(fc == 2 && fp == slow_n);
                }
            }
            // Existing named writer with .Watch guard: present at step entry, vanishes on probe.
            let (ws_code, ws_n) = trig_lease_watch_probe("/db-tl-wat-cnt-s", false, 0, 0)?;
            let (wf_code, wf_n) = trig_lease_watch_probe("/db-tl-wat-cnt-f", true, 0, 0)?;
            assert!(ws_code == 2 && wf_code == 2);
            assert!(ws_n >= 2 && wf_n == ws_n);
            for k in 1u64..(ws_n + 2) {
                let (sc, sp) =
                    trig_lease_watch_probe(&Str::from(format!("/db-tl-wat-s-{k}")), false, 2, k)?;
                let (fc, fp) =
                    trig_lease_watch_probe(&Str::from(format!("/db-tl-wat-f-{k}")), true, 2, k)?;
                assert!(fc == sc && fp == sp);
                if k <= ws_n {
                    assert!(fc == 1 && fp == k);
                } else {
                    assert!(fc == 2 && fp == ws_n);
                }
            }
        }
        assert_eq!(&*trig_integrity_ok("/db-tl-wat-cnt-f")?, "ok\n");
        Ok(())
    }
}

#[test]
fn trigger_when_guard_scans_only_to_matching_depth_0_begin_before_token_cap() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/trig-when-cap", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(x INT); CREATE TABLE log(a INT, b INT, c INT, d INT, e INT, f INT, g INT, h INT, i INT, j INT)")?;
        let mut buf = Bytes::new();
        buf.extend_from_slice("CREATE TRIGGER tr AFTER INSERT ON t WHEN (CASE WHEN NEW.x = 1 THEN 1 ELSE 0 END = 1) AND 'BEGIN' != 'x' /* BEGIN */ -- BEGIN\n AND (NEW.x > 0) BEGIN ".as_bytes());
        for _ in 0u64..50 {
            buf.extend_from_slice("INSERT INTO log VALUES(1,2,3,4,5,6,7,8,9,10); ".as_bytes());
        }
        buf.extend_from_slice("END".as_bytes());
        let ddl = bytes_to_str(&buf)?;
        let _ = db.exec(&ddl)?;
        let _ = db.exec("INSERT INTO t VALUES(0)")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM log")?, 0);
        let _ = db.exec("INSERT INTO t VALUES(1)")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM log")?, 50);
        // A WHEN guard that itself exceeds 960 tokens still fails ResourceLimit.
        let mut big = Bytes::new();
        big.extend_from_slice("CREATE TRIGGER tr_big AFTER INSERT ON t WHEN 1".as_bytes());
        for _ in 0u64..500 {
            big.extend_from_slice(" + 1".as_bytes());
        }
        big.extend_from_slice(
            " > 0 BEGIN INSERT INTO log VALUES(1,2,3,4,5,6,7,8,9,10); END".as_bytes(),
        );
        let big_ddl = bytes_to_str(&big)?;
        assert!(matches!(db.exec(&big_ddl), Err(Error::ResourceLimit)));
        Ok(())
    }
}

pub fn trig_same_key(a: SipKey, b: SipKey) -> bool {
    a.hash13(b"bsqlite-trig-key-1") == b.hash13(b"bsqlite-trig-key-1")
        && a.hash24(b"bsqlite-trig-key-2") == b.hash24(b"bsqlite-trig-key-2")
}

#[test]
fn trigger_alter_and_view_hash_tables_stay_stamped_with_the_session_sipkey() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut outs: Vec<Str> = Vec::new();
        for &key in [SipKey::from_bytes([11; 16]), SipKey::from_bytes([22; 16])].iter() {
            {
                let db = Database::open_memory_rw_with_key(key)?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                assert!(trig_same_key(db.session.hash_key, key));
                assert!(trig_same_key(db.session.rules.cache.hash_key, key));
                let _ = db.exec("PRAGMA recursive_triggers = ON;
                    CREATE TABLE p(id INTEGER PRIMARY KEY, v INT);
                    CREATE TABLE q(id INTEGER PRIMARY KEY, a INT, b INT);
                    CREATE TABLE log(tag TEXT, a INT, b INT);
                    CREATE VIEW vw AS SELECT id, v FROM p;
                    CREATE TRIGGER vw_ins INSTEAD OF INSERT ON vw BEGIN
                        INSERT INTO p(id, v) VALUES(NEW.id, NEW.v);
                    END;
                    CREATE TRIGGER vw_upd INSTEAD OF UPDATE ON vw BEGIN
                        UPDATE p SET v = NEW.v WHERE id = OLD.id;
                    END;
                    CREATE TRIGGER t1 AFTER INSERT ON p BEGIN INSERT INTO log VALUES('t1', NEW.id, NEW.v); END;
                    CREATE TRIGGER t2 AFTER INSERT ON p BEGIN INSERT INTO log VALUES('t2', NEW.id, NEW.v); END;
                    CREATE TRIGGER t3 AFTER INSERT ON p BEGIN INSERT INTO log VALUES('t3', NEW.id, NEW.v); END;
                    CREATE TRIGGER t4 AFTER INSERT ON p BEGIN INSERT INTO log VALUES('t4', NEW.id, NEW.v); END;
                    CREATE TRIGGER t5 AFTER INSERT ON p BEGIN INSERT INTO log VALUES('t5', NEW.id, NEW.v); END;
                    CREATE TRIGGER t6 AFTER INSERT ON p BEGIN INSERT INTO log VALUES('t6', NEW.id, NEW.v); END;
                    CREATE TRIGGER p_rec AFTER UPDATE OF v ON p WHEN NEW.v < 3 BEGIN
                        UPDATE p SET v = NEW.v + 1 WHERE id = NEW.id;
                    END;
                    CREATE TRIGGER q_ins AFTER INSERT ON q BEGIN INSERT INTO log VALUES('q', NEW.id, NEW.a); END;")?;
                assert!(trig_same_key(db.session.rules.cache.hash_key, key));
                let _ = db.exec("INSERT INTO p(id, v) VALUES (1, 0); INSERT INTO vw(id, v) VALUES (2, 0); INSERT INTO q VALUES (1, 5, 6);")?;
                let _ = db.exec("UPDATE p SET v = 0 WHERE id = 1;")?;
                let _ = db.exec("ALTER TABLE p ADD COLUMN w INT DEFAULT 7;")?;
                assert!(trig_same_key(db.session.rules.cache.hash_key, key));
                assert!(matches!(
                    db.exec("ALTER TABLE q DROP COLUMN b;"),
                    Err(Error::Unsupported)
                ));
                run_alter_direct(db, "ALTER TABLE q DROP COLUMN b")?;
                assert!(trig_same_key(db.session.rules.cache.hash_key, key));
                let _ = db.exec("UPDATE vw SET v = 9 WHERE id = 1; UPDATE p SET v = 0 WHERE id = 2; INSERT INTO q(id, a) VALUES (2, 8);")?;
                let _ = db.exec("INSERT INTO p(id, v) VALUES (3, 0);")?;
                assert!(trig_same_key(db.session.rules.cache.hash_key, key));
                if let Some(m) = &db.session.rules.cache.unit_idx {
                    assert!(m.len() >= 6);
                } else {
                    return Err(Error::Corrupt.into());
                }
                outs.push(trig_seq_text(db, "SELECT id, v, w FROM p ORDER BY id")?);
                outs.push(trig_seq_text(
                    db,
                    "SELECT tag, count(*) FROM log GROUP BY tag ORDER BY tag",
                )?);
                outs.push(trig_seq_text(db, "SELECT id, a FROM q ORDER BY id")?);
            }
        }
        assert_eq!(outs.len() as u64, 6);
        assert!(outs[0] == outs[3] && outs[1] == outs[4] && outs[2] == outs[5]);
        assert_eq!(&*outs[0], "1|9|7\n2|3|7\n3|0|7\n");
        assert_eq!(&*outs[1], "q|2\nt1|3\nt2|3\nt3|3\nt4|3\nt5|3\nt6|3\n");
        assert_eq!(&*outs[2], "1|5\n2|8\n");
        Ok(())
    }
}
