use super::*;

pub fn tp_err(e: Error) -> Str {
    match e {
        Error::Unsupported => Str::lit("Unsupported"),
        Error::NotFound => Str::lit("NotFound"),
        Error::Usage => Str::lit("Usage"),
        Error::Ambiguous => Str::lit("Ambiguous"),
        Error::Sql(..) => Str::lit("Sql"),
        Error::Constraint => Str::lit("Constraint"),
        Error::Mismatch => Str::lit("Mismatch"),
        _ => Str::lit("Other"),
    }
}

pub fn tp_rows(db: &mut Database, sql: &str) -> Str {
    match 'try_1: {
        let rs = match db.query(sql) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let mut out = Str::new();
        for r in 0..rs.rows.len() as u64 {
            if r > 0 {
                out.push_str(";");
            }
            for c in 0..rs.rows[r as usize].vals.len() as u64 {
                if c > 0 {
                    out.push_str(",");
                }
                match &rs.rows[r as usize].vals[c as usize] {
                    OwnedVal::Null => out.push_str("NULL"),
                    OwnedVal::Int(i) => out.push_str(&Str::from(format!("{i}"))),
                    OwnedVal::Real(f) => out.push_str(&Str::from(format!("{f:?}"))),
                    OwnedVal::Text(b) => {
                        let s = bytes_to_str(b).unwrap_or_else(|_| Str::lit("?"));
                        out.push_str(&s);
                    }
                    OwnedVal::Blob(_) => out.push_str("BLOB"),
                }
            }
        }
        Ok(out)
    } {
        Ok(v) => v,
        Err(e) => Str::from(format!("ERR:{}", tp_err(e))),
    }
}

pub fn tp_exec_err(db: &mut Database, sql: &str) -> Str {
    (match 'try_2: {
        let _ = match db.exec(sql) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(Str::lit("OK"))
    } {
        Ok(v) => v,
        Err(e) => Str::from(format!("ERR:{}", tp_err(e))),
    })
    .to_text()
}

pub fn tp_prep_err(db: &mut Database, sql: &str) -> Str {
    (match 'try_3: {
        let st = match db.prepare(sql) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        match checked_finish(st, db) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(Str::lit("OK"))
    } {
        Ok(v) => v,
        Err(e) => Str::from(format!("ERR:{}", tp_err(e))),
    })
    .to_text()
}

#[test]
fn tcl_parity_empty_scalar_subquery_null_handling_across_fast_paths() -> TestResult {
    {
        let _fs = MemRoot::new();

        for &fp in ["1", "0"].iter() {
            let db = Database::open_writer(&Str::from(format!("/tp_ins_{fp}")), "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp}; CREATE TABLE t3(a,b,c); INSERT INTO t3 VALUES(6,4,5),(7,5,6);")))?;
            // Scalar subqueries inside INSERT ... VALUES remain explicitly unsupported.
            assert_eq!(
                &*tp_exec_err(
                    db,
                    "INSERT INTO t3 VALUES((SELECT b FROM t3 WHERE a=0), 6, 7)"
                ),
                "ERR:Unsupported"
            );
            assert_eq!(
                &*tp_prep_err(
                    db,
                    "INSERT INTO t3 VALUES((SELECT b FROM t3 WHERE a=0), 6, 7)"
                ),
                "ERR:Unsupported"
            );
            // Supported scalar-subquery and literal NULL paths preserve SQL NULL for IS NULL.
            let _ = db.exec("INSERT INTO t3 SELECT (SELECT b FROM t3 WHERE a=0), 6, 7;")?;
            let _ = db.exec("INSERT INTO t3 VALUES(NULL, 8, 9);")?;
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT typeof(a), quote(a), a IS NULL, b, c FROM t3 ORDER BY b"
                ),
                "integer,6,0,4,5;integer,7,0,5,6;null,NULL,1,6,7;null,NULL,1,8,9"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT b, c FROM t3 WHERE a IS NULL ORDER BY b"),
                "6,7;8,9"
            );
            let _ = db.exec("UPDATE t3 SET a = (SELECT b FROM t3 WHERE a=0) WHERE b = 4;")?;
            assert_eq!(
                &*tp_rows(db, "SELECT b, c FROM t3 WHERE a IS NULL ORDER BY b"),
                "4,5;6,7;8,9"
            );
            assert_eq!(&*tp_rows(db, "SELECT (SELECT b FROM t3 WHERE a=0)"), "NULL");
            let _ = db.exec("CREATE TABLE ti(a INTEGER, b); INSERT INTO ti SELECT (SELECT b FROM ti WHERE a=0), 1;")?;
            assert_eq!(
                &*tp_rows(db, "SELECT typeof(a), a IS NULL, b FROM ti WHERE a IS NULL"),
                "null,1,1"
            );
        }
        Ok(())
    }
}

#[test]
fn tcl_parity_aggregate_in_order_by_and_having_on_non_aggregate_select() -> TestResult {
    {
        let _fs = MemRoot::new();

        for &fp in ["1", "0"].iter() {
            let db = Database::open_writer(&Str::from(format!("/tp_agg_{fp}")), "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp}; CREATE TABLE test1(f1 int, f2 int); INSERT INTO test1 VALUES(11,22),(33,44);")))?;
            for &bad in [
                "SELECT f1 FROM test1 ORDER BY min(f1)",
                "SELECT f1 FROM test1 ORDER BY max(f1)",
                "SELECT f1 FROM test1 ORDER BY count(*)",
                "SELECT f1 FROM test1 ORDER BY count()",
                "SELECT f1 FROM test1 ORDER BY count(f1)",
                "SELECT f1 FROM test1 ORDER BY sum(f1)",
                "SELECT f1 FROM test1 ORDER BY total(f1)",
                "SELECT f1 FROM test1 ORDER BY avg(f1)",
                "SELECT f1 FROM test1 ORDER BY group_concat(f1)",
                "SELECT f1 FROM test1 ORDER BY min(f1) + 1",
                "SELECT f1 FROM test1 ORDER BY min(f1) FILTER (WHERE f1 > 0)",
                "SELECT f1 FROM test1 ORDER BY coalesce(min(f1), 0)",
                "SELECT f1 FROM test1 ORDER BY -min(f1)",
                "SELECT f1 FROM test1 ORDER BY NOT count(*)",
                "SELECT f1 FROM test1 ORDER BY count(*) IS NULL",
                "SELECT f1 FROM test1 ORDER BY count(*) BETWEEN 0 AND 10",
                "SELECT f1 FROM test1 ORDER BY count(*) IN (1, 2)",
                "SELECT f1 FROM test1 ORDER BY CASE WHEN 1 THEN min(f1) ELSE 0 END",
                "SELECT f1 FROM test1 ORDER BY 1, min(f2)",
                "SELECT 1 FROM test1 ORDER BY count(*)",
                "SELECT 1 FROM test1 ORDER BY count(*) LIMIT 0",
                "SELECT 1 FROM (SELECT 1) ORDER BY count(*)",
                "SELECT f1 FROM test1 WHERE 0 ORDER BY min(f1)",
                "SELECT DISTINCT f1 FROM test1 ORDER BY min(f1)",
                "SELECT 1 AS x FROM test1 ORDER BY count(x)",
                "SELECT f1 FROM test1 WHERE min(f1) > 0",
                "SELECT f1 FROM test1 GROUP BY min(f1)",
                "SELECT f1 FROM test1 HAVING count(*) > 0",
                "SELECT f1 FROM test1 HAVING count(*) > 0 ORDER BY min(f1)",
                "SELECT 1 HAVING count(*) > 0",
                "SELECT 1 FROM (SELECT 1) HAVING count(*) > 0",
                "SELECT f1 FROM test1 UNION SELECT f2 FROM test1 ORDER BY min(f1)",
                "SELECT 1 ORDER BY min(min(1))",
            ]
            .iter()
            {
                assert_eq!(&*tp_rows(db, bad), "ERR:Unsupported");
                assert_eq!(&*tp_prep_err(db, bad), "ERR:Unsupported");
            }
            assert_eq!(
                &*tp_exec_err(
                    db,
                    "INSERT INTO test1(f1) SELECT f1 FROM test1 ORDER BY min(f1)"
                ),
                "ERR:Unsupported"
            );
            assert_eq!(&*tp_rows(db, "SELECT f1 FROM test1 ORDER BY f1"), "11;33");
            // Valid scalar min/max, grouped/aggregate queries, and subquery aggregates.
            assert_eq!(
                &*tp_rows(db, "SELECT f1 FROM test1 ORDER BY min(f1, f2)"),
                "11;33"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT f1 FROM test1 ORDER BY max(f1, f2)"),
                "11;33"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT f1 FROM test1 ORDER BY min(f1, f2, 0)"),
                "11;33"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT f1 FROM test1 GROUP BY f1 ORDER BY min(f2)"),
                "11;33"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT count(*) FROM test1 ORDER BY min(f1)"),
                "2"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT min(f1) AS m FROM test1 ORDER BY m"),
                "11"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT min(f1) AS m FROM test1 ORDER BY m + 1"),
                "11"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT min(f1) AS m FROM test1 ORDER BY max(f2)"),
                "11"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT count(*) FROM test1 HAVING min(f1) > 0"),
                "2"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT f1 FROM test1 ORDER BY (SELECT min(f1) FROM test1)"
                ),
                "11;33"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT f1 FROM test1 AS o ORDER BY (SELECT min(i.f2) FROM test1 AS i WHERE i.f1 = o.f1)"
                ),
                "11;33"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT f1 FROM test1 AS o ORDER BY (SELECT min(i.f2) FROM test1 AS i WHERE i.f1 = o.f1) DESC"
                ),
                "33;11"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT f1 FROM test1 AS o ORDER BY (SELECT min(o.f1) FROM test1)"
                ),
                "ERR:Unsupported"
            );
            // FROM-less SELECT drops ORDER BY after name/nested-aggregate checks (SQLite 3.55.0).
            assert_eq!(&*tp_rows(db, "SELECT 1 ORDER BY count(*)"), "1");
            assert_eq!(&*tp_rows(db, "SELECT 1 ORDER BY min(1)"), "1");
            assert_eq!(&*tp_rows(db, "SELECT 1 ORDER BY count(*) + min(1)"), "1");
            assert_eq!(&*tp_rows(db, "SELECT 1 AS a ORDER BY min(a)"), "1");
            assert_eq!(&*tp_rows(db, "SELECT 1 WHERE 0 ORDER BY count(*)"), "");
            assert_eq!(&*tp_rows(db, "SELECT 1 WHERE 0 ORDER BY min(1)"), "");
            assert_eq!(
                &*tp_rows(db, "SELECT 1 WHERE 0 GROUP BY 1 ORDER BY count(*)"),
                ""
            );
            assert_eq!(
                &*tp_rows(db, "SELECT count(*) WHERE 0 ORDER BY count(*)"),
                "0"
            );
            assert_eq!(&*tp_rows(db, "SELECT count(*) HAVING min(1) > 0"), "1");
            assert_eq!(
                &*tp_rows(db, "SELECT 1 ORDER BY min(notacol)"),
                "ERR:NotFound"
            );
            assert_eq!(&*tp_rows(db, "SELECT 1 ORDER BY 2"), "ERR:Sql");
        }
        Ok(())
    }
}

#[test]
fn tcl_parity_compound_order_by_qualified_main_qualified_alias_and_right_arm_names() -> TestResult {
    {
        let _fs = MemRoot::new();

        for &fp in ["1", "0"].iter() {
            let db = Database::open_writer(&Str::from(format!("/tp_comp_{fp}")), "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp};")))?;
            let _ = db.exec("CREATE TABLE t1(a,b,c); INSERT INTO t1 VALUES(1,3,10),(2,1,20);")?;
            let _ = db.exec("CREATE TABLE t2(a,b,c); INSERT INTO t2 VALUES(3,2,30);")?;
            let _ = db.exec(
                "CREATE TABLE tp(id INTEGER PRIMARY KEY, x); INSERT INTO tp VALUES(2,'a'),(1,'b');",
            )?;
            let _ = db.exec("CREATE TABLE tp2(id INTEGER PRIMARY KEY, y); INSERT INTO tp2 VALUES(20,'q'),(10,'p');")?;
            let _ = db.exec("CREATE TABLE twr(id INTEGER PRIMARY KEY, x) WITHOUT ROWID; INSERT INTO twr VALUES(2,'a'),(1,'b');")?;
            let _ = db.exec(
                "CREATE TABLE tip(id INT PRIMARY KEY, x); INSERT INTO tip VALUES(2,'a'),(1,'b');",
            )?;
            let _ = db.exec("CREATE VIEW v1 AS SELECT b, c FROM t1;")?;
            let _ = db.exec("CREATE TABLE tc(x TEXT COLLATE NOCASE, y TEXT COLLATE BINARY); INSERT INTO tc VALUES('b','B'),('A','a');")?;
            assert_eq!(
                &*tp_rows(db, "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY t1.b"),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY T1.B"),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY main.t1.b"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY MAIN.T1.B"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY \"main\".\"t1\".\"b\""
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY t1.b DESC"
                ),
                "20;10;3;1"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY (t1.b)"
                ),
                "1;3;10;20"
            );
            // Right-arm matching, leftmost preference, and multi-column tie-breaking.
            assert_eq!(
                &*tp_rows(db, "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY t2.c"),
                "1;3;30"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY main.t2.c"
                ),
                "1;3;30"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY c"),
                "1;3;30"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b, c FROM t1 UNION SELECT c, b FROM t2 ORDER BY b"
                ),
                "1,20;3,10;30,2"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b, c FROM t1 UNION SELECT c, b FROM t2 ORDER BY t1.b"
                ),
                "1,20;3,10;30,2"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b, c FROM t1 UNION SELECT c, b FROM t2 ORDER BY t2.b"
                ),
                "30,2;3,10;1,20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b, c FROM t1 UNION SELECT b, a FROM t2 UNION SELECT c, a FROM t1 ORDER BY t2.a"
                ),
                "10,1;20,2;2,3;3,10;1,20"
            );
            // Table alias replaces base name; main.alias still matches main tables/views, never CTEs/subqueries.
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 AS x UNION SELECT c FROM t1 ORDER BY x.b"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 AS x UNION SELECT c FROM t1 ORDER BY main.x.b"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 AS x UNION SELECT c FROM t1 ORDER BY t1.b"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 AS x UNION SELECT c FROM t1 ORDER BY main.t1.b"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT b FROM v1 UNION SELECT c FROM t1 ORDER BY v1.b"),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM v1 UNION SELECT c FROM t1 ORDER BY main.v1.b"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "WITH cte AS (SELECT b FROM t1) SELECT b FROM cte UNION SELECT c FROM t1 ORDER BY cte.b"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "WITH cte AS (SELECT b FROM t1) SELECT b FROM cte UNION SELECT c FROM t1 ORDER BY main.cte.b"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT s.b FROM (SELECT b FROM t1) AS s UNION SELECT c FROM t1 ORDER BY s.b"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT s.b FROM (SELECT b FROM t1) AS s UNION SELECT c FROM t1 ORDER BY main.s.b"
                ),
                "ERR:NotFound"
            );
            // Column alias matches bare names before underlying column; qualified ignores alias.
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b AS z, c AS b FROM t1 UNION SELECT 1, 2 ORDER BY b"
                ),
                "1,2;3,10;1,20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b AS z, c AS b FROM t1 UNION SELECT 1, 2 ORDER BY t1.b"
                ),
                "1,2;1,20;3,10"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b AS z FROM t1 UNION SELECT c FROM t1 ORDER BY t1.b"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b AS z FROM t1 UNION SELECT c FROM t1 ORDER BY main.t1.b"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b AS z FROM t1 UNION SELECT c FROM t1 ORDER BY z"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b AS z FROM t1 UNION SELECT c FROM t1 ORDER BY b"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b AS z FROM t1 UNION SELECT c FROM t1 ORDER BY t1.z"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b AS z, c AS w FROM t1 UNION SELECT a, c AS b FROM t2 ORDER BY b"
                ),
                "1,20;3,10;3,30"
            );
            // Ambiguity in arm 0 skips to arm 1, or fails NotFound if no later arm matches.
            assert_eq!(
                &*tp_rows(db, "SELECT t1.b FROM t1, t2 UNION SELECT 1 ORDER BY b"),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT t1.b, t2.b FROM t1, t2 UNION SELECT 1, 2 ORDER BY b"
                ),
                "ERR:NotFound"
            );
            // Non-vacuous fallthrough: col 1 (t2.b=2) puts (100,2) first, whereas col 0 would put it last.
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT t1.b, t2.c FROM t1, t2 UNION SELECT 100, b FROM t2 ORDER BY b, 1"
                ),
                "100,2;1,30;3,30"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT t1.b AS b, t2.b AS y FROM t1, t2 UNION SELECT 1, 2 ORDER BY b"
                ),
                "1,2;3,2"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT a.b, x.b FROM t1 a, t1 x UNION SELECT 1, 2 ORDER BY x.b"
                ),
                "1,1;3,1;1,2;1,3;3,3"
            );
            // Unprojected, wrong-schema, and expression-label rejections.
            assert_eq!(
                &*tp_rows(db, "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY t1.a"),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY main.t1.a"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY other.t1.b"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b+1 FROM t1 UNION SELECT c FROM t1 ORDER BY t1.b"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT b+1 FROM t1 UNION SELECT 10 ORDER BY \"b+1\""),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY main.t1.b + 0"
                ),
                "ERR:Unsupported"
            );
            // Stars, rowid/IPK equivalence, UNION ALL / INTERSECT / EXCEPT, VALUES, and COLLATE.
            assert_eq!(
                &*tp_rows(db, "SELECT * FROM t1 UNION SELECT * FROM t2 ORDER BY t1.b"),
                "2,1,20;3,2,30;1,3,10"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT * FROM t1 UNION SELECT * FROM t2 ORDER BY t2.c"),
                "1,3,10;2,1,20;3,2,30"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT id FROM tp UNION SELECT 3 ORDER BY tp.rowid"),
                "1;2;3"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT rowid FROM tp UNION SELECT 3 ORDER BY tp.id"),
                "1;2;3"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT x FROM tp UNION SELECT 'c' ORDER BY tp.id"),
                "ERR:NotFound"
            );
            // Multi-table (joined) IPK/rowid equivalence scoped to the same source instance.
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT tp.id FROM tp, t1 UNION SELECT 3 ORDER BY tp.rowid"
                ),
                "1;2;3"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT tp.id FROM tp, t1 UNION SELECT 3 ORDER BY tp.oid"
                ),
                "1;2;3"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT tp.id FROM tp, t1 UNION SELECT 3 ORDER BY tp._rowid_"
                ),
                "1;2;3"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT tp.rowid FROM tp, t1 UNION SELECT 3 ORDER BY tp.id"
                ),
                "1;2;3"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT tp.id, tp2.id FROM tp, tp2 UNION SELECT 99, 0 ORDER BY tp2.rowid, tp.id"
                ),
                "99,0;1,10;2,10;1,20;2,20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT tp.id, tp2.id FROM tp, tp2 UNION SELECT 99, 0 ORDER BY tp2.rowid, tp.rowid"
                ),
                "99,0;1,10;2,10;1,20;2,20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT tp.id FROM tp, tp2 UNION SELECT 99 ORDER BY tp2.rowid"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT a.id FROM tp a, tp b UNION SELECT 99 ORDER BY b.rowid"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT a.id, b.id FROM tp a, tp b UNION SELECT 99, 0 ORDER BY b.rowid, a.rowid"
                ),
                "99,0;1,1;2,1;1,2;2,2"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT a.id FROM tp a, tp b UNION SELECT 3 ORDER BY rowid"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT twr.id FROM twr, t1 UNION SELECT 3 ORDER BY twr.rowid"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT tip.id FROM tip, t1 UNION SELECT 3 ORDER BY tip.rowid"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION ALL SELECT b FROM t2 ORDER BY t1.b"
                ),
                "1;2;3"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 INTERSECT SELECT b FROM t2 ORDER BY t1.b"
                ),
                ""
            );
            assert_eq!(
                &*tp_rows(db, "SELECT b FROM t1 EXCEPT SELECT b FROM t2 ORDER BY t1.b"),
                "1;3"
            );
            // Single-row VALUES has no ORDER BY columnN alias; multi-row VALUES and derived VALUES do.
            assert_eq!(
                &*tp_rows(db, "VALUES(10) UNION SELECT 3 ORDER BY column1"),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(db, "VALUES(10) UNION SELECT b FROM t1 ORDER BY column1"),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION VALUES(10) UNION SELECT 3 ORDER BY column1"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(db, "VALUES(10) UNION SELECT 3 AS column1 ORDER BY column1"),
                "3;10"
            );
            assert_eq!(
                &*tp_rows(db, "VALUES(10) UNION SELECT b FROM t1 ORDER BY t1.b"),
                "1;3;10"
            );
            assert_eq!(
                &*tp_rows(db, "VALUES(10) UNION SELECT b FROM t1 ORDER BY b"),
                "1;3;10"
            );
            assert_eq!(
                &*tp_rows(db, "VALUES(10) UNION SELECT 3 ORDER BY 1"),
                "3;10"
            );
            assert_eq!(
                &*tp_rows(db, "VALUES(2),(1) UNION SELECT 3 ORDER BY column1"),
                "1;2;3"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT b FROM t1 UNION VALUES(10),(20) UNION SELECT 3 ORDER BY column1"
                ),
                "1;3;10;20"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT * FROM (VALUES(10)) UNION SELECT 3 ORDER BY column1"
                ),
                "3;10"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT y FROM tc UNION ALL SELECT x FROM tc ORDER BY tc.x"
                ),
                "A;B;a;b"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT x FROM tc UNION SELECT y FROM tc ORDER BY tc.y"),
                "a;B"
            );
            // Prepared statement Describe/Execute parity across resets.
            let mut st =
                db.prepare("SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY main.t1.b")?;
            let mut out = Str::new();
            let ok = 'try_4: {
                loop {
                    match match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    } {
                        StepResult::Row => {
                            if !out.is_empty() {
                                out.push_str(";");
                            }
                            let v = match test_integer(&st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(e),
                            };
                            out.push_str(&Str::from(format!("{v}")));
                        }
                        StepResult::Done => break,
                    }
                }
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                let first_row = matches!(
                    match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    },
                    StepResult::Row
                ) && (match test_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == 1;
                Ok(first_row)
            };
            checked_finish(st, db)?;
            assert!(out == "1;3;30" && matches!(ok, Ok(true)));
            assert_eq!(
                &*tp_prep_err(db, "SELECT b FROM t1 UNION SELECT c FROM t1 ORDER BY t1.a"),
                "ERR:NotFound"
            );
        }
        Ok(())
    }
}

pub fn tp_rename_view(
    tag: &str,
    view_sql: &str,
    alter_sql: &str,
    extra_setup: &str,
) -> Result<Str, Error> {
    let db = Database::open_writer(&Str::from(format!("/tp_ren_{tag}")), "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec(&Str::from(format!(
        "CREATE TABLE t1(a,b,c); CREATE TABLE t2(a,b,c); CREATE TABLE t3(x,y); {extra_setup}"
    )))?;
    let _ = db.exec(&Str::from(format!("CREATE VIEW v AS {view_sql};")))?;
    let _ = db.exec(alter_sql)?;
    Ok(tp_rows(
        db,
        "SELECT sql FROM sqlite_schema WHERE type='view' AND name='v'",
    ))
}

#[test]
fn tcl_parity_compound_order_by_view_rename_tracking_preserves_semantics() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*tp_rename_view(
                "qc",
                "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY t1.b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT bb FROM t1 UNION SELECT c FROM t2 ORDER BY t1.bb"
        );
        assert_eq!(
            &*tp_rename_view(
                "qt",
                "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY t1.b",
                "ALTER TABLE t1 RENAME TO t9",
                ""
            )?,
            "CREATE VIEW v AS SELECT b FROM \"t9\" UNION SELECT c FROM t2 ORDER BY \"t9\".b"
        );
        assert_eq!(
            &*tp_rename_view(
                "mqc",
                "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY main.t1.b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT bb FROM t1 UNION SELECT c FROM t2 ORDER BY main.t1.bb"
        );
        assert_eq!(
            &*tp_rename_view(
                "mqt",
                "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY main.t1.b",
                "ALTER TABLE t1 RENAME TO t9",
                ""
            )?,
            "CREATE VIEW v AS SELECT b FROM \"t9\" UNION SELECT c FROM t2 ORDER BY main.\"t9\".b"
        );
        assert_eq!(
            &*tp_rename_view(
                "at",
                "SELECT b FROM t1 AS a UNION SELECT c FROM t2 ORDER BY a.b",
                "ALTER TABLE t1 RENAME TO t9",
                ""
            )?,
            "CREATE VIEW v AS SELECT b FROM \"t9\" AS a UNION SELECT c FROM t2 ORDER BY a.b"
        );
        assert_eq!(
            &*tp_rename_view(
                "ac",
                "SELECT b FROM t1 AS a UNION SELECT c FROM t2 ORDER BY a.b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT bb FROM t1 AS a UNION SELECT c FROM t2 ORDER BY a.bb"
        );
        assert_eq!(
            &*tp_rename_view(
                "ast",
                "SELECT b FROM t1 AS t1 UNION SELECT c FROM t2 ORDER BY t1.b",
                "ALTER TABLE t1 RENAME TO t9",
                ""
            )?,
            "CREATE VIEW v AS SELECT b FROM \"t9\" AS t1 UNION SELECT c FROM t2 ORDER BY t1.b"
        );
        assert_eq!(
            &*tp_rename_view(
                "rqc",
                "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY t2.c",
                "ALTER TABLE t2 RENAME COLUMN c TO cc",
                ""
            )?,
            "CREATE VIEW v AS SELECT b FROM t1 UNION SELECT cc FROM t2 ORDER BY t2.cc"
        );
        assert_eq!(
            &*tp_rename_view(
                "rqt",
                "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY t2.c",
                "ALTER TABLE t2 RENAME TO t9",
                ""
            )?,
            "CREATE VIEW v AS SELECT b FROM t1 UNION SELECT c FROM \"t9\" ORDER BY \"t9\".c"
        );
        assert_eq!(
            &*tp_rename_view(
                "rbc",
                "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY c",
                "ALTER TABLE t2 RENAME COLUMN c TO cc",
                ""
            )?,
            "CREATE VIEW v AS SELECT b FROM t1 UNION SELECT cc FROM t2 ORDER BY cc"
        );
        assert_eq!(
            &*tp_rename_view(
                "bas",
                "SELECT b AS b FROM t1 UNION SELECT c FROM t2 ORDER BY b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT bb AS b FROM t1 UNION SELECT c FROM t2 ORDER BY b"
        );
        assert_eq!(
            &*tp_rename_view(
                "bado",
                "SELECT b AS z FROM t1 UNION SELECT c FROM t2 ORDER BY b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT bb AS z FROM t1 UNION SELECT c FROM t2 ORDER BY bb"
        );
        assert_eq!(
            &*tp_rename_view(
                "qado",
                "SELECT b AS z FROM t1 UNION SELECT c FROM t2 ORDER BY t1.b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT bb AS z FROM t1 UNION SELECT c FROM t2 ORDER BY t1.bb"
        );
        assert_eq!(
            &*tp_rename_view(
                "qaso",
                "SELECT b AS b FROM t1 UNION SELECT c FROM t2 ORDER BY t1.b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT bb AS b FROM t1 UNION SELECT c FROM t2 ORDER BY t1.bb"
        );
        assert_eq!(
            &*tp_rename_view(
                "bada",
                "SELECT b AS z FROM t1 UNION SELECT c FROM t2 ORDER BY z",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT bb AS z FROM t1 UNION SELECT c FROM t2 ORDER BY z"
        );
        assert_eq!(
            &*tp_rename_view(
                "ridt",
                "SELECT rowid FROM t1 UNION SELECT 1 ORDER BY t1.rowid",
                "ALTER TABLE t1 RENAME TO t9",
                ""
            )?,
            "CREATE VIEW v AS SELECT rowid FROM \"t9\" UNION SELECT 1 ORDER BY \"t9\".rowid"
        );
        assert_eq!(
            &*tp_rename_view(
                "starc",
                "SELECT * FROM t1 UNION SELECT * FROM t2 ORDER BY t1.b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT * FROM t1 UNION SELECT * FROM t2 ORDER BY t1.bb"
        );
        assert_eq!(
            &*tp_rename_view(
                "start",
                "SELECT * FROM t1 UNION SELECT * FROM t2 ORDER BY t1.b",
                "ALTER TABLE t1 RENAME TO t9",
                ""
            )?,
            "CREATE VIEW v AS SELECT * FROM \"t9\" UNION SELECT * FROM t2 ORDER BY \"t9\".b"
        );
        assert_eq!(
            &*tp_rename_view(
                "vtbl",
                "SELECT b FROM v0 UNION SELECT c FROM t2 ORDER BY v0.b",
                "ALTER TABLE t1 RENAME TO t9",
                "CREATE VIEW v0 AS SELECT b FROM t1;"
            )?,
            "CREATE VIEW v AS SELECT b FROM v0 UNION SELECT c FROM t2 ORDER BY v0.b"
        );
        assert_eq!(
            &*tp_rename_view(
                "subc",
                "SELECT * FROM (SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY t1.b)",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT * FROM (SELECT bb FROM t1 UNION SELECT c FROM t2 ORDER BY t1.bb)"
        );
        assert_eq!(
            &*tp_rename_view(
                "dup",
                "SELECT b FROM t1 UNION SELECT c FROM t2 ORDER BY t1.b, t1.b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            )?,
            "CREATE VIEW v AS SELECT bb FROM t1 UNION SELECT c FROM t2 ORDER BY t1.bb, t1.bb"
        );
        // Regression: the three silent sort-column-flip scenarios must rewrite cleanly and keep sort order.
        let d1 = Database::open_writer("/tp_flip1", "")?;
        let mut d1_scope = Scoped::new(d1, Database::close);
        let d1 = &mut *d1_scope;
        let _ = d1.exec("CREATE TABLE t1(a,b,c); CREATE TABLE t2(a,b,c); INSERT INTO t1 VALUES(100,1,0),(1,100,0); INSERT INTO t2 VALUES(0,50,20); CREATE VIEW v AS SELECT b, a FROM t1 UNION SELECT c, b FROM t2 AS t1 ORDER BY t1.b; CREATE VIEW w AS SELECT * FROM v;")?;
        assert_eq!(&*tp_rows(d1, "SELECT * FROM v"), "1,100;20,50;100,1");
        let _ = d1.exec("ALTER TABLE t1 RENAME COLUMN b TO bb;")?;
        assert_eq!(
            &*tp_rows(d1, "SELECT sql FROM sqlite_schema WHERE name='v'"),
            "CREATE VIEW v AS SELECT bb, a FROM t1 UNION SELECT c, b FROM t2 AS t1 ORDER BY t1.bb"
        );
        assert_eq!(
            &*tp_rows(d1, "SELECT sql FROM sqlite_schema WHERE name='w'"),
            "CREATE VIEW w AS SELECT * FROM v"
        );
        assert_eq!(&*tp_rows(d1, "SELECT * FROM v"), "1,100;20,50;100,1");
        let _ = d1.exec("ALTER TABLE t1 RENAME TO t9;")?;
        assert_eq!(
            &*tp_rows(d1, "SELECT sql FROM sqlite_schema WHERE name='v'"),
            "CREATE VIEW v AS SELECT bb, a FROM \"t9\" UNION SELECT c, b FROM t2 AS t1 ORDER BY \"t9\".bb"
        );
        assert_eq!(&*tp_rows(d1, "SELECT * FROM v"), "1,100;20,50;100,1");
        let d2 = Database::open_writer("/tp_flip2", "")?;
        let mut d2_scope = Scoped::new(d2, Database::close);
        let d2 = &mut *d2_scope;
        let _ = d2.exec("CREATE TABLE t1(a,b,c); CREATE TABLE t2(a,b,c); CREATE TABLE t3(x,y); INSERT INTO t1 VALUES(100,1,0),(1,100,0); INSERT INTO t2 VALUES(0,50,20); INSERT INTO t3 VALUES(7,8); CREATE VIEW v AS SELECT b, a FROM t1, t3 UNION SELECT c, b FROM t2 ORDER BY b;")?;
        assert_eq!(&*tp_rows(d2, "SELECT * FROM v"), "1,100;20,50;100,1");
        let _ = d2.exec("ALTER TABLE t1 RENAME COLUMN b TO bb;")?;
        assert_eq!(
            &*tp_rows(d2, "SELECT sql FROM sqlite_schema WHERE name='v'"),
            "CREATE VIEW v AS SELECT bb, a FROM t1, t3 UNION SELECT c, b FROM t2 ORDER BY bb"
        );
        assert_eq!(&*tp_rows(d2, "SELECT * FROM v"), "1,100;20,50;100,1");
        let d3 = Database::open_writer("/tp_flip3", "")?;
        let mut d3_scope = Scoped::new(d3, Database::close);
        let d3 = &mut *d3_scope;
        let _ = d3.exec("CREATE TABLE t1(a,b,c); CREATE TABLE t2(a,b,c); INSERT INTO t1 VALUES(0,100,1),(0,1,100); INSERT INTO t2 VALUES(0,20,0); CREATE VIEW v AS SELECT t1.b, t1.c FROM t1, t2 UNION SELECT 50, b FROM t2 ORDER BY b;")?;
        assert_eq!(&*tp_rows(d3, "SELECT * FROM v"), "100,1;50,20;1,100");
        let _ = d3.exec("ALTER TABLE t1 RENAME COLUMN b TO b1;")?;
        assert_eq!(
            &*tp_rows(d3, "SELECT sql FROM sqlite_schema WHERE name='v'"),
            "CREATE VIEW v AS SELECT t1.b1, t1.c FROM t1, t2 UNION SELECT 50, b FROM t2 ORDER BY b"
        );
        assert_eq!(&*tp_rows(d3, "SELECT * FROM v"), "100,1;50,20;1,100");
        let _ = d3.exec("ALTER TABLE t2 RENAME COLUMN b TO bb;")?;
        assert_eq!(
            &*tp_rows(d3, "SELECT sql FROM sqlite_schema WHERE name='v'"),
            "CREATE VIEW v AS SELECT t1.b1, t1.c FROM t1, t2 UNION SELECT 50, bb FROM t2 ORDER BY bb"
        );
        assert_eq!(&*tp_rows(d3, "SELECT * FROM v"), "100,1;50,20;1,100");
        // Direct rename of t2.b while t1.b is still present (exact review scenario 3: no flip to t1.b).
        let d4 = Database::open_writer("/tp_flip4", "")?;
        let mut d4_scope = Scoped::new(d4, Database::close);
        let d4 = &mut *d4_scope;
        let _ = d4.exec("CREATE TABLE t1(a,b,c); CREATE TABLE t2(a,b,c); INSERT INTO t1 VALUES(0,100,1),(0,1,100); INSERT INTO t2 VALUES(0,20,0); CREATE VIEW v AS SELECT t1.b, t1.c FROM t1, t2 UNION SELECT 50, b FROM t2 ORDER BY b;")?;
        assert_eq!(&*tp_rows(d4, "SELECT * FROM v"), "100,1;50,20;1,100");
        let _ = d4.exec("ALTER TABLE t2 RENAME COLUMN b TO bb;")?;
        assert_eq!(
            &*tp_rows(d4, "SELECT sql FROM sqlite_schema WHERE name='v'"),
            "CREATE VIEW v AS SELECT t1.b, t1.c FROM t1, t2 UNION SELECT 50, bb FROM t2 ORDER BY bb"
        );
        assert_eq!(&*tp_rows(d4, "SELECT * FROM v"), "100,1;50,20;1,100");
        // CTE/subquery qualifiers are not main tables; renaming the underlying table column fails validation.
        assert!(matches!(
            tp_rename_view(
                "cte",
                "WITH cte AS (SELECT b FROM t1) SELECT b FROM cte UNION SELECT c FROM t2 ORDER BY cte.b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            ),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            tp_rename_view(
                "sub",
                "SELECT s.b FROM (SELECT b FROM t1) s UNION SELECT c FROM t2 ORDER BY s.b",
                "ALTER TABLE t1 RENAME COLUMN b TO bb",
                ""
            ),
            Err(Error::NotFound)
        ));
        Ok(())
    }
}

#[test]
fn tcl_parity_parenthesized_subquery_in_in_list_unwraps_to_membership() -> TestResult {
    {
        let _fs = MemRoot::new();

        for &fp in ["1", "0"].iter() {
            let db = Database::open_writer(&Str::from(format!("/tp_in_paren_{fp}")), "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp}; CREATE TABLE t1(x INT PRIMARY KEY, y INT); INSERT INTO t1 VALUES(1,100),(2,200),(3,300),(4,400); CREATE TABLE t2(a INT); INSERT INTO t2 VALUES(2),(4);")))?;
            // Extra wrapping parens around SELECT / VALUES / WITH / compound act as IN subquery, not scalar.
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((SELECT a FROM t2)) ORDER BY x"
                ),
                "2;4"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN (((SELECT a FROM t2))) ORDER BY x"
                ),
                "2;4"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN (((((SELECT a FROM t2))))) ORDER BY x"
                ),
                "2;4"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x NOT IN ((SELECT a FROM t2)) ORDER BY x"
                ),
                "1;3"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((SELECT a FROM t2 WHERE 0)) ORDER BY x"
                ),
                ""
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x NOT IN ((SELECT a FROM t2 WHERE 0)) ORDER BY x"
                ),
                "1;2;3;4"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT NULL IN ((SELECT a FROM t2 WHERE 0)), NULL NOT IN ((SELECT a FROM t2 WHERE 0))"
                ),
                "0,1"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((VALUES(2),(4))) ORDER BY x"
                ),
                "2;4"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((SELECT a FROM t2 UNION SELECT 1)) ORDER BY x"
                ),
                "1;2;4"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((WITH c AS (SELECT 2 UNION SELECT 4) SELECT * FROM c)) ORDER BY x"
                ),
                "2;4"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((SELECT x FROM t1 WHERE x <= 2)) AND x IN ((SELECT x FROM t1 WHERE x >= 2))"
                ),
                "2"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((SELECT x FROM t1 ORDER BY x DESC LIMIT 2)) ORDER BY x"
                ),
                "3;4"
            );
            assert_eq!(
                &*tp_rows(db, "SELECT x FROM t1 WHERE x IN ((SELECT NULL)) ORDER BY x"),
                ""
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x NOT IN ((SELECT NULL)) ORDER BY x"
                ),
                ""
            );
            // Correlated SelfIn still works inside extra parens.
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((SELECT s.x FROM t1 AS s WHERE s.x = t1.x)) ORDER BY x"
                ),
                "1;2;3;4"
            );
            // Parameterized parenthesized subquery preserves slot offsets.
            let rs = db.query_params(
                "SELECT x FROM t1 WHERE x IN ((SELECT a FROM t2 WHERE a >= ?1)) ORDER BY x",
                &[OwnedVal::Int(2)],
            )?;
            assert!(rs.rows.len() == 2 && rs.rows[0].vals.len() == 1 && rs.rows[1].vals.len() == 1);
            assert!(
                matches!(rs.rows[0].vals[0], OwnedVal::Int(2))
                    && matches!(rs.rows[1].vals[0], OwnedVal::Int(4))
            );
            // Non-subquery expressions and multi-element lists stay scalar-in-InList.
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((SELECT a FROM t2) + 0) ORDER BY x"
                ),
                "2"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((SELECT a FROM t2), 99) ORDER BY x"
                ),
                "2"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN (((SELECT 1)), ((SELECT 3))) ORDER BY x"
                ),
                "1;3"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((SELECT a FROM t2 WHERE 0), 3) ORDER BY x"
                ),
                "3"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x NOT IN ((SELECT a FROM t2 WHERE 0), 3) ORDER BY x"
                ),
                ""
            );
            assert_eq!(
                &*tp_rows(db, "SELECT x FROM t1 WHERE x IN (((2))) ORDER BY x"),
                "2"
            );
            assert_eq!(
                &*tp_rows(
                    db,
                    "SELECT x FROM t1 WHERE x IN ((VALUES(2),(4)), 1) ORDER BY x"
                ),
                "1;2"
            );
            // Multi-column subquery and invalid compound-in-parens stay rejected.
            assert_eq!(
                &*tp_prep_err(db, "SELECT x FROM t1 WHERE x IN ((SELECT a, a FROM t2))"),
                "ERR:Unsupported"
            );
            assert_eq!(
                &*tp_prep_err(
                    db,
                    "SELECT x FROM t1 WHERE x IN (((SELECT a FROM t2) UNION SELECT 1))"
                ),
                "ERR:Sql"
            );
            assert_eq!(
                &*tp_prep_err(db, "SELECT x FROM t1 WHERE x IN ((SELECT 1)"),
                "ERR:Sql"
            );
            assert_eq!(
                &*tp_prep_err(db, "SELECT x FROM t1 WHERE x IN ((2, 4))"),
                "ERR:Sql"
            );
        }
        Ok(())
    }
}

#[test]
fn tcl_parity_join_modifier_bitmask_and_bare_outer_alias_rejection() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/tp_join", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t1(a INT, b INT); INSERT INTO t1 VALUES(1,2),(3,4); CREATE TABLE t2(b INT, c INT); INSERT INTO t2 VALUES(2,9);")?;
        // Reordered and repeated valid supported JOIN modifiers.
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT t1.a, t2.c FROM t1 OUTER LEFT JOIN t2 ON t1.b=t2.b ORDER BY t1.a"
            ),
            "1,9;3,NULL"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT t1.a, t2.c FROM t1 LEFT LEFT LEFT JOIN t2 ON t1.b=t2.b ORDER BY t1.a"
            ),
            "1,9;3,NULL"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT t1.a, t2.c FROM t1 OUTER LEFT OUTER JOIN t2 ON t1.b=t2.b ORDER BY t1.a"
            ),
            "1,9;3,NULL"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT t1.a, t2.c FROM t1 OUTER OUTER LEFT JOIN t2 ON t1.b=t2.b ORDER BY t1.a"
            ),
            "1,9;3,NULL"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT t1.a, t2.c FROM t1 INNER CROSS INNER JOIN t2 ON t1.b=t2.b"
            ),
            "1,9"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT t1.a, t2.c FROM t1 CROSS CROSS JOIN t2 ON t1.b=t2.b"
            ),
            "1,9"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT t1.a, t2.c FROM t1 INNER INNER JOIN t2 ON t1.b=t2.b"
            ),
            "1,9"
        );
        // Also works inside CREATE VIEW (StoredRead).
        let _ =
            db.exec("CREATE VIEW vj AS SELECT t1.a, t2.c FROM t1 OUTER LEFT JOIN t2 ON t1.b=t2.b")?;
        assert_eq!(&*tp_rows(db, "SELECT * FROM vj ORDER BY a"), "1,9;3,NULL");
        // Valid-but-unsupported JOIN combinations report Unsupported.
        for &unsup in [
            "SELECT * FROM t1 OUTER LEFT NATURAL JOIN t2",
            "SELECT * FROM t1 LEFT NATURAL OUTER JOIN t2",
            "SELECT * FROM t1 OUTER NATURAL LEFT JOIN t2",
            "SELECT * FROM t1 INNER NATURAL JOIN t2",
            "SELECT * FROM t1 CROSS NATURAL JOIN t2",
            "SELECT * FROM t1 NATURAL JOIN t2",
            "SELECT * FROM t1 RIGHT JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 OUTER FULL JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 LEFT RIGHT JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 FULL LEFT JOIN t2 ON t1.b=t2.b",
        ]
        .iter()
        {
            assert_eq!(&*tp_prep_err(db, unsup), "ERR:Unsupported");
        }
        // Invalid JOIN combinations and bare OUTER aliases report Sql.
        // SQLite 3.55.0 joinop grammar allows at most 3 modifiers before JOIN.
        for &bad in [
            "SELECT * FROM t1 OUTER JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 OUTER NATURAL JOIN t2",
            "SELECT * FROM t1 NATURAL OUTER JOIN t2",
            "SELECT * FROM t1 INNER OUTER JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 CROSS OUTER JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 INNER LEFT JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 CROSS LEFT JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 LEFT NATURAL INNER JOIN t2",
            "SELECT * FROM t1 RIGHT INNER JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 FULL INNER JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 OUTER",
            "SELECT * FROM (SELECT 1) OUTER",
            "SELECT 1 OUTER",
            "SELECT * FROM t1 OUTER WHERE 1",
            "SELECT * FROM t1 LEFT WHERE 1",
            "SELECT * FROM t1 RIGHT WHERE 1",
            "SELECT * FROM t1 INNER INNER INNER INNER JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 LEFT LEFT LEFT LEFT JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 LEFT OUTER LEFT OUTER JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 INNER CROSS INNER CROSS JOIN t2 ON t1.b=t2.b",
            "SELECT * FROM t1 NATURAL LEFT OUTER NATURAL JOIN t2",
            "SELECT * FROM t1 OUTER LEFT OUTER FULL JOIN t2 ON t1.b=t2.b",
        ]
        .iter()
        {
            assert_eq!(&*tp_prep_err(db, bad), "ERR:Sql");
        }
        // Explicit AS OUTER and quoted "OUTER" aliases stay allowed.
        assert_eq!(
            &*tp_rows(db, "SELECT OUTER.a FROM t1 AS OUTER ORDER BY a"),
            "1;3"
        );
        assert_eq!(&*tp_rows(db, "SELECT 1 AS OUTER"), "1");
        assert_eq!(&*tp_rows(db, "SELECT 1 \"OUTER\""), "1");
        assert_eq!(
            &*tp_rows(db, "SELECT \"OUTER\".a FROM t1 \"OUTER\" ORDER BY a"),
            "1;3"
        );
        Ok(())
    }
}

#[test]
fn tcl_parity_string_agg_if_variadic_iif_and_negated_hex_i64_min() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/tp_fn", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(a INT, b TEXT); INSERT INTO t VALUES(1,'a'),(2,'b'),(3,NULL),(4,'a'); CREATE TABLE te(b TEXT); INSERT INTO te VALUES(''),(''),(NULL);")?;
        // string_agg(X, Y) strict 2-arg aggregate (SQLite 3.44+).
        assert_eq!(&*tp_rows(db, "SELECT string_agg(b, ',') FROM t"), "a,b,a");
        assert_eq!(&*tp_rows(db, "SELECT STRING_AGG(b, '|') FROM t"), "a|b|a");
        assert_eq!(&*tp_rows(db, "SELECT string_agg(b, NULL) FROM t"), "aba");
        assert_eq!(
            &*tp_rows(db, "SELECT string_agg(b, ''), string_agg(b, 0) FROM t"),
            "aba,a0b0a"
        );
        assert_eq!(
            &*tp_rows(db, "SELECT string_agg(b, ','), string_agg(b, NULL) FROM te"),
            ",,"
        );
        assert_eq!(
            &*tp_rows(db, "SELECT string_agg(ALL b, ',') FROM t"),
            "a,b,a"
        );
        assert_eq!(
            &*tp_rows(db, "SELECT string_agg(b, ',') FILTER (WHERE a < 4) FROM t"),
            "a,b"
        );
        assert_eq!(
            &*tp_rows(db, "SELECT string_agg(b, ',') FROM t WHERE 0"),
            "NULL"
        );
        assert_eq!(&*tp_rows(db, "SELECT string_agg(NULL, ',') FROM t"), "NULL");
        for &bad in [
            "SELECT string_agg() FROM t",
            "SELECT string_agg(*) FROM t",
            "SELECT string_agg(b) FROM t",
            "SELECT string_agg(b, ',', 'x') FROM t",
            "SELECT string_agg(DISTINCT b, ',') FROM t",
        ]
        .iter()
        {
            assert_eq!(&*tp_prep_err(db, bad), "ERR:Sql");
        }
        assert_eq!(
            &*tp_prep_err(db, "SELECT a FROM t ORDER BY string_agg(b, ',')"),
            "ERR:Unsupported"
        );
        let _ = db.exec("CREATE VIEW vsa AS SELECT string_agg(b, ',') AS s FROM t")?;
        assert_eq!(&*tp_rows(db, "SELECT s FROM vsa"), "a,b,a");
        // if(...) synonym and variadic 2+-arg iif(...) (SQLite 3.48+).
        assert_eq!(
            &*tp_rows(db, "SELECT if(1,'a','b'), if(0,'a','b'), if(NULL,'a','b')"),
            "a,b,b"
        );
        assert_eq!(
            &*tp_rows(db, "SELECT if(1,'a'), if(0,'a'), if(NULL,'a')"),
            "a,NULL,NULL"
        );
        assert_eq!(
            &*tp_rows(db, "SELECT iif(1,'a'), iif(0,'a'), iif(NULL,'a')"),
            "a,NULL,NULL"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT iif(0,'a',1,'b'), iif(0,'a',0,'b'), iif(0,'a',0,'b','c')"
            ),
            "b,NULL,c"
        );
        assert_eq!(&*tp_rows(db, "SELECT if(0,'a',0,'b',1,'c','d')"), "c");
        // Short-circuit: untaken branch errors are not evaluated (confirm both error when taken).
        assert_eq!(
            &*tp_rows(db, "SELECT 'a' LIKE 'a' ESCAPE 'ab'"),
            "ERR:Unsupported"
        );
        assert!(matches!(db.query("SELECT zeroblob(1000000000000)"), Err(_)));
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT if(1,'ok', 'a' LIKE 'a' ESCAPE 'ab'), iif(1,'ok', zeroblob(1000000000000))"
            ),
            "ok,ok"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT iif(1,'ok', 'a' LIKE 'a' ESCAPE 'ab', 'bad'), if(0, 'a' LIKE 'a' ESCAPE 'ab', 1, 'second', 'a' LIKE 'a' ESCAPE 'ab')"
            ),
            "ok,second"
        );
        for &bad in [
            "SELECT if()",
            "SELECT if(1)",
            "SELECT iif()",
            "SELECT iif(1)",
        ]
        .iter()
        {
            assert_eq!(&*tp_prep_err(db, bad), "ERR:Sql");
        }
        let _ = db.exec("CREATE VIEW vif AS SELECT if(1,'yes','no') AS r")?;
        assert_eq!(&*tp_rows(db, "SELECT r FROM vif"), "yes");
        // Unary-negated hex 0x8000000000000000 rejected (SQLite 3.55.0).
        for &bad in [
            "SELECT -0x8000000000000000",
            "SELECT -0X8000000000000000",
            "SELECT -0x8000_0000_0000_0000",
            "SELECT -0x00008000000000000000",
            "SELECT -(0x8000000000000000)",
            "SELECT -((0x8000000000000000))",
            "SELECT -(+0x8000000000000000)",
            "SELECT -+0x8000000000000000",
            "SELECT +-0x8000000000000000",
            "SELECT -(-0x8000000000000000)",
            "SELECT -0x8000000000000000 COLLATE BINARY",
            "SELECT -0x8000000000000000 + 1",
        ]
        .iter()
        {
            assert_eq!(&*tp_prep_err(db, bad), "ERR:Sql");
        }
        // Positive, other hex values, COLLATE-wrapped, decimal, and binary sub stay valid.
        assert_eq!(
            &*tp_rows(db, "SELECT 0x8000000000000000, typeof(0x8000000000000000)"),
            "-9223372036854775808,integer"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT -0x7fffffffffffffff, -0x8000000000000001, -0xffffffffffffffff, -0x0"
            ),
            "-9223372036854775807,9223372036854775807,1,0"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT typeof(-(0x8000000000000000 COLLATE BINARY)), typeof(0 - 0x8000000000000000), typeof(-(-9223372036854775808)), typeof(-CAST(0x8000000000000000 AS INTEGER))"
            ),
            "real,real,real,real"
        );
        Ok(())
    }
}

#[test]
fn tcl_parity_honest_unsupported_for_with_dml_limit_subquery_and_aggregate_order_by() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/tp_unsup", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(a INT, b TEXT); INSERT INTO t VALUES(1,'a'),(2,'b');")?;
        // WITH ... INSERT/UPDATE/DELETE/REPLACE -> Unsupported; WITH ... CREATE/DROP -> Sql.
        for &unsup in [
            "WITH c AS (SELECT 1) INSERT INTO t VALUES(3,'c')",
            "WITH c AS (SELECT 1) UPDATE t SET a=a+1",
            "WITH c AS (SELECT 1) DELETE FROM t WHERE a=1",
            "WITH c AS (SELECT 1) REPLACE INTO t VALUES(3,'c')",
            "WITH c AS (SELECT ?1) INSERT INTO t VALUES(3,'c')",
        ]
        .iter()
        {
            assert_eq!(&*tp_prep_err(db, unsup), "ERR:Unsupported");
        }
        assert_eq!(
            &*tp_prep_err(db, "  WITH c AS (SELECT 1) INSERT INTO t VALUES(3,'c')"),
            "ERR:Unsupported"
        );
        // Unslotted exec/query leave allow_with_dml=false so nested unslotted paths stay Sql.
        assert_eq!(
            &*tp_exec_err(db, "WITH c AS (SELECT 1) INSERT INTO t VALUES(3,'c')"),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_exec_err(db, "WITH c AS (SELECT 1) DELETE FROM t"),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_prep_err(db, "WITH c AS (SELECT 1) DELETE FROM t"),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_prep_err(db, "WITH c AS (SELECT 1) CREATE TABLE u(x)"),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_prep_err(db, "WITH c AS (SELECT 1) DROP TABLE t"),
            "ERR:Sql"
        );
        // Non-top-level WITH ... DML is a syntax error in SQLite 3.55.0, not Unsupported.
        for &bad in [
            "CREATE VIEW vw AS WITH c AS (SELECT 1) INSERT INTO t VALUES(3,'c')",
            "SELECT (WITH c AS (SELECT 1) INSERT INTO t VALUES(3,'c'))",
            "SELECT * FROM (WITH c AS (SELECT 1) DELETE FROM t)",
            "SELECT 1 WHERE 1 IN (WITH c AS (SELECT 1) DELETE FROM t)",
            "SELECT 1 WHERE EXISTS (WITH c AS (SELECT 1) UPDATE t SET a=1)",
            "WITH a AS (WITH c AS (SELECT 1) DELETE FROM t) SELECT * FROM a",
            "WITH a AS (WITH c AS (SELECT 1) DELETE FROM t) SELECT 1",
            "INSERT INTO t WITH c AS (SELECT 1) DELETE FROM t",
            "UPDATE t SET a = (WITH c AS (SELECT 1) DELETE FROM t)",
            "DELETE FROM t WHERE EXISTS (WITH c AS (SELECT 1) DELETE FROM t)",
        ]
        .iter()
        {
            assert_eq!(&*tp_prep_err(db, bad), "ERR:Sql");
            assert_eq!(&*tp_exec_err(db, bad), "ERR:Sql");
        }
        assert_eq!(
            &*tp_rows(
                db,
                "WITH a AS (WITH c AS (SELECT 1) DELETE FROM t) SELECT 1"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(db, "INSERT INTO t WITH c AS (SELECT 1) DELETE FROM t"),
            "ERR:Sql"
        );
        // Subquery in LIMIT/OFFSET -> Unsupported; bare aggregate (alone or combined with subquery) -> Sql.
        assert_eq!(
            &*tp_prep_err(db, "SELECT a FROM t ORDER BY a LIMIT (SELECT 1)"),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_prep_err(db, "SELECT a FROM t ORDER BY a LIMIT 10 OFFSET (SELECT 1)"),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_prep_err(
                db,
                "SELECT a FROM t ORDER BY a LIMIT (SELECT count(*) FROM t)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_prep_err(db, "SELECT a FROM t ORDER BY a LIMIT count(*)"),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_prep_err(db, "SELECT a FROM t ORDER BY a LIMIT sum(a)"),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_prep_err(db, "SELECT a FROM t ORDER BY a LIMIT count(*) + (SELECT 1)"),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_prep_err(db, "SELECT a FROM t ORDER BY a LIMIT (SELECT 1) + count(*)"),
            "ERR:Sql"
        );
        // Aggregate ORDER BY (valid syntax & arity, no *, no nested agg) -> Unsupported.
        for &unsup in [
            "SELECT group_concat(b ORDER BY a) FROM t",
            "SELECT group_concat(b ORDER BY a DESC, b NULLS FIRST) FROM t",
            "SELECT group_concat(b ORDER BY a COLLATE NOCASE NULLS LAST) FROM t",
            "SELECT group_concat(b ORDER BY a) FILTER (WHERE a > 0) FROM t",
            "SELECT group_concat(DISTINCT b ORDER BY a) FROM t",
            "SELECT string_agg(b, ',' ORDER BY a DESC) FROM t",
            "SELECT count(ORDER BY a) FROM t",
            "SELECT count(ALL ORDER BY a) FROM t",
            "SELECT count(ALL a ORDER BY a) FROM t",
            "SELECT count(DISTINCT a ORDER BY a) FROM t",
            "SELECT sum(a ORDER BY a) FROM t",
            "SELECT min(a ORDER BY a) FROM t",
            "SELECT max(a ORDER BY a) FROM t",
            "SELECT count(ORDER BY a) OVER () FROM t",
            "SELECT count(ALL ORDER BY a) OVER () FROM t",
            "SELECT count(ORDER BY a) OVER w FROM t WINDOW w AS ()",
            "SELECT count(ORDER BY a) FILTER (WHERE a > 0) OVER () FROM t",
            "SELECT count(1 ORDER BY 1) OVER FROM t",
            "SELECT count(1 ORDER BY 1) OVER, 2 FROM t",
            "SELECT count(1 ORDER BY 1) OVER UNION SELECT 2",
            "SELECT count(1 ORDER BY 1) OVER INTERSECT SELECT 1",
            "SELECT count(1 ORDER BY 1) OVER EXCEPT SELECT 2",
            "SELECT (SELECT sum(a ORDER BY b) FROM t)",
        ]
        .iter()
        {
            assert_eq!(&*tp_prep_err(db, unsup), "ERR:Unsupported");
        }
        // Invalid aggregate ORDER BY forms stay Sql.
        for &bad in [
            "SELECT count(* ORDER BY a) FROM t",
            "SELECT count(DISTINCT ORDER BY a) FROM t",
            "SELECT sum(ORDER BY a) FROM t",
            "SELECT group_concat(ORDER BY a) FROM t",
            "SELECT group_concat(b ORDER BY) FROM t",
            "SELECT group_concat(b ORDER BY a,) FROM t",
            "SELECT group_concat(b ORDER BY a EXTRA) FROM t",
            "SELECT group_concat(b ORDER BY max(a)) FROM t",
            "SELECT group_concat(DISTINCT b, ',' ORDER BY a) FROM t",
            "SELECT string_agg(b ORDER BY a) FROM t",
            "SELECT string_agg(DISTINCT b ORDER BY a) FROM t",
            "SELECT min(1, 2 ORDER BY 1) FROM t",
            "SELECT abs(a ORDER BY a) FROM t",
            "SELECT group_concat(b ORDER BY a) OVER () FROM t",
            "SELECT count(1 ORDER BY 1) OVER (PARTITION BY a) FROM t",
            "SELECT group_concat(b ORDER BY a) OVER 'w' FROM t",
            "SELECT count(1 ORDER BY 1) OVER 'FROM' FROM t",
            "SELECT group_concat(b ORDER BY a) OVER \"w\" FROM t",
            "SELECT group_concat(b ORDER BY a) FILTER (WHERE a > 0) OVER () FROM t",
            "SELECT group_concat(b ORDER BY a) FILTER (WHERE a > 0) OVER 'w' FROM t",
            "SELECT group_concat(b ORDER BY a) FILTER (BAD) FROM t",
            "SELECT a FROM t LIMIT sum(1 ORDER BY 1)",
            "SELECT 1 LIMIT count(1 ORDER BY 1) + 1",
            "SELECT 1 LIMIT 1 OFFSET sum(1 ORDER BY 1)",
            "SELECT count(1 ORDER BY 1) FROM t WHERE",
            "SELECT sum(a ORDER BY b) FROM t WHERE 1 =",
            "SELECT count(1 ORDER BY 1) FROM t WHERE 1 = 1 GARBAGE",
            "SELECT count(1 ORDER BY sum(1 ORDER BY 1)) FROM t",
        ]
        .iter()
        {
            assert_eq!(&*tp_prep_err(db, bad), "ERR:Sql");
        }
        Ok(())
    }
}
