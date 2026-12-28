use super::*;

#[test]
fn outer_insert_policy_reaches_the_trigger_and_retains_the_correct_prefix_on_reset() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(i INTEGER PRIMARY KEY); CREATE TABLE log(i INTEGER UNIQUE);
            CREATE TRIGGER side AFTER INSERT ON t BEGIN INSERT OR IGNORE INTO log VALUES(NEW.i); END")?;
        for &action in ["FAIL", "ROLLBACK", "ABORT"].iter() {
            let mut st = db.prepare(&Str::from(format!(
                "INSERT OR {action} INTO t VALUES(1),(?1),(3) RETURNING i"
            )))?;
            let run = 'try_1: {
                match st.bind(1, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                let _ = match db.exec(
                    "INSERT INTO log VALUES(2); BEGIN; INSERT INTO t VALUES(9); SAVEPOINT inner1",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                assert!(matches!(st.step(db), Err(Error::Constraint)));
                assert!(matches!(st.step(db), Err(Error::Constraint)));
                assert!(matches!(st.reset(db), Err(Error::Constraint)));
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                if action == "ROLLBACK" {
                    assert!(matches!(db.exec("COMMIT"), Err(Error::Transaction)));
                    assert_eq!(
                        match connection_int(db, "SELECT count(*) FROM t") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        0
                    );
                    assert_eq!(
                        match connection_int(db, "SELECT sum(i) FROM log") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        2
                    );
                } else {
                    let _ = match db.exec("RELEASE inner1; COMMIT") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    let total: i64 = if action == "FAIL" { 12 } else { 9 };
                    assert_eq!(
                        match connection_int(db, "SELECT sum(i) FROM t") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        total
                    );
                    let logged: i64 = if action == "FAIL" { 12 } else { 11 };
                    assert_eq!(
                        match connection_int(db, "SELECT sum(i) FROM log") {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        },
                        logged
                    );
                }
                let _ = match db.exec("DELETE FROM t; DELETE FROM log") {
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
                        }) == 1
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                assert_eq!(
                    match connection_int(db, "SELECT sum(i) FROM t") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    6
                );
                let _ = match db.exec("DELETE FROM t; DELETE FROM log") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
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

#[test]
fn fail_and_rollback_on_update_distinguish_ordinary_conflicts_from_mandatory_aborts() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA foreign_keys=ON; CREATE TABLE p(i INTEGER PRIMARY KEY); INSERT INTO p VALUES(1),(2),(3);
            CREATE TABLE t(i INTEGER PRIMARY KEY,x INT NOT NULL UNIQUE CHECK(x>0),k INT REFERENCES p) STRICT;
            INSERT INTO t VALUES(1,10,1),(2,20,2),(3,30,3)")?;
        for &policy in ["FAIL", "ROLLBACK"].iter() {
            let _ = db.exec("BEGIN; UPDATE t SET x=31 WHERE i=3")?;
            assert!(matches!(
                statement_run(
                    db,
                    &Str::from(format!("UPDATE OR {policy} t SET i='text' WHERE i=2"))
                ),
                Err(Error::Mismatch)
            ));
            assert_eq!(connection_int(db, "SELECT sum(x) FROM t")?, 61);
            for &bad in ["x='text'", "k=4"].iter() {
                assert!(matches!(
                    statement_run(
                        db,
                        &Str::from(format!("UPDATE OR {policy} t SET {bad} WHERE i=2"))
                    ),
                    Err(Error::Constraint)
                ));
                assert_eq!(connection_int(db, "SELECT sum(x) FROM t")?, 61);
            }
            assert!(matches!(
                statement_run(
                    db,
                    &Str::from(format!(
                        "UPDATE OR {policy} t SET x=7 WHERE i<3 RETURNING x"
                    ))
                ),
                Err(Error::Constraint)
            ));
            if policy == "FAIL" {
                assert_eq!(connection_int(db, "SELECT sum(x) FROM t")?, 58);
                let _ = db.exec("ROLLBACK")?;
            } else {
                assert!(matches!(db.exec("COMMIT"), Err(Error::Transaction)));
            }
            assert_eq!(connection_int(db, "SELECT sum(x) FROM t")?, 60);
        }
        Ok(())
    }
}

#[test]
fn do_nothing_bypasses_fail_but_do_update_keeps_mandatory_abort() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(i INTEGER PRIMARY KEY,x INT UNIQUE NOT NULL); INSERT INTO t VALUES(1,1)")?;
        let _ = db.exec("INSERT OR FAIL INTO t VALUES(1,42),(2,2) ON CONFLICT(i) DO NOTHING")?;
        let _ = db.exec("INSERT OR ROLLBACK INTO t VALUES(1,42) ON CONFLICT(i) DO UPDATE SET x=excluded.x WHERE 0")?;
        assert!(matches!(
            db.exec(
                "INSERT OR FAIL INTO t VALUES(3,3),(1,2) ON CONFLICT(i) DO UPDATE SET x=excluded.x"
            ),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT sum(x) FROM t")?, 3);
        assert!(matches!(
            db.exec("INSERT OR FAIL INTO t VALUES(3,3),(1,NULL) ON CONFLICT DO NOTHING"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT sum(x) FROM t")?, 6);
        Ok(())
    }
}

#[test]
fn a_malformed_values_tail_cannot_publish_or_roll_back_earlier_work_before_syntax_checking()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(i INTEGER PRIMARY KEY); BEGIN")?;
        for &clause in ["OR FAIL", "OR ROLLBACK", ""].iter() {
            let _ = db.exec(&Str::from(format!("INSERT {clause} INTO t VALUES(9)")))?;
            for &tail in ["(3,4)", "(3+)", "(abs())", "(3),", "(unknown)"].iter() {
                assert!(matches!(
                    db.exec(&Str::from(format!(
                        "INSERT {clause} INTO t VALUES(1),(2),(9),{tail}"
                    ))),
                    Err(_)
                ));
                assert_eq!(connection_int(db, "SELECT sum(i) FROM t")?, 9);
            }
            let _ = db.exec("DELETE FROM t")?;
            if clause == "OR ROLLBACK" {
                let _ = db.exec(
                    "CREATE TRIGGER x BEFORE INSERT ON t WHEN NEW.i=2
                    BEGIN SELECT RAISE(FAIL,'bad'); END",
                )?;
            }
        }
        let _ = db.exec("COMMIT")?;
        Ok(())
    }
}

#[test]
fn update_or_replace_follows_the_original_locators_not_the_old_row_images() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(i INTEGER PRIMARY KEY, u INT UNIQUE, n INT NOT NULL DEFAULT 7 CHECK(n>0));
            INSERT INTO t VALUES(1,10,1),(2,20,2),(3,30,3),(4,40,4)")?;
        let mut st = db.prepare("UPDATE OR REPLACE t SET i=i+1,n=?1 RETURNING i,u,n")?;
        let run = 'try_2: {
            match st.bind(1, &OwnedVal::Int(-1)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(matches!(st.step(db), Err(Error::Constraint)));
            assert!(matches!(st.reset(db), Err(Error::Constraint)));
            match st.clear_bindings() {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match db.exec("SAVEPOINT s") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            for i in 2u64..6 {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) == i as i64
                );
                assert!(
                    (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 10
                        && (match test_integer(&st, 2) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) == 7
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
            assert_eq!(
                match connection_int(db, "SELECT sum(i) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
                5
            );
            let _ = match db.exec("ROLLBACK TO s; RELEASE s; UPDATE OR REPLACE t SET u=u+10") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT sum(i) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
                4
            );
            assert_eq!(
                match connection_int(db, "SELECT sum(u) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
                60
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
fn update_or_replace_deletes_every_distinct_victim_including_nested_actions() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA foreign_keys=ON; PRAGMA recursive_triggers=ON;
            CREATE TABLE t(i INTEGER PRIMARY KEY,u TEXT COLLATE NOCASE UNIQUE,k INT UNIQUE);
            CREATE TABLE c(r INT REFERENCES t ON DELETE CASCADE ON UPDATE CASCADE);
            CREATE TABLE d(i); CREATE TABLE x(u);
            INSERT INTO t VALUES(1,'a',1),(2,'b',2),(3,'c',3),(4,'d',4);
            INSERT INTO c VALUES(1),(2),(3),(4);
            CREATE TRIGGER audit AFTER DELETE ON t BEGIN INSERT INTO d VALUES(OLD.i); END;
            CREATE TRIGGER fire AFTER INSERT ON x BEGIN
              UPDATE OR REPLACE t SET i=2,u=NEW.u,k=4 WHERE i=1;
            END",
        )?;
        let _ = db.exec("INSERT OR IGNORE INTO x VALUES('C')")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 4);
        let _ = db.exec("INSERT INTO x VALUES('C')")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 1);
        assert_eq!(
            connection_int(db, "SELECT i FROM t WHERE u='c' AND k=4")?,
            2
        );
        assert_eq!(connection_int(db, "SELECT sum(r) FROM c")?, 2);
        assert_eq!(connection_int(db, "SELECT sum(i) FROM d")?, 9);
        Ok(())
    }
}

#[test]
fn a_replace_victim_can_cascade_through_its_own_table_roll_back_and_reuse_the_statement()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA foreign_keys=ON; PRAGMA recursive_triggers=ON;
            CREATE TABLE t(i INTEGER PRIMARY KEY,u INT UNIQUE,p INT REFERENCES t ON DELETE CASCADE);
            INSERT INTO t VALUES(1,10,NULL),(2,20,NULL),(3,30,2),(4,40,3);
            CREATE TRIGGER u AFTER UPDATE OF p ON t BEGIN SELECT RAISE(ABORT,'unexpected'); END",
        )?;
        let mut st = db.prepare("UPDATE OR REPLACE t SET u=?1 WHERE i=1 RETURNING i,u")?;
        let run = 'try_3: {
            let _ = match db.exec("SAVEPOINT s") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == 1
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }) == 20
            );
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
                match connection_int(db, "SELECT sum(i) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                1
            );
            let _ = match db.exec("ROLLBACK TO s; RELEASE s") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT sum(i) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                10
            );
            match st.bind(1, &OwnedVal::Int(99)) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }) == 99
            );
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
                match connection_int(db, "SELECT sum(u) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                189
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
fn a_self_cascade_can_remove_the_proposed_update_row_before_returning() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA foreign_keys=ON; CREATE TABLE t(i INTEGER PRIMARY KEY,u UNIQUE,p REFERENCES t ON DELETE CASCADE);
            INSERT INTO t VALUES(2,20,NULL),(1,10,2),(3,30,2),(4,40,NULL)")?;
        let mut st = db.prepare("UPDATE OR REPLACE t SET u=20 WHERE i=1 RETURNING i")?;
        let run = 'try_4: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(
                match connection_int(db, "SELECT sum(i) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                },
                4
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
fn a_recursive_delete_program_reserves_the_update_position_even_before_when() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA foreign_keys=ON; PRAGMA recursive_triggers=ON;
            CREATE TABLE t(i INTEGER PRIMARY KEY,u UNIQUE,p INT DEFAULT 4 REFERENCES t ON DELETE SET DEFAULT);
            INSERT INTO t VALUES(1,10,NULL),(2,20,NULL),(3,30,2),(4,40,NULL);
            CREATE TRIGGER d AFTER DELETE ON t WHEN OLD.i=9 BEGIN DELETE FROM t WHERE i=4; END")?;
        assert!(matches!(
            db.exec("UPDATE OR REPLACE t SET u=20 WHERE i=1"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT sum(i) FROM t")?, 10);
        assert_eq!(connection_int(db, "SELECT p FROM t WHERE i=3")?, 2);
        let _ = db.exec("PRAGMA recursive_triggers=OFF; UPDATE OR REPLACE t SET u=20 WHERE i=1")?;
        assert_eq!(connection_int(db, "SELECT p FROM t WHERE i=3")?, 4);
        assert_eq!(connection_int(db, "SELECT sum(i) FROM t")?, 8);
        Ok(())
    }
}

#[test]
fn replace_never_chases_a_new_conflict_on_an_already_arbitrated_key() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA recursive_triggers=ON; CREATE TABLE t(i INTEGER PRIMARY KEY,u UNIQUE);
            INSERT INTO t VALUES(1,1),(2,2),(3,3);
            CREATE TRIGGER d AFTER DELETE ON t WHEN OLD.i=2 BEGIN INSERT INTO t VALUES(5,2); END",
        )?;
        assert!(matches!(
            db.exec("INSERT OR REPLACE INTO t VALUES(1,2)"),
            Err(Error::Constraint)
        ));
        assert!(matches!(
            db.exec("UPDATE OR REPLACE t SET u=2 WHERE i=1"),
            Err(Error::Constraint)
        ));
        let _ = db.exec(
            "DROP TRIGGER d; CREATE TRIGGER d AFTER DELETE ON t BEGIN DELETE FROM t WHERE i=3; END",
        )?;
        assert!(matches!(
            db.exec("UPDATE OR REPLACE t SET u=2 WHERE i=1"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT sum(i) FROM t")?, 6);
        let _ = db.exec("PRAGMA recursive_triggers=OFF; UPDATE OR REPLACE t SET u=2 WHERE i=1")?;
        assert_eq!(connection_int(db, "SELECT sum(i) FROM t")?, 4);
        Ok(())
    }
}

#[test]
fn update_or_replace_cannot_consume_a_missing_or_misdirected_victim() -> TestResult {
    for &missing in [false, true].iter() {
        let tmp = TempDir::with_prefix("update-victim")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        assert_eq!(
            &*mt_run(
                dir,
                "CREATE TABLE t(id INTEGER PRIMARY KEY,k INT UNIQUE); INSERT INTO t VALUES(1,10),(2,20),(3,30)"
            )?,
            ""
        );
        if missing {
            mt_break(dir, 10, 1, None)?;
        } else {
            mt_break(dir, 10, 1, Some((10, 2)))?;
        }
        assert!(matches!(
            mt_fails(
                dir,
                "UPDATE OR REPLACE t SET id=2,k=10 WHERE id=3 RETURNING id"
            )?,
            Error::Corrupt
        ));
        assert_eq!(ss_t_out(dir)?, 0);
        assert_eq!(
            &*mt_run(dir, "SELECT id,k FROM t ORDER BY id")?,
            "1\t10\n2\t20\n3\t30\n"
        );
    }
    Ok(())
}

#[test]
fn not_null_decisions_precede_ordinary_strict_checks_regardless_of_column_order() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &cols in ["a INT,b INT NOT NULL", "b INT NOT NULL,a INT"].iter() {
            let _ = db.exec(&Str::from(format!(
                "CREATE TABLE t({cols}) STRICT; INSERT INTO t(a,b) VALUES(1,1)"
            )))?;
            let _ = db.exec("INSERT OR IGNORE INTO t(a,b) VALUES(2,2),('bad',NULL)")?;
            assert!(
                statement_run(db, "UPDATE OR IGNORE t SET a='bad',b=NULL RETURNING a")?
                    == StepResult::Done
            );
            assert_eq!(connection_int(db, "SELECT sum(a) FROM t")?, 3);
            let _ = db.exec("BEGIN")?;
            assert!(matches!(
                db.exec("INSERT OR FAIL INTO t(a,b) VALUES(3,3),('bad',NULL)"),
                Err(Error::Constraint)
            ));
            assert_eq!(connection_int(db, "SELECT sum(a) FROM t")?, 6);
            assert!(matches!(
                db.exec("UPDATE OR ROLLBACK t SET a='bad',b=NULL"),
                Err(Error::Constraint)
            ));
            assert!(matches!(db.exec("COMMIT"), Err(Error::Transaction)));
            assert_eq!(connection_int(db, "SELECT sum(a) FROM t")?, 3);
            assert!(matches!(
                db.exec("INSERT OR IGNORE INTO t(a,b) VALUES('bad',1)"),
                Err(Error::Constraint)
            ));
            let _ = db.exec("DROP TABLE t")?;
        }
        Ok(())
    }
}

#[test]
fn a_matching_before_program_needs_a_typed_new_row_even_if_its_when_never_fires() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(b INT NOT NULL,a INT,c INT) STRICT; INSERT INTO t VALUES(1,2,3);
            CREATE TRIGGER ins BEFORE INSERT ON t BEGIN SELECT RAISE(IGNORE); END;
            CREATE TRIGGER upd BEFORE UPDATE OF c ON t WHEN 0 BEGIN SELECT NEW.c; END",
        )?;
        let _ = db.exec("BEGIN; UPDATE OR IGNORE t SET a='bad',b=NULL")?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(1,'bad',3)"),
            Err(Error::Constraint)
        ));
        assert!(matches!(
            db.exec("UPDATE OR ROLLBACK t SET b=NULL,c='bad'"),
            Err(Error::Constraint)
        ));
        let _ = db.exec("COMMIT")?;
        assert_eq!(connection_int(db, "SELECT sum(c) FROM t")?, 3);
        Ok(())
    }
}
