use super::*;

#[test]
fn views_store_canonical_rootless_rows_and_preserve_physical_identities_through_holes_and_vacuum()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let seed = "CREATE TABLE obsolete(i);CREATE VIEW IF NOT EXISTS main.v (x,x) AS SELECT i,v FROM t;DROP TABLE obsolete;CREATE TABLE t(i INTEGER PRIMARY KEY,v INT);INSERT INTO t VALUES(1,8),(2,7)";
        assert_eq!(&*write_test_script(seed)?, "");
        let catalog =
            "SELECT rowid,name,tbl_name,rootpage,sql FROM sqlite_schema WHERE type='view'";
        let expected = "2\tv\tv\t0\tCREATE VIEW v (x,x) AS SELECT i,v FROM t\n";
        assert_eq!(&*write_test_script(catalog)?, &*expected);
        assert_eq!(
            &*write_test_script(
                "CREATE VIEW IF NOT EXISTS v AS SELECT 2;DROP VIEW IF EXISTS nope;PRAGMA schema_version"
            )?,
            "4\n"
        );
        assert_eq!(
            &*write_test_script("SELECT x,[x:1] FROM v ORDER BY x")?,
            "1\t8\n2\t7\n"
        );
        assert_eq!(
            &*write_test_script(&format!("VACUUM MAIN;{catalog}"))?,
            &*expected
        );
        assert_eq!(
            &*write_test_script("DROP VIEW v;SELECT rowid,name FROM sqlite_schema")?,
            "3\tt\n"
        );
        assert_eq!(
            &*write_test_script(
                "CREATE VIEW v AS SELECT * FROM t;SELECT rowid FROM sqlite_schema WHERE name='v'"
            )?,
            "4\n"
        );
        Ok(())
    }
}

#[test]
fn stored_select_syntax_is_checked_recursively_names_and_functions_are_bound_on_use() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &bad in [
            "SELECT FROM",
            "SELECT * FROM",
            "SELECT (SELECT FROM t)",
            "WITH x AS(SELECT ?) SELECT * FROM x",
            "SELECT * FROM (SELECT ?1)",
            "SELECT 1 UNION SELECT 1 +",
            "SELECT 2 FROM other.t",
            "DELETE FROM t",
            "SELECT table.* FROM t",
            "SELECT [cast](x AS INT)",
            "SELECT raise(x)",
            "SELECT current_date(x)",
            "SELECT cast",
            "SELECT x outer FROM t",
            "SELECT 1 COLLATE cross",
            "SELECT cast(1 AS right)",
            "SELECT * FROM (SELECT 1) INDEXED BY ix",
        ]
        .iter()
        {
            assert!(matches!(
                prepare_error(db, &format!("CREATE VIEW v AS {bad}")),
                Some(_)
            ));
        }
        let _ = db.exec("CREATE VIEW pending AS SELECT i FROM created_later;CREATE VIEW f AS SELECT unknown_fn(1,2) FROM pending")?;
        assert!(matches!(
            prepare_error(db, "SELECT * FROM pending"),
            Some(_)
        ));
        let _ =
            db.exec("CREATE TABLE created_later(i INTEGER);INSERT INTO created_later VALUES(2)")?;
        assert_eq!(connection_int(db, "SELECT * FROM pending")?, 2);
        assert!(matches!(prepare_error(db, "SELECT * FROM f"), Some(_)));
        assert_eq!(
            connection_int(
                db,
                "WITH created_later(i) AS (VALUES(9)) SELECT i FROM pending"
            )?,
            2
        );
        let _ = db.exec("CREATE VIEW a AS SELECT * FROM b;CREATE VIEW b AS SELECT * FROM a")?;
        assert!(matches!(prepare_error(db, "SELECT * FROM a"), Some(_)));
        assert!(matches!(prepare_error(db, "SELECT * FROM b"), Some(_)));
        assert_eq!(connection_int(db, "SELECT i FROM pending")?, 2);
        Ok(())
    }
}

#[test]
fn view_kind_conflicts_invalid_neighbors_and_writes_fail_without_catalog_or_cookie_changes()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "CREATE TABLE t(i INT);CREATE INDEX j ON t(i);CREATE VIEW v AS SELECT * FROM t",
        )?;
        let before = db.session.layout;
        for &sql in [
            "DROP TABLE IF EXISTS v",
            "DROP VIEW IF EXISTS t",
            "CREATE VIEW IF NOT EXISTS j AS SELECT 1",
            "CREATE VIEW IF NOT EXISTS v AS SELECT FROM",
            "CREATE VIEW IF NOT EXISTS v AS SELECT ?1",
            "CREATE INDEX v ON t(i)",
            "CREATE INDEX i ON v(i)",
            "CREATE TABLE v(x)",
            "CREATE VIEW v AS SELECT 1",
            "CREATE VIEW sqlite_secret AS SELECT 1",
            "DELETE FROM v",
            "UPDATE v SET i=0",
            "INSERT INTO v VALUES(1)",
        ]
        .iter()
        {
            assert!(matches!(prepare_error(db, sql), Some(_)));
        }
        let _ = db.exec("CREATE TABLE IF NOT EXISTS v(x);CREATE VIEW IF NOT EXISTS t AS SELECT 1;DROP VIEW IF EXISTS missing")?;
        assert!(db.session.layout == before);
        assert_eq!(connection_int(db, "SELECT count(*) FROM sqlite_schema")?, 3);
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 0);
        Ok(())
    }
}

#[test]
fn prepared_ddl_spans_data_commits_rolls_back_and_invalidates_a_dependent_reader() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(i INTEGER PRIMARY KEY,v INT)")?;
        let mut ddl = db.prepare("CREATE VIEW v(a,b) AS WITH x AS (SELECT i,v FROM t) SELECT x.i,t.v FROM x JOIN t ON t.i=x.i")?;
        let publish = 'try_1: {
            let _ = match db.exec("INSERT INTO t VALUES(1,8)") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            assert!(
                (match ddl.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(ddl, db)?;
        if let Err(e) = publish {
            return Err(e.into());
        }
        let mut st = db.prepare("SELECT b FROM v WHERE a=?1")?;
        let run = 'try_2: {
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 8
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match db.exec("BEGIN;UPDATE t SET v=7;SAVEPOINT edit;DROP VIEW v;CREATE VIEW v(a,b) AS SELECT 1,42") { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 42
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match db.exec("ROLLBACK TO edit;RELEASE edit;COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 7
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match statement_run(db, "DROP VIEW v") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            assert!(matches!(st.step(db), Err(Error::NotFound)));
            assert!(matches!(st.reset(db), Err(Error::NotFound)));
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
fn catalog_rejects_forged_view_roots_owners_and_definitions_before_write_admission() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(i INT)")?;
        for &bad in [
            "root",
            "negative",
            "null",
            "owner",
            "name",
            "body",
            "collision",
        ]
        .iter()
        {
            let mut row: Vec<OwnedVal> = vec![
                ss_text("view"),
                ss_text("v"),
                ss_text("v"),
                OwnedVal::Int(0),
                ss_text("CREATE VIEW v AS SELECT 1"),
            ];
            if bad == "root" {
                row[3] = OwnedVal::Int(2);
            }
            if bad == "negative" {
                row[3] = OwnedVal::Int(-1);
            }
            if bad == "null" {
                row[3] = OwnedVal::Null;
            }
            if bad == "owner" {
                row[2] = ss_text("t");
            }
            if bad == "name" {
                row[4] = ss_text("CREATE VIEW other AS SELECT 2");
            }
            if bad == "body" {
                row[4] = ss_text("CREATE VIEW v AS SELECT FROM");
            }
            let mut rows: Vec<Vec<OwnedVal>> = vec![row];
            if bad == "collision" {
                rows.push(rows[0].clone());
            }
            assert!(matches!(
                writer_catalog(&db.session.pager, &rows),
                Err(Error::Corrupt)
            ));
        }
        Ok(())
    }
}

#[test]
fn stored_views_allow_wide_bodies_above_960_tokens_up_to_the_stored_read_cap() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(x INTEGER); INSERT INTO t VALUES(1),(550),(999)")?;
        let mut ok_sql = "CREATE VIEW v_wide AS SELECT x FROM t WHERE x IN (0".to_string();
        for i in 1..600u64 {
            ok_sql.push_str(&format!(",{i}"));
        }
        ok_sql.push_str(")");
        let _ = db.exec(&ok_sql)?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM v_wide")?, 2);
        let mut over_sql = "CREATE VIEW v_over AS SELECT x FROM t WHERE x IN (0".to_string();
        for i in 1..4200u64 {
            over_sql.push_str(&format!(",{i}"));
        }
        over_sql.push_str(")");
        assert!(matches!(db.exec(&over_sql), Err(Error::ResourceLimit)));
        Ok(())
    }
}

pub fn view_keyed_probe(
    db: &mut Database,
    sql: &str,
    want: &[String],
    values: &[i64],
) -> Result<(), Error> {
    let rs = db.query(sql)?;
    assert_eq!(rs.columns.len() as u64, want.len() as u64);
    for i in 0..want.len() as u64 {
        assert_eq!(&*rs.columns[i as usize].name, &*want[i as usize]);
    }
    if values.is_empty() {
        assert_eq!(rs.rows.len() as u64, 0);
        Ok(())
    } else {
        assert_eq!(rs.rows.len() as u64, 1);
        assert_eq!(rs.rows[0].vals.len() as u64, values.len() as u64);
        for i in 0..values.len() as u64 {
            assert!(
                matches!(&rs.rows[0].vals[i as usize], OwnedVal::Int(v) if *v == values[i as usize])
            );
        }
        Ok(())
    }
}

#[test]
fn relation_names_follow_env_hash_key_and_match_across_distinct_sipkeys() -> TestResult {
    let key_a = SipKey::from_bytes(&[31; 16]);
    let key_b = SipKey::from_bytes(&[42; 16]);
    {
        let _fs = MemRoot::new();

        let db_a = Database::open_memory_rw_with_key(key_a)?;
        let mut db_a_scope = Scoped::new(db_a, Database::close);
        let db_a = &mut *db_a_scope;
        let db_b = Database::open_memory_rw_with_key(key_b)?;
        let mut db_b_scope = Scoped::new(db_b, Database::close);
        let db_b = &mut *db_b_scope;
        let subquery_sql = "SELECT * FROM (SELECT 1 AS a, 2 AS a, 3 AS \"A\", 4 AS \"a:1\", 5 AS a, 6 AS b, 7 AS c, 8 AS d, 9 AS e, 10 AS f, 11 AS a)";
        let subquery_names: &[String] = &[
            "a".to_string(),
            "a:1".to_string(),
            "A:2".to_string(),
            "a:3".to_string(),
            "a:4".to_string(),
            "b".to_string(),
            "c".to_string(),
            "d".to_string(),
            "e".to_string(),
            "f".to_string(),
            "a:5".to_string(),
        ];
        let subquery_values: &[i64] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        view_keyed_probe(db_a, subquery_sql, subquery_names, subquery_values)?;
        view_keyed_probe(db_b, subquery_sql, subquery_names, subquery_values)?;
        let cte_sql = "WITH c(x, X, x, y, z, w, x) AS (SELECT 1,2,3,4,5,6,7) SELECT * FROM c";
        let cte_names: &[String] = &[
            "x".to_string(),
            "X:1".to_string(),
            "x:2".to_string(),
            "y".to_string(),
            "z".to_string(),
            "w".to_string(),
            "x:3".to_string(),
        ];
        let seven_values: &[i64] = &[1, 2, 3, 4, 5, 6, 7];
        view_keyed_probe(db_a, cte_sql, cte_names, seven_values)?;
        view_keyed_probe(db_b, cte_sql, cte_names, seven_values)?;
        let limit_sql =
            "WITH c(x, X, x, y, z, w, x) AS (SELECT 1,2,3,4,5,6,7) SELECT * FROM c LIMIT 0";
        let empty_values: &[i64] = &[];
        view_keyed_probe(db_a, limit_sql, cte_names, empty_values)?;
        view_keyed_probe(db_b, limit_sql, cte_names, empty_values)?;
        let view_sql =
            "CREATE VIEW v AS SELECT 1 AS k, 2 AS K, 3 AS k, 4 AS m, 5 AS n, 6 AS p, 7 AS k";
        let _ = db_a.exec(view_sql)?;
        let _ = db_b.exec(view_sql)?;
        let view_names: &[String] = &[
            "k".to_string(),
            "K:1".to_string(),
            "k:2".to_string(),
            "m".to_string(),
            "n".to_string(),
            "p".to_string(),
            "k:3".to_string(),
        ];
        view_keyed_probe(db_a, "SELECT * FROM v", view_names, seven_values)?;
        view_keyed_probe(db_b, "SELECT * FROM v", view_names, seven_values)?;
        Ok(())
    }
}
