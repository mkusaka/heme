use super::*;

#[test]
fn add_column_keeps_old_records_short_applies_affinity_and_invalidates_prepared_projection()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY,a INT); INSERT INTO t VALUES(4,2),(8,5)",
        )?;
        let old = fs::read("/db")?;
        assert_eq!(&*write_test_script("ALTER TABLE t ADD COLUMN z INT")?, "");
        assert_eq!(
            &*write_test_script("ALTER TABLE main.t ADD n INTEGER NOT NULL DEFAULT '07'")?,
            ""
        );
        let current = fs::read("/db")?;
        assert!(&(&old)[512..old.len()] == &(&current)[512..current.len()]);
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut st = db.prepare("SELECT * FROM t WHERE id=?1")?;
        let run = 'try_1: {
            match st.bind(1, &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert_eq!(st.column_count(), 4);
            let _ = match db.exec("BEGIN; UPDATE t SET a=a+1 WHERE id=8;SAVEPOINT a") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match statement_run(
                    db,
                    "ALTER TABLE t ADD b BLOB DEFAULT X'AB00' CHECK(b IS NOT NULL)"
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Done
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
            );
            assert!(
                st.column_count() == 5
                    && (match test_integer(&st, 3) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 7
            );
            assert!(blob_is(
                match st.column(4) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                &[171, 0]
            ));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let _ = match db.exec("UPDATE t SET a=9;ROLLBACK TO a;RELEASE a;COMMIT") {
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
                st.column_count() == 4
                    && (match test_integer(&st, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 2
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(8)) {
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
                    }) == 6
            );
            assert_eq!(
                match test_integer(&st, 3) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                7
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
fn add_column_empty_exceptions_and_existing_row_validation_never_commit_partial_edits() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(a INT) STRICT;ALTER TABLE t ADD b TEXT NOT NULL;BEGIN;INSERT INTO t VALUES(2,'x')")?;
        let before = db.session.layout;
        for &part in [
            "a INT",
            "c INT UNIQUE",
            "d INT PRIMARY KEY",
            "e INT NOT NULL",
            "f INT NOT NULL DEFAULT NULL",
            "g INT NOT NULL DEFAULT 'a'",
            "h INT DEFAULT 5 CHECK(h<a)",
            "i INT CHECK(unknown>0)",
            "j",
            "x TEXT DEFAULT x'abc'",
            "y INT DEFAULT (1+2)",
            "z INT DEFAULT -(1)",
            "z1 INT, z2 INT",
            "rowid INT",
            "[OID] INT",
            "_ROWID_ INT",
            "bad DEFERRABLE INT",
            "other TEXT DEFAULT CURRENT_TIME",
        ]
        .iter()
        {
            assert!(matches!(
                statement_run(db, &Str::from(format!("ALTER TABLE t ADD COLUMN {part}"))),
                Err(_)
            ));
        }
        assert!(db.session.layout == before);
        let _ = db.exec(
            "ALTER TABLE t ADD COLUMN f INT NOT NULL DEFAULT 7 CHECK(f>a);UPDATE t SET a=3;COMMIT",
        )?;
        assert_eq!(connection_int(db, "SELECT a+f FROM t")?, 10);
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(10,'c',9)"),
            Err(Error::Constraint)
        ));
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 1);
        Ok(())
    }
}

#[test]
fn t_3_55_alter_check_and_column_nullability_rebind_rules_and_validate_pending_rows() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(a,b); BEGIN;INSERT INTO t VALUES(1,NULL),(2,2);ALTER TABLE t ADD CHECK(a+b>0)")?;
        assert!(matches!(
            db.exec("ALTER TABLE t ADD CONSTRAINT c CHECK(a <> b)"),
            Err(Error::Constraint)
        ));
        assert!(matches!(
            db.exec("ALTER TABLE t ALTER b SET NOT NULL"),
            Err(Error::Constraint)
        ));
        let _ = db.exec("UPDATE t SET b=a+1")?;
        let mut ddl = db.prepare("ALTER TABLE t ADD CONSTRAINT c CHECK(a <> b)")?;
        let run = 'try_2: {
            assert_eq!(ddl.column_count(), 1);
            assert!(
                match ddl.column_name(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                } == b"sqlite_fail('constraint c already exists', 1)"
            );
            assert!(
                (match ddl.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            match ddl.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(matches!(ddl.step(db), Err(Error::Sql(_))));
            assert!(matches!(ddl.reset(db), Err(Error::Sql(_))));
            Ok(())
        };
        checked_finish(ddl, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let _ = db.exec("ALTER TABLE t ALTER b SET NOT NULL")?;
        for &row in ["(1,NULL)", "(2,2)", "(-1,1)"].iter() {
            assert!(matches!(
                db.exec(&Str::from(format!("INSERT INTO t VALUES{row}"))),
                Err(Error::Constraint)
            ));
        }
        assert!(matches!(
            db.exec("ALTER TABLE t DROP CONSTRAINT unknown"),
            Err(_)
        ));
        let _ = db.exec("ALTER TABLE t ALTER COLUMN b DROP NOT NULL;ALTER TABLE t DROP CONSTRAINT c;INSERT INTO t VALUES(1,NULL),(2,2);COMMIT")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 4);
        assert_eq!(
            connection_int(
                db,
                "SELECT count(*) FROM sqlite_schema WHERE sql='CREATE TABLE t(a,b, CHECK(a+b>0))'"
            )?,
            1
        );
        Ok(())
    }
}

#[test]
fn drop_column_preserves_rowids_implicit_indexes_and_clustered_composite_primary_order()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for &tail in ["", " WITHOUT ROWID"].iter() {
            let _ = write_test_script(&Str::from(format!(
                "CREATE TABLE t(first TEXT,a INT,mid BLOB,b TEXT UNIQUE,last INT, PRIMARY KEY(b DESC,a)){tail}; CREATE INDEX j ON t(a,b); INSERT INTO t VALUES('hi',1,NULL,'a',3),('bye',2,x'02','b',4)"
            )))?;
            if tail.is_empty() {
                let _ = write_test_script("UPDATE t SET rowid=rowid+100")?;
            }
            assert_eq!(
                &*write_test_script(
                    "ALTER TABLE t ADD e INT DEFAULT 7;BEGIN; UPDATE t SET e=8 WHERE a=1; SAVEPOINT s;ALTER TABLE t DROP mid;SELECT * FROM t ORDER BY a;ROLLBACK TO s;SELECT last FROM t ORDER BY a;RELEASE s;COMMIT"
                )?,
                "hi\t1\ta\t3\t8\nbye\t2\tb\t4\t7\n3\n4\n"
            );
            assert_eq!(
                &*write_test_script(
                    "ALTER TABLE t DROP COLUMN first;ALTER TABLE t DROP last; ALTER TABLE t DROP mid;ALTER TABLE t DROP e;SELECT a,b FROM t INDEXED BY j ORDER BY a"
                )?,
                "1\ta\n2\tb\n"
            );
            if tail.is_empty() {
                assert_eq!(
                    &*write_test_script("SELECT rowid FROM t ORDER BY a")?,
                    "101\n102\n"
                );
            }
            assert!(matches!(
                write_test_script("INSERT INTO t VALUES(3,'b')"),
                Err(Error::Constraint)
            ));
            assert_eq!(
                &*write_test_script("INSERT INTO t VALUES(3,'c');DROP TABLE t")?,
                ""
            );
        }
        assert_eq!(
            &*write_test_script(
                "CREATE TABLE t(x TEXT,k INTEGER PRIMARY KEY,y INT);INSERT INTO t VALUES('x',-72,4);ALTER TABLE t DROP x;SELECT rowid,k,y FROM t"
            )?,
            "-72\t-72\t4\n"
        );
        Ok(())
    }
}

#[test]
fn drop_column_checks_the_projected_catalog_for_dependencies_even_without_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY,v INT,x,y,z,k UNIQUE, CHECK(z>0)); CREATE VIEW vw AS SELECT v FROM t; CREATE INDEX ix ON t(y);CREATE TABLE one(a)")?;
        let before = db.session.layout;
        for &col in ["v", "y", "z", "id", "k", "missing"].iter() {
            assert!(matches!(
                statement_run(db, &Str::from(format!("ALTER TABLE t DROP COLUMN {col}"))),
                Err(_)
            ));
        }
        assert!(matches!(
            statement_run(db, "ALTER TABLE one DROP a"),
            Err(_)
        ));
        assert!(db.session.layout == before);
        let _ = db.exec("ALTER TABLE t DROP x;INSERT INTO t VALUES(4,9,1,2,3)")?;
        assert_eq!(connection_int(db, "SELECT v FROM vw")?, 9);
        let _ = db.exec("DROP VIEW vw;ALTER TABLE t DROP v;UPDATE t SET z=4")?;
        assert_eq!(
            connection_int(db, "SELECT z FROM t INDEXED BY ix WHERE y=1")?,
            4
        );
        Ok(())
    }
}

#[test]
fn constraint_source_spans_skip_comments_literals_and_named_siblings() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(a,b int CONSTRAINT n NOT NULL ON CONFLICT ABORT  default 1, /*same*/ CONSTRAINT k CHECK(a!='k'))",
        )?;
        let _ = write_test_script(
            "ALTER TABLE t DROP CONSTRAINT n; ALTER TABLE t ADD [new] REAL DEFAULT 2.5;ALTER TABLE t ALTER b SET NOT NULL",
        )?;
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema")?,
            "CREATE TABLE t(a,b int default 1 NOT NULL, [new] REAL DEFAULT 2.5, /*same*/ CONSTRAINT k CHECK(a!='k'))\n"
        );
        assert_eq!(
            &*write_test_script(
                "ALTER TABLE t DROP CONSTRAINT K;ALTER TABLE t ALTER b DROP NOT NULL;SELECT sql FROM sqlite_schema"
            )?,
            "CREATE TABLE t(a,b int default 1, [new] REAL DEFAULT 2.5)\n"
        );
        Ok(())
    }
}

#[test]
fn alter_literal_defaults_distinguish_bare_names_strings_null_and_clock_expressions() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(a);INSERT INTO t VALUES(2);ALTER TABLE t ADD z TEXT DEFAULT word;ALTER TABLE t ADD q TEXT DEFAULT 'NULL';ALTER TABLE t ADD b INTEGER DEFAULT TRUE;INSERT INTO t(a) VALUES(3)",
        )?;
        assert_eq!(
            &*write_test_script("SELECT a,z,q,b FROM t ORDER BY a")?,
            "2\tword\tNULL\t1\n3\tword\tNULL\t1\n"
        );
        for &bad in [
            "ADD z1 DEFERRABLE INT",
            "ADD rowid TEXT",
            "ADD x DEFAULT (word)",
            "ADD x DEFAULT CURRENT_DATE",
            "ADD x DEFAULT (1+2)",
            "ADD x DEFAULT (x'abc')",
        ]
        .iter()
        {
            assert!(matches!(
                write_test_script(&Str::from(format!("ALTER TABLE t {bad}"))),
                Err(_)
            ));
        }
        Ok(())
    }
}

pub fn run_alter_direct(db: &mut Database, sql: &str) -> Result<(), Error> {
    fresh_catalog(&mut db.session)?;
    prepare_names(&mut db.session, sql)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let lines = catalog_lines(cat)?;
    let mut delta = plan_alter(cat, &lines, sql)?;
    delta.stamp = db.session.layout;
    execute_delta(&mut db.session, delta)
}

#[test]
fn drop_column_validates_trigger_guards_and_bodies_and_rename_fails_closed_with_triggers()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db-trig-drop", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE t(a INT, b INT, c INT, d INT); CREATE TABLE other(x INT); CREATE TABLE t_sel(a INT, b INT); CREATE TABLE log(x INT); CREATE TRIGGER tr_new AFTER INSERT ON t BEGIN INSERT INTO log VALUES(NEW.a); END; CREATE TRIGGER tr_when AFTER DELETE ON t WHEN OLD.b > 0 BEGIN INSERT INTO log VALUES(1); END; CREATE TRIGGER tr_sel AFTER INSERT ON other BEGIN INSERT INTO log SELECT a FROM t_sel; END")?;
            // schema_edit still conservatively refuses non-ADD ALTER TABLE with triggers.
            assert!(matches!(
                db.exec("ALTER TABLE t DROP COLUMN c"),
                Err(Error::Unsupported)
            ));
            let before = db.session.layout;
            let old = fs::read("/db-trig-drop")?;
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE t DROP COLUMN a"),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE t DROP COLUMN b"),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE t_sel DROP COLUMN a"),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE t RENAME COLUMN a TO a2"),
                Err(Error::Unsupported)
            ));
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE t RENAME TO t2"),
                Err(Error::Unsupported)
            ));
            assert!(db.session.layout == before);
            let current = fs::read("/db-trig-drop")?;
            assert!(&old == &current);
            run_alter_direct(db, "ALTER TABLE t DROP COLUMN c")?;
            run_alter_direct(db, "ALTER TABLE t_sel DROP COLUMN b")?;
            let _ =
                db.exec("INSERT INTO t(a, b, d) VALUES(11, 22, 33); DELETE FROM t WHERE a = 11")?;
            assert_eq!(connection_int(db, "SELECT sum(x) FROM log")?, 12);
        }
        {
            let db = Database::open_writer("/db-trig-clauses", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE u(a INT, b INT, c INT); CREATE TABLE s(x INT, y INT); CREATE TRIGGER tr_u AFTER INSERT ON s WHEN NEW.x > 0 BEGIN UPDATE u SET c = 1 WHERE a = NEW.x; END; CREATE TRIGGER tr_d AFTER INSERT ON s BEGIN DELETE FROM u WHERE b = NEW.x; END; CREATE TABLE r(a INT, b INT); CREATE TRIGGER tr_r AFTER INSERT ON r BEGIN SELECT RAISE(ABORT, 'bad') WHERE NEW.a > 0; END")?;
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE u DROP COLUMN a"),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE u DROP COLUMN b"),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE s DROP COLUMN x"),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE r DROP COLUMN a"),
                Err(Error::NotFound)
            ));
            run_alter_direct(db, "ALTER TABLE s DROP COLUMN y")?;
            run_alter_direct(db, "ALTER TABLE r DROP COLUMN b")?;
        }
        {
            let db = Database::open_writer("/db-trig-view", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE vt(a INT, b INT, c INT); CREATE TABLE vlog(x INT); CREATE VIEW vv AS SELECT a, b FROM vt; CREATE TRIGGER tr_v INSTEAD OF INSERT ON vv BEGIN INSERT INTO vlog VALUES(NEW.a); END")?;
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE vt DROP COLUMN a"),
                Err(Error::NotFound)
            ));
            run_alter_direct(db, "ALTER TABLE vt DROP COLUMN c")?;
            let _ = db.exec("INSERT INTO vv(a, b) VALUES(42, 7)")?;
            assert_eq!(connection_int(db, "SELECT x FROM vlog")?, 42);
        }
        {
            let db = Database::open_writer("/db-trig-broken", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE p(a INT, b INT); CREATE TABLE q(x INT); CREATE TRIGGER tr_bad AFTER INSERT ON q BEGIN INSERT INTO p VALUES(NEW.missing, 1); END")?;
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE p DROP COLUMN b"),
                Err(Error::NotFound)
            ));
        }
        {
            let db = Database::open_writer("/db-trig-missing-tbl", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE p(a INT, b INT); CREATE TABLE q(x INT); CREATE TRIGGER tr_gone AFTER INSERT ON q BEGIN SELECT x FROM missing_tbl; END")?;
            assert!(matches!(
                run_alter_direct(db, "ALTER TABLE p DROP COLUMN b"),
                Err(Error::NotFound)
            ));
            Ok(())
        }
    }
}

#[test]
fn execute_delta_rejects_empty_edits_with_non_metadata_rewrite() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-empty-delta", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(a INT)")?;
        let stamp = db.session.layout;
        execute_delta(
            &mut db.session,
            SchemaDelta {
                stamp,
                edits: Vec::new(),
                rewrite: RowRewrite::Metadata,
                alter: None,
            },
        )?;
        assert!(db.session.layout == stamp);
        assert!(matches!(
            execute_delta(
                &mut db.session,
                SchemaDelta {
                    stamp,
                    edits: Vec::new(),
                    rewrite: RowRewrite::Validate(TableId { raw: 0 }),
                    alter: None
                }
            ),
            Err(Error::Corrupt)
        ));
        assert!(db.session.layout == stamp);
        assert!(matches!(
            execute_delta(
                &mut db.session,
                SchemaDelta {
                    stamp,
                    edits: Vec::new(),
                    rewrite: RowRewrite::Rebuild(TableId { raw: 0 }, Vec::new()),
                    alter: None
                }
            ),
            Err(Error::Corrupt)
        ));
        assert!(db.session.layout == stamp);
        Ok(())
    }
}

#[test]
fn drop_not_null_and_set_not_null_remove_all_duplicate_not_null_rules() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(a INT NOT NULL NOT NULL NOT NULL);CREATE TABLE s(a INT NOT NULL NOT NULL, b INT NOT NULL);CREATE TABLE u(a INT NOT NULL   /* dup */ NOT NULL DEFAULT 7, b INT);CREATE TABLE v(a INT CONSTRAINT n1 NOT NULL ON CONFLICT ABORT DEFAULT 3 NOT NULL);CREATE TABLE w(a INT NOT NULL NOT NULL)",
        )?;
        let _ = write_test_script(
            "ALTER TABLE t ALTER COLUMN a DROP NOT NULL;ALTER TABLE s ALTER COLUMN a DROP NOT NULL;ALTER TABLE u ALTER COLUMN a DROP NOT NULL",
        )?;
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema WHERE name='t'")?,
            "CREATE TABLE t(a INT)\n"
        );
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema WHERE name='s'")?,
            "CREATE TABLE s(a INT, b INT NOT NULL)\n"
        );
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema WHERE name='u'")?,
            "CREATE TABLE u(a INT DEFAULT 7, b INT)\n"
        );
        let _ = write_test_script(
            "INSERT INTO t VALUES(NULL);INSERT INTO s VALUES(NULL, 1);INSERT INTO u VALUES(NULL, 2)",
        )?;
        assert!(matches!(
            write_test_script("INSERT INTO s VALUES(1, NULL)"),
            Err(Error::Constraint)
        ));
        let _ = write_test_script(
            "ALTER TABLE v ALTER COLUMN a SET NOT NULL;ALTER TABLE w ALTER COLUMN a SET NOT NULL ON CONFLICT ABORT",
        )?;
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema WHERE name='v'")?,
            "CREATE TABLE v(a INT DEFAULT 3 NOT NULL)\n"
        );
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema WHERE name='w'")?,
            "CREATE TABLE w(a INT NOT NULL ON CONFLICT ABORT)\n"
        );
        assert!(matches!(
            write_test_script("INSERT INTO v VALUES(NULL)"),
            Err(Error::Constraint)
        ));
        assert!(matches!(
            write_test_script("INSERT INTO w VALUES(NULL)"),
            Err(Error::Constraint)
        ));
        let _ = write_test_script(
            "ALTER TABLE v ALTER COLUMN a DROP NOT NULL;ALTER TABLE w ALTER COLUMN a DROP NOT NULL;INSERT INTO v VALUES(NULL);INSERT INTO w VALUES(NULL)",
        )?;
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema WHERE name='v'")?,
            "CREATE TABLE v(a INT DEFAULT 3)\n"
        );
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema WHERE name='w'")?,
            "CREATE TABLE w(a INT)\n"
        );
        Ok(())
    }
}

#[test]
fn alter_table_add_column_with_expression_defaults_matches_sqlite_empty_table_rules() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-alter-expr-dflt", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE empty_t(id INTEGER PRIMARY KEY); CREATE TABLE full_t(id INTEGER PRIMARY KEY); INSERT INTO full_t VALUES (1)")?;
        // Empty table accepts expression defaults (including NOT NULL and date/time).
        let _ = db.exec("ALTER TABLE empty_t ADD COLUMN sum_v INTEGER DEFAULT (1 + 2)")?;
        let _ =
            db.exec("ALTER TABLE empty_t ADD COLUMN ts INTEGER NOT NULL DEFAULT (unixepoch())")?;
        let _ = db.exec("INSERT INTO empty_t(id) VALUES (1)")?;
        assert_eq!(
            connection_int(db, "SELECT sum_v FROM empty_t WHERE id = 1")?,
            3
        );
        assert_eq!(
            connection_int(db, "SELECT ts FROM empty_t WHERE id = 1")?,
            1797350400
        );
        // Non-empty table rejects non-constant expression defaults (matching SQLite),
        // while still accepting parenthesized constant literals.
        assert!(matches!(
            statement_run(db, "ALTER TABLE full_t ADD COLUMN a INT DEFAULT (1 + 2)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            statement_run(
                db,
                "ALTER TABLE full_t ADD COLUMN b INT DEFAULT (unixepoch())"
            ),
            Err(Error::Sql(..))
        ));
        let _ = db.exec("ALTER TABLE full_t ADD COLUMN c INT DEFAULT (5)")?;
        let _ = db.exec("ALTER TABLE full_t ADD COLUMN d TEXT DEFAULT ('hi')")?;
        assert_eq!(connection_int(db, "SELECT c FROM full_t WHERE id = 1")?, 5);
        // Disallowed or unsupported expression defaults are rejected even on an empty table.
        let _ = db.exec("CREATE TABLE empty2(id INTEGER PRIMARY KEY)")?;
        assert!(matches!(
            db.exec("ALTER TABLE empty2 ADD COLUMN bad1 INT DEFAULT (id + 1)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("ALTER TABLE empty2 ADD COLUMN bad2 INT DEFAULT ((SELECT 1))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("ALTER TABLE empty2 ADD COLUMN bad3 TEXT DEFAULT (foo.bar.baz)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            db.exec("ALTER TABLE empty2 ADD COLUMN bad4 TEXT DEFAULT (uuid())"),
            Err(_)
        ));
        assert!(matches!(
            db.exec("ALTER TABLE empty2 ADD COLUMN bad5 TEXT DEFAULT (custom_udf(1))"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("ALTER TABLE empty2 ADD COLUMN bad6 TEXT DEFAULT (uuid() + ) DEFAULT 'ok'"),
            Err(_)
        ));
        Ok(())
    }
}

#[test]
fn alter_table_accepts_trailing_line_and_block_comments_and_rejects_unclosed_comments() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db-alter-comment", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(a INT); INSERT INTO t VALUES (1)")?;
        for &stmt in [
            "ALTER TABLE t ADD COLUMN b INT -- line",
            "ALTER TABLE t ADD COLUMN c INT -- line\n",
            "ALTER TABLE t ADD COLUMN d INT -- line\n;",
            "ALTER TABLE t ADD COLUMN e INT; -- after semi",
            "ALTER TABLE t ADD COLUMN f INT /* block */",
            "ALTER TABLE t ADD COLUMN g INT /* a */ -- b",
            "ALTER TABLE t ADD COLUMN h TEXT DEFAULT '--x' -- trailing",
            "ALTER TABLE t ADD COLUMN i TEXT DEFAULT '/*x' /* trailing */",
            "ALTER TABLE t ADD COLUMN j INT -- mid\n DEFAULT 2 -- end",
            "ALTER TABLE t ADD CHECK(a > 0) -- check",
            "ALTER TABLE t ADD CONSTRAINT ck CHECK(a < 9) -- named",
            "ALTER TABLE t ALTER COLUMN a SET NOT NULL -- nn",
            "ALTER TABLE t ALTER COLUMN a SET NOT NULL ON CONFLICT ABORT -- abort",
            "ALTER TABLE t RENAME COLUMN b TO b2 -- rename col",
            "ALTER TABLE t DROP COLUMN c -- drop col",
            "ALTER TABLE t DROP CONSTRAINT ck -- drop ck",
            "ALTER TABLE t ALTER COLUMN a DROP NOT NULL -- drop nn",
            "ALTER TABLE t RENAME TO t2 -- rename tbl",
        ]
        .iter()
        {
            let _ = db.exec(stmt)?;
        }
        assert!(
            statement_run(db, "ALTER TABLE t2 ADD COLUMN k INT -- prepared")? == StepResult::Done
        );
        let mut want = Str::lit("CREATE TABLE \"t2\"(a INT, b2 INT, d INT, e INT, f INT, g INT, ");
        want.push_str("h TEXT DEFAULT '--x', i TEXT DEFAULT '/*x', j INT -- mid\n DEFAULT 2, ");
        want.push_str("k INT, CHECK(a > 0))");
        let mut st = db.prepare("SELECT sql FROM sqlite_schema WHERE name='t2'")?;
        let check = 'try_3: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Row
            );
            assert!(text_is(
                match st.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                want.as_bytes()
            ));
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = check {
            return Err(e.into());
        }
        for &bad in [
            "ALTER TABLE t2 ADD COLUMN bad INT /* unclosed",
            "ALTER TABLE t2 ADD COLUMN -- missing",
            "ALTER TABLE t2 ALTER COLUMN a SET NOT NULL bogus",
        ]
        .iter()
        {
            assert!(matches!(db.exec(bad), Err(Error::Sql(_))));
        }
        assert!(matches!(
            run_alter_direct(db, "ALTER TABLE t2 ADD COLUMN bad INT /*"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            run_alter_direct(db, "ALTER TABLE t2 ADD CHECK(a > 0) /*"),
            Err(Error::Sql(_))
        ));
        Ok(())
    }
}
