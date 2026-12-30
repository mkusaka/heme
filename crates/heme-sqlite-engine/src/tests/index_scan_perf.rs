use super::*;

pub fn isp_query_tsv(db: &mut Database, sql: &str) -> Result<(Str, Plan), Error> {
    isp_params_tsv(db, sql, &[])
}

pub fn isp_index_root(path: &str, name: &str) -> Result<u32, Error> {
    let p = Pager::open(path)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    for ix in s.indexes.iter() {
        if name_eq(&ix.name, name) {
            return Ok(ix.root);
        }
    }
    Err(Error::NotFound)
}

pub fn isp_put_empty_idx_interior(img: &mut Vec<u8>, pgno: u32, right_child: u32) {
    let base: u64 = (pgno as u64 - 1) * 512;
    for i in 0u64..12 {
        img[(base + i) as usize] = 0;
    }
    img[base as usize] = PAGE_INTERIOR_INDEX;
    h_put_be16(img, base + 5, 512);
    h_put_be32(img, base + 8, right_child);
}

pub fn isp_eq_i64(a: &[i64], b: &[i64]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if a[i as usize] != b[i as usize] {
            return false;
        }
    }
    true
}

pub fn isp_is_corrupt(db: &mut Database, sql: &str) -> bool {
    match 'try_1: {
        let _ = match db.query(sql) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => matches!(e, Error::Corrupt),
    }
}

pub fn isp_step_is_corrupt(db: &mut Database, sql: &str) -> bool {
    let prep = match 'try_2: {
        Ok(Ok(match db.prepare(sql) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    };
    match prep {
        Err(e) => matches!(e, Error::Corrupt),
        Ok(mut st) => {
            let hit = match 'try_3: {
                while matches!(
                    match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    },
                    StepResult::Row
                ) {}
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            };
            match Statement::cancel(st, db) {
                StatementEnd::Closed | StatementEnd::Failed(_) => {}
                StatementEnd::WrongOwner(s) => {
                    release_statement(s);
                    assert!(false);
                }
            }
            hit
        }
    }
}

#[test]
fn index_trimmed_order_asc_desc_index_x_order_by_x_limit_ranges_composite_prefix_and_residuals()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/isp_order.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA page_size=512;
             CREATE TABLE te(id INTEGER PRIMARY KEY, a INT, b INT);
             CREATE INDEX ix_te ON te(a, b);
             CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, b INT, c INT, pad TEXT);
             CREATE INDEX ix_aa ON t(a ASC, b ASC);
             CREATE INDEX ix_ad ON t(a ASC, b DESC);
             CREATE INDEX ix_da ON t(a DESC, b ASC);
             CREATE INDEX ix_dd ON t(a DESC, b DESC);
             CREATE INDEX ix_ba ON t(b ASC);
             CREATE INDEX ix_bd ON t(b DESC);
             CREATE INDEX ix_abc ON t(a, c, b);
            ",
        )?;
        // 73 is coprime to 200, so every row gets a distinct `b` in 1..=200.
        let mut ins_t = Str::lit("INSERT INTO t VALUES");
        for i in 1i64..201 {
            if i > 1 {
                ins_t.push_str(",");
            }
            let a = i % 3;
            let b = ((i * 73) % 200) + 1;
            let c = i % 4;
            ins_t.push_str(&Str::from(format!("({i},{a},{b},{c},'pppppppppppp')")));
        }
        let _ = db.exec(&ins_t)?;
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM te WHERE a = 1 ORDER BY b DESC LIMIT 5",
                &[]
            )?,
            ""
        );
        assert_eq!(
            &*ix_rows(
                db,
                "SELECT id FROM te WHERE a = 1 ORDER BY b ASC LIMIT 1",
                &[]
            )?,
            ""
        );
        for &dir in ["ASC", "DESC"].iter() {
            for &lim in [1u64, 5u64, 25u64, 999u64].iter() {
                let base_sql = Str::from(format!(
                    "SELECT id, b FROM t NOT INDEXED WHERE a = 1 ORDER BY b {dir} LIMIT {lim}"
                ));
                let (want, _) = isp_query_tsv(db, &base_sql)?;
                for &hint in [
                    "INDEXED BY ix_aa",
                    "INDEXED BY ix_ad",
                    "INDEXED BY ix_da",
                    "INDEXED BY ix_dd",
                ]
                .iter()
                {
                    let sql = Str::from(format!(
                        "SELECT id, b FROM t {hint} WHERE a = 1 ORDER BY b {dir} LIMIT {lim}"
                    ));
                    let _ = db.exec("PRAGMA bsqlite_fast_paths = 1")?;
                    let (g1, p1) = isp_query_tsv(db, &sql)?;
                    let _ = db.exec("PRAGMA bsqlite_fast_paths = 0")?;
                    let (g0, p0) = isp_query_tsv(db, &sql)?;
                    assert!(g1 == want && g0 == want);
                    assert!(matches!(p1, Plan::IndexEq) && matches!(p0, Plan::IndexEq));
                }
            }
        }
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 1")?;
        let range_preds = [
            "b >= 20 AND b <= 80",
            "b > 20 AND b < 80",
            "b BETWEEN 20 AND 80",
            "b > 120",
            "b < 40",
            "b > 80 AND b < 20",
            "b > 50 AND b < 50",
            "b >= 50 AND b < 50",
            "b BETWEEN 80 AND 20",
            "b > 999999",
        ];
        for &pred in range_preds.iter() {
            for &dir in ["ASC", "DESC"].iter() {
                for &lim in [1u64, 5u64, 500u64].iter() {
                    let (want, _) = isp_query_tsv(
                        db,
                        &Str::from(format!(
                            "SELECT id, b FROM t NOT INDEXED WHERE {pred} ORDER BY b {dir} LIMIT {lim}"
                        )),
                    )?;
                    for &hint in ["INDEXED BY ix_ba", "INDEXED BY ix_bd"].iter() {
                        let (got, _) = isp_query_tsv(
                            db,
                            &Str::from(format!(
                                "SELECT id, b FROM t {hint} WHERE {pred} ORDER BY b {dir} LIMIT {lim}"
                            )),
                        )?;
                        assert_eq!(&*got, &*want);
                    }
                }
            }
        }
        // Composite 3-column prefix equality vs range and residual predicates disabling trim.
        let extra = [
            (
                Str::lit(
                    "SELECT id, b FROM t INDEXED BY ix_abc WHERE a = 1 AND c = 0 ORDER BY b DESC LIMIT 3",
                ),
                Str::lit(
                    "SELECT id, b FROM t NOT INDEXED WHERE a = 1 AND c = 0 ORDER BY b DESC LIMIT 3",
                ),
            ),
            (
                Str::lit(
                    "SELECT id, b FROM t INDEXED BY ix_abc WHERE a = 1 AND c = 0 ORDER BY b ASC LIMIT 3",
                ),
                Str::lit(
                    "SELECT id, b FROM t NOT INDEXED WHERE a = 1 AND c = 0 ORDER BY b ASC LIMIT 3",
                ),
            ),
            (
                Str::lit(
                    "SELECT id, b FROM t INDEXED BY ix_abc WHERE a = 1 AND c > 1 ORDER BY b DESC LIMIT 4",
                ),
                Str::lit(
                    "SELECT id, b FROM t NOT INDEXED WHERE a = 1 AND c > 1 ORDER BY b DESC LIMIT 4",
                ),
            ),
            (
                Str::lit(
                    "SELECT id, b FROM t INDEXED BY ix_aa WHERE a = 1 AND c = 2 ORDER BY b DESC LIMIT 3",
                ),
                Str::lit(
                    "SELECT id, b FROM t NOT INDEXED WHERE a = 1 AND c = 2 ORDER BY b DESC LIMIT 3",
                ),
            ),
            (
                Str::lit(
                    "SELECT id, b FROM t INDEXED BY ix_aa WHERE a = 1 AND id < 50 ORDER BY b DESC LIMIT 3",
                ),
                Str::lit(
                    "SELECT id, b FROM t NOT INDEXED WHERE a = 1 AND id < 50 ORDER BY b DESC LIMIT 3",
                ),
            ),
            (
                Str::lit(
                    "SELECT id, b FROM t INDEXED BY ix_aa WHERE a = 1 ORDER BY b DESC LIMIT 3 OFFSET 2",
                ),
                Str::lit(
                    "SELECT id, b FROM t NOT INDEXED WHERE a = 1 ORDER BY b DESC LIMIT 3 OFFSET 2",
                ),
            ),
            (
                Str::lit(
                    "SELECT id, b AS bx FROM t INDEXED BY ix_aa WHERE a = 1 ORDER BY bx DESC LIMIT 3",
                ),
                Str::lit(
                    "SELECT id, b AS bx FROM t NOT INDEXED WHERE a = 1 ORDER BY bx DESC LIMIT 3",
                ),
            ),
            (
                Str::lit(
                    "SELECT id, b AS b FROM t INDEXED BY ix_aa WHERE a = 1 ORDER BY b DESC LIMIT 3",
                ),
                Str::lit(
                    "SELECT id, b AS b FROM t NOT INDEXED WHERE a = 1 ORDER BY b DESC LIMIT 3",
                ),
            ),
        ];
        for pair in extra.iter() {
            let (got, _) = isp_query_tsv(db, &pair.0)?;
            let (want, _) = isp_query_tsv(db, &pair.1)?;
            assert_eq!(&*got, &*want);
        }
        assert_eq!(
            &*isp_query_tsv(
                db,
                "SELECT id FROM t INDEXED BY ix_aa WHERE a = 1 AND a = 2 ORDER BY b DESC LIMIT 3"
            )?
            .0,
            ""
        );
        assert_eq!(
            &*isp_query_tsv(
                db,
                "SELECT id FROM t INDEXED BY ix_aa WHERE a = 1 AND b = NULL ORDER BY b DESC LIMIT 3"
            )?
            .0,
            ""
        );
        assert_eq!(
            &*isp_query_tsv(
                db,
                "SELECT id FROM t INDEXED BY ix_aa WHERE a = 1 ORDER BY b DESC LIMIT 0"
            )?
            .0,
            ""
        );
        Ok(())
    }
}

#[test]
fn index_trimmed_order_collation_mismatch_null_placement_ties_virtual_column_and_large_table()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/isp_edge.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512;
             CREATE TABLE tc(id INTEGER PRIMARY KEY, a INT, s TEXT);
             CREATE INDEX ixc_bin ON tc(a, s);
             CREATE INDEX ixc_nc ON tc(a, s COLLATE NOCASE);
             INSERT INTO tc VALUES
                 (1, 1, 'a'), (2, 1, 'B'), (3, 1, 'c'), (4, 1, 'D'), (5, 1, 'z'), (6, 1, 'Z'),
                 (7, 2, 'a'), (8, 2, 'B'), (9, 2, 'y'), (10, 2, 'Z');
             CREATE TABLE trt(id INTEGER PRIMARY KEY, a INT, s TEXT);
             CREATE INDEX ixrt ON trt(a, s COLLATE RTRIM);
             INSERT INTO trt VALUES (1, 1, 'a'), (2, 1, 'a '), (3, 1, char(97, 9));
             CREATE TABLE tn(id INTEGER PRIMARY KEY, a INT, b INT);
             CREATE INDEX ixn_a ON tn(a, b ASC);
             CREATE INDEX ixn_d ON tn(a, b DESC);
             CREATE INDEX ixnb_a ON tn(b ASC);
             CREATE INDEX ixnb_d ON tn(b DESC);
             INSERT INTO tn VALUES (1, 1, NULL), (2, 1, 10), (3, 1, 20), (4, 1, 30);
             CREATE TABLE tt(id INTEGER PRIMARY KEY, a INT, b INT);
             CREATE INDEX ixt ON tt(a, b);
             INSERT INTO tt VALUES (1, 1, 10), (2, 1, 20), (3, 1, 10), (4, 1, 20), (5, 1, 30);
             CREATE TABLE tv(id INTEGER PRIMARY KEY, a INT, b INT, v INT GENERATED ALWAYS AS (b * -1) VIRTUAL);
             CREATE INDEX ixv ON tv(a, v);
             INSERT INTO tv(id, a, b) VALUES (1, 1, 5), (2, 1, 1), (3, 1, 9), (4, 1, 3);")?;
            // BINARY vs NOCASE collation mismatches must disable trim.
            assert_eq!(&*isp_query_tsv(db, "SELECT s FROM tc INDEXED BY ixc_bin WHERE a = 1 ORDER BY s COLLATE NOCASE ASC LIMIT 2")?.0, "a\nB\n");
            assert_eq!(&*isp_query_tsv(db, "SELECT lower(s) FROM tc INDEXED BY ixc_bin WHERE a = 1 ORDER BY s COLLATE NOCASE DESC LIMIT 2")?.0, "z\nz\n");
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT s FROM tc INDEXED BY ixc_nc WHERE a = 1 ORDER BY s ASC LIMIT 2"
                )?
                .0,
                "B\nD\n"
            );
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT s FROM tc INDEXED BY ixc_nc WHERE a = 1 ORDER BY s DESC LIMIT 2"
                )?
                .0,
                "z\nc\n"
            );
            let (nc_ok, nc_plan) = isp_query_tsv(
                db,
                "SELECT s FROM tc INDEXED BY ixc_nc WHERE a = 2 ORDER BY s COLLATE NOCASE DESC LIMIT 2",
            )?;
            assert!(nc_ok == "Z\ny\n" && matches!(nc_plan, Plan::IndexEq));
            // RTRIM vs BINARY mismatch ('a\t' < 'a ' in BINARY, 'a ' == 'a' < 'a\t' in RTRIM).
            assert_eq!(&*isp_query_tsv(db, "SELECT id FROM trt INDEXED BY ixrt WHERE a = 1 ORDER BY s COLLATE BINARY ASC LIMIT 2")?.0, "1\n3\n");
            assert_eq!(&*isp_query_tsv(db, "SELECT id FROM trt INDEXED BY ixrt WHERE a = 1 ORDER BY s COLLATE RTRIM DESC LIMIT 1")?.0, "3\n");
            // NULLS FIRST / NULLS LAST and range queries excluding NULLs.
            let null_orders = [
                "ORDER BY b ASC LIMIT 2",
                "ORDER BY b DESC LIMIT 2",
                "ORDER BY b DESC LIMIT 4",
                "ORDER BY b ASC NULLS LAST LIMIT 2",
                "ORDER BY b DESC NULLS FIRST LIMIT 2",
            ];
            for &ord in null_orders.iter() {
                let (want, _) = isp_query_tsv(
                    db,
                    &Str::from(format!(
                        "SELECT id, b FROM tn NOT INDEXED WHERE a = 1 {ord}"
                    )),
                )?;
                for &hint in ["INDEXED BY ixn_a", "INDEXED BY ixn_d"].iter() {
                    assert_eq!(
                        &*isp_query_tsv(
                            db,
                            &Str::from(format!("SELECT id, b FROM tn {hint} WHERE a = 1 {ord}"))
                        )?
                        .0,
                        &*want
                    );
                }
            }
            for &hint in ["INDEXED BY ixnb_a", "INDEXED BY ixnb_d"].iter() {
                assert_eq!(
                    &*isp_query_tsv(
                        db,
                        &Str::from(format!(
                            "SELECT id FROM tn {hint} WHERE b < 25 ORDER BY b ASC LIMIT 5"
                        ))
                    )?
                    .0,
                    "2\n3\n"
                );
                assert_eq!(
                    &*isp_query_tsv(
                        db,
                        &Str::from(format!(
                            "SELECT id FROM tn {hint} WHERE b < 25 ORDER BY b DESC LIMIT 5"
                        ))
                    )?
                    .0,
                    "3\n2\n"
                );
            }
            // Ties: key multiset matches full sort, fast_paths 0/1 match, multi-column tie-break & DISTINCT stay exact.
            assert_eq!(
                &*isp_query_tsv(db, "SELECT b FROM tt WHERE a = 1 ORDER BY b DESC LIMIT 3")?.0,
                "30\n20\n20\n"
            );
            let (t1, _) = isp_query_tsv(
                db,
                "SELECT id, b FROM tt WHERE a = 1 ORDER BY b DESC LIMIT 2",
            )?;
            let _ = db.exec("PRAGMA bsqlite_fast_paths = 0")?;
            let (t0, _) = isp_query_tsv(
                db,
                "SELECT id, b FROM tt WHERE a = 1 ORDER BY b DESC LIMIT 2",
            )?;
            let _ = db.exec("PRAGMA bsqlite_fast_paths = 1")?;
            assert_eq!(&*t1, &*t0);
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT id FROM tt WHERE a = 1 ORDER BY b DESC, id ASC LIMIT 2"
                )?
                .0,
                "5\n2\n"
            );
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT DISTINCT b FROM tt WHERE a = 1 ORDER BY b DESC LIMIT 2"
                )?
                .0,
                "30\n20\n"
            );
            // Virtual generated column key stays exact.
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT id, v FROM tv INDEXED BY ixv WHERE a = 1 ORDER BY v DESC LIMIT 2"
                )?
                .0,
                "2\t-1\n4\t-3\n"
            );
            // Fallible projection on an evicted row must still raise IntegerOverflow (parity with untrimmed index scan):
            // reverse-direction LIMIT 1 would skip k=2 if trimmed; same-direction drops k=2 at `beats_heap_top`.
            let _ = db.exec(
                "CREATE TABLE tove(k INT, v INT);
             CREATE INDEX ix_tove ON tove(k);
             CREATE INDEX ix_tove_d ON tove(k DESC);
             INSERT INTO tove VALUES (2, -9223372036854775808), (1, 7), (3, 9);",
            )?;
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT abs(v) FROM tove INDEXED BY ix_tove WHERE k > 0 ORDER BY k ASC LIMIT 1"
                )?
                .0,
                "7\n"
            );
            assert_eq!(&*isp_query_tsv(db, "SELECT abs(v) FROM tove INDEXED BY ix_tove_d WHERE k > 0 ORDER BY k DESC LIMIT 1")?.0, "9\n");
            assert!(
                (match 'try_4: {
                    let _ = match db.query("SELECT abs(v) FROM tove INDEXED BY ix_tove WHERE k > 0 ORDER BY k DESC LIMIT 1") { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::IntegerOverflow),
                })
            );
            assert!(
                (match 'try_5: {
                    let _ = match db.query("SELECT abs(v) FROM tove INDEXED BY ix_tove_d WHERE k > 0 ORDER BY k ASC LIMIT 1") { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::IntegerOverflow),
                })
            );
            // Large table exceeding INDEX_PROBE_CAP (256): trimmed LIMIT 3 stays on IndexEq and reads far fewer pages.
            let mut pad = Str::new();
            for _ in 0u64..80 {
                pad.push_str("p");
            }
            let _ = db.exec("CREATE TABLE big(id INTEGER PRIMARY KEY, a INT, b INT, pad TEXT); CREATE INDEX ixbig ON big(a, b);")?;
            let mut ins_big = Str::lit("INSERT INTO big VALUES");
            for i in 1i64..21 {
                if i > 1 {
                    ins_big.push_str(",");
                }
                ins_big.push_str(&Str::from(format!("({i},0,{i},'{pad}')")));
            }
            for i in 1i64..401 {
                let id = 100 + i;
                ins_big.push_str(&Str::from(format!(",({id},1,{i},'{pad}')")));
            }
            for i in 1i64..21 {
                let id = 600 + i;
                ins_big.push_str(&Str::from(format!(",({id},2,{i},'{pad}')")));
            }
            let _ = db.exec(&ins_big)?;
        }
        let ro1 = Database::open("/isp_edge.db")?;
        let mut ro1_scope = Scoped::new(ro1, Database::close);
        let ro1 = &mut *ro1_scope;
        assert_eq!(probe_budget(&ro1.session.pager), INDEX_PROBE_CAP);
        let r_start = ro1.session.pager.requests;
        let (top3_d, p_d) = isp_query_tsv(
            ro1,
            "SELECT id, b FROM big WHERE a = 1 ORDER BY b DESC LIMIT 3",
        )?;
        let trim_reqs = ro1.session.pager.requests - r_start;
        assert!(top3_d == "500\t400\n499\t399\n498\t398\n" && matches!(p_d, Plan::IndexEq));
        let ro2 = Database::open("/isp_edge.db")?;
        let mut ro2_scope = Scoped::new(ro2, Database::close);
        let ro2 = &mut *ro2_scope;
        let s_start = ro2.session.pager.requests;
        let (top3_ref, p_ref) = isp_query_tsv(
            ro2,
            "SELECT id, b FROM big NOT INDEXED WHERE a = 1 ORDER BY b DESC LIMIT 3",
        )?;
        let scan_reqs = ro2.session.pager.requests - s_start;
        assert!(top3_ref == top3_d && !matches!(p_ref, Plan::IndexEq));
        assert!(trim_reqs * 2 < scan_reqs);
        let (top3_a, p_a) = isp_query_tsv(
            ro1,
            "SELECT id, b FROM big WHERE a = 1 ORDER BY b ASC LIMIT 3",
        )?;
        assert!(top3_a == "101\t1\n102\t2\n103\t3\n" && matches!(p_a, Plan::IndexEq));
        let (rng3, p_rng) = isp_query_tsv(
            ro1,
            "SELECT id, b FROM big WHERE a = 1 AND b <= 250 ORDER BY b DESC LIMIT 3",
        )?;
        assert!(rng3 == "350\t250\n349\t249\n348\t248\n" && matches!(p_rng, Plan::IndexRange));
        // LIMIT exceeding probe_budget falls back cleanly without bypassing the cap; forced LIMIT stays bounded.
        let (u300, pu300) = isp_query_tsv(
            ro1,
            "SELECT id, b FROM big WHERE a = 1 ORDER BY b DESC LIMIT 300",
        )?;
        let (r300, _) = isp_query_tsv(
            ro1,
            "SELECT id, b FROM big NOT INDEXED WHERE a = 1 ORDER BY b DESC LIMIT 300",
        )?;
        assert!(u300 == r300 && matches!(pu300, Plan::TableScan));
        let (all_big, _) = isp_query_tsv(
            ro1,
            "SELECT id, b FROM big WHERE a = 1 ORDER BY b DESC LIMIT 9999999",
        )?;
        let (all_ref, _) = isp_query_tsv(
            ro1,
            "SELECT id, b FROM big NOT INDEXED WHERE a = 1 ORDER BY b DESC LIMIT 9999999",
        )?;
        assert_eq!(&*all_big, &*all_ref);
        let (f300, pf300) = isp_query_tsv(
            ro1,
            "SELECT id, b FROM big INDEXED BY ixbig WHERE a = 1 ORDER BY b DESC LIMIT 300",
        )?;
        assert!(f300 == r300 && matches!(pf300, Plan::IndexEq));
        Ok(())
    }
}

#[test]
fn index_rowids_rev_and_probe_budget_cap_0_overflow_keys_tiny_pool_cycles_depth_duplicate_and_stale()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Overflowing 600-byte keys on 512-byte pages under a 4-frame pool.
        {
            let db = Database::open_writer("/isp_ov.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE tov(id INTEGER PRIMARY KEY, k TEXT); CREATE INDEX ix_tov ON tov(k); BEGIN;")?;
            for i in 0u64..24 {
                let mut key = vec![0x6d; 600];
                key[0] = (0x61 + i as u8);
                ix_exec_param(
                    db,
                    "INSERT INTO tov VALUES(?1, ?2)",
                    &[OwnedVal::Int((i + 1) as i64), OwnedVal::Text(key)],
                )?;
            }
            let _ = db.exec("COMMIT;")?;
            let _ = db.exec("PRAGMA cache_size=4;")?;
            let (got, _) = isp_query_tsv(
                db,
                "SELECT id FROM tov WHERE k > 'd' ORDER BY k DESC LIMIT 3",
            )?;
            let (want, _) = isp_query_tsv(
                db,
                "SELECT id FROM tov NOT INDEXED WHERE k > 'd' ORDER BY k DESC LIMIT 3",
            )?;
            assert_eq!(&*got, &*want);
        }
        let ov_root = isp_index_root("/isp_ov.db", "ix_tov")?;
        {
            let p = test_pager("/isp_ov.db", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let all_plan = IndexPlan {
                root: ov_root,
                arity: 1,
                access: IndexAccess::All,
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            let req0 = p.requests;
            let mut empty_out: Vec<i64> = Vec::new();
            index_rowids_rev(p, &all_plan, b"", 0, &mut empty_out)?;
            assert!(empty_out.is_empty() && p.requests == req0);
            let lo = Edge {
                value: Val::LitText { off: 0, len: 1 },
                inclusive: false,
            };
            let hi = Edge {
                value: Val::LitText { off: 1, len: 1 },
                inclusive: true,
            };
            let bnd_plan = IndexPlan {
                root: ov_root,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(lo),
                        hi: Some(hi),
                        equal: false,
                    },
                ),
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            let miss_lo = Edge {
                value: Val::LitText { off: 2, len: 1 },
                inclusive: false,
            };
            let miss_plan = IndexPlan {
                root: ov_root,
                arity: 1,
                access: IndexAccess::Bounded(
                    IndexKey {
                        column: 0,
                        coll: Collation::Binary,
                        desc: false,
                    },
                    Affinity::Text,
                    Bounds {
                        lo: Some(miss_lo),
                        hi: None,
                        equal: false,
                    },
                ),
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            let mut miss_out: Vec<i64> = Vec::new();
            index_rowids_rev(p, &miss_plan, b"ctz", 10, &mut miss_out)?;
            assert_eq!(miss_out.len() as u64, 0);
            for &plan in [all_plan, bnd_plan].iter() {
                let mut fwd: Vec<i64> = Vec::new();
                index_rowids(p, &plan, b"ctz", 100, &mut fwd)?;
                fwd.reverse();
                for &cap in [1u64, 5u64, 17u64, 100u64].iter() {
                    let mut rev: Vec<i64> = Vec::new();
                    index_rowids_rev(p, &plan, b"ctz", cap, &mut rev)?;
                    let want_len = if cap < fwd.len() as u64 {
                        cap
                    } else {
                        fwd.len() as u64
                    };
                    assert!(isp_eq_i64(&rev, &(&fwd)[..want_len as usize]));
                }
            }
            // Two-phase LIKE plan is rejected cleanly by index_rowids_rev.
            let sp = CompositeSpec {
                eq_count: 0,
                has_range: true,
                like_byte: 0x61,
                eq_keys: [EMPTY_INDEX_KEY; 4],
                eq_affs: [Affinity::None; 4],
                eq_vals: [BoundVal::Lit(Val::Null); 4],
                range_key: EMPTY_INDEX_KEY,
                range_aff: Affinity::None,
                range_lo: None,
                range_hi: None,
            };
            let like_plan = IndexPlan {
                root: ov_root,
                arity: 1,
                access: IndexAccess::Composite(sp),
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            let mut lo_out: Vec<i64> = Vec::new();
            assert!(
                (match 'try_6: {
                    match index_rowids_rev(p, &like_plan, b"", 4, &mut lo_out) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Unsupported),
                })
            );
        }
        // Cycles, bad root/page kind, and depth > MAX_BTREE_DEPTH fail closed.
        let mut img_cyc = numbered_pages(8)?;
        isp_put_empty_idx_interior(&mut img_cyc, 2, 2);
        isp_put_empty_idx_interior(&mut img_cyc, 3, 4);
        isp_put_empty_idx_interior(&mut img_cyc, 4, 3);
        let tbl_off: u64 = 4 * 512;
        for i in 0u64..8 {
            img_cyc[(tbl_off + i) as usize] = 0;
        }
        img_cyc[tbl_off as usize] = PAGE_LEAF_TABLE;
        h_put_be16(&mut img_cyc, tbl_off + 5, 512);
        fs::write("/isp_cyc.db", &img_cyc)?;
        {
            let p = test_pager("/isp_cyc.db", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert_eq!(probe_budget(p), INDEX_PROBE_CAP);
            for &bad_root in [0u32, 1u32, 2u32, 3u32, 5u32].iter() {
                let bp = IndexPlan {
                    root: bad_root,
                    arity: 1,
                    access: IndexAccess::All,
                    tail: IndexTail::Rowid,
                    unique_eq: false,
                    all_stripped: false,
                };
                let mut out: Vec<i64> = Vec::new();
                assert!(
                    (match 'try_7: {
                        match index_rowids_rev(p, &bp, b"", 4, &mut out) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
            }
            let oob = IndexPlan {
                root: 99,
                arity: 1,
                access: IndexAccess::All,
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            let mut oob_out: Vec<i64> = Vec::new();
            assert!(
                (match 'try_8: {
                    match index_rowids_rev(p, &oob, b"", 4, &mut oob_out) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Truncated),
                })
            );
        }
        let mut img_deep = numbered_pages(40)?;
        for pg in 2u32..35 {
            isp_put_empty_idx_interior(&mut img_deep, pg, pg + 1);
        }
        let leaf_off: u64 = 34 * 512;
        for i in 0u64..8 {
            img_deep[(leaf_off + i) as usize] = 0;
        }
        img_deep[leaf_off as usize] = PAGE_LEAF_INDEX;
        h_put_be16(&mut img_deep, leaf_off + 5, 512);
        fs::write("/isp_deep.db", &img_deep)?;
        {
            let p = test_pager("/isp_deep.db", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let dp = IndexPlan {
                root: 2,
                arity: 1,
                access: IndexAccess::All,
                tail: IndexTail::Rowid,
                unique_eq: false,
                all_stripped: false,
            };
            let mut out: Vec<i64> = Vec::new();
            assert!(
                (match 'try_9: {
                    match index_rowids_rev(p, &dp, b"", 4, &mut out) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
        }
        let img_mid = numbered_pages(400)?;
        fs::write("/isp_mid.db", &img_mid)?;
        {
            let p = test_pager("/isp_mid.db", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert_eq!(probe_budget(p), 400);
        }
        // Corrupt duplicate rowid in a trimmed scan fails Corrupt.
        {
            let w = Database::open_writer("/isp_dup.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=512; CREATE TABLE td(id INTEGER PRIMARY KEY, a INT, b INT); CREATE INDEX ixd ON td(a, b); INSERT INTO td VALUES (1, 1, 10), (2, 1, 20);")?;
        }
        let dup_root = isp_index_root("/isp_dup.db", "ixd")?;
        let mut dup_img = fs::read("/isp_dup.db")?;
        let dup_rows: Vec<WriteRow> = vec![
            WriteRow {
                id: 1,
                vals: vec![OwnedVal::Int(1), OwnedVal::Int(10)],
            },
            WriteRow {
                id: 1,
                vals: vec![OwnedVal::Int(1), OwnedVal::Int(20)],
            },
        ];
        pack_tree(
            &mut dup_img,
            512,
            dup_root,
            PayloadKind::Index,
            &dup_rows,
            &Vec::new(),
            &vec![0, 1, -2],
        )?;
        fs::write("/isp_dup.db", &dup_img)?;
        {
            let ro = Database::open("/isp_dup.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td INDEXED BY ixd WHERE a = 1 ORDER BY b DESC LIMIT 2"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td INDEXED BY ixd WHERE a = 1 ORDER BY b ASC LIMIT 2"
            ));
        }
        // Stale index key truncated at LIMIT cap fails Corrupt instead of silently dropping row 3.
        {
            let w = Database::open_writer("/isp_stale_trim.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE ts(id INTEGER PRIMARY KEY, a TEXT, b INT); CREATE INDEX ixs ON ts(a, b); INSERT INTO ts VALUES (1, 'k001', 100), (2, 'k001', 90), (3, 'k001', 80);")?;
        }
        let ts_root = jp_table_root("/isp_stale_trim.db", "ts")?;
        let mut ts_img = fs::read("/isp_stale_trim.db")?;
        let mut ts_leaves: Vec<u32> = Vec::new();
        jp_collect_table_leaves(&ts_img, ts_root, &mut ts_leaves)?;
        assert_eq!(
            jp_patch_in_pages(
                &mut ts_img,
                &ts_leaves,
                &[0x6b, 0x30, 0x30, 0x31, 100],
                3,
                0x32
            ),
            1
        );
        fs::write("/isp_stale_trim.db", &ts_img)?;
        {
            let ro = Database::open("/isp_stale_trim.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM ts WHERE a = 'k001' ORDER BY b DESC LIMIT 2"
            ));
            Ok(())
        }
    }
}

pub fn isp_assert_fast_eq(db: &mut Database, sql: &str) -> Result<(Str, Plan), Error> {
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 1")?;
    let fast = isp_query_tsv(db, sql)?;
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 0")?;
    let slow = isp_query_tsv(db, sql)?;
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 1")?;
    assert_eq!(&*fast.0, &*slow.0);
    Ok(fast)
}

pub fn isp_assert_num_int(v: LocalNum, want: i64) {
    assert!(matches!(v, LocalNum::Int(got) if got == want));
}

#[test]
fn local_scan_header_cache_tail_aligned_integer_reads_and_between_bounds() -> TestResult {
    let rec_a: [u8; 18] = [
        8, 1, 2, 3, 4, 8, 9, 0, 0xfb, 0xfe, 0xd4, 0xfe, 0xee, 0x90, 0xff, 0xf0, 0xbd, 0xc0,
    ];
    let rec_b: [u8; 10] = [3, 5, 1, 0x80, 0, 0, 0, 0, 1, 0xff];
    let rec_c: [u8; 12] = [3, 1, 6, 0x80, 0x80, 0, 0, 0, 0, 0, 0, 1];
    let rec_short: [u8; 7] = [3, 1, 3, 0xd6, 0xff, 0xff, 0xfe];
    let mut rec_128 = vec![0x61; 128];
    rec_128[0] = 4;
    rec_128[1] = 127;
    rec_128[2] = 127;
    rec_128[3] = 33;
    let rec_8: [u8; 8] = [3, 1, 4, 0xfb, 0xff, 0xff, 0xff, 0xff];
    let mut rec_127 = vec![0x62; 127];
    rec_127[0] = 4;
    rec_127[1] = 127;
    rec_127[2] = 125;
    rec_127[3] = 33;
    let rec_h0 = [0; 8];
    let rec_h1: [u8; 8] = [1, 0, 0, 0, 0, 0, 0, 0];
    let mut f = LocalFields::empty();
    assert!(matches!(f.read(&rec_a, 33), Err(_)));
    f.read(&rec_a, 0)?;
    assert_eq!(f.count, 0);
    f.read(&rec_a, 2)?;
    assert_eq!(f.count, 2);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(0)), -5);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(1)), -300);
    f.read(&rec_a, 7)?;
    assert!(f.count == 7 && f.offs[3] == 14);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(0)), -5);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(1)), -300);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(2)), -70000);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(3)), -1000000);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(4)), 0);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(5)), 1);
    assert!(matches!(
        f.num(&rec_a, 1, LocalCol::Field(6)),
        LocalNum::Null
    ));
    let mut data = 0u64;
    let mut bytes = 0u64;
    let mut vals: Vec<OwnedVal> = Vec::new();
    f.own(
        &rec_a,
        1,
        LocalCol::Field(3),
        Affinity::Integer,
        1024,
        &mut data,
        &mut bytes,
        &mut vals,
    )?;
    assert!(vals.len() == 1 && matches!(&vals[0], OwnedVal::Int(v) if *v == -1000000));
    f.read(&rec_b, 2)?;
    assert!(f.count == 2 && f.offs[1] == 9);
    isp_assert_num_int(f.num(&rec_b, 1, LocalCol::Field(0)), -140737488355327);
    isp_assert_num_int(f.num(&rec_b, 1, LocalCol::Field(1)), -1);
    f.read(&rec_a, 4)?;
    assert!(f.count == 4 && f.offs[3] == 14);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(0)), -5);
    isp_assert_num_int(f.num(&rec_a, 1, LocalCol::Field(3)), -1000000);
    f.read(&rec_b, 2)?;
    assert!(f.count == 2 && f.offs[1] == 9);
    isp_assert_num_int(f.num(&rec_b, 1, LocalCol::Field(0)), -140737488355327);
    isp_assert_num_int(f.num(&rec_b, 1, LocalCol::Field(1)), -1);
    f.read(&rec_c, 2)?;
    assert_eq!(f.count, 2);
    isp_assert_num_int(f.num(&rec_c, 1, LocalCol::Field(0)), -128);
    isp_assert_num_int(f.num(&rec_c, 1, LocalCol::Field(1)), -9223372036854775807);
    f.read(&rec_short, 2)?;
    assert_eq!(f.count, 2);
    isp_assert_num_int(f.num(&rec_short, 1, LocalCol::Field(0)), -42);
    isp_assert_num_int(f.num(&rec_short, 1, LocalCol::Field(1)), -2);
    f.read(&rec_128, 3)?;
    assert!(f.count == 3 && f.offs[0] == 4 && f.offs[1] == 61 && f.offs[2] == 118);
    assert!(matches!(
        f.num(&rec_128, 1, LocalCol::Field(0)),
        LocalNum::Other
    ));
    f.read(&rec_8, 2)?;
    assert_eq!(f.count, 2);
    f.read(&rec_8, 2)?;
    assert_eq!(f.count, 2);
    isp_assert_num_int(f.num(&rec_8, 1, LocalCol::Field(0)), -5);
    isp_assert_num_int(f.num(&rec_8, 1, LocalCol::Field(1)), -1);
    f.read(&rec_127, 3)?;
    assert_eq!(f.count, 3);
    f.read(&rec_127, 3)?;
    assert!(f.count == 3 && f.offs[0] == 4 && f.offs[1] == 61 && f.offs[2] == 117);
    assert!(matches!(f.read(&rec_h0, 1), Err(_)));
    assert!(matches!(f.read(&rec_h1, 1), Err(_)));
    f.read(&rec_b, 2)?;
    assert!(f.count == 2 && f.offs[1] == 9);
    let rec_b_long: [u8; 11] = [3, 5, 1, 0x80, 0, 0, 0, 0, 1, 0xff, 0];
    f.read(&rec_b_long, 1)?;
    assert_eq!(f.count, 1);
    f.read(&rec_b, 2)?;
    assert!(f.count == 2 && f.offs[1] == 9);
    isp_assert_num_int(f.num(&rec_b, 1, LocalCol::Field(0)), -140737488355327);
    isp_assert_num_int(f.num(&rec_b, 1, LocalCol::Field(1)), -1);
    assert!(matches!(f.read(&rec_b_long, 2), Err(_)));
    let rec_bad_tail: [u8; 10] = [3, 1, 10, 1, 0, 0, 0, 0, 0, 0];
    f.read(&rec_bad_tail, 1)?;
    assert_eq!(f.count, 1);
    assert!(matches!(f.read(&rec_bad_tail, 2), Err(_)));
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/isp_bet.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "PRAGMA page_size=512;
                 CREATE TABLE tbi(id INTEGER PRIMARY KEY, score INTEGER, tag INTEGER);
                 INSERT INTO tbi VALUES
                     (1, -9223372036854775807, 0), (2, -2001, 0), (3, -2000, 0), (4, 0, 0),
                     (5, 1, 0), (6, 5, 0), (7, 2000, 0), (8, 2001, 0),
                     (9, 9223372036854775807, 0), (10, NULL, 0);
                 CREATE TABLE tbm(id INTEGER PRIMARY KEY, score INTEGER, txt TEXT, rl REAL);
                 INSERT INTO tbm VALUES
                     (1, 1.5, '1', 9007199254740992.0),
                     (2, '2', '10', 1.5),
                     (3, 'abc', '2', 5),
                     (4, X'01', '9', 4),
                     (5, 0, 1, 0),
                     (6, 2, 2, 2.5),
                     (7, 10, NULL, 10.0);",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(id), SUM(score) FROM tbi WHERE score BETWEEN -2000 AND 2000",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(score) FROM tbi WHERE score BETWEEN +1 AND +5",
            )?;
            let _ =
                isp_assert_fast_eq(db, "SELECT COUNT(*) FROM tbi WHERE score BETWEEN 10 AND 5")?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*) FROM tbi WHERE score NOT BETWEEN -2000 AND 2000",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*) FROM tbi WHERE score BETWEEN -9223372036854775807 AND 9223372036854775807",
            )?;
            let _ = isp_assert_fast_eq(db, "SELECT COUNT(*) FROM tbi WHERE id BETWEEN -5 AND 5")?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT id, score FROM tbi WHERE score BETWEEN -2000 AND 2000 ORDER BY score LIMIT 4",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*) FROM tbi WHERE score BETWEEN -(-9223372036854775807) AND 9223372036854775807",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*) FROM tbi WHERE score BETWEEN -9223372036854775808 AND -(-9223372036854775808)",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT tag, MIN(score) FROM tbi WHERE score BETWEEN -1 AND 0 GROUP BY tag",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(id) FROM tbm WHERE score BETWEEN 0 AND 10",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(id) FROM tbm WHERE txt BETWEEN 1 AND 9",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(id) FROM tbm WHERE rl BETWEEN 1 AND 10",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*) FROM tbm WHERE rl BETWEEN 9007199254740992 AND 9007199254740993",
            )?;
        }
        {
            let p = Pager::open("/isp_bet.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(tbi_i) = s.table_index("tbi") else {
                return Err(Error::NotFound.into());
            };
            let Some(tbm_i) = s.table_index("tbm") else {
                return Err(Error::NotFound.into());
            };
            let tbi = TableRef {
                cols: &s.tables[tbi_i as usize].cols,
                rowid_alias: s.tables[tbi_i as usize].rowid_alias,
                root: s.tables[tbi_i as usize].root,
                without_rowid: false,
                generated: None,
            };
            let tbm = TableRef {
                cols: &s.tables[tbm_i as usize].cols,
                rowid_alias: s.tables[tbm_i as usize].rowid_alias,
                root: s.tables[tbm_i as usize].root,
                without_rowid: false,
                generated: None,
            };
            let q1 = t5_bound_query(
                "SELECT COUNT(*) FROM tbi WHERE score BETWEEN -2000 AND 2000",
                tbi,
            )?;
            assert!(matches!(local_filter(&q1, tbi, q1.filter), None));
            assert!(matches!(agg_filter(&q1, tbi, q1.filter), Some(_)));
            let q2 = t5_bound_query(
                "SELECT COUNT(*) FROM tbi WHERE score BETWEEN +1 AND +5",
                tbi,
            )?;
            assert!(matches!(agg_filter(&q2, tbi, q2.filter), Some(_)));
            let q3 = t5_bound_query(
                "SELECT COUNT(*) FROM tbi WHERE score NOT BETWEEN -2000 AND 2000",
                tbi,
            )?;
            assert!(matches!(agg_filter(&q3, tbi, q3.filter), None));
            let q4 = t5_bound_query(
                "SELECT COUNT(*) FROM tbi WHERE score BETWEEN -9223372036854775808 AND -(-9223372036854775808)",
                tbi,
            )?;
            assert!(matches!(agg_filter(&q4, tbi, q4.filter), None));
            let q5 = t5_bound_query(
                "SELECT COUNT(*) FROM tbi WHERE score BETWEEN -(1 COLLATE BINARY) AND 5",
                tbi,
            )?;
            assert!(matches!(agg_filter(&q5, tbi, q5.filter), None));
            let q6 = t5_bound_query("SELECT COUNT(*) FROM tbm WHERE txt BETWEEN 1 AND 9", tbm)?;
            assert!(matches!(agg_filter(&q6, tbm, q6.filter), None));
            let q7 = t5_bound_query("SELECT COUNT(*) FROM tbm WHERE rl BETWEEN 1 AND 10", tbm)?;
            assert!(matches!(agg_filter(&q7, tbm, q7.filter), None));
            let q8 = t5_bound_query(
                "SELECT COUNT(*) FROM tbi WHERE score BETWEEN -2000 AND 2000 WINDOW w AS (ORDER BY tag)",
                tbi,
            )?;
            assert!(matches!(agg_filter(&q8, tbi, q8.filter), None));
            let q9 = t5_bound_query(
                "SELECT COUNT(*) FROM tbi WHERE id = 3 AND score BETWEEN -2000 AND 2000",
                tbi,
            )?;
            assert!(matches!(agg_filter(&q9, tbi, q9.filter), None));
            let q10 = t5_bound_query(
                "SELECT COUNT(*) FROM tbi WHERE id BETWEEN 1 AND 5 AND score BETWEEN -2000 AND 2000",
                tbi,
            )?;
            assert!(matches!(agg_filter(&q10, tbi, q10.filter), None));
            // Non-rowid BETWEEN remains gated out of `agg_filter` on grouped/sampled/bounded scans (see `local_scan.blood:agg_filter`).
            let q11 = t5_bound_query(
                "SELECT tag, MIN(score) FROM tbi WHERE score BETWEEN -1 AND 0 GROUP BY tag",
                tbi,
            )?;
            assert!(matches!(agg_filter(&q11, tbi, q11.filter), None));
        }
        {
            let src = fs::read("/isp_bet.db")?;
            fs::write("/isp_upd1.db", &src)?;
            fs::write("/isp_upd0.db", &src)?;
        }
        let u1 = {
            let db1 = Database::open_writer("/isp_upd1.db", "")?;
            let mut db1_scope = Scoped::new(db1, Database::close);
            let db1 = &mut *db1_scope;
            let _ = db1.exec("PRAGMA bsqlite_fast_paths = 1")?;
            let _ = db1.exec("UPDATE tbi SET tag = 99 WHERE score BETWEEN -2000 AND 2000")?;
            let (rows, _) = isp_query_tsv(db1, "SELECT id, tag FROM tbi ORDER BY id")?;
            assert_eq!(
                connection_int(db1, "SELECT COUNT(*) FROM tbi WHERE tag = 99")?,
                5
            );
            rows
        };
        let u0 = {
            let db0 = Database::open_writer("/isp_upd0.db", "")?;
            let mut db0_scope = Scoped::new(db0, Database::close);
            let db0 = &mut *db0_scope;
            let _ = db0.exec("PRAGMA bsqlite_fast_paths = 0")?;
            let _ = db0.exec("UPDATE tbi SET tag = 99 WHERE score BETWEEN -2000 AND 2000")?;
            let (rows, _) = isp_query_tsv(db0, "SELECT id, tag FROM tbi ORDER BY id")?;
            rows
        };
        assert_eq!(&*u1, &*u0);
        {
            let db = Database::open_writer("/isp_tc.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE tc(score INTEGER, v INTEGER); INSERT INTO tc VALUES (3, 20000000);")?;
        }
        let tc_root = {
            let p = Pager::open("/isp_tc.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("tc") else {
                return Err(Error::NotFound.into());
            };
            s.tables[ti as usize].root
        };
        let mut tc_img = fs::read("/isp_tc.db")?;
        let base: u64 = (tc_root as u64 - 1) * 512;
        let mut hits = 0u64;
        for off in base..(base + 509) {
            if tc_img[off as usize] == 3
                && tc_img[(off + 1) as usize] == 1
                && tc_img[(off + 2) as usize] == 4
                && tc_img[(off + 3) as usize] == 3
            {
                tc_img[(off + 2) as usize] = 6;
                hits += 1;
            }
        }
        assert_eq!(hits, 1);
        fs::write("/isp_tc_bad.db", &tc_img)?;
        {
            let bad = Database::open("/isp_tc_bad.db")?;
            let mut bad_scope = Scoped::new(bad, Database::close);
            let bad = &mut *bad_scope;
            let _ = bad.exec("PRAGMA bsqlite_fast_paths = 1")?;
            assert!(isp_is_corrupt(
                bad,
                "SELECT v FROM tc WHERE score BETWEEN 1 AND 2 ORDER BY score LIMIT 1"
            ));
            assert!(isp_is_corrupt(
                bad,
                "SELECT COUNT(*), SUM(v) FROM tc WHERE score BETWEEN 1 AND 2"
            ));
            assert!(isp_is_corrupt(
                bad,
                "SELECT COUNT(*) FROM tc WHERE score BETWEEN 1 AND 2 WINDOW w AS (PARTITION BY v)"
            ));
            assert!(isp_is_corrupt(
                bad,
                "SELECT COUNT(*) FROM tc WHERE score BETWEEN 1 AND 2 WINDOW w AS (ORDER BY v)"
            ));
            let _ = isp_assert_fast_eq(
                bad,
                "SELECT COUNT(*), SUM(score) FROM tc WHERE score BETWEEN 1 AND 2",
            )?;
            let win_queries: &[Str] = &[
                Str::lit("SELECT COUNT(*) FROM tc WINDOW w AS (PARTITION BY v)"),
                Str::lit("SELECT COUNT(*) FROM tc WINDOW w AS (ORDER BY v)"),
                Str::lit("SELECT score FROM tc WINDOW w AS (PARTITION BY v) ORDER BY score"),
                Str::lit(
                    "SELECT score FROM tc WINDOW w AS (PARTITION BY v) ORDER BY score LIMIT 1",
                ),
                Str::lit(
                    "SELECT score FROM tc WHERE score BETWEEN 1 AND 2 WINDOW w AS (PARTITION BY v) ORDER BY score",
                ),
                Str::lit("SELECT score FROM tc WINDOW w AS (PARTITION BY v)"),
            ];
            for &fp in ["0", "1"].iter() {
                let _ = bad.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp}")))?;
                for wq in win_queries.iter() {
                    assert!(isp_is_corrupt(bad, wq));
                    assert!(isp_step_is_corrupt(bad, wq));
                }
            }
            let (cnt_ok, _) = isp_query_tsv(bad, "SELECT COUNT(*) FROM tc")?;
            assert_eq!(&*cnt_ok, "1\n");
        }
        {
            let dbi = Database::open_writer("/isp_tc_ix.db", "")?;
            let mut dbi_scope = Scoped::new(dbi, Database::close);
            let dbi = &mut *dbi_scope;
            let _ = dbi.exec("PRAGMA page_size=512; CREATE TABLE tc(score INTEGER, v INTEGER); CREATE INDEX ix_tc_score ON tc(score); INSERT INTO tc VALUES (3, 20000000);")?;
        }
        let tc_ix_root = {
            let p = Pager::open("/isp_tc_ix.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("tc") else {
                return Err(Error::NotFound.into());
            };
            let t_tc = TableRef {
                cols: &s.tables[ti as usize].cols,
                rowid_alias: s.tables[ti as usize].rowid_alias,
                root: s.tables[ti as usize].root,
                without_rowid: false,
                generated: None,
            };
            let src = ScanSpec {
                list_probe: RowidListProbe::Allow,
                root: t_tc.root,
                table: Some(ti),
                index: None,
            };
            let q_cnt = t5_bound_query("SELECT COUNT(*) FROM tc", t_tc)?;
            let q_cnt_w =
                t5_bound_query("SELECT COUNT(*) FROM tc WINDOW w AS (PARTITION BY v)", t_tc)?;
            assert!(is_count_star(&q_cnt));
            assert!(!is_count_star(&q_cnt_w));
            let q_eq = t5_bound_query("SELECT COUNT(*) FROM tc WHERE score = 3", t_tc)?;
            let q_eq_w = t5_bound_query(
                "SELECT COUNT(*) FROM tc WHERE score = 3 WINDOW w AS (PARTITION BY v)",
                t_tc,
            )?;
            let Some(ix_eq) = choose_index(&s, &q_eq, t_tc)? else {
                return Err(Error::Corrupt.into());
            };
            let Some(ix_eq_w) = choose_index(&s, &q_eq_w, t_tc)? else {
                return Err(Error::Corrupt.into());
            };
            assert!(is_count_star_eq(&q_eq, &ix_eq));
            assert!(!is_count_star_eq(&q_eq_w, &ix_eq_w));
            let q_ord = t5_bound_query("SELECT score FROM tc ORDER BY score", t_tc)?;
            let q_ord_w = t5_bound_query(
                "SELECT score FROM tc WINDOW w AS (PARTITION BY v) ORDER BY score",
                t_tc,
            )?;
            assert!(fast_topk_eligible(&q_ord, t_tc));
            assert!(!fast_topk_eligible(&q_ord_w, t_tc));
            let mut q_rng = t5_bound_query("SELECT score FROM tc", t_tc)?;
            let q_rng_w =
                t5_bound_query("SELECT score FROM tc WINDOW w AS (PARTITION BY v)", t_tc)?;
            let fr = range_projection(&q_rng, &src, &s);
            assert!(fr.count == 1 && fr.need == 1);
            q_rng.need = 2;
            let fr2 = range_projection(&q_rng, &src, &s);
            assert!(fr2.count == 1 && fr2.need == 2);
            q_rng.need_cmp = LOCAL_FIELDS + 1;
            assert_eq!(range_projection(&q_rng, &src, &s).count, 0);
            assert_eq!(range_projection(&q_rng_w, &src, &s).count, 0);
            t_tc.root
        };
        let mut tc_ix_img = fs::read("/isp_tc_ix.db")?;
        let ix_base: u64 = (tc_ix_root as u64 - 1) * 512;
        let mut ix_hits = 0u64;
        for off in ix_base..(ix_base + 509) {
            if tc_ix_img[off as usize] == 3
                && tc_ix_img[(off + 1) as usize] == 1
                && tc_ix_img[(off + 2) as usize] == 4
                && tc_ix_img[(off + 3) as usize] == 3
            {
                tc_ix_img[(off + 2) as usize] = 6;
                ix_hits += 1;
            }
        }
        assert_eq!(ix_hits, 1);
        fs::write("/isp_tc_ix_bad.db", &tc_ix_img)?;
        {
            let badi = Database::open("/isp_tc_ix_bad.db")?;
            let mut badi_scope = Scoped::new(badi, Database::close);
            let badi = &mut *badi_scope;
            for &fp in ["0", "1"].iter() {
                let _ = badi.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp}")))?;
                assert!(isp_is_corrupt(
                    badi,
                    "SELECT COUNT(*) FROM tc WHERE score = 3 WINDOW w AS (PARTITION BY v)"
                ));
                assert!(isp_is_corrupt(
                    badi,
                    "SELECT score FROM tc WHERE score = 3 WINDOW w AS (PARTITION BY v)"
                ));
                assert!(isp_step_is_corrupt(
                    badi,
                    "SELECT score FROM tc WHERE score = 3 WINDOW w AS (PARTITION BY v)"
                ));
            }
            let (cnt_ix, _) = isp_query_tsv(badi, "SELECT COUNT(*) FROM tc WHERE score = 3")?;
            assert_eq!(&*cnt_ix, "1\n");
            Ok(())
        }
    }
}

#[test]
fn index_scan_exhausted_probe_budget_aggregate_fast_path_fallback_and_safety() -> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/isp_fb.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE tf(id INTEGER PRIMARY KEY, score INTEGER, cat INTEGER, note TEXT); CREATE INDEX ix_tf_score ON tf(score); BEGIN;")?;
            for i in 0u64..400 {
                let note: Vec<u8> = vec![0x6e, 0x30 + (i % 5) as u8];
                ix_exec_param(
                    db,
                    "INSERT INTO tf VALUES(?1, ?2, ?3, ?4)",
                    &[
                        OwnedVal::Int((i + 1) as i64),
                        OwnedVal::Int(i as i64 - 200),
                        OwnedVal::Int((i % 7) as i64),
                        OwnedVal::Text(note),
                    ],
                )?;
            }
            let _ = db.exec(
                "INSERT INTO tf VALUES (401, NULL, 0, 'n0'), (402, NULL, 1, 'n1'); COMMIT;",
            )?;
            let (g1, p1) = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(id), SUM(score) FROM tf WHERE score BETWEEN -150 AND 150",
            )?;
            assert!(matches!(p1, Plan::TableScan));
            assert_eq!(&*g1, &*isp_query_tsv(db, "SELECT COUNT(*), SUM(id), SUM(score) FROM tf NOT INDEXED WHERE score BETWEEN -150 AND 150")?.0);
            let (_, p2) = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(score) FROM tf WHERE id BETWEEN 10 AND 390 AND score BETWEEN -150 AND 150",
            )?;
            assert!(matches!(p2, Plan::RowidRange(_)));
            let _ = isp_assert_fast_eq(
                db,
                "SELECT cat, COUNT(*), SUM(score) FROM tf WHERE score BETWEEN -150 AND 150 GROUP BY cat ORDER BY cat",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT cat, COUNT(DISTINCT note) FROM tf WHERE score BETWEEN -150 AND 150 GROUP BY cat ORDER BY cat",
            )?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT cat, COUNT(DISTINCT note) FROM tf WHERE score >= -150 AND score <= 150 GROUP BY cat ORDER BY cat",
            )?;
            let (_, p_nar) = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(score) FROM tf WHERE score BETWEEN 0 AND 10",
            )?;
            assert!(!matches!(p_nar, Plan::TableScan));
            let (_, p_frc) = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(score) FROM tf INDEXED BY ix_tf_score WHERE score BETWEEN -150 AND 150",
            )?;
            assert!(!matches!(p_frc, Plan::TableScan));
            let (ge, pe) = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*) FROM tf WHERE id > 500 AND id < 10 AND score BETWEEN -150 AND 150",
            )?;
            assert!(ge == "0\n" && matches!(pe, Plan::RowidRange(_)));
        }
        {
            let p = Pager::open("/isp_fb.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("tf") else {
                return Err(Error::NotFound.into());
            };
            let t_tf = TableRef {
                cols: &s.tables[ti as usize].cols,
                rowid_alias: s.tables[ti as usize].rowid_alias,
                root: s.tables[ti as usize].root,
                without_rowid: false,
                generated: None,
            };
            let q_agg = t5_bound_query(
                "SELECT COUNT(*), SUM(id), SUM(score) FROM tf WHERE score BETWEEN -150 AND 150",
                t_tf,
            )?;
            assert!(matches!(choose_index(&s, &q_agg, t_tf)?, Some(_)));
            assert!(matches!(fast_agg_plan(&q_agg, t_tf), Some(_)));
            let Some(ap) = fast_agg_plan(&q_agg, t_tf) else {
                return Err(Error::Corrupt.into());
            };
            assert!(matches!(
                fast_agg_collect_with_key(p, &q_agg, t_tf, &ap, default_hash_key())?,
                Some(_)
            ));
            let q_gmin = t5_bound_query(
                "SELECT cat, MIN(score) FROM tf WHERE score BETWEEN -1 AND 0 GROUP BY cat",
                t_tf,
            )?;
            assert!(matches!(agg_filter(&q_gmin, t_tf, q_gmin.filter), None));
            let q_gs = t5_bound_query(
                "SELECT cat, COUNT(DISTINCT note) FROM tf WHERE score >= -150 AND score <= 150 GROUP BY cat ORDER BY cat",
                t_tf,
            )?;
            assert!(matches!(choose_index(&s, &q_gs, t_tf)?, Some(_)));
            assert!(matches!(fast_agg_plan(&q_gs, t_tf), None));
            assert!(matches!(
                fast_agg_plan(
                    &t5_bound_query(
                        "SELECT COUNT(*) FROM tf WHERE score >= -150 AND score <= 150 WINDOW w AS (PARTITION BY note)",
                        t_tf
                    )?,
                    t_tf
                ),
                None
            ));
            assert!(matches!(
                gs_plan(
                    &t5_bound_query("SELECT cat, COUNT(*) FROM tf GROUP BY cat", t_tf)?,
                    t_tf
                ),
                Some(_)
            ));
            assert!(matches!(
                gs_plan(
                    &t5_bound_query(
                        "SELECT cat, COUNT(*) FROM tf GROUP BY cat WINDOW w AS (PARTITION BY note)",
                        t_tf
                    )?,
                    t_tf
                ),
                None
            ));
        }
        {
            let pt_src = fs::read("/isp_fb.db")?;
            fs::write("/isp_pt.db", &pt_src)?;
            let pt_w = Database::open_writer("/isp_pt.db", "")?;
            let mut pt_w_scope = Scoped::new(pt_w, Database::close);
            let pt_w = &mut *pt_w_scope;
            let _ = pt_w.exec("DROP INDEX ix_tf_score")?;
        }
        let pt_root = {
            let p = Pager::open("/isp_pt.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("tf") else {
                return Err(Error::NotFound.into());
            };
            s.tables[ti as usize].root
        };
        let mut pt_img = fs::read("/isp_pt.db")?;
        let pt_base: u64 = (pt_root as u64 - 1) * 512;
        assert_eq!(pt_img[pt_base as usize], PAGE_INTERIOR_TABLE);
        let pt_cell =
            pt_base + page_cell_off(&pt_img[pt_base as usize..(pt_base + 512) as usize], 0, 0)?;
        assert!(pt_cell >= pt_base + 12 && pt_cell + 4 < pt_base + 512);
        let pt_child = be32(&pt_img, pt_cell)?;
        assert!(pt_child != 0);
        let (pt_key, _) = page_varint(&pt_img, pt_cell + 4);
        assert!(pt_key < 400);
        h_put_be32(&mut pt_img, pt_cell, 0);
        fs::write("/isp_pt_bad.db", &pt_img)?;
        {
            let pt_db = Database::open("/isp_pt_bad.db")?;
            let mut pt_db_scope = Scoped::new(pt_db, Database::close);
            let pt_db = &mut *pt_db_scope;
            let _ = pt_db.exec("PRAGMA bsqlite_fast_paths = 1")?;
            assert!(isp_is_corrupt(
                pt_db,
                "SELECT COUNT(*) FROM tf WHERE id = 400 AND score BETWEEN 1 AND 2"
            ));
        }
        {
            let db = Database::open_writer("/isp_fb.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("INSERT INTO tf VALUES (403, '10', 0, 'n0'), (404, 10.5, 0, 'n1'), (405, 'abc', 0, 'n2');")?;
            let _ = isp_assert_fast_eq(
                db,
                "SELECT COUNT(*), SUM(id), SUM(score) FROM tf WHERE score BETWEEN -150 AND 150",
            )?;
        }
        {
            let w = Database::open_writer("/isp_fb_d.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=512; CREATE TABLE td(id INTEGER PRIMARY KEY, score INTEGER); CREATE INDEX ixd ON td(score); INSERT INTO td VALUES (1, 10), (2, 20), (3, 30);")?;
        }
        let td_root = isp_index_root("/isp_fb_d.db", "ixd")?;
        let mut td_img = fs::read("/isp_fb_d.db")?;
        let dang_rows: Vec<WriteRow> = vec![WriteRow {
            id: 999,
            vals: vec![OwnedVal::Int(10)],
        }];
        pack_tree(
            &mut td_img,
            512,
            td_root,
            PayloadKind::Index,
            &dang_rows,
            &Vec::new(),
            &vec![0, -2],
        )?;
        fs::write("/isp_fb_d2.db", &td_img)?;
        let rd = Database::open("/isp_fb_d2.db")?;
        let mut rd_scope = Scoped::new(rd, Database::close);
        let rd = &mut *rd_scope;
        let _ = rd.exec("PRAGMA bsqlite_fast_paths = 1")?;
        assert!(isp_is_corrupt(
            rd,
            "SELECT COUNT(*), SUM(score) FROM td WHERE score BETWEEN 5 AND 15"
        ));
        Ok(())
    }
}

pub fn isp_params_tsv(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
) -> Result<(Str, Plan), Error> {
    let rs = db.query_params(sql, params)?;
    let mut text = Bytes::new();
    for r in 0..rs.rows.len() as u64 {
        for c in 0..rs.rows[r as usize].vals.len() as u64 {
            if c > 0 {
                text.push(b'\t');
            }
            fs_cell(&rs.rows[r as usize].vals[c as usize], &mut text);
        }
        text.push(b'\n');
    }
    Ok((
        bytes_to_str(&text).unwrap_or_else(|_| Str::lit("<bad>")),
        rs.outcome.plan,
    ))
}

#[test]
fn without_rowid_order_by_limit_prefix_equality_unfiltered_offset_multi_column_overflow_secondary_index_and_o_log_n_page_re()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. Multi-column WITHOUT ROWID PK with mixed ASC/DESC + NOCASE collation, OFFSET, ranges, and fallback controls.
        {
            let db = Database::open_writer("/isp_wr902.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "    PRAGMA page_size = 512;
    CREATE TABLE wr_empty(f INT NOT NULL, m INT NOT NULL, PRIMARY KEY(f, m)) WITHOUT ROWID;
    CREATE TABLE wr3(
        a INT NOT NULL,
        b TEXT COLLATE NOCASE NOT NULL,
        c INT NOT NULL,
        v INT,
        PRIMARY KEY(a ASC, b DESC, c ASC)
    ) WITHOUT ROWID;
    INSERT INTO wr3 VALUES
        (1, 'alpha', 10, 100),
        (1, 'Beta',  20, 200),
        (1, 'BETA',  30, 300),
        (1, 'gamma', 40, 400),
        (2, 'alpha', 10, 500),
        (2, 'delta', 20, 600);",
            )?;
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT m FROM wr_empty WHERE f = 1 ORDER BY m DESC LIMIT 5"
                )?
                .0,
                ""
            );
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT f, m FROM wr_empty ORDER BY f DESC, m DESC LIMIT 5"
                )?
                .0,
                ""
            );
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT b, c FROM wr3 WHERE a = -5 ORDER BY b DESC, c ASC LIMIT 3"
                )?
                .0,
                ""
            );
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT b, c FROM wr3 WHERE a = 999 ORDER BY b DESC, c ASC LIMIT 3"
                )?
                .0,
                ""
            );
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT b, c FROM wr3 WHERE a = 1 ORDER BY b DESC, c ASC LIMIT 0"
                )?
                .0,
                ""
            );
            assert_eq!(
                &*isp_query_tsv(
                    db,
                    "SELECT b, c FROM wr3 WHERE a = 1 ORDER BY b DESC, c ASC LIMIT 2 OFFSET 99"
                )?
                .0,
                ""
            );
            // Verified directly against SQLite 3.46.1 oracle.
            let (q1, p1) = isp_query_tsv(
                db,
                "SELECT b, c FROM wr3 WHERE a = 1 ORDER BY b DESC, c ASC LIMIT 2 OFFSET 1",
            )?;
            assert!(q1 == "Beta\t20\nBETA\t30\n" && matches!(p1, Plan::IndexEq));
            let (q2, p2) = isp_query_tsv(
                db,
                "SELECT b, c FROM wr3 WHERE a = 1 ORDER BY b ASC, c DESC LIMIT 2 OFFSET 1",
            )?;
            assert!(q2 == "BETA\t30\nBeta\t20\n" && matches!(p2, Plan::IndexEq));
            let (q3, p3) = isp_query_tsv(
                db,
                "SELECT a, b, c FROM wr3 ORDER BY a DESC, b ASC, c DESC LIMIT 3 OFFSET 1",
            )?;
            assert!(
                q3 == "2\tdelta\t20\n1\talpha\t10\n1\tBETA\t30\n"
                    && matches!(p3, Plan::PrimaryIndex)
            );
            let (q4, p4) = isp_query_tsv(
                db,
                "SELECT a, b, c FROM wr3 ORDER BY a ASC, b DESC, c ASC LIMIT 3 OFFSET 2",
            )?;
            assert!(
                q4 == "1\tBETA\t30\n1\talpha\t10\n2\tdelta\t20\n"
                    && matches!(p4, Plan::PrimaryIndex)
            );
            // Parameterized query_params and prepare + bind + step parity.
            let (qp1, pp1) = isp_params_tsv(
                db,
                "SELECT b, c FROM wr3 WHERE a = ? ORDER BY b ASC, c DESC LIMIT 2 OFFSET 1",
                &[OwnedVal::Int(1)],
            )?;
            assert!(qp1 == "BETA\t30\nBeta\t20\n" && matches!(pp1, Plan::IndexEq));
            let mut st = db.prepare(
                "SELECT b, c FROM wr3 WHERE a = ?1 ORDER BY b ASC, c DESC LIMIT 2 OFFSET 1",
            )?;
            let sr = 'try_10: {
                match st.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    }) == StepResult::Row
                        && text_is(
                            match st.column(0) {
                                Ok(v) => v,
                                Err(e) => break 'try_10 Err(e),
                            },
                            b"BETA"
                        )
                        && matches!(
                            match st.column(1) {
                                Ok(v) => v,
                                Err(e) => break 'try_10 Err(e),
                            },
                            OwnedVal::Int(30)
                        )
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    }) == StepResult::Row
                        && text_is(
                            match st.column(0) {
                                Ok(v) => v,
                                Err(e) => break 'try_10 Err(e),
                            },
                            b"Beta"
                        )
                        && matches!(
                            match st.column(1) {
                                Ok(v) => v,
                                Err(e) => break 'try_10 Err(e),
                            },
                            OwnedVal::Int(20)
                        )
                );
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = sr {
                return Err(e.into());
            }
            // Fallback controls: non-PK ORDER BY, mixed-direction mismatch, skipped PK column, collation mismatch, residual WHERE.
            let fallbacks = [
                (
                    Str::lit("SELECT b, v FROM wr3 WHERE a = 1 ORDER BY v DESC LIMIT 2"),
                    Str::lit(
                        "SELECT b, v FROM wr3 NOT INDEXED WHERE a = 1 ORDER BY v DESC LIMIT 2",
                    ),
                ),
                (
                    Str::lit("SELECT a, v FROM wr3 ORDER BY v DESC LIMIT 3"),
                    Str::lit("SELECT a, v FROM wr3 NOT INDEXED ORDER BY v DESC LIMIT 3"),
                ),
                (
                    Str::lit("SELECT a, c FROM wr3 ORDER BY a ASC, b ASC, c ASC LIMIT 3"),
                    Str::lit(
                        "SELECT a, c FROM wr3 NOT INDEXED ORDER BY a ASC, b ASC, c ASC LIMIT 3",
                    ),
                ),
                (
                    Str::lit("SELECT b, c FROM wr3 WHERE a = 1 ORDER BY c DESC LIMIT 2"),
                    Str::lit(
                        "SELECT b, c FROM wr3 NOT INDEXED WHERE a = 1 ORDER BY c DESC LIMIT 2",
                    ),
                ),
                (
                    Str::lit(
                        "SELECT b, c FROM wr3 WHERE a = 1 ORDER BY b COLLATE BINARY ASC, c ASC LIMIT 3",
                    ),
                    Str::lit(
                        "SELECT b, c FROM wr3 NOT INDEXED WHERE a = 1 ORDER BY b COLLATE BINARY ASC, c ASC LIMIT 3",
                    ),
                ),
                (
                    Str::lit(
                        "SELECT b, c FROM wr3 WHERE a = 1 AND v >= 200 ORDER BY b ASC, c DESC LIMIT 2",
                    ),
                    Str::lit(
                        "SELECT b, c FROM wr3 NOT INDEXED WHERE a = 1 AND v >= 200 ORDER BY b ASC, c DESC LIMIT 2",
                    ),
                ),
            ];
            for pair in fallbacks.iter() {
                assert_eq!(
                    &*isp_query_tsv(db, &pair.0)?.0,
                    &*isp_query_tsv(db, &pair.1)?.0
                );
            }
            // Fallible projection on an evicted row must NOT be skipped by trim.
            let _ = db.exec("CREATE TABLE wr_ove(k INT PRIMARY KEY, v INT) WITHOUT ROWID; INSERT INTO wr_ove VALUES (1, 7), (2, -9223372036854775808), (3, 9);")?;
            assert!(
                (match 'try_11: {
                    let _ = match db
                        .query("SELECT abs(v) FROM wr_ove WHERE k > 0 ORDER BY k DESC LIMIT 1")
                    {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::IntegerOverflow),
                })
            );
            assert!(
                (match 'try_12: {
                    let _ = match db.query("SELECT abs(v) FROM wr_ove ORDER BY k DESC LIMIT 1") {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::IntegerOverflow),
                })
            );
            // Overflowing 600-byte keys & values on 512-byte pages under a 4-frame pool in scan_clustered_rev.
            let _ = db.exec("CREATE TABLE wr_ov(f INT NOT NULL, k TEXT NOT NULL, pad TEXT NOT NULL, PRIMARY KEY(f, k)) WITHOUT ROWID; BEGIN;")?;
            for i in 0u64..20 {
                let mut key = vec![0x6d; 600];
                key[0] = 0x61 + i as u8;
                let mut pay = vec![0x70; 600];
                pay[0] = 0x41 + i as u8;
                ix_exec_param(
                    db,
                    "INSERT INTO wr_ov VALUES(1, ?1, ?2)",
                    &[OwnedVal::Text(key), OwnedVal::Text(pay)],
                )?;
            }
            let _ = db.exec("COMMIT; PRAGMA cache_size = 4;")?;
            let (ov_got, _) = isp_query_tsv(
                db,
                "SELECT substr(k, 1, 1), substr(pad, 1, 1) FROM wr_ov WHERE f = 1 AND k > 'c' ORDER BY k DESC LIMIT 3 OFFSET 1",
            )?;
            let (ov_want, _) = isp_query_tsv(
                db,
                "SELECT substr(k, 1, 1), substr(pad, 1, 1) FROM wr_ov NOT INDEXED WHERE f = 1 AND k > 'c' ORDER BY k DESC LIMIT 3 OFFSET 1",
            )?;
            assert!(ov_got == ov_want && ov_got == "s\tS\nr\tR\nq\tQ\n");
        }
        // 2. 10x table scaling O(log N + LIMIT) page-request proof (400 rows vs 4,000 rows on page_size = 512),
        //    covering clustered PK prefix equality (ASC/DESC + OFFSET), unfiltered PK ORDER BY, and secondary index on WITHOUT ROWID.
        for &scale in [0u64, 1u64].iter() {
            let path = if scale == 0 {
                "/isp_wr_400.db"
            } else {
                "/isp_wr_4000.db"
            };
            let n: i64 = if scale == 0 { 400 } else { 4000 };
            let w = Database::open_writer(path, "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec(
                "    PRAGMA page_size = 512;
    CREATE TABLE a(
        f INTEGER NOT NULL,
        m INTEGER NOT NULL,
        extra INTEGER NOT NULL,
        pad TEXT NOT NULL,
        PRIMARY KEY(f, m)
    ) WITHOUT ROWID;
    CREATE INDEX a_fe ON a(f, extra);
    BEGIN;",
            )?;
            let pad = "0123456789abcdef0123456789abcdef0123456789abcdef";
            for i in 0i64..n {
                ix_exec_param(
                    w,
                    "INSERT INTO a VALUES(1, ?1, ?2, ?3)",
                    &[
                        OwnedVal::Int(i),
                        OwnedVal::Int(n - i),
                        OwnedVal::Text(pad.as_bytes().to_vec()),
                    ],
                )?;
            }
            let _ = w.exec("COMMIT")?;
        }
        let ro_s = Database::open("/isp_wr_400.db")?;
        let mut ro_s_scope = Scoped::new(ro_s, Database::close);
        let ro_s = &mut *ro_s_scope;
        let rs0 = ro_s.session.pager.requests;
        let (s_eq, _) = isp_query_tsv(ro_s, "SELECT m FROM a WHERE f = 1 ORDER BY m DESC LIMIT 5")?;
        let req_400_eq = ro_s.session.pager.requests - rs0;
        assert_eq!(&*s_eq, "399\n398\n397\n396\n395\n");
        let rs1 = ro_s.session.pager.requests;
        let (s_po, _) = isp_params_tsv(
            ro_s,
            "SELECT m FROM a WHERE f = ? ORDER BY m ASC LIMIT 5 OFFSET 3",
            &[OwnedVal::Int(1)],
        )?;
        let req_400_po = ro_s.session.pager.requests - rs1;
        assert_eq!(&*s_po, "3\n4\n5\n6\n7\n");
        let rs2 = ro_s.session.pager.requests;
        let (s_uf, _) = isp_query_tsv(ro_s, "SELECT f, m FROM a ORDER BY f DESC, m DESC LIMIT 5")?;
        let req_400_uf = ro_s.session.pager.requests - rs2;
        assert_eq!(&*s_uf, "1\t399\n1\t398\n1\t397\n1\t396\n1\t395\n");
        let ro_l = Database::open("/isp_wr_4000.db")?;
        let mut ro_l_scope = Scoped::new(ro_l, Database::close);
        let ro_l = &mut *ro_l_scope;
        let rl0 = ro_l.session.pager.requests;
        let (l_eq, lp_eq) =
            isp_query_tsv(ro_l, "SELECT m FROM a WHERE f = 1 ORDER BY m DESC LIMIT 5")?;
        let req_4000_eq = ro_l.session.pager.requests - rl0;
        assert!(l_eq == "3999\n3998\n3997\n3996\n3995\n" && matches!(lp_eq, Plan::IndexEq));
        let rl1 = ro_l.session.pager.requests;
        let (l_po, lp_po) = isp_params_tsv(
            ro_l,
            "SELECT m FROM a WHERE f = ? ORDER BY m ASC LIMIT 5 OFFSET 3",
            &[OwnedVal::Int(1)],
        )?;
        let req_4000_po = ro_l.session.pager.requests - rl1;
        assert!(l_po == "3\n4\n5\n6\n7\n" && matches!(lp_po, Plan::IndexEq));
        let rl2 = ro_l.session.pager.requests;
        let (l_uf, lp_uf) =
            isp_query_tsv(ro_l, "SELECT f, m FROM a ORDER BY f DESC, m DESC LIMIT 5")?;
        let req_4000_uf = ro_l.session.pager.requests - rl2;
        assert!(
            l_uf == "1\t3999\n1\t3998\n1\t3997\n1\t3996\n1\t3995\n"
                && matches!(lp_uf, Plan::PrimaryIndex)
        );
        let rl3 = ro_l.session.pager.requests;
        let (l_sec, lp_sec) = isp_query_tsv(
            ro_l,
            "SELECT m, extra FROM a WHERE f = 1 ORDER BY extra DESC LIMIT 4 OFFSET 1",
        )?;
        let req_4000_sec = ro_l.session.pager.requests - rl3;
        assert!(l_sec == "1\t3999\n2\t3998\n3\t3997\n4\t3996\n" && matches!(lp_sec, Plan::IndexEq));
        let ro_ref = Database::open("/isp_wr_4000.db")?;
        let mut ro_ref_scope = Scoped::new(ro_ref, Database::close);
        let ro_ref = &mut *ro_ref_scope;
        let rref0 = ro_ref.session.pager.requests;
        let (ref_eq, _) = isp_query_tsv(
            ro_ref,
            "SELECT m FROM a NOT INDEXED WHERE f = 1 ORDER BY m DESC LIMIT 5",
        )?;
        let scan_4000_reqs = ro_ref.session.pager.requests - rref0;
        assert_eq!(&*ref_eq, &*l_eq);
        // 10x table growth adds at most O(log 10) B-tree depth requests, and reads < 1/10th of NOT INDEXED pages.
        assert!(req_4000_eq <= req_400_eq + 8 && req_4000_eq * 10 < scan_4000_reqs);
        assert!(req_4000_po <= req_400_po + 8 && req_4000_po * 10 < scan_4000_reqs);
        assert!(req_4000_uf <= req_400_uf + 8 && req_4000_uf * 10 < scan_4000_reqs);
        assert!(req_4000_sec * 8 < scan_4000_reqs);
        // 3. Trimmed WITHOUT ROWID secondary-index scans reject duplicate PK locators
        //    (including collation-equivalent keys) and stale keys at the LIMIT cap.
        {
            let w = Database::open_writer("/isp_wr_dup.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=512; CREATE TABLE td(id INT PRIMARY KEY, a INT, b INT) WITHOUT ROWID; CREATE INDEX ixd ON td(a, b); INSERT INTO td VALUES (1, 1, 10), (2, 1, 20);")?;
        }
        let wr_dup_root = isp_index_root("/isp_wr_dup.db", "ixd")?;
        let mut wr_dup_img = fs::read("/isp_wr_dup.db")?;
        let wr_dup_rows: Vec<WriteRow> = vec![
            WriteRow {
                id: 0,
                vals: vec![OwnedVal::Int(1), OwnedVal::Int(10), OwnedVal::Int(1)],
            },
            WriteRow {
                id: 0,
                vals: vec![OwnedVal::Int(1), OwnedVal::Int(20), OwnedVal::Int(1)],
            },
        ];
        pack_tree(
            &mut wr_dup_img,
            512,
            wr_dup_root,
            PayloadKind::Index,
            &wr_dup_rows,
            &Vec::new(),
            &vec![0, 1, 2],
        )?;
        fs::write("/isp_wr_dup.db", &wr_dup_img)?;
        {
            let ro = Database::open("/isp_wr_dup.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(
                &*isp_query_tsv(
                    ro,
                    "SELECT id FROM td NOT INDEXED WHERE a = 1 ORDER BY b DESC LIMIT 2"
                )?
                .0,
                "2\n1\n"
            );
            assert_eq!(
                &*isp_query_tsv(ro, "SELECT id FROM td WHERE a = 1 ORDER BY b DESC LIMIT 1")?.0,
                "1\n"
            );
            assert!(probe_budget(&ro.session.pager) == INDEX_PROBE_CAP && INDEX_PROBE_CAP == 256);
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td INDEXED BY ixd WHERE a = 1 ORDER BY b DESC LIMIT 2"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td INDEXED BY ixd WHERE a = 1 ORDER BY b ASC LIMIT 2"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td WHERE a = 1 ORDER BY b DESC LIMIT 2"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td WHERE a = 1 ORDER BY b ASC LIMIT 2"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td WHERE a = 1 ORDER BY b DESC LIMIT 1 OFFSET 1"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td WHERE a = 1 ORDER BY b ASC LIMIT 1 OFFSET 1"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td INDEXED BY ixd WHERE a = 1 ORDER BY b DESC LIMIT 257"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td WHERE a = 1 ORDER BY b DESC LIMIT 257"
            ));
        }
        // Collation-equivalent duplicate PKs ('abc' vs 'ABC' under NOCASE) resolve to the same cell.
        {
            let w = Database::open_writer("/isp_wr_dup_nc.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=512; CREATE TABLE tn(id TEXT COLLATE NOCASE PRIMARY KEY, a INT, b INT) WITHOUT ROWID; CREATE INDEX ixn ON tn(a, b); INSERT INTO tn VALUES ('abc', 1, 10), ('xyz', 1, 20);")?;
        }
        let nc_root = isp_index_root("/isp_wr_dup_nc.db", "ixn")?;
        let mut nc_img = fs::read("/isp_wr_dup_nc.db")?;
        let nc_rows: Vec<WriteRow> = vec![
            WriteRow {
                id: 0,
                vals: vec![
                    OwnedVal::Int(1),
                    OwnedVal::Int(10),
                    OwnedVal::Text("abc".as_bytes().to_vec()),
                ],
            },
            WriteRow {
                id: 0,
                vals: vec![
                    OwnedVal::Int(1),
                    OwnedVal::Int(20),
                    OwnedVal::Text("ABC".as_bytes().to_vec()),
                ],
            },
        ];
        pack_tree(
            &mut nc_img,
            512,
            nc_root,
            PayloadKind::Index,
            &nc_rows,
            &Vec::new(),
            &vec![0, 1, 2],
        )?;
        fs::write("/isp_wr_dup_nc.db", &nc_img)?;
        {
            let ro = Database::open("/isp_wr_dup_nc.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(
                &*isp_query_tsv(ro, "SELECT id FROM tn WHERE a = 1 ORDER BY b DESC LIMIT 1")?.0,
                "abc\n"
            );
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM tn WHERE a = 1 ORDER BY b DESC LIMIT 2"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM tn WHERE a = 1 ORDER BY b ASC LIMIT 2"
            ));
        }
        // Stale secondary-index entry truncated at LIMIT cap fails Corrupt (DESC and ASC).
        {
            let w = Database::open_writer("/isp_wr_stale.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=512; CREATE TABLE ts(id INT PRIMARY KEY, a TEXT, b INT) WITHOUT ROWID; CREATE INDEX ixs ON ts(a, b); INSERT INTO ts VALUES (1, 'k002', 100), (2, 'k001', 90), (3, 'k002', 80);")?;
        }
        let st_root = isp_index_root("/isp_wr_stale.db", "ixs")?;
        let mut st_img = fs::read("/isp_wr_stale.db")?;
        let st_rows: Vec<WriteRow> = vec![
            WriteRow {
                id: 0,
                vals: vec![
                    OwnedVal::Text("k001".as_bytes().to_vec()),
                    OwnedVal::Int(80),
                    OwnedVal::Int(3),
                ],
            },
            WriteRow {
                id: 0,
                vals: vec![
                    OwnedVal::Text("k001".as_bytes().to_vec()),
                    OwnedVal::Int(90),
                    OwnedVal::Int(2),
                ],
            },
            WriteRow {
                id: 0,
                vals: vec![
                    OwnedVal::Text("k001".as_bytes().to_vec()),
                    OwnedVal::Int(100),
                    OwnedVal::Int(1),
                ],
            },
        ];
        pack_tree(
            &mut st_img,
            512,
            st_root,
            PayloadKind::Index,
            &st_rows,
            &Vec::new(),
            &vec![0, 1, 2],
        )?;
        fs::write("/isp_wr_stale.db", &st_img)?;
        {
            let ro = Database::open("/isp_wr_stale.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert_eq!(
                &*isp_query_tsv(
                    ro,
                    "SELECT id FROM ts INDEXED BY ixs WHERE a = 'k001' ORDER BY b DESC"
                )?
                .0,
                "2\n"
            );
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM ts WHERE a = 'k001' ORDER BY b DESC LIMIT 2"
            ));
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM ts WHERE a = 'k001' ORDER BY b ASC LIMIT 2"
            ));
        }
        // Over-probe_budget DESC scan preserves reverse traversal (wide losing rows vs empty winners),
        // and LIMIT > MAX_INDEX_IDS (1048577) matches NOT INDEXED on IndexEq.
        {
            let w = Database::open_writer("/isp_wr_over_budget.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=4096; CREATE TABLE tw(id INT PRIMARY KEY, a INT, b INT, pad TEXT) WITHOUT ROWID; CREATE INDEX ixw ON tw(a, b); BEGIN;")?;
            let wide = vec![0x77; 8192];
            for i in 1i64..41 {
                ix_exec_param(
                    w,
                    "INSERT INTO tw VALUES(?1, 1, ?1, ?2)",
                    &[OwnedVal::Int(i), OwnedVal::Text(wide.clone())],
                )?;
            }
            for i in 101i64..401 {
                ix_exec_param(
                    w,
                    "INSERT INTO tw VALUES(?1, 1, ?1, '')",
                    &[OwnedVal::Int(i)],
                )?;
            }
            let _ = w.exec("COMMIT")?;
        }
        {
            let ro_desc = Database::open("/isp_wr_over_budget.db")?;
            let mut ro_desc_scope = Scoped::new(ro_desc, Database::close);
            let ro_desc = &mut *ro_desc_scope;
            assert_eq!(probe_budget(&ro_desc.session.pager), INDEX_PROBE_CAP);
            let rd0 = ro_desc.session.pager.requests;
            let (got_desc, plan_desc) = isp_query_tsv(
                ro_desc,
                "SELECT id, pad FROM tw WHERE a = 1 ORDER BY b DESC LIMIT 300",
            )?;
            let req_desc = ro_desc.session.pager.requests - rd0;
            let (want_desc, _) = isp_query_tsv(
                ro_desc,
                "SELECT id, pad FROM tw NOT INDEXED WHERE a = 1 ORDER BY b DESC LIMIT 300",
            )?;
            assert!(got_desc == want_desc && matches!(plan_desc, Plan::IndexEq));
            assert_eq!(MAX_INDEX_IDS, 1_048_576);
            let (got_big, plan_big) = isp_query_tsv(
                ro_desc,
                "SELECT id, pad FROM tw WHERE a = 1 ORDER BY b DESC LIMIT 1048577",
            )?;
            let (want_big, _) = isp_query_tsv(
                ro_desc,
                "SELECT id, pad FROM tw NOT INDEXED WHERE a = 1 ORDER BY b DESC LIMIT 1048577",
            )?;
            assert!(got_big == want_big && matches!(plan_big, Plan::IndexEq));
            let ro_ref = Database::open("/isp_wr_over_budget.db")?;
            let mut ro_ref_scope = Scoped::new(ro_ref, Database::close);
            let ro_ref = &mut *ro_ref_scope;
            let rr0 = ro_ref.session.pager.requests;
            let _ = isp_query_tsv(
                ro_ref,
                "SELECT id, pad FROM tw WHERE a = 1 ORDER BY b ASC LIMIT 300",
            )?;
            let req_asc = ro_ref.session.pager.requests - rr0;
            assert!(req_desc + 40 < req_asc);
            Ok(())
        }
    }
}

pub fn isp_stmt_tsv(
    db: &mut Database,
    st: &mut Statement,
    params: &[OwnedVal],
) -> Result<(Str, u64, bool), Error> {
    st.reset(db)?;
    st.clear_bindings()?;
    for i in 0..params.len() as u64 {
        st.bind((i + 1) as u32, &params[i as usize].clone())?;
    }
    let mut text = Bytes::new();
    let req0 = db.session.pager.requests;
    let mut first_rowids = false;
    let mut first = true;
    while st.step(db)? == StepResult::Row {
        if first {
            first_rowids = st.reading.len() == 1
                && matches!(st.reading[0].cursor.resume, ScanResume::Rowids)
                && st.reading[0].cursor.rows.is_empty();
            first = false;
        }
        for c in 0..st.column_count() {
            if c > 0 {
                text.push(b'\t');
            }
            fs_cell(st.column(c)?, &mut text);
        }
        text.push(b'\n');
    }
    let spent = db.session.pager.requests - req0;
    Ok((
        bytes_to_str(&text).unwrap_or_else(|_| Str::lit("<bad>")),
        spent,
        first_rowids,
    ))
}

pub fn isp_seed_invoice_lines(path: &str, n: i64, idx_sql: &str) -> Result<(), Error> {
    let w = Database::open_writer(path, "")?;
    let mut w_scope = Scoped::new(w, Database::close);
    let w = &mut *w_scope;
    let _ = w.exec(&Str::from(format!("PRAGMA page_size = 512; CREATE TABLE invoice_lines (id INTEGER PRIMARY KEY, invoice_id INTEGER NOT NULL, val INTEGER NOT NULL, pad TEXT NOT NULL); {idx_sql} BEGIN;")))?;
    // Interleave rowids across the table (`i + k * n`) and assign `val` in reverse of `id`
    // so secondary-index order on `(invoice_id, val)` opposes `ORDER BY id`.
    let pad = "0123456789abcdef0123456789abcdef";
    let mut st = w.prepare("INSERT INTO invoice_lines VALUES (?1, ?2, ?3, ?4)")?;
    let ins = 'try_13: {
        for i in 1i64..=n {
            for k in 0i64..4 {
                match st.bind(1, &OwnedVal::Int(i + k * n)) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                match st.bind(2, &OwnedVal::Int(i)) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                match st.bind(3, &OwnedVal::Int((3 - k) * 50)) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                match st.bind(4, &OwnedVal::Text(pad.as_bytes().to_vec())) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                let _ = match st.step(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                match st.reset(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
            }
        }
        Ok(())
    };
    checked_finish(st, w)?;
    if let Err(e) = ins {
        return Err(e);
    }
    let _ = w.exec("COMMIT")?;
    Ok(())
}

pub fn isp_check_prep_vs_qp(
    db: &mut Database,
    sql: &str,
    ref_sql: &str,
    params: &[OwnedVal],
) -> Result<(), Error> {
    let (want_ref, _) = isp_params_tsv(db, ref_sql, params)?;
    let (want_qp, _) = isp_params_tsv(db, sql, params)?;
    let got_prep = fs_prepared(db, sql, params)?;
    assert!(want_qp == want_ref && got_prep == want_ref);
    Ok(())
}

#[test]
fn prepared_secondary_index_where_col_order_by_id_o_log_n_page_requests_and_probe_budget_fallback_1282()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. 10x table scaling across single-col, composite (invoice_id, id),
        //    reverse-ordered composite (invoice_id, val), and DESC indexes.
        let idx_specs = [
            (
                Str::lit("single"),
                Str::lit("CREATE INDEX idx_inv ON invoice_lines(invoice_id);"),
            ),
            (
                Str::lit("comp_id"),
                Str::lit("CREATE INDEX idx_inv_id ON invoice_lines(invoice_id, id);"),
            ),
            (
                Str::lit("comp_val"),
                Str::lit("CREATE INDEX idx_inv_val ON invoice_lines(invoice_id, val);"),
            ),
            (
                Str::lit("desc"),
                Str::lit("CREATE INDEX idx_inv_desc ON invoice_lines(invoice_id DESC);"),
            ),
        ];
        for spec in idx_specs.iter() {
            let tag = &spec.0;
            let idx_sql = &spec.1;
            let p_small = Str::from(format!("/isp1282_{tag}_s.db"));
            let p_large = Str::from(format!("/isp1282_{tag}_l.db"));
            isp_seed_invoice_lines(&p_small, 150, idx_sql)?;
            isp_seed_invoice_lines(&p_large, 1500, idx_sql)?;
            let ro_s = Database::open(&p_small)?;
            let mut ro_s_scope = Scoped::new(ro_s, Database::close);
            let ro_s = &mut *ro_s_scope;
            let ro_l = Database::open(&p_large)?;
            let mut ro_l_scope = Scoped::new(ro_l, Database::close);
            let ro_l = &mut *ro_l_scope;
            let sql_asc = "SELECT id, val FROM invoice_lines WHERE invoice_id = ? ORDER BY id";
            let sql_desc =
                "SELECT id, val FROM invoice_lines WHERE invoice_id = ? ORDER BY id DESC";
            let sql_lim = "SELECT id, val FROM invoice_lines WHERE invoice_id = ? ORDER BY id LIMIT 2 OFFSET 1";
            let sql_lit = "SELECT id, val FROM invoice_lines WHERE invoice_id = 777 ORDER BY id";
            let sql_rng = "SELECT id, val FROM invoice_lines WHERE invoice_id BETWEEN ?1 AND ?2 ORDER BY id DESC";
            let mut st_s = ro_s.prepare(sql_asc)?;
            let (_, req_s, s_rowids) = match isp_stmt_tsv(ro_s, &mut st_s, &[OwnedVal::Int(77)]) {
                Ok(v) => v,
                Err(e) => {
                    test_close_statement(st_s, ro_s);
                    return Err(e.into());
                }
            };
            checked_finish(st_s, ro_s)?;
            assert!(s_rowids);
            let mut st_l = ro_l.prepare(sql_asc)?;
            let (got_l, req_l, l_rowids) =
                match isp_stmt_tsv(ro_l, &mut st_l, &[OwnedVal::Int(777)]) {
                    Ok(v) => v,
                    Err(e) => {
                        test_close_statement(st_l, ro_l);
                        return Err(e.into());
                    }
                };
            checked_finish(st_l, ro_l)?;
            let (qp_l, qp_plan) = isp_params_tsv(ro_l, sql_asc, &[OwnedVal::Int(777)])?;
            let r0 = ro_l.session.pager.requests;
            let (ref_l, _) = isp_params_tsv(
                ro_l,
                "SELECT id, val FROM invoice_lines NOT INDEXED WHERE invoice_id = ? ORDER BY id",
                &[OwnedVal::Int(777)],
            )?;
            let scan_l = ro_l.session.pager.requests - r0;
            assert!(
                l_rowids && matches!(qp_plan, Plan::IndexEq) && got_l == qp_l && got_l == ref_l
            );
            assert_eq!(&*got_l, "777\t150\n2277\t100\n3777\t50\n5277\t0\n");
            assert!(req_l <= req_s + 20 && req_l * 10 < scan_l);
            // DESC, LIMIT/OFFSET, literal prepared, and selective range all use the index and match query_params.
            let mut st_d = ro_l.prepare(sql_desc)?;
            let (got_d, req_d, d_rowids) =
                match isp_stmt_tsv(ro_l, &mut st_d, &[OwnedVal::Int(777)]) {
                    Ok(v) => v,
                    Err(e) => {
                        test_close_statement(st_d, ro_l);
                        return Err(e.into());
                    }
                };
            checked_finish(st_d, ro_l)?;
            let (qp_d, qp_dp) = isp_params_tsv(ro_l, sql_desc, &[OwnedVal::Int(777)])?;
            assert!(
                d_rowids && matches!(qp_dp, Plan::IndexEq) && got_d == qp_d && req_d * 10 < scan_l
            );
            assert_eq!(&*got_d, "5277\t0\n3777\t50\n2277\t100\n777\t150\n");
            let mut st_lm = ro_l.prepare(sql_lim)?;
            let (got_lm, req_lm, _) = match isp_stmt_tsv(ro_l, &mut st_lm, &[OwnedVal::Int(777)]) {
                Ok(v) => v,
                Err(e) => {
                    test_close_statement(st_lm, ro_l);
                    return Err(e.into());
                }
            };
            checked_finish(st_lm, ro_l)?;
            assert!(got_lm == "2277\t100\n3777\t50\n" && req_lm * 10 < scan_l);
            let mut st_lit = ro_l.prepare(sql_lit)?;
            let (got_lit, req_lit, lit_rowids) = match isp_stmt_tsv(ro_l, &mut st_lit, &[]) {
                Ok(v) => v,
                Err(e) => {
                    test_close_statement(st_lit, ro_l);
                    return Err(e.into());
                }
            };
            checked_finish(st_lit, ro_l)?;
            assert!(lit_rowids && got_lit == got_l && req_lit * 10 < scan_l);
            let mut st_rg = ro_l.prepare(sql_rng)?;
            let (got_rg, req_rg, _) =
                match isp_stmt_tsv(ro_l, &mut st_rg, &[OwnedVal::Int(777), OwnedVal::Int(778)]) {
                    Ok(v) => v,
                    Err(e) => {
                        test_close_statement(st_rg, ro_l);
                        return Err(e.into());
                    }
                };
            checked_finish(st_rg, ro_l)?;
            let (qp_rg, qp_rp) =
                isp_params_tsv(ro_l, sql_rng, &[OwnedVal::Int(777), OwnedVal::Int(778)])?;
            assert!(matches!(qp_rp, Plan::IndexRange) && got_rg == qp_rg && req_rg * 8 < scan_l);
        }
        // 2. Unforced probe hitting `probe_budget` (INDEX_PROBE_CAP = 256 on a small page-count DB)
        //    falls back to a lazy `.Ordered` table pull without materializing rows or breaking LIMIT/OFFSET.
        {
            let w = Database::open_writer("/isp1282_fb.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size = 4096; CREATE TABLE big(id INTEGER PRIMARY KEY, k INT NOT NULL, v INT NOT NULL); CREATE INDEX big_k ON big(k); BEGIN;")?;
            let mut ins = w.prepare("INSERT INTO big VALUES (?1, ?2, ?3)")?;
            let r = 'try_14: {
                for i in 1i64..=400 {
                    match ins.bind(1, &OwnedVal::Int(i)) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    match ins.bind(3, &OwnedVal::Int(i * 10)) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    let _ = match ins.step(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    match ins.reset(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(ins, w)?;
            if let Err(e) = r {
                return Err(e.into());
            }
            let _ = w.exec("COMMIT")?;
        }
        {
            let ro = Database::open("/isp1282_fb.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            assert!(page_count(&ro.session.pager) < INDEX_PROBE_CAP);
            let mut st =
                ro.prepare("SELECT id, v FROM big WHERE k = ? ORDER BY id LIMIT 3 OFFSET 2")?;
            let run = 'try_15: {
                match st.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                assert!(
                    (match st.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_15 Err(e),
                        }) == 3
                        && (match test_integer(&st, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_15 Err(e),
                        }) == 30
                );
                assert!(
                    st.reading.len() == 1
                        && matches!(st.reading[0].cursor.resume, ScanResume::Ordered)
                        && st.reading[0].cursor.rows.is_empty()
                );
                assert!(
                    (match st.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_15 Err(e),
                        }) == 4
                );
                assert!(
                    (match st.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_15 Err(e),
                        }) == 5
                );
                assert!(
                    (match st.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st, ro)?;
            if let Err(e) = run {
                return Err(e.into());
            }
            isp_check_prep_vs_qp(
                ro,
                "SELECT id, v FROM big WHERE k = ? ORDER BY id DESC LIMIT 3 OFFSET 2",
                "SELECT id, v FROM big NOT INDEXED WHERE k = ? ORDER BY id DESC LIMIT 3 OFFSET 2",
                &[OwnedVal::Int(1)],
            )?;
            isp_check_prep_vs_qp(
                ro,
                "SELECT id, v FROM big WHERE k = ? ORDER BY id",
                "SELECT id, v FROM big NOT INDEXED WHERE k = ? ORDER BY id",
                &[OwnedVal::Int(1)],
            )?;
            Ok(())
        }
    }
}

#[test]
fn prepared_secondary_index_order_by_id_ordering_null_collations_limit_residuals_rebinding_and_corrupt_index_1282()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/isp1282_edge.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "    PRAGMA page_size = 512;
    CREATE TABLE t(
        id INTEGER PRIMARY KEY,
        k INT,
        b INT,
        s TEXT COLLATE NOCASE,
        rt TEXT COLLATE RTRIM,
        sb TEXT COLLATE BINARY,
        r REAL,
        v INT
    );
    CREATE INDEX ix_kb ON t(k, b);
    CREATE INDEX ix_kid_d ON t(k, id DESC);
    CREATE INDEX ix_s ON t(s COLLATE NOCASE);
    CREATE INDEX ix_rt ON t(rt COLLATE RTRIM);
    CREATE INDEX ix_sb ON t(sb);
    CREATE INDEX ix_r ON t(r);
    CREATE INDEX ix_part ON t(v) WHERE b > 100;
    INSERT INTO t VALUES
        (1,  2, 30, 'abc',  'a',     'Foo', 0.0,  10),
        (2,  2, 10, 'ABC',  'a  ',   'foo', -0.0, 20),
        (3,  2, 20, 'Abc',  'a ',    'FOO', 5.0,  30),
        (4,  NULL, 5, NULL, NULL,    NULL,  NULL, 10),
        (5,  2, 200, 'abc', 'b',     'Foo', 5.0,  10),
        (6,  9, 40, 'xyz',  'b   ',  'bar', 9007199254740992.0, 10);",
            )?;
            // Ordering variants, NULL/NaN, affinity, collations, residuals, LIMIT/OFFSET.
            // Partial index must not suppress unindexed rows on unforced query.
            let cases: Vec<(Str, Str, Vec<OwnedVal>)> = vec![
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id ASC"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id ASC"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id DESC"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id DESC"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY rowid DESC"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY rowid DESC"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id NULLS FIRST"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id NULLS FIRST"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id NULLS LAST"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id NULLS LAST"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id AS rid FROM t WHERE k = ? ORDER BY rid"),
                    Str::lit("SELECT id AS rid FROM t NOT INDEXED WHERE k = ? ORDER BY rid"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE ? = k ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE ? = k ORDER BY id"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id"),
                    vec![OwnedVal::Null],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id"),
                    vec![OwnedVal::Real(f64::NAN)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k IS NULL ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k IS NULL ORDER BY id"),
                    Vec::new(),
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id"),
                    vec![OwnedVal::Text(own_bytes(b"2"))],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id"),
                    vec![OwnedVal::Real(2.0)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id"),
                    vec![OwnedVal::Blob(own_bytes(b"2"))],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ?1 AND k = ?2 ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ?1 AND k = ?2 ORDER BY id"),
                    vec![OwnedVal::Int(2), OwnedVal::Int(9)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ?1 AND b >= ?2 ORDER BY id DESC"),
                    Str::lit(
                        "SELECT id FROM t NOT INDEXED WHERE k = ?1 AND b >= ?2 ORDER BY id DESC",
                    ),
                    vec![OwnedVal::Int(2), OwnedVal::Int(20)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ?1 AND id >= 2 AND id <= 5 ORDER BY id"),
                    Str::lit(
                        "SELECT id FROM t NOT INDEXED WHERE k = ?1 AND id >= 2 AND id <= 5 ORDER BY id",
                    ),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ?1 AND id = ?2 ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ?1 AND id = ?2 ORDER BY id"),
                    vec![OwnedVal::Int(2), OwnedVal::Int(3)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ?1 AND id > 10 AND id < 5 ORDER BY id"),
                    Str::lit(
                        "SELECT id FROM t NOT INDEXED WHERE k = ?1 AND id > 10 AND id < 5 ORDER BY id",
                    ),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t INDEXED BY ix_kid_d WHERE k = ? ORDER BY id ASC"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id ASC"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t INDEXED BY ix_kb WHERE k = ? ORDER BY id ASC"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id ASC"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE s = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE s = ? ORDER BY id"),
                    vec![OwnedVal::Text(own_bytes(b"aBc"))],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE s = ? ORDER BY id DESC"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE s = ? ORDER BY id DESC"),
                    vec![OwnedVal::Text(own_bytes(b"aBc"))],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE s = ? COLLATE BINARY ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE s = ? COLLATE BINARY ORDER BY id"),
                    vec![OwnedVal::Text(own_bytes(b"abc"))],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE rt = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE rt = ? ORDER BY id"),
                    vec![OwnedVal::Text(own_bytes(b"a    "))],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE sb = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE sb = ? ORDER BY id"),
                    vec![OwnedVal::Text(own_bytes(b"Foo"))],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE sb = ? COLLATE NOCASE ORDER BY id"),
                    Str::lit(
                        "SELECT id FROM t NOT INDEXED WHERE sb = ? COLLATE NOCASE ORDER BY id",
                    ),
                    vec![OwnedVal::Text(own_bytes(b"foo"))],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE r = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE r = ? ORDER BY id"),
                    vec![OwnedVal::Real(-0.0)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE r = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE r = ? ORDER BY id"),
                    vec![OwnedVal::Int(5)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE r = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE r = ? ORDER BY id"),
                    vec![OwnedVal::Int(9007199254740993)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id LIMIT 0"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id LIMIT 0"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id LIMIT 2 OFFSET 1"),
                    Str::lit(
                        "SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id LIMIT 2 OFFSET 1",
                    ),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id LIMIT 2 OFFSET 99"),
                    Str::lit(
                        "SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id LIMIT 2 OFFSET 99",
                    ),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE k = ? ORDER BY id LIMIT -1"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE k = ? ORDER BY id LIMIT -1"),
                    vec![OwnedVal::Int(2)],
                ),
                (
                    Str::lit("SELECT id FROM t WHERE v = ? ORDER BY id"),
                    Str::lit("SELECT id FROM t NOT INDEXED WHERE v = ? ORDER BY id"),
                    vec![OwnedVal::Int(10)],
                ),
            ];
            for i in 0..cases.len() as u64 {
                isp_check_prep_vs_qp(
                    db,
                    &cases[i as usize].0,
                    &cases[i as usize].1,
                    &cases[i as usize].2,
                )?;
            }
            // Rebinding parameterized LIMIT/OFFSET and partial-step reset on one statement.
            let mut st_lim =
                db.prepare("SELECT id FROM t WHERE k = ?1 ORDER BY id LIMIT ?2 OFFSET ?3")?;
            let lr = 'try_16: {
                assert_eq!(
                    &*(match isp_stmt_tsv(
                        db,
                        &mut st_lim,
                        &[OwnedVal::Int(2), OwnedVal::Int(2), OwnedVal::Int(1)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    })
                    .0,
                    "2\n3\n"
                );
                assert_eq!(
                    &*(match isp_stmt_tsv(
                        db,
                        &mut st_lim,
                        &[OwnedVal::Int(2), OwnedVal::Int(0), OwnedVal::Int(0)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    })
                    .0,
                    ""
                );
                assert_eq!(
                    &*(match isp_stmt_tsv(
                        db,
                        &mut st_lim,
                        &[OwnedVal::Int(2), OwnedVal::Int(1), OwnedVal::Int(2)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    })
                    .0,
                    "3\n"
                );
                assert_eq!(
                    &*(match isp_stmt_tsv(
                        db,
                        &mut st_lim,
                        &[OwnedVal::Int(2), OwnedVal::Int(-1), OwnedVal::Int(0)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    })
                    .0,
                    "1\n2\n3\n5\n"
                );
                assert_eq!(
                    &*(match isp_stmt_tsv(
                        db,
                        &mut st_lim,
                        &[OwnedVal::Null, OwnedVal::Int(2), OwnedVal::Int(0)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    })
                    .0,
                    ""
                );
                // Partial step, reset, then rebind to a different key.
                match st_lim.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                match st_lim.bind(1, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                match st_lim.bind(2, &OwnedVal::Int(4)) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                match st_lim.bind(3, &OwnedVal::Int(0)) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                assert!(
                    (match st_lim.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st_lim, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        }) == 1
                );
                assert_eq!(
                    &*(match isp_stmt_tsv(
                        db,
                        &mut st_lim,
                        &[OwnedVal::Int(9), OwnedVal::Int(4), OwnedVal::Int(0)]
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    })
                    .0,
                    "6\n"
                );
                // clear_bindings turns parameter 1 into NULL.
                match st_lim.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                match st_lim.clear_bindings() {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                match st_lim.bind(2, &OwnedVal::Int(4)) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                match st_lim.bind(3, &OwnedVal::Int(0)) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                assert!(
                    (match st_lim.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_16 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st_lim, db)?;
            if let Err(e) = lr {
                return Err(e.into());
            }
            // Rebind across value classes, DROP INDEX, CREATE INDEX, and fast_paths toggle.
            let mut st_rb = db.prepare("SELECT id FROM t WHERE k = ?1 ORDER BY id")?;
            let rr = 'try_17: {
                match ix_check_param_reuse(db, &mut st_rb, &OwnedVal::Int(2), "1\n2\n3\n5\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match ix_check_param_reuse(db, &mut st_rb, &OwnedVal::Int(999), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match ix_check_param_reuse(db, &mut st_rb, &OwnedVal::Null, "") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match ix_check_param_reuse(db, &mut st_rb, &OwnedVal::Real(f64::NAN), "") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match ix_check_param_reuse(db, &mut st_rb, &OwnedVal::Int(9), "6\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match st_rb.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                let _ = match db.exec("DROP INDEX ix_kb; DROP INDEX ix_kid_d;") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match ix_check_param_reuse(db, &mut st_rb, &OwnedVal::Int(2), "1\n2\n3\n5\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match st_rb.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                let _ = match db.exec("CREATE INDEX ix_k_new ON t(k);") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                let (after_idx, _, rowids_again) =
                    match isp_stmt_tsv(db, &mut st_rb, &[OwnedVal::Int(2)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_17 Err(e),
                    };
                assert!(after_idx == "1\n2\n3\n5\n" && rowids_again);
                match st_rb.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                let _ = match db.exec("PRAGMA bsqlite_fast_paths = 0") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match ix_check_param_reuse(db, &mut st_rb, &OwnedVal::Int(2), "1\n2\n3\n5\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match st_rb.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                let _ = match db.exec("PRAGMA bsqlite_fast_paths = 1") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                match ix_check_param_reuse(db, &mut st_rb, &OwnedVal::Int(2), "1\n2\n3\n5\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                }
                Ok(())
            };
            checked_finish(st_rb, db)?;
            if let Err(e) = rr {
                return Err(e.into());
            }
            // Interleaved concurrent prepared statements on the same connection stay isolated.
            let mut sa = db.prepare("SELECT id FROM t WHERE k = ?1 ORDER BY id")?;
            let mut sb = match db.prepare("SELECT id FROM t WHERE k = ?1 ORDER BY id DESC") {
                Ok(s) => s,
                Err(e) => {
                    test_close_statement(sa, db);
                    return Err(e.into());
                }
            };
            let cr = 'try_18: {
                match sa.bind(1, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                };
                match sb.bind(1, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                };
                assert!(
                    (match sa.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&sa, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        }) == 1
                );
                assert!(
                    (match sb.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&sb, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        }) == 5
                );
                assert!(
                    (match sa.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&sa, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        }) == 2
                );
                assert!(
                    (match sb.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&sb, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        }) == 3
                );
                assert!(
                    (match sa.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&sa, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        }) == 3
                );
                assert!(
                    (match sb.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&sb, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        }) == 2
                );
                assert!(
                    (match sa.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&sa, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        }) == 5
                );
                assert!(
                    (match sb.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&sb, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        }) == 1
                );
                assert!(
                    (match sa.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    }) == StepResult::Done
                        && (match sb.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_18 Err(e),
                        }) == StepResult::Done
                );
                Ok(())
            };
            let fa = checked_finish(sa, db);
            let fb = checked_finish(sb, db);
            if let Err(e) = cr {
                return Err(e.into());
            }
            if let Err(e) = fa {
                return Err(e.into());
            }
            if let Err(e) = fb {
                return Err(e.into());
            }
        }
        // Corrupt out-of-order rowids in a secondary index: prepared matches query_params (sorted).
        {
            let w = Database::open_writer("/isp1282_ooo.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size = 512; CREATE TABLE tov(id INTEGER PRIMARY KEY, k INT); CREATE INDEX ix_tov ON tov(k); INSERT INTO tov VALUES (1, 7), (2, 7), (3, 7);")?;
        }
        let ooo_root = isp_index_root("/isp1282_ooo.db", "ix_tov")?;
        let mut ooo_img = fs::read("/isp1282_ooo.db")?;
        let ooo_rows: Vec<WriteRow> = vec![
            WriteRow {
                id: 3,
                vals: vec![OwnedVal::Int(7)],
            },
            WriteRow {
                id: 1,
                vals: vec![OwnedVal::Int(7)],
            },
            WriteRow {
                id: 2,
                vals: vec![OwnedVal::Int(7)],
            },
        ];
        pack_tree(
            &mut ooo_img,
            512,
            ooo_root,
            PayloadKind::Index,
            &ooo_rows,
            &Vec::new(),
            &vec![0, -2],
        )?;
        fs::write("/isp1282_ooo.db", &ooo_img)?;
        {
            let ro = Database::open("/isp1282_ooo.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let (qp_asc, _) = isp_params_tsv(
                ro,
                "SELECT id FROM tov WHERE k = ? ORDER BY id",
                &[OwnedVal::Int(7)],
            )?;
            assert!(
                fs_prepared(
                    ro,
                    "SELECT id FROM tov WHERE k = ? ORDER BY id",
                    &[OwnedVal::Int(7)]
                )? == qp_asc
                    && qp_asc == "1\n2\n3\n"
            );
            let (qp_desc, _) = isp_params_tsv(
                ro,
                "SELECT id FROM tov WHERE k = ? ORDER BY id DESC",
                &[OwnedVal::Int(7)],
            )?;
            assert!(
                fs_prepared(
                    ro,
                    "SELECT id FROM tov WHERE k = ? ORDER BY id DESC",
                    &[OwnedVal::Int(7)]
                )? == qp_desc
                    && qp_desc == "3\n2\n1\n"
            );
        }
        // Stale index entry is filtered out identically to query_params.
        {
            let w = Database::open_writer("/isp1282_stale.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE ts(id INTEGER PRIMARY KEY, a TEXT, b INT); CREATE INDEX ixs ON ts(a); INSERT INTO ts VALUES (1, 'k001', 100), (2, 'k001', 90);")?;
        }
        let ts_root = jp_table_root("/isp1282_stale.db", "ts")?;
        let mut ts_img = fs::read("/isp1282_stale.db")?;
        let mut ts_leaves: Vec<u32> = Vec::new();
        jp_collect_table_leaves(&ts_img, ts_root, &mut ts_leaves)?;
        assert_eq!(
            jp_patch_in_pages(
                &mut ts_img,
                &ts_leaves,
                &[0x6b, 0x30, 0x30, 0x31, 100],
                3,
                0x32
            ),
            1
        );
        fs::write("/isp1282_stale.db", &ts_img)?;
        {
            let ro = Database::open("/isp1282_stale.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let (want, _) = isp_params_tsv(
                ro,
                "SELECT id FROM ts WHERE a = ? ORDER BY id",
                &[OwnedVal::Text(own_bytes(b"k001"))],
            )?;
            let got = fs_prepared(
                ro,
                "SELECT id FROM ts WHERE a = ? ORDER BY id",
                &[OwnedVal::Text(own_bytes(b"k001"))],
            )?;
            assert!(got == want && want == "2\n");
        }
        // Small (< 256) corrupt duplicate rowids fail Corrupt on every sorted probe
        // (unforced, forced INDEXED BY, ASC/DESC, LIMIT, prepared, and query_params).
        for &case_i in [0u64, 1u64].iter() {
            let path = if case_i == 0 {
                "/isp1282_dup2.db"
            } else {
                "/isp1282_dup4.db"
            };
            {
                let w = Database::open_writer(path, "")?;
                let mut w_scope = Scoped::new(w, Database::close);
                let w = &mut *w_scope;
                let _ = w.exec("PRAGMA page_size = 512; CREATE TABLE td(id INTEGER PRIMARY KEY, k INT); CREATE INDEX ix_td ON td(k); INSERT INTO td VALUES (1, 7), (2, 7), (3, 7);")?;
            }
            let droot = isp_index_root(path, "ix_td")?;
            let mut dimg = fs::read(path)?;
            let drows = if case_i == 0 {
                vec![
                    WriteRow {
                        id: 1,
                        vals: vec![OwnedVal::Int(7)],
                    },
                    WriteRow {
                        id: 1,
                        vals: vec![OwnedVal::Int(7)],
                    },
                ]
            } else {
                vec![
                    WriteRow {
                        id: 1,
                        vals: vec![OwnedVal::Int(7)],
                    },
                    WriteRow {
                        id: 2,
                        vals: vec![OwnedVal::Int(7)],
                    },
                    WriteRow {
                        id: 3,
                        vals: vec![OwnedVal::Int(7)],
                    },
                    WriteRow {
                        id: 2,
                        vals: vec![OwnedVal::Int(7)],
                    },
                ]
            };
            pack_tree(
                &mut dimg,
                512,
                droot,
                PayloadKind::Index,
                &drows,
                &Vec::new(),
                &vec![0, -2],
            )?;
            fs::write(path, &dimg)?;
            let ro = Database::open(path)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            for &sql in [
                "SELECT id FROM td WHERE k = ? ORDER BY id",
                "SELECT id FROM td WHERE k = ? ORDER BY id DESC",
                "SELECT id FROM td WHERE k = ? ORDER BY id LIMIT 1",
                "SELECT id FROM td INDEXED BY ix_td WHERE k = ? ORDER BY id",
                "SELECT id FROM td INDEXED BY ix_td WHERE k = ? ORDER BY id DESC",
            ]
            .iter()
            {
                assert!(
                    (match 'try_19: {
                        let _ = match fs_prepared(ro, sql, &[OwnedVal::Int(7)]) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
                assert!(
                    (match 'try_20: {
                        let _ = match ro.query_params(sql, &[OwnedVal::Int(7)]) {
                            Ok(v) => v,
                            Err(e) => break 'try_20 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
            }
            assert!(isp_is_corrupt(
                ro,
                "SELECT id FROM td WHERE k = 7 ORDER BY id"
            ));
            assert!(isp_step_is_corrupt(
                ro,
                "SELECT id FROM td WHERE k = 7 ORDER BY id"
            ));
        }
        // Dangling rowid on an unmodified snapshot fails Corrupt when reached, not silently skipped.
        {
            let w = Database::open_writer("/isp1282_dang.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size = 512; CREATE TABLE dg(id INTEGER PRIMARY KEY, k INT); CREATE INDEX ix_dg ON dg(k); INSERT INTO dg VALUES (1, 7), (2, 7);")?;
        }
        let g_root = isp_index_root("/isp1282_dang.db", "ix_dg")?;
        let mut g_img = fs::read("/isp1282_dang.db")?;
        let g_rows: Vec<WriteRow> = vec![
            WriteRow {
                id: 99,
                vals: vec![OwnedVal::Int(7)],
            },
            WriteRow {
                id: 1,
                vals: vec![OwnedVal::Int(7)],
            },
        ];
        pack_tree(
            &mut g_img,
            512,
            g_root,
            PayloadKind::Index,
            &g_rows,
            &Vec::new(),
            &vec![0, -2],
        )?;
        fs::write("/isp1282_dang.db", &g_img)?;
        {
            let ro = Database::open("/isp1282_dang.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let mut st = ro.prepare("SELECT id FROM dg WHERE k = ? ORDER BY id")?;
            let dr = 'try_21: {
                match st.bind(1, &OwnedVal::Int(7)) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
                assert!(
                    (match st.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_21 Err(e),
                        }) == 1
                );
                assert!(
                    (match 'try_22: {
                        let _ = match st.step(ro) {
                            Ok(v) => v,
                            Err(e) => break 'try_22 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
                Ok(())
            };
            assert!(matches!(checked_finish(st, ro), Err(Error::Corrupt)));
            if let Err(e) = dr {
                return Err(e.into());
            }
            assert_eq!(
                &*fs_prepared(
                    ro,
                    "SELECT id FROM dg WHERE k = ? ORDER BY id LIMIT 1",
                    &[OwnedVal::Int(7)]
                )?,
                "1\n"
            );
            Ok(())
        }
    }
}

#[test]
fn prepared_secondary_index_order_by_id_streams_past_max_retained_and_evaluates_lazily_1282()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. 36 rows * 4 MiB = 144 MiB > MAX_RETAINED (128 MiB), below INDEX_PROBE_CAP (256).
        //    Prepared streaming reads every row one at a time via `.Rowids` while query_params hits ResourceLimit.
        {
            let w = Database::open_writer("/isp1282_stream.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size = 512; CREATE TABLE s(id INTEGER PRIMARY KEY, k INT NOT NULL, v INT NOT NULL, pad TEXT NOT NULL); CREATE INDEX ix_s ON s(k); BEGIN;")?;
            let mut ins = w.prepare("INSERT INTO s VALUES (?1, ?2, ?3, ?4)")?;
            let pad = "0123456789abcdef0123456789abcdef";
            let r = 'try_23: {
                for i in 1i64..=36 {
                    match ins.bind(1, &OwnedVal::Int(i)) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    };
                    match ins.bind(3, &OwnedVal::Int(i * 10)) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    };
                    match ins.bind(4, &OwnedVal::Text(pad.as_bytes().to_vec())) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    };
                    let _ = match ins.step(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    };
                    match ins.reset(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(ins, w)?;
            if let Err(e) = r {
                return Err(e.into());
            }
            let _ = w.exec("COMMIT")?;
        }
        {
            let ro = Database::open("/isp1282_stream.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let big_sql = "SELECT id, zeroblob(4194304) FROM s WHERE k = ? ORDER BY id";
            assert!(
                (match 'try_24: {
                    let _ = match ro.query_params(big_sql, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_24 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::ResourceLimit),
                })
            );
            let mut st = ro.prepare(big_sql)?;
            let sr = 'try_25: {
                match st.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                };
                let mut seen = 0i64;
                while (match st.step(ro) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                }) == StepResult::Row
                {
                    seen += 1;
                    assert_eq!(
                        match test_integer(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_25 Err(e),
                        },
                        seen
                    );
                    assert!(
                        st.reading.len() == 1
                            && matches!(st.reading[0].cursor.resume, ScanResume::Rowids)
                            && st.reading[0].cursor.rows.is_empty()
                    );
                    assert!(
                        (match match st.column(1) {
                            Ok(v) => v,
                            Err(e) => break 'try_25 Err(e),
                        } {
                            OwnedVal::Blob(b) => b.len() == 4_194_304,
                            _ => false,
                        })
                    );
                }
                assert_eq!(seen, 36);
                Ok(())
            };
            checked_finish(st, ro)?;
            if let Err(e) = sr {
                return Err(e.into());
            }
            let mut st_f = ro.prepare("SELECT id, zeroblob(4194304) FROM s INDEXED BY ix_s WHERE k = ? ORDER BY id DESC LIMIT 2")?;
            let fr = 'try_26: {
                match st_f.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                };
                assert!(
                    (match st_f.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_26 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st_f, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_26 Err(e),
                        }) == 36
                );
                assert!(
                    (match st_f.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_26 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st_f, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_26 Err(e),
                        }) == 35
                );
                assert!(
                    (match st_f.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_26 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            checked_finish(st_f, ro)?;
            if let Err(e) = fr {
                return Err(e.into());
            }
        }
        // 2. Lazy projection and lazy table-page fetch across distant leaves (no eager evaluation).
        {
            let w = Database::open_writer("/isp1282_lazy.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size = 512; CREATE TABLE lz(id INTEGER PRIMARY KEY, k INT NOT NULL, v INT NOT NULL, pad TEXT NOT NULL); CREATE INDEX ix_lz ON lz(k); BEGIN;")?;
            let mut ins = w.prepare("INSERT INTO lz VALUES (?1, ?2, ?3, ?4)")?;
            let pad = "abcdefghijklmnopqrstuvwxyz0123456789ABCDEF";
            let r = 'try_27: {
                for i in 1i64..=450 {
                    let k: i64 = if i == 1 || i == 225 || i == 450 {
                        2
                    } else if i == 10 || i == 235 {
                        3
                    } else {
                        0
                    };
                    let v: i64 = if i == 225 || i == 10 { i64::MIN } else { i * 5 };
                    match ins.bind(1, &OwnedVal::Int(i)) {
                        Ok(v) => v,
                        Err(e) => break 'try_27 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Int(k)) {
                        Ok(v) => v,
                        Err(e) => break 'try_27 Err(e),
                    };
                    match ins.bind(3, &OwnedVal::Int(v)) {
                        Ok(v) => v,
                        Err(e) => break 'try_27 Err(e),
                    };
                    match ins.bind(4, &OwnedVal::Text(pad.as_bytes().to_vec())) {
                        Ok(v) => v,
                        Err(e) => break 'try_27 Err(e),
                    };
                    let _ = match ins.step(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_27 Err(e),
                    };
                    match ins.reset(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_27 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(ins, w)?;
            if let Err(e) = r {
                return Err(e.into());
            }
            let _ = w.exec("COMMIT")?;
        }
        {
            let ro = Database::open("/isp1282_lazy.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let mut st_err = ro.prepare("SELECT id, abs(v) FROM lz WHERE k = ? ORDER BY id")?;
            let er = 'try_28: {
                match st_err.bind(1, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                assert!(
                    (match st_err.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_28 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st_err, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_28 Err(e),
                        }) == 1
                        && (match test_integer(&st_err, 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_28 Err(e),
                        }) == 5
                );
                assert!(
                    (match 'try_29: {
                        let _ = match st_err.step(ro) {
                            Ok(v) => v,
                            Err(e) => break 'try_29 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::IntegerOverflow),
                    })
                );
                Ok(())
            };
            assert!(matches!(
                checked_finish(st_err, ro),
                Err(Error::IntegerOverflow)
            ));
            if let Err(e) = er {
                return Err(e.into());
            }
            assert_eq!(
                &*fs_prepared(
                    ro,
                    "SELECT id, abs(v) FROM lz WHERE k = ? ORDER BY id LIMIT 1",
                    &[OwnedVal::Int(2)]
                )?,
                "1\t5\n"
            );
            assert_eq!(
                &*fs_prepared(
                    ro,
                    "SELECT id, abs(v) FROM lz WHERE k = ? ORDER BY id LIMIT 1 OFFSET 1",
                    &[OwnedVal::Int(3)]
                )?,
                "235\t1175\n"
            );
            // Later rowids' table pages are fetched only when stepped to.
            let mut st_pg = ro.prepare("SELECT id, pad FROM lz WHERE k = ? ORDER BY id")?;
            let pr = 'try_30: {
                match st_pg.bind(1, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_30 Err(e),
                };
                assert!(
                    (match st_pg.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_30 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st_pg, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_30 Err(e),
                        }) == 1
                );
                let r1 = ro.session.pager.requests;
                assert!(
                    (match st_pg.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_30 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st_pg, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_30 Err(e),
                        }) == 225
                );
                let r2 = ro.session.pager.requests;
                assert!(
                    (match st_pg.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_30 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st_pg, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_30 Err(e),
                        }) == 450
                );
                let r3 = ro.session.pager.requests;
                assert!(
                    (match st_pg.step(ro) {
                        Ok(v) => v,
                        Err(e) => break 'try_30 Err(e),
                    }) == StepResult::Done
                );
                assert!(r2 > r1 && r3 > r2);
                Ok(())
            };
            checked_finish(st_pg, ro)?;
            if let Err(e) = pr {
                return Err(e.into());
            };
            Ok(())
        }
    }
}

#[test]
fn prepared_secondary_index_order_by_id_dml_rollback_savepoint_wal_and_mid_step_mutation_reuse_1282()
-> TestResult {
    {
        let _fs = MemRoot::new();

        for &mode_i in [0u64, 1u64].iter() {
            let path = if mode_i == 0 {
                "/isp1282_dml_del.db"
            } else {
                "/isp1282_dml_wal.db"
            };
            let jmode = if mode_i == 0 { "DELETE" } else { "WAL" };
            let db = Database::open_writer(path, "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!("PRAGMA page_size = 512; PRAGMA journal_mode = {jmode}; CREATE TABLE td(id INTEGER PRIMARY KEY, k INT NOT NULL, v INT NOT NULL); CREATE INDEX ix_td_k ON td(k); INSERT INTO td VALUES (10, 1, 100), (20, 1, 200), (30, 2, 300);")))?;
            let mut st_asc = db.prepare("SELECT id, v FROM td WHERE k = ?1 ORDER BY id")?;
            let mut st_desc = match db.prepare("SELECT id, v FROM td WHERE k = ?1 ORDER BY id DESC")
            {
                Ok(s) => s,
                Err(e) => {
                    test_close_statement(st_asc, db);
                    return Err(e.into());
                }
            };
            let run = 'try_31: {
                let (a0, _, r0) = match isp_stmt_tsv(db, &mut st_asc, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let (d0, _, rd0) = match isp_stmt_tsv(db, &mut st_desc, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert!(r0 && rd0 && a0 == "10\t100\n20\t200\n" && d0 == "20\t200\n10\t100\n");
                // Autocommit INSERT / UPDATE (value + indexed key move in/out) / DELETE; reuse with existing binding.
                let _ = match db.exec("INSERT INTO td VALUES (5, 1, 50), (25, 1, 250); UPDATE td SET v = 205 WHERE id = 20; UPDATE td SET k = 9 WHERE id = 10; UPDATE td SET k = 1 WHERE id = 30; DELETE FROM td WHERE id = 25;") { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
                match st_asc.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let mut keep = Bytes::new();
                while (match st_asc.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                }) == StepResult::Row
                {
                    fs_cell(
                        match st_asc.column(0) {
                            Ok(v) => v,
                            Err(e) => break 'try_31 Err(e),
                        },
                        &mut keep,
                    );
                    keep.push(b'\t');
                    fs_cell(
                        match st_asc.column(1) {
                            Ok(v) => v,
                            Err(e) => break 'try_31 Err(e),
                        },
                        &mut keep,
                    );
                    keep.push(b'\n');
                }
                assert_eq!(
                    &*bytes_to_str(&keep).unwrap_or_default(),
                    "5\t50\n20\t205\n30\t300\n"
                );
                assert_eq!(
                    &*(match isp_stmt_tsv(db, &mut st_desc, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    })
                    .0,
                    "30\t300\n20\t205\n5\t50\n"
                );
                // Explicit BEGIN / ROLLBACK.
                let _ = match db.exec("BEGIN; INSERT INTO td VALUES (1, 1, 11), (40, 1, 400); UPDATE td SET v = 999 WHERE id = 20; DELETE FROM td WHERE id = 5;") { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
                let (in_tx, _, r_tx) = match isp_stmt_tsv(db, &mut st_asc, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert!(r_tx && in_tx == "1\t11\n20\t999\n30\t300\n40\t400\n");
                assert_eq!(
                    &*(match isp_stmt_tsv(db, &mut st_desc, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    })
                    .0,
                    "40\t400\n30\t300\n20\t999\n1\t11\n"
                );
                match st_asc.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                match st_desc.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let _ = match db.exec("ROLLBACK;") {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert_eq!(
                    &*(match isp_stmt_tsv(db, &mut st_asc, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    })
                    .0,
                    "5\t50\n20\t205\n30\t300\n"
                );
                assert_eq!(
                    &*(match isp_stmt_tsv(db, &mut st_desc, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    })
                    .0,
                    "30\t300\n20\t205\n5\t50\n"
                );
                // SAVEPOINT / ROLLBACK TO / RELEASE / COMMIT.
                let _ = match db.exec("BEGIN; INSERT INTO td VALUES (12, 1, 120); SAVEPOINT sp; INSERT INTO td VALUES (15, 1, 150); DELETE FROM td WHERE id = 30;") { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
                assert_eq!(
                    &*(match isp_stmt_tsv(db, &mut st_asc, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    })
                    .0,
                    "5\t50\n12\t120\n15\t150\n20\t205\n"
                );
                match st_asc.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let _ = match db.exec("ROLLBACK TO sp;") {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert_eq!(
                    &*(match isp_stmt_tsv(db, &mut st_asc, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    })
                    .0,
                    "5\t50\n12\t120\n20\t205\n30\t300\n"
                );
                match st_asc.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let _ = match db.exec("RELEASE sp; COMMIT;") {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert_eq!(
                    &*(match isp_stmt_tsv(db, &mut st_asc, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    })
                    .0,
                    "5\t50\n12\t120\n20\t205\n30\t300\n"
                );
                // Rolled-back DROP INDEX restores `.Rowids` index path on reuse.
                match st_asc.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let _ = match db.exec("BEGIN; DROP INDEX ix_td_k;") {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let (dropped, _, r_drop) = match isp_stmt_tsv(db, &mut st_asc, &[OwnedVal::Int(1)])
                {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert!(!r_drop && dropped == "5\t50\n12\t120\n20\t205\n30\t300\n");
                match st_asc.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let _ = match db.exec("ROLLBACK;") {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                let (restored, _, r_rest) = match isp_stmt_tsv(db, &mut st_asc, &[OwnedVal::Int(1)])
                {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert!(r_rest && restored == "5\t50\n12\t120\n20\t205\n30\t300\n");
                // Mid-step DELETE and UPDATE on the same connection do not trigger spurious Corrupt.
                match st_asc.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                match st_asc.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert!(
                    (match st_asc.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st_asc, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_31 Err(e),
                        }) == 5
                );
                let _ = match db
                    .exec("DELETE FROM td WHERE id = 12; UPDATE td SET k = 99 WHERE id = 20;")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert!(
                    (match st_asc.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    }) == StepResult::Row
                        && (match test_integer(&st_asc, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_31 Err(e),
                        }) == 30
                );
                assert!(
                    (match st_asc.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_31 Err(e),
                    }) == StepResult::Done
                );
                Ok(())
            };
            let fa = checked_finish(st_asc, db);
            let fb = checked_finish(st_desc, db);
            if let Err(e) = run {
                return Err(e.into());
            }
            if let Err(e) = fa {
                return Err(e.into());
            }
            if let Err(e) = fb {
                return Err(e.into());
            }
        }
        Ok(())
    }
}

#[test]
fn dml_prefix_seeks_untrusted_numeric_single_column_int_index_and_without_rowid_deferred_subquery_secondary_index()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. Untrusted ASC NUMERIC-affinity single-column BINARY index certifies and seeks via .Prefix,
        //    DESC NUMERIC stays uncertified, conjunctive INTEGER equality stays off .Prefix (so
        //    mu_pick_range keeps an already-certified sibling index), and bare INTEGER equality in
        //    mt_dml_proof (mu_select) returns .Primary via mu_eq_cmp when class counts are unavailable.
        {
            let db = Database::open_writer("/isp_num_dml.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "    PRAGMA page_size = 512;
    CREATE TABLE tn(id INTEGER PRIMARY KEY, a NUMERIC, pad TEXT);
    CREATE INDEX ia ON tn(a);
    CREATE TABLE ti(id INTEGER PRIMARY KEY, b INT, c INT);
    CREATE INDEX ib ON ti(b);
    CREATE INDEX ic ON ti(c);
    INSERT INTO ti VALUES (1, 10, 1);
    CREATE TABLE tnd(id INTEGER PRIMARY KEY, a NUMERIC);
    CREATE INDEX iad ON tnd(a DESC);
    INSERT INTO tnd VALUES (1, 10);
    CREATE TABLE tnm(id INTEGER PRIMARY KEY, a NUMERIC);
    CREATE INDEX iam ON tnm(a);
    INSERT INTO tnm VALUES (1, 20), (2, 10), (3, 'abc');",
            )?;
            let mut ins = db.prepare("INSERT INTO tn VALUES (?, ?, ?)")?;
            let pad = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
            let load = 'try_32: {
                let _ = match db.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                for i in 1..=600i64 {
                    match ins.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    };
                    match ins.bind(1, &OwnedVal::Int(i)) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Int(i)) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    };
                    match ins.bind(3, &OwnedVal::text(pad)) {
                        Ok(v) => v,
                        Err(e) => break 'try_32 Err(e),
                    };
                    assert!(
                        (match ins.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_32 Err(e),
                        }) == StepResult::Done
                    );
                }
                let _ = match db.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                Ok(())
            };
            let fin = checked_finish(ins, db);
            load?;
            fin?;
        }
        {
            let db = Database::open_writer("/isp_num_dml.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(!db.session.facts.trusted);
            fresh_catalog(&mut db.session)?;
            assert!(
                !mt_cov_exact(&db.session, 0)
                    && !mt_cov_exact(&db.session, 1)
                    && !mt_cov_exact(&db.session, 2)
                    && !mt_cov_exact(&db.session, 3)
            );
            let u1 = db.exec("UPDATE tn SET pad = 'u1' WHERE a = 10")?;
            assert_eq!(u1.changes, 1);
            assert!(
                mt_cov_exact(&db.session, 0)
                    && !mt_cov_exact(&db.session, 1)
                    && !mt_cov_exact(&db.session, 2)
                    && !mt_cov_exact(&db.session, 3)
            );
            // mu_select now sees certified exact coverage on ia and returns .Complete.
            assert!(matches!(
                mt_dml_proof(&mut db.session, "DELETE FROM tn WHERE a = 20")?,
                SearchProof::Complete(_)
            ));
            let r0 = db.session.pager.requests;
            let d1 = db.exec("DELETE FROM tn WHERE a = 20")?;
            let r_del = db.session.pager.requests - r0;
            assert_eq!(d1.changes, 1);
            let (chk_u, _) = isp_query_tsv(
                db,
                "SELECT id, pad FROM tn WHERE id IN (10, 20) ORDER BY id",
            )?;
            assert_eq!(&*chk_u, "10\tu1\n");
            // Adding a TEXT value into NUMERIC column a makes mu_tree_prefix_has_mixed_affinity true,
            // so even with ia certified, mu_select safely falls back to .Primary and leaves TEXT intact.
            let _ = db.exec("INSERT INTO tn VALUES (601, 'abc', 'txt')")?;
            assert!(mt_cov_exact(&db.session, 0));
            assert!(matches!(
                mt_dml_proof(&mut db.session, "DELETE FROM tn WHERE a = 30")?,
                SearchProof::Primary
            ));
            let d2 = db.exec("DELETE FROM tn WHERE a = 30")?;
            assert_eq!(d2.changes, 1);
            let (chk_t, _) = isp_query_tsv(
                db,
                "SELECT id, a, pad FROM tn WHERE id IN (30, 601) ORDER BY id",
            )?;
            assert_eq!(&*chk_t, "601\tabc\ttxt\n");
            // Bare INTEGER equality in mt_dml_proof -> mu_select returns .Primary via mu_eq_cmp
            // when class counts are unavailable (before mu_pick_range or mu_use_untrusted_prefix).
            db.session.facts.current = ClassWork::Unavailable;
            assert!(matches!(
                mt_dml_proof(&mut db.session, "DELETE FROM ti WHERE b = 10")?,
                SearchProof::Primary
            ));
            // Conjunctive INTEGER predicate bypasses mu_eq_cmp and hits mu_use_untrusted_prefix:
            // with ic pre-certified, ib (picked first by mu_find_index_prefix) stays uncertified
            // because mu_use_untrusted_prefix excludes INTEGER affinity and mu_pick_range picks ic.
            let dc = db.exec("DELETE FROM ti WHERE c = 99")?;
            assert!(
                dc.changes == 0 && !mt_cov_exact(&db.session, 1) && mt_cov_exact(&db.session, 2)
            );
            let dbc = db.exec("DELETE FROM ti WHERE b = 10 AND c = 99")?;
            assert!(dbc.changes == 0 && !mt_cov_exact(&db.session, 1));
            // DESC single-column NUMERIC index stays uncertified (mu_tree_prefix_has_mixed_affinity rejects non-ASC).
            let dd = db.exec("DELETE FROM tnd WHERE a = 10")?;
            assert!(dd.changes == 1 && !mt_cov_exact(&db.session, 3));
            // Fresh-open mixed-affinity ASC NUMERIC index (containing TEXT 'abc') also stays uncertified
            // (.Unknown) and falls back directly to the primary table without wasting a certification scan.
            assert!(!mt_cov_exact(&db.session, 4));
            let dnm = db.exec("DELETE FROM tnm WHERE a = 10")?;
            assert!(dnm.changes == 1 && !mt_cov_exact(&db.session, 4));
            assert!(
                (db.session.facts.coverage.len() <= 4
                    || matches!(db.session.facts.coverage[4], Coverage::Unknown))
            );
            let (chk_nm, _) = isp_query_tsv(db, "SELECT id, a FROM tnm ORDER BY id")?;
            assert_eq!(&*chk_nm, "1\t20\n3\tabc\n");
            let ro = Database::open("/isp_num_dml.db")?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let rs0 = ro.session.pager.requests;
            let (cnt, _) = isp_query_tsv(ro, "SELECT count(*) FROM tn NOT INDEXED WHERE a = 40")?;
            let r_scan = ro.session.pager.requests - rs0;
            assert_eq!(&*cnt, "1\n");
            assert!(r_del * 3 < r_scan);
        }
        // 2. collect_deferred_targets on a WITHOUT ROWID table falls through to secondary-index lookup
        //    when no PK prefix is pinned, certifying on untrusted opens and seeking in O(log N) when trusted.
        {
            let db = Database::open_writer("/isp_wr_def.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "    PRAGMA page_size = 512;
    CREATE TABLE tw(k1 INT, k2 INT, s INT, pad TEXT, PRIMARY KEY(k1, k2)) WITHOUT ROWID;
    CREATE INDEX ixs ON tw(s);
    CREATE TABLE twm(k NUMERIC PRIMARY KEY, s INT) WITHOUT ROWID;
    CREATE INDEX ixms ON twm(s);
    INSERT INTO twm VALUES (10, 10), ('abc', 20);
    CREATE TABLE twd(k INT PRIMARY KEY, s NUMERIC) WITHOUT ROWID;
    CREATE INDEX ixd ON twd(s DESC);
    INSERT INTO twd VALUES (1, 10), (2, 20);
    CREATE TABLE tag(s INT);
    INSERT INTO tag VALUES (10), (20), (21);",
            )?;
            let mut ins = db.prepare("INSERT INTO tw VALUES (?, ?, ?, ?)")?;
            let pad = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
            let load = 'try_33: {
                let _ = match db.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_33 Err(e),
                };
                for i in 1..=600i64 {
                    match ins.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    };
                    match ins.bind(1, &OwnedVal::Int(i / 20)) {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    };
                    match ins.bind(2, &OwnedVal::Int(i)) {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    };
                    match ins.bind(3, &OwnedVal::Int(i)) {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    };
                    match ins.bind(4, &OwnedVal::text(pad)) {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    };
                    assert!(
                        (match ins.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_33 Err(e),
                        }) == StepResult::Done
                    );
                }
                let _ = match db.exec(
                    "INSERT INTO tw VALUES (0, 1000, 20, 'dup'), (50, 1001, 20, 'dup2'); COMMIT;",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_33 Err(e),
                };
                Ok(())
            };
            let fin = checked_finish(ins, db);
            load?;
            fin?;
        }
        {
            let db = Database::open_writer("/isp_wr_def.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(!db.session.facts.trusted);
            fresh_catalog(&mut db.session)?;
            assert!(!mt_cov_exact(&db.session, 0));
            let d1 = db.exec(
                "DELETE FROM tw WHERE s = 10 AND EXISTS(SELECT 1 FROM tag WHERE tag.s = tw.s)",
            )?;
            assert!(d1.changes == 1 && mt_cov_exact(&db.session, 0));
            let rd0 = db.session.pager.requests;
            let d0 = db.exec(
                "DELETE FROM tw WHERE s = 999999 AND EXISTS(SELECT 1 FROM tag WHERE tag.s = tw.s)",
            )?;
            let r_d0 = db.session.pager.requests - rd0;
            assert_eq!(d0.changes, 0);
            assert!(r_d0 < 64);
            // Mixed-affinity PK prefix on twm (k = 10 with stored TEXT 'abc') also falls through
            // to secondary index ixms and certifies it.
            assert!(!mt_cov_exact(&db.session, 1));
            let dm = db.exec("DELETE FROM twm WHERE k = 10 AND s = 10 AND EXISTS(SELECT 1 FROM tag WHERE tag.s = twm.s)")?;
            assert!(dm.changes == 1 && mt_cov_exact(&db.session, 1));
            let (chkm, _) = isp_query_tsv(db, "SELECT k, s FROM twm")?;
            assert_eq!(&*chkm, "abc\t20\n");
            // Unusable DESC integer secondary index on a WITHOUT ROWID deferred DELETE
            // stays uncertified (mu_tree_prefix_has_mixed_affinity rejects it before certification).
            assert!(!mt_cov_exact(&db.session, 2));
            let ddesc = db.exec(
                "DELETE FROM twd WHERE s = 10 AND EXISTS(SELECT 1 FROM tag WHERE tag.s = twd.s)",
            )?;
            assert!(ddesc.changes == 1 && !mt_cov_exact(&db.session, 2));
            let (chkd, _) = isp_query_tsv(db, "SELECT k, s FROM twd")?;
            assert_eq!(&*chkd, "2\t20\n");
        }
        {
            let dbt = Database::open_writer_trusted("/isp_wr_def.db", "")?;
            let mut dbt_scope = Scoped::new(dbt, Database::close);
            let dbt = &mut *dbt_scope;
            assert!(dbt.session.facts.trusted);
            let r0 = dbt.session.pager.requests;
            let u1 = dbt.exec(
                "UPDATE tw SET pad = (SELECT 'hit' FROM tag WHERE tag.s = tw.s) WHERE s = 20",
            )?;
            let r_seek = dbt.session.pager.requests - r0;
            assert_eq!(u1.changes, 3);
            let rs_dml0 = dbt.session.pager.requests;
            let u_scan = dbt.exec("UPDATE tw SET pad = (SELECT 'hit' FROM tag WHERE tag.s = tw.s) WHERE s + 0 = 999999")?;
            let r_scan_dml = dbt.session.pager.requests - rs_dml0;
            assert_eq!(u_scan.changes, 0);
            let rm0 = dbt.session.pager.requests;
            let u_miss = dbt.exec(
                "UPDATE tw SET pad = (SELECT 'hit' FROM tag WHERE tag.s = tw.s) WHERE s = 999999",
            )?;
            let r_miss = dbt.session.pager.requests - rm0;
            assert_eq!(u_miss.changes, 0);
            assert!(r_miss < 64);
            assert!(r_miss * 8 < r_scan_dml);
            assert!(r_seek * 3 < r_scan_dml);
            // PK-prefix deferred subquery path still works cleanly alongside secondary-index fallback.
            let u2 = dbt.exec("UPDATE tw SET pad = (SELECT 'pk' FROM tag WHERE tag.s = 21) WHERE k1 = 1 AND s = 21")?;
            assert_eq!(u2.changes, 1);
            let (chk, _) = isp_query_tsv(
                dbt,
                "SELECT k1, k2, pad FROM tw WHERE k2 IN (10, 20, 21, 1000, 1001) ORDER BY k1, k2",
            )?;
            assert_eq!(
                &*chk,
                "0\t1000\thit\n1\t20\thit\n1\t21\tpk\n50\t1001\thit\n"
            );
            Ok(())
        }
    }
}

pub fn check_trim_unique_zero_alloc(ts: &mut TrimSeen) -> Result<(), Error> {
    let _budget = AllocBudget::new(0);
    trim_seen_check_unique(ts, None)
}

pub fn check_trim_scan_budget(
    p: &mut Pager,
    s: &Schema,
    t: TableRef<'_>,
    sql: &str,
    untrimmed_sql: &str,
    want_rows: u64,
    slot_bytes: u64,
) -> Result<(u64, bool), Error> {
    let mut q = parse_read(sql.as_bytes(), &[], None)?;
    bind_query(&mut q, t)?;
    let Some(plan) = choose_index(s, &q, t)? else {
        return Err(Error::Corrupt);
    };
    let Some((lim, rev)) = trim_index_order(s, &q, t, &plan, u64::MAX) else {
        return Err(Error::Corrupt);
    };
    assert_eq!(lim, want_rows);
    let mut qu = parse_read(untrimmed_sql.as_bytes(), &[], None)?;
    bind_query(&mut qu, t)?;
    let Some(pu) = choose_index(s, &qu, t)? else {
        return Err(Error::Corrupt);
    };
    let mut out = Output {
        buf: Bytes::new(),
        destination: Destination::Discard,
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
    let mut base_acc = accumulator(&q, false);
    let _ = scan_secondary(p, &q, t, s, &plan, &mut base_acc, &mut out)?;
    let rows_ret = base_acc.results.retained;
    assert!(
        base_acc.results.rows.len() as u64 == want_rows
            && rows_ret > 0
            && rows_ret % want_rows == 0
    );
    assert_eq!(base_acc.seen, want_rows);
    // Table has want_rows + 1 matching rows (4 vs LIMIT 3). At exact want_rows headroom
    // (no room left for TrimSeen alongside rows), LIMIT 3 verifies the 3-hit prefix in
    // .VerifyOnly, drops TrimSeen, and emits the 3 rows in .EmitOnly without scanning row 4.
    let row1 = rows_ret / want_rows;
    let exact_rows_seed = MAX_RETAINED - rows_ret;
    let mut trimmed_exact = accumulator(&q, false);
    trimmed_exact.results.retained = exact_rows_seed;
    let _ = scan_secondary(p, &q, t, s, &plan, &mut trimmed_exact, &mut out)?;
    assert!(
        trimmed_exact.results.rows.len() as u64 == want_rows
            && trimmed_exact.results.retained == MAX_RETAINED
            && trimmed_exact.seen == want_rows
    );
    // Untrimmed LIMIT (MAX_INDEX_IDS + 1) needs want_rows + 1 rows of headroom: it fails at
    // exact want_rows headroom and succeeds at want_rows + 1 headroom.
    let mut untrimmed_tight = accumulator(&qu, false);
    untrimmed_tight.results.retained = exact_rows_seed;
    assert!(matches!(
        scan_secondary(p, &qu, t, s, &pu, &mut untrimmed_tight, &mut out),
        Err(Error::ResourceLimit)
    ));
    let mut untrimmed_exact = accumulator(&qu, false);
    untrimmed_exact.results.retained = exact_rows_seed - row1;
    let _ = scan_secondary(p, &qu, t, s, &pu, &mut untrimmed_exact, &mut out)?;
    assert!(
        untrimmed_exact.results.rows.len() as u64 == want_rows + 1
            && untrimmed_exact.results.retained == MAX_RETAINED
    );
    // One byte short of want_rows headroom: both queries fail identically.
    let short_rows_seed = MAX_RETAINED - rows_ret + 1;
    let mut trimmed_short = accumulator(&q, false);
    trimmed_short.results.retained = short_rows_seed;
    assert!(matches!(
        scan_secondary(p, &q, t, s, &plan, &mut trimmed_short, &mut out),
        Err(Error::ResourceLimit)
    ));
    let mut untrimmed_short = accumulator(&qu, false);
    untrimmed_short.results.retained = short_rows_seed;
    assert!(matches!(
        scan_secondary(p, &qu, t, s, &pu, &mut untrimmed_short, &mut out),
        Err(Error::ResourceLimit)
    ));
    assert_eq!(
        trimmed_short.results.rows.len() as u64,
        untrimmed_short.results.rows.len() as u64
    );
    assert_eq!(
        trimmed_short.results.retained,
        untrimmed_short.results.retained
    );
    // Mid-scan emit fallback: room for TrimSeen plus want_rows - 1 rows, 1 byte short of
    // holding TrimSeen alongside the want_rows-th row; drops buffered rows into .VerifyOnly,
    // releases TrimSeen, and emits all want_rows in .EmitOnly.
    let mid_seed = MAX_RETAINED - rows_ret - slot_bytes + 1;
    let mut mid_acc = accumulator(&q, false);
    mid_acc.results.retained = mid_seed;
    let _ = scan_secondary(p, &q, t, s, &plan, &mut mid_acc, &mut out)?;
    assert!(
        mid_acc.results.rows.len() as u64 == want_rows
            && mid_acc.seen == want_rows
            && mid_acc.results.retained == mid_seed + rows_ret
    );
    // Zero-retained-row scan (plan.all_stripped with emit rejecting every hit) fails Corrupt
    // when TrimSeen fits and releases its charge via defer.
    q.filter = Some(push_node(&mut q, ExprKind::Lit(Val::Int(0))));
    let mut filt_acc = accumulator(&q, false);
    assert!(matches!(
        scan_secondary(p, &q, t, s, &plan, &mut filt_acc, &mut out),
        Err(Error::Corrupt)
    ));
    assert!(filt_acc.results.retained == 0 && filt_acc.seen == 0);
    Ok((rows_ret, rev))
}

#[test]
fn trimmed_without_rowid_secondary_scan_charges_trimseen_from_vec_cap_and_re_verifies_in_two_passes()
-> TestResult {
    let c0 = TableCell {
        rowid: 0,
        payload_off: 16,
        total: 4,
        local: 4,
    };
    let h1 = PrimaryHit { page: 2, cell: c0 };
    let h2 = PrimaryHit {
        page: 2,
        cell: TableCell {
            rowid: 0,
            payload_off: 32,
            total: 4,
            local: 4,
        },
    };
    let h3 = PrimaryHit { page: 3, cell: c0 };
    let dummy_q = parse_read(b"SELECT 1", &[], None)?;
    // Untrimmed and LIMIT <= 1 skip tracking even with zero headroom.
    let idle_limits: [Option<u64>; 3] = [None, Some(0), Some(1)];
    for &lim in idle_limits.iter() {
        let mut idle_acc = accumulator(&dummy_q, false);
        idle_acc.results.retained = MAX_RETAINED;
        let mut idle = trim_seen_new(lim, MAX_RETAINED);
        trim_seen_record(&mut idle, h1, &mut idle_acc)?;
        assert!(
            idle.locators.is_empty()
                && idle.charged == 0
                && idle_acc.results.retained == MAX_RETAINED
        );
    }
    // Distinct hits charge live Vec.cap() * 8 on native (reserved minimum on VM); duplicates fail Corrupt.
    let mut ts_acc = accumulator(&dummy_q, false);
    let mut ts = trim_seen_new(Some(3), 0);
    trim_seen_record(&mut ts, h1, &mut ts_acc)?;
    let slot_bytes = ts.charged;
    assert!(slot_bytes >= 24 && ts_acc.results.retained == slot_bytes);
    if 0u64 == 0 {
        assert_eq!(slot_bytes, ts.locators.capacity() as u64 * 8);
    } else {
        assert_eq!(slot_bytes, 24);
    }
    trim_seen_record(&mut ts, h2, &mut ts_acc)?;
    trim_seen_record(&mut ts, h1, &mut ts_acc)?;
    assert!(matches!(
        trim_seen_finish_pass(&mut ts, 3, 3, &mut ts_acc.results.retained),
        Err(Error::Corrupt)
    ));
    trim_seen_release(&mut ts, &mut ts_acc.results.retained);
    assert!(ts_acc.results.retained == 0 && ts.charged == 0 && ts.locators.is_empty());
    // Duplicate caught before failing ResourceLimit when a resize would exceed MAX_RETAINED with no rows to drop.
    let mut dup_acc = accumulator(&dummy_q, false);
    let mut dup = trim_seen_new(Some(20), 0);
    let first_hit = PrimaryHit { page: 10, cell: c0 };
    trim_seen_record(&mut dup, first_hit, &mut dup_acc)?;
    let initial_cap = dup.charged / 8;
    assert!(initial_cap >= 8);
    for i in 1u64..initial_cap {
        trim_seen_record(
            &mut dup,
            PrimaryHit {
                page: (10 + i) as u32,
                cell: c0,
            },
            &mut dup_acc,
        )?;
    }
    let dup_charged = dup.charged;
    let mut tight_acc = accumulator(&dummy_q, false);
    tight_acc.results.retained = MAX_RETAINED - 1;
    dup.base_retained = MAX_RETAINED - 1 - dup_charged;
    assert!(matches!(
        trim_seen_record(&mut dup, first_hit, &mut tight_acc),
        Err(Error::Corrupt)
    ));
    trim_seen_release(&mut dup, &mut dup_acc.results.retained);
    assert!(dup_acc.results.retained == 0 && dup_charged == initial_cap * 8);
    // Distinct hit with insufficient headroom and no buffered rows fails ResourceLimit cleanly.
    let fb_seed = MAX_RETAINED - 16;
    let mut fb_acc = accumulator(&dummy_q, false);
    fb_acc.results.retained = fb_seed;
    let mut fb = trim_seen_new(Some(20), fb_seed);
    assert!(matches!(
        trim_seen_record(&mut fb, h3, &mut fb_acc),
        Err(Error::ResourceLimit)
    ));
    assert!(fb.charged == 0 && fb.locators.is_empty() && fb_acc.results.retained == fb_seed);
    // Uniqueness check above 16,384 shuffled locators runs with zero heap allocations.
    let big_n: u64 = 20_000;
    let mut big_locs = Vec::with_capacity(big_n as usize);
    for i in 0u64..big_n {
        big_locs.push(((i * 2_654_435_761) & 0xFFFF_FFFF) | 1 << 33);
    }
    let mut big_dup_locs = big_locs.clone();
    let repeat_val = big_dup_locs[0];
    big_dup_locs[(big_n - 1) as usize] = repeat_val;
    let mut big_ts = TrimSeen {
        locators: big_locs,
        limit: big_n,
        phase: TrimPhase::Combined,
        charged: 0,
        base_retained: 0,
    };
    check_trim_unique_zero_alloc(&mut big_ts)?;
    let mut big_dup_ts = TrimSeen {
        locators: big_dup_locs,
        limit: big_n,
        phase: TrimPhase::Combined,
        charged: 0,
        base_retained: 0,
    };
    assert!(matches!(
        check_trim_unique_zero_alloc(&mut big_dup_ts),
        Err(Error::Corrupt)
    ));
    let mut row1_bytes: u64 = 0;
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/isp_trim_budget.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE tb(id INT PRIMARY KEY, b INT) WITHOUT ROWID; CREATE INDEX ixb ON tb(b); INSERT INTO tb VALUES (1, 10), (2, 20), (3, 30), (4, 40);")?;
        }
        {
            let p = Pager::open("/isp_trim_budget.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("tb") else {
                return Err(Error::Corrupt.into());
            };
            let t = table_ref_of(&s.tables[ti as usize]);
            let (asc_ret, asc_rev) = check_trim_scan_budget(
                p,
                &s,
                t,
                "SELECT b FROM tb WHERE b >= 0 ORDER BY b ASC LIMIT 3",
                "SELECT b FROM tb WHERE b >= 0 ORDER BY b ASC LIMIT 1048577",
                3,
                slot_bytes,
            )?;
            let (desc_ret, desc_rev) = check_trim_scan_budget(
                p,
                &s,
                t,
                "SELECT b FROM tb WHERE b >= 0 ORDER BY b DESC LIMIT 3",
                "SELECT b FROM tb WHERE b >= 0 ORDER BY b DESC LIMIT 1048577",
                3,
                slot_bytes,
            )?;
            assert!(!asc_rev && desc_rev && asc_ret == desc_ret);
            // LIMIT 1 leaves room only for its single emitted row (zero TrimSeen charge).
            let mut out = Output {
                buf: Bytes::new(),
                destination: Destination::Discard,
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
            let mut q1 = parse_read(
                b"SELECT b FROM tb WHERE b >= 0 ORDER BY b ASC LIMIT 1",
                &[],
                None,
            )?;
            bind_query(&mut q1, t)?;
            let Some(p1) = choose_index(&s, &q1, t)? else {
                return Err(Error::Corrupt.into());
            };
            row1_bytes = asc_ret / 3;
            let mut a1 = accumulator(&q1, false);
            a1.results.retained = MAX_RETAINED - row1_bytes;
            let _ = scan_secondary(p, &q1, t, &s, &p1, &mut a1, &mut out)?;
            assert!(a1.results.rows.len() == 1 && a1.results.retained == MAX_RETAINED);
        }
        // Corrupt duplicate locator fails Corrupt when emit hits MAX_RETAINED and transitions to .VerifyOnly.
        {
            let w = Database::open_writer("/isp_trim_budget_dup.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=512; CREATE TABLE tb(id INT PRIMARY KEY, b INT) WITHOUT ROWID; CREATE INDEX ixb ON tb(b); INSERT INTO tb VALUES (1, 10), (2, 20);")?;
        }
        let droot = isp_index_root("/isp_trim_budget_dup.db", "ixb")?;
        let mut dimg = fs::read("/isp_trim_budget_dup.db")?;
        let drows: Vec<WriteRow> = vec![
            WriteRow {
                id: 0,
                vals: vec![OwnedVal::Int(10), OwnedVal::Int(1)],
            },
            WriteRow {
                id: 0,
                vals: vec![OwnedVal::Int(20), OwnedVal::Int(1)],
            },
        ];
        pack_tree(
            &mut dimg,
            512,
            droot,
            PayloadKind::Index,
            &drows,
            &Vec::new(),
            &vec![0, 1],
        )?;
        fs::write("/isp_trim_budget_dup.db", &dimg)?;
        {
            let p = Pager::open("/isp_trim_budget_dup.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("tb") else {
                return Err(Error::Corrupt.into());
            };
            let t = table_ref_of(&s.tables[ti as usize]);
            let mut out = Output {
                buf: Bytes::new(),
                destination: Destination::Discard,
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
            for &sql in [
                "SELECT b FROM tb WHERE b >= 0 ORDER BY b ASC LIMIT 2",
                "SELECT b FROM tb WHERE b >= 0 ORDER BY b DESC LIMIT 2",
            ]
            .iter()
            {
                let mut q = parse_read(sql.as_bytes(), &[], None)?;
                bind_query(&mut q, t)?;
                let Some(plan) = choose_index(&s, &q, t)? else {
                    return Err(Error::Corrupt.into());
                };
                let seed = MAX_RETAINED - row1_bytes - slot_bytes;
                let mut acc = accumulator(&q, false);
                acc.results.retained = seed;
                assert!(matches!(
                    scan_secondary(p, &q, t, &s, &plan, &mut acc, &mut out),
                    Err(Error::Corrupt)
                ));
                assert_eq!(acc.results.retained, seed);
            }
        }
        // LIMIT 18 at exact 18-row headroom forces the 16->32 resize at hit 17 into .VerifyOnly.
        // A clean 20-row table succeeds with 18 rows; a duplicate at hit 18 (matching pre-drop
        // hit 1 or post-drop hit 17) still fails Corrupt in both ASC and DESC order.
        {
            let w = Database::open_writer("/isp_trim_budget_18.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA page_size=4096; CREATE TABLE tb(id INT PRIMARY KEY, b INT) WITHOUT ROWID; CREATE INDEX ixb ON tb(b);")?;
            for i in 1i64..21 {
                let _ = w.exec(&Str::from(format!(
                    "INSERT INTO tb VALUES ({i}, {});",
                    i * 10
                )))?;
            }
        }
        let seed18 = MAX_RETAINED - 18 * row1_bytes;
        {
            let p = Pager::open("/isp_trim_budget_18.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("tb") else {
                return Err(Error::Corrupt.into());
            };
            let t = table_ref_of(&s.tables[ti as usize]);
            let mut out = Output {
                buf: Bytes::new(),
                destination: Destination::Discard,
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
            for &sql in [
                "SELECT b FROM tb WHERE b >= 0 ORDER BY b ASC LIMIT 18",
                "SELECT b FROM tb WHERE b >= 0 ORDER BY b DESC LIMIT 18",
            ]
            .iter()
            {
                let mut q = parse_read(sql.as_bytes(), &[], None)?;
                bind_query(&mut q, t)?;
                let Some(plan) = choose_index(&s, &q, t)? else {
                    return Err(Error::Corrupt.into());
                };
                let mut ok_acc = accumulator(&q, false);
                ok_acc.results.retained = seed18;
                let _ = scan_secondary(p, &q, t, &s, &plan, &mut ok_acc, &mut out)?;
                assert!(
                    ok_acc.results.rows.len() == 18
                        && ok_acc.seen == 18
                        && ok_acc.results.retained == MAX_RETAINED
                );
                let mut short_acc = accumulator(&q, false);
                short_acc.results.retained = seed18 + 1;
                assert!(matches!(
                    scan_secondary(p, &q, t, &s, &plan, &mut short_acc, &mut out),
                    Err(Error::ResourceLimit)
                ));
                assert_eq!(short_acc.results.rows.len() as u64, 17);
            }
        }
        let root18 = isp_index_root("/isp_trim_budget_18.db", "ixb")?;
        let base_img18 = fs::read("/isp_trim_budget_18.db")?;
        let dup_cases: [(i64, i64, Str); 4] = [
            (
                18,
                1,
                Str::lit("SELECT b FROM tb WHERE b >= 0 ORDER BY b ASC LIMIT 18"),
            ),
            (
                18,
                17,
                Str::lit("SELECT b FROM tb WHERE b >= 0 ORDER BY b ASC LIMIT 18"),
            ),
            (
                3,
                20,
                Str::lit("SELECT b FROM tb WHERE b >= 0 ORDER BY b DESC LIMIT 18"),
            ),
            (
                3,
                4,
                Str::lit("SELECT b FROM tb WHERE b >= 0 ORDER BY b DESC LIMIT 18"),
            ),
        ];
        for (bad_pos, target_id, sql) in dup_cases.iter() {
            let mut img = base_img18.clone();
            let mut rows = Vec::with_capacity(20);
            for i in 1i64..21 {
                let pk = if i == *bad_pos { *target_id } else { i };
                rows.push(WriteRow {
                    id: 0,
                    vals: vec![OwnedVal::Int(i * 10), OwnedVal::Int(pk)],
                });
            }
            pack_tree(
                &mut img,
                4096,
                root18,
                PayloadKind::Index,
                &rows,
                &Vec::new(),
                &vec![0, 1],
            )?;
            fs::write("/isp_trim_budget_18_dup.db", &img)?;
            let p = Pager::open("/isp_trim_budget_18_dup.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("tb") else {
                return Err(Error::Corrupt.into());
            };
            let t = table_ref_of(&s.tables[ti as usize]);
            let mut out = Output {
                buf: Bytes::new(),
                destination: Destination::Discard,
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
            let mut q = parse_read(sql.as_bytes(), &[], None)?;
            bind_query(&mut q, t)?;
            let Some(plan) = choose_index(&s, &q, t)? else {
                return Err(Error::Corrupt.into());
            };
            let mut acc = accumulator(&q, false);
            acc.results.retained = seed18;
            assert!(matches!(
                scan_secondary(p, &q, t, &s, &plan, &mut acc, &mut out),
                Err(Error::Corrupt)
            ));
            assert!(acc.results.retained == seed18 && acc.results.rows.is_empty());
        }
        Ok(())
    }
}

#[test]
fn unfiltered_order_by_on_an_indexed_column_with_limit_uses_a_trimmed_index_scan() -> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/isp_order_only.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY, rank INTEGER, tag TEXT, gone INTEGER NOT NULL, pad TEXT); CREATE INDEX by_rank ON t(rank); CREATE INDEX by_tag_nc ON t(tag COLLATE NOCASE); CREATE INDEX by_gone_part ON t(gone) WHERE gone = 0; CREATE TABLE td(id INTEGER PRIMARY KEY, k INTEGER); CREATE INDEX by_k_desc ON td(k DESC); CREATE TABLE wr(id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, v TEXT) WITHOUT ROWID; CREATE INDEX wr_by_rank ON wr(rank); CREATE INDEX wr_by_id ON wr(id, rank); CREATE TABLE emp(id INTEGER PRIMARY KEY, rank INTEGER); CREATE INDEX emp_rank ON emp(rank); BEGIN;")?;
            for i in 1u64..601 {
                let r = 601 - i;
                let g: i64 = if i % 10 == 0 { 1 } else { 0 };
                let _ = db.exec(&Str::from(format!(
                    "INSERT INTO t VALUES({i}, {r}, 't{r}', {g}, 'padding-value-for-pages');"
                )))?;
                let _ = db.exec(&Str::from(format!(
                    "INSERT INTO wr VALUES({i}, {r}, 'v{i}');"
                )))?;
            }
            let _ = db.exec("INSERT INTO t VALUES(601, NULL, 'Alpha', 0, 'p'), (602, NULL, 'beta', 0, 'p'), (603, 0, 'alpha2', 0, 'p');")?;
            let _ =
                db.exec("INSERT INTO td VALUES(1, 30), (2, NULL), (3, 10), (4, 20); COMMIT;")?;
        }
        // Rowid table: ASC, DESC, OFFSET, covering and non-covering projections read far fewer pages than NOT INDEXED.
        {
            let ro_ix = Database::open("/isp_order_only.db")?;
            let mut ro_ix_scope = Scoped::new(ro_ix, Database::close);
            let ro_ix = &mut *ro_ix_scope;
            let r0 = ro_ix.session.pager.requests;
            let (asc3, p_asc) =
                isp_query_tsv(ro_ix, "SELECT id, rank FROM t ORDER BY rank ASC LIMIT 3")?;
            let ix_reqs = ro_ix.session.pager.requests - r0;
            assert!(matches!(p_asc, Plan::IndexScan));
            let ro_sc = Database::open("/isp_order_only.db")?;
            let mut ro_sc_scope = Scoped::new(ro_sc, Database::close);
            let ro_sc = &mut *ro_sc_scope;
            let s0 = ro_sc.session.pager.requests;
            let (ref_asc3, p_ref) = isp_query_tsv(
                ro_sc,
                "SELECT id, rank FROM t NOT INDEXED ORDER BY rank ASC LIMIT 3",
            )?;
            let sc_reqs = ro_sc.session.pager.requests - s0;
            assert!(matches!(p_ref, Plan::TableScan));
            assert_eq!(&*asc3, &*ref_asc3);
            assert!(ix_reqs * 2 < sc_reqs);
            let (desc3, p_desc) = isp_query_tsv(
                ro_ix,
                "SELECT id, rank, pad FROM t ORDER BY rank DESC LIMIT 3",
            )?;
            let (ref_desc3, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, rank, pad FROM t NOT INDEXED ORDER BY rank DESC LIMIT 3",
            )?;
            assert!(matches!(p_desc, Plan::IndexScan));
            assert_eq!(&*desc3, &*ref_desc3);
            let (off3, p_off) = isp_query_tsv(
                ro_ix,
                "SELECT id, rank FROM t ORDER BY rank ASC LIMIT 3 OFFSET 4",
            )?;
            let (ref_off3, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, rank FROM t NOT INDEXED ORDER BY rank ASC LIMIT 3 OFFSET 4",
            )?;
            assert!(matches!(p_off, Plan::IndexScan));
            assert_eq!(&*off3, &*ref_off3);
            let (z, p_z) = isp_query_tsv(ro_ix, "SELECT id FROM t ORDER BY rank LIMIT 0")?;
            assert!(z == "" && matches!(p_z, Plan::LimitZero));
            // DESC index scanned both forward (DESC) and reverse (ASC), including NULLs.
            let (dd, p_dd) = isp_query_tsv(ro_ix, "SELECT id, k FROM td ORDER BY k DESC LIMIT 2")?;
            assert!(matches!(p_dd, Plan::IndexScan) && dd == "1\t30\n4\t20\n");
            let (da, p_da) = isp_query_tsv(ro_ix, "SELECT id, k FROM td ORDER BY k ASC LIMIT 2")?;
            assert!(matches!(p_da, Plan::IndexScan) && da == "2\t\n3\t10\n");
            // Empty indexed table stays clean in both directions.
            assert_eq!(
                &*isp_query_tsv(ro_ix, "SELECT id FROM emp ORDER BY rank ASC LIMIT 3")?.0,
                ""
            );
            assert_eq!(
                &*isp_query_tsv(ro_ix, "SELECT id FROM emp ORDER BY rank DESC LIMIT 3")?.0,
                ""
            );
            // Non-native NULLS FIRST/LAST fall back to table scan and match NOT INDEXED.
            let (nl, p_nl) = isp_query_tsv(
                ro_ix,
                "SELECT id, rank FROM t ORDER BY rank ASC NULLS LAST LIMIT 3",
            )?;
            let (ref_nl, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, rank FROM t NOT INDEXED ORDER BY rank ASC NULLS LAST LIMIT 3",
            )?;
            assert!(matches!(p_nl, Plan::TableScan) && nl == ref_nl);
            let (nf, p_nf) = isp_query_tsv(
                ro_ix,
                "SELECT rank FROM t ORDER BY rank DESC NULLS FIRST LIMIT 3",
            )?;
            let (ref_nf, _) = isp_query_tsv(
                ro_sc,
                "SELECT rank FROM t NOT INDEXED ORDER BY rank DESC NULLS FIRST LIMIT 3",
            )?;
            assert!(matches!(p_nf, Plan::TableScan) && nf == ref_nf);
            // Collation: matching NOCASE uses index; BINARY mismatch falls back to table scan.
            let (nc, p_nc) = isp_query_tsv(
                ro_ix,
                "SELECT id, tag FROM t ORDER BY tag COLLATE NOCASE ASC LIMIT 3",
            )?;
            let (ref_nc, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, tag FROM t NOT INDEXED ORDER BY tag COLLATE NOCASE ASC LIMIT 3",
            )?;
            assert!(matches!(p_nc, Plan::IndexScan) && nc == ref_nc);
            let (bin, p_bin) =
                isp_query_tsv(ro_ix, "SELECT id, tag FROM t ORDER BY tag ASC LIMIT 3")?;
            let (ref_bin, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, tag FROM t NOT INDEXED ORDER BY tag ASC LIMIT 3",
            )?;
            assert!(matches!(p_bin, Plan::TableScan) && bin == ref_bin);
            // Partial index and residual WHERE on an unindexed column are not picked as order-only scans.
            let (_, p_part) = isp_query_tsv(ro_ix, "SELECT id FROM t ORDER BY gone LIMIT 3")?;
            assert!(matches!(p_part, Plan::TableScan));
            let (wh, p_wh) = isp_query_tsv(
                ro_ix,
                "SELECT id, rank FROM t WHERE gone = 1 ORDER BY rank ASC LIMIT 3",
            )?;
            let (ref_wh, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, rank FROM t NOT INDEXED WHERE gone = 1 ORDER BY rank ASC LIMIT 3",
            )?;
            assert!(matches!(p_wh, Plan::TableScan) && wh == ref_wh);
            // LIMIT + OFFSET exceeding probe_budget falls back to table scan without wasting probes.
            assert_eq!(probe_budget(&ro_ix.session.pager), INDEX_PROBE_CAP);
            let (big, p_big) =
                isp_query_tsv(ro_ix, "SELECT id, rank FROM t ORDER BY rank DESC LIMIT 300")?;
            let (ref_big, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, rank FROM t NOT INDEXED ORDER BY rank DESC LIMIT 300",
            )?;
            assert!(matches!(p_big, Plan::TableScan) && big == ref_big);
            // Fallible projection (abs) is not trimmed so skipped rows cannot hide errors.
            let (_, p_abs) =
                isp_query_tsv(ro_ix, "SELECT abs(rank) FROM t ORDER BY rank ASC LIMIT 3")?;
            assert!(matches!(p_abs, Plan::TableScan));
            // WITHOUT ROWID: secondary index used for ORDER BY rank LIMIT, clustered PK preferred for ORDER BY id LIMIT.
            let (wa, p_wa) = isp_query_tsv(
                ro_ix,
                "SELECT id, rank, v FROM wr ORDER BY rank ASC LIMIT 3",
            )?;
            let (ref_wa, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, rank, v FROM wr NOT INDEXED ORDER BY rank ASC LIMIT 3",
            )?;
            assert!(matches!(p_wa, Plan::IndexScan) && wa == ref_wa);
            let (wd, p_wd) = isp_query_tsv(
                ro_ix,
                "SELECT id, rank FROM wr ORDER BY rank DESC LIMIT 3 OFFSET 2",
            )?;
            let (ref_wd, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, rank FROM wr NOT INDEXED ORDER BY rank DESC LIMIT 3 OFFSET 2",
            )?;
            assert!(matches!(p_wd, Plan::IndexScan) && wd == ref_wd);
            let (wp, p_wp) = isp_query_tsv(ro_ix, "SELECT id FROM wr ORDER BY id DESC LIMIT 3")?;
            assert!(matches!(p_wp, Plan::PrimaryIndex) && wp == "600\n599\n598\n");
            let (wbig, p_wbig) =
                isp_query_tsv(ro_ix, "SELECT id, rank FROM wr ORDER BY rank ASC LIMIT 300")?;
            let (ref_wbig, _) = isp_query_tsv(
                ro_sc,
                "SELECT id, rank FROM wr NOT INDEXED ORDER BY rank ASC LIMIT 300",
            )?;
            assert!(matches!(p_wbig, Plan::PrimaryIndex) && wbig == ref_wbig);
            Ok(())
        }
    }
}
