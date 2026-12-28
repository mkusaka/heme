use super::*;

#[test]
fn rename_preserves_the_spelling_of_unrelated_references_comments_aliases_and_literals()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY,k TEXT COLLATE NOCASE UNIQUE,v INT CHECK(v>=0));
            INSERT INTO t VALUES(1,'a',8),(4,'b',7);
            CREATE VIEW mask(a,b) AS SELECT id,v FROM t;
            ALTER TABLE t ADD COLUMN x TEXT NOT NULL DEFAULT 'z';
            ALTER TABLE t RENAME COLUMN v TO val;
            ALTER TABLE t RENAME TO items",
        )?;
        assert_eq!(
            &*write_test_script(
                "SELECT a,b FROM mask ORDER BY a;SELECT id,val,x FROM items ORDER BY id"
            )?,
            "1\t8\n4\t7\n1\t8\tz\n4\t7\tz\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT type,name,tbl_name,rootpage=0,sql FROM sqlite_schema ORDER BY type,name"
            )?,
            "index\tsqlite_autoindex_items_1\titems\t0\t\ntable\titems\titems\t0\tCREATE TABLE \"items\"(id INTEGER PRIMARY KEY,k TEXT COLLATE NOCASE UNIQUE,val INT CHECK(val>=0), x TEXT NOT NULL DEFAULT 'z')\nview\tmask\tmask\t1\tCREATE VIEW mask(a,b) AS SELECT id,val FROM \"items\"\n"
        );
        assert_eq!(
            &*write_test_script(
                "ALTER TABLE items DROP COLUMN x;SELECT sql FROM sqlite_schema WHERE name='items';DROP VIEW mask;SELECT count(*) FROM sqlite_schema WHERE type='view'"
            )?,
            "CREATE TABLE \"items\"(id INTEGER PRIMARY KEY,k TEXT COLLATE NOCASE UNIQUE,val INT CHECK(val>=0))\n0\n"
        );
        assert!(matches!(
            write_test_script("INSERT INTO items VALUES(5,'c',-1)"),
            Err(Error::Constraint)
        ));
        Ok(())
    }
}

#[test]
fn rename_updates_quoted_primary_and_secondary_terms_without_rebuilding_clustered_trees()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script("CREATE TABLE t([a] TEXT,b INT UNIQUE,PRIMARY KEY((a) COLLATE nocase,b),constraint a CHECK(t.a<>'a')) WITHOUT ROWID;
            CREATE INDEX a ON t(/*a*/ `a`, b);INSERT INTO t VALUES('zz',9);
            CREATE VIEW v(a,b) AS SELECT [t].a AS a,t.b FROM t ORDER BY a;
            ALTER TABLE t RENAME a TO [a\"b];ALTER TABLE t RENAME TO [select]")?;
        assert_eq!(
            &*write_test_script("SELECT name,sql FROM sqlite_schema ORDER BY rowid")?,
            "select\tCREATE TABLE \"select\"(\"a\"\"b\" TEXT,b INT UNIQUE,PRIMARY KEY((\"a\"\"b\") COLLATE nocase,b),constraint a CHECK(\"select\".\"a\"\"b\"<>'a')) WITHOUT ROWID\nsqlite_autoindex_select_1\t\na\tCREATE INDEX a ON \"select\"(/*a*/ \"a\"\"b\", b)\nv\tCREATE VIEW v(a,b) AS SELECT \"select\".\"a\"\"b\" AS a,\"select\".b FROM \"select\" ORDER BY a\n"
        );
        assert_eq!(
            &*write_test_script("SELECT * FROM v;SELECT * FROM [select] indexed by a")?,
            "zz\t9\nzz\t9\n"
        );
        Ok(())
    }
}

#[test]
fn view_rename_binds_nested_tables_cte_shadowing_compound_order_and_outer_references() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(a INT,b INT); CREATE TABLE u(a INT,b INT);
            INSERT INTO t VALUES(1,3); INSERT INTO u VALUES(1,4);
            CREATE VIEW v AS SELECT t.a,(SELECT u.b FROM u WHERE u.a=t.a) AS a FROM main.t;
            CREATE VIEW w AS WITH t AS (SELECT a FROM u) SELECT a FROM t;
            CREATE VIEW x AS SELECT t.a FROM t AS t WHERE t.a IN (SELECT t.a FROM u t);
            CREATE VIEW z AS SELECT a FROM t UNION ALL SELECT a FROM u ORDER BY a;
            ALTER TABLE t RENAME COLUMN a TO aa; ALTER TABLE t RENAME TO tt",
        )?;
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema WHERE type='view' ORDER BY name")?,
            "CREATE VIEW v AS SELECT \"tt\".aa,(SELECT u.b FROM u WHERE u.a=\"tt\".aa) AS a FROM main.\"tt\"\nCREATE VIEW w AS WITH t AS (SELECT a FROM u) SELECT a FROM t\nCREATE VIEW x AS SELECT t.aa FROM \"tt\" AS t WHERE t.aa IN (SELECT t.a FROM u t)\nCREATE VIEW z AS SELECT aa FROM \"tt\" UNION ALL SELECT a FROM u ORDER BY aa\n"
        );
        assert_eq!(
            &*write_test_script("SELECT * FROM v;SELECT * FROM w;SELECT * FROM x;SELECT * FROM z")?,
            "1\t4\n1\n1\n1\n1\n"
        );
        Ok(())
    }
}

#[test]
fn ambiguous_joined_unresolved_and_colliding_renames_leave_the_entire_catalog_intact() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(a INT,b INT);CREATE TABLE u(z);
            CREATE INDEX i ON t(a); CREATE VIEW w AS SELECT b FROM t JOIN u ON t.a=u.z;
            CREATE VIEW v AS SELECT * FROM t JOIN t AS x USING(a)",
        )?;
        let old = fs::read("/db")?;
        for &part in [
            "to i",
            "TO w",
            "to U",
            "to T",
            "to main.z",
            "to sqlite_bad",
            "b to z",
            "b to a",
            "a to y",
            "b to OID",
        ]
        .iter()
        {
            assert!(matches!(
                write_test_script(&Str::from(format!("ALTER TABLE t RENAME {part}"))),
                Err(_)
            ));
            let current = fs::read("/db")?;
            assert!(&old == &current);
        }
        let _ = write_test_script("DROP VIEW v;CREATE VIEW missing AS SELECT * FROM absent")?;
        assert!(matches!(
            write_test_script("ALTER TABLE t RENAME TO q"),
            Err(_)
        ));
        assert_eq!(
            &*write_test_script("DROP VIEW missing;BEGIN; ALTER TABLE t RENAME TO u2")?,
            ""
        );
        assert_eq!(
            &*write_test_script("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name")?,
            "t\nu\n"
        );
        Ok(())
    }
}

#[test]
fn prepared_renames_rebind_on_a_new_dependency_and_restore_old_query_bindings_on_rollback()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(a INT); INSERT INTO t VALUES(1);BEGIN;UPDATE t SET a=9;SAVEPOINT m",
        )?;
        let mut st = db.prepare("SELECT a FROM t WHERE a=?1")?;
        let run = 'try_1: {
            match st.bind(1, &OwnedVal::Int(9)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let mut edit = match db.prepare("ALTER TABLE t RENAME a TO z") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let change = 'try_2: {
                let _ = match db.exec("CREATE VIEW v AS SELECT a FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                assert!(
                    (match edit.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == StepResult::Done
                );
                assert_eq!(
                    match connection_int(db, "SELECT z FROM v") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    9
                );
                assert!(matches!(st.step(db), Err(Error::NotFound)));
                assert!(matches!(st.reset(db), Err(Error::NotFound)));
                Ok(())
            };
            match checked_finish(edit, db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if let Err(e) = change {
                break 'try_1 Err(e);
            }
            let _ = match db.exec("ROLLBACK TO m; RELEASE m; COMMIT") {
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
                    }) == 9
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert_eq!(
                match connection_int(db, "SELECT count(*) FROM sqlite_schema WHERE name='v'") {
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
