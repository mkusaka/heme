use super::*;

// Targeted acceptance tests for VACUUM fast table-leaf packing,
// sequential read window, bulk preimage reads, and deferred shrink truncation.
pub fn w8_finish(st: Statement, db: &mut Database) -> Result<(), Error> {
    match Statement::finish(st, db) {
        StatementEnd::Closed => Ok(()),
        StatementEnd::Failed(e) => Err(e),
        StatementEnd::WrongOwner(still) => {
            release_statement(still);
            Err(Error::Usage)
        }
    }
}

#[test]
fn vacuum_fragmented_multi_level_table_tiny_cells_empty_table_and_overflow_shrink_cleanly_in_delete_and_wal()
-> TestResult {
    for &mode in ["DELETE", "WAL"].iter() {
        {
            let _fs = MemRoot::new();

            let path = format!("/w8-frag-{mode}");
            let db = Database::open_writer(&path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&format!("PRAGMA page_size=512; PRAGMA journal_mode={mode}; CREATE TABLE empty_t(id INTEGER PRIMARY KEY, x INT); CREATE TABLE tiny(id INTEGER PRIMARY KEY); CREATE TABLE big(id INTEGER PRIMARY KEY, k INT, body TEXT); CREATE INDEX big_k ON big(k);"))?;
            let _ = db.exec("BEGIN")?;
            for i in 1i64..25 {
                let _ = db.exec(&format!("INSERT INTO tiny VALUES({i})"))?;
            }
            for i in 1i64..601 {
                if i == 17 || i == 251 || i == 599 {
                    let _ = db.exec(&format!(
                        "INSERT INTO big VALUES({i}, {}, hex(zeroblob(600)))",
                        i % 19
                    ))?;
                } else {
                    let _ = db.exec(&format!(
                        "INSERT INTO big VALUES({i}, {}, 'pad-{i}-0123456789abcdef0123456789')",
                        i % 19
                    ))?;
                }
            }
            let _ = db.exec("COMMIT; DELETE FROM big WHERE id % 2 = 0;")?;
            let before_pages = wr_pragma(db, "PRAGMA page_count")?;
            let want_sum = rs_query_int(db, "SELECT sum(id) FROM big")?;
            let want_cnt = rs_query_int(db, "SELECT count(*) FROM big")?;
            let want_idx =
                rs_query_int(db, "SELECT count(*) FROM big INDEXED BY big_k WHERE k = 7")?;
            let _ = db.exec("VACUUM MAIN")?;
            assert_eq!(db.session.pager.io.batch.capacity() as u64, 0);
            assert_eq!(wr_pragma(db, "PRAGMA freelist_count")?, 0);
            let after_pages = wr_pragma(db, "PRAGMA page_count")?;
            assert!(after_pages < before_pages);
            assert_eq!(rs_query_int(db, "SELECT count(*) FROM empty_t")?, 0);
            assert_eq!(rs_query_int(db, "SELECT count(*) FROM tiny")?, 24);
            assert_eq!(rs_query_int(db, "SELECT count(*) FROM big")?, want_cnt);
            assert_eq!(rs_query_int(db, "SELECT sum(id) FROM big")?, want_sum);
            assert_eq!(
                rs_query_int(db, "SELECT count(*) FROM big INDEXED BY big_k WHERE k = 7")?,
                want_idx
            );
            assert_eq!(
                rs_query_int(db, "SELECT length(body) FROM big WHERE id = 17")?,
                1200
            );
            assert_eq!(
                rs_query_int(db, "SELECT length(body) FROM big WHERE id = 251")?,
                1200
            );
            assert_eq!(
                rs_query_int(db, "SELECT length(body) FROM big WHERE id = 599")?,
                1200
            );
            assert!(!lp_exists(&format!("{path}-journal"))?);
            if mode == "DELETE" {
                let raw = lp_read(&path)?;
                assert_eq!(raw.len() as u64, after_pages as u64 * 512);
            }
        }
    }
    Ok(())
}

pub fn w8_tail_u64(line: &str) -> u64 {
    let mut sp = line.len() as u64;
    while sp > 0 && line.as_bytes()[(sp - 1) as usize] != b' ' {
        sp -= 1;
    }
    let mut v = 0u64;
    let mut i = sp;
    while i < line.len() as u64 {
        let c = line.as_bytes()[i as usize];
        if c < b'0' || c > b'9' {
            return 0;
        }
        v = v * 10 + (c - 48) as u64;
        i += 1;
    }
    v
}

#[test]
fn vacuum_deferred_shrink_skips_untouched_tail_in_journal_keeps_sync_order_and_recovers_trailing_bytes()
-> TestResult {
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let mut old_pages = 0i64;
            let mut new_pages = 0i64;
            {
                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("PRAGMA page_size=4096; PRAGMA synchronous=FULL; CREATE TABLE t(id INTEGER PRIMARY KEY, pad TEXT);")?;
                let _ = db.exec("BEGIN")?;
                // Grow past several 64 KiB sectors (16 pages/sector) so shrinking leaves untouched tail sectors.
                for i in 1i64..2001 {
                    let _ = db.exec(&format!("INSERT INTO t VALUES({i}, 'xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx')"))?;
                }
                let _ = db.exec("COMMIT; DELETE FROM t WHERE id > 50;")?;
                old_pages = wr_pragma(db, "PRAGMA page_count")?;
                assert!(old_pages > 32);
                let start = trace_lines()?.len() as u64;
                let _ = db.exec("VACUUM MAIN")?;
                let ev = lp_events(
                    start,
                    &[
                        "/db".to_string(),
                        "/db-journal".to_string(),
                        "/".to_string(),
                    ],
                )?;
                let mut syncs = 0u64;
                let mut j_bytes = 0u64;
                let mut rm_at = ev.len() as u64;
                let mut tr_at = 0u64;
                for i in 0..ev.len() as u64 {
                    let line = &ev[i as usize];
                    if line.starts_with("sync ") {
                        syncs += 1;
                    }
                    if line.starts_with("write /db-journal ") && line != "write /db-journal 0 1" {
                        j_bytes += w8_tail_u64(line);
                    }
                    if line == "remove /db-journal" {
                        rm_at = i;
                    }
                    if line.starts_with("trunc /db ") {
                        tr_at = i;
                    }
                }
                assert_eq!(syncs, 5);
                assert!(rm_at < ev.len() as u64 && tr_at > rm_at);
                // Header (64 KiB) + one 64 KiB sector (16 * 4104 = 65664) << full old_pages * 4104.
                assert!(j_bytes > 65_536 && j_bytes <= 65_536 + 16 * 4104);
                new_pages = wr_pragma(db, "PRAGMA page_count")?;
                assert!(new_pages < 16);
            }
            // Simulate power loss between journal unlink and deferred shrink truncate:
            // extend main back to old_pages * 4096 while header still names new_pages.
            {
                let fd = fs::open("/db", OpenHow::ReadWrite).map_err(|_| Error::Io)?;
                let _fd_guard = Scoped::new(fd, close_quiet);
                fs::truncate(fd, old_pages as u64 * 4096).map_err(|_| Error::Io)?;
            }
            let r = Database::open_writer("/db", "/")?;
            let mut r_scope = Scoped::new(r, Database::close);
            let r = &mut *r_scope;
            assert_eq!(wr_pragma(r, "PRAGMA page_count")?, new_pages);
            assert_eq!(rs_query_int(r, "SELECT count(*) FROM t")?, 50);
            assert_eq!(rs_query_int(r, "SELECT sum(id) FROM t")?, 1275);
            // Next commit cleanly reclaims the leftover trailing bytes.
            let _ = r.exec("INSERT INTO t VALUES(51, 'tail-reclaim')")?;
            assert_eq!(rs_query_int(r, "SELECT count(*) FROM t")?, 51);
            assert_eq!(
                lp_read("/db")?.len() as u64,
                wr_pragma(r, "PRAGMA page_count")? as u64 * 4096
            );
            Ok(())
        }
    }
}

#[test]
fn vacuum_simfs_eio_at_crash_at_every_write_sync_unlink_truncate_leaves_old_or_new_rows_intact()
-> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    let seeded = {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size=512; CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v INT, pad TEXT); CREATE INDEX tv ON t(v);")?;
            let _ = db.exec("BEGIN")?;
            for i in 1i64..401 {
                if i == 120 {
                    let _ = db.exec(&format!(
                        "INSERT INTO t(v, pad) VALUES({i}, hex(zeroblob(400)))"
                    ))?;
                } else {
                    let _ = db.exec(&format!(
                        "INSERT INTO t(v, pad) VALUES({}, 'row-{i}-padding-0123456789')",
                        i % 23
                    ))?;
                }
            }
            let _ = db.exec("COMMIT; DELETE FROM t WHERE id > 80;")?;
        }
        fs::read("/db")?
    };
    let mut finished = false;
    let mut failed = 0u64;
    for cut in 2..200u64 {
        if finished {
            break;
        }
        {
            let _layer_0 = provide(&DISK, SimDisk::provide());

            let done = {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                lp_seed("/db", &seeded)?;
                let mut db = Database::open_writer("/db", "/")?;
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at: cut,
                        space: 0,
                        eintr_mask: 0,
                        read_eio_at: 0,
                        meta_eio_at: 0,
                        short_write_at: 0,
                        drop_dirty_on_sync_eio: false,
                        ordered_volatile: false,
                        subsector_tear: false,
                    });
                    got
                };
                let ran = db.exec("VACUUM MAIN");
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at: 0,
                        space: 0,
                        eintr_mask: 0,
                        read_eio_at: 0,
                        meta_eio_at: 0,
                        short_write_at: 0,
                        drop_dirty_on_sync_eio: false,
                        ordered_volatile: false,
                        subsector_tear: false,
                    });
                    got
                };
                Database::close(db);
                matches!(ran, Ok(_))
            };
            if !done {
                failed += 1;
            }
            finished = done;
            {
                let got = service(&DISK).crash(cut);
                got
            };
            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                let q = Database::open_writer("/db", "/")?;
                let mut q_scope = Scoped::new(q, Database::close);
                let q = &mut *q_scope;
                assert_eq!(rs_query_int(q, "SELECT count(*) FROM t")?, 80);
                assert_eq!(rs_query_int(q, "SELECT sum(id) FROM t")?, 3240);
                assert_eq!(
                    rs_query_int(q, "SELECT seq FROM sqlite_sequence WHERE name='t'")?,
                    400
                );
                let _ = q.exec("INSERT INTO t(v, pad) VALUES(1, 'ok')")?;
                assert_eq!(rs_query_int(q, "SELECT count(*) FROM t")?, 81);
                assert_eq!(rs_query_int(q, "SELECT max(id) FROM t")?, 401);
                assert!(!fs::exists("/db-journal")?);
            }
        }
    }
    assert!(finished && failed > 5);
    Ok(())
}

#[test]
fn vacuum_is_blocked_by_an_active_reader_and_preserves_sqlite_sequence_user_version_indexes()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/w8-meta", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=1024; PRAGMA user_version=777; PRAGMA application_id=12345; CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, k INT, name TEXT); CREATE UNIQUE INDEX tk ON t(k);")?;
        let _ = db.exec("BEGIN")?;
        for i in 1i64..121 {
            let _ = db.exec(&format!(
                "INSERT INTO t(k, name) VALUES({i}, 'item-{i}-padding-0123456789')"
            ))?;
        }
        let _ = db.exec("COMMIT; DELETE FROM t WHERE id > 40;")?;
        let before_pages = wr_pragma(db, "PRAGMA page_count")?;
        let mut sel = db.prepare("SELECT id FROM t ORDER BY id")?;
        let run: Result<(), Error> = 'try_1: {
            assert!(
                (match sel.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == StepResult::Row
            );
            assert!(matches!(db.exec("VACUUM MAIN"), Err(Error::Busy)));
            assert_eq!(page_count(&db.session.pager) as i64, before_pages);
            let mut seen = 1i64;
            while (match sel.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }) == StepResult::Row
            {
                seen += 1;
            }
            assert_eq!(seen, 40);
            Ok(())
        };
        let fin = w8_finish(sel, db);
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = fin {
            return Err(e.into());
        }
        assert_eq!(wr_pragma(db, "PRAGMA page_count")?, before_pages);
        let _ = db.exec("VACUUM MAIN")?;
        assert!(wr_pragma(db, "PRAGMA page_count")? < before_pages);
        assert_eq!(wr_pragma(db, "PRAGMA freelist_count")?, 0);
        assert_eq!(wr_pragma(db, "PRAGMA user_version")?, 777);
        assert_eq!(wr_pragma(db, "PRAGMA application_id")?, 12345);
        assert_eq!(
            rs_query_int(db, "SELECT seq FROM sqlite_sequence WHERE name='t'")?,
            120
        );
        assert_eq!(
            rs_query_int(
                db,
                "SELECT count(*) FROM t INDEXED BY tk WHERE k BETWEEN 10 AND 20"
            )?,
            11
        );
        let _ = db.exec("INSERT INTO t(k, name) VALUES(999, 'next')")?;
        assert_eq!(rs_query_int(db, "SELECT max(id) FROM t")?, 121);
        Ok(())
    }
}

#[test]
fn in_memory_commit_rollback_and_vacuum_cleanup() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE w(id INTEGER PRIMARY KEY, v INT, pad TEXT);")?;
        let _ = db.exec("BEGIN")?;
        for i in 1i64..501 {
            let _ = db.exec(&format!(
                "INSERT INTO w VALUES({i}, {}, 'mem-pad-{i}-0123456789')",
                i * 3
            ))?;
        }
        let _ = db.exec("COMMIT")?;
        assert_eq!(rs_query_int(db, "SELECT count(*) FROM w")?, 500);
        assert_eq!(rs_query_int(db, "SELECT sum(v) FROM w")?, 375750);
        let _ = db.exec("BEGIN; DELETE FROM w WHERE id <= 250; ROLLBACK;")?;
        assert_eq!(rs_query_int(db, "SELECT count(*) FROM w")?, 500);
        let _ = db.exec("DELETE FROM w WHERE id % 2 = 0;")?;
        let _ = db.exec("VACUUM MAIN")?;
        assert_eq!(rs_query_int(db, "SELECT count(*) FROM w")?, 250);
        assert_eq!(wr_pragma(db, "PRAGMA freelist_count")?, 0);
        Ok(())
    }
}

#[test]
fn uj_record_run_bulk_preimage_read_handles_non_resident_bands_with_partial_pool() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/w8-small", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512; PRAGMA cache_size=24; CREATE TABLE t(id INTEGER PRIMARY KEY, pad TEXT);")?;
        let _ = db.exec("BEGIN")?;
        for i in 1i64..301 {
            let _ = db.exec(&format!(
                "INSERT INTO t VALUES({i}, 'small-pool-{i}-0123456789abcdef')"
            ))?;
        }
        let _ = db.exec("COMMIT; DELETE FROM t WHERE id % 4 != 0;")?;
        let _ = db.exec("PRAGMA synchronous=EXTRA; VACUUM MAIN;")?;
        assert_eq!(wr_pragma(db, "PRAGMA freelist_count")?, 0);
        assert_eq!(rs_query_int(db, "SELECT count(*) FROM t")?, 75);
        assert_eq!(rs_query_int(db, "SELECT sum(id) FROM t")?, 11400);
        Ok(())
    }
}

#[test]
fn vacuum_normal_shrink_retains_tail_preimages_when_crash_keeps_journal_entry_and_truncated_main()
-> TestResult {
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let mut old_pages = 0i64;
            let mut new_pages = 0i64;
            {
                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("PRAGMA page_size=4096; PRAGMA synchronous=NORMAL; CREATE TABLE t(id INTEGER PRIMARY KEY, pad TEXT);")?;
                let _ = db.exec("BEGIN")?;
                for i in 1i64..2001 {
                    let _ = db.exec(&format!("INSERT INTO t VALUES({i}, 'xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx')"))?;
                }
                let _ = db.exec("COMMIT; DELETE FROM t WHERE id > 50;")?;
                old_pages = wr_pragma(db, "PRAGMA page_count")?;
                assert!(old_pages > 32);
                let start = trace_lines()?.len() as u64;
                let _ = db.exec("VACUUM MAIN")?;
                let ev = lp_events(
                    start,
                    &[
                        "/db".to_string(),
                        "/db-journal".to_string(),
                        "/".to_string(),
                    ],
                )?;
                let mut syncs = 0u64;
                for line in ev.iter() {
                    if line.starts_with("sync ") {
                        syncs += 1;
                    }
                }
                assert_eq!(syncs, 3);
                new_pages = wr_pragma(db, "PRAGMA page_count")?;
                assert!(new_pages < 16);
            }
            // Drop unlanded directory updates for both default roots (0, 0) so
            // the unlinked journal entry survives, and persist the deferred
            // truncate of main (1).
            let mut tape = Tape::replaying_strict(&[0, 0, 1]);
            {
                let got = service(&DISK).crash_from(&mut tape);
                got
            };
            assert!(lp_exists("/db-journal")?);
            assert_eq!(fs::stat("/db")?.len, new_pages as u64 * 4096);
            let r = Database::open_writer("/db", "/")?;
            let mut r_scope = Scoped::new(r, Database::close);
            let r = &mut *r_scope;
            assert_eq!(wr_pragma(r, "PRAGMA page_count")?, old_pages);
            assert_eq!(rs_query_int(r, "SELECT count(*) FROM t")?, 50);
            assert_eq!(rs_query_int(r, "SELECT sum(id) FROM t")?, 1275);
            assert!(wr_text(r, "PRAGMA integrity_check", "ok")?);
            let _ = r.exec("INSERT INTO t VALUES(51, 'after-crash')")?;
            assert_eq!(rs_query_int(r, "SELECT count(*) FROM t")?, 51);
            assert!(!lp_exists("/db-journal")?);
            Ok(())
        }
    }
}

#[test]
fn vacuum_bulk_direct_reads_return_resourcelimit_instead_of_overflowing_bytes_read() -> TestResult {
    {
        let _fs = MemRoot::new();

        let image = lp_pages(4096, 4)?;
        lp_seed("/w8-ovf", &image)?;
        let p = lp_open("/w8-ovf", "/", 32)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let ceiling = u64::MAX - 4095;
        let mut buf = Bytes::new();
        p.bytes_read = ceiling;
        assert!(matches!(
            bk_warm_main(p, 4, &mut buf),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(p.bytes_read, ceiling);
        let mut win = bk_win_new(p, 4);
        assert!(win.enabled);
        win.last_miss = 1;
        assert!(matches!(
            bk_win_fetch(p, PageId { raw: 2 }, &mut win),
            Err(Error::ResourceLimit)
        ));
        assert!(p.bytes_read == ceiling && win.count == 0);
        p.bytes_read = 0;
        let touch: Vec<u32> = vec![2];
        let batch = uj_seal_pages(p, &touch)?;
        p.bytes_read = ceiling;
        let armed = arm_undo(p, &batch, SyncPolicy::Full);
        abort_sealed(p, batch);
        assert!(matches!(armed, Err(Error::ResourceLimit)));
        assert_eq!(p.bytes_read, ceiling);
        Ok(())
    }
}
