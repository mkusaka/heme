use super::*;

#[test]
fn empty_qualifier_skips_unaliased_derived_tables_and_star_expansion_matches_sqlite() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/bind.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t1(a INT, b INT); INSERT INTO t1 VALUES (1, 2); CREATE TABLE t2(A INT, c INT); INSERT INTO t2 VALUES (9, 3); CREATE TABLE t3(a INT, d INT); INSERT INTO t3 VALUES (1, 4);")?;
        let _ = db.exec("CREATE TABLE td(c INT); INSERT INTO td VALUES (6); CREATE TABLE tr(rowid INT, c INT); INSERT INTO tr VALUES (7, 8); CREATE TABLE tj(json INT); INSERT INTO tj VALUES (8); CREATE TABLE te(z INT); INSERT INTO te VALUES (5); CREATE VIEW v1 AS SELECT a FROM t1;")?;
        let not_found: &[Str] = &[
            Str::lit("SELECT \"\".* FROM (SELECT 1 AS a)"),
            Str::lit("SELECT \"\".a FROM (SELECT 1 AS a)"),
            Str::lit("SELECT \"\".* FROM (VALUES (1))"),
            Str::lit("SELECT \"\".column1 FROM (VALUES (1))"),
            Str::lit("SELECT a FROM (SELECT 1 AS a) WHERE \"\".a = 1"),
            Str::lit("SELECT a FROM (SELECT 1 AS a) ORDER BY \"\".a"),
            Str::lit("SELECT (SELECT \"\".a + 0) FROM (SELECT 1 AS a)"),
        ];
        for sql in not_found.iter() {
            assert!(matches!(db.query(sql), Err(Error::NotFound)));
        }
        assert!(matches!(
            db.query("SELECT \"\".* FROM (SELECT 1 AS a) AS \"\"")?.rows[0].vals[0],
            OwnedVal::Int(1)
        ));
        let r_et = db.query("SELECT \"\".* FROM (SELECT 1 AS a), te AS \"\"")?;
        assert_eq!(r_et.columns.len() as u64, 1);
        assert!(matches!(r_et.rows[0].vals[0], OwnedVal::Int(5)));
        assert!(matches!(db.query("WITH \"\" AS (SELECT 5 AS z) SELECT (SELECT \"\".z FROM (SELECT 99 AS z)) FROM \"\"")?.rows[0].vals[0], OwnedVal::Int(5)));
        assert!(matches!(
            db.query("SELECT (SELECT \"\".z + 0) FROM (SELECT 1 AS z), te AS \"\"")?
                .rows[0]
                .vals[0],
            OwnedVal::Int(5)
        ));
        assert!(matches!(db.query("WITH \"\" AS (SELECT 5 AS z) SELECT (SELECT (SELECT \"\".z + 0) FROM (SELECT 99 AS z)) FROM \"\"")?.rows[0].vals[0], OwnedVal::Int(5)));
        assert!(matches!(
            db.query("SELECT (SELECT \"\".a + 0) FROM (SELECT 1 AS a) AS \"\"")?
                .rows[0]
                .vals[0],
            OwnedVal::Int(1)
        ));
        let ambig: &[Str] = &[
            Str::lit("SELECT * FROM t1, t1"),
            Str::lit("SELECT t1.* FROM t1, t1"),
            Str::lit("SELECT * FROM t1 AS x, t2 AS X"),
            Str::lit("SELECT x.* FROM t1 AS x, t2 AS x WHERE 0"),
            Str::lit("SELECT * FROM t1 AS x, v1 AS x"),
            Str::lit("SELECT * FROM (SELECT 1 AS a) AS x, (SELECT 2 AS a) AS x"),
            Str::lit("SELECT x.* FROM (SELECT 1 AS a) AS x, (SELECT 2 AS a) AS x"),
            Str::lit("SELECT * FROM (SELECT 1 AS a) AS \"\", (SELECT 2 AS a) AS \"\""),
            Str::lit("SELECT * FROM te AS \"\", te AS \"\""),
            Str::lit("WITH c AS (SELECT 1 AS a) SELECT * FROM c, (SELECT 2 AS a) AS c"),
            Str::lit("SELECT * FROM (SELECT 1 AS a, 2 AS a) AS x, (SELECT 3 AS \"a:1\") AS x"),
            Str::lit("SELECT * FROM json_each('[1]') AS x, tj AS x"),
            Str::lit("SELECT * FROM sqlite_schema AS x, sqlite_master AS x"),
            Str::lit("SELECT * FROM t1 AS x JOIN t2 AS x USING (a) JOIN t3 AS x ON 1=1"),
            Str::lit(
                "SELECT y.* FROM t1 AS x LEFT JOIN t2 AS y USING (a) LEFT JOIN t3 AS y ON 1=1",
            ),
            Str::lit(
                "SELECT y.a FROM t1 AS x LEFT JOIN t2 AS y USING (a) LEFT JOIN t3 AS y ON 1=1",
            ),
            Str::lit(
                "SELECT (SELECT y.a + 0) FROM t1 AS x LEFT JOIN t2 AS y USING (a) LEFT JOIN t3 AS y ON 1=1",
            ),
            Str::lit("SELECT (SELECT x.rowid + 0) FROM t1 AS x LEFT JOIN t2 AS x USING (a)"),
        ];
        for sql in ambig.iter() {
            assert!(matches!(db.query(sql), Err(Error::Ambiguous)));
        }
        let ok_len: &[(Str, u64)] = &[
            (Str::lit("SELECT x.* FROM t1 AS x, td AS x"), 3),
            (Str::lit("SELECT * FROM t1 AS x, tr AS x"), 4),
            (
                Str::lit("SELECT * FROM (SELECT 1 AS a), (SELECT 2 AS a)"),
                2,
            ),
            (Str::lit("SELECT * FROM t1 AS x, (SELECT 2 AS a) AS x"), 3),
            (
                Str::lit("WITH c AS (SELECT 1 AS a) SELECT c.* FROM t1 AS c, c"),
                3,
            ),
            (
                Str::lit("SELECT * FROM json_each('[1]') AS x, (SELECT 1 AS key) AS x"),
                9,
            ),
            (
                Str::lit("SELECT * FROM te AS \"\", (SELECT 1 AS z) AS \"\""),
                2,
            ),
            (Str::lit("SELECT y.* FROM t1 AS x, t2 AS y, t1 AS x"), 2),
            (
                Str::lit("SELECT * FROM t1 AS x LEFT JOIN t2 AS x USING (a)"),
                3,
            ),
        ];
        for (sql, want) in ok_len.iter() {
            assert_eq!(db.query(sql)?.columns.len() as u64, *want);
        }
        let r_u = db.query("SELECT x.* FROM t1 AS x LEFT JOIN t2 AS x USING (a)")?;
        assert_eq!(&*r_u.columns[2].name, "A");
        assert!(matches!(r_u.rows[0].vals[2], OwnedVal::Int(1)));
        assert!(matches!(r_u.rows[0].vals[3], OwnedVal::Null));
        let r_ux = db.query("SELECT x.A FROM t1 AS x LEFT JOIN t2 AS x USING (a)")?;
        assert_eq!(&*r_ux.columns[0].name, "a");
        assert!(matches!(r_ux.rows[0].vals[0], OwnedVal::Int(1)));
        assert!(matches!(
            db.query(
                "SELECT y.* FROM t1 AS x LEFT JOIN t2 AS y USING (a) LEFT JOIN t3 AS y USING (a)"
            )?
            .rows[0]
                .vals[2],
            OwnedVal::Null
        ));
        assert!(matches!(
            db.query("SELECT x.* FROM t1 AS x LEFT JOIN (SELECT 9 AS a) AS x USING (a)")?
                .rows[0]
                .vals[2],
            OwnedVal::Null
        ));
        assert!(matches!(
            db.query("SELECT (SELECT x.a + 0) FROM t1 AS x LEFT JOIN t2 AS x USING (a)")?
                .rows[0]
                .vals[0],
            OwnedVal::Int(1)
        ));
        assert!(matches!(db.query("SELECT (SELECT y.a + 0) FROM t1 AS x LEFT JOIN t2 AS y USING (a) LEFT JOIN t3 AS y USING (a)")?.rows[0].vals[0], OwnedVal::Null));
        Ok(())
    }
}
