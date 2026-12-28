use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use.
#[test]
fn sparse_writer_unrelated_malformed_rows_still_reject_before_publication() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,v INT); CREATE TABLE bad(v TEXT); INSERT INTO t VALUES(1,25); INSERT INTO bad VALUES('a'); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let mut bytes = fs::read("/db")?;
        let page = &(&bytes)[1024..1536];
        let h = page_layout(page, 0)?;
        let c = table_leaf_cell(page, h.cell(page, 0)?, 512)?;
        // Claim eight bytes in a one-byte field in a table the UPDATE never mentions.
        bytes[(1024 + c.payload_off + 1) as usize] = 6;
        fs::write("/db", &bytes)?;
        let before = fs::read("/db")?;
        let rejected = match 'try_1: {
            let _ = match write_test_script("UPDATE t SET v=v+1 WHERE id=1 RETURNING id") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        };
        assert!(rejected);
        let after = fs::read("/db")?;
        assert!(&before == &after);
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        assert_eq!(fs::read("/out")?.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn sparse_writer_successive_leaf_commits_and_promotion_preserve_prior_values_exactly_once()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(k INTEGER PRIMARY KEY,v INT CHECK(v>0),label TEXT); CREATE INDEX ix ON t(k); CREATE TABLE u(id INTEGER PRIMARY KEY,x INT); INSERT INTO u VALUES(7,81); INSERT INTO t VALUES(-1,60,'a'),(2,127,'b'),(3,70,'c'); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let repeated = "UPDATE t SET v=v+1 WHERE k=-1 RETURNING v; UPDATE OR IGNORE t SET v=-10 WHERE k=2 RETURNING v; UPDATE u SET x=x+1 WHERE id=7; UPDATE t SET v=v+1 WHERE k=3 RETURNING v; UPDATE t SET v=v+1 WHERE k=-1 RETURNING v";
        assert_eq!(&*write_test_script(repeated)?, "61\n71\n62\n");
        assert_eq!(
            &*write_test_script(
                "UPDATE t SET v=v+1 WHERE k=2 RETURNING v; INSERT INTO t VALUES(4,81,'d'); SELECT k,v FROM t ORDER BY k"
            )?,
            "128\n-1\t62\n2\t128\n3\t71\n4\t81\n"
        );
        assert_eq!(&*write_test_script("SELECT x FROM u WHERE id=7")?, "82\n");
        assert_eq!(
            &*write_test_script(
                "UPDATE t SET v=75 WHERE k=777; UPDATE t SET label='changed' WHERE v=71; PRAGMA user_version=9; SELECT k FROM t WHERE label='changed'"
            )?,
            "3\n"
        );
        assert_eq!(
            &*write_test_script("PRAGMA user_version; SELECT count(*) FROM t INDEXED BY ix")?,
            "9\n4\n"
        );
        Ok(())
    }
}

#[test]
fn sparse_writer_failure_after_commit_discards_output_but_not_the_commit() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,v INT UNIQUE,p TEXT); INSERT INTO t VALUES(1,25,'x'),(2,26,'y'); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let script = "BEGIN; UPDATE t SET p='z' WHERE id=1 RETURNING id; COMMIT; UPDATE t SET v=25 WHERE id=2";
        assert!(matches!(write_test_script(script).ok(), None));
        assert_eq!(fs::read("/out")?.len() as u64, 0);
        assert_eq!(
            &*write_test_script("SELECT * FROM t ORDER BY id")?,
            "1\t25\tz\n2\t26\ty\n"
        );
        assert_eq!(
            &*write_test_script(
                "UPDATE t SET p='m' WHERE id=1; BEGIN; UPDATE t SET p='q' WHERE id=1; SAVEPOINT a; UPDATE t SET v=28 WHERE id=2; ROLLBACK TO a; COMMIT; SELECT v,p FROM t ORDER BY id"
            )?,
            "25\tq\n26\ty\n"
        );
        Ok(())
    }
}

#[test]
fn sparse_validation_charges_the_same_logical_bytes_for_inline_overflow_and_primary_keys()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut big = Str::lit("a");
        for i in 0..10u64 {
            big = Str::from(format!("{big}{big}"));
        }
        let _ = write_test_script(&Str::from(format!(
            "PRAGMA page_size=512; CREATE TABLE t(k INTEGER PRIMARY KEY, r REAL, s TEXT, b BLOB); INSERT INTO t VALUES(1,2.5,'hello',x'00ff'),(2,3,'{big}',NULL),(3,NULL,NULL,x'')"
        )))?;
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let schema = load_schema(p)?;
        let mut holding: Vec<WriteRow> = Vec::new();
        let mut checking: Vec<WriteRow> = Vec::new();
        let resident = read_storage(p, &schema.tables[0], false, RowLoad::Resident, &mut holding)?;
        let validated = read_storage(
            p,
            &schema.tables[0],
            false,
            RowLoad::Validate,
            &mut checking,
        )?;
        assert!(holding.len() == 3 && checking.is_empty());
        assert!(validated == resident && resident == 3 * (80 + 4 * 32) + 5 + 2 + big.len() as u64);
        Ok(())
    }
}

#[test]
fn a_pending_sparse_edit_reaches_a_filtered_aggregate_exactly_once_before_commit() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(k INTEGER PRIMARY KEY, g INTEGER, v INTEGER, s TEXT); INSERT INTO t VALUES(1,1,17,'a'),(2,2,20,'b'),(3,1,21,'c'); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        // Enter through autocommit, then read while the second edit is pending.
        let changes = "UPDATE t SET v=v+1 WHERE k=1; BEGIN; UPDATE t SET v=v+1 WHERE k=3; SELECT count(*),sum(v),group_concat(s,'') FROM t WHERE g=1; COMMIT; SELECT sum(v) FROM t";
        assert_eq!(&*write_test_script(changes)?, "2\t40\tac\n60\n");
        assert_eq!(
            &*write_test_script("SELECT k,v FROM t ORDER BY k")?,
            "1\t18\n2\t20\n3\t22\n"
        );
        Ok(())
    }
}

#[test]
fn a_sparse_checkpoint_writes_adjacent_roots_in_database_order_after_reverse_order_updates()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE a(k INTEGER PRIMARY KEY,v INT); CREATE TABLE b(k INTEGER PRIMARY KEY,v INT); CREATE TABLE c(k INTEGER PRIMARY KEY,v INT); INSERT INTO a VALUES(1,21); INSERT INTO b VALUES(2,32); INSERT INTO c VALUES(3,43); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let edits = "UPDATE c SET v=44 WHERE k=3; UPDATE b SET v=33 WHERE k=2; UPDATE a SET v=22 WHERE k=1; PRAGMA page_count; PRAGMA wal_checkpoint(TRUNCATE)";
        assert_eq!(&*write_test_script(edits)?, "4\n0\t0\t0\n");
        assert_eq!(fs::read("/db")?.len() as u64, 2048);
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        assert_eq!(
            &*write_test_script("SELECT * FROM a; SELECT * FROM b; SELECT * FROM c")?,
            "1\t22\n2\t33\n3\t44\n"
        );
        Ok(())
    }
}

#[test]
fn promotion_reads_the_latest_committed_slots_and_applies_only_live_edits() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,v INT,p TEXT); CREATE INDEX ix ON t(v); INSERT INTO t VALUES(1,5,'a'),(2,5,'b'),(3,6,'c'); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let edits = "UPDATE t SET p='A' WHERE id=1; BEGIN; UPDATE t SET p='B' WHERE id=2; ROLLBACK; BEGIN; DELETE FROM t WHERE id=1 RETURNING p; UPDATE t SET p='bad' WHERE id=1 RETURNING p; SAVEPOINT m; DELETE FROM t WHERE v=5 RETURNING p; ROLLBACK TO m; COMMIT; SELECT * FROM t ORDER BY id; PRAGMA wal_checkpoint(TRUNCATE)";
        assert_eq!(
            &*write_test_script(edits)?,
            "A\nb\n2\t5\tb\n3\t6\tc\n0\t0\t0\n"
        );
        assert_eq!(
            &*write_test_script("SELECT * FROM t INDEXED BY ix ORDER BY v")?,
            "2\t5\tb\n3\t6\tc\n"
        );
        Ok(())
    }
}

#[test]
fn sparse_slot_autocheckpoint_preserves_unpinned_trees_and_post_checkpoint_slot_edits_across_promotion()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let seed = "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE a(k INTEGER PRIMARY KEY,v INT); CREATE TABLE b(k INTEGER PRIMARY KEY,v INT,tag INT); CREATE INDEX bx ON b(tag); CREATE TABLE c(k INTEGER PRIMARY KEY,v INT); INSERT INTO a VALUES(1,10); INSERT INTO b VALUES(1,10,5),(2,20,5),(3,30,6); INSERT INTO c VALUES(1,30); PRAGMA wal_checkpoint(TRUNCATE)";
        let _ = write_test_script(seed)?;
        assert_eq!(fs::read("/db")?.len() as u64, 2560);
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        // Open in sparse ImageSlots mode, pin roots 5 and 2 in reverse physical order to trigger
        // autocheckpoint at 4 >= 3 frames, mutate pinned slot 2 again in WAL generation 2, then promote
        // on an indexed DELETE/INSERT/UPDATE transaction touching unpinned table `b` and index `bx`.
        let script = "PRAGMA wal_autocheckpoint=3; UPDATE c SET v=300 WHERE k=1; UPDATE a SET v=100 WHERE k=1; PRAGMA wal_autocheckpoint=10; UPDATE c SET v=301 WHERE k=1; BEGIN; DELETE FROM b WHERE tag=5 RETURNING k,v; INSERT INTO b VALUES(4,40,5); UPDATE a SET v=v+1 WHERE k=1; SELECT k,v FROM a; SELECT k,v FROM b INDEXED BY bx ORDER BY tag,k; SELECT k,v FROM c; COMMIT";
        assert_eq!(
            &*write_test_script(script)?,
            "3\n10\n1\t10\n2\t20\n1\t101\n4\t40\n3\t30\n1\t301\n"
        );
        // Unpinned pages were not truncated during the sparse autocheckpoint, and WAL gen 2 holds
        // both the pre-promotion slot commit (2 frames) and post-promotion commit (4 frames).
        assert_eq!(fs::read("/db")?.len() as u64, 2560);
        assert_eq!(fs::read("/db-wal")?.len() as u64, 32 + 6 * (24 + 512));
        assert_eq!(
            &*write_test_script(
                "SELECT k,v FROM a; SELECT k,v FROM b NOT INDEXED ORDER BY k; SELECT k,v FROM b INDEXED BY bx ORDER BY tag,k; SELECT k,v FROM c"
            )?,
            "1\t101\n3\t30\n4\t40\n4\t40\n3\t30\n1\t301\n"
        );
        // A subsequent autocheckpoint drains and truncates WAL generation 2 cleanly.
        assert_eq!(
            &*write_test_script("PRAGMA wal_autocheckpoint=2; UPDATE c SET v=302 WHERE k=1")?,
            "2\n"
        );
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        assert_eq!(
            &*write_test_script(
                "SELECT k,v FROM a; SELECT k,v FROM b INDEXED BY bx ORDER BY tag,k; SELECT k,v FROM c"
            )?,
            "1\t101\n4\t40\n3\t30\n1\t302\n"
        );
        Ok(())
    }
}
