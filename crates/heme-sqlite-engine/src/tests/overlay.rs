use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use.
#[test]
fn sparse_batches_appended_and_updated_keys_participate_in_later_deletes_including_across_commits()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(800))?;
        let first = "BEGIN; INSERT INTO t VALUES(1002,44,'temp'),(1001,45,'keep'); UPDATE t SET k=44 WHERE id=2; UPDATE t SET k=111 WHERE id=80; DELETE FROM t WHERE k=44 RETURNING id; DELETE FROM t WHERE k=80 RETURNING id; SELECT count(*),sum(id) FROM t WHERE k BETWEEN 44 AND 45; COMMIT";
        let next = "BEGIN; DELETE FROM t WHERE k=45 RETURNING id; DELETE FROM t WHERE k=111 RETURNING id; SELECT count(*) FROM t; COMMIT";
        let tail = "BEGIN; DELETE FROM t WHERE k=45 RETURNING id; UPDATE t SET v='done' WHERE id=9; COMMIT";
        assert_eq!(
            &*write_test_script(&Str::from(format!("{first}; {next}; {tail}")))?,
            "2\n44\n1002\n2\t1046\n45\n1001\n80\n111\n795\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT count(*) FROM t INDEXED BY desc_k; SELECT v FROM t WHERE id=9"
            )?,
            "795\ndone\n"
        );
        Ok(())
    }
}

#[test]
fn sparse_batches_pending_reads_share_a_page_image_only_until_a_new_edit_or_a_restored_mark()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(900))?;
        let sql = "BEGIN; INSERT INTO t(k,v) VALUES(4,'one'),(5,'two') RETURNING id; DELETE FROM t WHERE k=6; SELECT id FROM t INDEXED BY asc_k WHERE k=4; SELECT count(*) FROM t; UPDATE t SET k=5 WHERE id=901; SELECT id FROM t INDEXED BY asc_k WHERE k=4; SAVEPOINT x; DELETE FROM t WHERE k=5; ROLLBACK TO x; COMMIT";
        assert_eq!(&*write_test_script(sql)?, "901\n902\n4\n901\n901\n4\n");
        assert_eq!(
            &*write_test_script(
                "SELECT id FROM t INDEXED BY desc_k WHERE k=5; SELECT count(*) FROM t INDEXED BY asc_k"
            )?,
            "5\n901\n902\n901\n"
        );
        Ok(())
    }
}

#[test]
fn sparse_batches_mid_statement_promotion_admits_middle_keys_once_and_catches_a_collision()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(300))?;
        let sql = "BEGIN; INSERT INTO t VALUES(310,9,'a'),(-2,10,'b'),(301,11,'c') RETURNING id; INSERT INTO t(k,v) VALUES(19,'d') RETURNING id; COMMIT";
        assert_eq!(&*write_test_script(sql)?, "310\n-2\n301\n311\n");
        let earlier = fs::read("/db-wal")?;
        assert!(matches!(
            write_test_script(
                "BEGIN; INSERT INTO t VALUES(312,2,'tmp'),(2,30,'bad key') RETURNING id; COMMIT"
            )
            .ok(),
            None
        ));
        assert_eq!(fs::read("/out")?.len() as u64, 0);
        let after = fs::read("/db-wal")?;
        assert!(&earlier == &after);
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t; SELECT v FROM t WHERE id=-2")?,
            "304\nb\n"
        );
        Ok(())
    }
}

#[test]
fn sparse_batches_a_tombstone_on_an_inserted_key_survives_promotion_and_reinsertion() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(50))?;
        let sql = "BEGIN; INSERT INTO t VALUES(60,66,'temp'); DELETE FROM t WHERE k=66; DELETE FROM t WHERE id=2; UPDATE t SET v='absent' WHERE id=2; INSERT INTO t VALUES(2,3,'back'); INSERT INTO t SELECT 70,70,v FROM t WHERE id=2; COMMIT";
        assert_eq!(&*write_test_script(sql)?, "");
        assert_eq!(
            &*write_test_script(
                "SELECT count(*) FROM t INDEXED BY asc_k; SELECT id,v FROM t INDEXED BY desc_k WHERE k=3; SELECT v FROM t WHERE id=70"
            )?,
            "51\n2\tback\n3\tseed\nback\n"
        );
        Ok(())
    }
}

#[test]
fn sparse_batches_a_large_append_or_a_noninteger_key_takes_the_full_evaluator() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(1200))?;
        let sql = "BEGIN; INSERT INTO t VALUES(1300,'abc','text'); DELETE FROM t WHERE k=5; UPDATE t SET v='bulk' WHERE id>30; COMMIT";
        assert_eq!(&*write_test_script(sql)?, "");
        assert_eq!(
            &*write_test_script(
                "SELECT count(*),sum(id) FROM t WHERE k='abc'; SELECT count(*) FROM t WHERE v='bulk'"
            )?,
            "1\t1300\n1171\n"
        );
        let mut many = Str::lit("BEGIN; INSERT INTO t VALUES(1301,11,'more')");
        for i in 1302..3401u64 {
            many.push_str(&Str::from(format!(",({i},11,'more')")));
        }
        many.push_str("; DELETE FROM t WHERE k=11; COMMIT");
        let _ = write_test_script(&many)?;
        assert_eq!(
            &*write_test_script(
                "SELECT count(*) FROM t; SELECT count(*) FROM t INDEXED BY asc_k WHERE k=11"
            )?,
            "1199\n0\n"
        );
        Ok(())
    }
}

#[test]
fn sparse_batches_a_missing_secondary_entry_cannot_silently_hide_a_matching_primary_row()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(10))?;
        let mut original = fs::read("/db")?;
        let mut incomplete: Vec<WriteRow> = Vec::new();
        for i in 1..11u64 {
            if i != 6 {
                incomplete.push(WriteRow {
                    id: i as i64,
                    vals: vec![OwnedVal::Int(i as i64)],
                });
            }
        }
        pack_tree(
            &mut original,
            512,
            3,
            PayloadKind::Index,
            &incomplete,
            &Vec::new(),
            &vec![0, -2],
        )?;
        fs::write("/db", &original)?;
        let rejected = match 'try_1: {
            let _ = match write_test_script("DELETE FROM t WHERE k=6 RETURNING id") {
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
        assert!(&after == &original);
        assert_eq!(fs::read("/out")?.len() as u64, 0);
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn sparse_batches_an_indexed_default_missing_from_short_records_is_still_visible() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,k INTEGER DEFAULT 7); CREATE INDEX ix ON t(k); INSERT INTO t(id) VALUES(1),(2),(3); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let mut image = fs::read("/db")?;
        let mut older: Vec<WriteRow> = Vec::new();
        for i in 1..4u64 {
            older.push(WriteRow {
                id: i as i64,
                vals: vec![OwnedVal::Null],
            });
        }
        pack_tree(
            &mut image,
            512,
            2,
            PayloadKind::Table,
            &older,
            &Vec::new(),
            &Vec::new(),
        )?;
        fs::write("/db", &image)?;
        let edits =
            "BEGIN; INSERT INTO t(id) VALUES(4); DELETE FROM t WHERE k=7 RETURNING id; COMMIT";
        assert_eq!(&*write_test_script(edits)?, "1\n2\n3\n4\n");
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t INDEXED BY ix")?,
            "0\n"
        );
        Ok(())
    }
}

#[test]
fn sparse_batches_a_broad_integer_match_promotes_before_deleting_pending_and_committed_rows()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut seed = Str::lit(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE h(id INTEGER PRIMARY KEY, k INTEGER); CREATE INDEX hk ON h(k); INSERT INTO h VALUES(1,8)",
        );
        for i in 2..500u64 {
            seed.push_str(&Str::from(format!(",({i},8)")));
        }
        seed.push_str(",(500,9); PRAGMA wal_checkpoint(TRUNCATE)");
        let _ = write_test_script(&seed)?;
        let edits = "BEGIN; INSERT INTO h VALUES(501,8),(502,9); UPDATE h SET k=9 WHERE id=1; DELETE FROM h WHERE k=8; COMMIT";
        let _ = write_test_script(edits)?;
        assert_eq!(
            &*write_test_script("SELECT id FROM h INDEXED BY hk WHERE k=9")?,
            "1\n500\n502\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM h NOT INDEXED")?,
            "3\n"
        );
        Ok(())
    }
}

#[test]
fn lookahead_does_not_decide_an_indexed_predicate_or_move_a_late_failure_before_a_commit()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER, s TEXT); CREATE INDEX ix ON t(k); INSERT INTO t VALUES(1,-2,'alpha'),(2,65534,'bravo'),(3,-2,'gamma'),(4,2,'delta'),(5,3,'theta'),(6,3,'omega'),(7,4,'sigma'),(8,NULL,'ivory'); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let ops = "BEGIN; UPDATE t SET k=-2 WHERE id=4; DELETE FROM t WHERE k=-2 RETURNING id; SELECT k FROM t WHERE id=2; DELETE FROM t WHERE k=(3+0) RETURNING id; COMMIT; DELETE FROM t WHERE k=oops!";
        assert!(matches!(write_test_script(ops).ok(), None));
        assert_eq!(fs::read("/out")?.len() as u64, 0);
        assert_eq!(
            &*write_test_script("SELECT id,k FROM t INDEXED BY ix ORDER BY id")?,
            "2\t65534\n7\t4\n8\t\n"
        );
        Ok(())
    }
}

#[test]
fn record_layout_reuse_checks_the_exact_serial_bytes_size_and_every_row_s_key() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER, x TEXT, v TEXT); CREATE INDEX ix ON t(k); INSERT INTO t VALUES(1,42,'abcd','efgh'),(2,43,'ijkl','mnop'),(3,44,'qrst','uvwx'),(4,45,'xyz','12345'); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        assert_eq!(
            &*write_test_script(
                "BEGIN; DELETE FROM t WHERE k=43 RETURNING id; SELECT id FROM t INDEXED BY ix WHERE k=42; ROLLBACK"
            )?,
            "2\n1\n"
        );
        let mut db = fs::read("/db")?;
        let ps = parse_header(&db)?.page_size;
        let page = &(&db)[ps as usize..(ps * 2) as usize];
        let h = page_layout(page, 0)?;
        let third = table_leaf_cell(page, h.cell(page, 2)?, ps)?;
        let last = table_leaf_cell(page, h.cell(page, 3)?, ps)?;
        let at = ps + third.payload_off;
        let finish = ps + last.payload_off;
        // Same payload length, but the last serial tag is reserved.
        let old = db[(at + 4) as usize];
        db[(at + 4) as usize] = 10;
        fs::write("/db", &db)?;
        assert!(matches!(
            write_test_script("DELETE FROM t WHERE k=42").ok(),
            None
        ));
        db[(at + 4) as usize] = old;
        db[(finish + 4) as usize] = db[(finish + 4) as usize] + 2;
        fs::write("/db", &db)?;
        assert!(matches!(
            write_test_script("DELETE FROM t WHERE k=42").ok(),
            None
        ));
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn lean_tombstones_returning_order_repeated_deletes_tombstoned_updates_and_promotion_stay_exact()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut seed = Str::lit(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER, s TEXT); CREATE INDEX asc_k ON t(k); CREATE INDEX desc_k ON t(k DESC); INSERT INTO t VALUES(1,1,'s1')",
        );
        for i in 2..41u64 {
            let k = i % 10;
            seed.push_str(&Str::from(format!(",({i},{k},'s{i}')")));
        }
        seed.push_str("; PRAGMA wal_checkpoint(TRUNCATE)");
        let _ = write_test_script(&seed)?;
        // Initial k=5 rows are ids 5, 15, 25, 35. Populate >= 20 overlay rows so cached WriteProbe binary search runs.
        let mut tx = Str::lit("BEGIN; INSERT INTO t VALUES(901,5,'hi1'),(902,5,'hi2')");
        for extra in 903..925u64 {
            tx.push_str(&Str::from(format!(",({extra},8,'pad{extra}')")));
        }
        tx.push_str("; UPDATE t SET k=5,s='up2' WHERE id=2; UPDATE t SET k=99 WHERE id=5; DELETE FROM t WHERE k=5 RETURNING id,s||'!'");
        // Repeated deletes on k=5 and id=15 and an UPDATE on tombstoned id=15 must all affect 0 rows.
        tx.push_str("; DELETE FROM t WHERE k=5 RETURNING id; DELETE FROM t WHERE id=15 RETURNING id; UPDATE t SET s='ghost' WHERE id=15 RETURNING id");
        // Savepoint + rollback to mark + re-inserting tombstoned id=15 forces promotion and preserves tombstones.
        tx.push_str("; SAVEPOINT sp; DELETE FROM t WHERE id=25; DELETE FROM t WHERE k=99; ROLLBACK TO sp; INSERT INTO t VALUES(15,5,'reborn'); COMMIT");
        assert_eq!(
            &*write_test_script(&tx)?,
            "2\tup2!\n15\ts15!\n25\ts25!\n35\ts35!\n901\thi1!\n902\thi2!\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT id,s FROM t INDEXED BY asc_k WHERE k=5; SELECT id FROM t INDEXED BY desc_k WHERE k=99; SELECT count(*) FROM t NOT INDEXED"
            )?,
            "15\treborn\n5\n59\n"
        );
        Ok(())
    }
}

#[test]
fn lean_tombstones_short_record_defaults_and_nullable_secondary_indexes_repack_cleanly()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER DEFAULT 7, s TEXT DEFAULT 'old'); CREATE INDEX ix ON t(k); INSERT INTO t(id) VALUES(1),(2),(3); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let mut image = fs::read("/db")?;
        let mut older: Vec<WriteRow> = Vec::new();
        for i in 1..4u64 {
            older.push(WriteRow {
                id: i as i64,
                vals: vec![OwnedVal::Null],
            });
        }
        pack_tree(
            &mut image,
            512,
            2,
            PayloadKind::Table,
            &older,
            &Vec::new(),
            &Vec::new(),
        )?;
        fs::write("/db", &image)?;
        assert_eq!(
            &*write_test_script(
                "BEGIN; DELETE FROM t WHERE id=2 RETURNING id,k,s; SELECT id FROM t INDEXED BY ix WHERE k=7; COMMIT"
            )?,
            "2\t7\told\n1\n3\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id,k,s FROM t NOT INDEXED ORDER BY id")?,
            "1\t7\told\n3\t7\told\n"
        );
        let _ = write_test_script(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE u(id INTEGER PRIMARY KEY, k INTEGER, m INTEGER); CREATE INDEX uk ON u(k); CREATE INDEX um ON u(m); INSERT INTO u VALUES(1,5,NULL),(2,5,9),(3,6,NULL); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        assert_eq!(
            &*write_test_script(
                "BEGIN; DELETE FROM u WHERE k=5 RETURNING id; SELECT count(*) FROM u INDEXED BY um; COMMIT"
            )?,
            "1\n2\n1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM u INDEXED BY uk; SELECT id FROM u NOT INDEXED")?,
            "3\n3\n"
        );
        Ok(())
    }
}

#[test]
fn bound_mutations_assignments_run_again_for_each_typed_comparison_and_changed_suffix() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let setup = "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,n INT CHECK(n<100)); INSERT INTO t VALUES(-9223372036854775808,0),(-2,0),(1,0),(2,0),(3,0),(9223372036854775807,0); PRAGMA wal_checkpoint(TRUNCATE)";
        let _ = write_test_script(setup)?;
        let inc = "UPDATE t SET n=n+1 WHERE id=";
        let script = Str::from(format!(
            "BEGIN; {inc}1; {inc}-2; {inc}-9223372036854775808; {inc}9223372036854775807; {inc}0x2; {inc}/* key */1; {inc}2.0; {inc}1+2; {inc}3; {inc}1 OR id=2; {inc}2 RETURNING n; {inc}-2; {inc}3; UPDATE t SET n=n+9 WHERE id=1; COMMIT"
        ));
        assert_eq!(&*write_test_script(&script)?, "4\n");
        assert_eq!(
            &*write_test_script("SELECT n FROM t ORDER BY id")?,
            "1\n2\n12\n4\n3\n1\n"
        );
        let _ = write_test_script(
            "BEGIN; DELETE FROM t WHERE n=1; DELETE FROM t WHERE n=3; DELETE FROM t WHERE n=-1; COMMIT",
        )?;
        assert_eq!(
            &*write_test_script("SELECT id FROM t ORDER BY id")?,
            "-2\n1\n2\n"
        );
        Ok(())
    }
}

#[test]
fn bound_mutations_schema_undo_a_later_syntax_error_and_constraint_failure_keep_their_boundaries()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,n INT CHECK(n<10)); INSERT INTO t VALUES(1,0),(2,7); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let upd = "UPDATE t SET n=n+1 WHERE id=";
        let cycle = Str::from(format!(
            "BEGIN; {upd}1; SAVEPOINT x; DROP TABLE t; CREATE TABLE t(n INTEGER,id INTEGER PRIMARY KEY); INSERT INTO t VALUES(3,1),(4,2); {upd}1; {upd}2; SELECT n FROM t ORDER BY id; ROLLBACK TO x; {upd}2; {upd}1; COMMIT"
        ));
        assert_eq!(&*write_test_script(&cycle)?, "4\n5\n");
        assert!(matches!(
            write_test_script(&Str::from(format!("{upd}1; {upd}1 trailing"))).ok(),
            None
        ));
        assert!(matches!(
            write_test_script(&Str::from(format!("BEGIN; {upd}1; {upd}2; {upd}2; COMMIT"))).ok(),
            None
        ));
        assert_eq!(fs::read("/out")?.len() as u64, 0);
        assert_eq!(
            &*write_test_script("SELECT n FROM t ORDER BY id")?,
            "3\n8\n"
        );
        Ok(())
    }
}
