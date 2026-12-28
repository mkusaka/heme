use super::*;

#[test]
fn wal_restart_repeated_passive_and_full_checkpoints_bound_the_log_across_writers() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        let peer = Database::open_writer("/db", "/")?;
        let mut peer_scope = Scoped::new(peer, Database::close);
        let peer = &mut *peer_scope;
        let _ = writer.exec("PRAGMA wal_autocheckpoint=0")?;
        let update = "UPDATE t SET v=v+1 WHERE k=1";
        let _ = writer.exec(&Str::from(format!(
            "PRAGMA wal_checkpoint(TRUNCATE); {update}"
        )))?;
        let first = wc_read("/db-wal")?;
        let mut old = parse_wal_header(&first)?;
        let frames = wal_pages(&writer.session.pager);
        assert!(frames > 0);
        for &mode in ["PASSIVE", "FULL", "PASSIVE", "FULL"].iter() {
            let (busy, log, installed) =
                wc_checkpoint(peer, &Str::from(format!("PRAGMA wal_checkpoint({mode})")))?;
            assert!(busy == 0 && log == frames as i64 && installed == log);
            let _ = writer.exec("BEGIN; UPDATE t SET v=-1; ROLLBACK")?;
            assert!(parse_wal_header(&wc_read("/db-wal")?)? == old);
            let _ = writer.exec(update)?;
            let bytes = wc_read("/db-wal")?;
            let now = parse_wal_header(&bytes)?;
            assert_eq!(now.salt1, old.salt1.wrapping_add(1));
            assert_eq!(now.checkpoint_seq, old.checkpoint_seq.wrapping_add(1));
            assert_eq!(bytes.len() as u64, first.len() as u64);
            let shm = wc_read("/db-shm")?;
            let index = inspect_index(&shm)?;
            assert!(
                index.end as u64 == frames && index.salt1 == now.salt1 && index.salt2 == now.salt2
            );
            assert_eq!(le32(&shm, GUARD_SHM_BACKFILL)?, 0);
            assert_eq!(le32(&shm, GUARD_SHM_ATTEMPTED)?, 0);
            old = now;
        }
        assert_eq!(wc_int(peer, "SELECT sum(v) FROM t")?, 5);
        Ok(())
    }
}

#[test]
fn wal_restart_a_reader_at_the_backfilled_end_still_pins_the_generation() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        let reader = Database::open_writer("/db", "/")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let _ = writer.exec("PRAGMA wal_autocheckpoint=0; UPDATE t SET v=1 WHERE k=1")?;
        let _ = reader.exec("BEGIN")?;
        let query = "SELECT sum(v) FROM t";
        assert_eq!(wc_int(reader, query)?, 1);
        let cp = "PRAGMA wal_checkpoint(PASSIVE)";
        let (busy, log, installed) = wc_checkpoint(writer, cp)?;
        assert!(busy == 0 && installed == log && log > 0);
        let before = wc_read("/db-wal")?;
        let update = "UPDATE t SET v=v+1 WHERE k=1";
        let _ = writer.exec(update)?;
        assert!(ww_file_is("/db-wal", 0, &before)?);
        let (_, end, partial) = wc_checkpoint(writer, cp)?;
        assert!(partial == log && end > log);
        assert_eq!(wc_int(reader, query)?, 1);
        let _ = reader.exec("ROLLBACK")?;
        let _ = writer.exec(update)?;
        assert!(wal_pages(&writer.session.pager) > end as u64);
        let _ = writer.exec(&Str::from(format!("{cp}; {update}")))?;
        assert!(wal_pages(&writer.session.pager) < end as u64);
        assert_eq!(wc_int(reader, query)?, 4);
        Ok(())
    }
}

#[test]
fn wal_restart_a_busy_checkpoint_lock_allows_an_immediate_append() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA busy_timeout=5000; PRAGMA wal_autocheckpoint=0")?;
        let (_, log, installed) = wc_checkpoint(db, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(log > 0 && installed == log);
        let before = wc_read("/db-wal")?;
        let shm = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _shm_guard = Scoped::new(shm, close_quiet);
        assert!(guard_try_lock(
            shm,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_CKPT_LOCK,
                len: 1
            }
        )?);
        let start = now_ns();
        let _ = db.exec("UPDATE t SET v=1 WHERE k=1")?;
        assert!(now_ns() - start < 1_000_000_000);
        assert!(wal_pages(&db.session.pager) > log as u64);
        assert!(ww_file_is("/db-wal", 0, &before)?);
        Ok(())
    }
}

#[test]
fn wal_restart_a_slot_zero_reader_permits_restart_but_blocks_truncation() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA wal_autocheckpoint=0")?;
        let (_, log, installed) = wc_checkpoint(db, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(log > 0 && installed == log);
        let before = parse_wal_header(&wc_read("/db-wal")?)?;
        let shm = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _shm_guard = Scoped::new(shm, close_quiet);
        assert!(guard_try_lock(
            shm,
            FlockMode::RangeShared {
                start: GUARD_WAL_READ_LOCK,
                len: 1
            }
        )?);
        assert!(!try_truncate_after_passive(&mut db.session.pager)?);
        let _ = db.exec("UPDATE t SET v=1 WHERE k=1")?;
        let after = parse_wal_header(&wc_read("/db-wal")?)?;
        assert_eq!(after.salt1, before.salt1.wrapping_add(1));
        assert!(wal_pages(&db.session.pager) < log as u64);
        Ok(())
    }
}

/// A peer with synchronous=OFF can publish nBackfill while main is volatile.
pub fn publish_volatile_backfill(p: &mut Pager) -> Result<u32, Error> {
    let log = ww_log(p)?;
    assert!(matches!(log.handoff, Handoff::Adopted));
    let Some(gen_) = log.generation else {
        return Err(Error::Corrupt);
    };
    let frames = log.committed.frames;
    assert!(frames > 0);
    let mut buf = Bytes::new();
    ww_backfill_safe(p, log, gen_, 0, frames, &mut buf)?;
    write_shm_u32(p, GUARD_SHM_BACKFILL, frames)?;
    Ok(gen_.header.salt1)
}

#[test]
fn wal_restart_an_adopted_writer_drains_a_foreign_backfill_before_retiring_the_log() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    for &prefix in [
        "",
        "PRAGMA wal_checkpoint(RESTART);",
        "PRAGMA wal_checkpoint(TRUNCATE);",
    ]
    .iter()
    {
        {
            let _layer_0 = heme_rt::sim::SimDisk::provide();
            let _layer_1 = heme_rt::sys::SimFs::provide();

            wc_seed("/db", "/")?;
            {
                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(
                    "PRAGMA synchronous=FULL; PRAGMA fullfsync=ON; PRAGMA wal_autocheckpoint=0",
                )?;
                let _ = db.exec("CREATE TABLE other(v INT); PRAGMA wal_checkpoint(TRUNCATE); UPDATE t SET v=7 WHERE k=1")?;
                let salt = publish_volatile_backfill(&mut db.session.pager)?;
                // Write a different page so the new WAL cannot repair a lost backfill.
                let _ = db.exec(&Str::from(format!("{prefix} INSERT INTO other VALUES(9)")))?;
                let after = parse_wal_header(&wc_read("/db-wal")?)?;
                assert_eq!(after.salt1, salt.wrapping_add(1));
            }
            dr_crash_drop_all();
            let reopened = Database::open("/db")?;
            let mut reopened_scope = Scoped::new(reopened, Database::close);
            let reopened = &mut *reopened_scope;
            assert_eq!(wc_int(reopened, "SELECT v FROM t WHERE k=1")?, 7);
            assert_eq!(wc_int(reopened, "SELECT v FROM other")?, 9);
            assert!(wc_integrity_ok(reopened)?);
        }
    }
    Ok(())
}

#[test]
fn wal_restart_exclusive_checkpoint_re_copies_volatile_peer_backfill_after_sync_eio() -> TestResult
{
    if !shared_wal_supported() {
        return Ok(());
    }
    let mut saw_eio = false;
    let mut saw_main_sync_eio = false;
    let mut saw_ok = false;
    for k in 1u64..12 {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());
            let _layer_1 = heme_rt::sys::SimFs::provide();

            wc_seed("/db", "/")?;
            {
                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("PRAGMA synchronous=FULL; PRAGMA fullfsync=ON; PRAGMA wal_autocheckpoint=0; PRAGMA wal_checkpoint(TRUNCATE); UPDATE t SET v=7 WHERE k=1")?;
                let _ = publish_volatile_backfill(&mut db.session.pager)?;
                // Shared FULL records installed=.Through with restart=.Continuing without draining main.
                let _ = db.exec("PRAGMA wal_checkpoint(FULL); PRAGMA locking_mode=EXCLUSIVE")?;
                let Base::Wal(before) = db.session.pager.snap.base else {
                    return Err(Error::Corrupt.into());
                };
                assert!(
                    matches!(before.installed, Install::Through(..))
                        && matches!(before.restart, Restart::Continuing)
                );
                let t0 = trace_lines()?.len() as u64;
                {
                    let got = disk::faults(SimFsFaults {
                        eio_at: k,
                        space: 0,
                        drop_dirty_on_sync_eio: true,
                        eintr_mask: 0,
                        read_eio_at: 0,
                        meta_eio_at: 0,
                        short_write_at: 0,
                        ordered_volatile: false,
                        subsector_tear: false,
                    });
                    got
                };
                let res = db.exec("PRAGMA wal_checkpoint(PASSIVE)");
                {
                    let got = disk::faults(SimFsFaults {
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
                let lines = trace_lines()?;
                let tail = &(&lines)[t0 as usize..lines.len()];
                if matches!(res, Err(Error::Io)) {
                    saw_eio = true;
                    if lp_first(tail, "EIO sync /db") < tail.len() as u64 {
                        assert!(!db.is_poisoned());
                        saw_main_sync_eio = true;
                    }
                    if !db.is_poisoned() {
                        let _ = db.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
                    }
                } else {
                    assert!(matches!(res, Ok(_)));
                    saw_ok = true;
                }
            }
            dr_crash_drop_all();
            let reopened = Database::open("/db")?;
            let mut reopened_scope = Scoped::new(reopened, Database::close);
            let reopened = &mut *reopened_scope;
            assert_eq!(wc_int(reopened, "SELECT v FROM t WHERE k=1")?, 7);
            assert!(wc_integrity_ok(reopened)?);
        }
    }
    assert!(saw_eio && saw_main_sync_eio && saw_ok);
    Ok(())
}

#[test]
fn wal_restart_power_loss_after_a_full_commit_preserves_main_and_the_new_generation() -> TestResult
{
    for seed in 0u64..6 {
        {
            let _layer_0 = heme_rt::sim::SimDisk::provide();
            let _layer_1 = heme_rt::sys::SimFs::provide();

            wc_seed("/db", "/")?;
            {
                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("PRAGMA synchronous=FULL; PRAGMA fullfsync=ON")?;
                let _ = db.exec("UPDATE t SET v=7 WHERE k=1; PRAGMA wal_checkpoint(FULL)")?;
                let before = wal_pages(&db.session.pager);
                let _ = db.exec("UPDATE t SET v=9 WHERE k=2")?;
                let after = wal_pages(&db.session.pager);
                assert!(after > 0 && after < before);
            }
            {
                let got = disk::crash(seed);
                got
            };
            let reopened = Database::open("/db")?;
            let mut reopened_scope = Scoped::new(reopened, Database::close);
            let reopened = &mut *reopened_scope;
            assert_eq!(wc_int(reopened, "SELECT sum(v) FROM t")?, 16);
            assert!(wc_integrity_ok(reopened)?);
        }
    }
    Ok(())
}

#[test]
fn wal_restart_stock_sqlite_can_checkpoint_before_a_restart_and_read_the_new_frames() -> TestResult
{
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        if !b8_has_stock() {
            return Ok(());
        }
        let tmp = TempDir::with_prefix("bsq-wal-restart")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wc_seed(&path, dir)?;
        let db = Database::open_writer(&path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA wal_autocheckpoint=0; UPDATE t SET v=7 WHERE k=1")?;
        let frames = wal_pages(&db.session.pager);
        assert_eq!(
            &*b8_stock(&path, "PRAGMA wal_checkpoint(PASSIVE)")?,
            &*format!("0\t{frames}\t{frames}\n")
        );
        let _ = db.exec("UPDATE t SET v=9 WHERE k=2")?;
        assert!(wal_pages(&db.session.pager) < frames);
        assert_eq!(
            &*b8_stock(&path, "SELECT sum(v) FROM t; PRAGMA integrity_check;")?,
            "16\nok\n"
        );
        Ok(())
    }
}

pub fn wal_close_run_script(path: &str, out_path: &str, sql: &str) -> Result<Str, AnyError> {
    let fd = fs::open(out_path, OpenHow::Truncate)?;
    let raw = fd.raw;
    let ran = execute_script(path, sql, false, raw);
    close_quiet(Fd { raw });
    let _ = ran?;
    let bytes = fs::read(out_path)?;
    Ok(bytes_to_str(&bytes).unwrap_or_default())
}

#[test]
fn wal_close_last_writable_close_checkpoints_into_main_and_removes_wal_and_shm() -> TestResult {
    {
        let _fs = MemRoot::new();

        // Exact #2854 flow via execute_script: WAL commit, close, copy only main.
        assert_eq!(
            &*wal_close_run_script(
                "/shop.db",
                "/out",
                "PRAGMA journal_mode=WAL; CREATE TABLE fruit(name TEXT); INSERT INTO fruit VALUES('apple');"
            )?,
            "wal\n"
        );
        assert!(!fs::exists("/shop.db-wal")?);
        assert!(!fs::exists("/shop.db-shm")?);
        let main = fs::read("/shop.db")?;
        assert!(main.len() >= 8192 && main[18] == 2 && main[19] == 2);
        fs::write("/copy.db", &main)?;
        assert_eq!(
            &*wal_close_run_script("/copy.db", "/out", "SELECT name FROM fruit")?,
            "apple\n"
        );
        // Database.open_rw / Database.close also removes sidecars, including after
        // aborting an open uncommitted transaction while keeping committed rows.
        {
            let db = Database::open_rw("/rw.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(10); BEGIN; INSERT INTO t VALUES(99)")?;
        }
        assert!(!fs::exists("/rw.db-wal")?);
        assert!(!fs::exists("/rw.db-shm")?);
        fs::write("/rw-copy.db", &fs::read("/rw.db")?)?;
        assert_eq!(
            &*wal_close_run_script("/rw-copy.db", "/out", "SELECT x FROM t")?,
            "10\n"
        );
        // Enabling WAL with no writes removes -shm without creating -wal.
        {
            let db = Database::open_rw("/empty-wal.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA journal_mode=WAL")?;
        }
        assert!(!fs::exists("/empty-wal.db-wal")?);
        assert!(!fs::exists("/empty-wal.db-shm")?);
        let em = fs::read("/empty-wal.db")?;
        assert!(em.len() == 4096 && em[18] == 2 && em[19] == 2);
        // Already-checkpointed logs (TRUNCATE, RESTART, FULL) also remove sidecars on close.
        for &mode in ["TRUNCATE", "RESTART", "FULL"].iter() {
            let p = Str::from(format!("/ckpt-{mode}.db"));
            {
                let db = Database::open_rw(&p)?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec(&Str::from(format!("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(5); PRAGMA wal_checkpoint({mode})")))?;
            }
            assert!(!fs::exists(&Str::from(format!("{p}-wal")))?);
            assert!(!fs::exists(&Str::from(format!("{p}-shm")))?);
            assert_eq!(
                &*wal_close_run_script(&p, "/out", "SELECT x FROM t")?,
                "5\n"
            );
        }
        // locking_mode=EXCLUSIVE checkpoints and removes sidecars on close.
        {
            let db = Database::open_rw("/excl.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA locking_mode=EXCLUSIVE; PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(42)")?;
        }
        assert!(!fs::exists("/excl.db-wal")?);
        assert!(!fs::exists("/excl.db-shm")?);
        fs::write("/excl-copy.db", &fs::read("/excl.db")?)?;
        assert_eq!(
            &*wal_close_run_script("/excl-copy.db", "/out", "SELECT x FROM t")?,
            "42\n"
        );
    }
    if shared_wal_supported() {
        {
            let tmp = TempDir::with_prefix("bsq-wal-close")?;
            let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
            let tmp = &mut *tmp_scope;
            let dir = tmp.path();
            let path = Str::from(format!("{dir}/shop.db"));
            {
                let db = Database::open_rw(&path)?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("PRAGMA journal_mode=WAL; CREATE TABLE fruit(name TEXT); INSERT INTO fruit VALUES('pear')")?;
            }
            assert!(!fs::exists(&Str::from(format!("{path}-wal")))?);
            assert!(!fs::exists(&Str::from(format!("{path}-shm")))?);
            let copy = Str::from(format!("{dir}/copy.db"));
            fs::write(&copy, &fs::read(&path)?)?;
            assert_eq!(
                &*wal_close_run_script(
                    &copy,
                    &Str::from(format!("{dir}/out")),
                    "SELECT name FROM fruit"
                )?,
                "pear\n"
            );
            assert!(!fs::exists(&format!("{copy}-wal"))?);
            if b8_has_stock() {
                let sql = "SELECT name FROM fruit; PRAGMA integrity_check;";
                assert_eq!(&*b8_stock(&copy, sql)?, "pear\nok\n");
            }
        }
    };
    Ok(())
}

/// Open `w1`, enable WAL, open `w2` before `-wal` exists, commit via `w1`, and
/// close `w1` on return while keeping `w2` alive.
pub fn wal_close_pair_close_first(
    path: &str,
    scratch: &str,
) -> Result<(Database, Vec<u8>), AnyError> {
    let w1 = Database::open_writer(path, scratch)?;
    let mut w1_scope = Scoped::new(w1, Database::close);
    let w1 = &mut *w1_scope;
    let _ = w1.exec("PRAGMA journal_mode=WAL")?;
    let w2 = Database::open_writer(path, scratch)?;
    let mut w2 = Scoped::new(w2, Database::close);
    if !matches!(w2.session.pager.files.wal, None) {
        return Err(Error::Corrupt.into());
    }
    let _ = w1.exec("CREATE TABLE t(x INT); INSERT INTO t VALUES(1),(2)")?;
    let wal_before = fs::read(&Str::from(format!("{path}-wal")))?;
    if (wal_before.len() as u64) <= WAL_HEADER_LEN {
        return Err(Error::Corrupt.into());
    }
    Ok((w2.release(), wal_before))
}

/// Commit a WAL row via a writer, open a read-only connection, and close the
/// writer on return while keeping the reader alive.
pub fn wal_close_writer_under_reader(path: &str) -> Result<(Database, Vec<u8>), AnyError> {
    let w = Database::open_writer(path, "/")?;
    let mut w_scope = Scoped::new(w, Database::close);
    let w = &mut *w_scope;
    let _ = w.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(7)")?;
    let r = Database::open(path)?;
    let mut r = Scoped::new(r, Database::close);
    let wal_bytes = fs::read(&Str::from(format!("{path}-wal")))?;
    if (wal_bytes.len() as u64) <= WAL_HEADER_LEN {
        return Err(Error::Corrupt.into());
    }
    Ok((r.release(), wal_bytes))
}

/// Commit a WAL row, take a shared `-shm` byte lock at `lock_byte`, and close
/// the writer on return while keeping the `-shm` lock descriptor alive.
pub fn wal_close_writer_under_shm_lock(
    path: &str,
    lock_byte: u64,
) -> Result<(Fd, Vec<u8>), AnyError> {
    let w = Database::open_writer(path, "/")?;
    let mut w_scope = Scoped::new(w, Database::close);
    let w = &mut *w_scope;
    let _ = w.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(8)")?;
    let saved_wal = fs::read(&Str::from(format!("{path}-wal")))?;
    let shm_fd = fs::open(&Str::from(format!("{path}-shm")), OpenHow::ReadWrite)?;
    let result: Result<_, AnyError> = (|| {
        if !guard_try_lock(
            shm_fd,
            FlockMode::RangeShared {
                start: lock_byte,
                len: 1,
            },
        )? {
            return Err(Error::Busy.into());
        }
        Ok((shm_fd, saved_wal))
    })();
    if result.is_err() {
        close_quiet(shm_fd);
    }
    result
}

#[test]
fn wal_close_two_open_connections_keep_wal_until_the_last_writable_connection_closes() -> TestResult
{
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        {
            let (w2, wal_before) = wal_close_pair_close_first("/db", "/")?;
            let mut w2_scope = Scoped::new(w2, Database::close);
            let w2 = &mut *w2_scope;
            assert!(fs::exists("/db-wal")?);
            assert!(fs::exists("/db-shm")?);
            assert_eq!(fs::read("/db-wal")?.len() as u64, wal_before.len() as u64);
            // Exiting the block closes w2 without reading/writing; it must still checkpoint w1's rows.
        }
        assert!(!fs::exists("/db-wal")?);
        assert!(!fs::exists("/db-shm")?);
        fs::write("/copy.db", &fs::read("/db")?)?;
        assert_eq!(
            &*wal_close_run_script("/copy.db", "/out", "SELECT sum(x) FROM t")?,
            "3\n"
        );
        Ok(())
    }
}

#[test]
fn wal_close_read_only_connection_and_external_shm_holder_leave_wal_intact() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        // 1. Writer closes while read-only connection is open; then reader closes.
        let mut wal_bytes: Vec<u8> = Vec::new();
        {
            let (r, saved) = wal_close_writer_under_reader("/ro.db")?;
            let mut r_scope = Scoped::new(r, Database::close);
            let r = &mut *r_scope;
            wal_bytes = saved;
            assert!(fs::read("/ro.db-wal")? == wal_bytes);
        }
        assert!(fs::read("/ro.db-wal")? == wal_bytes);
        // Opening a read-only script does not remove or checkpoint -wal either.
        assert_eq!(
            &*wal_close_run_script("/ro.db", "/out", "SELECT x FROM t")?,
            "7\n"
        );
        assert!(fs::read("/ro.db-wal")? == wal_bytes);
        // 2. External holder holding only shared DMS or read lock on -shm (no main lock) blocks wal_close.
        for &lock_byte in [GUARD_SQLITE_SHM_DMS, GUARD_WAL_READ_LOCK].iter() {
            let p = Str::from(format!("/shm-{lock_byte}.db"));
            let (shm_fd, saved_wal) = wal_close_writer_under_shm_lock(&p, lock_byte)?;
            let _shm_fd_guard = Scoped::new(shm_fd, close_quiet);
            assert!(fs::exists(&Str::from(format!("{p}-shm")))?);
            assert!(fs::read(&Str::from(format!("{p}-wal")))? == saved_wal);
        }
        Ok(())
    }
}

#[test]
fn wal_close_renamed_or_replaced_paths_and_poisoned_pager_leave_wal_intact() -> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. Renamed/replaced database before close never unlinks replacement sidecars.
        {
            let w3 = Database::open_writer("/ren.db", "/")?;
            let mut w3_scope = Scoped::new(w3, Database::close);
            let w3 = &mut *w3_scope;
            let _ =
                w3.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(9)")?;
            fs::rename("/ren.db", "/ren-old.db")?;
            fs::write("/ren.db", &[1, 2, 3])?;
            fs::write("/ren.db-wal", &[4, 5])?;
            fs::write("/ren.db-shm", &[6, 7])?;
        }
        assert!(fs::read("/ren.db")? == vec![1, 2, 3]);
        assert!(fs::read("/ren.db-wal")? == vec![4, 5]);
        assert!(fs::read("/ren.db-shm")? == vec![6, 7]);
        // 2. Replaced -wal alone (with main and -shm untouched) is never unlinked.
        {
            let w4 = Database::open_writer("/renw.db", "/")?;
            let mut w4_scope = Scoped::new(w4, Database::close);
            let w4 = &mut *w4_scope;
            let _ = w4
                .exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(11)")?;
            fs::rename("/renw.db-wal", "/renw-old.db-wal")?;
            fs::write("/renw.db-wal", &[9, 8, 7])?;
        }
        assert!(fs::read("/renw.db-wal")? == vec![9, 8, 7]);
        // 3. A poisoned pager skips wal_close and leaves -wal intact for recovery.
        let mut saved_poison: Vec<u8> = Vec::new();
        {
            let wp = Database::open_writer("/poison.db", "/")?;
            let mut wp_scope = Scoped::new(wp, Database::close);
            let wp = &mut *wp_scope;
            let _ = wp
                .exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(13)")?;
            saved_poison = fs::read("/poison.db-wal")?;
            wp.session.pager.phase = Phase::Poisoned;
        }
        assert!(fs::read("/poison.db-wal")? == saved_poison);
        Ok(())
    }
}

#[test]
fn wal_close_failed_checkpoint_on_disk_full_leaves_wal_and_committed_rows_intact() -> TestResult {
    {
        let _layer_0 = heme_rt::sim::SimDisk::provide();
        let _layer_1 = heme_rt::sys::SimFs::provide();

        {
            let w = Database::open_writer("/full.db", "/")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(x TEXT); INSERT INTO t VALUES(hex(zeroblob(40000)))")?;
            let used = fs::stat("/full.db")?.len
                + fs::stat("/full.db-wal")?.len
                + (if fs::exists("/full.db-shm")? {
                    fs::stat("/full.db-shm")?.len
                } else {
                    0
                });
            {
                let got = disk::faults(SimFsFaults {
                    eio_at: 0,
                    space: used + 4096,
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
        }
        assert!(fs::exists("/full.db-wal")?);
        assert!(fs::stat("/full.db-wal")?.len > WAL_HEADER_LEN);
        {
            let got = disk::faults(SimFsFaults {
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
        assert_eq!(
            &*wal_close_run_script("/full.db", "/out", "SELECT length(x) FROM t")?,
            "80000\n"
        );
    }
    // synchronous=NORMAL and OFF still drain -wal and main before unlinking on close.
    for &mode in ["NORMAL", "OFF"].iter() {
        {
            let _layer_0 = heme_rt::sim::SimDisk::provide();
            let _layer_1 = heme_rt::sys::SimFs::provide();

            {
                let w = Database::open_writer("/sync.db", "/")?;
                let mut w_scope = Scoped::new(w, Database::close);
                let w = &mut *w_scope;
                let _ = w.exec(&Str::from(format!("PRAGMA journal_mode=WAL; PRAGMA synchronous={mode}; CREATE TABLE t(x INT); INSERT INTO t VALUES(17),(25)")))?;
            }
            assert!(!fs::exists("/sync.db-wal")?);
            assert!(!fs::exists("/sync.db-shm")?);
            dr_crash_drop_all();
            assert!(!fs::exists("/sync.db-wal")?);
            assert!(!fs::exists("/sync.db-shm")?);
            assert_eq!(
                &*wal_close_run_script("/sync.db", "/out", "SELECT sum(x) FROM t")?,
                "42\n"
            );
        }
    }
    Ok(())
}

#[test]
fn wal_close_keep_mode_zeroes_idle_shm_headers_and_preserves_rest_of_region() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        let src = "/persist-src.db";
        let p = "/persist-shm.db";
        {
            let s = Database::open_writer(src, "/")?;
            let mut s_scope = Scoped::new(s, Database::close);
            let s = &mut *s_scope;
            let setup = "PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(1)";
            let _ = s.exec(setup)?;
            fs::write(p, &fs::read(src)?)?;
            fs::write(
                &Str::from(format!("{p}-wal")),
                &fs::read(&Str::from(format!("{src}-wal")))?,
            )?;
            fs::write(
                &Str::from(format!("{p}-shm")),
                &fs::read(&Str::from(format!("{src}-shm")))?,
            )?;
        }
        let mut before: Vec<u8> = Vec::new();
        {
            let mut w = Database::open_writer(p, "/")?;
            let result: Result<_, AnyError> = (|| {
                assert!(!w.session.pager.files.made_shm);
                before = fs::read(&Str::from(format!("{p}-shm")))?;
                assert_eq!(before.len() as u64, GUARD_SHM_REGION);
                assert!(!wr_headers_zero(p)?);
                assert_eq!(before[108], 0xff);
                let _ = w.exec("PRAGMA locking_mode=EXCLUSIVE; UPDATE t SET x = 2")?;
                Ok(())
            })();
            close_database_with(w, WalClose::Keep);
            result?;
        }
        let after = fs::read(&Str::from(format!("{p}-shm")))?;
        assert_eq!(after.len() as u64, GUARD_SHM_REGION);
        assert!(wr_headers_zero(p)?);
        let tail_before = &(&before)[96..GUARD_SHM_REGION as usize];
        let tail_after = &(&after)[96..GUARD_SHM_REGION as usize];
        assert!(tail_before == tail_after);
        assert_eq!(&*wal_close_run_script(p, "/out", "SELECT x FROM t")?, "2\n");
        Ok(())
    }
}
