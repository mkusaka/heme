use super::*;

pub fn ow_open(path: &str, scratch: &str) -> Result<Database, Error> {
    let mut db = Database::open_writer(path, scratch)?;
    let res = 'try_1: {
        let _ = match db.exec(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, g TEXT, a INT, v INT, s TEXT);
             INSERT INTO t VALUES
               (1,'A',1,10,'alpha'),
               (2,'A',1,20,'Alpha'),
               (3,'A',2,30,'beta'),
               (4,'B',1,NULL,'gamma'),
               (5,'B',3,5,'delta'),
               (6,'B',3,15,'DELTA'),
               (7,NULL,1,40,NULL),
               (8,NULL,2,50,'omega');",
        ) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(())
    };
    if let Err(e) = res {
        db.close();
        return Err(e);
    }
    Ok(db)
}

pub fn ow_stmt_rows(
    db: &mut Database,
    st: &mut Statement,
    params: &[OwnedVal],
) -> Result<Str, Error> {
    st.reset(db)?;
    for i in 0..params.len() as u64 {
        st.bind((i + 1) as u32, &params[i as usize].clone())?;
    }
    let mut out = Str::new();
    let mut r: u64 = 0;
    loop {
        match st.step(db)? {
            StepResult::Row => {
                if r > 0 {
                    out.push_str(";");
                }
                let nc = st.column_count();
                for c in 0u32..nc {
                    if c > 0 {
                        out.push_str(",");
                    }
                    match st.column(c)? {
                        OwnedVal::Null => out.push_str("NULL"),
                        OwnedVal::Int(i) => out.push_str(&Str::from(format!("{i}"))),
                        OwnedVal::Real(f) => out.push_str(&Str::from(format!("{f:?}"))),
                        OwnedVal::Text(b) => {
                            out.push_str(&bytes_to_str(b).unwrap_or_else(|_| Str::lit("?")))
                        }
                        OwnedVal::Blob(_) => out.push_str("BLOB"),
                    }
                }
                r += 1;
            }
            StepResult::Done => break,
        }
    }
    Ok(out)
}

#[test]
fn over_count_pagination_empty_table_from_less_and_aggregates() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = ow_open("/ow1.db", "/ow1_s")?;
        let result: Result<_, AnyError> = (|| {
            // Q1: paginated COUNT(*) OVER ()
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, v, COUNT(*) OVER () FROM t ORDER BY id DESC LIMIT 3 OFFSET 2"
                ),
                "6,15,8;5,5,8;4,NULL,8"
            );
            // Q2: offset near end preserves full total
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER () FROM t ORDER BY id LIMIT 2 OFFSET 6"
                ),
                "7,8;8,8"
            );
            // Unordered OFFSET must not drop rows before COUNT(*) OVER ()
            assert_eq!(
                &*tp_rows(&mut db, "SELECT COUNT(*) OVER () FROM t LIMIT 1 OFFSET 7"),
                "8"
            );
            // LIMIT 0 returns empty
            assert_eq!(
                &*tp_rows(&mut db, "SELECT id, COUNT(*) OVER () FROM t LIMIT 0"),
                ""
            );
            // Empty input: plain window -> 0 rows; aggregate + window -> 1 row
            assert_eq!(
                &*tp_rows(&mut db, "SELECT COUNT(*) OVER () FROM t WHERE 0"),
                ""
            );
            assert_eq!(
                &*tp_rows(&mut db, "SELECT SUM(v), COUNT(*) OVER () FROM t WHERE 0"),
                "NULL,1"
            );
            // FROM-less SELECT
            assert_eq!(
                &*tp_rows(&mut db, "SELECT COUNT(*) OVER (), ROW_NUMBER() OVER ()"),
                "1,1"
            );
            assert_eq!(&*tp_rows(&mut db, "SELECT COUNT(*) OVER () WHERE 0"), "");
            // Q3: all aggregate functions over empty OVER ()
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER (), COUNT() OVER (), COUNT(v) OVER (), SUM(v) OVER (), TOTAL(v) OVER (), ROUND(AVG(v) OVER (), 6), MIN(v) OVER (), MAX(v) OVER () FROM t ORDER BY id LIMIT 1"
                ),
                "1,8,8,7,170,170.0,24.285714,5,50"
            );
            // Q4: partitioned aggregates including NULL partition
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, g, COUNT(*) OVER (PARTITION BY g), COUNT(v) OVER (PARTITION BY g), SUM(v) OVER (PARTITION BY g), MIN(v) OVER (PARTITION BY g), MAX(v) OVER (PARTITION BY g) FROM t ORDER BY id"
                ),
                "1,A,3,3,60,10,30;2,A,3,3,60,10,30;3,A,3,3,60,10,30;4,B,3,2,20,5,15;5,B,3,2,20,5,15;6,B,3,2,20,5,15;7,NULL,2,2,90,40,50;8,NULL,2,2,90,40,50"
            );
            // Q5: group_concat and string_agg over windows
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, GROUP_CONCAT(s, '|') OVER (PARTITION BY g ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW), STRING_AGG(s, '-') OVER (PARTITION BY g ORDER BY id) FROM t ORDER BY id"
                ),
                "1,alpha,alpha;2,alpha|Alpha,alpha-Alpha;3,alpha|Alpha|beta,alpha-Alpha-beta;4,gamma,gamma;5,gamma|delta,gamma-delta;6,gamma|delta|DELTA,gamma-delta-DELTA;7,NULL,NULL;8,omega,omega"
            );
            // Q6: FILTER (WHERE ...) on window aggregates
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) FILTER (WHERE v >= 20) OVER (), SUM(v) FILTER (WHERE v >= 20) OVER (PARTITION BY g ORDER BY a, id), SUM(v) FILTER (WHERE v > 999) OVER () FROM t ORDER BY id"
                ),
                "1,4,NULL,NULL;2,4,20,NULL;3,4,50,NULL;4,4,NULL,NULL;5,4,NULL,NULL;6,4,NULL,NULL;7,4,40,NULL;8,4,90,NULL"
            );
            // TOTAL on empty filtered frame returns Real(0.0)
            let rs_tot =
                db.query("SELECT TOTAL(v) FILTER (WHERE v > 999) OVER () FROM t LIMIT 1")?;
            assert!(matches!(&rs_tot.rows[0].vals[0], OwnedVal::Real(r) if *r == 0.0));
            // Expressions combining window functions
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER () + ROW_NUMBER() OVER (ORDER BY id) FROM t WHERE id <= 3 ORDER BY id"
                ),
                "1,4;2,5;3,6"
            );
            // OVER and WINDOW remain valid unquoted aliases when not introducing a clause
            assert_eq!(&*tp_rows(&mut db, "SELECT 1 OVER FROM t LIMIT 1"), "1");
            assert_eq!(&*tp_rows(&mut db, "SELECT COUNT(*) OVER FROM t"), "8");
            assert_eq!(&*tp_rows(&mut db, "SELECT COUNT(*) OVER, 2 FROM t"), "8,2");
            assert_eq!(&*tp_rows(&mut db, "SELECT 1 WINDOW FROM t LIMIT 1"), "1");
            assert_eq!(&*tp_rows(&mut db, "SELECT 1 WINDOW"), "1");
            // SUM integer overflow inside a window aggregate
            let _ = db.exec(
                "CREATE TABLE ovs(x INT); INSERT INTO ovs VALUES (9223372036854775807),(1);",
            )?;
            assert!(matches!(
                db.query("SELECT SUM(x) OVER () FROM ovs"),
                Err(Error::IntegerOverflow)
            ));
            assert!(matches!(
                db.query("SELECT SUM(x) OVER (ORDER BY rowid ROWS UNBOUNDED PRECEDING) FROM ovs"),
                Err(Error::IntegerOverflow)
            ));
            Ok(())
        })();
        db.close();
        result
    }
}

#[test]
fn over_ranking_ntile_lag_lead_and_first_last_nth_value() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = ow_open("/ow2.db", "/ow2_s")?;
        let result: Result<_, AnyError> = (|| {
            // Q7: unique order
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER w, RANK() OVER w, DENSE_RANK() OVER w, ROUND(PERCENT_RANK() OVER w, 4), ROUND(CUME_DIST() OVER w, 4) FROM t WINDOW w AS (PARTITION BY g ORDER BY a, id) ORDER BY id"
                ),
                "1,1,1,1,0.0,0.3333;2,2,2,2,0.5,0.6667;3,3,3,3,1.0,1.0;4,1,1,1,0.0,0.3333;5,2,2,2,0.5,0.6667;6,3,3,3,1.0,1.0;7,1,1,1,0.0,0.5;8,2,2,2,1.0,1.0"
            );
            // Q8: ranking with ties + 1-row percent_rank
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER (PARTITION BY g ORDER BY a, id), RANK() OVER (PARTITION BY g ORDER BY a), DENSE_RANK() OVER (PARTITION BY g ORDER BY a), ROUND(PERCENT_RANK() OVER (PARTITION BY g ORDER BY a), 4), ROUND(CUME_DIST() OVER (PARTITION BY g ORDER BY a), 4) FROM t ORDER BY id"
                ),
                "1,1,1,1,0.0,0.6667;2,2,1,1,0.0,0.6667;3,3,3,2,1.0,1.0;4,1,1,1,0.0,0.3333;5,2,2,2,0.5,1.0;6,3,2,2,0.5,1.0;7,1,1,1,0.0,0.5;8,2,2,2,1.0,1.0"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT PERCENT_RANK() OVER (ORDER BY id), CUME_DIST() OVER (ORDER BY id) FROM t WHERE id = 1"
                ),
                "0.0,1.0"
            );
            // ORDER BY 1 inside OVER is a constant, not a select-list ordinal
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT RANK() OVER (ORDER BY 1) FROM t WHERE id <= 3"
                ),
                "1;1;1"
            );
            // Q9: ntile
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, NTILE(1) OVER o, NTILE(2) OVER o, NTILE(3) OVER o, NTILE(5) OVER o, NTILE(20) OVER o, NTILE(1.9) OVER o, NTILE('3') OVER o, NTILE('2abc') OVER o FROM t WINDOW o AS (ORDER BY id) ORDER BY id"
                ),
                "1,1,1,1,1,1,1,1,1;2,1,1,1,1,2,1,1,1;3,1,1,1,2,3,1,1,1;4,1,1,2,2,4,1,2,1;5,1,2,2,3,5,1,2,2;6,1,2,2,3,6,1,2,2;7,1,2,3,4,7,1,3,2;8,1,2,3,5,8,1,3,2"
            );
            // ntile evaluates its argument on the first row of the partition and handles i64::MAX
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT NTILE(id) OVER (ORDER BY id) FROM t WHERE id <= 3"
                ),
                "1;1;1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT NTILE(9223372036854775807) OVER (ORDER BY id) FROM t WHERE id <= 3"
                ),
                "1;2;3"
            );
            // Q10: lag/lead
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, LAG(v) OVER o, LAG(v, 2) OVER o, LAG(v, 2, -1) OVER o, LEAD(v) OVER o, LEAD(v, 2, -2) OVER o, LAG(v, 0, -3) OVER o, LAG(v, -1, -4) OVER o, LEAD(v, -1, -5) OVER o FROM t WINDOW o AS (PARTITION BY g ORDER BY id) ORDER BY id"
                ),
                "1,NULL,NULL,-1,20,30,10,20,-5;2,10,NULL,-1,30,-2,20,30,10;3,20,10,10,NULL,-2,30,-4,20;4,NULL,NULL,-1,5,15,NULL,5,-5;5,NULL,NULL,-1,15,-2,5,15,NULL;6,5,NULL,NULL,NULL,-2,15,-4,5;7,NULL,NULL,-1,50,-2,40,50,-5;8,40,NULL,-1,NULL,-2,50,-4,40"
            );
            // Q11: lag weird offsets + eager default evaluation
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, LAG(v, 1.0, 99) OVER o, LAG(v, 1.5, 99) OVER o, LAG(v, '1', 99) OVER o, LAG(v, '1.5', 99) OVER o, LAG(v, 'abc', 99) OVER o, LAG(v, NULL, 99) OVER o, LAG(v, 9223372036854775807, 99) OVER o, LAG(v, -9223372036854775808, 99) OVER o FROM t WHERE id <= 3 WINDOW o AS (ORDER BY id) ORDER BY id"
                ),
                "1,99,99,99,99,10,99,99,99;2,10,99,10,99,20,99,99,99;3,20,99,20,99,30,99,99,99"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, LAG(v, 1, id * 100) OVER (ORDER BY id) FROM t WHERE id <= 3"
                ),
                "1,100;2,10;3,20"
            );
            assert!(matches!(
                db.query("SELECT LAG(ABS(-9223372036854775808), 10, 42) OVER (ORDER BY id) FROM t"),
                Err(Error::IntegerOverflow)
            ));
            assert!(matches!(
                db.query("SELECT LAG(1, 0, ABS(-9223372036854775808)) OVER (ORDER BY id) FROM t"),
                Err(Error::IntegerOverflow)
            ));
            // Q12: first_value, last_value, nth_value
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, FIRST_VALUE(v) OVER d, LAST_VALUE(v) OVER d, NTH_VALUE(v, 2) OVER d, LAST_VALUE(v) OVER f, NTH_VALUE(v, 2) OVER f, NTH_VALUE(v, 9223372036854775807) OVER f FROM t WINDOW d AS (PARTITION BY g ORDER BY a), f AS (PARTITION BY g ORDER BY a, id ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) ORDER BY id"
                ),
                "1,10,20,20,30,20,NULL;2,10,20,20,30,20,NULL;3,10,30,20,30,20,NULL;4,NULL,NULL,NULL,15,5,NULL;5,NULL,15,5,15,5,NULL;6,NULL,15,5,15,5,NULL;7,40,40,NULL,50,50,NULL;8,40,50,50,50,50,NULL"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT NTH_VALUE(v, 2.0) OVER o, NTH_VALUE(v, '2') OVER o FROM t WHERE id <= 2 WINDOW o AS (ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING)"
                ),
                "20,20;20,20"
            );
            Ok(())
        })();
        db.close();
        result
    }
}

#[test]
fn over_rows_groups_range_mixed_types_desc_nulls_i64_bounds_and_exclude() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = ow_open("/ow3.db", "/ow3_s")?;
        let result: Result<_, AnyError> = (|| {
            // Q13: ROWS frames
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, SUM(v) OVER (ORDER BY id ROWS 1 PRECEDING), SUM(v) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING), SUM(v) OVER (ORDER BY id ROWS BETWEEN 2 PRECEDING AND 1 PRECEDING), SUM(v) OVER (ORDER BY id ROWS BETWEEN 1 FOLLOWING AND 2 FOLLOWING), SUM(v) OVER (ORDER BY id ROWS BETWEEN CURRENT ROW AND CURRENT ROW), SUM(v) OVER (ORDER BY id ROWS BETWEEN 2 FOLLOWING AND 1 FOLLOWING) FROM t ORDER BY id"
                ),
                "1,10,30,NULL,50,10,NULL;2,30,60,10,30,20,NULL;3,50,50,30,5,30,NULL;4,30,35,50,20,NULL,NULL;5,5,20,30,55,5,NULL;6,20,60,5,90,15,NULL;7,55,105,20,50,40,NULL;8,90,90,55,NULL,50,NULL"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT SUM(v) OVER (ORDER BY id ROWS 1.0 PRECEDING), SUM(v) OVER (ORDER BY id ROWS '1' PRECEDING), SUM(v) OVER (ORDER BY id ROWS 1+1 PRECEDING) FROM t WHERE id <= 3 ORDER BY id"
                ),
                "10,10,10;30,30,30;50,50,60"
            );
            // Q14: GROUPS frames (with and without ORDER BY)
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, a, SUM(v) OVER (ORDER BY a GROUPS BETWEEN 1 PRECEDING AND 1 FOLLOWING), COUNT(*) OVER (ORDER BY a GROUPS BETWEEN 1 PRECEDING AND 1 PRECEDING), COUNT(*) OVER (ORDER BY a GROUPS BETWEEN 1 FOLLOWING AND 2 FOLLOWING), COUNT(*) OVER (GROUPS UNBOUNDED PRECEDING) FROM t ORDER BY id"
                ),
                "1,1,150,0,4,8;2,1,150,0,4,8;3,2,170,4,2,8;4,1,150,0,4,8;5,3,100,2,0,8;6,3,100,2,0,8;7,1,150,0,4,8;8,2,170,4,2,8"
            );
            // Q15: EXCLUDE modes
            let _ = db.exec("CREATE TABLE ex(id INT, k INT, v INT); INSERT INTO ex VALUES (1,1,10),(2,1,20),(3,2,30),(4,3,40),(5,3,50);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, SUM(v) OVER (ORDER BY k, id ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING EXCLUDE NO OTHERS), SUM(v) OVER (ORDER BY k, id ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING EXCLUDE CURRENT ROW), SUM(v) OVER (ORDER BY k RANGE BETWEEN 1 PRECEDING AND 1 FOLLOWING EXCLUDE GROUP), SUM(v) OVER (ORDER BY k RANGE BETWEEN 1 PRECEDING AND 1 FOLLOWING EXCLUDE TIES), FIRST_VALUE(v) OVER (ORDER BY k RANGE BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING EXCLUDE GROUP), LAST_VALUE(v) OVER (ORDER BY k RANGE BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING EXCLUDE TIES), NTH_VALUE(v, 2) OVER (ORDER BY k RANGE BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING EXCLUDE CURRENT ROW), COUNT(*) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING EXCLUDE GROUP), COUNT(*) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING EXCLUDE TIES) FROM ex ORDER BY id"
                ),
                "1,30,20,30,40,30,50,30,0,1;2,60,40,30,50,30,50,30,0,1;3,90,60,120,150,10,50,20,0,1;4,120,80,30,70,10,40,20,0,1;5,90,40,30,80,10,50,20,0,1"
            );
            // RANGE on mixed NULL / Int / Real / Text / Blob (ASC & DESC)
            let _ = db.exec("CREATE TABLE m(v); INSERT INTO m VALUES (NULL),(NULL),(1),(1.5),(2),(5),('a'),('b'),(x'01'),(x'01');")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v RANGE BETWEEN 1 PRECEDING AND 1 FOLLOWING) FROM m ORDER BY rowid"
                ),
                "2;2;3;3;3;1;1;1;2;2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v DESC RANGE BETWEEN 1 PRECEDING AND 1 FOLLOWING) FROM m ORDER BY rowid"
                ),
                "2;2;3;3;3;1;1;1;2;2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v RANGE BETWEEN 0 PRECEDING AND 0 FOLLOWING) FROM m ORDER BY rowid"
                ),
                "2;2;1;1;1;1;1;1;2;2"
            );
            // RANGE with NULL and non-numeric + NULLS LAST + DESC
            let _ =
                db.exec("CREATE TABLE n(id INT, v); INSERT INTO n VALUES (1,NULL),(2,1),(3,2);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER (ORDER BY v RANGE BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING), COUNT(*) OVER (ORDER BY v RANGE BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) FROM n ORDER BY id"
                ),
                "1,1,3;2,1,1;3,2,0"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER (ORDER BY v NULLS LAST RANGE BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING), COUNT(*) OVER (ORDER BY v NULLS LAST RANGE BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) FROM n ORDER BY id"
                ),
                "1,3,1;2,0,2;3,1,1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER (ORDER BY v DESC RANGE BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING), COUNT(*) OVER (ORDER BY v DESC RANGE BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) FROM n ORDER BY id"
                ),
                "1,3,1;2,1,1;3,0,2"
            );
            let _ = db.exec(
                "CREATE TABLE mx(id INT, v); INSERT INTO mx VALUES (1,NULL),(2,1),(3,'a');",
            )?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER (ORDER BY v RANGE BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING), COUNT(*) OVER (ORDER BY v RANGE BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING), COUNT(*) OVER (ORDER BY v RANGE BETWEEN 1 PRECEDING AND 1 FOLLOWING) FROM mx ORDER BY id"
                ),
                "1,1,3,1;2,1,1,1;3,3,1,1"
            );
            // Boundary i64::MIN / i64::MAX / fractional RANGE arithmetic (SQLite OP_Add / OP_Subtract parity)
            let _ = db.exec("CREATE TABLE ov(v); INSERT INTO ov VALUES (-9223372036854775808),(9223372036854775807),(0);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT v, COUNT(*) OVER (ORDER BY v RANGE BETWEEN 10 PRECEDING AND 10 FOLLOWING) FROM ov ORDER BY v"
                ),
                "-9223372036854775808,1;0,1;9223372036854775807,1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT v, COUNT(*) OVER (ORDER BY v RANGE BETWEEN 9223372036854775807 PRECEDING AND 9223372036854775807 FOLLOWING) FROM ov ORDER BY v"
                ),
                "-9223372036854775808,1;0,2;9223372036854775807,2"
            );
            let _ = db.exec("CREATE TABLE big(id INT, v); INSERT INTO big VALUES (1,9223372036854775806),(2,9223372036854775807),(3,1e20);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER (ORDER BY v RANGE BETWEEN 1 PRECEDING AND 1 FOLLOWING), COUNT(*) OVER (ORDER BY v RANGE BETWEEN 1.5 PRECEDING AND 1.5 FOLLOWING) FROM big ORDER BY id"
                ),
                "1,2,2;2,2,2;3,1,1"
            );
            // Q16: COLLATE + NULLS FIRST / LAST
            let _ = db.exec("CREATE TABLE cn(id INT, s TEXT); INSERT INTO cn VALUES (1,'a'),(2,'A'),(3,'b'),(4,NULL),(5,'B');")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER (PARTITION BY s COLLATE NOCASE), RANK() OVER (ORDER BY s COLLATE NOCASE), RANK() OVER (ORDER BY s COLLATE NOCASE DESC NULLS FIRST), RANK() OVER (ORDER BY s COLLATE NOCASE ASC NULLS LAST) FROM cn ORDER BY id"
                ),
                "1,2,2,4,1;2,2,2,4,1;3,2,4,2,3;4,1,1,1,5;5,2,4,2,3"
            );
            // Frame-independent function ignores runtime offset value
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT ROW_NUMBER() OVER (ORDER BY id ROWS -1 PRECEDING) FROM t ORDER BY id LIMIT 1"
                ),
                "1"
            );
            Ok(())
        })();
        db.close();
        result
    }
}

#[test]
fn over_window_inheritance_group_by_having_distinct_join_cte_view_union_prepared_and_fts5()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = ow_open("/ow4.db", "/ow4_s")?;
        let result: Result<_, AnyError> = (|| {
            // WINDOW inheritance + quoted/case-insensitive names + bare OVER w with frame
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, SUM(v) OVER w1, SUM(v) OVER (W2 ORDER BY id), SUM(v) OVER (w3 ROWS 1 PRECEDING), SUM(v) OVER \"wf\" FROM t WHERE id <= 3 WINDOW w2 AS (PARTITION BY g), w1 AS (w2), w3 AS (w2 ORDER BY id), \"wf\" AS (ORDER BY id ROWS 1 PRECEDING) ORDER BY id"
                ),
                "1,60,10,10,10;2,60,30,30,30;3,60,60,50,50"
            );
            // Unused WINDOW clause
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id FROM t WHERE id = 1 WINDOW w AS (ORDER BY SUM(v))"
                ),
                "1"
            );
            // Q17: GROUP BY + HAVING + window over aggregates
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT g, COUNT(*), SUM(v), SUM(SUM(v)) OVER (ORDER BY g), RANK() OVER (ORDER BY SUM(v) DESC NULLS LAST) FROM t GROUP BY g HAVING COUNT(*) >= 2 ORDER BY g"
                ),
                "NULL,2,90,90,1;A,3,60,150,2;B,3,20,170,3"
            );
            // DISTINCT runs after windowing
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT DISTINCT COUNT(*) OVER (PARTITION BY g) FROM t ORDER BY 1"
                ),
                "2;3"
            );
            // ORDER BY inline window expr not in SELECT list, by alias, by ordinal, and with alias inside ORDER BY OVER
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id FROM t ORDER BY ROW_NUMBER() OVER (ORDER BY v DESC NULLS LAST, id ASC) LIMIT 4"
                ),
                "8;7;3;2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER (ORDER BY id DESC) AS rn FROM t WHERE id <= 3 ORDER BY rn"
                ),
                "3,1;2,2;1,3"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id AS k FROM t WHERE id <= 3 ORDER BY ROW_NUMBER() OVER (ORDER BY k DESC)"
                ),
                "3;2;1"
            );
            // CTE (top-1 per partition) + derived table + CREATE VIEW + UNION ALL + INSERT ... SELECT
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "WITH r AS (SELECT id, g, ROW_NUMBER() OVER (PARTITION BY g ORDER BY v DESC NULLS LAST, id) AS rn FROM t) SELECT id, g FROM r WHERE rn = 1 ORDER BY id"
                ),
                "3,A;6,B;8,NULL"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id FROM (SELECT id, ROW_NUMBER() OVER (ORDER BY id DESC) AS rn FROM t) WHERE rn = 2"
                ),
                "7"
            );
            let _ = db.exec("CREATE VIEW vw AS SELECT id, COUNT(*) OVER () AS tot, ROW_NUMBER() OVER w AS rn FROM t WINDOW w AS (ORDER BY id);")?;
            assert_eq!(
                &*tp_rows(&mut db, "SELECT id, tot, rn FROM vw ORDER BY id LIMIT 2"),
                "1,8,1;2,8,2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER w FROM t WHERE id <= 2 WINDOW w AS (ORDER BY id) UNION ALL SELECT id, 99 FROM t WHERE id = 8 ORDER BY 1"
                ),
                "1,1;2,2;8,99"
            );
            let _ = db.exec("CREATE TABLE dst(id INT, rn INT); INSERT INTO dst SELECT id, ROW_NUMBER() OVER (ORDER BY id DESC) FROM t WHERE id <= 3;")?;
            assert_eq!(
                &*tp_rows(&mut db, "SELECT id, rn FROM dst ORDER BY id"),
                "1,3;2,2;3,1"
            );
            // JOIN (INNER and LEFT JOIN)
            let _ = db.exec("CREATE TABLE lbl(g TEXT, tag TEXT); INSERT INTO lbl VALUES ('A','team-a'),('B','team-b');")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT t.id, lbl.tag, COUNT(*) OVER (PARTITION BY lbl.tag) FROM t LEFT JOIN lbl ON lbl.g = t.g ORDER BY t.id LIMIT 4"
                ),
                "1,team-a,3;2,team-a,3;3,team-a,3;4,team-b,3"
            );
            // Scalar subquery + EXISTS with window (including correlated projection window subquery)
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT EXISTS (SELECT COUNT(*) OVER () FROM t WHERE id = 1), EXISTS (SELECT COUNT(*) OVER () FROM t WHERE 0)"
                ),
                "1,0"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT g, (SELECT SUM(v) OVER () FROM t LIMIT 1) FROM lbl ORDER BY g"
                ),
                "A,170;B,170"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT g, (SELECT SUM(v) OVER () FROM t t2 WHERE t2.g = lbl.g LIMIT 1) FROM lbl ORDER BY g"
                ),
                "A,60;B,20"
            );
            // WINDOW without name AS ( remains a valid unquoted table alias (matches SQLite)
            assert_eq!(&*tp_rows(&mut db, "SELECT COUNT(*) FROM t WINDOW"), "8");
            // Prepared statement reused across changing bound parameters
            let mut st = db.prepare("SELECT id, SUM(v) OVER (ORDER BY id ROWS ?1 PRECEDING), COUNT(*) FILTER (WHERE v >= ?2) OVER () FROM t ORDER BY id LIMIT ?3 OFFSET ?4")?;
            let r_st = 'try_2: {
                assert_eq!(
                    &*(match ow_stmt_rows(
                        &mut db,
                        &mut st,
                        &[
                            OwnedVal::Int(0),
                            OwnedVal::Int(30),
                            OwnedVal::Int(2),
                            OwnedVal::Int(0)
                        ]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }),
                    "1,10,3;2,20,3"
                );
                assert_eq!(
                    &*(match ow_stmt_rows(
                        &mut db,
                        &mut st,
                        &[
                            OwnedVal::Int(2),
                            OwnedVal::Int(40),
                            OwnedVal::Int(2),
                            OwnedVal::Int(1)
                        ]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }),
                    "2,30,2;3,60,2"
                );
                Ok(())
            };
            checked_finish(st, &mut db)?;
            if let Err(e) = r_st {
                return Err(e.into());
            }
            // TSV output path via run_statements
            let mut tsv = Output {
                buf: Bytes::new(),
                destination: Destination::Tsv,
                cells: Vec::new(),
                returning: spool_new(),
                scratch: Str::new(),
                spill: None,
                spilled: 0,
                sent: 0,
                sealed: 0,
                last_size: 0,
                repeats: Vec::new(),
            };
            let _ = run_statements(
                &mut db.session,
                "SELECT id, COUNT(*) OVER () FROM t WHERE id <= 2 ORDER BY id",
                false,
                &mut tsv,
            )?;
            assert!(&tsv.buf == b"1\t2\n2\t2\n");
            // External-content FTS5 single-scan pagination (notes schema)
            fts_t_init_notes(&mut db)?;
            let _ = db.exec("INSERT INTO notes(created_ms, draft_text, body_text, source_tag, author_name, read_ms, index_ms, word_count) VALUES
               (100, 'alpha one', 'alpha one', 'org.example.notes', 'm', 10, 5, 2),
               (200, 'beta two', 'beta two', 'org.example.notes', 'm', 10, 5, 2),
               (300, 'alpha three', 'alpha three', 'org.example.notes', 'm', 10, 5, 2),
               (400, 'alpha four', 'alpha four', 'org.example.notes', 'm', 10, 5, 2),
               (500, 'alpha five', 'alpha five', 'org.example.notes', 'm', 10, 5, 2);")?;
            let mut st_fts = db.prepare("SELECT t.id, t.body_text, COUNT(*) OVER () AS total FROM notes t JOIN notes_fts f ON f.rowid = t.id WHERE notes_fts MATCH ?1 ORDER BY t.id DESC LIMIT ?2 OFFSET ?3")?;
            let r_fts = 'try_3: {
                assert_eq!(
                    &*(match ow_stmt_rows(
                        &mut db,
                        &mut st_fts,
                        &[OwnedVal::text("alpha"), OwnedVal::Int(2), OwnedVal::Int(0)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }),
                    "5,alpha five,4;4,alpha four,4"
                );
                assert_eq!(
                    &*(match ow_stmt_rows(
                        &mut db,
                        &mut st_fts,
                        &[OwnedVal::text("alpha"), OwnedVal::Int(2), OwnedVal::Int(2)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }),
                    "3,alpha three,4;1,alpha one,4"
                );
                assert_eq!(
                    &*(match ow_stmt_rows(
                        &mut db,
                        &mut st_fts,
                        &[OwnedVal::text("alpha"), OwnedVal::Int(2), OwnedVal::Int(4)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }),
                    ""
                );
                assert_eq!(
                    &*(match ow_stmt_rows(
                        &mut db,
                        &mut st_fts,
                        &[OwnedVal::text("beta"), OwnedVal::Int(2), OwnedVal::Int(0)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }),
                    "2,beta two,1"
                );
                Ok(())
            };
            checked_finish(st_fts, &mut db)?;
            if let Err(e) = r_fts {
                return Err(e.into());
            }
            // Direct FTS5 query must bypass rowid_slice pushdown so COUNT(*) OVER () sees all 4 matches
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT rowid, COUNT(*) OVER () FROM notes_fts WHERE notes_fts MATCH 'alpha' ORDER BY rowid DESC LIMIT 2 OFFSET 1"
                ),
                "4,4;3,4"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT rowid, body_text, COUNT(*) OVER () FROM notes_fts WHERE notes_fts MATCH 'alpha' ORDER BY rowid ASC LIMIT 1"
                ),
                "1,alpha one,4"
            );
            Ok(())
        })();
        db.close();
        result
    }
}

#[test]
fn over_syntax_validation_inheritance_scope_and_runtime_offset_errors() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = ow_open("/ow5.db", "/ow5_s")?;
        let result: Result<_, AnyError> = (|| {
            // Runtime bad frame offsets are skipped when 0 rows survive or LIMIT 0
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT SUM(v) OVER (ORDER BY id ROWS -1 PRECEDING) FROM t WHERE 0"
                ),
                ""
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT SUM(v) OVER (ORDER BY id ROWS -1 PRECEDING) FROM t LIMIT 0"
                ),
                ""
            );
            // Runtime invalid ntile / nth_value / frame offsets
            let bad_sql: &[Str] = &[
                Str::lit("SELECT ROW_NUMBER() FROM t"),
                Str::lit("SELECT ROW_NUMBER(1) OVER () FROM t"),
                Str::lit("SELECT NTILE() OVER () FROM t"),
                Str::lit("SELECT LAG() OVER () FROM t"),
                Str::lit("SELECT LAG(v, 1, 0, 0) OVER () FROM t"),
                Str::lit("SELECT NTH_VALUE(v) OVER () FROM t"),
                Str::lit("SELECT ROW_NUMBER() FILTER (WHERE a > 0) OVER () FROM t"),
                Str::lit("SELECT COUNT(DISTINCT a) OVER () FROM t"),
                Str::lit("SELECT ABS(a) OVER () FROM t"),
                Str::lit("SELECT CAST(a AS INT) OVER () FROM t"),
                Str::lit("SELECT MIN(a, v) OVER () FROM t"),
                Str::lit("SELECT COUNT(*) OVER 'w' FROM t WINDOW w AS ()"),
                Str::lit("SELECT COUNT(*) OVER missing FROM t"),
                Str::lit("SELECT COUNT(*) OVER (missing) FROM t"),
                Str::lit("SELECT SUM(v) OVER w FROM t WINDOW w AS (), W AS ()"),
                Str::lit("SELECT SUM(v) OVER w1 FROM t WINDOW w1 AS (w2), w2 AS (w1)"),
                Str::lit(
                    "SELECT SUM(v) OVER (w) FROM t WINDOW w AS (ORDER BY id ROWS UNBOUNDED PRECEDING)",
                ),
                Str::lit("SELECT SUM(v) OVER (w PARTITION BY g) FROM t WINDOW w AS ()"),
                Str::lit("SELECT SUM(v) OVER (w ORDER BY v) FROM t WINDOW w AS (ORDER BY a)"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY a, id RANGE 1 PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (RANGE 1 PRECEDING) FROM t"),
                Str::lit(
                    "SELECT SUM(v) OVER (w RANGE 1 PRECEDING) FROM t WINDOW w AS (ORDER BY a, id)",
                ),
                Str::lit("SELECT SUM(v) OVER (ROWS UNBOUNDED FOLLOWING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ROWS 1 FOLLOWING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ROWS BETWEEN CURRENT ROW AND 1 PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ROWS BETWEEN 1 FOLLOWING AND CURRENT ROW) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ROWS BETWEEN 1 FOLLOWING AND 2 PRECEDING) FROM t"),
                Str::lit(
                    "SELECT SUM(v) OVER (ROWS BETWEEN UNBOUNDED FOLLOWING AND UNBOUNDED FOLLOWING) FROM t",
                ),
                Str::lit(
                    "SELECT SUM(v) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED PRECEDING) FROM t",
                ),
                Str::lit("SELECT a WINDOW w AS () FROM t"),
                Str::lit("SELECT a FROM t WINDOW w"),
                Str::lit("SELECT a FROM t WINDOW w AS"),
                Str::lit("SELECT a FROM t WINDOW w AS ("),
                Str::lit("SELECT a FROM t WHERE ROW_NUMBER() OVER () = 1"),
                Str::lit("SELECT a FROM t GROUP BY ROW_NUMBER() OVER ()"),
                Str::lit("SELECT a FROM t GROUP BY a HAVING COUNT(*) OVER () > 0"),
                Str::lit("SELECT a, ROW_NUMBER() OVER (ORDER BY a) AS rn FROM t WHERE rn = 1"),
                Str::lit("SELECT a FROM t LIMIT COUNT(*) OVER ()"),
                Str::lit("SELECT SUM(COUNT(*) OVER ()) FROM t"),
                Str::lit("SELECT SUM(SUM(v) OVER ()) OVER () FROM t"),
                Str::lit("SELECT ROW_NUMBER() OVER (PARTITION BY ROW_NUMBER() OVER ()) FROM t"),
                Str::lit("SELECT ROW_NUMBER() OVER (ORDER BY ROW_NUMBER() OVER ()) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id ROWS COUNT(*) PRECEDING) FROM t"),
                Str::lit("SELECT NTILE(NULL) OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTILE(0) OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTILE(-1) OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTILE(0.5) OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTILE('abc') OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTILE(x'02') OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTH_VALUE(v, NULL) OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTH_VALUE(v, 0) OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTH_VALUE(v, -1) OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTH_VALUE(v, 1.9) OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT NTH_VALUE(v, '2abc') OVER (ORDER BY id) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id ROWS NULL PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id ROWS -1 PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id ROWS 1.5 PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id ROWS '1abc' PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id ROWS 'abc' PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id ROWS a PRECEDING) FROM t"),
                Str::lit(
                    "SELECT SUM(v) OVER (ORDER BY id ROWS 99999999999999999999999 PRECEDING) FROM t",
                ),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id GROUPS 1.5 PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id RANGE NULL PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id RANGE -1 PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id RANGE 'abc' PRECEDING) FROM t"),
                Str::lit("SELECT SUM(v) OVER (ORDER BY id RANGE '1.5abc' PRECEDING) FROM t"),
            ];
            for sql in bad_sql.iter() {
                assert_eq!(&*tp_rows(&mut db, sql), "ERR:Sql");
            }
            // SELECT aliases are not visible inside OVER or WINDOW
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT a AS k, ROW_NUMBER() OVER (ORDER BY k) FROM t"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT a AS k, ROW_NUMBER() OVER w FROM t WINDOW w AS (ORDER BY k)"
                ),
                "ERR:NotFound"
            );
            // VALUES with OVER matches aggregates (Unsupported)
            assert_eq!(
                &*tp_rows(&mut db, "VALUES (COUNT(*) OVER ())"),
                "ERR:Unsupported"
            );
            // Non-SELECT contexts reject OVER (UPDATE, generated column)
            assert!(matches!(
                db.exec("UPDATE t SET v = ROW_NUMBER() OVER ()"),
                Err(_)
            ));
            assert!(matches!(
                db.exec(
                    "CREATE TABLE badg(x INT, y INT GENERATED ALWAYS AS (COUNT(*) OVER ()) STORED)"
                ),
                Err(_)
            ));
            Ok(())
        })();
        db.close();
        result
    }
}

#[test]
fn over_groups_0_without_order_by_range_parity_names_aliases_collate_offsets_eager_args_order_and_retention()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = ow_open("/ow6.db", "/ow6_s")?;
        let result: Result<_, AnyError> = (|| {
            // GROUPS with 0/1 offset and no ORDER BY (must not index empty grp_starts)
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (GROUPS BETWEEN 0 FOLLOWING AND 0 FOLLOWING), COUNT(*) OVER (GROUPS BETWEEN 0 PRECEDING AND 0 PRECEDING), COUNT(*) OVER (GROUPS BETWEEN 0 FOLLOWING AND UNBOUNDED FOLLOWING), COUNT(*) OVER (GROUPS BETWEEN UNBOUNDED PRECEDING AND 0 PRECEDING), COUNT(*) OVER (GROUPS BETWEEN 1 FOLLOWING AND 1 FOLLOWING), COUNT(*) OVER (GROUPS BETWEEN 1 PRECEDING AND 1 PRECEDING) FROM t WHERE id <= 2"
                ),
                "2,2,2,2,0,0;2,2,2,2,0,0"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT FIRST_VALUE(v) OVER (PARTITION BY g GROUPS BETWEEN 0 FOLLOWING AND 0 FOLLOWING), LAST_VALUE(v) OVER (PARTITION BY g GROUPS BETWEEN 0 PRECEDING AND 0 PRECEDING) FROM t WHERE id <= 2 ORDER BY id"
                ),
                "10,20;10,20"
            );
            // Empty IN () / row-value IN () containing OVER fail closed as Unsupported
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT (FIRST_VALUE((SELECT abs(-9223372036854775808))) OVER ()) IN () FROM t"
                ),
                "ERR:Unsupported"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT (ROW_NUMBER() OVER (ORDER BY (SELECT abs(-9223372036854775808)))) IN () FROM t"
                ),
                "ERR:Unsupported"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT (ROW_NUMBER() OVER (ORDER BY (SELECT abs(-9223372036854775808))), 1) IN () FROM t"
                ),
                "ERR:Unsupported"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT (ROW_NUMBER() OVER (PARTITION BY (SELECT abs(-9223372036854775808)))) IN () FROM t"
                ),
                "ERR:Unsupported"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT (COUNT(*) FILTER (WHERE (SELECT abs(-9223372036854775808))) OVER ()) IN () FROM t"
                ),
                "ERR:Unsupported"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT (ROW_NUMBER() OVER (ORDER BY COUNT(*))) IN () FROM t"
                ),
                "ERR:Unsupported"
            );
            // RANGE exact SQLite OP_Add / OP_Subtract / +/-Inf / 2^53 / NULLS parity
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT typeof(v), COUNT(*) OVER (ORDER BY v RANGE BETWEEN 0.5 PRECEDING AND 0.5 FOLLOWING) FROM (SELECT 9007199254740995 AS v UNION ALL SELECT 9007199254740996 UNION ALL SELECT 9007199254740996.0) ORDER BY v, typeof(v)"
                ),
                "integer,3;integer,3;real,3"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT typeof(v), COUNT(*) OVER (ORDER BY v RANGE BETWEEN 0.5 PRECEDING AND 0.5 FOLLOWING) FROM (SELECT 9007199254740995 AS v UNION ALL SELECT 9007199254740996.0 UNION ALL SELECT 9007199254740996) ORDER BY v, typeof(v)"
                ),
                "integer,3;integer,3;real,3"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v RANGE BETWEEN 0.0 PRECEDING AND 0.0 FOLLOWING) FROM (SELECT 9223372036854775806 AS v UNION ALL SELECT 9223372036854775807) ORDER BY v"
                ),
                "2;2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v RANGE BETWEEN CURRENT ROW AND 9223372036854775807 FOLLOWING) FROM (SELECT 9223372036854775807 AS v UNION ALL SELECT 18446744073709551616.0) ORDER BY v"
                ),
                "2;1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v RANGE BETWEEN 9223372036854775806 PRECEDING AND CURRENT ROW) FROM (SELECT -18446744073709551616.0 AS v UNION ALL SELECT -9223372036854775808) ORDER BY v"
                ),
                "1;2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v RANGE BETWEEN 1 PRECEDING AND 1 FOLLOWING) FROM (SELECT 9223372036854775806 AS v UNION ALL SELECT 9223372036854775807 UNION ALL SELECT 9223372036854775808.0) ORDER BY v"
                ),
                "2;3;2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v RANGE BETWEEN 9e999 PRECEDING AND 9e999 FOLLOWING) FROM (SELECT -9e999 AS v UNION ALL SELECT 0 UNION ALL SELECT 9e999) ORDER BY v"
                ),
                "1;2;2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v DESC NULLS LAST RANGE BETWEEN 9e999 PRECEDING AND 9e999 FOLLOWING) FROM (SELECT NULL AS v UNION ALL SELECT 'a' UNION ALL SELECT 9e999 UNION ALL SELECT 0 UNION ALL SELECT -9e999)"
                ),
                "1;4;4;4;4"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v DESC NULLS FIRST RANGE BETWEEN 9e999 PRECEDING AND 9e999 FOLLOWING) FROM (SELECT NULL AS v UNION ALL SELECT 'a' UNION ALL SELECT 9e999 UNION ALL SELECT 0 UNION ALL SELECT -9e999)"
                ),
                "1;1;3;3;3"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT COUNT(*) OVER (ORDER BY v RANGE BETWEEN 9e999 PRECEDING AND 9e999 PRECEDING) FROM (SELECT NULL AS v UNION ALL SELECT -9e999 UNION ALL SELECT 0 UNION ALL SELECT 9e999 UNION ALL SELECT 'a')"
                ),
                "1;1;0;2;1"
            );
            // Explicit COLLATE propagation (EP_Collate) across window args, UNION, derived tables, and IN
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT FIRST_VALUE('a' COLLATE NOCASE) OVER () = 'A', FIRST_VALUE('a' COLLATE NOCASE) OVER () COLLATE BINARY = 'A', FIRST_VALUE('a') OVER (ORDER BY 'b' COLLATE NOCASE) = 'A', MAX('a' COLLATE NOCASE) OVER () = 'A', (COUNT('a' COLLATE NOCASE) OVER () || 'a') = '1A', LAG('a', 1, 'a' COLLATE NOCASE) OVER () = 'A', LAG('a' COLLATE BINARY, 1, 'a' COLLATE NOCASE) OVER () = 'A' FROM t WHERE id = 1"
                ),
                "1,0,0,1,1,1,0"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT count(*) FROM (SELECT FIRST_VALUE('a' COLLATE NOCASE) OVER () FROM t WHERE id = 1 UNION SELECT 'A')"
                ),
                "1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT x = 'A' FROM (SELECT FIRST_VALUE('a' COLLATE NOCASE) OVER () AS x FROM t WHERE id = 1)"
                ),
                "1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT 'a' IN (SELECT FIRST_VALUE('A' COLLATE NOCASE) OVER () FROM t WHERE id = 1)"
                ),
                "1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT FIRST_VALUE('a' COLLATE NOCASE) OVER () IN (SELECT 'A') FROM t WHERE id = 1"
                ),
                "1"
            );
            let _ =
                db.exec("CREATE TABLE tcn(s TEXT COLLATE NOCASE); INSERT INTO tcn VALUES ('a');")?;
            assert_eq!(
                &*tp_rows(&mut db, "SELECT FIRST_VALUE(s) OVER () = 'A' FROM tcn"),
                "0"
            );
            // INSERT ... SELECT ... WINDOW ... ON CONFLICT (clause ends join; bare alias does not)
            let _ = db.exec("CREATE TABLE up(k INT PRIMARY KEY, v INT);")?;
            let _ = db.exec("INSERT INTO up SELECT id, COUNT(*) OVER w FROM t WHERE id <= 2 WINDOW w AS () ON CONFLICT(k) DO NOTHING;")?;
            assert_eq!(
                &*tp_rows(&mut db, "SELECT k, v FROM up ORDER BY k"),
                "1,2;2,2"
            );
            assert!(matches!(
                db.exec("INSERT INTO up SELECT id, 1 FROM t WINDOW ON CONFLICT(k) DO NOTHING;"),
                Err(Error::Sql(_))
            ));
            // Window names: raw-token case-insensitive matching, 'w', window keyword, reserved words
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT count(*) OVER window FROM tcn WINDOW window AS ()"
                ),
                "1"
            );
            assert_eq!(
                &*tp_rows(&mut db, "SELECT count(*) OVER window WINDOW window AS ()"),
                "1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT count(*) OVER 'w' FROM tcn WINDOW 'W' AS ()"
                ),
                "1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT count(*) OVER \"w\" FROM tcn WINDOW \"W\" AS ()"
                ),
                "1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT count(*) OVER [w] FROM tcn WINDOW [W] AS ()"
                ),
                "1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT count(*) OVER ('w') FROM tcn WINDOW 'w' AS ()"
                ),
                "1"
            );
            let _ = db.exec("CREATE VIEW vw_kw AS SELECT count(*) OVER window AS c FROM tcn WINDOW window AS ();")?;
            let _ = db.exec(
                "CREATE VIEW vw_str AS SELECT count(*) OVER 'w' AS c FROM tcn WINDOW 'w' AS ();",
            )?;
            let _ =
                db.exec("CREATE VIEW vw_flt AS SELECT count(*) OVER (filter) AS c FROM tcn;")?;
            assert_eq!(&*tp_rows(&mut db, "SELECT c FROM vw_kw"), "1");
            assert!(matches!(db.exec("CREATE VIEW vw_bad AS SELECT count(*) OVER select FROM tcn WINDOW select AS ();"), Err(Error::Sql(_))));
            assert!(matches!(
                db.exec("CREATE VIEW vw_bad2 AS SELECT count(*) OVER filter FROM tcn;"),
                Err(Error::Sql(_))
            ));
            for &bad_name in [
                "SELECT count(*) OVER WINDOW w AS ()",
                "SELECT count(*) OVER select FROM tcn WINDOW select AS ()",
                "SELECT count(*) OVER filter FROM tcn WINDOW filter AS ()",
                "SELECT count(*) OVER \"w\" FROM tcn WINDOW w AS ()",
                "SELECT count(*) OVER [w] FROM tcn WINDOW \"w\" AS ()",
                "SELECT GROUP_CONCAT(s ORDER BY ROW_NUMBER() OVER ()) FROM tcn",
            ]
            .iter()
            {
                assert_eq!(&*tp_rows(&mut db, bad_name), "ERR:Sql");
            }
            // WINDOW alias scoping: ORDER BY-only reference sees SELECT alias; SELECT-list or both forbids it
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT a*2 AS k, id FROM t WHERE id <= 3 WINDOW w AS (ORDER BY k DESC, id) ORDER BY ROW_NUMBER() OVER w"
                ),
                "4,3;2,1;2,2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT a*2 AS k, id FROM t WHERE id <= 3 WINDOW w AS (PARTITION BY k) ORDER BY COUNT(*) OVER w, id"
                ),
                "4,3;2,1;2,2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT a*2 AS k, id FROM t WHERE id <= 3 WINDOW w AS (ORDER BY k DESC, id), w2 AS (w) ORDER BY ROW_NUMBER() OVER w2"
                ),
                "4,3;2,1;2,2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT a*2 AS k, ROW_NUMBER() OVER w FROM t WHERE id <= 3 WINDOW w AS (ORDER BY k DESC) ORDER BY ROW_NUMBER() OVER w"
                ),
                "ERR:NotFound"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT a*2 AS k, ROW_NUMBER() OVER w2 FROM t WHERE id <= 3 WINDOW w2 AS (w), w AS (ORDER BY k DESC)"
                ),
                "ERR:NotFound"
            );
            // Constant frame-offset validation + SQLite NUL-truncation for constant/bound text offsets
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT sum(v) OVER (ORDER BY id ROWS ((1, 2) = (1, 2)) PRECEDING) FROM t WHERE id <= 2 ORDER BY id"
                ),
                "10;30"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT sum(v) OVER (ORDER BY id ROWS ((1, 2) BETWEEN (0, 0) AND (2, 2)) PRECEDING) FROM t WHERE id <= 2 ORDER BY id"
                ),
                "10;30"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT sum(v) OVER (ORDER BY id ROWS ((1, 2) IN ()) PRECEDING) FROM t WHERE id <= 2 ORDER BY id"
                ),
                "10;20"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT sum(v) OVER (ORDER BY id ROWS (CASE (1, 2) WHEN (1, 2) THEN 1 ELSE 0 END) PRECEDING) FROM t WHERE id <= 3 ORDER BY id"
                ),
                "10;30;50"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT sum(v) OVER (ORDER BY id ROWS CAST(x'3100' AS TEXT) PRECEDING) FROM t WHERE id <= 3 ORDER BY id"
                ),
                "10;30;50"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT sum(v) OVER (ORDER BY id RANGE CAST(x'310078' AS TEXT) PRECEDING) FROM t WHERE id <= 3 ORDER BY id"
                ),
                "10;30;50"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT sum(v) OVER (ORDER BY id RANGE CAST(x'3932323333373230333638353437373538303700' AS TEXT) PRECEDING) FROM t WHERE id <= 3 ORDER BY id"
                ),
                "10;30;60"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT sum(v) OVER (ORDER BY id ROWS abs(-1) PRECEDING) FROM t WHERE 0"
                ),
                ""
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT NTH_VALUE('ok', '1'||char(0)||'x') OVER (ORDER BY id) FROM t WHERE id = 1"
                ),
                "ok"
            );
            let r_nul = db.query_params("SELECT SUM(v) OVER (ORDER BY id ROWS ?1 PRECEDING) FROM t WHERE id <= 3 ORDER BY id", &[OwnedVal::Text(vec![49, 0])])?;
            assert!(r_nul.rows.len() == 3 && matches!(r_nul.rows[2].vals[0], OwnedVal::Int(50)));
            let r_rnul = db.query_params("SELECT SUM(v) OVER (ORDER BY id RANGE ?1 PRECEDING) FROM t WHERE id <= 3 ORDER BY id", &[OwnedVal::Text(vec![49, 0, 120])])?;
            assert!(r_rnul.rows.len() == 3 && matches!(r_rnul.rows[2].vals[0], OwnedVal::Int(50)));
            for &bad_off in ["SELECT SUM(v) OVER (ORDER BY id ROWS COALESCE(a, 1) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS (a IS NULL) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS CASE WHEN 0 THEN a ELSE 1 END PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS COALESCE(1, 2) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS abs(-1) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS (SELECT 1) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS ('1' LIKE '1') PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS ((1, 2) IN ((1, 2))) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS (CASE (1, id) WHEN (1, 1) THEN 1 ELSE 0 END) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS (CASE (1, (SELECT 2)) WHEN (1, 2) THEN 1 ELSE 0 END) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id RANGE abs(-1) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS ('1'||char(0)) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS CAST(x'00' AS TEXT) PRECEDING) FROM t", "SELECT SUM(v) OVER (ORDER BY id ROWS CAST(x'3932323333373230333638353437373538303700' AS TEXT) PRECEDING) FROM t", "SELECT 1 AS k FROM t WHERE id = 1 ORDER BY SUM(v) OVER (ORDER BY id ROWS k PRECEDING)", "SELECT 1 AS k FROM t WHERE id = 1 WINDOW w AS (ORDER BY id ROWS k PRECEDING) ORDER BY SUM(v) OVER w", "SELECT 1 AS k FROM t WHERE id = 1 WINDOW w AS (ORDER BY id ROWS (SELECT k) PRECEDING) ORDER BY SUM(v) OVER w", "SELECT 1 AS k FROM t WHERE id = 1 WINDOW w AS (ORDER BY id ROWS (1 IN (SELECT k)) PRECEDING) ORDER BY SUM(v) OVER w"].iter() {
assert_eq!(&*tp_rows(&mut db, bad_off), "ERR:Sql");
}
            let _ = db.exec("CREATE TABLE dmlu(k INT, y INT); INSERT INTO dmlu VALUES (1, 0);")?;
            assert!(matches!(db.exec("UPDATE dmlu SET y = (SELECT SUM(v) OVER (ORDER BY id ROWS dmlu.k PRECEDING) FROM t WHERE id = 1)"), Err(Error::Sql(_))));
            let _ = db.exec("CREATE TABLE tsrc(k INT); CREATE TABLE tlog(s INT); CREATE TRIGGER tr_off AFTER INSERT ON tsrc BEGIN INSERT INTO tlog SELECT sum(v) OVER (ORDER BY id ROWS new.k PRECEDING) FROM t WHERE id <= 2; END;")?;
            assert!(matches!(
                db.exec("INSERT INTO tsrc VALUES (1);"),
                Err(Error::Sql(_))
            ));
            assert_eq!(&*tp_rows(&mut db, "SELECT COUNT(*) FROM tlog"), "0");
            // Eager argument evaluation (unpicked/filtered/out-of-frame/non-first rows) + NTILE numeric BLOB
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT NTILE(x'32') OVER (ORDER BY id) FROM t WHERE id <= 3 ORDER BY id"
                ),
                "1;1;2"
            );
            assert!(matches!(db.query("SELECT FIRST_VALUE(abs(-9223372036854775808)) OVER (ORDER BY id ROWS BETWEEN 2 PRECEDING AND 1 PRECEDING) FROM t WHERE id = 1"), Err(Error::IntegerOverflow)));
            assert!(matches!(db.query("SELECT FIRST_VALUE(CASE WHEN id = 2 THEN abs(-9223372036854775808) ELSE 1 END) OVER (ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) FROM t WHERE id <= 2"), Err(Error::IntegerOverflow)));
            assert!(matches!(db.query("SELECT COUNT(abs(-9223372036854775808)) FILTER (WHERE 0) OVER () FROM t WHERE id = 1"), Err(Error::IntegerOverflow)));
            assert!(matches!(db.query("SELECT SUM(abs(-9223372036854775808)) OVER (ORDER BY id ROWS BETWEEN 2 PRECEDING AND 1 PRECEDING) FROM t WHERE id = 1"), Err(Error::IntegerOverflow)));
            assert!(matches!(db.query("SELECT COUNT(*) FILTER (WHERE CASE WHEN id = 1 THEN 1 ELSE abs(-9223372036854775808) END) OVER (ORDER BY id ROWS BETWEEN 2 PRECEDING AND 1 PRECEDING) FROM t WHERE id <= 2"), Err(Error::IntegerOverflow)));
            assert!(matches!(db.query("SELECT NTILE(CASE WHEN id = 1 THEN 2 ELSE abs(-9223372036854775808) END) OVER (ORDER BY id) FROM t WHERE id <= 3"), Err(Error::IntegerOverflow)));
            // Default output row order matches SQLite's right-to-left window pipeline (including GROUP BY)
            let _ = db.exec("CREATE TABLE ordt(x INT, y TEXT); INSERT INTO ordt VALUES (1,'b'),(3,'a'),(2,'c');")?;
            assert_eq!(
                &*tp_rows(&mut db, "SELECT x, sum(x) OVER (ORDER BY x DESC) FROM ordt"),
                "3,3;2,5;1,6"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT y, count(*), rank() OVER (ORDER BY y DESC) FROM ordt GROUP BY y"
                ),
                "c,1,1;b,1,2;a,1,3"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT y, count(*), count(*) OVER () FROM ordt GROUP BY y"
                ),
                "a,1,3;b,1,3;c,1,3"
            );
            let _ = db.exec(
                "CREATE TABLE ordt2(x INT, y INT); INSERT INTO ordt2 VALUES (1,30),(3,10),(2,20);",
            )?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT x, row_number() OVER (), rank() OVER (ORDER BY y) FROM ordt2"
                ),
                "3,1,1;2,2,2;1,3,3"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT x, rank() OVER (ORDER BY y), row_number() OVER () FROM ordt2"
                ),
                "3,1,2;2,2,3;1,3,1"
            );
            // LIMIT/OFFSET skips projecting unemitted rows when there is no outer ORDER BY or DISTINCT
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT CASE WHEN id = 2 THEN abs(-9223372036854775808) ELSE id END, ROW_NUMBER() OVER () FROM t WHERE id <= 2 LIMIT 1"
                ),
                "1,1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT CASE WHEN id = 1 THEN abs(-9223372036854775808) ELSE id END, ROW_NUMBER() OVER () FROM t WHERE id <= 2 LIMIT 1 OFFSET 1"
                ),
                "2,2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT CASE WHEN id = 1 THEN abs(-9223372036854775808) ELSE id END, ROW_NUMBER() OVER (ORDER BY id DESC) FROM t WHERE id <= 2 LIMIT 1"
                ),
                "2,1"
            );
            // Single shared MAX_RETAINED budget across sort keys, LAG scratch, and output
            assert!(matches!(db.query("SELECT LAG(zeroblob(40000000), 0) OVER (ORDER BY zeroblob(40000000), id) FROM t WHERE id <= 3"), Err(Error::ResourceLimit)));
            Ok(())
        })();
        db.close();
        result
    }
}

#[test]
fn over_sticky_sum_real_promotion_in_sliding_frames() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = ow_open("/ow7.db", "/ow7_s")?;
        let result: Result<_, AnyError> = (|| {
            // Sliding ROWS and RANGE frames keep REAL after a real row leaves the frame
            let _ = db.exec(
                "CREATE TABLE ss1(id INT, x); INSERT INTO ss1 VALUES (1, 1.5), (2, 10), (3, 20);",
            )?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, s, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) AS s FROM ss1) ORDER BY id"
                ),
                "1,1.5,real;2,11.5,real;3,30.0,real"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id RANGE BETWEEN CURRENT ROW AND 1 FOLLOWING) AS s FROM ss1) ORDER BY id"
                ),
                "1,real;2,real;3,real"
            );
            // Text('1.5'), Text('abc'), and Blob trigger sticky REAL; integer Text('5') stays integer
            let _ = db.exec(
                "CREATE TABLE sst(k TEXT, id INT, x);
             INSERT INTO sst VALUES
               ('t_real', 1, '1.5'), ('t_real', 2, 10),
               ('t_nan',  1, 'abc'), ('t_nan',  2, 10),
               ('blob',   1, x'31'), ('blob',   2, 10),
               ('t_int',  1, '5'),   ('t_int',  2, 10);",
            )?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT k, id, typeof(s) FROM (SELECT k, id, SUM(x) OVER (PARTITION BY k ORDER BY id ROWS BETWEEN CURRENT ROW AND CURRENT ROW) AS s FROM sst) ORDER BY k, id"
                ),
                "blob,1,real;blob,2,real;t_int,1,integer;t_int,2,integer;t_nan,1,real;t_nan,2,real;t_real,1,real;t_real,2,real"
            );
            // Resets across PARTITION BY boundaries
            let _ = db.exec("CREATE TABLE ssp(p INT, id INT, x); INSERT INTO ssp VALUES (1, 1, 1.5), (1, 2, 10), (2, 1, 5), (2, 2, 6);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT p, id, typeof(s) FROM (SELECT p, id, SUM(x) OVER (PARTITION BY p ORDER BY id ROWS BETWEEN CURRENT ROW AND CURRENT ROW) AS s FROM ssp) ORDER BY p, id"
                ),
                "1,1,real;1,2,real;2,1,integer;2,2,integer"
            );
            // Disjoint frames, intermediate NULL, and empty filtered frames stay REAL afterward (still returning NULL)
            let _ = db.exec(
                "CREATE TABLE ssd(id INT, x); INSERT INTO ssd VALUES (1, 1.5), (2, NULL), (3, 7);",
            )?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, s, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 0 PRECEDING AND 0 FOLLOWING) AS s FROM ssd) ORDER BY id"
                ),
                "1,1.5,real;2,NULL,null;3,7.0,real"
            );
            let _ = db.exec("CREATE TABLE ssd2(id INT, x); INSERT INTO ssd2 VALUES (1, 1.5), (5, NULL), (10, 7);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id RANGE BETWEEN CURRENT ROW AND 1 FOLLOWING) AS s FROM ssd2) ORDER BY id"
                ),
                "1,real;5,null;10,real"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) FILTER (WHERE id != 2) OVER (ORDER BY id ROWS BETWEEN 0 PRECEDING AND 0 FOLLOWING) AS s FROM ss1) ORDER BY id"
                ),
                "1,real;2,null;3,real"
            );
            // Filtered-out real row does not trigger sticky REAL
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, s, typeof(s) FROM (SELECT id, SUM(x) FILTER (WHERE id != 1) OVER (ORDER BY id ROWS BETWEEN CURRENT ROW AND CURRENT ROW) AS s FROM ss1) ORDER BY id"
                ),
                "1,NULL,null;2,10,integer;3,20,integer"
            );
            // Non-default EXCLUDE modes reset to integer after the real row leaves
            let _ = db.exec("CREATE TABLE sse(id INT, x); INSERT INTO sse VALUES (1, 1.5), (2, 10), (3, 20), (4, 30);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, s, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW EXCLUDE CURRENT ROW) AS s FROM sse) ORDER BY id"
                ),
                "1,NULL,null;2,1.5,real;3,10,integer;4,20,integer"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW EXCLUDE GROUP) AS s FROM sse) ORDER BY id"
                ),
                "1,null;2,real;3,integer;4,integer"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN CURRENT ROW AND CURRENT ROW EXCLUDE TIES) AS s FROM ss1) ORDER BY id"
                ),
                "1,real;2,integer;3,integer"
            );
            // Sticky REAL keeps later i64::MAX + 1 in floating-point without IntegerOverflow
            let _ = db.exec("CREATE TABLE sso(id INT, x); INSERT INTO sso VALUES (1, 1.5), (2, 9223372036854775807), (3, 1);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) AS s FROM sso) ORDER BY id"
                ),
                "1,real;2,real;3,real"
            );
            // Overflow cleared by a real in the same frame also leaves subsequent integer frames REAL
            let _ = db.exec("CREATE TABLE sso2(id INT, x); INSERT INTO sso2 VALUES (1, 9223372036854775807), (2, 1), (3, 0.5), (4, 10);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN CURRENT ROW AND 2 FOLLOWING) AS s FROM sso2) ORDER BY id"
                ),
                "1,real;2,real;3,real;4,real"
            );
            Ok(())
        })();
        db.close();
        result
    }
}

#[test]
fn over_sliding_window_overflow_boundaries_empty_disjoint_frames_peer_reuse_and_sort_cache()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = ow_open("/ow8.db", "/ow8_s")?;
        let result: Result<_, AnyError> = (|| {
            // Exact i64::MAX / i64::MIN add_i and sub_i boundaries (no overflow)
            let _ = db.exec("CREATE TABLE sb1(id INT, x INT); INSERT INTO sb1 VALUES (1, 9223372036854775807), (2, -9223372036854775808), (3, 1), (4, -1), (5, -9223372036854775807), (6, 9223372036854775807);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM sb1 ORDER BY id"
                ),
                "1,9223372036854775807;2,-1;3,-9223372036854775807;4,0;5,-9223372036854775808;6,0"
            );
            let _ = db.exec("CREATE TABLE sb2(id INT, x INT); INSERT INTO sb2 VALUES (1, -9223372036854775808), (2, 9223372036854775807), (3, 0);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM sb2 ORDER BY id"
                ),
                "1,-9223372036854775808;2,-1;3,9223372036854775807"
            );
            // Cancelling add_i overflow/underflow fallback on TOTAL, and sub_i overflow fallback on SUM
            let _ = db.exec("CREATE TABLE sb3(id INT, x); INSERT INTO sb3 VALUES (1, 9223372036854775807), (2, 1), (3, -9223372036854775807), (4, 2), (5, 3), (6, 4);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, s FROM (SELECT id, TOTAL(x) OVER (ORDER BY id ROWS BETWEEN 2 PRECEDING AND CURRENT ROW) AS s FROM sb3) WHERE id IN (3, 6) ORDER BY id"
                ),
                "3,1.0;6,9.0"
            );
            let _ = db.exec("CREATE TABLE sb4(id INT, x); INSERT INTO sb4 VALUES (1, -9223372036854775808), (2, -1), (3, 9223372036854775807), (4, 5), (5, 6), (6, 7);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, s FROM (SELECT id, TOTAL(x) OVER (ORDER BY id ROWS BETWEEN 2 PRECEDING AND CURRENT ROW) AS s FROM sb4) WHERE id IN (3, 6) ORDER BY id"
                ),
                "3,-2.0;6,18.0"
            );
            let _ = db.exec("CREATE TABLE sb5(id INT, x); INSERT INTO sb5 VALUES (1, -10), (2, 9223372036854775807), (3, 10), (4, 0.5), (5, 7);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 2 PRECEDING AND CURRENT ROW) AS s FROM sb5) ORDER BY id"
                ),
                "1,integer;2,integer;3,integer;4,real;5,real"
            );
            let _ = db.exec("CREATE TABLE sb5e(id INT, x INT); INSERT INTO sb5e VALUES (1, -10), (2, 9223372036854775807), (3, 10), (4, 0);")?;
            assert!(matches!(db.query("SELECT SUM(x) OVER (ORDER BY id ROWS BETWEEN 2 PRECEDING AND CURRENT ROW) FROM sb5e"), Err(Error::IntegerOverflow)));
            // Empty frames at partition tail and disjoint RANGE jumps
            let _ = db.exec("CREATE TABLE sb6(id INT, x INT); INSERT INTO sb6 VALUES (1, 10), (2, 20), (3, 30);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(x) OVER w, TOTAL(x) OVER w, SUM(x) OVER w, AVG(x) OVER w FROM sb6 WINDOW w AS (ORDER BY id ROWS BETWEEN 2 FOLLOWING AND 3 FOLLOWING) ORDER BY id"
                ),
                "1,1,30.0,30,30.0;2,0,0.0,NULL,NULL;3,0,0.0,NULL,NULL"
            );
            let _ = db.exec("CREATE TABLE sr(id INT, k INT, x INT); INSERT INTO sr VALUES (1, 1, 10), (2, 1, 20), (3, 100, 30), (4, 200, 40), (5, 200, 50);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, SUM(x) OVER (ORDER BY k RANGE BETWEEN 1 PRECEDING AND 1 FOLLOWING), SUM(x) OVER (ORDER BY k RANGE BETWEEN 5 FOLLOWING AND 10 FOLLOWING) FROM sr ORDER BY id"
                ),
                "1,30,NULL;2,30,NULL;3,30,NULL;4,90,NULL;5,90,NULL"
            );
            // RANGE and GROUPS peer-group reuse with TEXT output (2-row, 1-row, and 3-row groups)
            let _ = db.exec("CREATE TABLE sp(id INT, k INT, s TEXT); INSERT INTO sp VALUES (1, 1, 'a'), (2, 1, 'b'), (3, 2, 'c'), (4, 3, 'd'), (5, 3, 'e'), (6, 3, 'f');")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, STRING_AGG(s, '-') OVER (ORDER BY k RANGE BETWEEN CURRENT ROW AND 1 FOLLOWING), STRING_AGG(s, '+') OVER (ORDER BY k GROUPS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM sp ORDER BY id"
                ),
                "1,a-b-c,a+b;2,a-b-c,a+b;3,c-d-e-f,a+b+c;4,d-e-f,c+d+e+f;5,d-e-f,c+d+e+f;6,d-e-f,c+d+e+f"
            );
            // Constant-literal smoke checks plus WinSortCache miss cases: collation, direction, NULLS placement, and OVER ()
            let _ = db.exec("CREATE TABLE sc(id INT, s TEXT, n INT); INSERT INTO sc VALUES (1, 'b', 2), (2, 'A', NULL), (3, 'a', 1), (4, 'B', NULL);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, RANK() OVER (ORDER BY 1), RANK() OVER (ORDER BY 1.0), RANK() OVER (ORDER BY 'a'), RANK() OVER (ORDER BY x'61'), RANK() OVER (ORDER BY s COLLATE BINARY), RANK() OVER (ORDER BY s COLLATE NOCASE), RANK() OVER (ORDER BY n ASC), RANK() OVER (ORDER BY n DESC), RANK() OVER (ORDER BY n ASC NULLS FIRST), RANK() OVER (ORDER BY n ASC NULLS LAST), RANK() OVER (ORDER BY n DESC NULLS FIRST), RANK() OVER (ORDER BY n DESC NULLS LAST) FROM sc ORDER BY id"
                ),
                "1,1,1,1,1,4,3,4,1,4,2,3,1;2,1,1,1,1,1,1,1,3,1,3,1,3;3,1,1,1,1,3,1,3,2,3,1,4,2;4,1,1,1,1,2,3,1,3,1,3,1,3"
            );
            let _ = db.exec("CREATE TABLE sc2(id INT, x INT); INSERT INTO sc2 VALUES (1, 30), (2, 10), (3, 20), (4, 10);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, RANK() OVER (ORDER BY x), SUM(x) OVER (ORDER BY x), COUNT(*) OVER (), RANK() OVER (ORDER BY x), SUM(x) OVER (ORDER BY x) FROM sc2 ORDER BY id"
                ),
                "1,4,70,4,4,70;2,1,20,4,1,20;3,3,40,4,3,40;4,1,20,4,1,20"
            );
            let _ = db.exec("CREATE TABLE sc3(id INT, p INT, x INT); INSERT INTO sc3 VALUES (1, 1, 30), (2, 1, 10), (3, 1, 20), (4, 2, 5), (5, 2, 15);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, SUM(x) OVER (PARTITION BY p ORDER BY x ROWS BETWEEN 1 PRECEDING AND CURRENT ROW), COUNT(*) OVER (PARTITION BY p ORDER BY x ROWS BETWEEN CURRENT ROW AND 1 FOLLOWING), SUM(x) OVER (PARTITION BY p ORDER BY x DESC ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM sc3 ORDER BY id"
                ),
                "1,50,1,30;2,10,2,30;3,30,2,50;4,5,2,20;5,20,1,15"
            );
            // Explicit EXCLUDE NO OTHERS resets sticky SumCtx.approx (and keeps overflow),
            // while omitted EXCLUDE probes skipped rows before lo (N FOLLOWING and disjoint RANGE gaps).
            let _ = db.exec("CREATE TABLE ex1(id INT, x); INSERT INTO ex1 VALUES (1, 1.5), (2, 10), (3, 20), (4, 30);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW EXCLUDE NO OTHERS) AS s FROM ex1) ORDER BY id"
                ),
                "1,real;2,real;3,integer;4,integer"
            );
            let _ = db.exec("CREATE TABLE ex_ovf(id INT, x); INSERT INTO ex_ovf VALUES (1, 1.5), (2, 9223372036854775807), (3, 1);")?;
            assert!(matches!(db.query("SELECT SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW EXCLUDE NO OTHERS) FROM ex_ovf"), Err(Error::IntegerOverflow)));
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) AS s FROM ex1) ORDER BY id"
                ),
                "1,real;2,real;3,real;4,null"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 2 FOLLOWING AND 3 FOLLOWING) AS s FROM ex1) ORDER BY id"
                ),
                "1,real;2,real;3,null;4,null"
            );
            let _ = db.exec(
                "CREATE TABLE nf3(id INT, x); INSERT INTO nf3 VALUES (1, 1.5), (2, 10), (3, 20);",
            )?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 FOLLOWING AND 1 FOLLOWING) AS s FROM nf3) ORDER BY id"
                ),
                "1,real;2,real;3,null"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 FOLLOWING AND 2 FOLLOWING) AS s FROM ex_ovf) ORDER BY id"
                ),
                "1,real;2,real;3,null"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) FILTER (WHERE id != 1) OVER (ORDER BY id ROWS BETWEEN 1 FOLLOWING AND 1 FOLLOWING) AS s FROM nf3) ORDER BY id"
                ),
                "1,integer;2,integer;3,null"
            );
            let _ = db.exec("CREATE TABLE nf_tr(id INT, x); INSERT INTO nf_tr VALUES (1, 10), (2, 20), (3, 1.5);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY id ROWS BETWEEN 1 FOLLOWING AND 1 FOLLOWING) AS s FROM nf_tr) ORDER BY id"
                ),
                "1,integer;2,real;3,null"
            );
            let _ = db.exec("CREATE TABLE rg_f(id INT, k INT, x); INSERT INTO rg_f VALUES (1, 1, 10), (2, 2, 20), (3, 50, 1.5), (4, 500, 30), (5, 501, 40);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY k RANGE BETWEEN 1 FOLLOWING AND 2 FOLLOWING) AS s FROM rg_f) ORDER BY id"
                ),
                "1,integer;2,null;3,null;4,real;5,null"
            );
            let _ = db.exec("CREATE TABLE rg_p(id INT, k INT, x); INSERT INTO rg_p VALUES (1, 1, 10), (2, 2, 20), (3, 3, 1.5), (4, 100, 30), (5, 101, 40);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY k RANGE BETWEEN 1 PRECEDING AND 1 PRECEDING) AS s FROM rg_p) ORDER BY id"
                ),
                "1,null;2,integer;3,integer;4,null;5,real"
            );
            let _ = db.exec("CREATE TABLE rg_e(id INT, k INT, x); INSERT INTO rg_e VALUES (1, 1, 1.5), (2, 100, 30), (3, 101, 40);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(s) FROM (SELECT id, SUM(x) OVER (ORDER BY k RANGE BETWEEN 1 FOLLOWING AND 1 FOLLOWING) AS s FROM rg_e) ORDER BY id"
                ),
                "1,null;2,real;3,null"
            );
            Ok(())
        })();
        db.close();
        result
    }
}

#[test]
fn window_monotonic_prefix_cursor_matches_fresh_frames_for_preceding_following_text_float_and_exclude()
-> TestResult {
    let tmp = TempDir::with_prefix("bsq-win-mp")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE t(k INT, x INT, f REAL, s TEXT); INSERT INTO t VALUES(1,10,1.5,'a'),(1,20,2.5,'b'),(2,30,3.5,'c'),(3,40,4.5,'d'),(3,50,5.5,'e');"
        )?,
        ""
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT x, max(x) OVER (ORDER BY x ROWS BETWEEN UNBOUNDED PRECEDING AND 2 PRECEDING), sum(f) OVER (ORDER BY x ROWS BETWEEN UNBOUNDED PRECEDING AND 2 PRECEDING), string_agg(s, ',') OVER (ORDER BY x ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING) FROM t ORDER BY x;"
        )?,
        "10\t\t\t\n20\t\t\ta\n30\t10\t1.5\ta,b\n40\t20\t4.0\ta,b,c\n50\t30\t7.5\ta,b,c,d\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT x, min(x) OVER (ORDER BY x ROWS BETWEEN UNBOUNDED PRECEDING AND 1 FOLLOWING), max(x) OVER (ORDER BY k RANGE BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING) FROM t ORDER BY x;"
        )?,
        "10\t10\t\n20\t10\t\n30\t10\t20\n40\t10\t30\n50\t10\t30\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "SELECT x, max(x) OVER (ORDER BY k GROUPS BETWEEN UNBOUNDED PRECEDING AND 1 FOLLOWING), max(x) OVER (ORDER BY x ROWS BETWEEN UNBOUNDED PRECEDING AND 1 FOLLOWING EXCLUDE CURRENT ROW) FROM t ORDER BY x;"
        )?,
        "10\t30\t20\n20\t30\t30\n30\t50\t40\n40\t50\t50\n50\t50\t40\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE m(id INT, v); INSERT INTO m VALUES(1,1.5),(2,10),(3,20); SELECT id, typeof(sum(v) OVER (ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING)), typeof(sum(v) OVER (ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING EXCLUDE NO OTHERS)) FROM m ORDER BY id;"
        )?,
        "1\tnull\tnull\n2\treal\treal\n3\treal\treal\n"
    );
    assert_eq!(
        &*ss_t_run(
            dir,
            "CREATE TABLE m2(id INT, v); INSERT INTO m2 VALUES(1,10),(2,1.5),(3,20); SELECT id, typeof(sum(v) OVER (ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING)), typeof(sum(v) OVER (ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING EXCLUDE NO OTHERS)) FROM m2 ORDER BY id;"
        )?,
        "1\tnull\tnull\n2\tinteger\tinteger\n3\treal\treal\n"
    );
    Ok(())
}

#[test]
fn over_integer_window_sort_handles_i64_extremes_ties_budget_and_fallbacks() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = ow_open("/ow9.db", "/ow9_s")?;
        let result: Result<_, AnyError> = (|| {
            // 1-key i64 extremes in ASC and DESC (unsorted input so already_sorted is false).
            let _ = db.exec("CREATE TABLE ext(id INT, x INT); INSERT INTO ext VALUES (1, 0), (2, 9223372036854775807), (3, -9223372036854775808), (4, -1), (5, 1);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, typeof(x), ROW_NUMBER() OVER (ORDER BY x ASC), ROW_NUMBER() OVER (ORDER BY x DESC) FROM ext ORDER BY id"
                ),
                "1,integer,3,3;2,integer,5,1;3,integer,1,5;4,integer,2,4;5,integer,4,2"
            );
            // All four 3-key splits: 1+2, 2+1, 0+3, and 3+0 (partition + order).
            let _ = db.exec("CREATE TABLE k3(id INT, p INT, a INT, b INT); INSERT INTO k3 VALUES (1, 1, -9223372036854775808, 2), (2, -1, 5, 10), (3, 1, 9223372036854775807, 1), (4, 1, -9223372036854775808, -9223372036854775808), (5, -1, 5, -5);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER (PARTITION BY p ORDER BY a DESC, b ASC) FROM k3 ORDER BY id"
                ),
                "1,3;2,2;3,1;4,2;5,1"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER (PARTITION BY p, a ORDER BY b DESC) FROM k3 ORDER BY id"
                ),
                "1,1;2,1;3,1;4,2;5,2"
            );
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER (ORDER BY p DESC, a ASC, b DESC) FROM k3 ORDER BY id"
                ),
                "1,1;2,4;3,3;4,2;5,5"
            );
            let _ = db.exec("CREATE TABLE k3p(id INT, p INT, a INT, b INT); INSERT INTO k3p VALUES (1, 2, 1, 1), (2, 1, 1, 1), (3, 2, 1, 1), (4, 1, 1, 0), (5, 1, 1, 1);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, COUNT(*) OVER (PARTITION BY p, a, b), ROW_NUMBER() OVER (PARTITION BY p, a, b) FROM k3p ORDER BY id"
                ),
                "1,2,1;2,2,1;3,2,2;4,1,1;5,2,2"
            );
            // Stability on ties when input is not already sorted.
            let _ = db.exec("CREATE TABLE ties(id INT, g INT, s INT); INSERT INTO ties VALUES (1, 2, 10), (2, 1, 10), (3, 2, 10), (4, 1, 10), (5, 2, 10);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER (PARTITION BY g ORDER BY s DESC) FROM ties ORDER BY id"
                ),
                "1,1;2,1;3,2;4,2;5,3"
            );
            // Fallbacks: NULL on the final row (NULLS FIRST / LAST), mixed REAL, and TEXT.
            let _ = db.exec("CREATE TABLE mix_null(id INT, x); INSERT INTO mix_null VALUES (1, 20), (2, 10), (3, NULL);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER (ORDER BY x ASC NULLS FIRST), ROW_NUMBER() OVER (ORDER BY x ASC NULLS LAST), ROW_NUMBER() OVER (ORDER BY x DESC NULLS FIRST), ROW_NUMBER() OVER (ORDER BY x DESC NULLS LAST) FROM mix_null ORDER BY id"
                ),
                "1,3,2,2,1;2,2,1,3,2;3,1,3,1,3"
            );
            let _ = db.exec("CREATE TABLE mix_ty(id INT, x); INSERT INTO mix_ty VALUES (1, 2), (2, 1), (3, 1.5), (4, 'a');")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER (ORDER BY x ASC) FROM mix_ty ORDER BY id"
                ),
                "1,3;2,1;3,2;4,4"
            );
            // Fallback: four integer keys exceed WINDOW_INT_SORT_KEY_LIMIT (3).
            let _ = db.exec("CREATE TABLE k4(id INT, p INT, a INT, b INT, c INT); INSERT INTO k4 VALUES (1, 1, 1, 2, 2), (2, 1, 1, 2, 1), (3, 1, 1, 1, 9), (4, 1, 1, 2, 1);")?;
            assert_eq!(
                &*tp_rows(
                    &mut db,
                    "SELECT id, ROW_NUMBER() OVER (PARTITION BY p, a ORDER BY b DESC, c ASC) FROM k4 ORDER BY id"
                ),
                "1,3;2,1;3,4;4,2"
            );
            Ok(())
        })();
        db.close();
        result?;
    }
    // Direct check: budget exhaustion leaves perm and retained untouched, and
    // prior non-identity perm order is preserved on ties.
    let mut perm: Vec<u32> = vec![2, 0, 1];
    let pkeys: [OwnedVal; 3] = [OwnedVal::Int(5), OwnedVal::Int(5), OwnedVal::Int(5)];
    let okeys: [OwnedVal; 0] = [];
    let orders: [OrderKey; 0] = [];
    let mut tight = MAX_RETAINED - 16;
    assert!(!sort_window_int_keys(
        &mut perm, &pkeys, 1, &okeys, &orders, &mut tight
    ));
    assert_eq!(tight, MAX_RETAINED - 16);
    assert!(perm[0] == 2 && perm[1] == 0 && perm[2] == 1);
    let pkeys2: [OwnedVal; 3] = [OwnedVal::Int(1), OwnedVal::Int(2), OwnedVal::Int(1)];
    let mut retained = 0u64;
    assert!(sort_window_int_keys(
        &mut perm,
        &pkeys2,
        1,
        &okeys,
        &orders,
        &mut retained
    ));
    assert_eq!(retained, 0);
    assert!(perm[0] == 2 && perm[1] == 0 && perm[2] == 1);
    let mut perm2: Vec<u32> = vec![1, 2, 0];
    assert!(sort_window_int_keys(
        &mut perm2,
        &pkeys2,
        1,
        &okeys,
        &orders,
        &mut retained
    ));
    assert_eq!(retained, 0);
    assert!(perm2[0] == 2 && perm2[1] == 0 && perm2[2] == 1);
    let pkeys_null: [OwnedVal; 3] = [OwnedVal::Int(2), OwnedVal::Int(1), OwnedVal::Null];
    let mut perm3: Vec<u32> = vec![0, 1, 2];
    let mut base_retained = 64u64;
    assert!(!sort_window_int_keys(
        &mut perm3,
        &pkeys_null,
        1,
        &okeys,
        &orders,
        &mut base_retained
    ));
    assert_eq!(base_retained, 64);
    assert!(perm3[0] == 0 && perm3[1] == 1 && perm3[2] == 2);
    Ok(())
}
