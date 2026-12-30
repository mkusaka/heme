use super::*;

// Independent pins for the borrowed-scan fast paths: typed COUNT(*), exact rowid
// bounds, bound point projections and register aggregates. Every expected answer
// is written out here, never read back through the scan under test.
/// Which way `fast_agg` answers `sql` over "/db".
pub fn fs_route(sql: &str) -> Result<Str, Error> {
    let p = Pager::open("/db")?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let Some(ti) = s.table_index(&q.sources[0].name) else {
        return Err(Error::NotFound);
    };
    let tbl = &s.tables[ti as usize];
    let t = TableRef {
        cols: &tbl.cols,
        rowid_alias: tbl.rowid_alias,
        root: tbl.root,
        without_rowid: tbl.without_rowid,
        generated: None,
    };
    bind_query(&mut q, t)?;
    let mut rel = relation();
    let mut out = Output::memory();
    match fast_agg(
        p,
        &q,
        t,
        Run {
            destination: Destination::Typed,
            header: false,
            pull: false,
            exists_only: false,
            trusted_indexes: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut rel,
        &mut out,
    )? {
        FastAggRun::Done(_) => Ok(Str::lit("done")),
        FastAggRun::Ineligible => Ok(Str::lit("ineligible")),
        FastAggRun::BailToGeneric => Ok(Str::lit("bail")),
    }
}

/// The page requests and plan of one execution of `sql` over "/db".
pub fn fs_run(sql: &str) -> Result<(u64, Plan), Error> {
    let p = Pager::open("/db")?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(256);
    let before = p.requests;
    let outcome = execute(p, &mut q, &s, &mut out)?;
    Ok((p.requests - before, outcome.plan))
}

pub fn fs_cell(v: &OwnedVal, text: &mut Bytes) {
    if let OwnedVal::Int(n) = v {
        push_i64_text(text, *n);
    } else if let OwnedVal::Real(f) = v {
        fmt_real(*f, text);
    } else if let OwnedVal::Text(b) = v {
        text.extend_from_slice(b);
    } else if let OwnedVal::Blob(b) = v {
        text.extend_from_slice(b);
    }
}

/// Every row of one prepared execution, as TSV.
pub fn fs_prepared(db: &mut Database, sql: &str, params: &[OwnedVal]) -> Result<Str, Error> {
    let mut st = db.prepare(sql)?;
    let mut text = Bytes::new();
    let run = 'try_1: {
        for i in 0..params.len() as u64 {
            match st.bind((i + 1) as u32, &params[i as usize].clone()) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        while (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) == StepResult::Row
        {
            for c in 0..st.column_count() {
                if c > 0 {
                    text.push(b'\t');
                }
                fs_cell(
                    match st.column(c) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                    &mut text,
                );
            }
            text.push(b'\n');
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = run {
        return Err(e);
    }
    Ok(bytes_to_str(&text).unwrap_or_else(|_| Str::lit("<bad>")))
}

/// A script that fills `id` 1..=n of an empty table by doubling.
pub fn fs_fill(table: &str, n: u64) -> Str {
    let mut s = Bytes::new();
    s.extend_from_slice(Str::from(format!("INSERT INTO {table}(id) VALUES(1);")).as_bytes());
    let mut step = 1u64;
    while step < n {
        s.extend_from_slice(
            Str::from(format!(
                "INSERT INTO {table}(id) SELECT id + {step} FROM {table};"
            ))
            .as_bytes(),
        );
        step *= 2;
    }
    s.extend_from_slice(Str::from(format!("DELETE FROM {table} WHERE id > {n};")).as_bytes());
    bytes_to_str(&s).unwrap_or_default()
}

pub fn fs_is_point(db: &mut Database, sql: &str) -> Result<bool, Error> {
    let st = db.prepare(sql)?;
    let point = matches!(st.plan.body, PreparedBody::Point(_));
    checked_finish(st, db)?;
    Ok(point)
}

#[test]
fn typed_count_counts_borrowed_leaves_on_empty_one_leaf_and_multi_level_tables() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; CREATE TABLE e(id INTEGER PRIMARY KEY); CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT)")?;
        let _ = db.exec("CREATE TABLE w(k TEXT PRIMARY KEY, v) WITHOUT ROWID; INSERT INTO w VALUES('a',1),('b',2)")?;
        let empty = db.query("SELECT COUNT(*) FROM e")?;
        assert!(
            matches!(empty.outcome.plan, Plan::CountStar)
                && empty.outcome.peak_rows == 1
                && integer_cell(&empty.rows[0].vals[0])? == 0
        );
        let _ = db.exec(&fs_fill("t", 2000))?;
        let _ = db.exec("UPDATE t SET v = 'row ' || id")?;
        let full = db.query("SELECT COUNT(*) FROM t")?;
        assert!(
            matches!(full.outcome.plan, Plan::CountStar)
                && integer_cell(&full.rows[0].vals[0])? == 2000
        );
        assert_eq!(&*fs_prepared(db, "SELECT COUNT(*) FROM t", &[])?, "2000\n");
        assert_eq!(
            &*fs_prepared(db, "SELECT COUNT(*) FROM sqlite_schema", &[])?,
            "3\n"
        );
        let _ = db.exec("BEGIN; DELETE FROM t WHERE id > 1500")?;
        assert_eq!(&*fs_prepared(db, "SELECT COUNT(*) FROM t", &[])?, "1500\n");
        let _ = db.exec("ROLLBACK")?;
        // Each excluded shape still counts exactly, through the general executor.
        for (sql, want) in [
            (
                Str::lit("SELECT COUNT(*) FROM t WHERE id > 1990"),
                Str::lit("10\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM t HAVING COUNT(*) > 5000"),
                Str::new(),
            ),
            (Str::lit("SELECT COUNT(*) + 1 FROM t"), Str::lit("2001\n")),
            (
                Str::lit("SELECT COUNT(*) FROM t LIMIT 1 OFFSET 1"),
                Str::new(),
            ),
            (
                Str::lit("SELECT COUNT(*) FILTER (WHERE id < 3) FROM t"),
                Str::lit("2\n"),
            ),
            (Str::lit("SELECT COUNT(*) FROM w"), Str::lit("2\n")),
        ]
        .iter()
        {
            assert_eq!(&*fs_prepared(db, sql, &[])?, &*want);
            assert!(!matches!(db.query(sql)?.outcome.plan, Plan::CountStar));
        }
        Ok(())
    }
}

#[test]
fn rowid_bounds_fold_fractional_textual_null_and_extreme_operands_exactly() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v); INSERT INTO t VALUES(-9223372036854775808,'min'),(-1,'m'),(0,'z'),(1,'a'),(2,'b'),(3,'c'),(4,'d'),(5,'e'),(9223372036854775807,'max')",
        )?;
        for (filter, want) in [
            (Str::lit("id > 2.5 AND id < 4.5"), Str::lit("c,d")),
            (Str::lit("id >= -0.5 AND id <= 1.5"), Str::lit("z,a")),
            (Str::lit("id BETWEEN '2' AND '4.0'"), Str::lit("b,c,d")),
            (Str::lit("id BETWEEN 1.5 AND 3"), Str::lit("b,c")),
            (Str::lit("id < 'x'"), Str::lit("min,m,z,a,b,c,d,e,max")),
            (Str::lit("id > x'00'"), Str::new()),
            (Str::lit("id = 2.0"), Str::lit("b")),
            (Str::lit("id = 2.5"), Str::new()),
            (Str::lit("id > NULL"), Str::new()),
            (Str::lit("id BETWEEN NULL AND 3"), Str::new()),
            (Str::lit("id >= 9223372036854775807"), Str::lit("max")),
            (Str::lit("id > 9223372036854775807"), Str::new()),
            (Str::lit("id <= -9223372036854775808"), Str::lit("min")),
            (Str::lit("id < -9223372036854775808"), Str::new()),
            (Str::lit("id > 9.3e18"), Str::new()),
            (Str::lit("id < -9.3e18"), Str::new()),
            (Str::lit("id > -9.3e18 AND id < -0.5"), Str::lit("min,m")),
            (Str::lit("id > 4 AND id < 2"), Str::new()),
        ]
        .iter()
        {
            assert_eq!(
                &*write_test_script(&Str::from(format!(
                    "SELECT group_concat(v) FROM t WHERE {filter}"
                )))?,
                &*Str::from(format!("{want}\n"))
            );
        }
        let (_, inner) = fs_run("SELECT v FROM t WHERE id > 1.5 AND id <= 3")?;
        assert!(matches!(inner, Plan::RowidRange(r) if r.lo == 2 && r.hi == 3));
        let (_, empty) = fs_run("SELECT v FROM t WHERE id BETWEEN 4 AND 2")?;
        assert!(matches!(empty, Plan::RowidRange(r) if r.lo > r.hi));
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let range = "SELECT v FROM t WHERE id > ?1 AND id <= ?2";
        assert_eq!(
            &*fs_prepared(
                db,
                range,
                &[OwnedVal::Real(1.5), OwnedVal::Text(own_bytes(b"3"))]
            )?,
            "b\nc\n"
        );
        assert_eq!(
            &*fs_prepared(db, range, &[OwnedVal::Null, OwnedVal::Int(3)])?,
            ""
        );
        assert_eq!(
            &*fs_prepared(
                db,
                range,
                &[OwnedVal::Int(4), OwnedVal::Blob(own_bytes(b"1"))]
            )?,
            "e\nmax\n"
        );
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT v FROM t WHERE id BETWEEN ?1 AND ?2",
                &[OwnedVal::Real(-1e300), OwnedVal::Real(-0.5)]
            )?,
            "min\nm\n"
        );
        Ok(())
    }
}

#[test]
fn bound_point_projections_of_two_to_eight_columns_decode_one_record_header() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA page_size=512; CREATE TABLE p(id INTEGER PRIMARY KEY, a, b REAL, c TEXT, d, e, f, g); INSERT INTO p VALUES(1, 10, 2, 'x', NULL, x'0102', -7, 3.5), (2, 'big', 1, 'y', 1, 2, 3, 4)",
        )?;
        let _ = write_test_script(
            "UPDATE p SET a = zeroblob(5000) WHERE id = 2; ALTER TABLE p ADD COLUMN h; ALTER TABLE p ADD COLUMN k DEFAULT 5",
        )?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let eight = "SELECT id, a, b, c, d, e, f, g FROM p WHERE id = ?1";
        assert!(fs_is_point(db, eight)?);
        assert_eq!(
            &*fs_prepared(db, eight, &[OwnedVal::Int(1)])?,
            "1\t10\t2.0\tx\t\t\x01\x02\t-7\t3.5\n"
        );
        assert_eq!(
            &*fs_prepared(db, eight, &[OwnedVal::Text(own_bytes(b"1.0"))])?,
            "1\t10\t2.0\tx\t\t\x01\x02\t-7\t3.5\n"
        );
        assert_eq!(&*fs_prepared(db, eight, &[OwnedVal::Int(3)])?, "");
        assert_eq!(&*fs_prepared(db, eight, &[OwnedVal::Real(1.5)])?, "");
        // A short record reads the column added without a DEFAULT as NULL.
        assert!(fs_is_point(db, "SELECT h, id FROM p WHERE id = ?1")?);
        assert_eq!(
            &*fs_prepared(db, "SELECT h, id FROM p WHERE id = ?1", &[OwnedVal::Int(1)])?,
            "\t1\n"
        );
        // An overflowing record hands the read to the full cursor.
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT length(a), c FROM p WHERE id = ?1",
                &[OwnedVal::Int(2)]
            )?,
            "5000\ty\n"
        );
        assert_eq!(
            &*fs_prepared(db, "SELECT c, f FROM p WHERE id = ?1", &[OwnedVal::Int(2)])?,
            "y\t3\n"
        );
        for &sql in [
            "SELECT k, id FROM p WHERE id = ?1",
            "SELECT id, a FROM p WHERE id = ?1 AND c = 'x'",
            "SELECT a, b FROM p WHERE id > ?1",
            "SELECT id, a+1 FROM p WHERE id = ?1",
        ]
        .iter()
        {
            assert!(!fs_is_point(db, sql)?);
        }
        assert_eq!(
            &*fs_prepared(db, "SELECT k, id FROM p WHERE id = ?1", &[OwnedVal::Int(1)])?,
            "5\t1\n"
        );
        Ok(())
    }
}

#[test]
fn register_aggregates_match_sqlite_on_empty_null_mixed_overflowing_and_filtered_inputs()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE e(id INTEGER PRIMARY KEY, v INT); CREATE TABLE n(id INTEGER PRIMARY KEY, v INT); INSERT INTO n VALUES(1,NULL),(2,NULL)",
        )?;
        let _ = write_test_script(
            "CREATE TABLE m(id INTEGER PRIMARY KEY, k INT, v); INSERT INTO m VALUES(1,1,10),(2,2,-3),(3,1,NULL),(4,2,2.5),(5,3,'7'),(6,1,'abc'),(7,3,4)",
        )?;
        let _ = write_test_script(
            "CREATE TABLE o(id INTEGER PRIMARY KEY, v); INSERT INTO o VALUES(1,9223372036854775807),(2,1),(3,-5)",
        )?;
        let all = "COUNT(*), COUNT(v), SUM(v), TOTAL(v), AVG(v), MIN(v), MAX(v)";
        assert_eq!(
            &*write_test_script(&Str::from(format!("SELECT {all} FROM e")))?,
            "0\t0\t\t0.0\t\t\t\n"
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!("SELECT {all} FROM n")))?,
            "2\t0\t\t0.0\t\t\t\n"
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!("SELECT {all} FROM m")))?,
            "7\t6\t20.5\t20.5\t3.4166666666666665\t-3\tabc\n"
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!("SELECT {all} FROM m WHERE k = 1")))?,
            "3\t2\t10.0\t10.0\t5.0\t10\tabc\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT COUNT(*), SUM(v), MIN(v), MAX(v) FROM m WHERE id BETWEEN 2 AND 4 AND v IS NOT NULL"
            )?,
            "2\t-0.5\t-3\t2.5\n"
        );
        assert_eq!(
            &*write_test_script("SELECT SUM(id), MAX(id) FROM m WHERE id > 5")?,
            "13\t7\n"
        );
        assert_eq!(
            &*write_test_script("SELECT TOTAL(v), AVG(v) FROM o")?,
            "9.2233720368547758e+18\t3.0744573456182584e+18\n"
        );
        let overflow = match 'try_2: {
            let _ = match write_test_script("SELECT SUM(v) FROM o") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        assert!(overflow);
        for sql in [
            Str::from(format!("SELECT {all} FROM m")),
            Str::lit("SELECT TOTAL(v), AVG(v) FROM o"),
            Str::lit("SELECT COUNT(*), SUM(v) FROM m WHERE k = 1 AND id < 6"),
        ]
        .iter()
        {
            assert_eq!(&*fs_route(sql)?, "done");
        }
        // Integer overflow leaves the register to `add_agg`, which reports it as the general path does.
        let routed = match 'try_3: {
            let _ = match fs_route("SELECT SUM(v) FROM o") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        assert!(routed);
        // Only an integer register decides a predicate; text meets the general executor.
        assert_eq!(&*fs_route("SELECT COUNT(*) FROM m WHERE v > 0")?, "bail");
        assert_eq!(
            &*write_test_script("SELECT COUNT(*) FROM m WHERE v > 0")?,
            "5\n"
        );
        assert_eq!(&*fs_route("SELECT SUM(v+0) FROM m")?, "done");
        assert_eq!(&*write_test_script("SELECT SUM(v+0) FROM m")?, "20.5\n");
        for &sql in [
            "SELECT SUM(v/1) FROM m",
            "SELECT COUNT(DISTINCT v) FROM m",
            "SELECT SUM(v) FILTER (WHERE k=1) FROM m",
            "SELECT k, SUM(v) FROM m",
            "SELECT SUM(v) FROM m HAVING SUM(v) > 0",
            "SELECT group_concat(v) FROM m",
        ]
        .iter()
        {
            assert_eq!(&*fs_route(sql)?, "ineligible");
        }
        Ok(())
    }
}

#[test]
fn register_grouping_keeps_null_and_negative_keys_ordering_and_unbounded_group_counts() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE g(id INTEGER PRIMARY KEY, k INT, v INT); INSERT INTO g VALUES(1,2,5),(2,NULL,1),(3,-4,7),(4,2,NULL),(5,-4,-1),(6,NULL,3),(7,0,0)",
        )?;
        let sql = "SELECT k, COUNT(*), SUM(v), MIN(v) FROM g GROUP BY k";
        assert_eq!(&*fs_route(sql)?, "done");
        assert_eq!(
            &*write_test_script(&Str::from(format!("{sql} ORDER BY k")))?,
            "\t2\t4\t1\n-4\t2\t6\t-1\n0\t1\t0\t0\n2\t2\t5\t5\n"
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!("{sql} ORDER BY k DESC")))?,
            "2\t2\t5\t5\n0\t1\t0\t0\n-4\t2\t6\t-1\n\t2\t4\t1\n"
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!("{sql} ORDER BY k NULLS LAST")))?,
            "-4\t2\t6\t-1\n0\t1\t0\t0\n2\t2\t5\t5\n\t2\t4\t1\n"
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "{sql} ORDER BY k DESC NULLS FIRST LIMIT 2"
            )))?,
            "\t2\t4\t1\n2\t2\t5\t5\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, COUNT(*) FROM g WHERE id >= 3 AND v IS NOT NULL GROUP BY k ORDER BY COUNT(*) DESC, k"
            )?,
            "-4\t2\n\t1\n0\t1\n"
        );
        let _ = write_test_script("CREATE TABLE many(id INTEGER PRIMARY KEY, k INT)")?;
        let _ = write_test_script(&fs_fill("many", 1200))?;
        let _ = write_test_script("UPDATE many SET k = id % 600 - 300")?;
        assert_eq!(
            &*fs_route("SELECT k, COUNT(*) FROM many GROUP BY k")?,
            "done"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT COUNT(*), MIN(c), MAX(c) FROM (SELECT k, COUNT(*) AS c FROM many GROUP BY k)"
            )?,
            "600\t2\t2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT k, COUNT(*) FROM many GROUP BY k ORDER BY k LIMIT 2")?,
            "-300\t2\n-299\t2\n"
        );
        Ok(())
    }
}

#[test]
fn a_late_text_group_key_goes_straight_to_the_general_executor_with_exact_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script("CREATE TABLE x(id INTEGER PRIMARY KEY, k, v INT)")?;
        let _ = write_test_script(&fs_fill("x", 3000))?;
        let _ = write_test_script(
            "UPDATE x SET k = id % 3, v = id; INSERT INTO x VALUES(3001, 'z', 1)",
        )?;
        let sql = "SELECT k, COUNT(*), SUM(v) FROM x GROUP BY k";
        assert_eq!(&*fs_route(sql)?, "bail");
        assert_eq!(
            &*write_test_script(&Str::from(format!("{sql} ORDER BY k")))?,
            "0\t1000\t1501500\n1\t1000\t1499500\n2\t1000\t1500500\nz\t1\t1\n"
        );
        // One borrowed scan up to the late key, then one general scan: never a third.
        let (late, _) = fs_run(sql)?;
        let (general, _) = fs_run("SELECT k, COUNT(*), SUM(v) FROM x GROUP BY k || ''")?;
        assert!(late > general && late <= 2 * general + 2);
        Ok(())
    }
}

#[test]
fn an_overflowing_row_in_a_filtered_aggregate_hands_the_whole_scan_back() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA page_size=512; CREATE TABLE o(id INTEGER PRIMARY KEY, v INT, s TEXT); INSERT INTO o VALUES(1,4,'a'),(2,5,zeroblob(5000)),(3,6,'c')",
        )?;
        let sql = "SELECT COUNT(*), SUM(v) FROM o WHERE v > 4";
        assert_eq!(&*fs_route(sql)?, "bail");
        assert_eq!(&*write_test_script(sql)?, "2\t11\n");
        // The range skips the overflowing row without reading it.
        assert_eq!(
            &*fs_route("SELECT SUM(v) FROM o WHERE id <> 2 AND id >= 3")?,
            "done"
        );
        assert_eq!(
            &*write_test_script("SELECT SUM(v) FROM o WHERE id >= 3")?,
            "6\n"
        );
        Ok(())
    }
}

/// "/db" with its stored 1.5 rewritten in place to the IEEE NaN 0x7ff8....
pub fn fs_nan_fixture() -> Result<(), Error> {
    let _ = write_test_script(
        "CREATE TABLE r(id INTEGER PRIMARY KEY, a INT, x); INSERT INTO r VALUES(1, 7, 1.5), (2, 8, 2.25), (3, 9, NULL)",
    )?;
    let mut file = fs::read("/db").map_err(|_| Error::Io)?;
    // 1.5 is 0x3ff8 followed by six zero bytes, the only 0x3ff8 in this file.
    let mut found = 0u64;
    for at in 0..(file.len() as u64 - 1) {
        if file[at as usize] == 0x3f && file[(at + 1) as usize] == 0xf8 {
            file[at as usize] = 0x7f;
            found += 1;
        }
    }
    assert_eq!(found, 1);
    fs::write("/db", &file).map_err(|_| Error::Io)?;
    Ok(())
}

#[test]
fn a_stored_ieee_nan_reads_as_null_in_point_projections_and_aggregates() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs_nan_fixture()?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let point = "SELECT a, x FROM r WHERE id = ?1";
        assert!(fs_is_point(db, point)?);
        assert_eq!(&*fs_prepared(db, point, &[OwnedVal::Int(1)])?, "7\t\n");
        assert_eq!(&*fs_prepared(db, point, &[OwnedVal::Int(2)])?, "8\t2.25\n");
        let sql = "SELECT COUNT(x), SUM(x), MIN(x), MAX(x) FROM r";
        assert_eq!(&*fs_route(sql)?, "done");
        assert_eq!(&*fs_prepared(db, sql, &[])?, "1\t2.25\t2.25\t2.25\n");
        assert_eq!(
            &*fs_prepared(db, "SELECT COUNT(*) FROM r WHERE x IS NULL AND a > 0", &[])?,
            "2\n"
        );
        assert_eq!(
            &*fs_route("SELECT a, COUNT(*) FROM r WHERE x IS NULL GROUP BY a")?,
            "done"
        );
        assert_eq!(&*fs_route("SELECT x, COUNT(*) FROM r GROUP BY x")?, "bail");
        assert_eq!(
            &*fs_prepared(db, "SELECT x, COUNT(*) FROM r GROUP BY x ORDER BY x", &[])?,
            "\t2\n2.25\t1\n"
        );
        Ok(())
    }
}

#[test]
fn borrowed_pull_serves_local_overflow_index_generated_and_clock_default_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA page_size=512; CREATE TABLE loc(id INTEGER PRIMARY KEY, k INT, v INT); CREATE INDEX loc_k ON loc(k); INSERT INTO loc VALUES(1,1,10),(2,2,20),(3,2,30),(4,3,40); CREATE TABLE p(id INTEGER PRIMARY KEY, k INT, s TEXT, g INT GENERATED ALWAYS AS (k * 10 + 1) VIRTUAL); CREATE INDEX p_k ON p(k); INSERT INTO p(id,k,s) VALUES(1,2,'small'),(2,2,hex(zeroblob(800))),(3,3,'tail'),(4,2,'mid');",
        )?;
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Local ordered scan and indexed equality never copy a 4 KiB/512 B page into buf.page.
        assert_eq!(
            &*fs_prepared(db, "SELECT id, v FROM loc ORDER BY id", &[])?,
            "1\t10\n2\t20\n3\t30\n4\t40\n"
        );
        assert!(db.session.frame.len() == 1 && db.session.frame[0].buf.page.is_empty());
        assert_eq!(
            &*fs_prepared(db, "SELECT id, v FROM loc WHERE k = 2", &[])?,
            "2\t20\n3\t30\n"
        );
        assert!(db.session.frame.len() == 1 && db.session.frame[0].buf.page.is_empty());
        // Mid-scan window reset and pool eviction fall back cleanly to page_into.
        let mut st = db.prepare("SELECT id, v FROM loc ORDER BY id")?;
        let run = 'try_4: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
                    && (match integer_cell(match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) == 1
            );
            db.session.pager.io.proof_run = None;
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
                    && (match integer_cell(match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) == 2
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
                    && (match integer_cell(match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) == 3
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Row
                    && (match integer_cell(match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) == 4
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        // Overflow row mixed with local rows in .Ordered (forward, reverse, range) and .Index, plus virtual generated col.
        assert_eq!(
            &*fs_prepared(db, "SELECT id, length(s), g FROM p ORDER BY id", &[])?,
            "1\t5\t21\n2\t1600\t21\n3\t4\t31\n4\t3\t21\n"
        );
        assert_eq!(
            &*fs_prepared(db, "SELECT id, length(s), g FROM p ORDER BY id DESC", &[])?,
            "4\t3\t21\n3\t4\t31\n2\t1600\t21\n1\t5\t21\n"
        );
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id, length(s) FROM p WHERE id BETWEEN 2 AND 3",
                &[]
            )?,
            "2\t1600\n3\t4\n"
        );
        assert_eq!(
            &*fs_prepared(db, "SELECT id, length(s), g FROM p WHERE k = 2", &[])?,
            "1\t5\t21\n2\t1600\t21\n4\t3\t21\n"
        );
        // Clock default on a prepared pull statement exercises pull_next_clocked.
        db.set_clock_wall_ns(1704164645 * 1_000_000_000);
        let _ = db.exec("CREATE TABLE clk(id INTEGER PRIMARY KEY); ALTER TABLE clk ADD ts TEXT DEFAULT CURRENT_TIMESTAMP; INSERT INTO clk(id) VALUES(1)")?;
        assert_eq!(
            &*fs_prepared(db, "SELECT id, ts FROM clk", &[])?,
            "1\t2024-01-02 03:04:05\n"
        );
        Ok(())
    }
}

#[test]
fn count_stays_exact_across_committed_and_uncommitted_wal_pages() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE w(id INTEGER PRIMARY KEY);")?;
        let _ = db.exec(&fs_fill("w", 100))?;
        let c1 = db.query("SELECT COUNT(*) FROM w")?;
        assert!(
            matches!(c1.outcome.plan, Plan::CountStar) && integer_cell(&c1.rows[0].vals[0])? == 100
        );
        let _ = db.exec("BEGIN; INSERT INTO w SELECT id + 1000 FROM w WHERE id <= 50; DELETE FROM w WHERE id <= 10;")?;
        let c2 = db.query("SELECT COUNT(*) FROM w")?;
        assert!(
            matches!(c2.outcome.plan, Plan::CountStar) && integer_cell(&c2.rows[0].vals[0])? == 140
        );
        let _ = db.exec("ROLLBACK;")?;
        assert_eq!(&*fs_prepared(db, "SELECT COUNT(*) FROM w", &[])?, "100\n");
        let _ = db.exec("BEGIN; INSERT INTO w SELECT id + 2000 FROM w WHERE id <= 20; COMMIT;")?;
        assert_eq!(&*fs_prepared(db, "SELECT COUNT(*) FROM w", &[])?, "120\n");
        Ok(())
    }
}

#[test]
fn proven_range_scan_reuses_localfields_skips_out_of_range_cells_and_survives_mid_leaf_eviction()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b TEXT, r REAL);")?;
        let _ = db.exec("BEGIN")?;
        for i in 1i64..121 {
            if i == 15 {
                let _ = db.exec("INSERT INTO t VALUES(15, NULL, NULL, 2.5)")?;
            } else if i % 5 != 0 {
                let _ = db.exec(&Str::from(format!(
                    "INSERT INTO t VALUES({i}, {}, 's{i}', {i}.5)",
                    i * 3
                )))?;
            }
        }
        let _ = db.exec("ALTER TABLE t ADD extra INT")?;
        let _ = db.exec("INSERT INTO t VALUES(200, 7, 'hi', 1.25, 99)")?;
        let _ = db.exec("COMMIT")?;
        // Mid-leaf bounded range spanning NULL, ints, text, real, and short-record trailing NULL.
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id, a, extra FROM t WHERE id BETWEEN 13 AND 17",
                &[]
            )?,
            "13\t39\t\n14\t42\t\n15\t\t\n16\t48\t\n17\t51\t\n"
        );
        // Empty range, extreme bounds, and LIMIT ending mid-leaf.
        assert_eq!(
            &*fs_prepared(db, "SELECT id, a FROM t WHERE id BETWEEN 500 AND 600", &[])?,
            ""
        );
        assert_eq!(
            &*fs_prepared(db, "SELECT id, extra FROM t WHERE id >= 200", &[])?,
            "200\t99\n"
        );
        assert_eq!(
            &*fs_prepared(db, "SELECT id, a FROM t WHERE id <= 3", &[])?,
            "1\t3\n2\t6\n3\t9\n"
        );
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id, a FROM t WHERE id BETWEEN 10 AND 100 LIMIT 3",
                &[]
            )?,
            "11\t33\n12\t36\n13\t39\n"
        );
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id, a FROM t WHERE id BETWEEN 13 AND 16 ORDER BY id DESC",
                &[]
            )?,
            "16\t48\n15\t\n14\t42\n13\t39\n"
        );
        // Mid-leaf pooled eviction falls back cleanly to Owned without losing or repeating rows.
        let mut st = db.prepare("SELECT id, a FROM t WHERE id BETWEEN 40 AND 52")?;
        let mut got: Vec<i64> = Vec::new();
        let mut evicted = false;
        let run = 'try_5: {
            while (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }) == StepResult::Row
            {
                let id = match integer_cell(match st.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                assert_eq!(
                    match integer_cell(match st.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    },
                    id * 3
                );
                got.push(id);
                if got.len() == 2 {
                    assert_eq!(db.session.frame.len() as u64, 1);
                    if let Some(leaf) = db.session.frame[0].leaf
                        && let LeafBytes::Pooled(tk) = leaf.src
                    {
                        invalidate(&mut db.session.pager.pool, tk.tag);
                        evicted = true;
                    }
                }
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(evicted);
        let want: Vec<i64> = vec![41, 42, 43, 44, 46, 47, 48, 49, 51, 52];
        assert_eq!(got.len() as u64, want.len() as u64);
        for i in 0..want.len() as u64 {
            assert_eq!(got[i as usize], want[i as usize]);
        }
        Ok(())
    }
}

#[test]
fn index_equality_stripping_preserves_null_affinity_collation_desc_point_seek_and_partial_index_semantics()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, val INT, pad TEXT, k INT, s TEXT COLLATE NOCASE, r REAL); CREATE INDEX ik_desc ON t(k DESC); CREATE INDEX is_nc ON t(s COLLATE NOCASE); CREATE INDEX ir ON t(r); CREATE INDEX ipart ON t(k) WHERE val > 100;")?;
        let _ = db.exec("INSERT INTO t VALUES(1,10,'a',1,'abc',5.0),(2,20,'b',2,'ABC',5.0),(3,200,'c',2,'Abc',6.5),(4,40,'d',NULL,'xyz',NULL),(5,50,'e',2,'abc',9007199254740992.0);")?;
        // Basic literal and parameterized equality where key sits after projected column (DESC index).
        let checks: Vec<(Str, Str)> = vec![
            (
                Str::lit("SELECT id, val FROM t WHERE k = 2"),
                Str::lit("2\t20\n3\t200\n5\t50\n"),
            ),
            (Str::lit("SELECT id FROM t WHERE k = NULL"), Str::new()),
            (
                Str::lit("SELECT id FROM t WHERE k IS NULL"),
                Str::lit("4\n"),
            ),
            (
                Str::lit("SELECT id FROM t WHERE k = 2 AND k = 3"),
                Str::new(),
            ),
            (
                Str::lit("SELECT id FROM t WHERE k = 2 AND k = 2"),
                Str::lit("2\n3\n5\n"),
            ),
            (
                Str::lit("SELECT id FROM t WHERE id = 1 AND k = 2"),
                Str::new(),
            ),
            (
                Str::lit("SELECT id FROM t WHERE id = 2 AND k = 2"),
                Str::lit("2\n"),
            ),
            (
                Str::lit("SELECT id, val FROM t WHERE k = 2 AND val = 200"),
                Str::lit("3\t200\n"),
            ),
            (
                Str::lit("SELECT id FROM t WHERE k = 2 LIMIT 10 OFFSET 1"),
                Str::lit("3\n5\n"),
            ),
            (
                Str::lit("SELECT id FROM t WHERE k = 2 ORDER BY id"),
                Str::lit("2\n3\n5\n"),
            ),
            (
                Str::lit("SELECT id FROM t WHERE k = '2'"),
                Str::lit("2\n3\n5\n"),
            ),
            (
                Str::lit("SELECT id FROM t WHERE s = 'abc'"),
                Str::lit("1\n2\n3\n5\n"),
            ),
            (
                Str::lit("SELECT id FROM t WHERE s = 'abc' AND s = 'abc' COLLATE BINARY"),
                Str::lit("1\n5\n"),
            ),
            (Str::lit("SELECT id FROM t WHERE r = 5"), Str::lit("1\n2\n")),
            (
                Str::lit("SELECT id FROM t WHERE r = 9007199254740993"),
                Str::new(),
            ),
        ];
        for i in 0..checks.len() as u64 {
            assert_eq!(
                &*fs_prepared(db, &checks[i as usize].0, &[])?,
                &*checks[i as usize].1
            );
        }
        assert_eq!(
            &*fs_prepared(db, "SELECT id, val FROM t WHERE k = ?", &[OwnedVal::Int(2)])?,
            "2\t20\n3\t200\n5\t50\n"
        );
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id, val FROM t WHERE k = ?",
                &[OwnedVal::Int(99)]
            )?,
            ""
        );
        assert_eq!(
            &*fs_prepared(db, "SELECT id FROM t WHERE k = ?", &[OwnedVal::Null])?,
            ""
        );
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id FROM t WHERE id = ? AND k = 2",
                &[OwnedVal::Int(1)]
            )?,
            ""
        );
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id FROM t WHERE id = ? AND k = 2",
                &[OwnedVal::Int(2)]
            )?,
            "2\n"
        );
        // Verify select_plan stripped the single matching equality for the prepared literal plan.
        let st = db.prepare("SELECT id, val FROM t WHERE k = 2")?;
        assert!(
            matches!(&st.plan.body, PreparedBody::Select(pl) if matches!((&**pl).query.filter, None) && (&**pl).range.count == 2)
        );
        checked_finish(st, db)?;
        // Partial index alone must never suppress rows excluded by its predicate.
        let _ = db.exec("DROP INDEX ik_desc")?;
        assert_eq!(
            &*fs_prepared(db, "SELECT id FROM t WHERE k = 2", &[])?,
            "2\n3\n5\n"
        );
        // Clock default and WITHOUT ROWID secondary index remain exact.
        db.set_clock_wall_ns(1704164645 * 1_000_000_000);
        let _ = db.exec("CREATE TABLE tc(id INTEGER PRIMARY KEY, k INT); CREATE INDEX itc ON tc(k); ALTER TABLE tc ADD ts TEXT DEFAULT CURRENT_TIMESTAMP; INSERT INTO tc(id, k) VALUES(1, 7);")?;
        assert_eq!(
            &*fs_prepared(db, "SELECT id, ts FROM tc WHERE k = 7", &[])?,
            "1\t2024-01-02 03:04:05\n"
        );
        let _ = db.exec("CREATE TABLE wr(a INT PRIMARY KEY, k INT, v INT) WITHOUT ROWID; CREATE INDEX iwr ON wr(k); INSERT INTO wr VALUES(1,2,10),(2,2,20),(3,5,30);")?;
        assert_eq!(
            &*fs_prepared(db, "SELECT a, v FROM wr WHERE k = 2", &[])?,
            "1\t10\n2\t20\n"
        );
        Ok(())
    }
}

/// Build a two-leaf 512-byte table where leaf 1 holds `[15, 20, 100]` (with row
/// 20 overflowing when `overflow_mid` is true) and leaf 2 holds a corrupt `59`,
/// with the interior divider lowered to `50` so `BETWEEN 10 AND 60` visits both.
pub fn fs_corrupt_two_leaf(overflow_mid: bool) -> Result<(), Error> {
    let mid = if overflow_mid {
        "zeroblob(600)"
    } else {
        "zeroblob(40)"
    };
    let _ = write_test_script(&Str::from(format!(
        "PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, v); INSERT INTO t VALUES(15, zeroblob(40)), (20, {mid}), (100, zeroblob(40)), (110, zeroblob(380));"
    )))?;
    let mut p = Pager::open("/db")?;
    let s = load_schema(&mut p)?;
    let Some(ti) = s.table_index("t") else {
        Pager::close(p);
        return Err(Error::NotFound);
    };
    let root = s.tables[ti as usize].root as u64;
    Pager::close(p);
    let mut file = fs::read("/db").map_err(|_| Error::Io)?;
    let rbase: u64 = (root - 1) * 512;
    assert_eq!(file[rbase as usize], PAGE_INTERIOR_TABLE);
    assert_eq!(
        (((file[(rbase + 3) as usize] as u64) << 8) | file[(rbase + 4) as usize] as u64),
        1
    );
    let roff: u64 =
        rbase + (((file[(rbase + 12) as usize] as u64) << 8) | file[(rbase + 13) as usize] as u64);
    let left: u64 = ((file[roff as usize] as u64) << 24)
        | ((file[(roff + 1) as usize] as u64) << 16)
        | ((file[(roff + 2) as usize] as u64) << 8)
        | file[(roff + 3) as usize] as u64;
    let right: u64 = ((file[(rbase + 8) as usize] as u64) << 24)
        | ((file[(rbase + 9) as usize] as u64) << 16)
        | ((file[(rbase + 10) as usize] as u64) << 8)
        | file[(rbase + 11) as usize] as u64;
    let lbase: u64 = (left - 1) * 512;
    let pbase: u64 = (right - 1) * 512;
    assert!(
        file[lbase as usize] == PAGE_LEAF_TABLE
            && (((file[(lbase + 3) as usize] as u64) << 8) | file[(lbase + 4) as usize] as u64)
                == 3
    );
    assert!(
        file[pbase as usize] == PAGE_LEAF_TABLE
            && (((file[(pbase + 3) as usize] as u64) << 8) | file[(pbase + 4) as usize] as u64)
                == 1
    );
    assert_eq!(file[(roff + 4) as usize], 100);
    file[(roff + 4) as usize] = 50;
    let coff: u64 =
        pbase + (((file[(pbase + 8) as usize] as u64) << 8) | file[(pbase + 9) as usize] as u64);
    let (_, key_at) = page_varint(&file, coff);
    assert!(key_at != 0 && file[key_at as usize] == 110);
    file[key_at as usize] = 59;
    fs::write("/db", &file).map_err(|_| Error::Io)?;
    Ok(())
}

#[test]
fn bounded_scan_rejects_corrupt_next_leaf_after_mid_leaf_eviction_or_overflow_spill() -> TestResult
{
    for &sql in [
        "SELECT id, v FROM t WHERE id BETWEEN 10 AND 60",
        "SELECT id, length(v) FROM t WHERE id BETWEEN 10 AND 60",
    ]
    .iter()
    {
        for &evict in [true, false].iter() {
            {
                let _fs = MemRoot::new();

                fs_corrupt_two_leaf(!evict)?;
                let db = Database::open("/db")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                assert_eq!(
                    &*fs_prepared(db, "SELECT id FROM t WHERE id = 15", &[])?,
                    "15\n"
                );
                let mut st = db.prepare(sql)?;
                let mut hit = false;
                let run = 'try_6: {
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }) == StepResult::Row
                            && (match integer_cell(match st.column(0) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            }) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            }) == 15
                    );
                    assert_eq!(db.session.frame.len() as u64, 1);
                    let Some(first) = db.session.frame[0].leaf else {
                        break 'try_6 Err(Error::NotFound);
                    };
                    assert!(first.proven && first.end == 2 && first.layout.count == 3);
                    let LeafBytes::Pooled(tk) = first.src else {
                        break 'try_6 Err(Error::NotFound);
                    };
                    if evict {
                        invalidate(&mut db.session.pager.pool, tk.tag);
                    }
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }) == StepResult::Row
                            && (match integer_cell(match st.column(0) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            }) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            }) == 20
                    );
                    let Some(second) = db.session.frame[0].leaf else {
                        break 'try_6 Err(Error::NotFound);
                    };
                    assert!(
                        matches!(second.src, LeafBytes::Owned) && !second.proven && second.end == 3
                    );
                    hit = match 'try_7: {
                        let _ = match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    };
                    Ok(())
                };
                let closed = checked_finish(st, db);
                assert!(matches!(closed, Ok(_) | Err(Error::Corrupt)));
                if let Err(e) = run {
                    return Err(e.into());
                }
                assert!(hit);
            }
        }
    }
    Ok(())
}

#[test]
fn specialized_ascii_like_filters_match_sqlite_on_case_nul_mixed_types_limits_and_overflow()
-> TestResult {
    assert!((std::mem::size_of::<LikeArg>() as u64) <= std::mem::size_of::<CmpCol>() as u64);
    // Blood asserts exactly 72, its own layout; Rust packs the node tighter.
    assert!(std::mem::size_of::<ExprNode>() as u64 <= 72);
    assert!((std::mem::size_of::<LocalArith>() as u64) <= 64);
    assert!((std::mem::size_of::<ArithPred>() as u64) <= 64);
    assert!((std::mem::size_of::<LikePred>() as u64) <= 64);
    // Direct SIMD boundary pins for single-pass NUL-aware contains (16/32-byte lanes).
    let (fn_, fm) = like_byte_mask(b'n');
    let (le, lm) = like_byte_mask(b'e');
    assert!(like_contains_ci_nul(
        b"abc\0def",
        b"bc",
        b'b',
        0x20,
        b'c',
        0x20
    ));
    assert!(!like_contains_ci_nul(
        b"abc\0def",
        b"def",
        b'd',
        0x20,
        b'f',
        0x20
    ));
    assert!(like_contains_ci_nul(b"a", b"a", b'a', 0x20, b'a', 0x20));
    assert!(!like_contains_ci_nul(b"", b"a", b'a', 0x20, b'a', 0x20));
    assert!(!like_contains_ci_nul(b"\0a", b"a", b'a', 0x20, b'a', 0x20));
    assert!(like_contains_ci_nul(b"a\0", b"a", b'a', 0x20, b'a', 0x20));
    assert!(like_contains_ci_nul(
        b"0123456789abcdefNeEdLe",
        b"needle",
        fn_,
        fm,
        le,
        lm
    ));
    assert!(!like_contains_ci_nul(
        b"0123456789abcdef\0needle",
        b"needle",
        fn_,
        fm,
        le,
        lm
    ));
    assert!(like_contains_ci_nul(
        b"0123456789abcdef0123456789abcdefneedle",
        b"needle",
        fn_,
        fm,
        le,
        lm
    ));
    assert!(!like_contains_ci_nul(
        b"0123456789abcdef0123456789abcdef\0needle",
        b"needle",
        fn_,
        fm,
        le,
        lm
    ));
    assert!(like_contains_ci_nul(
        b"xxneedle\0xxneedle0123456789012345678901234",
        b"needle",
        fn_,
        fm,
        le,
        lm
    ));
    assert!(!like_contains_ci_nul(
        b"xxnxxxxe\0xxneedle0123456789012345678901234",
        b"needle",
        fn_,
        fm,
        le,
        lm
    ));
    assert!(!like_contains_ci_nul(
        b"needl\0e",
        b"needle",
        fn_,
        fm,
        le,
        lm
    ));
    assert!(!like_contains_ci_nul(
        b"need\0e", b"needle", fn_, fm, le, lm
    ));
    assert!(like_contains_ci_nul(
        b"0123456789abcdefNxxxxE0123456789needle",
        b"needle",
        fn_,
        fm,
        le,
        lm
    ));
    assert!(!like_contains_ci_nul(
        b"0123456789abcdefN\0xxxE0123456789needle",
        b"needle",
        fn_,
        fm,
        le,
        lm
    ));
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, c); CREATE TABLE rf(id INTEGER PRIMARY KEY, r REAL);",
        )?;
        let _ = write_test_script(
            "INSERT INTO t VALUES (1, 10, 'hello NEEDLE world'), (2, 20, 'no match here'), (3, 30, 'a'), (4, 40, ''), (5, 50, NULL), (6, 60, 'abc' || char(0) || 'def'), (7, 70, char(0) || 'needle'), (8, 80, 'prefix_needle' || char(0) || 'tail'), (9, 90, 12345), (10, 100, 1.5), (11, 110, X'616263'), (12, 120, X'610062'), (13, 130, 'café'), (14, 140, 'CAFÉ'), (15, 150, 'a_b%c'); INSERT INTO rf VALUES (1, 12), (2, 1.5), (3, NULL), (4, '12');",
        )?;
        // Routing checks: pure ASCII unescaped literal LIKE enters fast_agg; unsupported shapes decline.
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE '%needle%'")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT sum(a) FROM t WHERE c LIKE '%needle%'")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c NOT LIKE '%needle%'")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE '%%'")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE ''")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE 'hello%'")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE '%world'")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE 'a'")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE '%a_b%'")?,
            "ineligible"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE '%a%b%'")?,
            "ineligible"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE 'a!_%' ESCAPE '!'")?,
            "ineligible"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM t WHERE c LIKE '%é%'")?,
            "ineligible"
        );
        // Value parity: hits, misses, case, empty needle, boundary, NUL, NULL, numeric, REAL, BLOB, UTF-8.
        assert_eq!(
            &*write_test_script("SELECT count(*), sum(a) FROM t WHERE c LIKE '%needle%'")?,
            "2\t90\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%zzzzz%'")?,
            "0\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c NOT LIKE '%needle%'")?,
            "12\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%%'")?,
            "14\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c NOT LIKE '%%'")?,
            "0\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE ''")?,
            "2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%a%' AND id IN (3, 4)")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%def%' AND id = 6")?,
            "0\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%bc%' AND id = 6")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%tail%' AND id = 8")?,
            "0\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%needle' AND id = 8")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%234%'")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%5%'")?,
            "2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%b%' AND id = 11")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%b%' AND id = 12")?,
            "0\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%a' AND id = 12")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%af%'")?,
            "2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%é%'")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE 'a!_b!%%' ESCAPE '!'")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%_%' AND id = 15")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t WHERE c LIKE '%a%c%'")?,
            "4\n"
        );
        // REAL column reads stored integer 12 as 12.0.
        assert_eq!(
            &*fs_route("SELECT count(*) FROM rf WHERE r LIKE '12.0'")?,
            "done"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM rf WHERE r LIKE '12.0'")?,
            "2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM rf WHERE r LIKE '%5%'")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM rf WHERE r LIKE '%%'")?,
            "3\n"
        );
        // Pattern with embedded NUL and non-aggregate eval_like_fast.
        assert_eq!(
            &*write_test_script(
                "SELECT 'abc' LIKE ('a' || char(0) || 'z'), 'a' LIKE ('a' || char(0) || 'z')"
            )?,
            "0\t1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM t WHERE c LIKE '%needle%' ORDER BY id")?,
            "1\n8\n"
        );
        // Pattern length limit (50,000 ok; 50,001 raises ResourceLimit) and prepared reset with bound params.
        let p50k = vec![b'a'; 50_000];
        let p50k1 = vec![b'a'; 50_001];
        let pnul = own_bytes(b"a\0z");
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let mut st = db.prepare("SELECT count(*) FROM t WHERE c LIKE ?1")?;
            let run = 'try_8: {
                match st.bind(1, &OwnedVal::Text("%needle%".as_bytes().to_vec())) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        }) == 2
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                match st.bind(1, &OwnedVal::Text("%zzzzz%".as_bytes().to_vec())) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        }) == 0
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                match st.bind(1, &OwnedVal::Text("%a_b%".as_bytes().to_vec())) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        }) == 1
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                match st.bind(1, &OwnedVal::Null) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        }) == 0
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                match st.bind(1, &OwnedVal::Text(pnul)) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        }) == 2
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                match st.bind(1, &OwnedVal::Text(p50k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        }) == 0
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                match st.bind(1, &OwnedVal::Text(p50k1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                let too_big = match 'try_9: {
                    let _ = match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::ResourceLimit),
                };
                assert!(too_big);
                Ok(())
            };
            let closed = checked_finish(st, db);
            assert!(matches!(closed, Ok(_) | Err(Error::ResourceLimit)));
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        // Overflow row bails cleanly to generic and still matches SQLite via eval_like_fast.
        let _ = write_test_script(
            "CREATE TABLE ov(id INTEGER PRIMARY KEY, c TEXT); INSERT INTO ov VALUES (1, hex(zeroblob(3000)) || 'NeEdLe'), (2, hex(zeroblob(3000)) || char(0) || 'needle');",
        )?;
        assert_eq!(
            &*fs_route("SELECT count(*) FROM ov WHERE c LIKE '%needle%'")?,
            "bail"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM ov WHERE c LIKE '%needle%'")?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn specialized_arithmetic_scans_and_eval_leaves_match_sqlite_on_overflow_null_text_real_and_overflow_rows()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script("CREATE TABLE a(id INTEGER PRIMARY KEY, x, y, r REAL, k INT);")?;
        let _ = write_test_script(
            "INSERT INTO a VALUES (1, 10, 3, 2, 1), (2, -4, 7, 1.5, 1), (3, NULL, 5, 3, 2), (4, 2, NULL, NULL, 2), (5, '12', 3, 4, 1), (6, 1.5, 2, 5, 2);",
        )?;
        assert_eq!(
            &*fs_route("SELECT sum(x + y) FROM a WHERE id <= 4")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT sum(x - y), sum(x * 2 + 1), sum(10 - x * 2) FROM a WHERE id <= 4")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM a WHERE x + y > 5 AND id <= 4")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM a WHERE 5 < x + y AND id <= 4")?,
            "done"
        );
        assert_eq!(
            &*write_test_script("SELECT sum(x + y), sum(x - y), sum(x * y) FROM a WHERE id <= 4")?,
            "16\t-4\t2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT sum(x * 2 + 1), sum(10 - x * 2) FROM a WHERE id <= 2")?,
            "14\t8\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(x + y) FROM a WHERE id <= 4")?,
            "2\n"
        );
        assert_eq!(&*write_test_script("SELECT sum(x + y) FROM a")?, "34.5\n");
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM a WHERE x + y > 10")?,
            "2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM a WHERE 10 < x + y")?,
            "2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM a WHERE x * 2 + 1 = 21")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT k, sum(x + y) FROM a WHERE id <= 2 GROUP BY k")?,
            "1\t16\n"
        );
        assert_eq!(
            &*write_test_script("SELECT typeof(r + 1), r + 1 FROM a WHERE id = 1")?,
            "real\t3.0\n"
        );
        // Overflow promotions: i64::MAX + 1, i64::MIN - 1, i64::MIN * -1 -> REAL.
        let _ = write_test_script(
            "CREATE TABLE ovn(id INTEGER PRIMARY KEY, x, y); INSERT INTO ovn VALUES (1, 9223372036854775807, 1), (2, -9223372036854775808, -1), (3, -9223372036854775808, 1);",
        )?;
        assert_eq!(
            &*fs_route("SELECT sum(x + y) FROM ovn WHERE id = 1")?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT count(*) FROM ovn WHERE x + y > 9223372036854775807")?,
            "done"
        );
        assert_eq!(
            &*write_test_script("SELECT typeof(x + y) FROM ovn WHERE id = 1")?,
            "real\n"
        );
        assert_eq!(
            &*write_test_script("SELECT typeof(x - y) FROM ovn WHERE id = 3")?,
            "real\n"
        );
        assert_eq!(
            &*write_test_script("SELECT typeof(x * y) FROM ovn WHERE id = 2")?,
            "real\n"
        );
        assert_eq!(
            &*write_test_script("SELECT typeof(sum(x + y)), sum(x + y) > 0 FROM ovn WHERE id = 1")?,
            "real\t1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT typeof(sum(x - y)), sum(x - y) < 0 FROM ovn WHERE id = 3")?,
            "real\t1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT typeof(sum(x * y)), sum(x * y) > 0 FROM ovn WHERE id = 2")?,
            "real\t1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM ovn WHERE x + y > 9223372036854775807")?,
            "1\n"
        );
        // Overflow in SUM accumulation when each row's x + y fits i64 still reports IntegerOverflow.
        assert_eq!(
            &*write_test_script("SELECT sum(x + 0) FROM ovn WHERE id = 1")?,
            "9223372036854775807\n"
        );
        let _ = write_test_script(
            "CREATE TABLE ovs(id INTEGER PRIMARY KEY, x INT); INSERT INTO ovs VALUES (1, 9223372036854775807), (2, 1);",
        )?;
        let int_ov = match 'try_10: {
            let _ = match write_test_script("SELECT sum(x + 0) FROM ovs") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        assert!(int_ov);
        // Non-aggregate arithmetic over TEXT, NULL, REAL, and overflow rows.
        let _ = write_test_script(
            "CREATE TABLE ovr(id INTEGER PRIMARY KEY, x INT, y INT, pad TEXT); INSERT INTO ovr VALUES (1, 4, 5, hex(zeroblob(3000)));",
        )?;
        assert_eq!(&*fs_route("SELECT sum(x + y) FROM ovr")?, "bail");
        assert_eq!(
            &*write_test_script("SELECT sum(x + y), sum(x * 2 + 1) FROM ovr")?,
            "9\t9\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT '12' + 3, 1.5 + 2, NULL + 5, 5 - NULL, 9223372036854775807 + 1 > 9223372036854775807"
            )?,
            "15\t3.5\t\t\t1\n"
        );
        Ok(())
    }
}

/// Run `sql` on `db` with `bsqlite_fast_paths` set to `fast` and return TSV.
pub fn fs_query_mode(db: &mut Database, fast: bool, sql: &str) -> Result<Str, Error> {
    db.session.pager.fast_paths = fast;
    fs_prepared(db, sql, &[])
}

/// Assert `sql` produces `want` under both `fast_paths = 1` and `fast_paths = 0`.
pub fn fs_assert_unary(db: &mut Database, sql: &str, want: &str) -> Result<(), Error> {
    let fast = fs_query_mode(db, true, sql)?;
    let slow = fs_query_mode(db, false, sql)?;
    assert!(fast == slow && fast == *want);
    Ok(())
}

#[test]
fn text_len_fast_matches_text_len_nul_slow_across_all_lengths_0_97_and_special_bytes() -> TestResult
{
    let mut buf: Vec<u8> = Vec::new();
    for n in 0u64..=97 {
        buf.clear();
        for i in 0u64..n {
            buf.push((1 + (i % 126)) as u8);
        }
        assert_eq!(text_len_fast(&buf), n as i64);
        assert_eq!(text_len_fast(&buf), text_len_nul_slow(&buf));
        if n > 0 {
            for &pos in [0u64, n / 2, n - 1].iter() {
                for &special in [
                    0x00u8, 0x01u8, 0x7fu8, 0x80u8, 0xc2u8, 0xe0u8, 0xf0u8, 0xffu8,
                ]
                .iter()
                {
                    let saved = buf[pos as usize];
                    buf[pos as usize] = special;
                    assert_eq!(text_len_fast(&buf), text_len_nul_slow(&buf));
                    buf[pos as usize] = saved;
                }
            }
        }
    }
    // Exhaustive single-position placement at SIMD/SWAR boundary length 65 and malformed lead + NUL.
    let mut b65 = vec![b'a'; 65];
    for pos in 0u64..65 {
        b65[pos as usize] = 0x00;
        assert_eq!(text_len_fast(&b65), pos as i64);
        b65[pos as usize] = 0x80;
        assert_eq!(text_len_fast(&b65), 65);
        b65[pos as usize] = 0x01;
        assert_eq!(text_len_fast(&b65), 65);
        b65[pos as usize] = 0x7f;
        assert_eq!(text_len_fast(&b65), 65);
        b65[pos as usize] = b'a';
    }
    let bad_seq: [u8; 4] = [0x61, 0xc0, 0x00, 0x62];
    assert_eq!(text_len_fast(&bad_seq), text_len_nul_slow(&bad_seq));
    Ok(())
}

#[test]
fn fast_agg_unary_length_octet_length_and_abs_route_cleanly_and_match_generic_on_edge_cases()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE e(id INTEGER PRIMARY KEY, k INT, pad TEXT, grp INT); CREATE TABLE t(id INTEGER PRIMARY KEY, k INT, pad TEXT, grp INT); INSERT INTO t VALUES (1, -10, 'alpha', 1), (2, 20, 'abCde', 2), (3, -5, 'zzabc', 1), (4, NULL, NULL, NULL), (5, 0, '', NULL), (6, 7, char(1, 127), 2);",
        )?;
        // Routing checks: ungrouped, grouped, filtered LIKE, combined arith, >8 terms.
        for &sql in ["SELECT count(*), sum(k), sum(length(pad)) FROM t", "SELECT sum(octet_length(pad)), sum(abs(k)) FROM t", "SELECT count(length(pad)), sum(length(pad)), total(length(pad)), avg(length(pad)), min(length(pad)), max(length(pad)) FROM t", "SELECT grp, count(*), sum(length(pad)), sum(octet_length(pad)), sum(abs(k)) FROM t GROUP BY grp", "SELECT count(*), sum(length(pad)) FROM t WHERE pad LIKE '%abc%'", "SELECT count(*), sum(k), sum(length(pad)), sum(k * 2) FROM t", "SELECT count(*), count(length(pad)), sum(length(pad)), total(length(pad)), min(length(pad)), max(length(pad)), sum(octet_length(pad)), sum(abs(k)), max(abs(k)) FROM t", "SELECT count(length(pad)), sum(length(pad)), total(length(pad)), avg(length(pad)), min(length(pad)), max(length(pad)) FROM e"].iter() {
assert_eq!(&*fs_route(sql)?, "done");
}
        // Ineligible shapes stay declined.
        for &sql in [
            "SELECT count(DISTINCT length(pad)) FROM t",
            "SELECT sum(length(pad)) FILTER (WHERE k > 0) FROM t",
            "SELECT sum(length(pad)) FROM t HAVING sum(length(pad)) > 0",
        ]
        .iter()
        {
            assert_eq!(&*fs_route(sql)?, "ineligible");
        }
        // Non-NULL ALTER TABLE DEFAULT declines; NULL default stays in fast_agg.
        let _ = write_test_script(
            "CREATE TABLE alt(id INTEGER PRIMARY KEY, x INT); INSERT INTO alt VALUES (1, 10), (2, -3); ALTER TABLE alt ADD COLUMN opt_s TEXT; ALTER TABLE alt ADD COLUMN def_s TEXT DEFAULT 'abc'; INSERT INTO alt VALUES (3, 4, 'hi', 'z');",
        )?;
        assert_eq!(
            &*fs_route(
                "SELECT count(length(opt_s)), sum(length(opt_s)), sum(octet_length(opt_s)) FROM alt"
            )?,
            "done"
        );
        assert_eq!(
            &*fs_route("SELECT sum(length(def_s)) FROM alt")?,
            "ineligible"
        );
        // WITHOUT ROWID declines.
        let _ = write_test_script(
            "CREATE TABLE wr(k TEXT PRIMARY KEY, pad TEXT) WITHOUT ROWID; INSERT INTO wr VALUES ('a', 'hello'), ('b', 'xy');",
        )?;
        assert_eq!(&*fs_route("SELECT sum(length(pad)) FROM wr")?, "ineligible");
        assert_eq!(
            &*fs_route("SELECT pad, sum(length(pad)) FROM t GROUP BY pad")?,
            "bail"
        );
        // ASCII lengths 0..=65 covering SWAR/SIMD boundaries (7,8,9,15,16,17,31,32,33,63,64,65).
        let _ = write_test_script("CREATE TABLE lens(id INTEGER PRIMARY KEY, s TEXT);")?;
        {
            let w = Database::open_writer("/db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("BEGIN")?;
            let mut ins = w.prepare("INSERT INTO lens VALUES(?1, ?2)")?;
            let run = 'try_11: {
                for n in 0u64..=65 {
                    let mut s = Vec::with_capacity(n as usize);
                    for i in 0u64..n {
                        s.push(if i % 2 == 0 { 1 } else { 127 });
                    }
                    match ins.bind(1, &OwnedVal::Int(n as i64)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Text(s)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    assert!(
                        (match ins.step(w) {
                            Ok(v) => v,
                            Err(e) => break 'try_11 Err(e),
                        }) == StepResult::Done
                    );
                    match ins.reset(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(ins, w)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            let _ = w.exec("COMMIT")?;
        }
        // Embedded NUL, multi-byte UTF-8, invalid UTF-8, BLOB with NULs, mixed classes.
        let _ = write_test_script(
            "CREATE TABLE mix(id INTEGER PRIMARY KEY, v); INSERT INTO mix VALUES (1, char(97, 0, 98)), (2, char(233)), (3, char(8364)), (4, char(128512)), (5, CAST(X'80' AS TEXT)), (6, CAST(X'ff' AS TEXT)), (7, X'0000'), (8, X'6100ff'), (9, 1234), (10, 1.5), (11, NULL), (12, CAST(X'61c00062' AS TEXT));",
        )?;
        // REAL affinity column with stored integer, float, negative int, text, NULL.
        let _ = write_test_script(
            "CREATE TABLE rf(id INTEGER PRIMARY KEY, r REAL); INSERT INTO rf VALUES (1, 1), (2, -5), (3, -0.0), (4, 'hello'), (5, NULL);",
        )?;
        // ABS edge values (non-overflow) + numeric text coercion + -0.0.
        let _ = write_test_script(
            "CREATE TABLE ab(id INTEGER PRIMARY KEY, v); INSERT INTO ab VALUES (-5, -1), (0, 0), (3, NULL), (4, '-5'), (5, 'abc'), (6, -0.0);",
        )?;
        let _ = write_test_script(
            "CREATE TABLE abmax(id INTEGER PRIMARY KEY, v INT); INSERT INTO abmax VALUES (1, 9223372036854775807), (2, 9223372036854775807);",
        )?;
        let _ = write_test_script(
            "CREATE TABLE abmin(id INTEGER PRIMARY KEY, v INT); INSERT INTO abmin VALUES (0, 5), (1, -9223372036854775808);",
        )?;
        let _ = write_test_script(
            "CREATE TABLE abmin_id(id INTEGER PRIMARY KEY, v INT); INSERT INTO abmin_id VALUES (-9223372036854775808, 1);",
        )?;
        // Negative group key fixture for grouped unary parity.
        let _ = write_test_script(
            "CREATE TABLE tg(id INTEGER PRIMARY KEY, k INT, pad TEXT, grp INT); INSERT INTO tg VALUES (1, -3, 'xyz', -5), (2, 4, 'a', -5), (3, -9, 'ok', 1), (4, NULL, NULL, NULL);",
        )?;
        // Bounded rowid unary queries decline to canonical scans (.Ineligible).
        let direct_checks: [(Str, Str); 11] = [
            (
                Str::lit("SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id = 1"),
                Str::lit("1\t3\n"),
            ),
            (
                Str::lit(
                    "SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id >= 2 AND id <= 4",
                ),
                Str::lit("3\t9\n"),
            ),
            (
                Str::lit(
                    "SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id >= 5 AND id <= 6",
                ),
                Str::lit("2\t2\n"),
            ),
            (
                Str::lit(
                    "SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id >= 7 AND id <= 8",
                ),
                Str::lit("5\t5\n"),
            ),
            (
                Str::lit(
                    "SELECT count(length(v)), sum(length(v)), sum(octet_length(v)) FROM mix WHERE id <= 11",
                ),
                Str::lit("10\t18\t26\n"),
            ),
            (
                Str::lit("SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id = 12"),
                Str::lit("3\t4\n"),
            ),
            (
                Str::lit("SELECT sum(length(r)), sum(octet_length(r)) FROM rf WHERE id = 1"),
                Str::lit("3\t3\n"),
            ),
            (
                Str::lit("SELECT sum(length(r)), sum(octet_length(r)) FROM rf WHERE id = 4"),
                Str::lit("5\t5\n"),
            ),
            (
                Str::lit("SELECT sum(abs(r)), min(abs(r)) FROM rf WHERE id = 2"),
                Str::lit("5.0\t5.0\n"),
            ),
            (
                Str::lit("SELECT sum(abs(v)) FROM ab WHERE id = 4"),
                Str::lit("5.0\n"),
            ),
            (
                Str::lit("SELECT sum(abs(v)) FROM ab WHERE id = 5"),
                Str::lit("0.0\n"),
            ),
        ];
        for (sql, _) in direct_checks.iter() {
            assert_eq!(&*fs_route(sql)?, "ineligible");
        }
        // Unbounded unary queries (including non-range rowid != and grouped scans) stay .Done.
        let unbounded_checks: [Str; 5] = [
            Str::lit(
                "SELECT grp, count(*), sum(length(pad)), sum(octet_length(pad)), sum(abs(k)) FROM tg GROUP BY grp ORDER BY grp",
            ),
            Str::lit("SELECT count(length(v)), sum(length(v)), sum(octet_length(v)) FROM mix"),
            Str::lit("SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id <> 12"),
            Str::lit(
                "SELECT count(length(r)), sum(length(r)), sum(octet_length(r)), sum(abs(r)) FROM rf",
            ),
            Str::lit(
                "SELECT sum(abs(v)), sum(abs(id)), sum(length(id)), sum(octet_length(id)) FROM ab",
            ),
        ];
        for sql in unbounded_checks.iter() {
            assert_eq!(&*fs_route(sql)?, "done");
        }
        // Overflow rows bail cleanly to generic.
        let _ = write_test_script(
            "CREATE TABLE ov(id INTEGER PRIMARY KEY, b BLOB, s TEXT); INSERT INTO ov VALUES (1, zeroblob(8192), replace(hex(zeroblob(4096)), '0', 'a'));",
        )?;
        assert_eq!(
            &*fs_route("SELECT sum(length(b)), sum(length(s)), sum(octet_length(s)) FROM ov")?,
            "bail"
        );
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fs_assert_unary(
                db,
                "SELECT count(*), count(length(pad)), sum(length(pad)), total(length(pad)), avg(length(pad)), min(length(pad)), max(length(pad)) FROM e",
                "0\t0\t\t0.0\t\t\t\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT count(*), sum(k), sum(length(pad)) FROM t",
                "6\t12\t17\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT sum(octet_length(pad)), sum(abs(k)) FROM t",
                "17\t42\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT count(length(pad)), sum(length(pad)), total(length(pad)), avg(length(pad)), min(length(pad)), max(length(pad)) FROM t",
                "5\t17\t17.0\t3.4\t0\t5\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT grp, count(*), sum(length(pad)), sum(octet_length(pad)), sum(abs(k)) FROM t GROUP BY grp ORDER BY grp",
                "\t2\t0\t0\t0\n1\t2\t10\t10\t15\n2\t2\t7\t7\t27\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT count(*), sum(length(pad)) FROM t WHERE pad LIKE '%abc%'",
                "2\t10\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT count(*), sum(k), sum(length(pad)), sum(k * 2) FROM t",
                "6\t12\t17\t24\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT count(*), count(length(pad)), sum(length(pad)), total(length(pad)), min(length(pad)), max(length(pad)), sum(octet_length(pad)), sum(abs(k)), max(abs(k)) FROM t",
                "6\t5\t17\t17.0\t0\t5\t17\t42\t20\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT count(length(opt_s)), sum(length(opt_s)), sum(octet_length(opt_s)) FROM alt",
                "1\t2\t2\n",
            )?;
            fs_assert_unary(db, "SELECT sum(length(def_s)) FROM alt", "7\n")?;
            fs_assert_unary(db, "SELECT sum(length(pad)) FROM wr", "7\n")?;
            // Sum of 0..=65 = 65 * 66 / 2 = 2145.
            fs_assert_unary(
                db,
                "SELECT count(length(s)), sum(length(s)), sum(octet_length(s)), min(length(s)), max(length(s)) FROM lens",
                "66\t2145\t2145\t0\t65\n",
            )?;
            // Embedded NUL & UTF-8 & invalid UTF-8 & BLOB & INT & REAL & NULL.
            fs_assert_unary(
                db,
                "SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id = 1",
                "1\t3\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id IN (2, 3, 4)",
                "3\t9\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id IN (5, 6)",
                "2\t2\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id IN (7, 8)",
                "5\t5\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT count(length(v)), sum(length(v)), sum(octet_length(v)) FROM mix WHERE id <= 11",
                "10\t18\t26\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT sum(length(v)), sum(octet_length(v)) FROM mix WHERE id = 12",
                "3\t4\n",
            )?;
            // REAL affinity: 1 -> "1.0" (3), -5 -> "-5.0" (4), -0.0 -> "-0.0" or "0.0" (match slow), 'hello' -> 5 (integer!).
            fs_assert_unary(
                db,
                "SELECT sum(length(r)), sum(octet_length(r)) FROM rf WHERE id = 1",
                "3\t3\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT typeof(sum(length(r))), sum(length(r)) FROM rf WHERE id = 4",
                "integer\t5\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT typeof(sum(abs(r))), sum(abs(r)), typeof(min(abs(r))) FROM rf WHERE id = 2",
                "real\t5.0\treal\n",
            )?;
            let rf_slow = fs_query_mode(
                db,
                false,
                "SELECT count(length(r)), sum(length(r)), sum(octet_length(r)), sum(abs(r)) FROM rf",
            )?;
            assert_eq!(
                &*fs_query_mode(
                    db,
                    true,
                    "SELECT count(length(r)), sum(length(r)), sum(octet_length(r)), sum(abs(r)) FROM rf"
                )?,
                &*rf_slow
            );
            // ABS values & rowid.
            fs_assert_unary(
                db,
                "SELECT sum(abs(v)), sum(abs(id)), sum(length(id)), sum(octet_length(id)) FROM ab",
                "6.0\t23\t7\t7\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT typeof(sum(abs(v))), sum(abs(v)) FROM ab WHERE id = 4",
                "real\t5.0\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT typeof(sum(abs(v))), sum(abs(v)) FROM ab WHERE id = 5",
                "real\t0.0\n",
            )?;
            for (sql, want) in direct_checks.iter() {
                fs_assert_unary(db, sql, want)?;
            }
            fs_assert_unary(
                db,
                "SELECT grp, count(*), sum(length(pad)), sum(octet_length(pad)), sum(abs(k)) FROM tg GROUP BY grp ORDER BY grp",
                "\t1\t\t\t\n-5\t2\t4\t4\t7\n1\t1\t2\t2\t9\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT count(length(v)), sum(length(v)), sum(octet_length(v)) FROM mix",
                "11\t21\t30\n",
            )?;
            fs_assert_unary(
                db,
                "SELECT sum(abs(v)) FROM abmax WHERE id = 1",
                "9223372036854775807\n",
            )?;
            let tot_slow =
                fs_query_mode(db, false, "SELECT total(abs(v)), avg(abs(v)) FROM abmax")?;
            assert_eq!(
                &*fs_query_mode(db, true, "SELECT total(abs(v)), avg(abs(v)) FROM abmax")?,
                &*tot_slow
            );
            fs_assert_unary(
                db,
                "SELECT sum(length(b)), sum(length(s)), sum(octet_length(s)) FROM ov",
                "8192\t8192\t8192\n",
            )?;
            // Overflow errors on abs(i64::MIN), abs(rowid = i64::MIN), and sum(abs(i64::MAX) * 2).
            for &sql in [
                "SELECT sum(abs(v)) FROM abmin",
                "SELECT sum(abs(id)) FROM abmin_id",
                "SELECT sum(abs(v)) FROM abmax",
            ]
            .iter()
            {
                for &fast in [true, false].iter() {
                    let ov = match 'try_12: {
                        let _ = match fs_query_mode(db, fast, sql) {
                            Ok(v) => v,
                            Err(e) => break 'try_12 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::IntegerOverflow),
                    };
                    assert!(ov);
                }
            }
            Ok(())
        }
    }
}

#[test]
fn fast_agg_unary_treats_stored_ieee_nan_as_null() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs_nan_fixture()?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let sql = "SELECT count(length(x)), sum(length(x)), count(octet_length(x)), sum(octet_length(x)), count(abs(x)), sum(abs(x)) FROM r";
        assert_eq!(&*fs_route(sql)?, "done");
        fs_assert_unary(db, sql, "1\t4\t1\t4\t1\t2.25\n")?;
        Ok(())
    }
}

#[test]
fn fast_agg_declines_sampled_grouped_unary_min_max_and_matches_retention_limits() -> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=65536")?;
            let _ = w.exec("CREATE TABLE t(g INT, k INT, b BLOB)")?;
            let _ = w.exec("CREATE TABLE abov(id INTEGER PRIMARY KEY, g INT, v INT, b BLOB)")?;
            let _ = w.exec("BEGIN")?;
            let mut ins = w.prepare("INSERT INTO t VALUES(?1, ?2, ?3)")?;
            let run = 'try_13: {
                for g in 0i64..2048 {
                    let big = vec![0; 65_200];
                    match ins.bind(1, &OwnedVal::Int(g)) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Int(0)) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                    match ins.bind(3, &OwnedVal::Blob(big)) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                    assert!(
                        (match ins.step(w) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == StepResult::Done
                    );
                    match ins.reset(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                    match ins.bind(1, &OwnedVal::Int(g)) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Int(-1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                    match ins.bind(3, &OwnedVal::Blob(Vec::new())) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                    assert!(
                        (match ins.step(w) {
                            Ok(v) => v,
                            Err(e) => break 'try_13 Err(e),
                        }) == StepResult::Done
                    );
                    match ins.reset(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_13 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(ins, w)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            let _ = w.exec("INSERT INTO abov VALUES(1, 0, -9223372036854775808, X''), (2, 1, 1, zeroblob(65520))")?;
            let _ = w.exec("COMMIT")?;
        }
        // Every row in `t` fits locally on a 65536-byte page (max local payload 65501).
        // Sampled grouped unary MIN/MAX is declined so generic winner replacement runs directly;
        // grouped unary SUM stays eligible and bails to generic on ResourceLimit exhaustion.
        let q_min = "SELECT g, MIN(length(b)) FROM t GROUP BY g ORDER BY g";
        let q_max = "SELECT g, MAX(abs(k)) FROM t GROUP BY g ORDER BY g";
        let q_sum = "SELECT g, SUM(length(b)) FROM t GROUP BY g ORDER BY g";
        let q_ov = "SELECT g, MAX(abs(v)) FROM abov GROUP BY g";
        let q_ov_sum = "SELECT g, SUM(abs(v)) FROM abov GROUP BY g";
        assert_eq!(
            &*fs_route("SELECT g, MIN(length(b)) FROM t GROUP BY g")?,
            "ineligible"
        );
        assert_eq!(
            &*fs_route("SELECT g, MAX(abs(k)) FROM t GROUP BY g")?,
            "ineligible"
        );
        assert_eq!(&*fs_route(q_min)?, "ineligible");
        assert_eq!(&*fs_route(q_max)?, "ineligible");
        assert_eq!(
            &*fs_route("SELECT g, SUM(length(b)) FROM t GROUP BY g")?,
            "bail"
        );
        assert_eq!(&*fs_route(q_sum)?, "bail");
        assert_eq!(&*fs_route(q_ov)?, "ineligible");
        // Non-ResourceLimit errors on eligible queries still propagate directly before later overflow rows.
        assert!(matches!(fs_route(q_ov_sum), Err(Error::IntegerOverflow)));
        let mut want_min = Bytes::new();
        let mut want_max = Bytes::new();
        for g in 0i64..2048 {
            push_i64_text(&mut want_min, g);
            want_min.extend_from_slice(b"\t0\n");
            push_i64_text(&mut want_max, g);
            want_max.extend_from_slice(b"\t1\n");
        }
        let exp_min = bytes_to_str(&want_min).unwrap_or_else(|_| Str::lit("<bad>"));
        let exp_max = bytes_to_str(&want_max).unwrap_or_else(|_| Str::lit("<bad>"));
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let fast_min = fs_query_mode(db, true, q_min)?;
            let slow_min = fs_query_mode(db, false, q_min)?;
            assert!(fast_min == slow_min && fast_min == exp_min);
            let fast_max = fs_query_mode(db, true, q_max)?;
            let slow_max = fs_query_mode(db, false, q_max)?;
            assert!(fast_max == slow_max && fast_max == exp_max);
            // SUM never replaces the initial sample, so both paths hit ResourceLimit.
            for &fast in [true, false].iter() {
                assert!(matches!(
                    fs_query_mode(db, fast, q_sum),
                    Err(Error::ResourceLimit)
                ));
                assert!(matches!(
                    fs_query_mode(db, fast, q_ov),
                    Err(Error::IntegerOverflow)
                ));
                assert!(matches!(
                    fs_query_mode(db, fast, q_ov_sum),
                    Err(Error::IntegerOverflow)
                ));
            }
        }
    }
    // Inverse fixture: small first sample, large winning second sample (2048 * >65648 > 134,217,728),
    // followed by a group whose abs(k) overflows. Must fail ResourceLimit, not succeed or IntegerOverflow.
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=65536")?;
            let _ = w.exec("CREATE TABLE tinv(g INT, k INT, b BLOB, kn INT)")?;
            let _ = w.exec("BEGIN")?;
            let mut ins = w.prepare("INSERT INTO tinv VALUES(?1, ?2, ?3, NULL)")?;
            let run = 'try_14: {
                for g in 0i64..2048 {
                    match ins.bind(1, &OwnedVal::Int(g)) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Int(0)) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    match ins.bind(3, &OwnedVal::Blob(Vec::new())) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    assert!(
                        (match ins.step(w) {
                            Ok(v) => v,
                            Err(e) => break 'try_14 Err(e),
                        }) == StepResult::Done
                    );
                    match ins.reset(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    let big = vec![0; 65_200];
                    match ins.bind(1, &OwnedVal::Int(g)) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Int(-1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    match ins.bind(3, &OwnedVal::Blob(big)) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    assert!(
                        (match ins.step(w) {
                            Ok(v) => v,
                            Err(e) => break 'try_14 Err(e),
                        }) == StepResult::Done
                    );
                    match ins.reset(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(ins, w)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            let _ = w.exec("INSERT INTO tinv VALUES(2048, -9223372036854775808, X'', NULL)")?;
            let _ = w.exec("COMMIT")?;
        }
        let q_inv = "SELECT g, MAX(abs(k)) FROM tinv GROUP BY g";
        let q_inv_ord = "SELECT g, MAX(abs(k)) FROM tinv GROUP BY g ORDER BY g";
        let q_min = "SELECT g, MIN(k) FROM tinv GROUP BY g";
        let q_min_ord = "SELECT g, MIN(k) FROM tinv GROUP BY g ORDER BY g";
        assert_eq!(&*fs_route(q_inv)?, "ineligible");
        assert_eq!(&*fs_route(q_inv_ord)?, "ineligible");
        assert_eq!(&*fs_route(q_min)?, "bail");
        assert_eq!(&*fs_route(q_min_ord)?, "bail");
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for &fast in [true, false].iter() {
                assert!(matches!(
                    fs_query_mode(db, fast, q_inv),
                    Err(Error::ResourceLimit)
                ));
                assert!(matches!(
                    fs_query_mode(db, fast, q_inv_ord),
                    Err(Error::ResourceLimit)
                ));
                assert!(matches!(
                    fs_query_mode(db, fast, q_min),
                    Err(Error::ResourceLimit)
                ));
                assert!(matches!(
                    fs_query_mode(db, fast, q_min_ord),
                    Err(Error::ResourceLimit)
                ));
            }
        }
        // NULL MIN/MAX rows also replace the retained sample while best_tag == BEST_NONE (aggregate.blood:406).
        for &q_null in [
            "SELECT g, MIN(kn) FROM tinv GROUP BY g",
            "SELECT g, MAX(kn) FROM tinv GROUP BY g",
            "SELECT g, MIN(kn + 0) FROM tinv GROUP BY g",
        ]
        .iter()
        {
            assert_eq!(&*fs_route(q_null)?, "bail");
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for &fast in [true, false].iter() {
                assert!(matches!(
                    fs_query_mode(db, fast, q_null),
                    Err(Error::ResourceLimit)
                ));
            }
        }
    }
    // Mixed unary + bare MIN/MAX (sampled -> ineligible) vs unsampled grouped unary MIN/MAX (done).
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE mixm(g INT, k INT, b BLOB); INSERT INTO mixm VALUES (1, 5, X'01'), (1, -2, X'010203'), (2, -9, X''), (2, 4, X'0102'), (NULL, 3, X'aa'), (NULL, -7, X'bbbb');",
        )?;
        let q_mixed = "SELECT g, SUM(length(b)), MIN(k) FROM mixm GROUP BY g";
        let q_mixed_ord = "SELECT g, SUM(length(b)), MIN(k) FROM mixm GROUP BY g ORDER BY g";
        let q_mixed_max = "SELECT g, SUM(length(b)), MAX(k) FROM mixm GROUP BY g";
        // Without an explicit ORDER BY, bind_query appends GROUP BY `g` to ORDER BY
        // (setting q.needs_sample = true), so omitted-SELECT GROUP BY `g` is also declined.
        let q_impl_ord = "SELECT MAX(abs(k)) FROM mixm GROUP BY g";
        let q_unsampled_agg = "SELECT MAX(abs(k)) FROM mixm GROUP BY g ORDER BY MAX(abs(k))";
        let q_unsampled_ord1 = "SELECT MAX(abs(k)) FROM mixm GROUP BY g ORDER BY 1";
        let q_unsampled_rowid = "SELECT MAX(abs(k)) FROM mixm GROUP BY rowid";
        assert_eq!(&*fs_route(q_mixed)?, "ineligible");
        assert_eq!(&*fs_route(q_mixed_ord)?, "ineligible");
        assert_eq!(&*fs_route(q_mixed_max)?, "ineligible");
        assert_eq!(&*fs_route(q_impl_ord)?, "ineligible");
        assert_eq!(&*fs_route(q_unsampled_agg)?, "done");
        assert_eq!(&*fs_route(q_unsampled_ord1)?, "done");
        assert_eq!(&*fs_route(q_unsampled_rowid)?, "done");
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            fs_assert_unary(db, q_mixed_ord, "\t3\t-7\n1\t4\t-2\n2\t2\t-9\n")?;
            assert_eq!(
                &*fs_query_mode(db, true, q_mixed)?,
                &*fs_query_mode(db, false, q_mixed)?
            );
            assert_eq!(
                &*fs_query_mode(db, true, q_mixed_max)?,
                &*fs_query_mode(db, false, q_mixed_max)?
            );
            fs_assert_unary(db, q_impl_ord, "7\n5\n9\n")?;
            fs_assert_unary(db, q_unsampled_agg, "5\n7\n9\n")?;
            fs_assert_unary(db, q_unsampled_ord1, "5\n7\n9\n")?;
            fs_assert_unary(db, q_unsampled_rowid, "5\n2\n9\n4\n3\n7\n")?;
            Ok(())
        }
    }
}

#[test]
fn fast_agg_declines_bounded_unary_scans_and_matches_baseline_error_semantics() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut root: u32 = 0;
        let mut page_size: u64 = 0;
        {
            let w = Database::open_writer("/db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ =
                w.exec("CREATE TABLE t(x INTEGER); INSERT INTO t VALUES(-9223372036854775808)")?;
            let s = load_schema(&mut w.session.pager)?;
            let Some(ti) = s.table_index("t") else {
                return Err(Error::NotFound.into());
            };
            root = s.tables[ti as usize].root;
            page_size = w.session.pager.pool.geometry.size;
        }
        assert!(root >= 2);
        let mut file = fs::read("/db").map_err(|_| Error::Io)?;
        let frag_off = (root as u64 - 1) * page_size + 7;
        assert_eq!(file[frag_off as usize], 0);
        file[frag_off as usize] = 1;
        fs::write("/db", &file).map_err(|_| Error::Io)?;
        // Cold reader: exact-point unary scan must decline and hit Corrupt via scan_point.
        let q_point = "SELECT SUM(abs(rowid)) FROM t WHERE rowid = 1";
        assert_eq!(&*fs_route(q_point)?, "ineligible");
        for &fast in [true, false].iter() {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(matches!(
                fs_query_mode(db, fast, q_point),
                Err(Error::Corrupt)
            ));
        }
        // Pooled reader: after COUNT(*) pools the unchecked leaf, non-point bounded unary
        // scan must decline and hit IntegerOverflow sequentially via scan_table, not Corrupt.
        let q_range = "SELECT SUM(abs(x)) FROM t WHERE rowid >= 1";
        assert_eq!(&*fs_route(q_range)?, "ineligible");
        for &fast in [true, false].iter() {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert_eq!(&*fs_query_mode(db, true, "SELECT COUNT(*) FROM t")?, "1\n");
            let tag = Tag {
                page: PageId { raw: root },
                version: VersionKey::Main(db.session.pager.snap.main_epoch),
            };
            assert!(matches!(resident(&db.session.pager.pool, tag), Some(_)));
            assert!(matches!(
                fs_query_mode(db, fast, q_range),
                Err(Error::IntegerOverflow)
            ));
        }
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(matches!(
                fs_query_mode(db, false, q_range),
                Err(Error::IntegerOverflow)
            ));
        }
    }
    // Bounded rowid shapes decline for unary length/octet_length/abs while matching generic;
    // unbounded unary and non-unary bounded scans remain .Done.
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE u(x INT, s TEXT); INSERT INTO u VALUES(-3, 'ab'), (4, 'xyz'), (NULL, NULL)")?;
        }
        let declined: [Str; 12] = [
            Str::lit("SELECT SUM(length(s)) FROM u WHERE rowid <= 1"),
            Str::lit("SELECT SUM(octet_length(s)) FROM u WHERE rowid <= 1"),
            Str::lit("SELECT SUM(abs(x)) FROM u WHERE rowid <= 1"),
            Str::lit("SELECT SUM(length(s)) FROM u WHERE rowid BETWEEN 1 AND 2"),
            Str::lit("SELECT SUM(octet_length(s)) FROM u WHERE rowid BETWEEN 1 AND 2"),
            Str::lit("SELECT SUM(abs(x)) FROM u WHERE rowid BETWEEN 1 AND 2"),
            Str::lit("SELECT SUM(length(s)) FROM u WHERE rowid >= 2"),
            Str::lit("SELECT SUM(abs(x)) FROM u WHERE rowid = 1"),
            Str::lit("SELECT SUM(length(s)) FROM u WHERE rowid > 2 AND rowid < 1"),
            Str::lit("SELECT SUM(abs(x)) FROM u WHERE rowid = -9223372036854775808"),
            Str::lit("SELECT SUM(abs(x)) FROM u WHERE rowid = 9223372036854775807"),
            Str::lit(
                "SELECT x, SUM(length(s)) FROM u WHERE rowid BETWEEN 1 AND 2 GROUP BY x ORDER BY x",
            ),
        ];
        for sql in declined.iter() {
            assert_eq!(&*fs_route(sql)?, "ineligible");
        }
        let kept: [Str; 5] = [
            Str::lit("SELECT SUM(length(s)), SUM(octet_length(s)), SUM(abs(x)) FROM u"),
            Str::lit("SELECT SUM(length(s)) FROM u WHERE rowid >= -9223372036854775808"),
            Str::lit("SELECT SUM(x) FROM u WHERE rowid <= 2"),
            Str::lit("SELECT SUM(x) FROM u WHERE rowid BETWEEN 1 AND 2"),
            Str::lit("SELECT COUNT(x) FROM u WHERE rowid = 1"),
        ];
        for sql in kept.iter() {
            assert_eq!(&*fs_route(sql)?, "done");
        }
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for sql in declined.iter() {
                assert_eq!(
                    &*fs_query_mode(db, true, sql)?,
                    &*fs_query_mode(db, false, sql)?
                );
            }
            for sql in kept.iter() {
                assert_eq!(
                    &*fs_query_mode(db, true, sql)?,
                    &*fs_query_mode(db, false, sql)?
                );
            }
            Ok(())
        }
    }
}

#[test]
fn fast_agg_propagates_pager_originated_resourcelimit_without_retrying() -> TestResult {
    let sql = "SELECT SUM(abs(x)) FROM t";
    for &fast in [true, false].iter() {
        {
            let _fs = MemRoot::new();

            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; PRAGMA cache_size=4; CREATE TABLE t(x INT); BEGIN; INSERT INTO t VALUES(-1), (2), (-3)")?;
            let s = load_schema(&mut db.session.pager)?;
            let Some(ti) = s.table_index("t") else {
                return Err(Error::NotFound.into());
            };
            let root = s.tables[ti as usize].root;
            let mut st = db.prepare(sql)?;
            let mut evicted = false;
            let run = 'try_15: {
                for slot in 0u64..db.session.pager.pool.frames.len() as u64 {
                    if let Some(fr) = db.session.pager.pool.frames[slot as usize]
                        && fr.tag.page.raw == root
                        && matches!(fr.tag.version, VersionKey::Private(_))
                    {
                        match evict(&mut db.session.pager, FrameId::of(slot)) {
                            Ok(v) => v,
                            Err(e) => break 'try_15 Err(e),
                        };
                        evicted = true;
                    }
                }
                assert!(evicted);
                db.session.pager.fast_paths = fast;
                db.session.pager.clock.raw = u64::MAX;
                let _ = match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                Ok(())
            };
            let _ = checked_finish(st, db);
            assert!(evicted);
            assert!(matches!(run, Err(Error::ResourceLimit)));
            assert!(matches!(db.session.pager.phase, Phase::Poisoned));
        }
    }
    // Verify fast_agg itself propagates .ResourceLimit directly (not .BailToGeneric or .Ineligible).
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; PRAGMA cache_size=4; CREATE TABLE t(x INT); BEGIN; INSERT INTO t VALUES(-1), (2), (-3)")?;
        let s = load_schema(&mut db.session.pager)?;
        let Some(ti) = s.table_index("t") else {
            return Err(Error::NotFound.into());
        };
        let tbl = &s.tables[ti as usize];
        let t = TableRef {
            cols: &tbl.cols,
            rowid_alias: tbl.rowid_alias,
            root: tbl.root,
            without_rowid: tbl.without_rowid,
            generated: None,
        };
        let mut q = parse_select(sql)?;
        bind_query(&mut q, t)?;
        let mut evicted = false;
        for slot in 0u64..db.session.pager.pool.frames.len() as u64 {
            if let Some(fr) = db.session.pager.pool.frames[slot as usize]
                && fr.tag.page.raw == tbl.root
                && matches!(fr.tag.version, VersionKey::Private(_))
            {
                evict(&mut db.session.pager, FrameId::of(slot))?;
                evicted = true;
            }
        }
        assert!(evicted);
        db.session.pager.clock.raw = u64::MAX;
        let mut rel = relation();
        let mut out = Output::memory();
        let res = fast_agg(
            &mut db.session.pager,
            &q,
            t,
            Run {
                destination: Destination::Typed,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                depth: 0,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut rel,
            &mut out,
        );
        assert!(matches!(res, Err(Error::ResourceLimit)));
        assert!(matches!(db.session.pager.phase, Phase::Poisoned));
        Ok(())
    }
}

#[test]
fn without_rowid_fastpoint_runs_plan_rules_when_promoting_non_text_clustertextbin_bindings()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/wr_pr", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE w(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID; CREATE TABLE wd(k TEXT, v INT, PRIMARY KEY(k DESC)) WITHOUT ROWID; INSERT INTO w VALUES('123', 10),('1.5', 20); INSERT INTO wd VALUES('123', 30);")?;
        let mut st_asc = db.prepare("SELECT k, v FROM w WHERE k = ?1")?;
        let r_asc: Result<(), Error> = 'try_18: {
            assert!(
                matches!(&st_asc.plan.body, PreparedBody::Point(pt) if matches!((&**pt).key, PointKey::ClusterTextBin(false)))
            );
            let _ = match db.exec("PRAGMA defer_foreign_keys = ON;") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(db.session.rules.defer_all);
            db.session.rules.schema_used = false;
            match st_asc.bind(1, &OwnedVal::Int(123)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(
                (match st_asc.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Row
            );
            assert!(!db.session.rules.defer_all);
            assert!(db.session.rules.schema_used);
            assert!(matches!(
                match st_asc.column(1) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                },
                OwnedVal::Int(10)
            ));
            assert!(
                (match st_asc.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st_asc, db)?;
        if let Err(e) = r_asc {
            return Err(e.into());
        }
        let mut st_desc = db.prepare("SELECT k, v FROM wd WHERE k = ?1")?;
        let r_desc: Result<(), Error> = 'try_19: {
            assert!(
                matches!(&st_desc.plan.body, PreparedBody::Point(pt) if matches!((&**pt).key, PointKey::ClusterTextBin(true)))
            );
            let _ = match db.exec("PRAGMA defer_foreign_keys = ON;") {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            assert!(db.session.rules.defer_all);
            db.session.rules.schema_used = false;
            match st_desc.bind(1, &OwnedVal::Blob(own_bytes(b"123"))) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            assert!(
                (match st_desc.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                }) == StepResult::Done
            );
            assert!(!db.session.rules.defer_all);
            assert!(db.session.rules.schema_used);
            Ok(())
        };
        checked_finish(st_desc, db)?;
        if let Err(e) = r_desc {
            return Err(e.into());
        }
        let mut st_real = db.prepare("SELECT v FROM w WHERE k = ?1")?;
        let r_real: Result<(), Error> = 'try_20: {
            assert!(
                matches!(&st_real.plan.body, PreparedBody::Point(pt) if matches!((&**pt).key, PointKey::ClusterTextBin(false)))
            );
            let _ = match db.exec("PRAGMA defer_foreign_keys = ON;") {
                Ok(v) => v,
                Err(e) => break 'try_20 Err(e),
            };
            assert!(db.session.rules.defer_all);
            match st_real.bind(1, &OwnedVal::Real(1.5)) {
                Ok(v) => v,
                Err(e) => break 'try_20 Err(e),
            };
            assert!(
                (match st_real.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                }) == StepResult::Row
            );
            assert!(!db.session.rules.defer_all);
            assert!(matches!(
                match st_real.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                },
                OwnedVal::Int(20)
            ));
            assert!(
                (match st_real.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st_real, db)?;
        if let Err(e) = r_real {
            return Err(e.into());
        }
        assert!(!db.session.rules.defer_all);
        Ok(())
    }
}

#[test]
fn eval_unary_simd_upper_lower_write_spare_hex_text_len_fast_length_stack_int_and_typeof()
-> TestResult {
    // Mixed-case ASCII + boundary/high bytes across every scalar, 16-byte, 32-byte, and overlap-tail length.
    let lens: [u64; 12] = [0, 1, 15, 16, 17, 31, 32, 33, 48, 63, 64, 256];
    let pat: [u8; 10] = [64, 65, 90, 91, 96, 97, 122, 123, 0, 0xc3];
    for &n in lens.iter() {
        let mut src_b = Bytes::with_capacity(n as usize);
        for k in 0u64..n {
            let b: u8 = if n == 256 {
                k as u8
            } else {
                pat[(k % 10) as usize]
            };
            src_b.push(b);
        }
        let src = &src_b;
        let mut lo_out = Bytes::with_capacity(n as usize);
        let mut hi_out = Bytes::with_capacity(n as usize);
        lo_out.extend_from_slice(src);
        hi_out.extend_from_slice(src);
        {
            let dl = &mut lo_out[..n as usize];
            fold_ascii_case_into(src, dl, false);
        }
        {
            let dh = &mut hi_out[..n as usize];
            fold_ascii_case_into(src, dh, true);
        }
        let gl = &lo_out;
        let gh = &hi_out;
        for k in 0u64..n {
            let c = src[k as usize];
            let exp_l: u8 = if c >= 65 && c <= 90 { c + 32 } else { c };
            let exp_h: u8 = if c >= 97 && c <= 122 { c - 32 } else { c };
            assert!(gl[k as usize] == exp_l && gh[k as usize] == exp_h);
        }
        if n == 256 {
            let mut hx = Bytes::new();
            push_hex_upper_bytes(src, &mut hx);
            let hs = bytes_to_str(&hx)?;
            assert!(
                hs.len() == 512
                    && hs.starts_with("000102030405060708090A0B0C0D0E0F10")
                    && hs.ends_with("FCFDFEFF")
            );
        }
    }
    // End-to-end SQLite semantics including nested AggText (upper(lower(...))), blob, UTF-8, NUL, i64.MIN, and NULL.
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT typeof(NULL), typeof(1), typeof(1.5), typeof('a'), typeof(x'01')"
            )?,
            "null\tinteger\treal\ttext\tblob\n"
        );
        assert_eq!(
            &*write_test_script("SELECT upper('@AZ[`az{café'), lower('@AZ[`az{CAFÉ')")?,
            "@AZ[`AZ{CAFé\t@az[`az{cafÉ\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT upper(x'6162'), upper(NULL), lower(NULL), upper(NULL) IS NULL, lower(NULL) IS NULL"
            )?,
            "AB\t\t\t1\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT upper(lower('0123456789ABCDEFabcdef_short')), lower(upper('0123456789012345678901234567890123456789012345678901234567890123_long_AbCd'))"
            )?,
            "0123456789ABCDEFABCDEF_SHORT\t0123456789012345678901234567890123456789012345678901234567890123_long_abcd\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT length('0123456789012345678901234567890123456789'), length('a' || char(0) || 'bcd'), length('café'), length(-9223372036854775808)"
            )?,
            "40\t1\t4\t20\n"
        );
        assert_eq!(
            &*write_test_script("SELECT hex(NULL), hex(x'00090A0F10FF'), hex(-42)")?,
            "\t00090A0F10FF\t2D3432\n"
        );
        Ok(())
    }
}

#[test]
fn eval_quote_stack_simd_paths_eval_zeroblob_direct_fill_and_printf_bulk_pad() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT quote(NULL), quote(0), quote(-9223372036854775808), quote(x''), quote(x'000aFF')"
            )?,
            "NULL\t0\t-9223372036854775808\tX''\tX'000AFF'\n"
        );
        // 62 B (stack boundary) and 63 B (heap boundary) plain text, embedded NUL, and doubled quotes.
        let s62 = Str::lit("01234567890123456789012345678901234567890123456789012345678901");
        let s63 = Str::from(format!("{s62}2"));
        assert_eq!(
            &*write_test_script(&Str::from(format!("SELECT quote('{s62}'), quote('{s63}')")))?,
            &*Str::from(format!("'{s62}'\t'{s63}'\n"))
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT quote(''), quote('a''b''''c'), quote('''' || '{s62}' || '''')"
            )))?,
            &*Str::from(format!("''\t'a''b''''c'\t'''{s62}'''\n"))
        );
        assert_eq!(
            &*write_test_script("SELECT quote('ab' || char(0) || 'cd')")?,
            "'ab'\n"
        );
        // Nested AggText (quote(quote(...))) checks alias safety against tmp.
        assert_eq!(
            &*write_test_script("SELECT quote(quote('hi'))")?,
            "'''hi'''\n"
        );
        // zeroblob direct fill: negative, 0, 1, 1000, and non-zero tmp offset via concatenation/multi-col.
        assert_eq!(
            &*write_test_script(
                "SELECT hex(zeroblob(-5)), hex(zeroblob(0)), hex(zeroblob(3)), length(zeroblob(4096)), hex(zeroblob(2))"
            )?,
            "\t\t000000\t4096\t0000\n"
        );
        // printf left/right/zero padding via push_repeat_byte.
        assert_eq!(
            &*write_test_script(
                "SELECT printf('[%5d][%-5d][%05d][%6s][%-6s]', 42, 42, 42, 'hi', 'hi')"
            )?,
            "[   42][42   ][00042][    hi][hi    ]\n"
        );
        Ok(())
    }
}

#[test]
fn eval_replace_eval_trim_sqlite_version_and_randomblob_fast_paths_preserve_edge_semantics()
-> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(&*write_test_script("SELECT sqlite_version()")?, "3.55.0\n");
        // replace: no-match (text, int->text, blob->text, embedded NUL, nested AggText), empty pat, and matched.
        assert_eq!(
            &*write_test_script(
                "SELECT replace('hello', 'z', 'X'), replace('hello', '', 'X'), typeof(replace(123, 'z', 'X')), replace(123, 'z', 'X'), typeof(replace(x'6162', 'z', 'X')), hex(replace(x'6162', 'z', 'X'))"
            )?,
            "hello\thello\ttext\t123\ttext\t6162\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT hex(replace('ab' || char(0) || 'cd', 'z', 'X')), replace(upper('hello'), 'Z', 'X'), replace(trim('  hi  '), 'z', 'X'), replace('a-b-c', '-', '--'), replace('aaaa', 'a', '')"
            )?,
            "6162006364\tHELLO\thi\ta--b--c\t\n"
        );
        let s70 =
            Str::lit("0123456789012345678901234567890123456789012345678901234567890123456789");
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT replace('{s70}', 'z', 'X'), replace('a' || '{s70}', 'a', 'BB')"
            )))?,
            &*Str::from(format!("{s70}\tBB{s70}\n"))
        );
        // trim/ltrim/rtrim: untouched, single-byte fast path (space & '0', including UTF-8 café), empty result, multi-char UTF-8 set, blob, embedded NUL.
        assert_eq!(
            &*write_test_script(
                "SELECT trim('  hi  '), ltrim('  hi  '), rtrim('  hi  '), trim('hi'), trim('   '), trim('00café00', '0')"
            )?,
            "hi\thi  \t  hi\thi\t\tcafé\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT trim('ééhiéé', 'é'), trim('xy', ''), typeof(trim(x'206120')), hex(trim(x'206120')), typeof(trim(x'61')), hex(trim(' ab' || char(0) || 'cd '))"
            )?,
            "hi\txy\ttext\t61\ttext\t6162006364\n"
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT trim('   ' || '{s70}' || '   '), trim(upper('  hi  '))"
            )))?,
            &*Str::from(format!("{s70}\tHI\n"))
        );
        // randomblob: clamped <=0 -> 1, 7 (tail), 8 (exact), 100 (mixed), 4096 (large).
        assert_eq!(
            &*drop_script_seeded(
                "SELECT typeof(randomblob(7)), length(randomblob(-5)), length(randomblob(0)), length(randomblob(7)), length(randomblob(8)), length(randomblob(100)), length(randomblob(4096)), length(randomblob(length('abc') || ''))"
            )?,
            "blob\t1\t1\t7\t8\t100\t4096\t3\n"
        );
        Ok(())
    }
}

#[test]
fn sqlite_scalar_results_trim_treats_blob_edges_as_text() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT quote(trim(x'2061')), quote(ltrim(x'')), quote(rtrim(x'c3a9', 'é'))"
            )?,
            "'a'\t''\t''\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ltrim(x'c3a961c3a9', 'é')), quote(rtrim(x'c3a961c3a9', x'c3a9')), quote(trim(x'e78cab61c3a9', 'é猫'))"
            )?,
            "'aé'\t'éa'\t'a'\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT hex(trim(x'20ff0020')), quote(trim(NULL)), quote(trim(x'61', NULL))"
            )?,
            "FF00\tNULL\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT hex(rtrim(x'61c3a9', x'a9')), quote(trim(120, '0')), quote(trim(CAST(' é ' AS BLOB)))"
            )?,
            "61C3\t'12'\t'é'\n"
        );
        Ok(())
    }
}

#[test]
fn sqlite_scalar_results_sign_and_math_functions_accept_numeric_text_but_reject_blobs() -> TestResult
{
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT quote(sign(x'31')), quote(sign(CAST('-2' AS BLOB))), quote(sign(' -2e1 ')), quote(sign('2x')), quote(sign(NULL))"
            )?,
            "NULL\tNULL\t-1\tNULL\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(sign(char(49, 0, 50))), quote(sin(x'31')), quote(pow(2, x'33')), quote(pow('2', 3))"
            )?,
            "1\tNULL\tNULL\t8.0\n"
        );
        Ok(())
    }
}

#[test]
fn sqlite_scalar_results_replace_ignores_a_null_replacement_only_for_an_empty_or_nul_leading_pattern()
-> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT quote(replace('ab', '', NULL)), quote(replace(42, x'', NULL)), quote(replace(x'c3a9', '', NULL))"
            )?,
            "'ab'\t'42'\t'é'\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(replace(NULL, '', 'x')), quote(replace('ab', NULL, 'x')), quote(replace('ab', 'z', NULL))"
            )?,
            "NULL\tNULL\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT hex(replace(x'610062', '', NULL)), hex(replace(x'610062', x'0062', NULL))"
            )?,
            "610062\t610062\n"
        );
        Ok(())
    }
}

#[test]
fn sqlite_scalar_results_replace_uses_full_byte_lengths_except_for_a_leading_nul_in_the_pattern()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let s = "'a' || char(0) || 'b'";
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT hex(replace({s}, '', 'x')), hex(replace({s}, char(0), '-')), hex(replace({s}, 'x', char(0)))"
            )))?,
            "610062\t610062\t610062\n"
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT hex(replace({s}, 'a', 'A')), hex(replace({s}, 'b', 'B'))"
            )))?,
            "410062\t610042\n"
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT hex(replace({s}, 'b', char(0) || 'c'))"
            )))?,
            "61000063\n"
        );
        assert_eq!(
            &*write_test_script("SELECT hex(replace(x'61006261610062', x'610062', x'630064'))")?,
            "63006461630064\n"
        );
        Ok(())
    }
}

#[test]
fn sqlite_scalar_results_an_update_using_replace_preserves_bytes_after_a_nul() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(s); INSERT INTO t VALUES (x'4869005468657265'), ('a' || char(0) || 'b'); UPDATE t SET s = replace(s, 'There', 'World')",
        )?;
        assert_eq!(
            &*write_test_script("SELECT typeof(s), hex(s) FROM t ORDER BY rowid")?,
            "text\t486900576F726C64\ntext\t610062\n"
        );
        Ok(())
    }
}

#[test]
fn sqlite_scalar_results_printf_and_format_preserve_the_prefix_before_an_incomplete_conversion()
-> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT quote(printf('abc%')), quote(printf('abc%5')), quote(printf('abc%kd'))"
            )?,
            "'abc%'\t'abc'\t'abc'\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(format('%%%')), quote(format('%s%.*', 'é', 2)), quote(printf('%d:%k tail', 7))"
            )?,
            "'%%'\t'é'\t'7:'\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(printf('%')), quote(printf('%5')), quote(format('%k')), quote(format(NULL))"
            )?,
            "'%'\t''\t''\tNULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT hex(printf('a%cb', NULL))")?,
            "610062\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(printf('x%!', 2)), quote(format('x%ll')), quote(printf('x%hd', 7)), quote(printf('x%lld', 7)), quote(printf('%3%:%d', 7))"
            )?,
            "'x'\t'x'\t'x'\t'x7'\t'  %:7'\n"
        );
        Ok(())
    }
}

#[test]
fn eval_substr_and_eval_instr_simd_find_non_ascii_paths_preserve_utf_8_nul_blob_and_zero_copy_semantics()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Empty, ASCII short & long (> 256 B), negative start/length, out-of-range, identity return, int/blob, embedded NUL.
        assert_eq!(
            &*write_test_script(
                "SELECT substr('', 1, 5), substr('hello', 2, 0), substr('hello', 1), substr('hello', 1, 5), substr('hello', -3, 2), substr('hello', 4, -2), substr('hello', 99)"
            )?,
            "\t\thello\thello\tll\tel\t\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT typeof(substr(12345, 2, 3)), substr(12345, 2, 3), typeof(substr(x'6162c3a9', 2, 2)), hex(substr(x'6162c3a9', 2, 2)), substr('ab' || char(0) || 'cd', 1), substr(upper('hello'), 1)"
            )?,
            "text\t234\tblob\t62C3\tab\tHELLO\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT typeof(substr(12345, 1)), typeof(substr(1.25, 1)), typeof(substr(x'6162c3a9', 1)), hex(substr(x'6162c3a9', 1)), substr(upper('hello'), 2, 3)"
            )?,
            "text\ttext\tblob\t6162C3A9\tELL\n"
        );
        // Malformed UTF-8 distinguishes utf8_step (substr counts stray continuation) from utf8_noncont_count (instr skips it).
        assert_eq!(
            &*write_test_script(
                "SELECT substr(CAST(x'418042' AS TEXT), 3, 1), instr(CAST(x'418042' AS TEXT), 'B')"
            )?,
            "B\t2\n"
        );
        // Mixed ASCII + multi-byte UTF-8 (2-, 3-, and 4-byte scalars), short, offset 40, and > 256-byte ASCII.
        assert_eq!(
            &*write_test_script(
                "SELECT substr('café', 3, 2), substr('café', -2, 2), substr('aéb🔥c中d', 2, 4), substr('aéb🔥c中d', 4, 3), substr('ééé', 2, 1)"
            )?,
            "fé\tfé\téb🔥c\t🔥c中\té\n"
        );
        let pad = Str::lit("0123456789012345678901234567890123456789");
        let p280 = Str::from(format!("{pad}{pad}{pad}{pad}{pad}{pad}{pad}"));
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT substr('{pad}é{pad}', 40, 3), substr('{pad}é{pad}', 41, 1), substr('{pad}{pad}', 79, 2), substr('{p280}', 279, 2), substr('{p280}é', 281, 1)"
            )))?,
            "9é0\té\t89\t89\té\n"
        );
        // instr on ASCII, multi-byte UTF-8 prefix, empty needle, missing, and blob.
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT instr('hello', ''), instr('hello', 'll'), instr('hello', 'z'), instr('café!', '!'), instr('{pad}🔥xyz', 'xyz'), instr(x'00c3a901', x'01')"
            )))?,
            "1\t3\t0\t5\t42\t4\n"
        );
        // printf %!s uses utf8_noncont_count for character width.
        assert_eq!(
            &*write_test_script("SELECT printf('[%!5s][%!5s]', 'café', 'hi')")?,
            "[ café][   hi]\n"
        );
        Ok(())
    }
}

/// Whether the clocked `Query` caches `want` as the default literal for `col`.
pub fn clocked_default_eq(q: &Query, col: u32, want: &[u8]) -> bool {
    for i in 0..q.defaults.len() as u64 {
        if q.defaults[i as usize].col == col {
            match q.defaults[i as usize].val {
                Val::LitText { off, len } => {
                    let o = off as u64;
                    let n = len as u64;
                    if o + n > q.lits.len() as u64 {
                        return false;
                    }
                    return &(&q.lits)[o as usize..(o + n) as usize] == want;
                }
                _ => return false,
            }
        }
    }
    false
}

#[test]
fn pull_next_clocked_caches_cloned_query_across_rows_refreshes_on_clock_change_and_clears_on_reset()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let t1: i64 = 1704164645 * 1_000_000_000;
        let t2: i64 = t1 + 3600 * 1_000_000_000;
        db.set_clock_wall_ns(t1);
        let _ = db.exec("CREATE TABLE clk(id INTEGER PRIMARY KEY); ALTER TABLE clk ADD ts TEXT DEFAULT CURRENT_TIMESTAMP; INSERT INTO clk(id) VALUES(1),(2),(3),(4),(5),(6),(7),(8),(9),(10),(11),(12);")?;
        let mut st = db.prepare("SELECT id, ts FROM clk")?;
        let run = 'try_21: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match integer_cell(match st.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                },
                1
            );
            assert!(
                matches!(match st.column(1) { Ok(v) => v, Err(e) => break 'try_21 Err(e) }, OwnedVal::Text(a) if a == b"2024-01-02 03:04:05")
            );
            assert!(db.session.frame.len() == 1 && db.session.frame[0].clocked_query.len() == 1);
            assert_eq!(db.session.frame[0].clocked_query[0].sql.now_ns, t1);
            assert!(clocked_default_eq(
                &db.session.frame[0].clocked_query[0],
                1,
                b"2024-01-02 03:04:05"
            ));
            let a0 = heap_allocs();
            for i in 2i64..13 {
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    }) == StepResult::Row
                );
                assert_eq!(
                    match integer_cell(match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    },
                    i
                );
                assert!(
                    matches!(match st.column(1) { Ok(v) => v, Err(e) => break 'try_21 Err(e) }, OwnedVal::Text(b) if b == b"2024-01-02 03:04:05")
                );
                assert_eq!(db.session.frame[0].clocked_query.len() as u64, 1);
            }
            // <= 4 allocs/row for owned Text cell; a full Query clone would exceed this per row.
            assert!(heap_allocs() - a0 <= 44);
            assert!(clocked_default_eq(
                &db.session.frame[0].clocked_query[0],
                1,
                b"2024-01-02 03:04:05"
            ));
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.session.frame[0].clocked_query.len() as u64, 0);
            // Completion already dropped the cache; post-completion reset keeps it empty, and mid-scan reset drops it too.
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert_eq!(db.session.frame[0].clocked_query.len() as u64, 0);
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match integer_cell(match st.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                },
                1
            );
            assert_eq!(db.session.frame[0].clocked_query.len() as u64, 1);
            assert!(clocked_default_eq(
                &db.session.frame[0].clocked_query[0],
                1,
                b"2024-01-02 03:04:05"
            ));
            // Mid-scan clock change refreshes the cached Query defaults in place.
            st.clock = Some(SqlClock {
                now_ns: t2,
                now_set: true,
                zone_offset_s: 0,
            });
            let a_ref = heap_allocs();
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match integer_cell(match st.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                },
                2
            );
            assert!(
                matches!(match st.column(1) { Ok(v) => v, Err(e) => break 'try_21 Err(e) }, OwnedVal::Text(c) if c == b"2024-01-02 03:04:05")
            );
            assert!(db.session.frame.len() == 1 && db.session.frame[0].clocked_query.len() == 1);
            assert_eq!(db.session.frame[0].clocked_query[0].sql.now_ns, t2);
            assert!(clocked_default_eq(
                &db.session.frame[0].clocked_query[0],
                1,
                b"2024-01-02 04:04:05"
            ));
            // Refresh allocates one timestamp string; row 2's stored Text is one cell; no Query clone.
            assert!(heap_allocs() - a_ref <= 8);
            // Mid-scan reset drops the cache; the same statement prepared at t1 then picks up t2.
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(db.session.frame.len() == 1 && db.session.frame[0].clocked_query.is_empty());
            db.set_clock_wall_ns(t2);
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match integer_cell(match st.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                },
                1
            );
            assert!(db.session.frame.len() == 1 && db.session.frame[0].clocked_query.len() == 1);
            assert_eq!(db.session.frame[0].clocked_query[0].sql.now_ns, t2);
            assert!(clocked_default_eq(
                &db.session.frame[0].clocked_query[0],
                1,
                b"2024-01-02 04:04:05"
            ));
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(db.session.frame.len() == 1 && db.session.frame[0].clocked_query.is_empty());
        // A scalar-only projection still enters pull_next_clocked, then reuses the one clone with no per-row allocation.
        let mut ids = db.prepare("SELECT id FROM clk")?;
        let ids_run = 'try_22: {
            assert!(
                (match ids.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Row
                    && (match integer_cell(match ids.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == 1
            );
            assert!(db.session.frame.len() == 1 && db.session.frame[0].clocked_query.len() == 1);
            let a1 = heap_allocs();
            for i in 2i64..13 {
                assert!(
                    (match ids.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) == StepResult::Row
                );
                assert_eq!(
                    match integer_cell(match ids.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_22 Err(e),
                    },
                    i
                );
                assert_eq!(db.session.frame[0].clocked_query.len() as u64, 1);
            }
            assert_eq!(heap_allocs(), a1);
            assert!(
                (match ids.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                }) == StepResult::Done
            );
            assert_eq!(db.session.frame[0].clocked_query.len() as u64, 0);
            Ok(())
        };
        checked_finish(ids, db)?;
        if let Err(e) = ids_run {
            return Err(e.into());
        }
        // A second table prepared at a later clock never reuses the first table's cached Query.
        db.set_clock_wall_ns(t2);
        let _ = db.exec("CREATE TABLE clk2(id INTEGER PRIMARY KEY); ALTER TABLE clk2 ADD ts TEXT DEFAULT CURRENT_TIMESTAMP; INSERT INTO clk2(id) VALUES(1),(2);")?;
        assert_eq!(
            &*fs_prepared(db, "SELECT id, ts FROM clk2", &[])?,
            "1\t2024-01-02 04:04:05\n2\t2024-01-02 04:04:05\n"
        );
        assert!(db.session.frame.len() == 1 && db.session.frame[0].clocked_query.is_empty());
        Ok(())
    }
}

#[test]
fn fill_range_buf2_slices_and_decode_local_int2_pin_need_end_varint_and_page_tail_boundaries()
-> TestResult {
    let sent = -999_999i64;
    // Main leaf page (u=128): slot 0 is skipped by start=1; slots 1..3 are A, B, C.
    let mut pg = vec![0xee; 128];
    pg[0] = 0xff;
    pg[1] = 0xff;
    pg[2] = 0;
    pg[3] = 16;
    pg[4] = 0;
    pg[5] = 32;
    pg[6] = 0;
    pg[7] = 112;
    // Row A: 1-byte rowid 42, [5,0,1,2,4], total 12, warms Int2HdrCache.
    pg[16] = 12;
    pg[17] = 42;
    pg[18] = 5;
    pg[19] = 0;
    pg[20] = 1;
    pg[21] = 2;
    pg[22] = 4;
    pg[23] = 0x11;
    pg[24] = 0xff;
    pg[25] = 0xfe;
    pg[26] = 0x00;
    pg[27] = 0x12;
    pg[28] = 0xd6;
    pg[29] = 0x87;
    // Row B: 2-byte varint rowid 133, same header shape (cache hit).
    pg[32] = 12;
    pg[33] = 0x81;
    pg[34] = 0x05;
    pg[35] = 5;
    pg[36] = 0;
    pg[37] = 1;
    pg[38] = 2;
    pg[39] = 4;
    pg[40] = 0x11;
    pg[41] = 0xff;
    pg[42] = 0xfe;
    pg[43] = 0x00;
    pg[44] = 0x12;
    pg[45] = 0xd6;
    pg[46] = 0x87;
    // Row C: 3-byte varint rowid 16386 flush to u=128 (u-body=12 < need_end=16).
    pg[112] = 12;
    pg[113] = 0x81;
    pg[114] = 0x80;
    pg[115] = 0x02;
    pg[116] = 5;
    pg[117] = 0;
    pg[118] = 1;
    pg[119] = 2;
    pg[120] = 4;
    pg[121] = 0x11;
    pg[122] = 0xff;
    pg[123] = 0xfe;
    pg[124] = 0x00;
    pg[125] = 0x12;
    pg[126] = 0xd6;
    pg[127] = 0x87;
    // Direct guards return 0 without touching sentinels.
    let mut gv = vec![sent; 16];
    let mut gi = vec![sent; 2];
    assert_eq!(
        fill_range_buf2_slices(&pg, 0, 1, 3, 2, 3, 4, &mut gv, &mut gi),
        0
    );
    let mut gv3 = vec![sent; 3];
    assert_eq!(
        fill_range_buf2_slices(&pg, 0, 1, 2, 2, 3, 4, &mut gv3, &mut gi),
        0
    );
    let gp = vec![0xee; 8];
    assert_eq!(
        fill_range_buf2_slices(&gp, 5, 1, 1, 2, 3, 4, &mut gv, &mut gi),
        0
    );
    assert_eq!(
        fill_range_buf2_slices(&pg, 0, 1, 0, 2, 3, 4, &mut gv, &mut gi),
        0
    );
    assert!(gv[0] == sent && gv[1] == sent && gv[2] == sent && gv[3] == sent);
    assert!(gv3[0] == sent && gv3[1] == sent && gv3[2] == sent);
    assert!(gi[0] == sent && gi[1] == sent);
    // Multi-row decode: A warms the cache, B hits, C hits via fast_page_int_short.
    let mut vals = vec![sent; 16];
    let mut ids = vec![sent; 8];
    assert_eq!(
        fill_range_buf2_slices(&pg, 0, 1, 3, 2, 3, 4, &mut vals, &mut ids),
        3
    );
    assert!(vals[0] == -2 && vals[1] == 1_234_567);
    assert!(vals[2] == -2 && vals[3] == 1_234_567);
    assert!(vals[4] == -2 && vals[5] == 1_234_567);
    assert!(ids[0] == 42 && ids[1] == 133 && ids[2] == 16_386);
    for k in 6u64..16 {
        assert_eq!(vals[k as usize], sent);
    }
    for k in 3u64..8 {
        assert_eq!(ids[k as usize], sent);
    }
    // Row D: tiny total=5 record flush at u=64 (u-body=5 < 8, uncached miss).
    let mut dp = vec![0xee; 64];
    dp[2] = 0;
    dp[3] = 57;
    dp[57] = 5;
    dp[58] = 7;
    dp[59] = 5;
    dp[60] = 0;
    dp[61] = 8;
    dp[62] = 8;
    dp[63] = 9;
    let mut dv = vec![sent; 4];
    let mut di = vec![sent; 2];
    assert_eq!(
        fill_range_buf2_slices(&dp, 0, 1, 1, 2, 3, 4, &mut dv, &mut di),
        1
    );
    assert!(dv[0] == 0 && dv[1] == 1 && di[0] == 7);
    assert!(dv[2] == sent && dv[3] == sent && di[1] == sent);
    // RANGE_ROWID + 2-byte varint rowid 133 with 1-byte payload 42 (s1=2).
    let mut rp = vec![0; 40];
    rp[2] = 0;
    rp[3] = 16;
    rp[16] = 6;
    rp[17] = 0x81;
    rp[18] = 0x05;
    rp[19] = 4;
    rp[20] = 0;
    rp[21] = 1;
    rp[22] = 1;
    rp[23] = 0x11;
    rp[24] = 0x2a;
    let mut rv = vec![sent; 2];
    let mut ri = vec![sent; 1];
    assert_eq!(
        fill_range_buf2_slices(&rp, 0, 1, 1, RANGE_ROWID, 2, 3, &mut rv, &mut ri),
        1
    );
    assert!(rv[0] == 133 && rv[1] == 42 && ri[0] == 133);
    // Stop rows: each returns 0 and leaves sentinels untouched.
    let mut sv = vec![sent; 4];
    let mut si = vec![sent; 2];
    let mut stp = vec![0; 32];
    stp[2] = 0;
    stp[3] = 13;
    assert_eq!(
        fill_range_buf2_slices(&(&stp)[..16], 0, 1, 1, 2, 3, 4, &mut sv, &mut si),
        0
    );
    stp[2] = 0;
    stp[3] = 8;
    stp[8] = 0;
    assert_eq!(
        fill_range_buf2_slices(&stp, 0, 1, 1, 2, 3, 4, &mut sv, &mut si),
        0
    );
    stp[8] = 0x80;
    assert_eq!(
        fill_range_buf2_slices(&stp, 0, 1, 1, 2, 3, 4, &mut sv, &mut si),
        0
    );
    stp[8] = 12;
    stp[9] = 0x81;
    stp[10] = 0x81;
    stp[11] = 0x81;
    stp[12] = 0x01;
    assert_eq!(
        fill_range_buf2_slices(&stp, 0, 1, 1, 2, 3, 4, &mut sv, &mut si),
        0
    );
    stp[8] = 12;
    stp[9] = 5;
    stp[10] = 5;
    stp[11] = 0;
    stp[12] = 1;
    stp[13] = 2;
    stp[14] = 4;
    stp[15] = 0x11;
    stp[16] = 0xff;
    stp[17] = 0xfe;
    stp[18] = 0x00;
    stp[19] = 0x12;
    stp[20] = 0xd6;
    stp[21] = 0x87;
    assert_eq!(
        fill_range_buf2_slices(&stp, 0, 1, 1, 0, 2, 3, &mut sv, &mut si),
        0
    );
    assert!(sv[0] == sent && sv[1] == sent && sv[2] == sent && sv[3] == sent);
    assert!(si[0] == sent && si[1] == sent);
    // decode_local_int2 exact need_end boundary: need_end=16, short at u=15, int8 at u=16.
    let mut ep = vec![0xee; 32];
    ep[0] = 5;
    ep[1] = 0;
    ep[2] = 1;
    ep[3] = 2;
    ep[4] = 4;
    ep[5] = 0x11;
    ep[6] = 0xff;
    ep[7] = 0xfe;
    ep[8] = 0x00;
    ep[9] = 0x12;
    ep[10] = 0xd6;
    ep[11] = 0x87;
    let mut hc = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    let mut ev0 = 0i64;
    let mut ev1 = 0i64;
    assert!(decode_local_int2(
        &ep, 20, 0, 12, 5, 2, 3, 4, &mut hc, &mut ev0, &mut ev1
    ));
    assert!(ev0 == -2 && ev1 == 1_234_567);
    let ek = hdr_cache_key(load_u64_le(&ep, 0));
    let es = hdr_cache_slot(ek);
    assert!(ek != 0 && hc.keys[es as usize] == ek && (hc.meta[es as usize] >> 40) == 16);
    ev0 = 777;
    ev1 = -888;
    assert!(decode_local_int2(
        &(&ep)[..15],
        15,
        0,
        12,
        5,
        2,
        3,
        4,
        &mut hc,
        &mut ev0,
        &mut ev1
    ));
    assert!(ev0 == -2 && ev1 == 1_234_567);
    ev0 = 777;
    ev1 = -888;
    assert!(decode_local_int2(
        &(&ep)[..16],
        16,
        0,
        12,
        5,
        2,
        3,
        4,
        &mut hc,
        &mut ev0,
        &mut ev1
    ));
    assert!(ev0 == -2 && ev1 == 1_234_567);
    // hdr_tail_matches=false corrupt tail suppresses cache fill while still decoding.
    let mut cor = vec![0xee; 24];
    cor[0] = 5;
    cor[1] = 1;
    cor[2] = 1;
    cor[3] = 0;
    cor[4] = 0;
    cor[5] = 0x11;
    cor[6] = 0xfe;
    assert!(!hdr_tail_matches(&cor, 0, 10, 5, 3, 7));
    let mut hcc = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    let ck = hdr_cache_key(load_u64_le(&cor, 0));
    let cs = hdr_cache_slot(ck);
    let mut cv0 = 777i64;
    let mut cv1 = -888i64;
    assert!(decode_local_int2(
        &cor, 24, 0, 10, 7, 0, 1, 2, &mut hcc, &mut cv0, &mut cv1
    ));
    assert!(cv0 == 17 && cv1 == -2);
    assert!(ck != 0 && hcc.keys[cs as usize] == 0 && hcc.meta[cs as usize] == 0);
    for sk in 0u64..8 {
        assert_eq!(hcc.keys[sk as usize], 0);
    }
    Ok(())
}

#[test]
fn fast_agg_singleton_rowid_range_validates_interior_sibling_child_pointers_like_scan_point()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script("CREATE TABLE sb(id INTEGER PRIMARY KEY, pad TEXT)")?;
        let _ = write_test_script(&fs_fill("sb", 80))?;
        let _ = write_test_script("UPDATE sb SET pad = hex(zeroblob(150))")?;
        let sql = "SELECT COUNT(*), SUM(id) FROM sb WHERE id = 1";
        assert_eq!(&*fs_route(sql)?, "done");
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert_eq!(&*fs_query_mode(db, true, sql)?, "1\t1\n");
            assert_eq!(&*fs_query_mode(db, false, sql)?, "1\t1\n");
        }
        let mut root: u32 = 0;
        let mut page_size: u64 = 0;
        {
            let mut p = Pager::open("/db")?;
            let s = load_schema(&mut p)?;
            let Some(ti) = s.table_index("sb") else {
                Pager::close(p);
                return Err(Error::NotFound.into());
            };
            root = s.tables[ti as usize].root;
            page_size = p.pool.geometry.size;
            Pager::close(p);
        }
        let mut file = fs::read("/db").map_err(|_| Error::Io)?;
        assert!(root >= 2);
        let rbase: u64 = (root as u64 - 1) * page_size;
        assert_eq!(file[rbase as usize], PAGE_INTERIOR_TABLE);
        let count: u64 =
            ((file[(rbase + 3) as usize] as u64) << 8) | file[(rbase + 4) as usize] as u64;
        assert!(count >= 2);
        let c1ptr: u64 =
            ((file[(rbase + 14) as usize] as u64) << 8) | file[(rbase + 15) as usize] as u64;
        let c1off: u64 = rbase + c1ptr;
        file[c1off as usize] = 0;
        file[(c1off + 1) as usize] = 0;
        file[(c1off + 2) as usize] = 0;
        file[(c1off + 3) as usize] = 1;
        fs::write("/db", &file).map_err(|_| Error::Io)?;
        for &fast in [true, false].iter() {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(matches!(fs_query_mode(db, fast, sql), Err(Error::Corrupt)));
        }
        Ok(())
    }
}

#[test]
fn fast_topk_singleton_rowid_range_matches_scan_point_on_corrupt_interior_sibling_and_leaf_extent_overlap()
-> TestResult {
    // 1. Corrupt interior sibling child pointer (c1 -> page 1): covers unbounded General and
    // IntOnly ORDER BY (deliver_flat, no fast_materialize re-seek), LIMIT 1 OFFSET 1 (no winner
    // fetched), and LIMIT 1 as control.
    {
        let _fs = MemRoot::new();

        // Include a non-rowid integer column `k` so `ORDER BY k` stays in `q.order` (IntOnly)
        // instead of folding into `q.row_order` like `ORDER BY id`.
        let _ = write_test_script("CREATE TABLE sb(id INTEGER PRIMARY KEY, k INTEGER, pad TEXT)")?;
        let _ = write_test_script(&fs_fill("sb", 80))?;
        let _ = write_test_script("UPDATE sb SET k = id, pad = hex(zeroblob(150))")?;
        let queries: Vec<Str> = vec![
            Str::lit("SELECT pad FROM sb WHERE id = 1 ORDER BY pad"),
            Str::lit("SELECT id FROM sb WHERE id = 1 ORDER BY k"),
            Str::lit("SELECT pad FROM sb WHERE id = 1 ORDER BY pad LIMIT 1 OFFSET 1"),
            Str::lit("SELECT pad FROM sb WHERE id = 1 ORDER BY pad LIMIT 1"),
        ];
        assert_eq!(&*b7_route("SELECT pad FROM sb ORDER BY pad")?, "topk");
        assert_eq!(&*b7_route("SELECT id FROM sb ORDER BY k")?, "topk");
        for q in queries.iter() {
            assert_eq!(&*b7_route(q)?, "generic");
        }
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for q in queries.iter() {
                assert_eq!(
                    &*fs_query_mode(db, true, q)?,
                    &*fs_query_mode(db, false, q)?
                );
            }
            assert_eq!(&*fs_query_mode(db, true, &queries[1])?, "1\n");
            assert_eq!(&*fs_query_mode(db, true, &queries[2])?, "");
        }
        let mut root: u32 = 0;
        let mut page_size: u64 = 0;
        {
            let mut p = Pager::open("/db")?;
            let s = load_schema(&mut p)?;
            let Some(ti) = s.table_index("sb") else {
                Pager::close(p);
                return Err(Error::NotFound.into());
            };
            root = s.tables[ti as usize].root;
            page_size = p.pool.geometry.size;
            Pager::close(p);
        }
        let mut file = fs::read("/db").map_err(|_| Error::Io)?;
        assert!(root >= 2);
        let rbase: u64 = (root as u64 - 1) * page_size;
        assert_eq!(file[rbase as usize], PAGE_INTERIOR_TABLE);
        let count: u64 =
            ((file[(rbase + 3) as usize] as u64) << 8) | file[(rbase + 4) as usize] as u64;
        assert!(count >= 2);
        let c1ptr: u64 =
            ((file[(rbase + 14) as usize] as u64) << 8) | file[(rbase + 15) as usize] as u64;
        let c1off: u64 = rbase + c1ptr;
        file[c1off as usize] = 0;
        file[(c1off + 1) as usize] = 0;
        file[(c1off + 2) as usize] = 0;
        file[(c1off + 3) as usize] = 1;
        fs::write("/db", &file).map_err(|_| Error::Io)?;
        for &fast in [true, false].iter() {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for q in queries.iter() {
                assert!(matches!(fs_query_mode(db, fast, q), Err(Error::Corrupt)));
            }
        }
    }
    // 2. Landing-leaf freeblock overlapping an unvisited sibling cell (id = 4): passes
    // page_layout's basic freeblock chain checks, yet seek_cell's extent walk rejects it.
    {
        let _fs = MemRoot::new();

        let _ = write_test_script("CREATE TABLE lf(id INTEGER PRIMARY KEY, k INTEGER, pad TEXT)")?;
        let _ = write_test_script(&fs_fill("lf", 4))?;
        let _ = write_test_script("UPDATE lf SET k = id, pad = hex(zeroblob(40))")?;
        let queries: Vec<Str> = vec![
            Str::lit("SELECT pad FROM lf WHERE id = 1 ORDER BY pad"),
            Str::lit("SELECT id FROM lf WHERE id = 1 ORDER BY k"),
            Str::lit("SELECT pad FROM lf WHERE id = 1 ORDER BY pad LIMIT 1 OFFSET 1"),
            Str::lit("SELECT pad FROM lf WHERE id = 1 ORDER BY pad LIMIT 1"),
        ];
        assert_eq!(&*b7_route("SELECT pad FROM lf ORDER BY pad")?, "topk");
        assert_eq!(&*b7_route("SELECT id FROM lf ORDER BY k")?, "topk");
        for q in queries.iter() {
            assert_eq!(&*b7_route(q)?, "generic");
        }
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for q in queries.iter() {
                assert_eq!(
                    &*fs_query_mode(db, true, q)?,
                    &*fs_query_mode(db, false, q)?
                );
            }
        }
        let mut root: u32 = 0;
        let mut page_size: u64 = 0;
        {
            let mut p = Pager::open("/db")?;
            let s = load_schema(&mut p)?;
            let Some(ti) = s.table_index("lf") else {
                Pager::close(p);
                return Err(Error::NotFound.into());
            };
            root = s.tables[ti as usize].root;
            page_size = p.pool.geometry.size;
            Pager::close(p);
        }
        let mut file = fs::read("/db").map_err(|_| Error::Io)?;
        assert!(root >= 2);
        let rbase: u64 = (root as u64 - 1) * page_size;
        assert_eq!(file[rbase as usize], PAGE_LEAF_TABLE);
        let count: u64 =
            ((file[(rbase + 3) as usize] as u64) << 8) | file[(rbase + 4) as usize] as u64;
        assert_eq!(count, 4);
        let content: u64 =
            ((file[(rbase + 5) as usize] as u64) << 8) | file[(rbase + 6) as usize] as u64;
        // Cell index 3 holds id = 4 (80-byte hex payload); plant a valid 4-byte freeblock inside it.
        let c3ptr: u64 =
            ((file[(rbase + 14) as usize] as u64) << 8) | file[(rbase + 15) as usize] as u64;
        let fb: u64 = c3ptr + 20;
        assert!(fb >= content && fb + 4 <= page_size);
        file[(rbase + 1) as usize] = ((fb >> 8) & 0xff) as u8;
        file[(rbase + 2) as usize] = (fb & 0xff) as u8;
        file[(rbase + fb) as usize] = 0;
        file[(rbase + fb + 1) as usize] = 0;
        file[(rbase + fb + 2) as usize] = 0;
        file[(rbase + fb + 3) as usize] = 4;
        assert!(page_layout(&file[rbase as usize..(rbase + page_size) as usize], 0).is_ok());
        fs::write("/db", &file).map_err(|_| Error::Io)?;
        for &fast in [true, false].iter() {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for q in queries.iter() {
                assert!(matches!(fs_query_mode(db, fast, q), Err(Error::Corrupt)));
            }
        }
        Ok(())
    }
}

#[test]
fn point_cells_fast_decodes_all_integer_serial_widths_across_the_8_byte_payload_boundary()
-> TestResult {
    let mut f1 = [PointField::Rowid; 8];
    f1[0] = PointField::Stored {
        slot: 0,
        affinity: Affinity::Integer,
    };
    let p1 = FastPoint {
        slot: 0,
        root: 2,
        table: 0,
        budget: 1024,
        count: 1,
        need: 1,
        fields: f1,
        key: PointKey::Rowid,
    };
    let mut cells: Vec<OwnedVal> = Vec::new();
    // Single-column exact-length records spanning plen = 2..=6 (< 8, page_int fallback),
    // plen = 8 (exact fast_page_int_short threshold, tail-aligned 6-byte int at off = 2),
    // and plen = 10 (8-byte int at off = 2 == plen - 8, fast_page_int8 branch).
    let single: [(&[u8], i64); 15] = [
        (b"\x02\x08", 0),
        (b"\x02\x09", 1),
        (b"\x02\x01\x80", -128),
        (b"\x02\x01\xff", -1),
        (b"\x02\x01\x7f", 127),
        (b"\x02\x02\x80\x00", -32_768),
        (b"\x02\x02\x7f\xff", 32_767),
        (b"\x02\x03\x80\x00\x00", -8_388_608),
        (b"\x02\x03\x7f\xff\xff", 8_388_607),
        (b"\x02\x04\x80\x00\x00\x00", -2_147_483_648),
        (b"\x02\x04\x7f\xff\xff\xff", 2_147_483_647),
        (b"\x02\x05\x80\x00\x00\x00\x00\x00", -140_737_488_355_328),
        (b"\x02\x05\x7f\xff\xff\xff\xff\xff", 140_737_488_355_327),
        (b"\x02\x06\x80\x00\x00\x00\x00\x00\x00\x00", i64::MIN),
        (b"\x02\x06\x7f\xff\xff\xff\xff\xff\xff\xff", i64::MAX),
    ];
    for &(rec, want) in single.iter() {
        cells.clear();
        assert!(point_cells_fast(&p1, rec, 1, &mut cells)?);
        assert_eq!(cells.len() as u64, 1);
        assert!(matches!(&cells[0], OwnedVal::Int(v) if *v == want));
    }
    // Real affinity promotion on the plen < 8 fallback (plen = 3).
    let mut fr = [PointField::Rowid; 8];
    fr[0] = PointField::Stored {
        slot: 0,
        affinity: Affinity::Real,
    };
    let pr = FastPoint {
        slot: 0,
        root: 2,
        table: 0,
        budget: 1024,
        count: 1,
        need: 1,
        fields: fr,
        key: PointKey::Rowid,
    };
    cells.clear();
    assert!(point_cells_fast(&pr, b"\x02\x01\xfc", 1, &mut cells)?);
    assert_eq!(cells.len() as u64, 1);
    assert!(matches!(&cells[0], OwnedVal::Real(r) if *r == -4.0));
    // Exact plen = 7 (below threshold) and plen = 8 (at threshold, max tail shift off = 7).
    let mut f2 = [PointField::Rowid; 8];
    f2[0] = PointField::Stored {
        slot: 0,
        affinity: Affinity::Integer,
    };
    f2[1] = PointField::Stored {
        slot: 1,
        affinity: Affinity::Integer,
    };
    let p2 = FastPoint {
        slot: 0,
        root: 2,
        table: 0,
        budget: 1024,
        count: 2,
        need: 2,
        fields: f2,
        key: PointKey::Rowid,
    };
    let rec7: &[u8] = b"\x03\x01\x03\xfe\xff\xff\xfd";
    assert_eq!(rec7.len() as u64, 7);
    cells.clear();
    assert!(point_cells_fast(&p2, rec7, 1, &mut cells)?);
    assert_eq!(cells.len() as u64, 2);
    assert!(matches!(&cells[0], OwnedVal::Int(a7) if *a7 == -2));
    assert!(matches!(&cells[1], OwnedVal::Int(b7) if *b7 == -3));
    let rec8: &[u8] = b"\x03\x04\x01\x12\x34\x56\x78\x80";
    assert_eq!(rec8.len() as u64, 8);
    cells.clear();
    assert!(point_cells_fast(&p2, rec8, 1, &mut cells)?);
    assert_eq!(cells.len() as u64, 2);
    assert!(matches!(&cells[0], OwnedVal::Int(a8) if *a8 == 0x1234_5678));
    assert!(matches!(&cells[1], OwnedVal::Int(b8) if *b8 == -128));
    // plen = 13 (base = 5): 4-byte int decoded with an 8-byte load at off = 4,
    // plus tail-aligned 3-byte (off = 8) and 2-byte with Real affinity (off = 11).
    let mut f3 = [PointField::Rowid; 8];
    f3[0] = PointField::Stored {
        slot: 0,
        affinity: Affinity::Integer,
    };
    f3[1] = PointField::Stored {
        slot: 1,
        affinity: Affinity::Integer,
    };
    f3[2] = PointField::Stored {
        slot: 2,
        affinity: Affinity::Real,
    };
    let p3 = FastPoint {
        slot: 0,
        root: 2,
        table: 0,
        budget: 1024,
        count: 3,
        need: 3,
        fields: f3,
        key: PointKey::Rowid,
    };
    let rec13: &[u8] = b"\x04\x04\x03\x02\xff\xff\xff\xec\xff\xff\xf6\xff\xfb";
    assert_eq!(rec13.len() as u64, 13);
    cells.clear();
    assert!(point_cells_fast(&p3, rec13, 1, &mut cells)?);
    assert_eq!(cells.len() as u64, 3);
    assert!(matches!(&cells[0], OwnedVal::Int(a13) if *a13 == -20));
    assert!(matches!(&cells[1], OwnedVal::Int(b13) if *b13 == -10));
    assert!(matches!(&cells[2], OwnedVal::Real(c13) if *c13 == -5.0));
    // plen = 16 (base = 8): 1-byte (off = 6) and 3-byte (off = 7) ints decoded with
    // 8-byte loads, inline 0/1, and tail-aligned 6-byte (off = 10).
    let mut f5 = [PointField::Rowid; 8];
    for i in 0..5u64 {
        f5[i as usize] = PointField::Stored {
            slot: i,
            affinity: Affinity::Integer,
        };
    }
    let p5 = FastPoint {
        slot: 0,
        root: 2,
        table: 0,
        budget: 1024,
        count: 5,
        need: 5,
        fields: f5,
        key: PointKey::Rowid,
    };
    let rec16: &[u8] = b"\x06\x01\x08\x09\x03\x05\xfb\xfe\xdc\xba\xff\xff\xff\xff\xff\xf9";
    assert_eq!(rec16.len() as u64, 16);
    cells.clear();
    assert!(point_cells_fast(&p5, rec16, 1, &mut cells)?);
    assert_eq!(cells.len() as u64, 5);
    assert!(matches!(&cells[0], OwnedVal::Int(v0) if *v0 == -5));
    assert!(matches!(&cells[1], OwnedVal::Int(v1) if *v1 == 0));
    assert!(matches!(&cells[2], OwnedVal::Int(v2) if *v2 == 1));
    assert!(matches!(&cells[3], OwnedVal::Int(v3) if *v3 == -74_566));
    assert!(matches!(&cells[4], OwnedVal::Int(v4) if *v4 == -7));
    Ok(())
}
