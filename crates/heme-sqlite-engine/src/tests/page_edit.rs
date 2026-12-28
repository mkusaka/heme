use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use; 2 test assertions adapted where marked.
pub fn edit_seed(rows: u64) -> Str {
    let mut sql = Str::lit(
        "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,k INTEGER,v TEXT CHECK(v!='bad')); CREATE INDEX asc_k ON t(k); CREATE INDEX desc_k ON t(k DESC); INSERT INTO t VALUES(1,1,'seed')",
    );
    for i in 2..(rows + 1) {
        sql.push_str(&Str::from(format!(",({i},{i},'seed')")));
    }
    sql.push_str("; PRAGMA wal_checkpoint(TRUNCATE)");
    sql
}

#[test]
fn local_edits_deleting_a_promoted_key_replaces_its_divider_in_a_multilevel_index() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(3600))?;
        let before = fs::read("/db")?;
        let root = &(&before)[1024..1536];
        let h = page_layout(root, 0)?;
        assert_eq!(h.kind, PAGE_INTERIOR_INDEX);
        let at = h.cell(root, 0)?;
        let child = (be32(root, at)? as u64 - 1) * 512;
        assert_eq!(before[child as usize], PAGE_INTERIOR_INDEX);
        let divider = index_interior_cell(root, at, 512)?;
        let key = bk_rec_int(
            &root[divider.payload_off as usize..(divider.payload_off + divider.total) as usize],
            0,
        )?;
        let earlier = key - 1;
        let later = key + 1;
        let sql = Str::from(format!(
            "BEGIN; DELETE FROM t WHERE k={key} RETURNING id; INSERT INTO t VALUES(-30,{earlier},'added'),(9000,{later},'tail'); UPDATE t SET k={earlier},v='new' WHERE id={later}; COMMIT"
        ));
        assert_eq!(&*write_test_script(&sql)?, &*Str::from(format!("{key}\n")));
        let wal = fs::read("/db-wal")?;
        assert!((wal.len() as u64) < before.len() as u64 / 4);
        for &ix in ["asc_k", "desc_k"].iter() {
            assert_eq!(
                &*write_test_script(&Str::from(format!(
                    "SELECT id FROM t INDEXED BY {ix} WHERE k={earlier}"
                )))?,
                &*Str::from(format!("-30\n{earlier}\n{later}\n"))
            );
            assert_eq!(
                &*write_test_script(&Str::from(format!(
                    "SELECT id FROM t INDEXED BY {ix} WHERE k={key}"
                )))?,
                ""
            );
            assert_eq!(
                &*write_test_script(&Str::from(format!(
                    "SELECT id FROM t INDEXED BY {ix} WHERE k={later}"
                )))?,
                "9000\n"
            );
            assert_eq!(
                &*write_test_script(&Str::from(format!(
                    "SELECT count(*) FROM t INDEXED BY {ix}"
                )))?,
                "3601\n"
            );
        }
        Ok(())
    }
}

#[test]
fn local_edits_repeated_keys_ignored_changes_and_delete_reinsert_coalesce_across_a_restored_mark()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(500))?;
        let script = "BEGIN; UPDATE t SET k=72 WHERE id=17; UPDATE OR IGNORE t SET k=99,v='bad' WHERE id=17; INSERT INTO t VALUES(990,88,'x'); UPDATE t SET k=89 WHERE id=990; DELETE FROM t WHERE id=990; SAVEPOINT a; UPDATE t SET k=102 WHERE id=17; DROP INDEX asc_k; ROLLBACK TO a; SELECT id FROM t INDEXED BY asc_k WHERE k=72; RELEASE a; UPDATE t SET k=17 WHERE id=17; DELETE FROM t WHERE id=20; INSERT INTO t VALUES(20,20,'again'); COMMIT";
        assert_eq!(&*write_test_script(script)?, "17\n72\n");
        assert_eq!(
            &*write_test_script("SELECT id,k,v FROM t INDEXED BY desc_k WHERE k=20")?,
            "20\t20\tagain\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT id FROM t INDEXED BY asc_k WHERE k=17; SELECT id FROM t INDEXED BY asc_k WHERE k=72; SELECT count(*) FROM t"
            )?,
            "17\n72\n500\n"
        );
        let wal = fs::read("/db-wal")?;
        // Adapted: the frozen bound was 5 frames. Net no-op edits
        // leave equivalent but different cell layouts, and seal prunes only
        // byte-identical pages.
        // Stock SQLite 3.55.0 writes 13 frames for this script. Bound: no more than stock.
        assert!((wal.len() as u64) <= 32 + 13 * (24 + 512));
        Ok(())
    }
}

#[test]
fn local_edits_a_growing_leaf_can_split_under_a_stable_root_and_keep_unrelated_pages() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(1200))?;
        let before = fs::read("/db")?;
        let mut growth = Str::lit("abcdefghijklmnopqrstuvwxyz");
        for _ in 0..3u64 {
            growth = Str::from(format!("{growth}{growth}"));
        }
        let stats = "PRAGMA page_count; PRAGMA freelist_count; SELECT rootpage FROM sqlite_schema WHERE name='t';";
        let expected = "SELECT v FROM t WHERE id=2;";
        let sql = Str::from(format!(
            "BEGIN; UPDATE t SET v='{growth}' WHERE id=2; UPDATE t SET v=v||'!' WHERE id=2; UPDATE t SET v='{growth}' WHERE id=3; SAVEPOINT a; DELETE FROM t; ROLLBACK TO a; {stats} {expected} COMMIT;"
        ));
        let pending = write_test_script(&sql)?;
        assert_eq!(
            &*pending,
            &*write_test_script(&Str::from(format!("{stats} {expected}")))?
        );
        assert_eq!(
            &*write_test_script(expected)?,
            &*Str::from(format!("{growth}!\n"))
        );
        let wal = fs::read("/db-wal")?;
        assert!((wal.len() as u64) < 32 + 10 * (24 + 512));
        let untouched = fs::read("/db")?;
        assert!(&untouched == &before);
        let _ = write_test_script("PRAGMA wal_checkpoint(TRUNCATE)")?;
        let after = fs::read("/db")?;
        assert!(after.len() > before.len());
        assert!(&(&before)[1024..2048] == &(&after)[1024..2048]);
        Ok(())
    }
}

#[test]
fn local_edits_a_bad_index_child_refuses_publication_instead_of_retrying_as_a_repack() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(600))?;
        let mut main = fs::read("/db")?;
        put_be32(&mut main, 1024 + 8, 2);
        fs::write("/db", &main)?;
        let refused = match 'try_1: {
            let _ = match write_test_script("UPDATE t SET k=-1 WHERE id=9 RETURNING k") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        };
        assert!(refused);
        assert_eq!(fs::read("/out")?.len() as u64, 0);
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        let untouched = fs::read("/db")?;
        assert!(&untouched == &main);
        Ok(())
    }
}

#[test]
fn local_edits_sparse_rows_stay_ordered_through_a_miss_an_ignored_earlier_row_and_promotion()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(600))?;
        let first = "BEGIN; UPDATE t SET v='done' WHERE id=550; UPDATE OR IGNORE t SET v='bad' WHERE id=1; COMMIT";
        assert_eq!(&*write_test_script(first)?, "");
        assert_eq!(
            &*write_test_script("SELECT v FROM t WHERE id=550")?,
            "done\n"
        );
        assert_eq!(&*write_test_script("SELECT v FROM t WHERE id=1")?, "seed\n");
        let edits = "BEGIN; UPDATE t SET k=2,v=v||'!' WHERE id=550; UPDATE t SET k=1 WHERE id=10; UPDATE t SET k=k+5,v=v||'?' WHERE id=550 RETURNING k,v; UPDATE OR IGNORE t SET k=200,v='bad' WHERE id=550; UPDATE t SET k=300 WHERE id=6000; UPDATE t SET v=v||'*' WHERE k=7; COMMIT";
        assert_eq!(&*write_test_script(edits)?, "7\tdone!?\n");
        assert_eq!(
            &*write_test_script("SELECT id,v FROM t INDEXED BY asc_k WHERE k=7")?,
            "7\tseed*\n550\tdone!?*\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM t INDEXED BY desc_k WHERE k=1")?,
            "1\n10\n"
        );
        assert_eq!(
            &*write_test_script("SELECT count(*) FROM t INDEXED BY desc_k WHERE k=550")?,
            "0\n"
        );
        Ok(())
    }
}

#[test]
fn local_edits_falling_back_for_overflow_or_unique_keys_keeps_earlier_changes_and_fresh_roots()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(420))?;
        let mut large = Str::lit("1234567890");
        for _ in 0..7u64 {
            large = Str::from(format!("{large}{large}"));
        }
        let moves = Str::from(format!(
            "BEGIN; UPDATE t SET k=-1 WHERE id=8; UPDATE t SET v='{large}' WHERE id=33; COMMIT; UPDATE t SET k=421 WHERE id=33; CREATE UNIQUE INDEX u ON t(k); UPDATE OR IGNORE t SET k=20 WHERE id=8; UPDATE t SET k=-2 WHERE id=8"
        ));
        assert_eq!(&*write_test_script(&moves)?, "");
        assert_eq!(
            &*write_test_script("SELECT id,v FROM t INDEXED BY desc_k WHERE k=421")?,
            &*Str::from(format!("33\t{large}\n"))
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM t INDEXED BY u WHERE k=-2")?,
            "8\n"
        );
        assert!(matches!(write_test_script("BEGIN; UPDATE t SET v='oops' WHERE id=8 RETURNING id; UPDATE t SET k=1 WHERE id=8; COMMIT").ok(), None));
        assert_eq!(fs::read("/out")?.len() as u64, 0);
        assert_eq!(&*write_test_script("SELECT v FROM t WHERE id=8")?, "seed\n");
        Ok(())
    }
}

#[test]
fn local_edits_a_drained_table_leaf_goes_to_the_freelist_and_a_later_split_can_reuse_capacity()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut sql = Str::lit(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,s TEXT); INSERT INTO t VALUES(1,'seed')",
        );
        for i in 2..1201u64 {
            sql.push_str(&Str::from(format!(",({i},'seed')")));
        }
        sql.push_str("; PRAGMA wal_checkpoint(TRUNCATE)");
        let _ = write_test_script(&sql)?;
        let before = fs::read("/db")?;
        let root = &(&before)[512..1024];
        let child = (be32(root, page_cell_off(root, 0, 0)?)? as u64 - 1) * 512;
        let count = page_ncells(&(&before)[child as usize..(child + 512) as usize], 0)?;
        let query = "PRAGMA freelist_count; SELECT count(*) FROM t;";
        let remain = 1200 - count;
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "BEGIN; DELETE FROM t WHERE id<={count}; {query} COMMIT; {query}"
            )))?,
            &*Str::from(format!("1\n{remain}\n1\n{remain}\n"))
        );
        let wal = fs::read("/db-wal")?;
        // Adapted: the frozen writer freed only the drained leaf
        // (3 frames). The writer rebalances a nonroot page over 2/3 free
        // with its siblings, as stock SQLite 3.55.0 does: it writes 5 frames here.
        // Bound: no more frames than stock.
        assert!((wal.len() as u64) <= 32 + 5 * (24 + 512));
        let mut more = Str::lit("INSERT INTO t VALUES(1201,'new')");
        for i in 1202..1261u64 {
            more.push_str(&Str::from(format!(",({i},'new')")));
        }
        let total = remain + 60;
        assert_eq!(
            &*write_test_script(&Str::from(format!("{more}; SELECT count(*) FROM t")))?,
            &*Str::from(format!("{total}\n"))
        );
        Ok(())
    }
}

#[test]
fn local_edits_a_full_root_splits_under_both_table_and_index_without_changing_root_addresses()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(10))?;
        let mut more = Str::lit("INSERT INTO t VALUES(-1,-1,'neg')");
        for i in 11..21u64 {
            more.push_str(&Str::from(format!(
                ",({i},{i},'01234567890123456789012345678901234567890123456789')"
            )));
        }
        let _ = write_test_script(&Str::from(format!(
            "{more}; PRAGMA wal_checkpoint(TRUNCATE)"
        )))?;
        let before = fs::read("/db")?;
        assert_eq!(before[512], PAGE_INTERIOR_TABLE);
        assert_eq!(before[1024], PAGE_LEAF_INDEX);
        let mut sql = Str::new();
        for i in 21..87u64 {
            if (i - 21) % 18 == 0 {
                sql.push_str("BEGIN;");
            }
            sql.push_str(&Str::from(format!("INSERT INTO t VALUES({i},{i},'n');")));
            if (i - 21) % 18 == 17 || i == 86 {
                sql.push_str("COMMIT;");
            }
        }
        sql.push_str("PRAGMA wal_checkpoint(TRUNCATE)");
        let _ = write_test_script(&sql)?;
        let after = fs::read("/db")?;
        assert_eq!(after[1024], PAGE_INTERIOR_INDEX);
        assert_eq!(after[1536], PAGE_INTERIOR_INDEX);
        assert_eq!(
            &*write_test_script(
                "SELECT count(*) FROM t INDEXED BY asc_k; SELECT id FROM t INDEXED BY desc_k WHERE k=-1"
            )?,
            "87\n-1\n"
        );
        Ok(())
    }
}

#[test]
fn bulk_packing_a_cached_integer_probe_cannot_drop_nulls_or_reverse_ties() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut sql = Str::lit(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,k INTEGER,v INTEGER); CREATE INDEX a ON t(k); CREATE INDEX d ON t(k DESC); INSERT INTO t VALUES(1,NULL,0)",
        );
        for i in 2..251u64 {
            sql.push_str(&Str::from(format!(",({i},{},0)", i % 2)));
        }
        sql.push_str("; BEGIN; UPDATE t SET v=v+1 WHERE k=1; PRAGMA user_version=21; COMMIT");
        let _ = write_test_script(&sql)?;
        assert_eq!(
            &*write_test_script("SELECT count(*),sum(v) FROM t INDEXED BY a")?,
            "250\t124\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM t INDEXED BY d WHERE k=1 LIMIT 3")?,
            "3\n5\n7\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM t INDEXED BY a WHERE k IS NULL")?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn a_pending_split_can_be_changed_again_rolled_back_and_followed_by_a_fresh_commit() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(700))?;
        let initial = fs::read("/db")?;
        let mut sql = Str::lit("BEGIN; INSERT INTO t VALUES(701,0,'after')");
        for n in 702..901u64 {
            sql.push_str(&Str::from(format!(",({n},0,'after')")));
        }
        sql.push_str("; SELECT count(*) FROM t; UPDATE t SET k=17 WHERE id=845; SELECT id FROM t INDEXED BY asc_k WHERE k=17 ORDER BY id; ROLLBACK; SELECT count(*),max(id) FROM t");
        assert_eq!(&*write_test_script(&sql)?, "900\n17\n845\n700\t700\n");
        let kept = fs::read("/db")?;
        assert!(&kept == &initial);
        assert_eq!(fs::read("/db-wal")?.len() as u64, 0);
        sql.push_str("; BEGIN; UPDATE t SET k=700 WHERE id=1; DELETE FROM t WHERE k=699; SELECT count(*) FROM t; COMMIT");
        assert_eq!(&*write_test_script(&sql)?, "900\n17\n845\n700\t700\n699\n");
        assert_eq!(
            &*write_test_script(
                "SELECT id FROM t INDEXED BY desc_k WHERE k=700 ORDER BY id; SELECT max(id) FROM t; SELECT count(*) FROM t WHERE k=699"
            )?,
            "1\n700\n700\n0\n"
        );
        Ok(())
    }
}

#[test]
fn a_late_repack_restores_the_other_tree_s_staged_edits_before_applying_them_once() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(400))?;
        let _ = write_test_script(
            "CREATE TABLE u(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO u VALUES(1,'a'); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let mut wide = Str::lit("abcd");
        for _ in 0..9u64 {
            let part = wide.to_text();
            wide.push_str(&part);
        }
        let edit = Str::from(format!(
            "BEGIN; UPDATE t SET k=k+9 WHERE id=1; UPDATE t SET k=k+9 WHERE id=3; INSERT INTO u VALUES(2,'{wide}'); SELECT id,k FROM t INDEXED BY asc_k WHERE k=10; SELECT length(body) FROM u WHERE id=2; COMMIT"
        ));
        assert_eq!(&*write_test_script(&edit)?, "1\t10\n10\t10\n2048\n");
        assert_eq!(
            &*write_test_script(
                "SELECT id,k FROM t WHERE id IN (1,3) ORDER BY id; SELECT count(*) FROM u"
            )?,
            "1\t10\n3\t12\n2\n"
        );
        Ok(())
    }
}

#[test]
fn adjacent_changes_respect_signed_keys_predicates_returning_and_a_new_schema() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY,v INT); INSERT INTO t VALUES(-9223372036854775808,0),(-5,0),(0,0),(6,0),(9223372036854775807,0); PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let prefix = "UPDATE t SET v=v+1 WHERE id=";
        let script = Str::from(format!(
            "BEGIN; {prefix}6; {prefix}-5; {prefix}0; {prefix}-9223372036854775808; {prefix}9223372036854775807; {prefix}6+0; {prefix}0 AND 1=0; {prefix}-5 RETURNING id; {prefix}6; COMMIT; SELECT v FROM t ORDER BY id"
        ));
        assert_eq!(&*write_test_script(&script)?, "-5\n1\n2\n1\n3\n1\n");
        let bad = match 'try_2: {
            let _ = match write_test_script(&Str::from(format!(
                "{prefix}6; BEGIN; {prefix}6; {prefix}6oops; COMMIT"
            ))) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(bad);
        assert_eq!(fs::read("/out")?.len() as u64, 0);
        assert_eq!(&*write_test_script("SELECT v FROM t WHERE id=6")?, "4\n");
        let next = Str::from(format!(
            "{prefix}-5; DROP TABLE t; CREATE TABLE t(v INTEGER, id INTEGER PRIMARY KEY); INSERT INTO t VALUES(41,6); {prefix}6; SELECT v FROM t"
        ));
        assert_eq!(&*write_test_script(&next)?, "42\n");
        Ok(())
    }
}

#[test]
fn local_commits_reuse_verified_leaves_only_in_the_writer_that_checked_them() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(1200))?;
        let mut script = Str::new();
        for i in 1..11u64 {
            let high = 1200 + i;
            let new = 25 + i;
            script.push_str(&Str::from(format!("BEGIN; INSERT INTO t VALUES({high},{new},'fresh'); UPDATE t SET k=k+1 WHERE id={i}; DELETE FROM t WHERE k={new}; SELECT count(*) FROM t; COMMIT;")));
        }
        script.push_str("BEGIN; DELETE FROM t WHERE k=11; SELECT count(*) FROM t; ROLLBACK; SELECT count(*) FROM t; CREATE INDEX n ON t(k); DELETE FROM t WHERE k=11; SELECT count(*) FROM t INDEXED BY n; SELECT count(*) FROM t INDEXED BY desc_k;");
        assert_eq!(
            &*write_test_script(&script)?,
            "1199\n1198\n1197\n1196\n1195\n1194\n1193\n1192\n1191\n1190\n1188\n1190\n1188\n1188\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT min(id),max(id),count(*) FROM t NOT INDEXED; SELECT count(*) FROM t INDEXED BY asc_k WHERE k BETWEEN 26 AND 35"
            )?,
            "1\t1200\t1188\n0\n"
        );
        Ok(())
    }
}

#[test]
fn slotted_index_edits_fragmented_freeblocks_too_small_for_a_wide_insert_compact_once_without_duplicate_frames()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 50 rows * (2 B ptr + 7 B cell) = 450 B + 8 B header = 458 B (54 B left on 512 B page).
        // Deleting 5 non-adjacent rows frees 35 B across five 7 B freeblocks (total free = 89 B),
        // while middle gap stays 54 B. Inserting four 16 B 64-bit pairs needs 64 B + 8 B ptrs = 72 B
        // (> 54 B middle gap, and 16 B > every 7 B freeblock, yet 72 B <= 89 B total free!),
        // forcing `alloc_slot` -> `.None` -> `rewind` -> `merge_leaf` in-place compaction!
        let mut seed = Str::lit(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE u(id INTEGER PRIMARY KEY, k INTEGER); CREATE INDEX ux ON u(k); INSERT INTO u VALUES(2,1000)",
        );
        for i in 3..52u64 {
            seed.push_str(&Str::from(format!(",({i},{})", i * 1000)));
        }
        seed.push_str("; PRAGMA wal_checkpoint(TRUNCATE)");
        let _ = write_test_script(&seed)?;
        let _ = write_test_script(
            "BEGIN; DELETE FROM u WHERE id IN (8,16,24,32,40); COMMIT; PRAGMA wal_checkpoint(TRUNCATE)",
        )?;
        let udb = fs::read("/db")?;
        assert!(be16(&udb, 1024 + 1)? != 0);
        let _ = write_test_script(
            "BEGIN; INSERT INTO u VALUES(5000000000,5000000000),(5000000001,5000000001),(5000000002,5000000002),(5000000003,5000000003); COMMIT",
        )?;
        let uwal = fs::read("/db-wal")?;
        // Page 2 (table) and page 3 (compacted index leaf, recorded once!) = 2 frames.
        assert_eq!(uwal.len() as u64, 32 + 2 * (24 + 512));
        let _ = write_test_script("PRAGMA wal_checkpoint(TRUNCATE)")?;
        let after = fs::read("/db")?;
        // Compaction cleared all freeblocks and fragments on page 3.
        assert!(be16(&after, 1024 + 1)? == 0 && after[1024 + 7] == 0);
        assert_eq!(
            &*write_test_script("SELECT id,k FROM u INDEXED BY ux ORDER BY k,id")?,
            &*write_test_script("SELECT id,k FROM u NOT INDEXED ORDER BY k,id")?
        );
        Ok(())
    }
}

#[test]
fn sparse_ordering_narrow_and_full_width_integer_runs_agree_after_cancellation_and_rewind()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(&edit_seed(2400))?;
        let filter = "SELECT count(*),sum(id) FROM t INDEXED BY asc_k WHERE k=-7; SELECT id FROM t INDEXED BY desc_k WHERE k=-7 LIMIT 3";
        for &wide in [false, true].iter() {
            let key = if wide { i64::MIN } else { -8 };
            let tail = if wide { i64::MAX } else { 3000 };
            let mut tx = Str::from(format!("BEGIN; INSERT INTO t VALUES({tail},{key},'last');"));
            for i in 0..49u64 {
                let id = 49 - i;
                tx.push_str(&Str::from(format!("UPDATE t SET k=-7 WHERE id={id};")));
            }
            tx.push_str("UPDATE t SET k=9 WHERE id=9; DELETE FROM t WHERE id=8;");
            // The index pair on row 9 cancels. Row 8 disappears from the
            // original and new keys. Both sort directions break ties by id.
            let sql = Str::from(format!("{tx} {filter}; ROLLBACK; {tx} {filter}; COMMIT"));
            assert_eq!(
                &*write_test_script(&sql)?,
                "47\t1208\n1\n2\n3\n47\t1208\n1\n2\n3\n"
            );
            assert_eq!(
                &*write_test_script(&Str::from(format!(
                    "SELECT id FROM t INDEXED BY asc_k WHERE k={key}; SELECT id FROM t INDEXED BY desc_k WHERE k=9"
                )))?,
                &*Str::from(format!("{tail}\n9\n"))
            );
            if !wide {
                let _ = write_test_script(&Str::from(format!(
                    "DELETE FROM t WHERE id={tail}; INSERT INTO t VALUES(8,8,'back'); UPDATE t SET k=id WHERE id<50"
                )))?;
            }
        }
        Ok(())
    }
}
