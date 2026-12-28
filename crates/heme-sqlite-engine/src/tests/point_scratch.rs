use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use.
#[test]
fn a_warm_rowid_seek_allocates_only_the_owned_projection_and_column_metadata() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let sql = "SELECT c AS amount FROM t WHERE a=?";
        let _ = db.query_params(sql, &[OwnedVal::Int(1)])?;
        let _ = db.query_params(sql, &[OwnedVal::Int(2)])?;
        // Hold a read transaction so MemFs per-statement stat/lock allocations stay outside the seek count.
        let _ = db.exec("BEGIN")?;
        let start = heap_allocs();
        let hit = db.query_params(sql, &[OwnedVal::Int(-3)])?;
        let allocs = heap_allocs() - start;
        let _ = db.exec("COMMIT")?;
        assert!(matches!(hit.outcome.plan, Plan::RowidSeek(key) if key == -3));
        assert_eq!(hit.rows.len() as u64, 1);
        assert_eq!(&*hit.columns[0].name, "amount");
        assert!(matches!(hit.columns[0].affinity, Affinity::Real));
        // The label fits inline: one vector each for columns, rows and values.
        assert!(allocs <= 3);
        Ok(())
    }
}

#[test]
fn rebinding_across_overflow_and_misses_preserves_projected_bytes_and_collation() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        let sql = "SELECT b COLLATE NOCASE AS label, a+1 AS n FROM t WHERE a=?1";
        let saved = {
            let db = Database::open("/p")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.query_params(sql, &[OwnedVal::Int(2)])?;
            let wide = db.query_params(sql, &[OwnedVal::Int(7)])?;
            let miss = db.query_params(sql, &[OwnedVal::Int(6)])?;
            assert!(matches!(miss.columns[0].coll, Collation::NoCase));
            assert!(miss.columns[0].has_coll);
            assert_eq!(miss.outcome.peak_rows, 0);
            assert_eq!(miss.rows.len() as u64, 0);
            let short = db.query_params(sql, &[OwnedVal::Int(1)])?;
            assert!(matches!(&short.rows[0].vals[0], OwnedVal::Text(s) if s == b"alpha"));
            assert!(matches!(&short.rows[0].vals[1], OwnedVal::Int(k) if *k == 2));
            wide
        };
        assert_eq!(&*saved.columns[0].name, "label");
        assert!(matches!(&saved.rows[0].vals[0], OwnedVal::Text(s) if s.len() == 2000));
        assert!(matches!(&saved.rows[0].vals[1], OwnedVal::Int(k) if *k == 8));
        Ok(())
    }
}

#[test]
fn rebound_rowid_misses_still_finalize_aggregates_and_apply_offsets() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let count = "SELECT count(b) FROM t WHERE a=?";
        let _ = db.query_params(count, &[OwnedVal::Int(1)])?;
        let miss = db.query_params(count, &[OwnedVal::Int(6)])?;
        assert!(matches!(miss.outcome.plan, Plan::RowidSeek(k) if k == 6));
        assert!(matches!(&miss.rows[0].vals[0], OwnedVal::Int(n) if *n == 0));
        let page = "SELECT DISTINCT b FROM t WHERE a=? ORDER BY b LIMIT 1 OFFSET 1";
        let _ = db.query_params(page, &[OwnedVal::Int(1)])?;
        let skipped = db.query_params(page, &[OwnedVal::Int(7)])?;
        assert!(matches!(skipped.outcome.plan, Plan::RowidSeek(k) if k == 7));
        assert_eq!(skipped.outcome.peak_rows, 1);
        assert_eq!(skipped.rows.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn a_warmed_typed_point_lookup_refuses_a_newly_published_shared_index() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(a INTEGER PRIMARY KEY,c TEXT); INSERT INTO t VALUES(1,'one'),(2,'two'); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // A live reader owns its index; the read-only-directory watch is the
        // reader that must refuse a newly published one.
        assert!(
            matches!(db.session.pager.lease.guard, Guard::Live(_))
                && db.session.pager.files.made_shm
        );
        db.session.pager.lease.guard = Guard::Watch;
        db.session.pager.files.made_shm = false;
        db.session.pager.files.shm_rw = false;
        close_slot(&mut db.session.pager.files.shm);
        fs::remove("/db-shm")?;
        let sql = "SELECT c FROM t WHERE a=?";
        let _ = db.query_params(sql, &[OwnedVal::Int(1)])?;
        let hit = db.query_params(sql, &[OwnedVal::Int(2)])?;
        assert_eq!(hit.rows.len() as u64, 1);
        fs::write("/db-shm", &[1])?;
        let busy = match 'try_1: {
            let _ = match db.query_params(sql, &[OwnedVal::Int(1)]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        };
        assert!(busy);
        Ok(())
    }
}

#[test]
fn rebound_projections_cross_leaf_boundaries_and_own_values_and_long_labels() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut seed = Str::lit(
            "PRAGMA page_size=512; CREATE TABLE s(k INTEGER PRIMARY KEY, v REAL, b BLOB); INSERT INTO s VALUES(-64,-64,x'00ff')",
        );
        for i in 1..129u64 {
            let k = i as i64 - 64;
            seed.push_str(&Str::from(format!(",({k},{k},x'00ff')")));
        }
        let _ = write_test_script(&seed)?;
        let sql =
            "SELECT k,v,b AS a_label_that_needs_owned_storage,k+1 FROM s WHERE ?=rowid LIMIT 1";
        let saved = {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.query_params(sql, &[OwnedVal::Int(-64)])?;
            let old = db.query_params(sql, &[OwnedVal::Int(-63)])?;
            for i in 0..129u64 {
                let k = 64 - i as i64;
                let r = db.query_params(sql, &[OwnedVal::Int(k)])?;
                assert!(matches!(r.outcome.plan, Plan::RowidSeek(n) if n == k));
                assert_eq!(r.outcome.peak_rows, 1);
                assert_eq!(r.outcome.rows, 1);
                assert!(matches!(&r.rows[0].vals[0], OwnedVal::Int(id) if *id == k));
                assert!(matches!(&r.rows[0].vals[1], OwnedVal::Real(v) if *v == k as f64));
                assert!(matches!(&r.rows[0].vals[3], OwnedVal::Int(x) if *x == k + 1));
            }
            let miss = db.query_params(sql, &[OwnedVal::Int(i64::MIN)])?;
            assert!(miss.outcome.rows == 0 && miss.outcome.peak_rows == 0);
            assert!(matches!(miss.columns[1].affinity, Affinity::Real));
            assert_eq!(
                db.query_params(sql, &[OwnedVal::Int(i64::MAX)])?.rows.len() as u64,
                0
            );
            old
        };
        assert_eq!(&*saved.columns[2].name, "a_label_that_needs_owned_storage");
        assert!(matches!(&saved.rows[0].vals[2], OwnedVal::Blob(b) if b == b"\x00\xff"));
        assert!(matches!(&saved.rows[0].vals[0], OwnedVal::Int(k) if *k == -63));
        Ok(())
    }
}

#[test]
fn cached_lookup_obeys_branch_bounds_and_discards_a_leaf_on_failed_descent() -> TestResult {
    {
        let _fs = MemRoot::new();

        // The original leaf contains key 9, but the divider routes it to a
        // corrupt sibling. The bounds come from the tree, not the leaf's keys.
        let mut bytes = fixture(&FIXTURE_BASIC);
        bytes.extend_from_slice(&FIXTURE_BASIC[512..1024]);
        bytes.append(&mut h_zero_page(512, 0));
        h_put_be32(&mut bytes, 28, 15);
        let root: u64 = 512;
        for i in root..1024 {
            bytes[i as usize] = 0;
        }
        bytes[root as usize] = PAGE_INTERIOR_TABLE;
        h_put_be16(&mut bytes, root + 3, 1);
        h_put_be16(&mut bytes, root + 5, 480);
        h_put_be32(&mut bytes, root + 8, 15);
        h_put_be16(&mut bytes, root + 12, 480);
        h_put_be32(&mut bytes, root + 480, 14);
        bytes[(root + 484) as usize] = 2;
        fs::write("/p", &bytes)?;
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let sql = "SELECT b FROM t WHERE a=?";
        let _ = db.query_params(sql, &[OwnedVal::Int(1)])?;
        let _ = db.query_params(sql, &[OwnedVal::Int(2)])?;
        let _ = db.query_params(sql, &[OwnedVal::Int(-3)])?;
        let bad = match 'try_2: {
            let _ = match db.query_params(sql, &[OwnedVal::Int(9)]) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        };
        assert!(bad);
        let hit = db.query_params(sql, &[OwnedVal::Int(1)])?;
        assert!(matches!(&hit.rows[0].vals[0], OwnedVal::Text(s) if s == b"alpha"));
        Ok(())
    }
}

#[test]
fn an_expression_error_after_copying_a_projected_value_leaves_the_cursor_reusable() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let sql = "SELECT b,abs(a) FROM t WHERE a=?";
        let _ = db.query_params(sql, &[OwnedVal::Int(1)])?;
        let wide = db.query_params(sql, &[OwnedVal::Int(7)])?;
        let bad = match 'try_3: {
            let _ = match db.query_params(sql, &[OwnedVal::Int(i64::MIN)]) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        assert!(bad);
        let hit = db.query_params(sql, &[OwnedVal::Int(-3)])?;
        assert!(matches!(&hit.rows[0].vals[1], OwnedVal::Int(n) if *n == 3));
        assert!(matches!(&wide.rows[0].vals[0], OwnedVal::Text(s) if s.len() == 2000));
        Ok(())
    }
}
