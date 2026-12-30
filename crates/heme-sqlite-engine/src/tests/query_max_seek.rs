use super::*;

fn max_seek_measure(db: &mut Database, sql: &str) -> Result<(OwnedVal, Plan, u64), Error> {
    let before = db.session.pager.requests;
    let rs = db.query(sql)?;
    let used = db.session.pager.requests - before;
    assert_eq!(rs.rows.len(), 1, "{sql}");
    assert_eq!(rs.rows[0].vals.len(), 1, "{sql}");
    Ok((rs.rows[0].vals[0].clone(), rs.outcome.plan, used))
}

fn assert_max_fast_parity(db: &mut Database, sql: &str) -> Result<(OwnedVal, Plan, u64), Error> {
    let (v1, p1, r1) = max_seek_measure(db, sql)?;
    db.exec("PRAGMA bsqlite_fast_paths = 0")?;
    let (v0, p0, _) = max_seek_measure(db, sql)?;
    db.exec("PRAGMA bsqlite_fast_paths = 1")?;
    assert!(jc_val_eq(&v1, &v0), "{sql}");
    if let OwnedVal::Real(a) = v1 {
        let OwnedVal::Real(b) = v0 else {
            return Err(Error::Corrupt);
        };
        assert_eq!(a.to_bits(), b.to_bits());
    }
    if matches!(
        p1,
        Plan::IndexScan | Plan::RowidSeek(_) | Plan::PrimaryIndex
    ) {
        assert_eq!(
            std::mem::discriminant(&p1),
            std::mem::discriminant(&p0),
            "{sql}"
        );
    }
    Ok((v1, p1, r1))
}

fn assert_max_matches_scan(
    db: &mut Database,
    sql: &str,
    scan_sql: &str,
) -> Result<(Plan, u64, u64), Error> {
    let (v, plan, seek) = assert_max_fast_parity(db, sql)?;
    let (other, _, scan) = max_seek_measure(db, scan_sql)?;
    assert!(jc_val_eq(&v, &other), "{sql}");
    Ok((plan, seek, scan))
}

type MaxIndex = (IndexPlan, Option<(u64, bool)>);

fn max_index(s: &Schema, sql: &str) -> Result<Option<MaxIndex>, Error> {
    let mut q = parse_select(sql)?;
    let ti = s.table_index(&q.sources[0].name).ok_or(Error::NotFound)?;
    let t = table_ref_of(&s.tables[ti as usize]);
    bind_query(&mut q, t)?;
    Ok(choose_index(s, &q, t)?.map(|ix| (ix, trim_index_order(s, &q, t, &ix, u64::MAX))))
}

#[test]
fn empty_indexed_max_returns_one_null_from_the_secondary_index() -> TestResult {
    let _fs = MemRoot::new();
    let mut db = Scoped::new(Database::open_writer("/max_empty.db", "")?, Database::close);
    db.exec("CREATE TABLE t(a,b); CREATE INDEX i ON t(a);")?;
    let (value, plan, _) = assert_max_fast_parity(&mut db, "SELECT max(a) FROM t")?;
    assert!(matches!(value, OwnedVal::Null));
    assert!(matches!(plan, Plan::IndexScan));
    Ok(())
}

#[test]
fn max_seeks_rightmost_rowid_and_indexed_entries_with_bounded_page_requests() -> TestResult {
    let _fs = MemRoot::new();
    let mut scope = Scoped::new(
        Database::open_writer("/exec_max_seek.db", "")?,
        Database::close,
    );
    let db = &mut *scope;
    db.exec(
        "PRAGMA page_size = 512;
             CREATE TABLE t(id INTEGER PRIMARY KEY, ka INT, kd INT, u INT UNIQUE, pad TEXT);
             CREATE INDEX ix_comp ON t(ka, pad);
             CREATE INDEX ix_ka ON t(ka ASC);
             CREATE INDEX ix_kd ON t(kd DESC);
             CREATE INDEX ix_part ON t(pad) WHERE id > 500;",
    )?;
    let aliases = [
        "SELECT max(id) FROM t",
        "SELECT max(rowid) FROM t",
        "SELECT max(oid) FROM t",
        "SELECT max(_rowid_) FROM t",
    ];
    let keys = ["SELECT max(ka) FROM t", "SELECT max(kd) FROM t"];
    for sql in aliases.into_iter().chain(keys) {
        assert!(matches!(assert_max_fast_parity(db, sql)?.0, OwnedVal::Null));
    }
    db.exec(
        "INSERT INTO t VALUES(-9223372036854775808, NULL, NULL, NULL, 'zzzz-low-id'),
                                 (-5, NULL, NULL, NULL, 'aaaa-padding-0000000000000000');",
    )?;
    assert_eq!(assert_max_fast_parity(db, aliases[0])?.0.as_i64(), Some(-5));
    for sql in keys {
        assert!(matches!(assert_max_fast_parity(db, sql)?.0, OwnedVal::Null));
    }
    let mut ins = String::from("INSERT INTO t VALUES");
    for i in 1..=500 {
        let ka = if i % 17 == 0 {
            "NULL".to_string()
        } else {
            ((i * 37) % 1000).to_string()
        };
        let kd = if i % 13 == 0 {
            "NULL".to_string()
        } else {
            ((i * 53) % 1000).to_string()
        };
        if i > 1 {
            ins.push(',');
        }
        ins.push_str(&format!(
            "({i}, {ka}, {kd}, {}, 'aaaa-padding-0000000000000000')",
            1000 - i
        ));
    }
    db.exec(&ins)?;
    db.exec("INSERT INTO t VALUES(9223372036854775807, NULL, NULL, 2000, 'bbbb-high-id');")?;
    for sql in aliases {
        let (plan, seek, scan) = assert_max_matches_scan(db, sql, "SELECT max(+id) FROM t")?;
        assert!(matches!(plan, Plan::RowidSeek(i64::MAX)), "{sql}: {plan:?}");
        assert!(seek < 16 && seek * 5 < scan, "{sql}: {seek} vs {scan}");
    }
    for (sql, scan_sql) in [
        (keys[0], "SELECT max(ka) FROM t NOT INDEXED"),
        (keys[1], "SELECT max(kd) FROM t NOT INDEXED"),
        ("SELECT max(u) FROM t", "SELECT max(u) FROM t NOT INDEXED"),
        (
            "SELECT max(DISTINCT ka) FROM t",
            "SELECT max(DISTINCT ka) FROM t NOT INDEXED",
        ),
        (
            "SELECT DISTINCT max(ka) FROM t",
            "SELECT DISTINCT max(ka) FROM t NOT INDEXED",
        ),
        (
            "SELECT max(ka) + 1 FROM t",
            "SELECT max(ka) + 1 FROM t NOT INDEXED",
        ),
        (
            "SELECT max(ka) FROM t INDEXED BY ix_comp",
            "SELECT max(ka) FROM t NOT INDEXED",
        ),
        (
            "SELECT max(kd) FROM t INDEXED BY ix_kd",
            "SELECT max(kd) FROM t NOT INDEXED",
        ),
    ] {
        let (plan, seek, scan) = assert_max_matches_scan(db, sql, scan_sql)?;
        assert!(matches!(plan, Plan::IndexScan), "{sql}: {plan:?}");
        assert!(seek < 16 && seek * 5 < scan, "{sql}: {seek} vs {scan}");
    }
    let cat = db.session.catalog.as_ref().ok_or(Error::Corrupt)?;
    assert_eq!(max_index(&cat.schema, keys[0])?.unwrap().0.arity, 1);
    let max_ka = max_seek_measure(db, keys[0])?.0.as_i64().unwrap();
    for (sql, add) in [
        ("SELECT max(ka) + ?1 FROM t", true),
        ("SELECT max(ka) AS m FROM t ORDER BY m + ?1", false),
        ("SELECT max(ka) FROM t ORDER BY ?1", false),
    ] {
        let mut st = db.prepare(sql)?;
        let before = db.session.pager.requests;
        for n in [1, 10] {
            st.bind(1, &OwnedVal::Int(n))?;
            assert_eq!(st.step(db)?, StepResult::Row);
            assert_eq!(
                st.column(0)?.as_i64(),
                Some(max_ka + if add { n } else { 0 })
            );
            assert_eq!(st.step(db)?, StepResult::Done);
            st.reset(db)?;
            if n == 1 {
                assert!(db.session.pager.requests - before < 16, "{sql}");
            }
        }
        test_close_statement(st, db);
    }
    for (sql, scan) in [
        (
            "SELECT max(pad) FROM t",
            "SELECT max(pad) FROM t NOT INDEXED",
        ),
        (
            "SELECT max(ka) FROM t NOT INDEXED",
            "SELECT max(+ka) FROM t",
        ),
    ] {
        assert!(!matches!(
            assert_max_matches_scan(db, sql, scan)?.0,
            Plan::IndexScan
        ));
    }
    let (plan, reqs, _) = assert_max_matches_scan(
        db,
        "SELECT max(ka) FROM t INDEXED BY ix_kd",
        "SELECT max(ka) FROM t NOT INDEXED",
    )?;
    assert!(matches!(plan, Plan::IndexScan) && reqs >= 16);
    for sql in [
        "SELECT max(id) FROM t LIMIT 0",
        "SELECT max(ka) FROM t LIMIT 0",
        "SELECT max(id) FROM t LIMIT 1 OFFSET 1",
        "SELECT max(ka) FROM t LIMIT 1 OFFSET 1",
        "SELECT max(ka) AS m FROM t HAVING m > 99999",
    ] {
        assert!(db.query(sql)?.rows.is_empty());
    }
    assert!(!matches!(
        assert_max_matches_scan(
            db,
            "SELECT max(ka) AS m FROM t HAVING m > 0",
            "SELECT max(ka) AS m FROM t NOT INDEXED HAVING m > 0"
        )?
        .0,
        Plan::IndexScan
    ));
    for (sql, scan) in [
        (
            "SELECT max(ka) FROM t WHERE id < 10",
            "SELECT max(ka) FROM t NOT INDEXED WHERE id < 10",
        ),
        (
            "SELECT max(ka) FILTER (WHERE id < 10) FROM t",
            "SELECT max(ka) FILTER (WHERE id < 10) FROM t NOT INDEXED",
        ),
        (
            "SELECT max(rowid) FROM sqlite_schema",
            "SELECT max(+rowid) FROM sqlite_schema",
        ),
    ] {
        assert_max_matches_scan(db, sql, scan)?;
    }
    for sql in [
        "SELECT max(ka), min(ka) FROM t",
        "SELECT max(ka), id FROM t",
        "SELECT max(ka), pad FROM t",
        "SELECT max(ka) OVER () FROM t LIMIT 1",
        "SELECT max(ka) FROM t GROUP BY id % 2",
    ] {
        assert!(!matches!(db.query(sql)?.outcome.plan, Plan::IndexScan));
    }
    assert_eq!(
        db.query("SELECT max(ka, kd) FROM t WHERE id = 1")?.rows[0].vals[0].as_i64(),
        Some(53)
    );
    db.exec("BEGIN; DELETE FROM t WHERE id = 9223372036854775807;")?;
    assert_eq!(max_seek_measure(db, aliases[0])?.0.as_i64(), Some(500));
    db.exec("SAVEPOINT sp; UPDATE t SET ka = 5000, kd = 6000 WHERE id = 1;")?;
    assert_eq!(max_seek_measure(db, keys[0])?.0.as_i64(), Some(5000));
    assert_eq!(max_seek_measure(db, keys[1])?.0.as_i64(), Some(6000));
    db.exec("DELETE FROM t WHERE id > 100;")?;
    assert_eq!(max_seek_measure(db, aliases[0])?.0.as_i64(), Some(100));
    db.exec("ROLLBACK TO sp;")?;
    assert_eq!(max_seek_measure(db, aliases[0])?.0.as_i64(), Some(500));
    for sql in keys {
        assert_max_matches_scan(db, sql, &format!("{sql} NOT INDEXED"))?;
    }
    db.exec("ROLLBACK;")?;
    assert_eq!(max_seek_measure(db, aliases[0])?.0.as_i64(), Some(i64::MAX));
    Ok(())
}

#[test]
fn max_seek_respects_collation_ties_shadowed_rowid_ipk_desc_and_without_rowid() -> TestResult {
    let _fs = MemRoot::new();
    let mut scope = Scoped::new(
        Database::open_writer("/exec_max_seek_edges.db", "")?,
        Database::close,
    );
    let db = &mut *scope;
    db.exec("PRAGMA page_size = 512;
             CREATE TABLE tc(s TEXT, sc TEXT COLLATE NOCASE, sr TEXT COLLATE RTRIM);
             CREATE INDEX ix_s_nc ON tc(s COLLATE NOCASE);
             CREATE INDEX ix_sc ON tc(sc);
             CREATE INDEX ix_sr ON tc(sr);
             INSERT INTO tc VALUES('b', 'b', 'b'), ('A', 'A', 'a'), ('Z', 'Z', 'a   '), ('a', 'a', 'c');
             CREATE VIEW vc AS SELECT s FROM tc;
             CREATE TABLE tnc(k TEXT COLLATE NOCASE);
             CREATE INDEX ix_nc_a ON tnc(k ASC);
             CREATE INDEX ix_nc_d ON tnc(k DESC);
             INSERT INTO tnc VALUES('a'), ('A');
             CREATE TABLE trt(k TEXT COLLATE RTRIM);
             CREATE INDEX ix_rt_a ON trt(k ASC);
             CREATE INDEX ix_rt_d ON trt(k DESC);
             INSERT INTO trt VALUES('a'), ('a   ');
             CREATE TABLE tz(k INT);
             CREATE INDEX ix_tz_d ON tz(k DESC);
             INSERT INTO tz VALUES(0), (-0.0);
             CREATE TABLE tcls(k);
             CREATE INDEX ix_cls_a ON tcls(k ASC);
             CREATE INDEX ix_cls_d ON tcls(k DESC);
             INSERT INTO tcls VALUES(NULL), (1), (1.0), ('a'), (X'01');
             CREATE TABLE tnum(k);
             CREATE INDEX ix_num_a ON tnum(k ASC);
             CREATE INDEX ix_num_d ON tnum(k DESC);
             INSERT INTO tnum VALUES(1), (1.0);
             CREATE TABLE treal(r REAL);
             CREATE INDEX ix_real ON treal(r);
             INSERT INTO treal VALUES(-0.0), (5);
             CREATE TABLE tsh(rowid INT, v INT);
             INSERT INTO tsh VALUES(100, 1), (-5, 2);
             CREATE TABLE ipkd(id INTEGER PRIMARY KEY DESC, v INT);
             INSERT INTO ipkd VALUES(1, 10), (5, 50), (-3, 30);
             CREATE TABLE wr(a INT PRIMARY KEY, b INT, pad TEXT) WITHOUT ROWID;
             CREATE INDEX ix_wrb ON wr(b DESC);
             CREATE TABLE wrd(a INT PRIMARY KEY DESC, b INT, pad TEXT) WITHOUT ROWID;
             CREATE INDEX ix_wrdb ON wrd(b ASC);")?;
    for (expr, indexed) in [
        ("s", false),
        ("s COLLATE NOCASE", true),
        ("sc", true),
        ("sc COLLATE BINARY", false),
        ("sr", true),
        ("sr COLLATE BINARY", false),
    ] {
        let sql = format!("SELECT max({expr}) FROM tc");
        let (plan, _, _) = assert_max_matches_scan(db, &sql, &format!("{sql} NOT INDEXED"))?;
        assert_eq!(matches!(plan, Plan::IndexScan), indexed, "{sql}");
    }
    assert_max_fast_parity(db, "SELECT max(s) FROM vc")?;
    assert_max_fast_parity(db, "WITH c AS (SELECT s FROM tc) SELECT max(s) FROM c")?;
    for (tbl, ix) in [
        ("tnum", "ix_num_a"),
        ("tnum", "ix_num_d"),
        ("tnc", "ix_nc_a"),
        ("tnc", "ix_nc_d"),
        ("trt", "ix_rt_a"),
        ("trt", "ix_rt_d"),
        ("tz", "ix_tz_d"),
    ] {
        for expr in ["max(k)", "typeof(max(k))"] {
            let sql = format!("SELECT {expr} FROM {tbl} INDEXED BY {ix}");
            assert!(matches!(
                assert_max_fast_parity(db, &sql)?.1,
                Plan::IndexScan
            ));
        }
    }
    for tbl in ["tnum", "tz"] {
        for expr in ["max(k)", "typeof(max(k))"] {
            assert_max_fast_parity(db, &format!("SELECT {expr} FROM {tbl}"))?;
        }
    }
    for ix in ["ix_cls_a", "ix_cls_d"] {
        assert_max_matches_scan(
            db,
            &format!("SELECT max(k) FROM tcls INDEXED BY {ix}"),
            "SELECT max(k) FROM tcls NOT INDEXED",
        )?;
    }
    assert_eq!(
        max_seek_measure(db, "SELECT max(k) FROM tnum INDEXED BY ix_num_a")?
            .0
            .as_f64(),
        Some(1.0)
    );
    assert_eq!(
        max_seek_measure(db, "SELECT max(k) FROM tnum INDEXED BY ix_num_d")?
            .0
            .as_i64(),
        Some(1)
    );
    assert_eq!(
        assert_max_fast_parity(
            db,
            "SELECT max(k) AS m FROM tnum INDEXED BY ix_num_a HAVING typeof(m) = 'integer'"
        )?
        .0
        .as_i64(),
        Some(1)
    );
    assert_eq!(
        assert_max_fast_parity(db, "SELECT max(r) FROM treal")?
            .0
            .as_f64(),
        Some(5.0)
    );
    let (v, plan, _) = assert_max_fast_parity(db, "SELECT max(rowid) FROM tsh")?;
    assert_eq!(v.as_i64(), Some(100));
    assert!(!matches!(plan, Plan::RowidSeek(_)));
    let (v, plan, _) = assert_max_fast_parity(db, "SELECT max(oid) FROM tsh")?;
    assert_eq!(v.as_i64(), Some(2));
    assert!(matches!(plan, Plan::RowidSeek(2)));
    let mut syn = db
        .session
        .catalog
        .as_ref()
        .ok_or(Error::Corrupt)?
        .schema
        .clone();
    let mut raw = DbIndex {
        name: Str::lit("ix_expr"),
        table: Str::lit("tsh"),
        root: 99,
        unique: false,
        layout: IndexLayout {
            arity: 0,
            keys: vec![],
        },
        sql: Str::lit("CREATE INDEX ix_expr ON tsh(v + 1)"),
        predicate: Str::new(),
    };
    raw.layout = index_layout(&syn, &raw, 4, &mut Vec::new()).0;
    assert_eq!(raw.layout.arity, 1);
    assert!(raw.layout.keys.is_empty());
    syn.indexes.push(raw);
    syn.indexes.push(DbIndex {
        name: Str::lit("ix_unk"),
        table: Str::lit("tsh"),
        root: 100,
        unique: false,
        layout: IndexLayout {
            arity: 1,
            keys: vec![IndexKey {
                column: 1,
                coll: Collation::Unknown,
                desc: false,
            }],
        },
        sql: Str::lit("CREATE INDEX ix_unk ON tsh(v COLLATE CUSTOM)"),
        predicate: Str::new(),
    });
    for sql in [
        "SELECT max(v) FROM tsh",
        "SELECT max(v) FROM tsh INDEXED BY ix_expr",
        "SELECT max(v) FROM tsh INDEXED BY ix_unk",
    ] {
        assert!(max_index(&syn, sql)?.and_then(|(_, trim)| trim).is_none());
    }
    assert!(matches!(
        assert_max_matches_scan(
            db,
            "SELECT max(id) FROM ipkd",
            "SELECT max(id) FROM ipkd NOT INDEXED"
        )?
        .0,
        Plan::IndexScan
    ));
    for sql in [
        "SELECT max(a) FROM wr",
        "SELECT max(b) FROM wr",
        "SELECT max(a) FROM wrd",
        "SELECT max(b) FROM wrd",
    ] {
        assert!(matches!(assert_max_fast_parity(db, sql)?.0, OwnedVal::Null));
    }
    db.exec("INSERT INTO wr VALUES(0, NULL, 'p'); INSERT INTO wrd VALUES(0, NULL, 'p');")?;
    for sql in ["SELECT max(b) FROM wr", "SELECT max(b) FROM wrd"] {
        assert!(matches!(assert_max_fast_parity(db, sql)?.0, OwnedVal::Null));
    }
    for (tbl, mul) in [("wr", 2), ("wrd", 3)] {
        let mut ins = format!("INSERT INTO {tbl} VALUES");
        for i in 1..=300 {
            if i > 1 {
                ins.push(',');
            }
            ins.push_str(&format!(
                "({i}, {}, 'padding-payload-for-without-rowid-tree')",
                i * mul
            ));
        }
        db.exec(&ins)?;
    }
    for col in ["a", "b"] {
        for tbl in ["wr", "wrd"] {
            let sql = format!("SELECT max({col}) FROM {tbl}");
            let (plan, seek, scan) =
                assert_max_matches_scan(db, &sql, &format!("{sql} NOT INDEXED"))?;
            assert!(
                matches!(
                    (col, plan),
                    ("a", Plan::PrimaryIndex) | ("b", Plan::IndexScan)
                ),
                "{sql}: {plan:?}"
            );
            assert!(seek < 16 && seek * 5 < scan, "{sql}: {seek} vs {scan}");
        }
    }
    Ok(())
}

fn patch_index_leaf_last_key_serial(img: &mut [u8], root: usize, serial: u8) -> Result<(), Error> {
    let off = (root - 1) * 512;
    let page = &img[off..off + 512];
    let h = page_layout(page, 0)?;
    assert_eq!(h.kind, PAGE_LEAF_INDEX);
    assert_eq!(h.count, 2);
    let cp = h.cell(page, h.count - 1)? as usize;
    assert_eq!(&page[cp..cp + 3], &[4, 3, 9]);
    img[off + cp + 2] = serial;
    Ok(())
}

#[test]
fn unforced_max_falls_back_on_unsupported_index_entry_and_propagates_corrupt() -> TestResult {
    let _fs = MemRoot::new();
    let mut empty = Scoped::new(
        Database::open_writer("/exec_max_empty.db", "")?,
        Database::close,
    );
    assert!(matches!(
        assert_max_fast_parity(&mut empty, "SELECT max(rowid) FROM sqlite_schema")?.0,
        OwnedVal::Null
    ));
    let roots = {
        let mut db = Scoped::new(
            Database::open_writer("/exec_max_fb.db", "")?,
            Database::close,
        );
        db.exec(
            "PRAGMA page_size = 512;
                 CREATE TABLE t(id INTEGER PRIMARY KEY, k INT);
                 CREATE INDEX ix_t ON t(k);
                 INSERT INTO t VALUES(1, 0), (2, 1);
                 CREATE TABLE wr(a INT PRIMARY KEY, k INT) WITHOUT ROWID;
                 CREATE INDEX ix_wr ON wr(k);
                 INSERT INTO wr VALUES(1, 0), (2, 1);",
        )?;
        let indexes = &db
            .session
            .catalog
            .as_ref()
            .ok_or(Error::Corrupt)?
            .schema
            .indexes;
        ["ix_t", "ix_wr"]
            .map(|name| indexes.iter().find(|ix| &*ix.name == name).unwrap().root as usize)
    };
    let mut bad = fs::read("/exec_max_fb.db")?;
    let mut unsup = bad.clone();
    patch_index_leaf_last_key_serial(&mut unsup, roots[0], 10)?;
    patch_index_leaf_last_key_serial(&mut unsup, roots[1], 11)?;
    fs::write("/exec_max_unsup.db", &unsup)?;
    let mut db = Scoped::new(Database::open("/exec_max_unsup.db")?, Database::close);
    for fp in [1, 0] {
        db.exec(&format!("PRAGMA bsqlite_fast_paths = {fp}"))?;
        for tbl in ["t", "wr"] {
            let sql = format!("SELECT max(k) FROM {tbl}");
            let (v, plan, _) = max_seek_measure(&mut db, &sql)?;
            assert!(matches!(v, OwnedVal::Int(1)));
            assert!(matches!(
                (tbl, plan),
                ("t", Plan::TableScan) | ("wr", Plan::PrimaryIndex)
            ));
            assert!(matches!(
                db.query(&format!("{sql} INDEXED BY ix_{tbl}")),
                Err(Error::Unsupported)
            ));
        }
    }
    for root in roots {
        bad[(root - 1) * 512] = 0xff;
    }
    fs::write("/exec_max_bad.db", &bad)?;
    let mut db = Scoped::new(Database::open("/exec_max_bad.db")?, Database::close);
    for fp in [1, 0] {
        db.exec(&format!("PRAGMA bsqlite_fast_paths = {fp}"))?;
        for tbl in ["t", "wr"] {
            assert!(matches!(
                db.query(&format!("SELECT max(k) FROM {tbl}")),
                Err(Error::Corrupt)
            ));
        }
    }
    Ok(())
}
