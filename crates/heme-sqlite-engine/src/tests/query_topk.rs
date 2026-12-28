use super::*;

// ---- the bounded ordered scan: unboxed keys, late materialization ----
// Every pin either matches real `sqlite3` output or the boxed `ORDER BY expr+0` path
// over the same fixture, so a wrong row, a lost tie, a split NULL placement or a
// decode that should have bailed shows up as bytes. `FIXTURE_BASIC` is a real
// 512-byte-page database, so no row is hand-mocked.
pub fn tk_fixture(b: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    v.extend_from_slice(b);
    v
}

pub fn tk_run(sql: &str) -> Result<Outcome, Error> {
    let p = Pager::open("/tk.db")?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(256);
    execute(p, &mut q, &s, &mut out)
}

pub fn tk_sql(sql: &str) -> Result<Str, Error> {
    let p = Pager::open("/tk.db")?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(256);
    let _ = execute(p, &mut q, &s, &mut out)?;
    Ok(bytes_to_str(&out).unwrap_or_else(|_| Str::lit("<bad>")))
}

#[test]
fn an_unboxed_numeric_order_by_keeps_the_boxed_row_tie_and_null() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/tk.db", &tk_fixture(&FIXTURE_BASIC))?;
        // NULL sorts first ascending and last descending before any flipping.
        assert_eq!(
            &*tk_sql("SELECT id FROM nums ORDER BY val LIMIT 3")?,
            "3\n2\n1\n"
        );
        assert_eq!(
            &*tk_sql("SELECT id FROM nums ORDER BY val NULLS LAST LIMIT 3")?,
            "2\n1\n4\n"
        );
        // equal kinds keep scan order: the losing row is neither dropped nor reordered.
        assert_eq!(
            &*tk_sql("SELECT id FROM nums ORDER BY kind DESC LIMIT 4")?,
            "2\n1\n3\n4\n"
        );
        assert_eq!(
            &*tk_sql("SELECT id, kind FROM nums ORDER BY kind, id DESC LIMIT 3 OFFSET 1")?,
            "3\t3\n1\t3\n2\t4\n"
        );
        // a REAL column read from an integer serial compares as the REAL it prints.
        assert_eq!(
            &*tk_sql("SELECT id FROM nums ORDER BY score DESC LIMIT 3")?,
            "2\n1\n4\n"
        );
        assert_eq!(
            &*tk_sql("SELECT id FROM nums ORDER BY kind LIMIT 100")?,
            "4\n1\n3\n2\n"
        );
        Ok(())
    }
}

#[test]
fn aliases_ordinals_and_late_projections_materialize_the_same_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/tk.db", &tk_fixture(&FIXTURE_BASIC))?;
        assert_eq!(
            &*tk_sql("SELECT id AS q FROM nums ORDER BY q LIMIT 2")?,
            "1\n2\n"
        );
        assert_eq!(
            &*tk_sql("SELECT id, kind FROM nums ORDER BY 2 DESC LIMIT 3")?,
            "2\t4\n1\t3\n3\t3\n"
        );
        // the projection is fetched by rowid after the heap, wide values included.
        assert_eq!(
            &*tk_sql("SELECT val, id FROM nums ORDER BY kind LIMIT 4")?,
            "9223372036854775807\t4\n10\t1\n\t3\n-4\t2\n"
        );
        Ok(())
    }
}

#[test]
fn a_text_blob_or_overflowed_key_falls_back_to_the_boxed_order() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/tk.db", &tk_fixture(&FIXTURE_BASIC))?;
        // TEXT keys order by storage class, not numerically.
        assert_eq!(&*tk_sql("SELECT a FROM t ORDER BY b LIMIT 3")?, "2\n1\n9\n");
        // `c` on row 7 sits past a 2,000-byte text: the key decode bails to the chain reader.
        assert_eq!(&*tk_sql("SELECT a FROM t ORDER BY c LIMIT 2")?, "2\n-3\n");
        assert_eq!(
            &*tk_sql("SELECT a FROM t ORDER BY c DESC LIMIT 3")?,
            "9223372036854775807\n8\n7\n"
        );
        // a BLOB key is never numeric.
        assert_eq!(&*tk_sql("SELECT a FROM t ORDER BY d LIMIT 3")?, "2\n7\n8\n");
        Ok(())
    }
}

#[test]
fn the_unboxed_scan_answers_exactly_the_full_sort_it_replaces() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/tk.db", &tk_fixture(&FIXTURE_BASIC))?;
        // `expr+0` forces the boxed `project` heap: same rows, ties, NULLs and offsets.
        let a = tk_sql("SELECT id FROM nums ORDER BY val LIMIT 3")?;
        let b = tk_sql("SELECT id FROM nums ORDER BY val+0 LIMIT 3")?;
        assert_eq!(&*a, &*b);
        let c = tk_sql("SELECT id FROM nums ORDER BY kind, id DESC LIMIT 3 OFFSET 1")?;
        let d = tk_sql("SELECT id FROM nums ORDER BY kind+0, id+0 DESC LIMIT 3 OFFSET 1")?;
        assert_eq!(&*c, &*d);
        let e = tk_sql("SELECT a FROM t ORDER BY a LIMIT 5 OFFSET 3")?;
        let f = tk_sql("SELECT a FROM t ORDER BY a+0 LIMIT 5 OFFSET 3")?;
        assert_eq!(&*e, &*f);
        let g = tk_sql("SELECT a FROM t ORDER BY c DESC LIMIT 4")?;
        let h = tk_sql("SELECT a FROM t ORDER BY c+0 DESC LIMIT 4")?;
        assert_eq!(&*g, &*h);
        Ok(())
    }
}

#[test]
fn the_fast_heap_holds_limit_plus_offset_rows_never_the_scan() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/tk.db", &tk_fixture(&FIXTURE_BASIC))?;
        let two = tk_run("SELECT id FROM nums ORDER BY kind LIMIT 2 OFFSET 1")?;
        assert_eq!(two.rows, 2);
        assert_eq!(two.peak_rows, 3);
        let all = tk_run("SELECT id FROM nums ORDER BY kind LIMIT 100")?;
        assert_eq!(all.rows, 4);
        assert_eq!(all.peak_rows, 4);
        let none = tk_run("SELECT id FROM nums ORDER BY kind LIMIT 2 OFFSET 9")?;
        assert_eq!(none.rows, 0);
        assert_eq!(none.peak_rows, 4);
        // rowid-only keys need no payload at all, even on the overflowing row.
        assert_eq!(
            &*tk_sql("SELECT a FROM t ORDER BY a LIMIT 5 OFFSET 3")?,
            "2\n7\n8\n9\n9223372036854775807\n"
        );
        Ok(())
    }
}

#[test]
fn a_typed_top_k_materializes_every_winner_in_order() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/tk.db", &tk_fixture(&FIXTURE_BASIC))?;
        let db = Database::open("/tk.db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let r = db.query("SELECT id FROM nums ORDER BY kind LIMIT 4")?;
        assert!(r.rows.len() == 4 && r.outcome.rows == 4);
        assert!(matches!(r.rows[0].vals[0], OwnedVal::Int(4)));
        assert!(matches!(r.rows[1].vals[0], OwnedVal::Int(1)));
        assert!(matches!(r.rows[2].vals[0], OwnedVal::Int(3)));
        assert!(matches!(r.rows[3].vals[0], OwnedVal::Int(2)));
        Ok(())
    }
}

#[test]
fn flat_unbounded_order_by_keeps_text_nulls_ties_offset_and_early_reset() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE u(id INTEGER PRIMARY KEY, k INT, s TEXT); CREATE TABLE u2(id INT, k INT, s TEXT); INSERT INTO u VALUES(1, 20, 'beta'),(2, NULL, 'nil-a'),(3, -5, 'neg'),(4, 20, 'alpha'),(5, NULL, NULL),(6, 0, '');",
        )?;
        assert_eq!(&*b7_route("SELECT id, k, s FROM u ORDER BY k")?, "topk");
        assert_eq!(
            &*b7_route("SELECT id, k, s FROM u ORDER BY k LIMIT -1 OFFSET 2")?,
            "topk"
        );
        let want_asc = "2\t\tnil-a\n5\t\t\n3\t-5\tneg\n6\t0\t\n1\t20\tbeta\n4\t20\talpha\n";
        let want_desc = "1\t20\tbeta\n4\t20\talpha\n6\t0\t\n3\t-5\tneg\n2\t\tnil-a\n5\t\t\n";
        let want_nl = "3\t-5\tneg\n6\t0\t\n1\t20\tbeta\n4\t20\talpha\n2\t\tnil-a\n5\t\t\n";
        let want_off = "3\t-5\tneg\n6\t0\t\n1\t20\tbeta\n4\t20\talpha\n";
        // TSV path (write_test_script) before opening the writer handle.
        assert_eq!(
            &*write_test_script("SELECT id, k, s FROM u ORDER BY k")?,
            &*want_asc
        );
        assert_eq!(
            &*write_test_script("SELECT id, k, s FROM u ORDER BY k LIMIT -1 OFFSET 2")?,
            &*want_off
        );
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(
            &*fs_prepared(db, "SELECT id, k, s FROM u ORDER BY k", &[])?,
            &*want_asc
        );
        assert_eq!(
            &*fs_prepared(db, "SELECT id, k, s FROM u ORDER BY k DESC", &[])?,
            &*want_desc
        );
        assert_eq!(
            &*fs_prepared(db, "SELECT id, k, s FROM u ORDER BY k NULLS LAST", &[])?,
            &*want_nl
        );
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id, k, s FROM u ORDER BY k LIMIT -1 OFFSET 2",
                &[]
            )?,
            &*want_off
        );
        assert_eq!(
            &*fs_prepared(
                db,
                "SELECT id, k, s FROM u ORDER BY k LIMIT -1 OFFSET 99",
                &[]
            )?,
            ""
        );
        // Non-pull typed query (Database.query).
        let rs = db.query("SELECT id, s FROM u ORDER BY k LIMIT -1 OFFSET 4")?;
        assert!(rs.rows.len() == 2 && rs.outcome.peak_rows == 6);
        assert!(
            matches!(rs.rows[0].vals[0], OwnedVal::Int(1))
                && matches!(&rs.rows[0].vals[1], OwnedVal::Text(a) if a == b"beta")
        );
        assert!(
            matches!(rs.rows[1].vals[0], OwnedVal::Int(4))
                && matches!(&rs.rows[1].vals[1], OwnedVal::Text(b) if b == b"alpha")
        );
        // Early reset mid-scan drops remaining flat values cleanly and re-runs intact.
        let mut st = db.prepare("SELECT id, s FROM u ORDER BY k")?;
        let run = 'try_1: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match integer_cell(match st.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                2
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let mut seen = 0u64;
            while (match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == StepResult::Row
            {
                seen += 1;
            }
            assert_eq!(seen, 6);
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        // Prepared INSERT ... SELECT exercises pull=true flat consumer.
        let mut ins =
            db.prepare("INSERT INTO u2 SELECT id, k, s FROM u ORDER BY k LIMIT -1 OFFSET 4")?;
        let ins_run = 'try_2: {
            assert!(
                (match ins.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(ins, db)?;
        if let Err(e) = ins_run {
            return Err(e.into());
        }
        assert_eq!(
            &*fs_prepared(db, "SELECT id, k, s FROM u2 ORDER BY rowid", &[])?,
            "1\t20\tbeta\n4\t20\talpha\n"
        );
        Ok(())
    }
}

pub fn tk_typed_eq(a: &RowSet, b: &RowSet) -> bool {
    if a.rows.len() != b.rows.len() {
        return false;
    }
    for i in 0..a.rows.len() as u64 {
        let ra = &a.rows[i as usize].vals;
        let rb = &b.rows[i as usize].vals;
        if ra.len() != rb.len() {
            return false;
        }
        for j in 0..ra.len() as u64 {
            let same = match &ra[j as usize] {
                OwnedVal::Null => matches!(rb[j as usize], OwnedVal::Null),
                OwnedVal::Int(x) => matches!(&rb[j as usize], OwnedVal::Int(y) if *x == *y),
                OwnedVal::Real(x) => {
                    matches!(&rb[j as usize], OwnedVal::Real(y) if (*x).to_bits() == (*y).to_bits())
                }
                OwnedVal::Text(x) => matches!(&rb[j as usize], OwnedVal::Text(y) if x == y),
                OwnedVal::Blob(x) => matches!(&rb[j as usize], OwnedVal::Blob(y) if x == y),
            };
            if !same {
                return false;
            }
        }
    }
    true
}

pub fn tk_assert_parity(db: &mut Database, sql: &str) -> Result<(), Error> {
    assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = 1")?, 1);
    let fast = db.query(sql)?;
    assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = 0")?, 0);
    let slow = db.query(sql)?;
    assert_eq!(fast_paths_val(db, "PRAGMA bsqlite_fast_paths = 1")?, 1);
    assert!(tk_typed_eq(&fast, &slow));
    Ok(())
}

#[test]
fn text_and_blob_order_by_routes_to_topk_and_matches_generic_on_collations_and_nuls() -> TestResult
{
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(
                statement_run(
                    db,
                    "CREATE TABLE tx(id INTEGER PRIMARY KEY, s TEXT, b BLOB, v INTEGER)"
                )? == StepResult::Done
            );
            assert!(statement_run(db, "BEGIN")? == StepResult::Done);
            let ins = "INSERT INTO tx VALUES(?1, ?2, ?3, ?4)";
            let samples: Vec<(i64, &[u8], &[u8], i64)> = vec![
                (1, b"", b"", 10),
                (2, b"\x00", b"\x00", 20),
                (3, b"a", b"a", 30),
                (4, b"a\x00", b"a\x00", 40),
                (5, b"a\x00z", b"a\x00z", 50),
                (6, b"A\x00a", b"A\x00a", 60),
                (7, b"a\x00ab", b"a\x00ab", 70),
                (8, b"abc   ", b"abc   ", 80),
                (9, b"abc", b"abc", 90),
                (10, b"abc\t", b"abc\t", 100),
                (11, b"abc\n", b"abc\n", 110),
                (12, b"abc \x00 ", b"abc \x00 ", 120),
                (13, b"abc \x00", b"abc \x00", 130),
                (14, b"ABC", b"ABC", 140),
                (15, b"abcdefgh", b"abcdefgh", 150),
                (16, b"abcdefgh\x00", b"abcdefgh\x00", 160),
                (17, b"abcdefgh\x00x", b"abcdefgh\x00x", 170),
                (18, b"ABCDEFGH\x00a", b"ABCDEFGH\x00a", 180),
                (19, b"abcdefgh   ", b"abcdefgh   ", 190),
                (20, b"abcdefgh1234", b"abcdefgh1234", 200),
                (21, b"ABCDEFGH1234", b"ABCDEFGH1234", 210),
                (22, b"abcdefgh1234\x00z", b"abcdefgh1234\x00z", 220),
                (23, b"ABCDEFGH1234\x00a", b"ABCDEFGH1234\x00a", 230),
                (24, b"\xc3\x89", b"\xc3\x89", 240),
                (25, b"\xc3\xa9", b"\xc3\xa9", 250),
                (26, b"\xff\x00\x01", b"\xff\x00\x01", 260),
            ];
            for &(id, sb, bb, v) in samples.iter() {
                run_done_params(
                    db,
                    ins,
                    &[
                        OwnedVal::Int(id),
                        OwnedVal::Text(own_bytes(sb)),
                        OwnedVal::Blob(own_bytes(bb)),
                        OwnedVal::Int(v),
                    ],
                )?;
            }
            run_done_params(
                db,
                ins,
                &[
                    OwnedVal::Int(27),
                    OwnedVal::Null,
                    OwnedVal::Null,
                    OwnedVal::Int(270),
                ],
            )?;
            run_done_params(
                db,
                ins,
                &[
                    OwnedVal::Int(28),
                    OwnedVal::Null,
                    OwnedVal::Null,
                    OwnedVal::Int(280),
                ],
            )?;
            assert!(statement_run(db, "COMMIT")? == StepResult::Done);
            let queries = [
                "SELECT id, s FROM tx ORDER BY s",
                "SELECT id, s FROM tx ORDER BY s DESC",
                "SELECT id, s FROM tx ORDER BY s NULLS LAST",
                "SELECT id, s FROM tx ORDER BY s DESC NULLS FIRST",
                "SELECT id, s FROM tx ORDER BY s COLLATE NOCASE",
                "SELECT id, s FROM tx ORDER BY s COLLATE NOCASE DESC",
                "SELECT id, s FROM tx ORDER BY s COLLATE NOCASE DESC NULLS FIRST",
                "SELECT id, s FROM tx ORDER BY s COLLATE RTRIM",
                "SELECT id, s FROM tx ORDER BY s COLLATE RTRIM DESC",
                "SELECT id, s FROM tx ORDER BY s COLLATE RTRIM NULLS LAST",
                "SELECT s FROM tx ORDER BY s",
                "SELECT s, s FROM tx ORDER BY s DESC",
                "SELECT id, b FROM tx ORDER BY b",
                "SELECT id, b FROM tx ORDER BY b DESC NULLS FIRST",
                "SELECT id, b FROM tx ORDER BY b COLLATE NOCASE",
                "SELECT id, b FROM tx ORDER BY b COLLATE RTRIM",
                "SELECT id, s, v FROM tx ORDER BY s COLLATE NOCASE, v DESC",
                "SELECT id, s, v FROM tx ORDER BY s COLLATE RTRIM DESC, v ASC",
                "SELECT id, s FROM tx ORDER BY s LIMIT 7 OFFSET 3",
                "SELECT id, s FROM tx ORDER BY s DESC NULLS FIRST LIMIT 5 OFFSET 1",
                "SELECT id, s FROM tx ORDER BY s COLLATE NOCASE LIMIT 10 OFFSET 2",
                "SELECT id, s FROM tx ORDER BY s COLLATE RTRIM LIMIT 10 OFFSET 2",
                "SELECT id FROM tx ORDER BY s LIMIT 6",
                "SELECT id, b FROM tx ORDER BY b LIMIT 8 OFFSET 4",
                "SELECT id, b FROM tx ORDER BY b COLLATE NOCASE DESC LIMIT 8",
                "SELECT id, s FROM tx ORDER BY s LIMIT 0",
                "SELECT id, s FROM tx ORDER BY s LIMIT 5 OFFSET 99",
                "SELECT DISTINCT s FROM tx ORDER BY s",
                "SELECT DISTINCT s FROM tx ORDER BY s DESC LIMIT 5 OFFSET 2",
                "SELECT s, count(*) FROM tx GROUP BY s",
            ];
            for &sql in queries.iter() {
                tk_assert_parity(db, sql)?;
            }
        }
        assert_eq!(&*b7_route("SELECT id, s FROM tx ORDER BY s")?, "topk");
        assert_eq!(&*b7_route("SELECT s FROM tx ORDER BY s")?, "topk");
        assert_eq!(&*b7_route("SELECT id, b FROM tx ORDER BY b")?, "topk");
        assert_eq!(&*b7_route("SELECT id, s, v FROM tx ORDER BY s, v")?, "topk");
        assert_eq!(&*b7_route("SELECT id FROM tx ORDER BY s LIMIT 6")?, "topk");
        assert_eq!(
            &*b7_route("SELECT id, s FROM tx ORDER BY s COLLATE NOCASE LIMIT 5")?,
            "topk"
        );
        assert_eq!(
            &*b7_route("SELECT id, s FROM tx ORDER BY s COLLATE RTRIM")?,
            "topk"
        );
        Ok(())
    }
}

#[test]
fn mixed_storage_classes_and_exact_2_53_2_63_int_real_ordering_preserve_tags() -> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(
                statement_run(db, "CREATE TABLE mix(id INTEGER PRIMARY KEY, x)")?
                    == StepResult::Done
            );
            assert!(statement_run(db, "BEGIN")? == StepResult::Done);
            let ins = "INSERT INTO mix VALUES(?1, ?2)";
            let vals: Vec<(i64, OwnedVal)> = vec![
                (1, OwnedVal::Null),
                (2, OwnedVal::Real(f64::from_bits(0xfff0_0000_0000_0000))),
                (3, OwnedVal::Int(i64::MIN)),
                (4, OwnedVal::Real(-9223372036854775808.0)),
                (5, OwnedVal::Int(-9007199254740993)),
                (6, OwnedVal::Int(-9007199254740992)),
                (7, OwnedVal::Real(-9007199254740992.0)),
                (8, OwnedVal::Real(-0.0)),
                (9, OwnedVal::Int(0)),
                (10, OwnedVal::Real(0.0)),
                (11, OwnedVal::Int(9007199254740992)),
                (12, OwnedVal::Real(9007199254740992.0)),
                (13, OwnedVal::Int(9007199254740993)),
                (14, OwnedVal::Int(i64::MAX - 1)),
                (15, OwnedVal::Int(i64::MAX)),
                (16, OwnedVal::Real(9223372036854775808.0)),
                (17, OwnedVal::Real(f64::from_bits(0x7ff0_0000_0000_0000))),
                (18, OwnedVal::Text(own_bytes(b""))),
                (19, OwnedVal::Text(own_bytes(b"0"))),
                (20, OwnedVal::Text(own_bytes(b"Alpha"))),
                (21, OwnedVal::Text(own_bytes(b"alpha"))),
                (22, OwnedVal::Blob(own_bytes(b""))),
                (23, OwnedVal::Blob(own_bytes(b"0"))),
                (24, OwnedVal::Blob(own_bytes(b"\xff"))),
                (25, OwnedVal::Null),
            ];
            for (id, v) in vals.iter() {
                run_done_params(db, ins, &[OwnedVal::Int(*id), v.clone()])?;
            }
            // Insert a second scrambled table so rows are not already sorted.
            assert!(
                statement_run(db, "CREATE TABLE mix2(id INTEGER PRIMARY KEY, x)")?
                    == StepResult::Done
            );
            assert!(
                statement_run(
                    db,
                    "INSERT INTO mix2 SELECT id, x FROM mix ORDER BY (id * 17) % 25, id"
                )? == StepResult::Done
            );
            assert!(statement_run(db, "COMMIT")? == StepResult::Done);
            for &tbl in ["mix", "mix2"].iter() {
                for &clause in [
                    "ORDER BY x",
                    "ORDER BY x DESC",
                    "ORDER BY x NULLS LAST",
                    "ORDER BY x DESC NULLS FIRST",
                    "ORDER BY x COLLATE NOCASE",
                    "ORDER BY x COLLATE RTRIM DESC",
                    "ORDER BY x LIMIT 10",
                    "ORDER BY x LIMIT 10 OFFSET 5",
                    "ORDER BY x DESC LIMIT 12 OFFSET 3",
                    "ORDER BY x DESC NULLS FIRST LIMIT 8",
                ]
                .iter()
                {
                    tk_assert_parity(db, &Str::from(format!("SELECT id, x FROM {tbl} {clause}")))?;
                }
            }
            // Verify exact int vs real ordering around 2^63 and -0.0 preservation.
            let rs = db.query("SELECT id, x FROM mix ORDER BY x")?;
            assert_eq!(rs.rows.len() as u64, 25);
            assert!(
                matches!(rs.rows[0].vals[1], OwnedVal::Null)
                    && matches!(rs.rows[1].vals[1], OwnedVal::Null)
            );
            assert!(
                matches!(rs.rows[8].vals[0], OwnedVal::Int(8))
                    && matches!(&rs.rows[8].vals[1], OwnedVal::Real(nz) if (*nz).to_bits() == 0x8000_0000_0000_0000)
            );
            assert!(
                matches!(rs.rows[14].vals[0], OwnedVal::Int(14))
                    && matches!(rs.rows[14].vals[1], OwnedVal::Int(_))
            );
            assert!(
                matches!(rs.rows[15].vals[0], OwnedVal::Int(15))
                    && matches!(rs.rows[15].vals[1], OwnedVal::Int(_))
            );
            assert!(
                matches!(rs.rows[16].vals[0], OwnedVal::Int(16))
                    && matches!(rs.rows[16].vals[1], OwnedVal::Real(_))
            );
        }
        assert_eq!(&*b7_route("SELECT id, x FROM mix2 ORDER BY x")?, "topk");
        assert_eq!(
            &*b7_route("SELECT id, x FROM mix2 ORDER BY x LIMIT 5")?,
            "topk"
        );
        Ok(())
    }
}

#[test]
fn long_shared_prefix_strings_exercise_msd_radix_refinement_and_sibling_run_bounds() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(
            statement_run(
                db,
                "CREATE TABLE pfx(id INTEGER PRIMARY KEY, s TEXT, b BLOB, v INTEGER)"
            )? == StepResult::Done
        );
        assert!(statement_run(db, "BEGIN")? == StepResult::Done);
        let ins = "INSERT INTO pfx VALUES(?1, ?2, ?3, ?4)";
        let mut head = Bytes::new();
        for _ in 0..72u64 {
            head.push(b'p');
        }
        for i in 0..320u64 {
            let k = (i * 97 + 13) % 320;
            let mut s = Bytes::new();
            s.extend_from_slice(&head);
            s.push((b'a' + ((k / 64) % 5) as u8));
            s.push((b'0' + ((k / 8) % 8) as u8));
            s.push((b'A' + (k % 8) as u8));
            if k % 4 == 0 {
                s.extend_from_slice(b"   ");
            }
            if k % 11 == 0 {
                s.push(0);
                s.push((b'z' - (k % 7) as u8));
            }
            let mut b = Bytes::new();
            // Sibling zero-filled prefix runs verify `next_packed_run` stays within `[lo, hi)`.
            let tag = (i % 3) as u8;
            for _ in 0..5u64 {
                b.push(tag);
            }
            for _ in 0..15u64 {
                b.push(0);
            }
            b.push((k & 0xff) as u8);
            run_done_params(
                db,
                ins,
                &[
                    OwnedVal::Int(i as i64 + 1),
                    OwnedVal::Text(own_bytes(&s)),
                    OwnedVal::Blob(own_bytes(&b)),
                    OwnedVal::Int(((i * 31) % 17) as i64),
                ],
            )?;
        }
        assert!(statement_run(db, "COMMIT")? == StepResult::Done);
        for &sql in [
            "SELECT id, s FROM pfx ORDER BY s",
            "SELECT id, s FROM pfx ORDER BY s DESC",
            "SELECT id, s FROM pfx ORDER BY s COLLATE NOCASE",
            "SELECT id, s FROM pfx ORDER BY s COLLATE NOCASE DESC",
            "SELECT id, s FROM pfx ORDER BY s COLLATE RTRIM",
            "SELECT id, s, v FROM pfx ORDER BY s COLLATE NOCASE, v DESC",
            "SELECT id, b FROM pfx ORDER BY b",
            "SELECT id, b FROM pfx ORDER BY b DESC",
            "SELECT id, s FROM pfx ORDER BY s LIMIT 15 OFFSET 5",
            "SELECT id, b FROM pfx ORDER BY b LIMIT 15 OFFSET 5",
            "SELECT id FROM pfx ORDER BY s",
        ]
        .iter()
        {
            tk_assert_parity(db, sql)?;
        }
        Ok(())
    }
}

#[test]
fn bounded_top_k_compacts_its_text_arena_under_reverse_sorted_evictions() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(
            statement_run(db, "CREATE TABLE rev(id INTEGER PRIMARY KEY, s TEXT)")?
                == StepResult::Done
        );
        assert!(statement_run(db, "BEGIN")? == StepResult::Done);
        let ins = "INSERT INTO rev VALUES(?1, ?2)";
        let mut pad = Bytes::new();
        for _ in 0..180u64 {
            pad.push(b'x');
        }
        for i in 0..400u64 {
            let v = 400 - i;
            let d0 = (b'0' + (v / 100) as u8);
            let d1 = (b'0' + ((v / 10) % 10) as u8);
            let d2 = (b'0' + (v % 10) as u8);
            let mut s = Bytes::new();
            // Common >8-byte prefix forces comparisons to dereference the compacted arena.
            s.extend_from_slice(b"pfx_same_");
            s.push(d0);
            s.push(d1);
            s.push(d2);
            s.push(b'_');
            s.extend_from_slice(&pad);
            run_done_params(
                db,
                ins,
                &[OwnedVal::Int(i as i64 + 1), OwnedVal::Text(own_bytes(&s))],
            )?;
        }
        assert!(statement_run(db, "COMMIT")? == StepResult::Done);
        let rs = db.query("SELECT id, s FROM rev ORDER BY s LIMIT 5 OFFSET 2")?;
        assert!(rs.rows.len() == 5 && rs.outcome.peak_rows == 7);
        assert!(matches!(rs.rows[0].vals[0], OwnedVal::Int(398)));
        assert!(matches!(rs.rows[4].vals[0], OwnedVal::Int(394)));
        tk_assert_parity(db, "SELECT id, s FROM rev ORDER BY s LIMIT 5 OFFSET 2")?;
        tk_assert_parity(db, "SELECT id FROM rev ORDER BY s LIMIT 5 OFFSET 2")?;
        Ok(())
    }
}

#[test]
fn empty_single_row_all_null_and_resourcelimit_budget_checks_hold_without_mutating_state()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(
            statement_run(db, "CREATE TABLE emp(id INTEGER PRIMARY KEY, s TEXT)")?
                == StepResult::Done
        );
        assert!(
            statement_run(db, "CREATE TABLE one(id INTEGER PRIMARY KEY, s TEXT)")?
                == StepResult::Done
        );
        assert!(statement_run(db, "INSERT INTO one VALUES(1, 'solo')")? == StepResult::Done);
        assert!(
            statement_run(db, "CREATE TABLE nulls(id INTEGER PRIMARY KEY, s TEXT)")?
                == StepResult::Done
        );
        assert!(
            statement_run(db, "INSERT INTO nulls VALUES(1, NULL),(2, NULL),(3, NULL)")?
                == StepResult::Done
        );
        for &sql in [
            "SELECT id, s FROM emp ORDER BY s",
            "SELECT id, s FROM emp ORDER BY s LIMIT 5",
            "SELECT id, s FROM emp ORDER BY s LIMIT 0",
            "SELECT id, s FROM one ORDER BY s",
            "SELECT id, s FROM one ORDER BY s LIMIT 5 OFFSET 2",
            "SELECT id, s FROM nulls ORDER BY s",
            "SELECT id, s FROM nulls ORDER BY s DESC NULLS FIRST",
            "SELECT id, s FROM nulls ORDER BY s LIMIT 2 OFFSET 1",
        ]
        .iter()
        {
            tk_assert_parity(db, sql)?;
        }
        // fast_heap_intern_candidate fails closed on MAX_RETAINED without mutating counters.
        let mut h = fast_heap_new(2, 1);
        h.retained = MAX_RETAINED - 10;
        h.live_bytes = 42;
        h.orig_key_bytes = 77;
        let payload = *b"0123456789abcdef";
        h.keys[h.cap as usize] = FastKey {
            tag: KEY_TEXT,
            in_payload: true,
            off: 0,
            len: 16,
            raw_len: 16,
            word: bytes_prefix_be(&payload, 16),
        };
        assert!(matches!(
            fast_heap_intern_candidate(&mut h, &payload, false),
            Err(Error::ResourceLimit)
        ));
        assert!(
            h.retained == MAX_RETAINED - 10
                && h.live_bytes == 42
                && h.orig_key_bytes == 77
                && h.arena.is_empty()
        );
        // Inline and trimmed keys still charge orig_key_bytes and fail closed at the limit.
        let mut h2 = fast_heap_new(1, 1);
        let inline_key = *b"abcdefgh";
        h2.keys[h2.cap as usize] = FastKey {
            tag: KEY_TEXT,
            in_payload: true,
            off: 0,
            len: 8,
            raw_len: 8,
            word: bytes_prefix_be(&inline_key, 8),
        };
        fast_heap_intern_candidate(&mut h2, &inline_key, false)?;
        {
            let from = h2.cap;
            fast_heap_copy_row(&mut h2, from, 0)
        };
        h2.len = 1;
        assert!(
            h2.orig_key_bytes == 8
                && h2.live_bytes == 0
                && h2.retained == 120
                && h2.arena.is_empty()
        );
        h2.keys[h2.cap as usize] = FastKey {
            tag: KEY_TEXT,
            in_payload: true,
            off: 0,
            len: 0,
            raw_len: 20,
            word: 0,
        };
        fast_heap_intern_candidate(&mut h2, b"", true)?;
        {
            let from = h2.cap;
            fast_heap_copy_row(&mut h2, from, 0)
        };
        assert!(
            h2.orig_key_bytes == 20
                && h2.live_bytes == 0
                && h2.retained == 132
                && h2.arena.is_empty()
        );
        h2.retained = MAX_RETAINED;
        h2.keys[h2.cap as usize] = FastKey {
            tag: KEY_TEXT,
            in_payload: true,
            off: 0,
            len: 1,
            raw_len: 21,
            word: bytes_prefix_be(b"a", 1),
        };
        assert!(matches!(
            fast_heap_intern_candidate(&mut h2, b"a", true),
            Err(Error::ResourceLimit)
        ));
        assert!(
            h2.retained == MAX_RETAINED
                && h2.orig_key_bytes == 20
                && h2.live_bytes == 0
                && h2.arena.is_empty()
        );
        // admit replacement checks MAX_RETAINED before overwriting retained or root row.
        let q = b7_order_query(false, NullPlacement::Native, Collation::Binary, 1);
        let mut r = Results {
            rows: vec![b7_row(1, OwnedVal::Int(100), 1)],
            distinct: SecureMap::with_key(default_hash_key()),
            cap: 1,
            retained: MAX_RETAINED,
            peak: 1,
            win: WinBuf {
                hash_key: default_hash_key(),
                rows: Vec::new(),
                bytes: Bytes::new(),
                types: Vec::new(),
                offs: Vec::new(),
                vals: Vec::new(),
                aggs: Vec::new(),
                retained: 0,
                peak: 0,
            },
            row_errs: Vec::new(),
            poison_errs: Vec::new(),
            skipped: 0,
            key_buf: Bytes::new(),
            alias_ready: 0,
            alias_all: false,
            order_aliases: Vec::new(),
            order_colls: Vec::new(),
            col_mult: Vec::new(),
        };
        let big = OutRow {
            vals: vec![OwnedVal::Int(2)],
            keys: vec![OwnedVal::Int(1)],
            ord: 2,
            bytes: 200,
            col0_json: false,
        };
        assert!(matches!(admit(&q, &mut r, big), Err(Error::ResourceLimit)));
        assert!(r.retained == MAX_RETAINED && matches!(r.rows[0].vals[0], OwnedVal::Int(1)));
        Ok(())
    }
}

#[test]
fn ordered_scan_enforces_shared_max_retained_across_heap_keys_materialization_and_unbounded_sort()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(statement_run(db, "PRAGMA page_size=65536")? == StepResult::Done);
            assert!(
                statement_run(db, "CREATE TABLE big(id INTEGER PRIMARY KEY, x BLOB)")?
                    == StepResult::Done
            );
            assert!(statement_run(db, "BEGIN")? == StepResult::Done);
            let mut st = db.prepare("INSERT INTO big VALUES(?1, ?2)")?;
            let ins = 'try_3: {
                for i in 0..1636u64 {
                    let mut b = vec![0x41; 40_960];
                    let v: u64 = 1636 - i;
                    b[0] = (v >> 8) as u8;
                    b[1] = (v & 0xff) as u8;
                    match st.bind(1, &OwnedVal::Int(i as i64 + 1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    match st.bind(2, &OwnedVal::Blob(b)) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        }) == StepResult::Done
                    );
                    match st.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = ins {
                return Err(e.into());
            }
            assert!(statement_run(db, "COMMIT")? == StepResult::Done);
            // 1635 rows * (80 + 32 + 40960 + 32 + 40960) = 134,174,640 <= MAX_RETAINED.
            let ok_rs = db.query("SELECT x FROM big ORDER BY x LIMIT 1635")?;
            assert!(ok_rs.rows.len() == 1635 && ok_rs.outcome.peak_rows == 1635);
            // 1636 rows = 134,256,704 > MAX_RETAINED for both bounded top-K and unbounded sort.
            assert!(matches!(
                db.query("SELECT x FROM big ORDER BY x LIMIT 1636"),
                Err(Error::ResourceLimit)
            ));
            assert!(matches!(
                db.query("SELECT x FROM big ORDER BY x LIMIT 2048"),
                Err(Error::ResourceLimit)
            ));
            assert!(matches!(
                db.query("SELECT x FROM big ORDER BY x"),
                Err(Error::ResourceLimit)
            ));
            // Projecting only id stays well within MAX_RETAINED.
            let ids = db.query("SELECT id FROM big ORDER BY x LIMIT 1636")?;
            assert!(ids.rows.len() == 1636 && ids.outcome.peak_rows == 1636);
        }
        // Close the exclusive writer before opening a separate read-only pager.
        assert_eq!(
            &*b7_route("SELECT id FROM big ORDER BY x LIMIT 1636")?,
            "topk"
        );
        assert_eq!(
            &*b7_route("SELECT x FROM big ORDER BY x LIMIT 1635")?,
            "topk"
        );
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        let mut q = parse_select("SELECT x FROM big ORDER BY x LIMIT 1636")?;
        let mut out = Bytes::new();
        assert!(matches!(
            execute(p, &mut q, &s, &mut out),
            Err(Error::ResourceLimit)
        ));
        Ok(())
    }
}

#[test]
fn bounded_top_k_charges_rtrim_stripped_text_keys_at_original_length() -> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(statement_run(db, "PRAGMA page_size=65536")? == StepResult::Done);
            assert!(
                statement_run(db, "CREATE TABLE sp(id INTEGER PRIMARY KEY, x TEXT)")?
                    == StepResult::Done
            );
            assert!(statement_run(db, "BEGIN")? == StepResult::Done);
            let mut st = db.prepare("INSERT INTO sp VALUES(?1, ?2)")?;
            let ins = 'try_4: {
                for i in 0..1636u64 {
                    let s = vec![0x20; 40_960];
                    match st.bind(1, &OwnedVal::Int(i as i64 + 1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    match st.bind(2, &OwnedVal::Text(s)) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        }) == StepResult::Done
                    );
                    match st.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = ins {
                return Err(e.into());
            }
            assert!(statement_run(db, "COMMIT")? == StepResult::Done);
            // 1635 rows * (80 + 32 + 40960 + 32 + 40960) = 134,174,640 <= MAX_RETAINED.
            {
                let ok_rs = db.query("SELECT x FROM sp ORDER BY x COLLATE RTRIM LIMIT 1635")?;
                assert!(ok_rs.rows.len() == 1635 && ok_rs.outcome.peak_rows == 1635);
            }
            // 1636 rows = 134,256,704 > MAX_RETAINED even when RTRIM trims every byte.
            assert!(matches!(
                db.query("SELECT x FROM sp ORDER BY x COLLATE RTRIM LIMIT 1636"),
                Err(Error::ResourceLimit)
            ));
            assert!(matches!(
                db.query("SELECT x FROM sp ORDER BY x COLLATE RTRIM"),
                Err(Error::ResourceLimit)
            ));
            let ids = db.query("SELECT id FROM sp ORDER BY x COLLATE RTRIM LIMIT 1636")?;
            assert!(ids.rows.len() == 1636 && ids.outcome.peak_rows == 1636);
        }
        assert_eq!(
            &*b7_route("SELECT x FROM sp ORDER BY x COLLATE RTRIM LIMIT 1635")?,
            "topk"
        );
        Ok(())
    }
}

#[test]
fn bounded_top_k_accepts_exact_max_retained_and_rejects_one_byte_key_excess() -> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            assert!(statement_run(db, "PRAGMA page_size=65536")? == StepResult::Done);
            assert!(
                statement_run(
                    db,
                    "CREATE TABLE exact(id INTEGER PRIMARY KEY, k TEXT, x BLOB)"
                )? == StepResult::Done
            );
            let mut st = db.prepare("INSERT INTO exact VALUES(?1, NULL, ?2)")?;
            let ins = 'try_5: {
                for batch in 0..8u64 {
                    assert!(
                        (match statement_run(db, "BEGIN") {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        }) == StepResult::Done
                    );
                    for off in 0..512u64 {
                        let id = (batch * 512 + off) as i64 + 1;
                        let b = vec![0x42; 32_624];
                        match st.bind(1, &OwnedVal::Int(id)) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        match st.bind(2, &OwnedVal::Blob(b)) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        assert!(
                            (match st.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            }) == StepResult::Done
                        );
                        match st.reset(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                    }
                    assert!(
                        (match statement_run(db, "COMMIT") {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        }) == StepResult::Done
                    );
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = ins {
                return Err(e.into());
            }
            // 4096 rows * (80 + 32 + 0 + 32 + 32624) = 134,217,728 == MAX_RETAINED.
            {
                let exact_rs = db.query("SELECT x FROM exact ORDER BY k LIMIT 4096")?;
                assert!(exact_rs.rows.len() == 4096 && exact_rs.outcome.peak_rows == 4096);
            }
            // One-byte inline key pushes retained charge to MAX_RETAINED + 1.
            assert!(
                statement_run(db, "UPDATE exact SET k = 'a' WHERE id = 1")? == StepResult::Done
            );
            assert!(matches!(
                db.query("SELECT x FROM exact ORDER BY k LIMIT 4096"),
                Err(Error::ResourceLimit)
            ));
            // One-byte trailing space still pushes COLLATE RTRIM to MAX_RETAINED + 1.
            assert!(
                statement_run(db, "UPDATE exact SET k = ' ' WHERE id = 1")? == StepResult::Done
            );
            assert!(matches!(
                db.query("SELECT x FROM exact ORDER BY k COLLATE RTRIM LIMIT 4096"),
                Err(Error::ResourceLimit)
            ));
            // Eight-byte inline key is charged in full.
            assert!(
                statement_run(db, "UPDATE exact SET k = 'abcdefgh' WHERE id = 1")?
                    == StepResult::Done
            );
            assert!(matches!(
                db.query("SELECT x FROM exact ORDER BY k LIMIT 4096"),
                Err(Error::ResourceLimit)
            ));
            assert!(
                statement_run(db, "UPDATE exact SET k = NULL WHERE id = 1")? == StepResult::Done
            );
        }
        assert_eq!(
            &*b7_route("SELECT x FROM exact ORDER BY k LIMIT 4096")?,
            "topk"
        );
        Ok(())
    }
}

#[test]
fn sort_results_matches_order_cmp_on_text_blob_real_mixed_and_duplicate_ordinals() -> TestResult {
    let rows: Vec<OutRow> = vec![
        b7_row(1, OwnedVal::Text(own_bytes(b"beta")), 10),
        b7_row(2, OwnedVal::Text(own_bytes(b"Alpha")), 10),
        b7_row(3, OwnedVal::Text(own_bytes(b"alpha   ")), 5),
        b7_row(4, OwnedVal::Text(own_bytes(b"a\x00z")), 10),
        b7_row(5, OwnedVal::Text(own_bytes(b"A\x00a")), 10),
        b7_row(6, OwnedVal::Blob(own_bytes(b"alpha")), 1),
        b7_row(7, OwnedVal::Null, 2),
        b7_row(8, OwnedVal::Int(i64::MAX), 3),
        b7_row(9, OwnedVal::Real(9223372036854775808.0), 4),
        b7_row(10, OwnedVal::Real(-0.0), 6),
        b7_row(11, OwnedVal::Int(0), 6),
    ];
    let mut checked = 0u64;
    for &desc in [false, true].iter() {
        for &nulls in [
            NullPlacement::Native,
            NullPlacement::First,
            NullPlacement::Last,
        ]
        .iter()
        {
            for &coll in [Collation::Binary, Collation::NoCase, Collation::RTrim].iter() {
                b7_check_sort(&b7_order_query(desc, nulls, coll, 1), &rows);
                checked += 1;
            }
        }
    }
    assert!(checked == 18 && rows.len() == 11);
    Ok(())
}

#[test]
fn compare_text_slice_nocase_parity_with_compare_nocase_from8_across_lengths_and_nuls() -> TestResult
{
    let samples: Vec<Vec<u8>> = vec![
        own_bytes(b""),
        own_bytes(b"a"),
        own_bytes(b"A"),
        own_bytes(b"\x00"),
        own_bytes(b"\x00a"),
        own_bytes(b"\x00Z"),
        own_bytes(b"abcdefgh"),
        own_bytes(b"ABCDEFGH"),
        own_bytes(b"abcdefghI"),
        own_bytes(b"ABCDEFGHi"),
        own_bytes(b"abcdefgh\x00z"),
        own_bytes(b"ABCDEFGH\x00A"),
        own_bytes(b"abcdefgh\x00"),
        own_bytes(b"abcdefgh12345678XYZ"),
        own_bytes(b"ABCDEFGH12345678xyz"),
        own_bytes(b"abcdefgh12345678XYz!"),
        own_bytes(b"prefix_0123456789_alpha_ALPHA"),
        own_bytes(b"PREFIX_0123456789_ALPHA_beta"),
    ];
    for i in 0..samples.len() as u64 {
        for j in 0..samples.len() as u64 {
            let a = &samples[i as usize];
            let b = &samples[j as usize];
            let got = compare_text_slice(a, b, Collation::NoCase);
            let want = compare_text(a, b, Collation::NoCase);
            assert!(got == want);
            if a.len() >= 8
                && b.len() >= 8
                && matches!(
                    compare_text(&a[..8], &b[..8], Collation::NoCase),
                    Ordering::Equal
                )
                && !has_zero_byte(load_u64_be(a, 0))
                && !has_zero_byte(load_u64_be(b, 0))
            {
                assert!(compare_nocase_from8(a, b) == want);
            }
        }
    }
    Ok(())
}

#[test]
fn unified_radix_sort_matches_order_cmp_on_large_msd_runs_all_equal_ties_aliases_and_nocase()
-> TestResult {
    // 96 rows (> MSD_RADIX_MIN=64) exercising MSD radix split, all-equal term-0 run,
    // duplicate/non-monotonic ordinals, embedded NUL, and multi-column tie-breaks.
    let mut rows: Vec<OutRow> = Vec::new();
    for i in 0..96u64 {
        let ord: u64 = ((i * 17) % 19);
        let mut s = Bytes::new();
        let grp = i % 6;
        if grp == 0 {
            s.extend_from_slice(b"shared_prefix_00000_");
            s.push(if (i & 1) == 0 { b'A' } else { b'a' });
            s.push(b'a' + ((i / 6) % 4) as u8);
        } else if grp == 1 {
            s.extend_from_slice(b"SHARED_PREFIX_00000_aa");
        } else if grp == 2 {
            s.extend_from_slice(b"shared_prefix_00000_a\x00");
            s.push(b'A' + (i % 10) as u8);
        } else if grp == 3 {
            s.extend_from_slice(b"");
        } else if grp == 4 {
            s.extend_from_slice(b"shared_prefix_00000_z   ");
        } else {
            s.extend_from_slice(b"shared_prefix_00000_z");
        }
        rows.push(b7_row2(
            i as i64 + 1,
            OwnedVal::Text(s),
            OwnedVal::Int((i % 7) as i64 - 3),
            ord,
        ));
    }
    for &desc in [false, true].iter() {
        for &coll in [Collation::Binary, Collation::NoCase, Collation::RTrim].iter() {
            b7_check_sort(&b7_order_query(desc, NullPlacement::Native, coll, 1), &rows);
            b7_check_sort(&b7_order_query(desc, NullPlacement::First, coll, 2), &rows);
        }
    }
    // All-equal term-0 run with > RUN_INSERT_MAX (48) rows and non-monotonic ordinals.
    let mut eq_rows: Vec<OutRow> = Vec::new();
    for i in 0..72u64 {
        let ord: u64 = 100 - (i % 23);
        let k = if (i & 1) == 0 {
            *b"SAME_KEY_12345"
        } else {
            *b"same_key_12345"
        };
        eq_rows.push(b7_row2(
            i as i64 + 1,
            OwnedVal::Text(own_bytes(&k)),
            OwnedVal::Int((i * 13 % 11) as i64),
            ord,
        ));
    }
    b7_check_sort(
        &b7_order_query(false, NullPlacement::Native, Collation::NoCase, 1),
        &eq_rows,
    );
    b7_check_sort(
        &b7_order_query(true, NullPlacement::Native, Collation::NoCase, 1),
        &eq_rows,
    );
    b7_check_sort(
        &b7_order_query(false, NullPlacement::Native, Collation::NoCase, 2),
        &eq_rows,
    );
    b7_check_sort(
        &b7_order_query(true, NullPlacement::Native, Collation::NoCase, 2),
        &eq_rows,
    );
    // End-to-end SQLite-parity check for ORDER BY alias, DISTINCT, NOCASE, and TOP-K.
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE oa(a INTEGER PRIMARY KEY, b INTEGER, c TEXT);");
        ddl.push_str("INSERT INTO oa VALUES(1,50,'Beta'),(2,10,'alpha'),(3,50,'ALPHA'),(4,30,''),(5,20,NULL),(6,40,'a' || char(0) || 'Z'),(7,40,'A' || char(0) || 'a'),(8,10,'long_prefix_12345_B'),(9,10,'LONG_PREFIX_12345_a');");
        let _ = write_test_script(&ddl)?;
        assert_eq!(
            &*write_test_script(
                "SELECT a, c || '_x' AS cx FROM oa WHERE c IS NOT NULL AND a <= 4 ORDER BY cx LIMIT 3"
            )?,
            "3\tALPHA_x\n1\tBeta_x\n4\t_x\n"
        );
        assert_eq!(
            &*write_test_script("SELECT a, c FROM oa ORDER BY c COLLATE NOCASE, a ASC")?,
            &*write_test_script("SELECT a, c FROM oa ORDER BY c || '' COLLATE NOCASE, a ASC")?
        );
        assert_eq!(
            &*write_test_script("SELECT a, c FROM oa ORDER BY c COLLATE NOCASE DESC LIMIT 5")?,
            &*write_test_script(
                "SELECT a, c FROM oa ORDER BY c || '' COLLATE NOCASE DESC LIMIT 5"
            )?
        );
        assert_eq!(
            &*write_test_script("SELECT DISTINCT b FROM oa ORDER BY b DESC LIMIT 3")?,
            "50\n40\n30\n"
        );
        assert_eq!(
            &*write_test_script("SELECT a, b FROM oa ORDER BY b DESC, a ASC LIMIT 4 OFFSET 1")?,
            "3\t50\n6\t40\n7\t40\n4\t30\n"
        );
        // Shared projection accounting parity: account_proj_mult enforces stepped MAX_BUFFERED_RECORD.
        let mut d: u64 = MAX_BUFFERED_RECORD - 5;
        let mut rb: u64 = 80;
        assert!(matches!(
            account_proj_mult(true, 6, 1, &mut d, &mut rb),
            Err(Error::ResourceLimit)
        ));
        assert!(d == MAX_BUFFERED_RECORD - 5 && rb == 80);
        account_proj_mult(false, 6, 3, &mut d, &mut rb)?;
        assert_eq!(rb, 80 + 3 * (32 + 6));
        Ok(())
    }
}

#[test]
fn fast_topk_validates_q_need_on_filtered_rows_and_falls_back_past_local_fields() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(score INT, v INT); INSERT INTO t VALUES(3, 9223372036854775807);",
        )?;
        let hit_sql = "SELECT v FROM t WHERE score >= 1 AND score <= 2 ORDER BY score LIMIT 1";
        assert_eq!(&*b7_route(hit_sql)?, "topk");
        let _ = write_test_script(
            "CREATE TABLE wide(c0 INT, c1 INT, c2 INT, c3 INT, c4 INT, c5 INT, c6 INT, c7 INT, c8 INT, c9 INT, c10 INT, c11 INT, c12 INT, c13 INT, c14 INT, c15 INT, c16 INT, c17 INT, c18 INT, c19 INT, c20 INT, c21 INT, c22 INT, c23 INT, c24 INT, c25 INT, c26 INT, c27 INT, c28 INT, c29 INT, c30 INT, c31 INT, c32 INT, c33 INT); INSERT INTO wide(c0, c33) VALUES(1, 7);",
        )?;
        let wide_sql = "SELECT c33 FROM wide WHERE c0 >= 1 ORDER BY c0 LIMIT 1";
        assert_eq!(&*b7_route(wide_sql)?, "generic");
        let mut p = Pager::open("/db")?;
        let s = load_schema(&mut p)?;
        let Some(ti) = s.table_index("t") else {
            Pager::close(p);
            return Err(Error::NotFound.into());
        };
        let root = s.tables[ti as usize].root as u64;
        Pager::close(p);
        let mut file = fs::read("/db").map_err(|_| Error::Io)?;
        let ps: u64 = (((file[16] as u64) << 8) | file[17] as u64);
        let base: u64 = (root - 1) * ps;
        assert_eq!(file[base as usize], PAGE_LEAF_TABLE);
        assert_eq!(
            (((file[(base + 3) as usize] as u64) << 8) | file[(base + 4) as usize] as u64),
            1
        );
        let cell: u64 =
            base + (((file[(base + 8) as usize] as u64) << 8) | file[(base + 9) as usize] as u64);
        assert!(file[cell as usize] == 0x0c && file[(cell + 1) as usize] == 1);
        assert!(
            file[(cell + 2) as usize] == 0x03
                && file[(cell + 3) as usize] == 0x01
                && file[(cell + 4) as usize] == 0x06
        );
        // Truncate the payload from 12 to 8 bytes: header 03 01 06, score=3, only 4 of v's 8 bytes.
        file[cell as usize] = 0x08;
        file[(cell + 5) as usize] = 0x03;
        file[(cell + 6) as usize] = 0x00;
        file[(cell + 7) as usize] = 0x00;
        file[(cell + 8) as usize] = 0x00;
        file[(cell + 9) as usize] = 0x00;
        fs::write("/db", &file).map_err(|_| Error::Io)?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(&*fs_query_mode(db, true, wide_sql)?, "7\n");
        assert_eq!(&*fs_query_mode(db, false, wide_sql)?, "7\n");
        for &fast in [true, false].iter() {
            assert!(matches!(
                fs_query_mode(db, fast, hit_sql),
                Err(Error::Corrupt)
            ));
            assert_eq!(
                &*fs_query_mode(
                    db,
                    fast,
                    "SELECT score FROM t WHERE score >= 1 AND score <= 2 ORDER BY score LIMIT 1"
                )?,
                ""
            );
        }
        Ok(())
    }
}
