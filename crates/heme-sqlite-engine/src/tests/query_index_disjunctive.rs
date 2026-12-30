use super::*;
use OwnedVal::Int;

macro_rules! db {
    ($name:ident,$path:expr) => {
        let mut guard = Scoped::new(Database::open_writer($path, "")?, Database::close);
        let $name = &mut *guard;
    };
}
#[test]
fn disjunctive_literal_dedup_bounds_byte_comparisons_and_unique_class_sort() -> TestResult {
    let mut key = EMPTY_INDEX_KEY;
    let tgt = DisjTarget::Column(key, Affinity::Text);
    let lits = vec![b'a'; MAX_SQL_BYTES as usize + 1];
    let text = |off, len| Val::LitText { off, len };
    let blob = |off, len| Val::LitBlob { off, len };
    let mut small = vec![];
    for v in [
        Val::Int(7),
        Val::Int(7),
        Val::Real(0.0),
        Val::Real(-0.0),
        Val::Real(1.5),
        Val::Real(1.5),
        text(0, 32),
        text(32, 32),
        blob(0, 32),
    ] {
        assert!(push_disj_val(&lits, tgt, v, 64, &mut small))
    }
    assert_eq!(small.len(), 6);
    let mut rep = vec![];
    for i in 0..264 {
        assert!(push_disj_val(
            &lits,
            tgt,
            text(i.min(63) * 300, 300),
            64,
            &mut rep
        ))
    }
    assert_eq!(rep.len(), 64);
    let half = (MAX_SQL_BYTES / 2) as u32;
    for mut vals in [
        vec![text(0, half + 100); 80],
        [text(0, half), text(half, half)].repeat(40),
    ] {
        assert!(sort_dedup_unique_class(
            &lits,
            Affinity::Text,
            key,
            &mut vals
        ));
        assert_eq!(vals.len(), 1)
    }
    for (aff, mut vals) in [
        (Affinity::Text, vec![text(0, half), text(half, half + 1)]),
        (Affinity::Blob, vec![blob(0, half), blob(half, half + 1)]),
        (Affinity::None, vec![text(0, 4), blob(0, 4)]),
    ] {
        assert!(!sort_dedup_unique_class(&lits, aff, key, &mut vals))
    }
    key.coll = Collation::RTrim;
    let mut rt = vec![text(0, 4097), text(4097, 1), text(4098, 1), text(0, 3)];
    assert!(sort_dedup_unique_class(
        format!("m{}za", " ".repeat(4096)).as_bytes(),
        Affinity::Text,
        key,
        &mut rt
    ));
    assert_eq!(
        rt.into_iter().map(lit_span).collect::<Vec<_>>(),
        [(4098, 1), (0, 1), (4097, 1)]
    );
    let _fs = MemRoot::new();
    db!(db, "/disj_big.db");
    db.exec("CREATE TABLE rs(id INTEGER PRIMARY KEY,s TEXT);CREATE INDEX ix_rs ON rs(s);CREATE TABLE ws(s TEXT PRIMARY KEY) WITHOUT ROWID;")?;
    let s = OwnedVal::Text(lits[..512].to_vec());
    fs_prepared(db, "INSERT INTO rs VALUES (1, ?1)", &[s.clone()])?;
    let rs = db.query_params("SELECT id FROM rs WHERE s IN (?1, ?2)", &[s.clone(), s])?;
    assert!(matches!(rs.outcome.plan, Plan::IndexEq));
    assert_eq!(tpd_fmt(&rs), "1");
    let big = OwnedVal::Text(lits[..half as usize + 1].to_vec());
    let wr = db.query_params("SELECT s FROM ws WHERE s IN (?1, ?2)", &[big.clone(), big])?;
    assert!(matches!(wr.outcome.plan, Plan::PrimaryIndex));
    assert!(wr.rows.is_empty());
    db.exec("CREATE TABLE wrt(s TEXT COLLATE RTRIM PRIMARY KEY) WITHOUT ROWID;INSERT INTO wrt VALUES('m   ');")?;
    assert!(matches!(
        check(
            db,
            "SELECT s FROM wrt WHERE s IN ('m', 'm     ', 'a')",
            "m   "
        )?,
        Plan::IndexEq
    ));
    Ok(())
}
fn check(db: &mut Database, sql: &str, want: &str) -> Result<Plan, Error> {
    let rs = db.query(sql)?;
    assert_eq!(tpd_fmt(&rs), want, "{sql}");
    Ok(rs.outcome.plan)
}
fn cold(path: &str, cases: &[(&str, &str)], rowid: bool) -> TestResult {
    for &(sql, want) in cases {
        let mut rd = Scoped::new(Database::open(path)?, Database::close);
        let plan = check(&mut rd, sql, want)?;
        let pool = &rd.session.pager.pool;
        if rowid {
            assert!(pool.ceiling >= 400);
            assert!(matches!(plan, Plan::RowidSeek(_)), "{sql}")
        } else {
            assert!(matches!(plan, Plan::IndexEq), "{sql}")
        };
        assert!(pool.frames.len() - (pool.free as usize) < 40, "{sql}");
    }
    Ok(())
}
#[test]
fn secondary_and_composite_in_and_or_seek_and_enforce_probe_budgets() -> TestResult {
    let _fs = MemRoot::new();
    let path = "/disj_sec.db";
    {
        db!(db, path);
        db.exec("PRAGMA page_size=1024; CREATE TABLE t(id INTEGER PRIMARY KEY,a INTEGER,b INTEGER,grp INTEGER,body TEXT); CREATE INDEX ix_b ON t(b);CREATE INDEX ix_ab ON t(a,b);CREATE INDEX ix_grp ON t(grp);BEGIN")?;
        for i in 1..=2000 {
            let a = if i <= 1000 { 1 } else { 2 };
            let g = if i <= 255 {
                1
            } else if i <= 405 {
                2
            } else {
                i
            };
            db.exec_params(
                "INSERT INTO t VALUES (?, ?, ?, ?, ?)",
                &[Int(i), Int(a), Int(i * 10), Int(g), OwnedVal::text(BODY)],
            )?;
        }
        db.exec("COMMIT")?;
    }
    cold(
        path,
        &[
            ("SELECT id FROM t WHERE b IN (770)", "77"),
            ("SELECT id FROM t WHERE b IN (50, 770) ORDER BY id", "5;77"),
            (
                "SELECT id FROM t WHERE b = 50 OR b = 770 ORDER BY id",
                "5;77",
            ),
            (
                "SELECT id FROM t WHERE b > 10 AND b IN (50, 770) ORDER BY id",
                "5;77",
            ),
            ("SELECT COUNT(*) FROM t WHERE b IN (50, 770)", "2"),
            (
                "SELECT id FROM t WHERE b IN (50, 770, 9990) ORDER BY grp DESC LIMIT 2",
                "999;5",
            ),
            (
                "SELECT id FROM t WHERE a = 1 AND b IN (50, 770) ORDER BY id",
                "5;77",
            ),
            (
                "SELECT id FROM t INDEXED BY ix_ab WHERE a IN (1, 2) AND b = 10050 ORDER BY id",
                "1005",
            ),
        ],
        false,
    )?;
    {
        let mut rd = Scoped::new(Database::open(path)?, Database::close);
        assert_eq!(
            run_int_rows(&mut rd, "SELECT id FROM t WHERE b IN (50, 770) ORDER BY id")?,
            vec![5, 77]
        );
        let pool = &rd.session.pager.pool;
        assert!(pool.frames.len() - (pool.free as usize) < 40);
    }
    let mut guard = Scoped::new(Database::open(path)?, Database::close);
    let db = &mut *guard;
    assert_eq!(probe_budget(&db.session.pager), INDEX_PROBE_CAP);
    assert!(
        matches!(check(db,"SELECT id FROM t WHERE b IN ()","")?,Plan::RowidRange(r) if r.lo>r.hi)
    );
    check(db, "SELECT id FROM t WHERE a = NULL AND b IN (50, 770)", "")?;
    for (sql, n, eq) in [
        ("SELECT id FROM t WHERE grp IN (1, 2)", 405, false),
        ("SELECT id FROM t WHERE grp IN (1, 99998)", 255, true),
        (
            "SELECT id FROM t WHERE grp IN (1, 99998, 99999)",
            255,
            false,
        ),
        (
            "SELECT id FROM t INDEXED BY ix_grp WHERE grp IN (1, 2)",
            405,
            true,
        ),
    ] {
        let rs = db.query(sql)?;
        assert_eq!(rs.rows.len(), n);
        assert!(matches!(
            (rs.outcome.plan, eq),
            (Plan::IndexEq, true) | (Plan::TableScan, false)
        ));
    }
    assert_eq!(
        run_int_rows(db, "SELECT id FROM t WHERE grp IN (1, 2)")?.len(),
        405
    );
    assert!(matches!(
        check(db, "SELECT COUNT(*) FROM t WHERE grp IN (1, 2)", "405")?,
        Plan::TableScan
    ));
    assert!(matches!(
        check(
            db,
            "SELECT id FROM t WHERE grp IN (1, 2) ORDER BY b DESC LIMIT 2",
            "405;404"
        )?,
        Plan::TableScan
    ));
    check(
        db,
        "SELECT COUNT(*) FROM t WHERE grp IN (1, 2) GROUP BY grp ORDER BY grp",
        "255;150",
    )?;
    assert!(matches!(
        check(
            db,
            "SELECT COUNT(*) FROM t WHERE b IN (50, 770, 10050) GROUP BY a ORDER BY a",
            "2;1"
        )?,
        Plan::IndexEq
    ));
    assert!(matches!(
        check(
            db,
            "SELECT DISTINCT a FROM t WHERE b IN (50, 770, 10050) ORDER BY a",
            "1;2"
        )?,
        Plan::IndexEq
    ));
    let ids = (5..261)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    assert!(matches!(
        check(
            db,
            &format!("SELECT id FROM t WHERE id <= 3 AND (id IN ({ids}) OR id = 2)"),
            "2"
        )?,
        Plan::RowidSeek(2)
    ));
    db!(fb, "/disj_fb.db");
    fb.exec("CREATE TABLE fb(id INTEGER PRIMARY KEY,a INTEGER,b INTEGER,v INTEGER); CREATE INDEX ix_fb_ab ON fb(a,b); INSERT INTO fb VALUES(1,2,20,-9223372036854775808);BEGIN")?;
    for i in 2..=257 {
        fb.exec_params("INSERT INTO fb VALUES (?,1,20,5)", &[Int(i)])?;
    }
    fb.exec("COMMIT")?;
    assert_eq!(probe_budget(&fb.session.pager), INDEX_PROBE_CAP);
    for hint in ["", " INDEXED BY ix_fb_ab"] {
        assert_eq!(
            run_int_rows(
                fb,
                &format!("SELECT id FROM fb{hint} WHERE abs(v) > 0 AND a = 1 AND b IN (20, 99)")
            )?
            .len(),
            256
        )
    }
    assert_eq!(
        run_int_rows(
            fb,
            "SELECT id FROM fb INDEXED BY ix_fb_ab WHERE a IN (1, 9) LIMIT 1"
        )?
        .len(),
        1
    );
    Ok(())
}
#[test]
fn secondary_parity_clipping_prepared_reads_and_without_rowid_sorted_in_and_or() -> TestResult {
    let _fs = MemRoot::new();
    db!(db, "/disj_wr.db");
    db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY,tag INTEGER,x TEXT COLLATE NOCASE,y TEXT,n NUMERIC,r REAL);CREATE INDEX ix_tag ON t(tag);CREATE INDEX ix_tag_desc ON t(tag DESC);CREATE INDEX ix_tag_pos ON t(tag) WHERE id>0;CREATE INDEX ix_x ON t(x);CREATE INDEX ix_y ON t(y);CREATE INDEX ix_n ON t(n);CREATE INDEX ix_r ON t(r);INSERT INTO t VALUES(-1,10,'b','01','5.5',-0.0),(1,10,'A','1','5',1.0),(2,20,'a','1.0',5,2.5),(3,NULL,NULL,NULL,'abc',NULL); CREATE TABLE lk(id INTEGER PRIMARY KEY,a INTEGER,s TEXT COLLATE NOCASE);CREATE INDEX ix_lk ON lk(a,s);INSERT INTO lk VALUES(1,1,'ab'),(2,1,X'6162'),(3,2,'AC'),(4,2,'zz');CREATE TABLE ev(id INTEGER PRIMARY KEY,a INTEGER,b INTEGER,v INTEGER);CREATE INDEX ix_ev_ab ON ev(a,b);INSERT INTO ev VALUES(1,1,10,-9223372036854775808),(2,1,20,5),(3,2,30,5),(4,2,40,-9223372036854775808);CREATE TABLE wr(k TEXT COLLATE NOCASE PRIMARY KEY,g INTEGER,v INTEGER) WITHOUT ROWID;CREATE INDEX ix_wr_g ON wr(g);CREATE TABLE wrd(k TEXT COLLATE NOCASE PRIMARY KEY DESC) WITHOUT ROWID;INSERT INTO wr VALUES('alpha',1,1),('beta',2,1),('gamma',1,1),('aaa',9,-9223372036854775808); INSERT INTO wrd VALUES('alpha'),('beta'),('gamma');")?;
    for (pred, want) in [
        ("tag IN (10, 10, 20, NULL)", true),
        ("tag = 10 OR tag = 20 OR tag = NULL", true),
        ("x IN ('A' COLLATE BINARY)", true),
        ("y IN (1, '1', 1.0, '01')", true),
        ("n IN ('5', 5.0, '5.5', 'abc', 5)", true),
        ("r IN (0, 0.0, -0.0, 1, '2.5')", true),
        ("tag NOT IN (10, NULL)", false),
        ("x = 'A' COLLATE BINARY OR x = 'b'", false),
        ("x COLLATE BINARY IN ('A')", false),
        ("id = 1 OR tag = 20", false),
        ("tag = 10 OR tag IS NULL", false),
    ] {
        let ix = db.query(&format!("SELECT id FROM t WHERE {pred} ORDER BY id"))?;
        let scan = db.query(&format!(
            "SELECT id FROM t NOT INDEXED WHERE {pred} ORDER BY id"
        ))?;
        assert!(matches!(scan.outcome.plan, Plan::TableScan));
        assert_eq!(matches!(ix.outcome.plan, Plan::IndexEq), want, "{pred}");
        assert_eq!(tpd_fmt(&ix), tpd_fmt(&scan));
    }
    assert!(
        matches!(check(db,"SELECT id FROM t WHERE tag IN (NULL)","")?,Plan::RowidRange(r) if r.lo>r.hi)
    );
    assert!(matches!(
        check(
            db,
            "SELECT id FROM lk WHERE a IN (1, 2) AND s LIKE 'a%' ORDER BY id",
            "1;2;3"
        )?,
        Plan::IndexRange
    ));
    for (sql, want) in [
        (
            "SELECT id FROM t INDEXED BY ix_tag_desc WHERE tag IN (10, 20) ORDER BY id",
            "-1;1;2",
        ),
        (
            "SELECT id FROM t INDEXED BY ix_tag_pos WHERE id > 0 AND tag IN (10, 20) ORDER BY id",
            "1;2",
        ),
        (
            "SELECT k FROM wr WHERE k IN ('gamma', 'alpha') LIMIT 1",
            "alpha",
        ),
        (
            "SELECT k FROM wr INDEXED BY sqlite_autoindex_wr_1 WHERE k IN ('gamma', 'alpha') LIMIT 1",
            "alpha",
        ),
        (
            "SELECT k FROM wrd WHERE k IN ('alpha', 'gamma') LIMIT 1",
            "gamma",
        ),
        (
            "SELECT k FROM wr WHERE k IN ('ALPHA', 'alpha', 'gamma')",
            "alpha;gamma",
        ),
        ("SELECT k FROM wr WHERE g IN (2, 1, 2)", "alpha;gamma;beta"),
    ] {
        assert!(matches!(check(db, sql, want)?, Plan::IndexEq), "{sql}")
    }
    for (sql, want) in [
        (
            "SELECT id FROM ev INDEXED BY ix_ev_ab WHERE abs(v) > 0 AND a IN (2, 9) AND id <= 3",
            "3",
        ),
        (
            "SELECT id FROM ev WHERE abs(v) > 0 AND a = 1 AND b IN (20, 99) ORDER BY id",
            "2",
        ),
        (
            "SELECT id FROM ev WHERE abs(v) > 0 AND a = 1 AND b IN (20, 99)",
            "2",
        ),
        (
            "SELECT id FROM ev WHERE abs(v) > 0 AND a IN (2, 9) AND id <= 3",
            "3",
        ),
        (
            "SELECT k FROM wr WHERE abs(v) > 0 AND k IN ('gamma', 'alpha') ORDER BY k LIMIT 1",
            "alpha",
        ),
    ] {
        assert!(matches!(check(db, sql, want)?, Plan::IndexEq));
        assert_eq!(fs_prepared(db, sql, &[])?, format!("{want}\n").as_str());
    }
    check(
        db,
        "SELECT k FROM wr WHERE abs(v) > 0 AND k IN ('gamma', 'alpha') LIMIT 1",
        "alpha",
    )?;
    let mut st = db.prepare("SELECT abs(v) FROM wr INDEXED BY ix_wr_g WHERE g IN (1, 9)")?;
    assert_eq!(st.step(db)?, StepResult::Row);
    assert_eq!(st.step(db)?, StepResult::Row);
    assert!(matches!(st.step(db), Err(Error::IntegerOverflow)));
    let _ = checked_finish(st, db);
    for (pred, args) in [
        ("a = ? AND b IN (20, 99)", vec![Int(1)]),
        ("a = 1 AND b IN (-?, 99)", vec![Int(-20)]),
        ("a = -? AND b IN (-?, 99)", vec![Int(-1), Int(-20)]),
    ] {
        let sql = format!("SELECT id FROM ev WHERE abs(v) > 0 AND {pred}");
        assert_eq!(tpd_fmt(&db.query_params(&sql, &args)?), "2");
        assert_eq!(fs_prepared(db, &sql, &args)?, "2\n")
    }
    check(
        db,
        "SELECT k FROM wr WHERE k IN ('gamma', 'alpha', 'beta') ORDER BY k LIMIT 1 OFFSET 1",
        "beta",
    )?;
    check(db, "SELECT k FROM wr WHERE k IN ()", "")?;
    assert!(matches!(
        check(
            db,
            "SELECT k FROM wr WHERE g IN ('1', '01', '1.0') ORDER BY k",
            "alpha;gamma"
        )?,
        Plan::PrimaryIndex
    ));
    db.exec("INSERT INTO wr VALUES ('1', 8, 1)")?;
    assert!(matches!(
        check(db, "SELECT k FROM wr WHERE k IN (1, '1')", "1")?,
        Plan::PrimaryIndex
    ));
    Ok(())
}
const BODY: &str = "payload-0123456789abcdef0123456789abcdef0123456789";
#[test]
fn rowid_in_and_or_seek_instead_of_scanning_and_keep_aggregate_and_ordered_plans() -> TestResult {
    let _fs = MemRoot::new();
    assert!(std::mem::size_of::<IndexProbeResult>() <= 72);
    let path = "/disj_rowid.db";
    {
        db!(db, path);
        db.exec("PRAGMA page_size=1024; CREATE TABLE t (id INTEGER PRIMARY KEY, tag INTEGER, body TEXT); BEGIN")?;
        for i in 1..=2000 {
            db.exec_params(
                "INSERT INTO t VALUES (?, ?, ?)",
                &[Int(i), Int(2001 - i), OwnedVal::text(BODY)],
            )?;
        }
        db.exec("COMMIT")?;
    }
    cold(
        path,
        &[
            ("SELECT id FROM t WHERE id IN (77)", "77"),
            (
                "SELECT id FROM t WHERE id IN (77, 5, 99999) ORDER BY id",
                "5;77",
            ),
            (
                "SELECT id FROM t WHERE id = 77 OR id = 5 ORDER BY id DESC",
                "77;5",
            ),
            (
                "SELECT id FROM t WHERE id = 5 OR id IN (77, 999) ORDER BY id",
                "5;77;999",
            ),
            ("SELECT id FROM t WHERE id IN (5, 77) AND id > 10", "77"),
            ("SELECT COUNT(*) FROM t WHERE id IN (5, 77)", "2"),
            (
                "SELECT id FROM t WHERE id IN (5, 77, 999) ORDER BY tag LIMIT 2",
                "999;77",
            ),
            ("SELECT id FROM t WHERE id IN (5, 77) ORDER BY tag", "77;5"),
        ],
        true,
    )?;
    let mut db = Scoped::new(Database::open(path)?, Database::close);
    assert!(matches!(
        check(&mut db, "SELECT id FROM t WHERE id IN (77)", "77")?,
        Plan::RowidSeek(77)
    ));
    assert!(
        matches!(check(&mut db,"SELECT id FROM t WHERE id IN ()","")?,Plan::RowidRange(r) if r.lo>r.hi)
    );
    let rp = db.query_params(
        "SELECT id FROM t WHERE id IN (?, ?) ORDER BY id",
        &[Int(77), Int(5)],
    )?;
    assert!(matches!(rp.outcome.plan, Plan::RowidSeek(_)));
    assert_eq!(tpd_fmt(&rp), "5;77");
    Ok(())
}
#[test]
fn rowid_in_and_or_preserve_affinity_intersection_direct_gate_and_prepared_parity() -> TestResult {
    let _fs = MemRoot::new();
    db!(db, "/disj_rowid_edge.db");
    db.exec("CREATE TABLE t (id INTEGER PRIMARY KEY, a INTEGER, b INTEGER, v INTEGER); CREATE INDEX ix_a ON t (a); CREATE UNIQUE INDEX ix_ab ON t (a,b); INSERT INTO t VALUES (-9223372036854775808,1,1,1),(-5,1,2,1),(1,7,10,-9223372036854775808),(2,1,20,5),(5,7,30,5),(9223372036854775807,2,40,1);")?;
    for (pred, want) in [
        (
            "id IN ('1', 2.0, 2.5, 'abc', X'01', NULL, -5, 1, 1)",
            "-5;1;2",
        ),
        ("id = '1' OR id = 2.0 OR id = 1 OR id = NULL", "1;2"),
        ("rowid IN (1, 2, 5) AND id IN (2, 5, 9)", "2;5"),
        (
            "id = -9223372036854775808 OR id = 9223372036854775808.0",
            "-9223372036854775808",
        ),
        (
            "id IN (-9223372036854775808, 9223372036854775807)",
            "-9223372036854775808;9223372036854775807",
        ),
        ("id IN (NULL, 'abc', 1.5)", ""),
        ("id NOT IN (1, NULL)", ""),
    ] {
        check(
            db,
            &format!("SELECT id FROM t WHERE {pred} ORDER BY id"),
            want,
        )?;
    }
    assert_eq!(
        db.query("SELECT id FROM t WHERE id NOT IN ()")?.rows.len(),
        6
    );
    assert!(matches!(
        check(
            db,
            "SELECT id FROM t WHERE id IN (1, 5) AND id IN (2, 5)",
            "5"
        )?,
        Plan::RowidSeek(5)
    ));
    assert!(
        matches!(check(db,"SELECT id FROM t WHERE id IN (1, 2) AND id IN (5, 9)","")?,Plan::RowidRange(r) if r.lo>r.hi)
    );
    assert!(matches!(
        check(
            db,
            "SELECT id FROM t WHERE a = 1 AND b = 20 AND id IN (2, 5, 9)",
            "2"
        )?,
        Plan::IndexEq
    ));
    assert!(matches!(
        check(
            db,
            "SELECT id FROM t INDEXED BY ix_a WHERE a = 7 AND id IN (5, 9)",
            "5"
        )?,
        Plan::IndexEq
    ));
    for (pred, args, cached) in [
        ("id = ?", vec![Int(1)], true),
        ("? = id AND a = 1", vec![Int(2)], true),
        ("id = ?", vec![OwnedVal::Null], true),
        ("id = ? AND id IN (1, 5)", vec![Int(5)], true),
        ("id IN (?)", vec![Int(5)], false),
        ("id IN (?, ?)", vec![Int(1), Int(2)], false),
        ("id IN (?, ?)", vec![OwnedVal::Null, OwnedVal::Null], false),
        ("id = ? OR id = ?", vec![Int(1), Int(2)], false),
        ("id IN (?, ?) AND a = 1", vec![Int(1), Int(2)], false),
        ("id = a AND id IN (?, ?)", vec![Int(1), Int(2)], false),
        ("id > ?", vec![Int(1)], false),
    ] {
        let sql = format!("SELECT id FROM t WHERE {pred}");
        db.reads.clear();
        db.query_params(&sql, &args)?;
        assert_eq!(db.reads.len(), cached as usize, "{sql}");
        if cached {
            assert_eq!(db.reads[0].sql, sql.as_str())
        }
    }
    let eq = "SELECT id FROM t WHERE id = ? AND id IN (1, 5)";
    assert_eq!(tpd_fmt(&db.query_params(eq, &[Int(5)])?), "5");
    assert_eq!(db.reads.len(), 1);
    assert_eq!(tpd_fmt(&db.query_params(eq, &[Int(2)])?), "");
    db.exec("CREATE TABLE tc (id INTEGER PRIMARY KEY,a INTEGER,u INTEGER,b INTEGER);CREATE INDEX ix_tc_a ON tc(a); CREATE UNIQUE INDEX ix_tc_u ON tc(u); CREATE INDEX ix_tc_b ON tc(b); INSERT INTO tc VALUES(1,7,100,10),(5,7,200,20),(6,7,300,99);")?;
    let id_b = "SELECT id FROM tc WHERE id = ? AND b IN (10, 20)";
    let a_b = "SELECT id FROM tc WHERE a = ? AND b IN (10, 20)";
    db.reads.clear();
    assert_eq!(tpd_fmt(&db.query_params(id_b, &[Int(5)])?), "5");
    assert_eq!(db.reads.len(), 1);
    assert_eq!(db.reads[0].sql, id_b);
    assert_eq!(tpd_fmt(&db.query_params(id_b, &[Int(6)])?), "");
    db.reads.clear();
    db.query_params(a_b, &[Int(7)])?;
    assert!(db.reads.is_empty());
    for (sql, args, sel, want) in [
        (id_b, vec![Int(5)], true, "5\n"),
        (a_b, vec![Int(7)], true, "1\n5\n"),
        (
            "SELECT id FROM tc WHERE u = ? AND b IN (10, 20)",
            vec![Int(200)],
            true,
            "5\n",
        ),
        (
            "SELECT id FROM tc WHERE b IN (10, 20)",
            vec![],
            false,
            "1\n5\n",
        ),
        (
            "SELECT id FROM tc INDEXED BY ix_tc_b WHERE b IN (10, 20)",
            vec![],
            false,
            "1\n5\n",
        ),
        (
            "SELECT id FROM tc WHERE id > ? AND b IN (10, 20)",
            vec![Int(1)],
            false,
            "5\n",
        ),
    ] {
        let st = db.prepare(sql)?;
        assert_eq!(
            matches!(st.plan.body, PreparedBody::Select(_)),
            sel,
            "{sql}"
        );
        checked_finish(st, db)?;
        assert_eq!(fs_prepared(db, sql, &args)?, want)
    }
    for sql in [
        "SELECT id FROM t WHERE a = 7 AND abs(v) > 0 AND id IN (5, 999) ORDER BY rowid",
        "SELECT id FROM t NOT INDEXED WHERE abs(v) > 0 AND id IN (5, 999) ORDER BY rowid",
        "SELECT id FROM t WHERE a = 7 AND abs(v) > 0 AND id IN (5, 999)",
        "SELECT id FROM t WHERE a = 7 AND id IN (2, 5)",
    ] {
        check(db, sql, "5")?;
        assert_eq!(run_int_rows(db, sql)?, vec![5]);
    }
    assert!(
        run_int_rows(
            db,
            "SELECT id FROM t WHERE a = 7 AND abs(v) > 0 AND id IN (999, NULL) ORDER BY rowid"
        )?
        .is_empty()
    );
    assert_eq!(
        fs_prepared(
            db,
            "SELECT id FROM t WHERE a = ? AND id IN (2, 5)",
            &[Int(7)]
        )?,
        "5\n"
    );
    assert_eq!(
        plan_tag(db, "SELECT id FROM t WHERE a = ? AND b IN (10, 20)")?,
        4
    );
    for (sql, arg) in [
        (
            "SELECT id FROM t NOT INDEXED WHERE abs(v) > 0 AND id IN (-?, 999) ORDER BY id",
            -5,
        ),
        (
            "SELECT id FROM t NOT INDEXED WHERE abs(v) > 0 AND (id = -? OR id = 999) ORDER BY id",
            -5,
        ),
        (
            "SELECT id FROM t NOT INDEXED WHERE abs(v) > 0 AND id IN (-(-?), 999) ORDER BY id",
            5,
        ),
        (
            "SELECT id FROM (SELECT id FROM t NOT INDEXED WHERE abs(v) > 0 AND id IN (-?, 999))",
            -5,
        ),
    ] {
        assert_eq!(tpd_fmt(&db.query_params(sql, &[Int(arg)])?), "5");
        assert_eq!(fs_prepared(db, sql, &[Int(arg)])?, "5\n");
    }
    let mixed =
        "SELECT id FROM t NOT INDEXED WHERE abs(v) > 0 AND id = -? AND id IN (-?, 999) ORDER BY id";
    assert!(matches!(
        db.query_params(mixed, &[Int(-1), Int(-5)]),
        Err(Error::IntegerOverflow)
    ));
    assert!(matches!(
        fs_prepared(db, mixed, &[Int(-1), Int(-5)]),
        Err(Error::IntegerOverflow)
    ));
    for expr in ["-?1", "-(-?1)"] {
        let sql = format!(
            "SELECT count(*) FROM t WHERE {expr} BETWEEN 0 AND ('a' || 'b') AND (?2 || ?2) IS NOT NULL"
        );
        assert!(matches!(
            fs_prepared(
                db,
                &sql,
                &[Int(-1), OwnedVal::Text(vec![b'a'; 10 * 1024 * 1024])]
            ),
            Err(Error::Unsupported)
        ))
    }
    Ok(())
}
#[test]
fn rowid_in_list_yields_to_a_competing_non_unique_secondary_index_above_the_fixed_cap() -> TestResult
{
    let _fs = MemRoot::new();
    db!(db, "/disj_compete.db");
    db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY,a INTEGER,v INTEGER);CREATE INDEX ix_a ON t(a); INSERT INTO t VALUES(1,0,-9223372036854775808);")?;
    for i in 2..32 {
        db.exec_params("INSERT INTO t VALUES (?,0,1)", &[Int(i)])?;
    }
    db.exec("INSERT INTO t VALUES(32,7,5)")?;
    let list = |lo, hi| {
        (lo..=hi)
            .map(|i: i64| i.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let at = list(17, 32);
    let over = format!("1,{at}");
    let all = list(1, 32);
    for ids in ["31, 32", &at] {
        assert!(matches!(
            check(
                db,
                &format!("SELECT id FROM t WHERE id IN ({ids}) AND a = 7"),
                "32"
            )?,
            Plan::RowidSeek(_)
        ))
    }
    for pred in [
        format!("id IN ({over})"),
        format!("id IN ({all})"),
        format!(
            "({})",
            over.split(',')
                .map(|s| format!("id = {s}"))
                .collect::<Vec<_>>()
                .join(" OR ")
        ),
    ] {
        assert!(matches!(
            check(
                db,
                &format!("SELECT id FROM t WHERE abs(v) > 0 AND {pred} AND a = 7"),
                "32"
            )?,
            Plan::IndexEq
        ))
    }
    let p = format!("SELECT id FROM t WHERE a = ? AND id IN ({over})");
    assert_eq!(plan_tag(db, &p)?, 4);
    for _ in 0..2 {
        assert_eq!(fs_prepared(db, &p, &[Int(7)])?, "32\n");
        assert_eq!(db.session.frame.len(), 1);
        assert_eq!(db.session.frame[0].source.list_probe, RowidListProbe::Skip);
        assert_eq!(
            fs_prepared(
                db,
                "SELECT id FROM t WHERE abs(v) > 0 AND id IN (31, 32)",
                &[]
            )?,
            "31\n32\n"
        );
        assert_eq!(db.session.frame[0].source.list_probe, RowidListProbe::Allow)
    }
    assert_ne!(
        plan_tag(db, "SELECT id FROM t WHERE a = ? AND id IN (31, 32)")?,
        4
    );
    let rs = db.query(&format!("SELECT id FROM t WHERE id IN ({all})"))?;
    assert_eq!(rs.rows.len(), 32);
    assert!(matches!(rs.outcome.plan, Plan::RowidSeek(_)));
    db.exec("BEGIN; UPDATE t SET a = 7;")?;
    for i in 33..=300 {
        db.exec_params("INSERT INTO t VALUES (?,7,1)", &[Int(i)])?;
    }
    db.exec("COMMIT")?;
    assert_eq!(probe_budget(&db.session.pager), INDEX_PROBE_CAP);
    let sql = format!("SELECT id FROM t WHERE abs(v) > 0 AND id IN (2,{at}) AND a = 7 ORDER BY id");
    assert!(matches!(db.query(&sql), Err(Error::IntegerOverflow)));
    assert!(matches!(
        fs_prepared(db, &sql, &[]),
        Err(Error::IntegerOverflow)
    ));
    let ok = sql.replace("abs(v) > 0 AND ", "");
    let rs = db.query(&ok)?;
    assert_eq!(rs.rows.len(), 17);
    assert!(matches!(rs.outcome.plan, Plan::TableScan));
    assert_eq!(run_int_rows(db, &ok)?.len(), 17);
    db.exec("CREATE TABLE ti(id INTEGER PRIMARY KEY,v INTEGER);CREATE INDEX ix_ti_id ON ti(id);INSERT INTO ti VALUES(1,-9223372036854775808);")?;
    let mut terms = vec![];
    for i in 2..=18 {
        db.exec_params("INSERT INTO ti VALUES (?,1)", &[Int(i)])?;
        terms.push(format!("id = {i}"))
    }
    let sql = format!(
        "SELECT id FROM ti WHERE abs(v) > 0 AND id > ? AND ({})",
        terms.join(" OR ")
    );
    assert!(matches!(
        db.query_params(&sql, &[Int(0)]),
        Err(Error::IntegerOverflow)
    ));
    assert!(matches!(
        fs_prepared(db, &sql, &[Int(0)]),
        Err(Error::IntegerOverflow)
    ));
    assert_eq!(db.query_params(&sql, &[Int(1)])?.rows.len(), 17);
    assert!(!fs_prepared(db, &sql, &[Int(1)])?.is_empty());
    Ok(())
}
