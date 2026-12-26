use super::*;

#[test]
fn untyped_join_grouped_maxima_stay_below_the_join_step_limit() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/groups.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE events(at INTEGER PRIMARY KEY, stamp INTEGER); INSERT INTO events VALUES(1, 1);")?;
        let mut count: u64 = 1;
        for _ in 0u64..13 {
            let _ = db.exec(&format!(
                "INSERT INTO events(stamp) SELECT stamp + {count} FROM events;"
            ))?;
            count *= 2;
        }
        // Each nested loop would visit 4,096 × 8,192 pairs, over the 25M step limit.
        let groups = "(SELECT max(stamp) AS last FROM events GROUP BY (stamp-1)/2)";
        let rows = db.query(&format!(
            "SELECT count(*) FROM events e JOIN {groups} g ON e.stamp=g.last"
        ))?;
        assert!(matches!(rows.outcome.plan, Plan::HashJoin));
        assert!(matches!(&rows.rows[0].vals[0], OwnedVal::Int(n) if *n == 4096));
        assert_eq!(
            &*mc_rows(
                db,
                &format!("SELECT count(*) FROM {groups} g JOIN events e ON e.at=g.last")
            )?,
            "4096\n"
        );
        let _ = db.exec("CREATE TABLE saved(last); INSERT INTO saved SELECT max(stamp) FROM events GROUP BY (stamp-1)/2;")?;
        let saved = db.query("SELECT count(*) FROM saved JOIN events e ON e.stamp=saved.last")?;
        assert!(matches!(saved.outcome.plan, Plan::HashJoin));
        assert!(matches!(&saved.rows[0].vals[0], OwnedVal::Int(n) if *n == 4096));
        Ok(())
    }
}

#[test]
fn untyped_join_storage_classes_affinity_and_collations_match_sqlite() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/affinity.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let setup = "CREATE TABLE u(k);
INSERT INTO u VALUES(1),(1.0),('1'),('01'),(x'31'),(NULL),('a'),('A'),('a '),(1.5);
CREATE TABLE n(k INTEGER);
INSERT INTO n VALUES(1),(1.5),('a'),(x'31'),(NULL);
CREATE TABLE t(k TEXT);
INSERT INTO t VALUES('1'),('1.0'),('01'),('a'),(x'31'),(NULL);";
        let _ = db.exec(setup)?;
        let grouped = "(SELECT rowid AS i, max(k) AS k FROM u GROUP BY rowid)";
        let stock = b8_has_stock();
        for (from, predicate) in [(format!("u.rowid,m.i FROM u JOIN {grouped} m"), "u.k=m.k".to_string()), (format!("a.i,m.i FROM {grouped} a JOIN {grouped} m"), "a.k=m.k COLLATE BINARY".to_string()), (format!("a.i,m.i FROM {grouped} a JOIN {grouped} m"), "a.k=m.k COLLATE NOCASE".to_string()), (format!("u.rowid,m.i FROM u JOIN {grouped} m"), "m.k=u.k COLLATE RTRIM".to_string()), ("n.rowid,u.rowid FROM n CROSS JOIN u".to_string(), "n.k=u.k".to_string()), (format!("n.rowid,m.i FROM {grouped} m JOIN n"), "n.k=m.k".to_string()), ("t.rowid,u.rowid FROM t JOIN u".to_string(), "u.k=t.k".to_string()), (format!("t.rowid,m.i FROM t JOIN {grouped} m"), "t.k=m.k".to_string()), ("m.i,t.rowid FROM (SELECT rowid AS i,k/1 AS k FROM n) m JOIN t".to_string(), "t.k=m.k".to_string()), ("t.rowid,coalesce(m.i,0) FROM t LEFT JOIN (SELECT rowid AS i,k/1 AS k FROM n WHERE rowid=1) m".to_string(), "t.k=m.k AND t.rowid=m.i".to_string()), ("n.rowid,m.i FROM n JOIN (SELECT rowid AS i,avg(k) AS k FROM u GROUP BY rowid) m".to_string(), "m.k=n.k".to_string()), (format!("n.rowid,coalesce(m.i,0) FROM n LEFT JOIN {grouped} m"), "m.k=n.k AND m.i>1".to_string())].iter() {
let sql = format!("SELECT {from} ON {predicate} ORDER BY 1,2");
assert!(matches!(db.query(&sql)?.outcome.plan, Plan::HashJoin));
let got = mc_rows(db, &sql)?;
// OR forces the scalar comparison even when sqlite3 is unavailable.
assert_eq!(&*got, &*mc_rows(db, &format!("SELECT {from} ON ({predicate} OR 0) ORDER BY 1,2"))?);
if stock {
assert_eq!(&*got, &*b8_stock(":memory:", &format!("{setup} {sql}"))?);
}
}
        Ok(())
    }
}

#[test]
fn untyped_join_derived_text_values_compare_numerically_through_views() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/views.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let scalar = "SELECT (SELECT 1 UNION ALL SELECT k FROM t) AS k";
        let setup = format!("CREATE TABLE t(k TEXT); CREATE VIEW v AS {scalar};");
        let _ = db.exec(&setup)?;
        let aggregate = "(SELECT max(1.0) AS k)";
        let stock = b8_has_stock();
        for sql in [
            format!("SELECT count(*) FROM v CROSS JOIN {aggregate} b ON v.k=b.k"),
            format!("SELECT count(a.k) FROM ({scalar}) a JOIN {aggregate} b ON a.k=b.k"),
            format!("SELECT count(a.k) FROM {aggregate} b LEFT JOIN ({scalar}) a ON a.k=b.k"),
        ]
        .iter()
        {
            let got = mc_rows(db, sql)?;
            assert_eq!(&*got, "1\n");
            assert!(!matches!(db.query(sql)?.outcome.plan, Plan::HashJoin));
            if stock {
                assert_eq!(&*got, &*b8_stock(":memory:", &format!("{setup} {sql}"))?);
            }
        }
        Ok(())
    }
}

#[test]
fn untyped_join_using_matches_signed_zeros_and_distinguishes_large_integers() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/numbers.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let setup = "CREATE TABLE a(k);
INSERT INTO a VALUES(-0.0),(9007199254740993),(9223372036854775807);
CREATE TABLE b(k);
INSERT INTO b VALUES(0.0),(9007199254740992.0),(9223372036854775806),
                    (9007199254740993),(9223372036854775807);";
        let _ = db.exec(setup)?;
        let sql = "SELECT a.rowid,b.rowid FROM a JOIN b USING(k) ORDER BY 1,2";
        assert!(matches!(db.query(sql)?.outcome.plan, Plan::HashJoin));
        let got = mc_rows(db, sql)?;
        assert_eq!(&*got, "1\t1\n2\t4\n3\t5\n");
        if b8_has_stock() {
            assert_eq!(&*got, &*b8_stock(":memory:", &format!("{setup} {sql}"))?);
        };
        Ok(())
    }
}

#[test]
fn untyped_join_index_probes_respect_the_comparison_affinity() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/indexed.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE n(k INTEGER); INSERT INTO n VALUES(1); CREATE TABLE u(k); INSERT INTO u VALUES(1),(1.0),('01'),('1'),(x'31');")?;
        for _ in 0u64..4 {
            let _ = db.exec("INSERT INTO u SELECT NULL FROM u")?;
        }
        let _ = db.exec("CREATE TABLE t(k TEXT); INSERT INTO t SELECT k FROM u; CREATE INDEX by_text ON t(k); CREATE INDEX by_key ON u(k);")?;
        for &table in ["u", "t"].iter() {
            let rows = db.query(&format!(
                "SELECT count(*) FROM n CROSS JOIN {table} b ON n.k=b.k"
            ))?;
            assert!(matches!(rows.outcome.plan, Plan::HashJoin));
            assert!(matches!(&rows.rows[0].vals[0], OwnedVal::Int(n) if *n == 4));
        }
        let _ = db.exec(
            "CREATE TABLE ids(id INTEGER PRIMARY KEY); INSERT INTO ids SELECT rowid FROM u;",
        )?;
        assert_eq!(
            &*mc_rows(db, "SELECT count(*) FROM u CROSS JOIN ids ON u.k=ids.id")?,
            "4\n"
        );
        let direct = "SELECT t.rowid FROM u CROSS JOIN t ON t.k=u.k WHERE u.rowid=1";
        mc_check_cached_probe(db, direct, 1, 1, false, "")?;
        let derived = "SELECT t.rowid FROM (SELECT max(k) AS k FROM u WHERE rowid=1) m CROSS JOIN t ON t.k=m.k ORDER BY 1";
        assert!(!matches!(db.query(derived)?.outcome.plan, Plan::HashJoin));
        assert_eq!(&*mc_rows(db, derived)?, "1\n4\n");
        Ok(())
    }
}

#[test]
fn untyped_join_text_conversion_respects_the_composite_key_budget() -> TestResult {
    let k = JoinKey {
        left: 0,
        right: 0,
        coll: Collation::Binary,
        mode: KeyCoercion::Text,
        matched: expr_id(0),
        can_strip: false,
    };
    let buf = Buf {
        row: b"",
        lits: b"",
        agg: b"",
    };
    let mut key = Bytes::new();
    let mut scratch = Bytes::new();
    let cases: [(Val, u64); 2] = [(Val::Int(42), 11), (Val::Real(1.5), 12)];
    for &(v, size) in cases.iter() {
        let start = key.len() as u64;
        assert!(matches!(
            append_join_bytes_capped(k, v, buf, start + size - 1, &mut scratch, &mut key),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(scratch.len() as u64, 0);
        assert_eq!(key.len() as u64, start);
        append_join_bytes_capped(k, v, buf, start + size, &mut scratch, &mut key)?;
        assert_eq!(scratch.len() as u64, 0);
        assert_eq!(key.len() as u64, start + size);
    }
    Ok(())
}
