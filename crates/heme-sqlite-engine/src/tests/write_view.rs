use super::*;

#[test]
fn instead_of_freezes_old_rows_once_and_gives_insert_and_update_distinct_affinity() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(i INTEGER PRIMARY KEY,v TEXT COLLATE NOCASE,n NUMERIC,r REAL);
            CREATE TABLE log(i,v,n,r);
            CREATE VIEW a(k,c,q,f) AS SELECT i,v,n,r FROM t;
            CREATE TRIGGER vi INSTEAD OF INSERT ON a BEGIN
                INSERT INTO log VALUES(NEW.k,NEW.c,NEW.q,NEW.f);
                INSERT INTO t VALUES(NEW.k,NEW.c,NEW.q,NEW.f);
            END;
            CREATE TRIGGER vu INSTEAD OF UPDATE OF c ON a BEGIN
                INSERT INTO log VALUES(OLD.k,NEW.c,NEW.q,NEW.f);
                DELETE FROM t;
            END",
        )?;
        assert_eq!(
            &*write_test_script(
                "INSERT INTO a VALUES('1',2,'3',4), (2,'b',5,6)
            RETURNING typeof(k),typeof(c),typeof(q),typeof(f)"
            )?,
            "text\tinteger\ttext\treal\ninteger\ttext\tinteger\treal\n"
        );
        assert_eq!(
            &*write_test_script(
                "UPDATE a SET c=7,q='8',f=-1 WHERE k='1' OR c='B'
            RETURNING k,typeof(c),typeof(q),typeof(f); SELECT count(*) FROM t"
            )?,
            "1\ttext\tinteger\treal\n2\ttext\tinteger\treal\n0\n"
        );
        assert_eq!(
            &*write_test_script("SELECT i,typeof(v),typeof(n),typeof(r) FROM log ORDER BY rowid")?,
            "1\tinteger\ttext\treal\n2\ttext\tinteger\treal\n1\ttext\tinteger\treal\n2\ttext\tinteger\treal\n"
        );
        assert!(matches!(write_test_script("UPDATE a SET k=1"), Err(_)));
        assert!(matches!(write_test_script("DELETE FROM a"), Err(_)));
        Ok(())
    }
}

#[test]
fn instead_of_reuse_bound_values_early_reset_schema_replacement_rollback_and_ignore() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(i INTEGER PRIMARY KEY,v BLOB); CREATE VIEW a AS SELECT i,v FROM t;
            CREATE TRIGGER vi INSTEAD OF INSERT ON a BEGIN
                SELECT RAISE(IGNORE) WHERE NEW.i=2;
                INSERT INTO t VALUES(NEW.i,NEW.v);
            END",
        )?;
        let mut st =
            db.prepare("INSERT INTO a VALUES(?1,?2),(?1+1,?2),(?1+2,?2) RETURNING i,length(v)")?;
        let run = 'try_1: {
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(2, &OwnedVal::Blob(vec![0, 255, 10])) {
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
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 3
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
                4
            );
            let _ = match db.exec("BEGIN; DROP TRIGGER vi") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(matches!(st.step(db), Err(_)));
            assert!(matches!(st.reset(db), Err(_)));
            let _ = match db.exec("ROLLBACK; SAVEPOINT a") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(7)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            for i in 7u64..10 {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        }) == i as i64
                );
            }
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
                match connection_int(db, "SELECT sum(i) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                28
            );
            let _ = match db.exec("ROLLBACK TO a; RELEASE a; DROP VIEW a") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT sum(i) FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                4
            );
            assert_eq!(
                match connection_int(
                    db,
                    "SELECT count(*) FROM sqlite_schema WHERE type='trigger'"
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                0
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
fn view_changes_can_nest_through_both_trigger_kinds_with_a_single_foreign_key_boundary()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA foreign_keys=ON;
            CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(p INT REFERENCES p ON DELETE CASCADE);
            CREATE TABLE a(id INT); CREATE VIEW v AS SELECT p FROM c; CREATE VIEW w(j) AS SELECT p FROM v;
            CREATE TRIGGER cv INSTEAD OF INSERT ON v BEGIN INSERT INTO c VALUES(new.p); END;
            CREATE TRIGGER cw INSTEAD OF INSERT ON w BEGIN INSERT INTO v VALUES(new.j); END;
            CREATE TRIGGER ad AFTER INSERT ON a BEGIN INSERT INTO w VALUES(new.id); INSERT INTO p VALUES(new.id); END;
            CREATE TRIGGER dw INSTEAD OF DELETE ON w BEGIN DELETE FROM p WHERE id=old.j; END;
            BEGIN; INSERT INTO a VALUES(1),(2)")?;
        assert!(matches!(
            statement_run(db, "INSERT INTO w VALUES(1),(3) RETURNING *"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM c")?, 2);
        assert_eq!(db.exec("DELETE FROM w WHERE j=1 RETURNING j")?.rows, 1);
        assert_eq!(connection_int(db, "SELECT sum(id) FROM p")?, 2);
        let _ = db.exec("COMMIT; VACUUM main")?;
        assert_eq!(connection_int(db, "SELECT sum(j) FROM w")?, 2);
        assert_eq!(db.exec("DELETE FROM w")?.rows, 0);
        assert_eq!(connection_int(db, "SELECT count(*) FROM c")?, 0);
        Ok(())
    }
}

#[test]
fn a_view_has_no_implicit_rowid_table_triggers_upsert_target_or_write_without_an_event()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE t(i INTEGER PRIMARY KEY); CREATE VIEW v AS SELECT i FROM t")?;
        for &sql in [
            "CREATE TRIGGER b BEFORE DELETE ON v BEGIN SELECT 1; END",
            "CREATE TRIGGER a AFTER INSERT ON v BEGIN SELECT 1; END",
            "INSERT INTO v VALUES(1)",
            "UPDATE v SET i=2 WHERE 0",
            "DELETE FROM v RETURNING *",
        ]
        .iter()
        {
            assert!(matches!(prepare_error(db, sql), Some(_)));
        }
        let _ = db.exec(
            "CREATE TRIGGER vi INSTEAD OF INSERT ON v BEGIN INSERT INTO t VALUES(new.i); END",
        )?;
        assert!(matches!(
            prepare_error(db, "INSERT INTO v VALUES(1) ON CONFLICT DO NOTHING"),
            Some(_)
        ));
        assert!(matches!(
            prepare_error(db, "INSERT INTO v VALUES(1) RETURNING rowid"),
            Some(_)
        ));
        let _ = db.exec("INSERT INTO v DEFAULT VALUES; CREATE TRIGGER vd INSTEAD OF DELETE ON v BEGIN SELECT old.rowid; END")?;
        assert!(matches!(prepare_error(db, "DELETE FROM v"), Some(_)));
        assert_eq!(connection_int(db, "SELECT sum(i) FROM t")?, 1);
        Ok(())
    }
}

#[test]
fn fts5_sync_triggers_succeed_under_outer_insert_or_ignore_and_or_replace_while_rejecting_explicit_trigger_policies()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fts_outer_policy.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, body TEXT);
            CREATE VIRTUAL TABLE ft USING fts5(body, content='t', content_rowid='id');
            CREATE TRIGGER t_ai AFTER INSERT ON t BEGIN
                INSERT INTO ft(rowid, body) VALUES(new.id, new.body);
            END;
            CREATE TRIGGER t_ad AFTER DELETE ON t BEGIN
                INSERT INTO ft(ft, rowid, body) VALUES('delete', old.id, old.body);
            END;",
        )?;
        // 1. Outer INSERT OR IGNORE succeeds on new row and ignores duplicate on t.
        let _ = db.exec("INSERT OR IGNORE INTO t VALUES(1, 'alpha')")?;
        let _ = db.exec("INSERT OR IGNORE INTO t VALUES(1, 'beta')")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM ft_docsize")?, 1);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM ft WHERE ft MATCH 'alpha'")?,
            1
        );
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM ft WHERE ft MATCH 'beta'")?,
            0
        );
        // 2. Outer INSERT OR REPLACE succeeds on new row, and on existing row with recursive_triggers=ON.
        let _ = db.exec("INSERT OR REPLACE INTO t VALUES(2, 'gamma')")?;
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM ft WHERE ft MATCH 'gamma'")?,
            1
        );
        let _ = db.exec("PRAGMA recursive_triggers = ON")?;
        let _ = db.exec("INSERT OR REPLACE INTO t VALUES(1, 'delta')")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM ft_docsize")?, 2);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM ft WHERE ft MATCH 'alpha'")?,
            0
        );
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM ft WHERE ft MATCH 'delta'")?,
            1
        );
        // 3. With recursive_triggers=OFF (AFTER DELETE skipped), duplicate rowid in ft fails Constraint cleanly.
        let _ = db.exec("PRAGMA recursive_triggers = OFF")?;
        assert!(matches!(
            db.exec("INSERT OR REPLACE INTO t VALUES(1, 'epsilon')"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM ft_docsize")?, 2);
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM ft WHERE ft MATCH 'delta'")?,
            1
        );
        assert_eq!(
            connection_int(db, "SELECT count(*) FROM ft WHERE ft MATCH 'epsilon'")?,
            0
        );
        // 4. An explicit OR REPLACE/OR IGNORE written on the trigger step itself still fails Unsupported.
        let _ = db.exec(
            "CREATE TABLE bad_src(id INTEGER PRIMARY KEY, body TEXT);
            CREATE TRIGGER bs_ai AFTER INSERT ON bad_src BEGIN
                INSERT OR REPLACE INTO ft(rowid, body) VALUES(new.id, new.body);
            END;",
        )?;
        assert!(matches!(
            db.exec("INSERT INTO bad_src VALUES(3, 'zeta')"),
            Err(Error::Unsupported)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM ft_docsize")?, 2);
        Ok(())
    }
}
