use super::*;

// WAL index publication through the live writable -shm map, the post-commit
// writer pin, and the locking_mode / fullfsync / temp_store / synchronous
// pragmas (B6).
pub fn wr_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let result = db.query(sql)?;
    if matches!(result.cell(0, 0), Some(_))
        && let OwnedVal::Int(n) = &result.rows[0].vals[0]
    {
        return Ok(*n);
    }
    Err(Error::Corrupt)
}

/// The first column of a statement's single row, through prepare and step as PRAGMAs need.
pub fn wr_cell(db: &mut Database, sql: &str) -> Result<OwnedVal, Error> {
    let mut st = db.prepare(sql)?;
    let read = 'try_1: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Row
        {
            break 'try_1 Err(Error::Corrupt);
        }
        let v = (match st.column(0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        })
        .clone();
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Done
        {
            break 'try_1 Err(Error::Corrupt);
        }
        Ok(v)
    };
    checked_finish(st, db)?;
    match read {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

pub fn wr_pragma(db: &mut Database, sql: &str) -> Result<i64, Error> {
    if let OwnedVal::Int(n) = wr_cell(db, sql)? {
        return Ok(n);
    }
    Err(Error::Corrupt)
}

pub fn wr_text(db: &mut Database, sql: &str, want: &str) -> Result<bool, Error> {
    let w = want.as_bytes();
    if let OwnedVal::Text(b) = wr_cell(db, sql)? {
        return Ok(&b == w);
    }
    Err(Error::Corrupt)
}

pub fn wr_seed(path: &str, scratch: &str) -> Result<(), Error> {
    let mut db = Database::open_writer(path, scratch)?;
    let result: Result<_, Error> = (|| {
        let _ = db.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT, pad TEXT); INSERT INTO t VALUES(1,0,''),(2,0,'')")?;
        Ok(())
    })();
    close_database_with(db, WalClose::Keep);
    result
}

/// Whether the writer's pager holds a pinnable handle to its index's writable map.
pub fn wr_has_rw(p: &Pager) -> bool {
    let Some(rw) = &p.io.shm_rw else {
        return false;
    };
    let Some(shm) = &p.files.shm else {
        return false;
    };
    rw.id == shm.id && rw.handle.is_open()
}

/// The published header read through the descriptor only.
pub fn wr_fd_published(p: &mut Pager) -> Result<Option<Published>, Error> {
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    sample_published_in(p, none)
}

/// Hash slots in region zero naming a frame past `end`, and nonzero page numbers past it.
pub fn wr_stale_after(p: &Pager, end: u64) -> u64 {
    let Some(shm) = p.files.shm else {
        return 999;
    };
    match rw_pin(p, shm) {
        Some(pin) => {
            let mut n = 0u64;
            for k in 0..SHM_SLOTS {
                if pin.load_u16_le(SHM_HASH_AT + k * 2) as u64 > end {
                    n += 1;
                }
            }
            let mut slot = end;
            while slot < SHM_FIRST {
                if pin.load_u32_le(SHM_PREFIX + slot * 4) != 0 {
                    n += 1;
                }
                slot += 1;
            }
            drop(pin);
            n
        }
        None => 999,
    }
}

#[test]
fn wal_shm_map_commits_publish_through_the_writable_map_keep_a_writer_locked_pin_and_agree_with_the_descriptor_header()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-rw")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w1 = Database::open_writer(&path, dir)?;
        let mut w1_scope = Scoped::new(w1, Database::close);
        let w1 = &mut *w1_scope;
        let w2 = Database::open_writer(&path, dir)?;
        let mut w2_scope = Scoped::new(w2, Database::close);
        let w2 = &mut *w2_scope;
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert!(
            wr_has_rw(&w1.session.pager)
                && wr_has_rw(&w2.session.pager)
                && wr_has_rw(&r.session.pager)
        );
        let mut round = 0i64;
        while round < 40 {
            round += 1;
            let w: u8 = if round % 2 == 0 { 1 } else { 2 };
            if w == 1 {
                let _ = w1.exec(&Str::from(format!("INSERT INTO t VALUES({}, {round}, zeroblob(600)); UPDATE t SET v=v+1 WHERE k=1", round + 10)))?;
                assert!(!w1.session.pager.read_lock_held && !w1.session.pager.tx_write_lock);
                let fd = wr_fd_published(&mut w1.session.pager)?;
                assert!(matches!(fd, Some(_)) && fd == w1.session.pager.wal_token);
                assert!(
                    matches!(w1.session.pager.lease.guard, Guard::Live(pin) if fd == Some(pin.published))
                );
            } else {
                let _ = w2.exec(&Str::from(format!("BEGIN; INSERT INTO t VALUES({}, {round}, zeroblob(900)); UPDATE t SET v=v+1 WHERE k=1; COMMIT", round + 10)))?;
                let fd = wr_fd_published(&mut w2.session.pager)?;
                assert!(matches!(fd, Some(_)) && fd == w2.session.pager.wal_token);
            }
            assert_eq!(wr_int(r, "SELECT v FROM t WHERE k=1")?, round);
            assert_eq!(wr_int(r, "SELECT count(*) FROM t")?, round + 2);
        }
        assert_eq!(wr_int(w1, "SELECT sum(v) FROM t")?, 40 + 820);
        assert!(wr_text(w2, "PRAGMA integrity_check", "ok")?);
        // A fresh reader resolves every page through the published hash tables.
        let fresh = Database::open(&path)?;
        let mut fresh_scope = Scoped::new(fresh, Database::close);
        let fresh = &mut *fresh_scope;
        assert_eq!(
            wr_int(fresh, "SELECT sum(length(pad)) FROM t")?,
            20 * 600 + 20 * 900
        );
        assert!(wr_text(fresh, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn wal_shm_map_an_aborted_writer_s_leftover_slots_are_cleaned_before_the_next_mapped_commit()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-rw-clean")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec("UPDATE t SET v=1 WHERE k=1")?;
        let Some(before) = w.session.pager.wal_token else {
            return Err(Error::Corrupt.into());
        };
        let end = before.end as u64;
        assert_eq!(wr_stale_after(&w.session.pager, end), 0);
        // Leave three unpublished frames behind, as a writer that died mid-commit would.
        let Some(shm) = w.session.pager.files.shm else {
            return Err(Error::Corrupt.into());
        };
        match rw_pin(&w.session.pager, shm) {
            Some(pin) => {
                let planted = 'try_4: {
                    match shm_pin_append(&pin, 0, end + 1, 2) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    match shm_pin_append(&pin, 0, end + 2, 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    match shm_pin_append(&pin, 0, end + 3, 7) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }
                    Ok(())
                };
                drop(pin);
                if let Err(e) = planted {
                    return Err(e.into());
                }
            }
            None => return Err(Error::Corrupt.into()),
        }
        assert_eq!(wr_stale_after(&w.session.pager, end), 6);
        let _ = w.exec("UPDATE t SET v=2 WHERE k=1")?;
        let Some(after) = w.session.pager.wal_token else {
            return Err(Error::Corrupt.into());
        };
        assert!(after.end as u64 > end);
        assert_eq!(wr_stale_after(&w.session.pager, after.end as u64), 0);
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wr_int(r, "SELECT v FROM t WHERE k=1")?, 2);
        assert!(wr_text(r, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn wal_shm_map_commits_past_region_zero_a_truncating_checkpoint_and_a_mode_round_trip_keep_every_reader_exact()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-rw-grow")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec("PRAGMA synchronous=OFF; PRAGMA wal_autocheckpoint=0")?;
        assert_eq!(wr_pragma(w, "PRAGMA synchronous")?, 0);
        let mut i = 0i64;
        while i < 2100 {
            i += 1;
            let _ = w.exec(&Str::from(format!(
                "INSERT INTO t VALUES({}, {i}, zeroblob(3000))",
                i + 10
            )))?;
        }
        let Some(tok) = w.session.pager.wal_token else {
            return Err(Error::Corrupt.into());
        };
        assert!(tok.end as u64 > SHM_FIRST);
        {
            let r = Database::open(&path)?;
            let mut r_scope = Scoped::new(r, Database::close);
            let r = &mut *r_scope;
            assert_eq!(wr_int(r, "SELECT sum(v) FROM t")?, 2100 * 2101 / 2);
            let _ = w.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
            let _ = w.exec("UPDATE t SET v=v+1 WHERE k<=20")?;
            assert!(wr_has_rw(&w.session.pager));
            assert_eq!(wr_int(r, "SELECT sum(v) FROM t")?, 2100 * 2101 / 2 + 12);
        }
        // The retired index's map closes with it; the pager's handle stops pinning.
        let old = w
            .session
            .pager
            .io
            .shm_rw
            .as_ref()
            .map(|rw| rw.handle.clone());
        let _ = w.exec("PRAGMA journal_mode=DELETE")?;
        assert!(matches!(old, Some(handle) if !handle.is_open()));
        let _ = w.exec("PRAGMA journal_mode=WAL; UPDATE t SET v=v+1 WHERE k<=20")?;
        assert!(wr_has_rw(&w.session.pager));
        let r2 = Database::open(&path)?;
        let mut r2_scope = Scoped::new(r2, Database::close);
        let r2 = &mut *r2_scope;
        assert_eq!(wr_int(r2, "SELECT sum(v) FROM t")?, 2100 * 2101 / 2 + 24);
        assert!(wr_text(r2, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn wal_shm_map_locking_mode_exclusive_holds_the_lease_across_statements_and_normal_hands_it_back()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(wr_text(w, "PRAGMA locking_mode", "normal")?);
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        assert!(
            matches!(w.session.pager.lease.access, Access::Exclusive)
                && matches!(w.session.pager.lease.guard, Guard::IdleLocked)
        );
        let mut k = 0i64;
        while k < 5 {
            k += 1;
            let _ = w.exec(&Str::from(format!("UPDATE t SET v={k} WHERE k=1")))?;
            assert_eq!(wr_int(w, "SELECT v FROM t WHERE k=1")?, k);
            assert!(
                !w.session.pager.read_lock_held
                    && matches!(w.session.pager.lease.guard, Guard::IdleLocked)
            );
        }
        assert!(wr_text(w, "PRAGMA locking_mode", "exclusive")?);
        assert!(wr_text(w, "PRAGMA journal_mode", "wal")?);
        // No other connection writes while the lease is held.
        let other = Database::open_writer(&path, dir);
        match other {
            Ok(mut o) => {
                let wrote = o.exec("UPDATE t SET v=99 WHERE k=2");
                Database::close(o);
                assert!(matches!(wrote, Err(Error::Busy)));
            }
            Err(e) => {
                assert!(matches!(e, Error::Busy));
            }
        }
        // Nor does any other connection read.
        let peek = Database::open(&path);
        match peek {
            Ok(mut rd) => {
                let read = wr_int(&mut rd, "SELECT v FROM t WHERE k=1");
                Database::close(rd);
                assert!(matches!(read, Err(Error::Busy)));
            }
            Err(e) => {
                assert!(matches!(e, Error::Busy));
            }
        }
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(
            matches!(w.session.pager.lease.access, Access::SharedWriter)
                && matches!(w.session.pager.lease.guard, Guard::Live(_))
        );
        let o = Database::open_writer(&path, dir)?;
        let mut o_scope = Scoped::new(o, Database::close);
        let o = &mut *o_scope;
        assert_eq!(wr_int(o, "SELECT v FROM t WHERE k=1")?, 5);
        let _ = o.exec("UPDATE t SET v=6 WHERE k=1")?;
        assert_eq!(wr_int(w, "SELECT v FROM t WHERE k=1")?, 6);
        assert!(wr_text(o, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

/// Whether a positive read mark aReadMark[1..4] in the -shm file lets a stock
/// read-only reader attach at its mxFrame (> 0): one at or below it, or with
/// `exact`, one equal to it.
pub fn wr_mark(path: &str, exact: bool) -> Result<bool, Error> {
    let shm = wc_read(&Str::from(format!("{path}-shm")))?;
    let mx = le32(&shm, 16)?;
    if mx == 0 {
        return Ok(false);
    }
    for i in 1..GUARD_SHM_READERS {
        let n = le32(&shm, GUARD_SHM_MARKS + i * 4)?;
        if n == mx || (!exact && n != GUARD_MARK_UNUSED && n < mx) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether a second writer and a reader are both refused while the lease is exclusive.
pub fn wr_peers_refused(path: &str, dir: &str) -> bool {
    let wrote = match Database::open_writer(path, dir) {
        Ok(mut o) => {
            let res = o.exec("UPDATE t SET v=99 WHERE k=1");
            Database::close(o);
            !matches!(res, Ok(_))
        }
        Err(e) => matches!(e, Error::Busy),
    };
    let read = match Database::open(path) {
        Ok(mut rd) => {
            let res = wr_int(&mut rd, "SELECT v FROM t WHERE k=1");
            Database::close(rd);
            !matches!(res, Ok(_))
        }
        Err(e) => matches!(e, Error::Busy),
    };
    wrote && read
}

#[test]
fn wal_shm_map_the_first_mapped_commit_after_a_reset_installs_a_read_mark_at_mxframe() -> TestResult
{
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-mark")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec("PRAGMA wal_autocheckpoint=0; UPDATE t SET v=1 WHERE k=1")?;
        assert!(wr_mark(&path, false)?);
        let (busy, log, installed) = wc_checkpoint(w, "PRAGMA wal_checkpoint(TRUNCATE)")?;
        assert!(busy == 0 && log == 0 && installed == 0);
        // The reset left every positive mark unused: the commit must take one.
        let _ = w.exec("UPDATE t SET v=2 WHERE k=1")?;
        assert!(wr_mark(&path, true)?);
        // Later commits keep a usable mark and the writer-locked pin.
        let _ = w.exec("UPDATE t SET v=3 WHERE k=1")?;
        assert!(wr_mark(&path, false)?);
        assert!(
            matches!(w.session.pager.lease.guard, Guard::Live(pin) if w.session.pager.wal_token == Some(pin.published))
        );
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wr_int(r, "SELECT v FROM t WHERE k=1")?, 3);
        Ok(())
    }
}

#[test]
fn wal_shm_map_restart_then_exclusive_and_normal_reloads_the_snapshot_and_keeps_every_commit()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-restart")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec(
            "PRAGMA wal_autocheckpoint=0; UPDATE t SET v=1 WHERE k=1; UPDATE t SET v=1 WHERE k=2",
        )?;
        let (busy, log, installed) = wc_checkpoint(w, "PRAGMA wal_checkpoint(RESTART)")?;
        assert!(busy == 0 && log > 0 && log == installed);
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(
            matches!(w.session.pager.phase, Phase::Snapshot)
                && matches!(w.session.pager.lease.access, Access::SharedWriter)
        );
        assert_eq!(wr_int(w, "SELECT sum(v) FROM t")?, 2);
        let _ = w.exec("UPDATE t SET v=3 WHERE k=1")?;
        // Again with an exclusive commit after the restart.
        let (busy2, _, _) = wc_checkpoint(w, "PRAGMA wal_checkpoint(RESTART)")?;
        assert_eq!(busy2, 0);
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = w.exec("UPDATE t SET v=4 WHERE k=2")?;
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        let _ = w.exec("UPDATE t SET v=v+1 WHERE k=1")?;
        assert_eq!(wr_int(w, "SELECT sum(v) FROM t")?, 8);
        let o = Database::open_writer(&path, dir)?;
        let mut o_scope = Scoped::new(o, Database::close);
        let o = &mut *o_scope;
        assert_eq!(wr_int(o, "SELECT v FROM t WHERE k=1")?, 4);
        let _ = o.exec("UPDATE t SET v=5 WHERE k=2")?;
        assert_eq!(wr_int(w, "SELECT v FROM t WHERE k=2")?, 5);
        assert!(wr_text(w, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn wal_shm_map_an_exclusive_writer_s_auto_checkpoint_truncates_the_log() -> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl-ckpt")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec("PRAGMA wal_autocheckpoint=4")?;
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let mut emptied = 0u64;
        let mut peak = 0u64;
        let mut k = 0i64;
        while k < 10 {
            k += 1;
            let _ = w.exec(&Str::from(format!(
                "INSERT INTO t VALUES({}, {k}, zeroblob(300))",
                k + 10
            )))?;
            let len = slot_len(w.session.pager.files.wal)?;
            if len == 0 {
                emptied += 1;
            }
            peak = peak.max(len);
        }
        assert!(emptied >= 2);
        // Never more than the threshold plus one commit's frames.
        assert!(peak < 32 + 8 * (w.session.pager.pool.geometry.size + 24));
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wr_int(r, "SELECT count(*) FROM t")?, 12);
        assert!(wr_text(r, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn wal_shm_map_exclusive_then_journal_mode_wal_on_a_rollback_database_keeps_the_exclusive_lease()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl-mode")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec(
            "CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,0),(2,0)",
        )?;
        assert!(wr_text(w, "PRAGMA journal_mode", "delete")?);
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        assert!(wr_text(w, "PRAGMA journal_mode=WAL", "wal")?);
        assert!(
            matches!(w.session.pager.lease.access, Access::Exclusive)
                && matches!(w.session.pager.lease.guard, Guard::IdleLocked)
        );
        assert!(wr_text(w, "PRAGMA locking_mode", "exclusive")?);
        assert!(wr_peers_refused(&path, dir));
        let _ = w.exec("UPDATE t SET v=1 WHERE k=1")?;
        assert!(wr_peers_refused(&path, dir));
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(matches!(w.session.pager.lease.access, Access::SharedWriter));
        let o = Database::open_writer(&path, dir)?;
        let mut o_scope = Scoped::new(o, Database::close);
        let o = &mut *o_scope;
        assert_eq!(wr_int(o, "SELECT v FROM t WHERE k=1")?, 1);
        let _ = o.exec("UPDATE t SET v=2 WHERE k=2")?;
        assert_eq!(wr_int(w, "SELECT sum(v) FROM t")?, 3);
        assert!(wr_text(o, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn wal_shm_map_fullfsync_temp_store_mmap_size_and_synchronous_pragmas_answer_and_keep_their_settings_refusing_temp_store_me()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wr_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(wr_pragma(db, "PRAGMA fullfsync")?, 0);
        let _ = db.exec("PRAGMA fullfsync=1")?;
        assert_eq!(wr_pragma(db, "PRAGMA fullfsync")?, 1);
        let _ = db.exec("PRAGMA fullfsync=OFF")?;
        assert_eq!(wr_pragma(db, "PRAGMA fullfsync")?, 0);
        assert_eq!(wr_pragma(db, "PRAGMA temp_store")?, 0);
        // Large sorts spill to a file whatever the setting, so MEMORY is refused.
        assert!(matches!(
            db.exec("PRAGMA temp_store=MEMORY"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("PRAGMA temp_store=2"),
            Err(Error::Unsupported)
        ));
        assert_eq!(wr_pragma(db, "PRAGMA temp_store")?, 0);
        let _ = db.exec("PRAGMA temp_store=1")?;
        assert_eq!(wr_pragma(db, "PRAGMA temp_store")?, 1);
        let _ = db.exec("PRAGMA temp_store=DEFAULT")?;
        assert_eq!(wr_pragma(db, "PRAGMA temp_store")?, 0);
        let _ =
            db.exec("PRAGMA synchronous=OFF; PRAGMA fullfsync=OFF; UPDATE t SET v=3 WHERE k=1")?;
        assert_eq!(wr_pragma(db, "PRAGMA synchronous")?, 0);
        let _ = db.exec("PRAGMA synchronous=0")?;
        assert_eq!(wr_pragma(db, "PRAGMA synchronous")?, 0);
        let _ = db.exec("PRAGMA synchronous=NORMAL")?;
        assert_eq!(wr_pragma(db, "PRAGMA synchronous")?, 1);
        assert_eq!(wr_pragma(db, "PRAGMA mmap_size")?, 0);
        assert_eq!(wr_pragma(db, "PRAGMA mmap_size=268435456")?, 0);
        assert!(matches!(
            db.exec("PRAGMA mmap_size=big"),
            Err(Error::Sql(..))
        ));
        // A virtual Fs records locking_mode without any lease change to make.
        assert!(wr_text(db, "PRAGMA locking_mode=bogus", "normal")?);
        assert!(db.session.pager.busy_timeout_ms == 0 && guard_deadline(&db.session.pager) == 0);
        let r = Database::open("/db")?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wr_int(r, "SELECT v FROM t WHERE k=1")?, 3);
        Ok(())
    }
}

/// Step a fresh prepared statement once: its first result, then finish it.
pub fn wr_step_once(db: &mut Database, sql: &str) -> Result<StepResult, Error> {
    let mut st = match db.prepare(sql) {
        Ok(st) => st,
        Err(e) => return Err(e),
    };
    let stepped = st.step(db);
    match Statement::finish(st, db) {
        StatementEnd::Closed => {}
        StatementEnd::Failed(_) => {}
        StatementEnd::WrongOwner(still_live) => release_statement(still_live),
    }
    stepped
}

#[test]
fn wal_shm_map_an_exclusive_wal_lease_reads_writes_and_commits_through_its_held_descriptors_under_a_moved_name()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl-names")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        assert!(
            matches!(w.session.pager.lease.access, Access::Exclusive)
                && matches!(w.session.pager.lease.guard, Guard::IdleLocked)
        );
        let _ = w.exec("UPDATE t SET v=1 WHERE k=1; BEGIN; UPDATE t SET v=2 WHERE k=1")?;
        fs::rename(&path, &Str::from(format!("{dir}/old")))?;
        fs::write(&path, &[])?;
        // Like stock SQLite, the lease keeps to its held descriptors, in and
        // out of the transaction: its DMS and main locks bar any retirement.
        assert_eq!(wr_int(w, "SELECT v FROM t WHERE k=1")?, 2);
        let _ = w.exec("UPDATE t SET v=3 WHERE k=2")?;
        let _ = w.exec("COMMIT")?;
        assert!(matches!(
            wr_step_once(w, "SELECT v FROM t WHERE k=2"),
            Ok(StepResult::Row)
        ));
        // Autocommit writes too: prepared and scripted.
        assert!(matches!(
            wr_step_once(w, "INSERT INTO t VALUES(5, 5, '')"),
            Ok(StepResult::Done)
        ));
        let _ = w.exec("INSERT INTO t VALUES(6, 6, '')")?;
        assert!(
            !in_transaction(&w.session.pager) && !matches!(w.session.pager.phase, Phase::Poisoned)
        );
        // The replacement name is never touched.
        assert_eq!(fs::stat(&path)?.len, 0);
        fs::remove(&path)?;
        fs::rename(&Str::from(format!("{dir}/old")), &path)?;
        assert!(
            wr_int(w, "SELECT count(*) FROM t")? == 4
                && wr_int(w, "SELECT v FROM t WHERE k=1")? == 2
        );
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wr_int(r, "SELECT sum(v) FROM t")?, 16);
        Ok(())
    }
}

#[test]
fn wal_shm_map_a_rollback_mode_exclusive_writer_refuses_a_moved_name_on_reads_writes_commit_and_rollback()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let w = Database::open_writer("/db", "/")?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ =
            w.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 1)")?;
        assert!(
            matches!(w.session.pager.lease.access, Access::Exclusive)
                && !matches!(w.session.pager.snap.base, Base::Wal(_))
        );
        let _ = w.exec("BEGIN; INSERT INTO t VALUES(2, 2)")?;
        fs::rename("/db", "/old")?;
        fs::write("/db", &[])?;
        assert!(matches!(
            w.query("SELECT v FROM t WHERE k=1"),
            Err(Error::Busy)
        ));
        assert!(matches!(
            wr_step_once(w, "SELECT v FROM t WHERE k=1"),
            Err(Error::Busy)
        ));
        assert!(matches!(
            wr_step_once(w, "INSERT INTO t VALUES(3, 3)"),
            Err(Error::Busy)
        ));
        assert!(matches!(w.exec("COMMIT"), Err(Error::Busy)));
        assert!(matches!(w.exec("ROLLBACK"), Err(Error::Busy)));
        assert!(in_transaction(&w.session.pager));
        fs::remove("/db")?;
        fs::rename("/old", "/db")?;
        let _ = w.exec("ROLLBACK")?;
        assert_eq!(wr_int(w, "SELECT count(*) FROM t")?, 1);
        Ok(())
    }
}

#[test]
fn wal_shm_map_a_shared_writer_s_prepared_autocommit_insert_commits_through_its_held_descriptors_when_the_name_moves_under()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wr_seed("/db", "/")?;
        let w = Database::open_writer("/db", "/")?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(matches!(w.session.pager.lease.access, Access::SharedWriter));
        let mut st = w.prepare("INSERT INTO t VALUES(?, 7, '') RETURNING k")?;
        let run = 'try_5: {
            match st.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match st.step(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match st.step(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match st.reset(w) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            // Admitted and written under the held write lock, not yet accepted.
            assert!(
                (match st.step(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
            );
            assert!(in_transaction(&w.session.pager) && w.session.pager.tx_write_lock);
            assert!(matches!(fs::rename("/db", "/old"), Ok(_)));
            assert!(matches!(fs::write("/db", &[]), Ok(_)));
            assert!(
                (match st.step(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            assert!(!in_transaction(&w.session.pager) && !w.session.pager.tx_write_lock);
            assert!(
                w.session.pager.observed.successors == 2
                    && !matches!(w.session.pager.phase, Phase::Poisoned)
            );
            match st.reset(w) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(matches!(fs::remove("/db"), Ok(_)));
            assert!(matches!(fs::rename("/old", "/db"), Ok(_)));
            match st.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match st.step(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Row
            );
            assert!(
                (match st.step(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        match Statement::finish(st, w) {
            StatementEnd::Closed => {}
            StatementEnd::Failed(_) => {}
            StatementEnd::WrongOwner(still_live) => release_statement(still_live),
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(wr_int(w, "SELECT count(*) FROM t")?, 5);
        assert_eq!(wr_int(w, "SELECT count(*) FROM t WHERE k=4")?, 1);
        Ok(())
    }
}

/// Whether both 48-byte index header copies on disk are zero.
pub fn wr_headers_zero(path: &str) -> Result<bool, Error> {
    let shm = wc_read(&Str::from(format!("{path}-shm")))?;
    if shm.len() < 96 {
        return Ok(false);
    }
    let mut at = 0u64;
    while at < 96 {
        if le32(&shm, at)? != 0 {
            return Ok(false);
        }
        at += 4;
    }
    Ok(true)
}

#[test]
fn wal_shm_map_exclusive_commits_leave_both_index_header_copies_zero_and_a_handback_rebuilds_them()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl-idle")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(!wr_headers_zero(&path)?);
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let mut k = 10i64;
        while k < 14 {
            let _ = w.exec(&Str::from(format!("INSERT INTO t VALUES({k}, {k}, '')")))?;
            assert!(wr_headers_zero(&path)?);
            k += 1;
        }
        let _ = w.exec("PRAGMA wal_checkpoint(TRUNCATE); INSERT INTO t VALUES(20, 20, '')")?;
        assert!(wr_headers_zero(&path)?);
        // NORMAL rebuilds the index; EXCLUSIVE again must clear the copies anew.
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(!wr_headers_zero(&path)?);
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = w.exec("INSERT INTO t VALUES(21, 21, '')")?;
        assert!(wr_headers_zero(&path)?);
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wr_int(r, "SELECT count(*) FROM t")?, 8);
        assert!(wr_text(r, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

/// Move the database name aside and leave an empty file in its place, or put it back.
pub fn wr_move(path: &str, dir: &str, away: bool) -> Result<(), IoError> {
    if away {
        fs::rename(path, &Str::from(format!("{dir}/old")))?;
        fs::write(path, &[])
    } else {
        fs::remove(path)?;
        fs::rename(&Str::from(format!("{dir}/old")), path)
    }
}

#[test]
fn wal_shm_map_an_exclusive_wal_lease_runs_commit_rollback_and_pragmas_under_a_moved_name_and_refuses_only_its_handback_wit()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl-cmds")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        // Like stock SQLite, the held descriptors carry every transaction:
        // a dirty one rolls back, then another commits from mid-script.
        wr_move(&path, dir, true)?;
        let _ = w.exec("BEGIN; UPDATE t SET v=4 WHERE k=1")?;
        assert!(matches!(
            wr_step_once(w, "SAVEPOINT s"),
            Ok(StepResult::Done)
        ));
        assert!(matches!(wr_step_once(w, "ROLLBACK"), Ok(StepResult::Done)));
        let _ = w.exec("BEGIN; UPDATE t SET v=5 WHERE k=2; COMMIT; SELECT 1")?;
        assert!(matches!(wr_step_once(w, "BEGIN"), Ok(StepResult::Done)));
        assert!(matches!(wr_step_once(w, "COMMIT"), Ok(StepResult::Done)));
        assert!(matches!(
            wr_step_once(w, "PRAGMA user_version=9"),
            Ok(StepResult::Done)
        ));
        assert!(
            !in_transaction(&w.session.pager) && !matches!(w.session.pager.phase, Phase::Poisoned)
        );
        // The handback to a shared lease proves its names first, and refuses
        // cleanly, keeping the exclusive lease.
        assert!(matches!(
            wr_step_once(w, "PRAGMA locking_mode=NORMAL"),
            Err(Error::Busy)
        ));
        assert!(
            !in_transaction(&w.session.pager) && !matches!(w.session.pager.phase, Phase::Poisoned)
        );
        assert!(
            matches!(w.session.pager.lease.access, Access::Exclusive)
                && matches!(w.session.pager.lease.guard, Guard::IdleLocked)
        );
        assert_eq!(fs::stat(&path)?.len, 0);
        wr_move(&path, dir, false)?;
        assert_eq!(wr_pragma(w, "PRAGMA user_version")?, 9);
        assert!(
            wr_int(w, "SELECT v FROM t WHERE k=1")? == 0
                && wr_int(w, "SELECT v FROM t WHERE k=2")? == 5
        );
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(wr_text(w, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn wal_shm_map_retrying_pragma_locking_mode_normal_after_a_moved_name_busy_hands_back_the_exclusive_lease()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl-retry")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = w.exec("UPDATE t SET v=7 WHERE k=2")?;
        wr_move(&path, dir, true)?;
        assert!(matches!(
            wr_step_once(w, "PRAGMA locking_mode=NORMAL"),
            Err(Error::Busy)
        ));
        assert!(w.session.settings.exclusive);
        assert!(
            matches!(w.session.pager.lease.access, Access::Exclusive)
                && matches!(w.session.pager.lease.guard, Guard::IdleLocked)
        );
        assert!(wr_text(w, "PRAGMA locking_mode", "exclusive")?);
        wr_move(&path, dir, false)?;
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(!w.session.settings.exclusive);
        assert!(
            matches!(w.session.pager.lease.access, Access::SharedWriter)
                && matches!(w.session.pager.lease.guard, Guard::Live(_))
        );
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wr_int(r, "SELECT v FROM t WHERE k=2")?, 7);
        Ok(())
    }
}

/// Cut or extend a file through a descriptor of its own.
pub fn wr_truncate(name: &str, len: u64) -> Result<(), IoError> {
    let fd = fs::open(name, OpenHow::ReadWrite)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    fs::truncate(fd, len)
}

#[test]
fn wal_shm_map_an_exclusive_commit_refuses_a_held_index_truncated_to_its_zeroed_headers()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl-trunc")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = w.exec("INSERT INTO t VALUES(10, 10, '')")?;
        assert!(wr_headers_zero(&path)?);
        let full = fs::stat(&Str::from(format!("{path}-shm")))?.len;
        let log = fs::stat(&Str::from(format!("{path}-wal")))?.len;
        wr_truncate(&Str::from(format!("{path}-shm")), 96)?;
        assert!(wr_headers_zero(&path)?);
        assert!(matches!(
            w.exec("INSERT INTO t VALUES(11, 11, '')"),
            Err(Error::Busy)
        ));
        assert_eq!(fs::stat(&Str::from(format!("{path}-wal")))?.len, log);
        wr_truncate(&Str::from(format!("{path}-shm")), full)?;
        Ok(())
    }
}

#[test]
fn wal_shm_map_an_exclusive_wal_lease_reads_warm_and_evicted_leaves_alike_under_a_moved_name_and_writes_through_the_same_de()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl-cold")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        // About seventy 4 KiB leaves behind a ten-page cache.
        let mut sql = Str::lit(
            "PRAGMA cache_size=10; CREATE TABLE big(k INTEGER PRIMARY KEY, b BLOB); BEGIN;",
        );
        for i in 0..600u64 {
            sql.push_str(&Str::from(format!(
                " INSERT INTO big VALUES({i}, zeroblob(400));"
            )));
        }
        sql.push_str(" COMMIT");
        let _ = w.exec(&sql)?;
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        assert_eq!(wr_int(w, "SELECT length(b) FROM big WHERE k=0")?, 400);
        wr_move(&path, dir, true)?;
        // The warm leaf is a hit; an evicted one fills from the held descriptors.
        let read = w.session.pager.bytes_read;
        assert_eq!(wr_int(w, "SELECT length(b) FROM big WHERE k=0")?, 400);
        assert_eq!(w.session.pager.bytes_read, read);
        assert_eq!(wr_int(w, "SELECT length(b) FROM big WHERE k=300")?, 400);
        assert!(w.session.pager.bytes_read > read);
        assert_eq!(wr_int(w, "SELECT sum(length(b)) FROM big")?, 240000);
        // Writes and COMMIT use the very descriptors the reads do.
        let _ = w.exec("INSERT INTO big VALUES(600, zeroblob(1))")?;
        assert!(matches!(
            wr_step_once(w, "UPDATE big SET b=x'' WHERE k=1"),
            Ok(StepResult::Done)
        ));
        let _ = w.exec("BEGIN; UPDATE big SET b=zeroblob(1) WHERE k=2")?;
        assert_eq!(wr_int(w, "SELECT length(b) FROM big WHERE k=450")?, 400);
        let _ = w.exec("COMMIT")?;
        assert!(
            !in_transaction(&w.session.pager) && !matches!(w.session.pager.phase, Phase::Poisoned)
        );
        wr_move(&path, dir, false)?;
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(
            wr_int(r, "SELECT count(*) FROM big WHERE length(b)=400")?,
            598
        );
        assert_eq!(wr_int(r, "SELECT count(*) FROM big")?, 601);
        Ok(())
    }
}

#[test]
fn wal_shm_map_a_shared_writer_s_prepared_insert_writes_through_its_held_descriptors_under_a_name_moved_before_it_steps_and()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wr_seed("/db", "/")?;
        let w = Database::open_writer("/db", "/")?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(matches!(w.session.pager.lease.access, Access::SharedWriter));
        let mut st = w.prepare("INSERT INTO t VALUES(?, 7, '')")?;
        let run = 'try_6: {
            match st.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(matches!(wr_move("/db", "", true), Ok(_)));
            assert!(
                (match st.step(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            assert!(!w.session.pager.tx_write_lock && !in_transaction(&w.session.pager));
            match st.reset(w) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(matches!(wr_move("/db", "", false), Ok(_)));
            match st.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match st.step(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            assert!(!w.session.pager.tx_write_lock);
            Ok(())
        };
        match Statement::finish(st, w) {
            StatementEnd::Closed => {}
            StatementEnd::Failed(_) => {}
            StatementEnd::WrongOwner(still_live) => release_statement(still_live),
        }
        if let Err(e) = run {
            return Err(e.into());
        }
        // A peer's held write lock still refuses at the step, as an error reset reports.
        let peer = Database::open_writer("/db", "/")?;
        let mut peer_scope = Scoped::new(peer, Database::close);
        let peer = &mut *peer_scope;
        let _ = peer.exec("BEGIN IMMEDIATE")?;
        let mut waiting = w.prepare("INSERT INTO t VALUES(4, 7, '')")?;
        let busy = matches!(waiting.step(w), Err(Error::Busy)) && !w.session.pager.tx_write_lock;
        let committed = matches!(peer.exec("COMMIT"), Ok(_));
        let reported = matches!(waiting.reset(w), Err(Error::Busy));
        let done = matches!(waiting.step(w), Ok(StepResult::Done));
        match Statement::finish(waiting, w) {
            StatementEnd::Closed => {}
            StatementEnd::Failed(_) => {}
            StatementEnd::WrongOwner(still_live) => release_statement(still_live),
        }
        assert!(busy && committed && reported && done);
        assert_eq!(wr_int(w, "SELECT count(*) FROM t")?, 5);
        Ok(())
    }
}

#[test]
fn wal_shm_map_exclusive_commits_in_one_hold_keep_the_log_at_its_frontier_and_a_new_hold_cuts_a_tail_left_past_it()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-excl-tail")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let stride = WAL_FRAME_HEADER_LEN + wr_pragma(w, "PRAGMA page_size")? as u64;
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let mut k = 10i64;
        while k < 14 {
            let _ = w.exec(&Str::from(format!(
                "INSERT INTO t VALUES({k}, {k}, ''); PRAGMA wal_checkpoint(PASSIVE)"
            )))?;
            assert!(
                (fs::stat(&Str::from(format!("{path}-wal")))?.len - WAL_HEADER_LEN) % stride == 0
                    && wr_headers_zero(&path)?
            );
            k += 1;
        }
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        let log = fs::stat(&Str::from(format!("{path}-wal")))?.len;
        wr_truncate(&Str::from(format!("{path}-wal")), log + 8 * stride + 100)?;
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = w.exec("INSERT INTO t VALUES(20, 20, '')")?;
        let after = fs::stat(&Str::from(format!("{path}-wal")))?.len;
        assert!(
            after < log + 8 * stride
                && (after - WAL_HEADER_LEN) % stride == 0
                && wr_headers_zero(&path)?
        );
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert_eq!(wr_int(w, "SELECT count(*) FROM t")?, 7);
        assert!(wr_text(w, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn pragma_journal_mode_delete_refuses_a_moved_live_wal_name_without_poisoning_or_checkpointing()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(1)")?;
        let wal_before = fs::stat("/db-wal")?.len;
        assert!(wal_before > 0);
        wr_move("/db", "", true)?;
        assert!(
            (match 'try_7: {
                let _ = match db.exec("PRAGMA journal_mode=DELETE") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
        assert_eq!(connection_int(db, "SELECT x FROM t")?, 1);
        assert_eq!(fs::stat("/db-wal")?.len, wal_before);
        Ok(())
    }
}

#[test]
fn wal_shm_map_shm_pin_append_wide_scan_handles_alignment_phases_and_wrap_around_from_8191_to_0()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-rw-wrap")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec("UPDATE t SET v=1 WHERE k=1")?;
        let Some(shm) = w.session.pager.files.shm else {
            return Err(Error::Corrupt.into());
        };
        match rw_pin(&w.session.pager, shm) {
            Some(pin) => {
                let mut orig_pgnos: Vec<u32> = Vec::new();
                for k in 0u64..15 {
                    orig_pgnos.push(pin.load_u32_le(shm_pgnos(0) + k * 4));
                }
                let mut orig_hash: Vec<u16> = Vec::new();
                for k in 0u64..SHM_SLOTS {
                    orig_hash.push(pin.load_u16_le(SHM_HASH_AT + k * 2));
                }
                let checked = 'try_8: {
                    // Clear region-0 hash table so placement is deterministic across all 4 lanes.
                    assert!(pin.zero(SHM_HASH_AT, SHM_SLOTS * 2));
                    // Start at slot 8190 (lane 2) and insert 12 colliding entries: 8190, 8191, 0..9.
                    let p_wrap: u32 = 770;
                    assert_eq!(shm_hash(p_wrap), 8190);
                    for k in 0u64..12 {
                        match shm_pin_append(&pin, 0, k + 1, p_wrap) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                    }
                    for k in 0u64..12 {
                        let slot = (8190 + k) & (SHM_SLOTS - 1);
                        assert_eq!(pin.load_u16_le(SHM_HASH_AT + slot * 2) as u64, k + 1);
                    }
                    assert_eq!(pin.load_u16_le(SHM_HASH_AT + 10 * 2), 0);
                    // Start at slot 8191 (lane 3) -> must skip 8191..9 and land in slot 10.
                    let p_last: u32 = 385;
                    assert_eq!(shm_hash(p_last), 8191);
                    match shm_pin_append(&pin, 0, 13, p_last) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    assert_eq!(pin.load_u16_le(SHM_HASH_AT + 10 * 2), 13);
                    // Start at slot 1 (lane 1) -> must skip 1..10 and land in slot 11.
                    let p_one: u32 = 7807;
                    assert_eq!(shm_hash(p_one), 1);
                    match shm_pin_append(&pin, 0, 14, p_one) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    assert_eq!(pin.load_u16_le(SHM_HASH_AT + 11 * 2), 14);
                    // Start at slot 0 (lane 0) -> must skip 0..11 via u64 SWAR and land in slot 12.
                    let p_zero: u32 = 8192;
                    assert_eq!(shm_hash(p_zero), 0);
                    match shm_pin_append(&pin, 0, 15, p_zero) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    assert_eq!(pin.load_u16_le(SHM_HASH_AT + 12 * 2), 15);
                    Ok(())
                };
                for k in 0u64..15 {
                    let _ = pin.store_u32_le(shm_pgnos(0) + k * 4, orig_pgnos[k as usize]);
                }
                for k in 0u64..SHM_SLOTS {
                    let _ = pin.store_u16_le(SHM_HASH_AT + k * 2, orig_hash[k as usize]);
                }
                drop(pin);
                if let Err(e) = checked {
                    return Err(e.into());
                };
                Ok(())
            }
            None => Err(Error::Corrupt.into()),
        }
    }
}

/// Seed a WAL-mode database and remove `-wal` and `-shm` after clean close,
/// matching stock `sqlite3` closing the last connection to an empty WAL DB.
pub fn wr_seed_wal_without_sidecars(path: &str) -> Result<(), AnyError> {
    let mut seed = Database::open_rw(path)?;
    let res = seed
        .exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); PRAGMA wal_checkpoint(TRUNCATE)");
    Database::close(seed);
    if let Err(e) = res {
        return Err(e.into());
    }
    if matches!(fs::stat(&Str::from(format!("{path}-wal"))), Ok(_)) {
        fs::remove(&Str::from(format!("{path}-wal")))?;
    }
    if matches!(fs::stat(&Str::from(format!("{path}-shm"))), Ok(_)) {
        fs::remove(&Str::from(format!("{path}-shm")))?;
    };
    Ok(())
}

pub fn wr_peer_insert_once(path: &str, val: i64) -> Result<(), Error> {
    let peer = Database::open_rw(path)?;
    let mut peer_scope = Scoped::new(peer, Database::close);
    let peer = &mut *peer_scope;
    let _ = peer.exec(&Str::from(format!("INSERT INTO t VALUES({val})")))?;
    Ok(())
}

#[test]
fn wal_shm_map_shared_writer_adopts_empty_wal_created_after_open_rw_across_autocommit_deferred_tx_checkpoint_and_mode_switc()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-ext-reader-655")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        // 1. Autocommit writes after an external reader creates an empty 0-byte -wal (#655 exact flow).
        let p1 = Str::from(format!("{dir}/d1.db"));
        wr_seed_wal_without_sidecars(&p1)?;
        let db1 = Database::open_rw(&p1)?;
        let mut db1_scope = Scoped::new(db1, Database::close);
        let db1 = &mut *db1_scope;
        assert!(matches!(
            db1.session.pager.lease.access,
            Access::SharedWriter
        ));
        assert!(matches!(db1.session.pager.files.wal, None));
        fs::write(&Str::from(format!("{p1}-wal")), &[])?;
        for i in 1i64..6 {
            let _ = db1.exec(&Str::from(format!("INSERT INTO t VALUES({i})")))?;
            assert!(!matches!(db1.session.pager.phase, Phase::Poisoned));
        }
        assert!(matches!(db1.session.pager.files.wal, Some(_)));
        assert_eq!(wr_int(db1, "SELECT count(*) FROM t")?, 5);
        assert_eq!(wr_int(db1, "SELECT sum(x) FROM t")?, 15);
        assert!(wr_text(db1, "PRAGMA integrity_check", "ok")?);
        // 2. synchronous=FULL + BEGIN IMMEDIATE after an empty 0-byte -wal appears.
        let p2 = Str::from(format!("{dir}/d2.db"));
        wr_seed_wal_without_sidecars(&p2)?;
        let db2 = Database::open_rw(&p2)?;
        let mut db2_scope = Scoped::new(db2, Database::close);
        let db2 = &mut *db2_scope;
        let _ = db2.exec("PRAGMA synchronous=FULL")?;
        fs::write(&Str::from(format!("{p2}-wal")), &[])?;
        let _ = db2.exec("BEGIN IMMEDIATE; INSERT INTO t VALUES(42); COMMIT")?;
        assert!(!matches!(db2.session.pager.phase, Phase::Poisoned));
        assert_eq!(wr_int(db2, "SELECT sum(x) FROM t")?, 42);
        // 3. Deferred read-to-write transaction upgrade when 0-byte -wal appears mid-transaction.
        let p3 = Str::from(format!("{dir}/d3.db"));
        wr_seed_wal_without_sidecars(&p3)?;
        let db3 = Database::open_rw(&p3)?;
        let mut db3_scope = Scoped::new(db3, Database::close);
        let db3 = &mut *db3_scope;
        let _ = db3.exec("BEGIN")?;
        assert_eq!(wr_int(db3, "SELECT count(*) FROM t")?, 0);
        fs::write(&Str::from(format!("{p3}-wal")), &[])?;
        let _ = db3.exec("INSERT INTO t VALUES(77); COMMIT")?;
        assert!(!matches!(db3.session.pager.phase, Phase::Poisoned));
        assert_eq!(wr_int(db3, "SELECT sum(x) FROM t")?, 77);
        // 4. Checkpoint (PASSIVE + TRUNCATE) and journal_mode=DELETE after 0-byte -wal appears.
        let p4 = Str::from(format!("{dir}/d4.db"));
        wr_seed_wal_without_sidecars(&p4)?;
        let db4 = Database::open_rw(&p4)?;
        let mut db4_scope = Scoped::new(db4, Database::close);
        let db4 = &mut *db4_scope;
        fs::write(&Str::from(format!("{p4}-wal")), &[])?;
        let _ = db4.exec("PRAGMA wal_checkpoint(PASSIVE)")?;
        let _ = db4.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
        assert!(wr_text(db4, "PRAGMA journal_mode=DELETE", "delete")?);
        let _ = db4.exec("INSERT INTO t VALUES(88)")?;
        assert!(!matches!(db4.session.pager.phase, Phase::Poisoned));
        assert_eq!(wr_int(db4, "SELECT sum(x) FROM t")?, 88);
        assert!(wr_text(db4, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn wal_shm_map_peer_wal_write_between_open_rw_and_first_write_refreshes_cleanly_and_busy_write_contention_recovers_without()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-ext-writer-655")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/shared.db"));
        wr_seed_wal_without_sidecars(&path)?;
        let w1 = Database::open_rw(&path)?;
        let mut w1_scope = Scoped::new(w1, Database::close);
        let w1 = &mut *w1_scope;
        assert!(matches!(w1.session.pager.files.wal, None));
        // Another connection creates -wal and commits a row before w1's first write.
        wr_peer_insert_once(&path, 100)?;
        let _ = w1.exec("INSERT INTO t VALUES(200)")?;
        let _ = w1.exec("INSERT INTO t VALUES(300)")?;
        assert!(!matches!(w1.session.pager.phase, Phase::Poisoned));
        assert_eq!(wr_int(w1, "SELECT count(*) FROM t")?, 3);
        assert_eq!(wr_int(w1, "SELECT sum(x) FROM t")?, 600);
        // Genuine concurrent writer holding WAL_WRITE_LOCK returns Busy without poisoning w1,
        // and w1 recovers cleanly once the peer commits.
        let peer = Database::open_rw(&path)?;
        let mut peer_scope = Scoped::new(peer, Database::close);
        let peer = &mut *peer_scope;
        let _ = peer.exec("BEGIN IMMEDIATE; INSERT INTO t VALUES(400)")?;
        assert!(matches!(
            w1.exec("INSERT INTO t VALUES(500)"),
            Err(Error::Busy)
        ));
        assert!(!matches!(w1.session.pager.phase, Phase::Poisoned));
        let _ = peer.exec("COMMIT")?;
        let _ = w1.exec("INSERT INTO t VALUES(500)")?;
        let _ = w1.exec("INSERT INTO t VALUES(600)")?;
        assert!(!matches!(w1.session.pager.phase, Phase::Poisoned));
        assert_eq!(wr_int(w1, "SELECT count(*) FROM t")?, 6);
        assert_eq!(wr_int(w1, "SELECT sum(x) FROM t")?, 2100);
        assert!(wr_text(w1, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

pub fn wr_has_stock_sqlite3() -> bool {
    let mut cmd = command("/usr/bin/env");
    arg(&mut cmd, "sqlite3");
    arg(&mut cmd, "-version");
    match run_status(&cmd) {
        Ok(o) => matches!(o.status, Exit::Code(0)),
        Err(_) => false,
    }
}

pub fn wr_run_stock_sqlite3(db: &str, sql: &str) -> Result<Str, Error> {
    let mut cmd = command("/usr/bin/env");
    arg(&mut cmd, "sqlite3");
    arg(&mut cmd, "-batch");
    arg(&mut cmd, "-tabs");
    arg(&mut cmd, db);
    arg(&mut cmd, sql);
    let out = run_status(&cmd).map_err(|_| Error::Io)?;
    if !matches!(out.status, Exit::Code(0)) {
        return Err(Error::Io);
    }
    Ok(out.stdout)
}

#[test]
fn wal_shm_map_cross_process_stock_sqlite3_read_and_write_between_open_rw_and_first_write_succeed_without_locking_or_poison()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        if !wr_has_stock_sqlite3() {
            return Ok(());
        }
        let tmp = TempDir::with_prefix("bsq-wal-stock-proc-655")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        // 1. Exact #655 cross-process repro: sqlite3 creates WAL DB (removing sidecars on close),
        //    bsqlite calls open_rw, child sqlite3 runs SELECT (leaving 0-byte -wal), bsqlite writes 5x.
        let p_ro = Str::from(format!("{dir}/stock_ro.db"));
        assert_eq!(
            &*wr_run_stock_sqlite3(&p_ro, "PRAGMA journal_mode=WAL; CREATE TABLE t(x INT);")?,
            "wal\n"
        );
        let db_ro = Database::open_rw(&p_ro)?;
        let mut db_ro_scope = Scoped::new(db_ro, Database::close);
        let db_ro = &mut *db_ro_scope;
        assert!(matches!(db_ro.session.pager.files.wal, None));
        assert_eq!(
            &*wr_run_stock_sqlite3(&p_ro, "SELECT count(*) FROM t;")?,
            "0\n"
        );
        for i in 1i64..6 {
            let _ = db_ro.exec(&Str::from(format!("INSERT INTO t VALUES({i})")))?;
            assert!(!matches!(db_ro.session.pager.phase, Phase::Poisoned));
        }
        assert_eq!(
            &*wr_run_stock_sqlite3(
                &p_ro,
                "SELECT count(*), sum(x) FROM t; PRAGMA integrity_check;"
            )?,
            "5\t15\nok\n"
        );
        // 2. Cross-process stock sqlite3 write between open_rw and bsqlite's first write.
        let p_rw = Str::from(format!("{dir}/stock_rw.db"));
        assert_eq!(
            &*wr_run_stock_sqlite3(&p_rw, "PRAGMA journal_mode=WAL; CREATE TABLE t(x INT);")?,
            "wal\n"
        );
        let db_rw = Database::open_rw(&p_rw)?;
        let mut db_rw_scope = Scoped::new(db_rw, Database::close);
        let db_rw = &mut *db_rw_scope;
        assert!(matches!(db_rw.session.pager.files.wal, None));
        let _ = wr_run_stock_sqlite3(&p_rw, "INSERT INTO t VALUES(100);")?;
        let _ = db_rw.exec("INSERT INTO t VALUES(25)")?;
        let _ = db_rw.exec("INSERT INTO t VALUES(50)")?;
        assert!(!matches!(db_rw.session.pager.phase, Phase::Poisoned));
        assert_eq!(wr_int(db_rw, "SELECT sum(x) FROM t")?, 175);
        assert_eq!(
            &*wr_run_stock_sqlite3(
                &p_rw,
                "SELECT count(*), sum(x) FROM t; PRAGMA integrity_check;"
            )?,
            "3\t175\nok\n"
        );
        Ok(())
    }
}
