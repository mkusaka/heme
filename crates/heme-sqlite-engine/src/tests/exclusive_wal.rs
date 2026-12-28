use super::*;

// Targeted tests for EXCLUSIVE WAL:
// - Superseded committed frame recycling in install_successor (bounded pool growth)
// - Descriptor-pinned EXCLUSIVE WAL (IdleLocked with -wal) admission in fd_ready
// - External -shm truncation rejection, parked reader safety, EXCLUSIVE -> NORMAL handoff,
//   SAVEPOINT/ROLLBACK/no-op retention, PRAGMA cache_size shrink, and fast_paths 1/0 parity.
pub fn w8x_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let res = db.query(sql)?;
    let Some(cell) = res.cell(0, 0) else {
        return Err(Error::Corrupt);
    };
    match cell {
        OwnedVal::Int(v) => Ok(*v),
        _ => Err(Error::Corrupt),
    }
}

pub fn w8x_text(db: &mut Database, sql: &str, want: &str) -> Result<bool, Error> {
    let mut st = db.prepare(sql)?;
    let w = want.as_bytes();
    let got = 'try_1: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Row
        {
            break 'try_1 Err(Error::Corrupt);
        }
        let ok = match (match st.column(0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        })
        .clone()
        {
            OwnedVal::Text(b) => &b == w,
            _ => false,
        };
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Done
        {
            break 'try_1 Err(Error::Corrupt);
        }
        Ok(ok)
    };
    checked_finish(st, db)?;
    match got {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

pub fn w8x_step_done(st: &mut Statement, db: &mut Database) -> Result<(), Error> {
    let r = st.step(db);
    let rs = st.reset(db);
    match r {
        Ok(sr) => {
            if let Err(e) = rs {
                return Err(e);
            }
            if sr != StepResult::Done {
                return Err(Error::Corrupt);
            };
            Ok(())
        }
        Err(e) => Err(e),
    }
}

pub fn w8x_truncate(name: &str, len: u64) -> Result<(), IoError> {
    let fd = fs::open(name, OpenHow::ReadWrite)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    fs::truncate(fd, len)
}

pub fn w8x_insert_rows(db: &mut Database, from: i64, to: i64) -> Result<(), Error> {
    let mut st = db.prepare("INSERT INTO t VALUES(?1, ?2)")?;
    let ran = 'try_2: {
        let mut i = from;
        while i <= to {
            match st.bind(1, &OwnedVal::Int(i)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(i * 17 + 3)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match w8x_step_done(&mut st, db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            i += 1;
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = ran {
        return Err(e);
    };
    Ok(())
}

#[test]
fn exclusive_wal_2500_autocommit_inserts_keep_pool_bounded_and_recycle_superseded_frames()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8x-pool")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let db = Database::open_writer(&path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=4096; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA wal_autocheckpoint=0")?;
        assert!(w8x_text(db, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        w8x_insert_rows(db, 1, 2500)?;
        // ~2500 two-int rows span ~12 leaf pages; without recycling, frames.len() hits ~2500+.
        let frames_after = db.session.pager.pool.frames.len() as u64;
        assert!(frames_after <= 128);
        let used = frames_after - db.session.pager.pool.free;
        assert!(used <= 32);
        assert_eq!(w8x_int(db, "SELECT COUNT(*) FROM t")?, 2500);
        assert_eq!(
            w8x_int(db, "SELECT SUM(v) FROM t")?,
            2500 * 2501 / 2 * 17 + 2500 * 3
        );
        assert!(w8x_text(db, "PRAGMA integrity_check", "ok")?);
        // SharedWriter (NORMAL) autocommit inserts also recycle superseded frames.
        let p2 = Str::from(format!("{dir}/db_norm"));
        let db2 = Database::open_writer(&p2, dir)?;
        let mut db2_scope = Scoped::new(db2, Database::close);
        let db2 = &mut *db2_scope;
        let _ = db2.exec("PRAGMA page_size=4096; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA wal_autocheckpoint=0")?;
        let _ = db2.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        w8x_insert_rows(db2, 1, 1200)?;
        assert!(db2.session.pager.pool.frames.len() <= 128);
        assert_eq!(w8x_int(db2, "SELECT COUNT(*) FROM t")?, 1200);
        assert!(w8x_text(db2, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn exclusive_wal_fd_ready_admits_descriptor_pinned_exclusive_wal_and_rejects_unpinned_missing_wal()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8x-fdr")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let mut db = Database::open_writer(&path, dir)?;
        let part1 = 'try_3: {
            let _ = match db
                .exec("PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")
            {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            if !(match w8x_text(&mut db, "PRAGMA locking_mode=EXCLUSIVE", "exclusive") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            }) {
                break 'try_3 Err(Error::Corrupt);
            }
            let _ = match db.exec("INSERT INTO t VALUES(1, 10)") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            if !(exclusive_wal(&db.session.pager) && matches!(db.session.pager.files.wal, Some(_)))
            {
                break 'try_3 Err(Error::Corrupt);
            }
            let mut st = match db.prepare("INSERT INTO t VALUES(?1, ?2)") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            let ran = 'try_4: {
                let _ = match db.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                match st.bind(1, &OwnedVal::Int(2)) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                match st.bind(2, &OwnedVal::Int(20)) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                if !(match fd_try(&mut st, &mut db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) {
                    break 'try_4 Err(Error::Corrupt);
                }
                let _ = match db.exec("COMMIT") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                // With fast_paths=false, fast_dml declines.
                db.session.pager.fast_paths = false;
                let _ = match db.exec("BEGIN") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                match st.bind(1, &OwnedVal::Int(3)) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                match st.bind(2, &OwnedVal::Int(30)) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                if match fd_try(&mut st, &mut db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                } {
                    break 'try_4 Err(Error::Corrupt);
                }
                let _ = match db.exec("ROLLBACK") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                db.session.pager.fast_paths = true;
                let _ = match db.exec("PRAGMA wal_checkpoint(TRUNCATE)") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(())
            };
            match checked_finish(st, &mut db) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            if let Err(e) = ran {
                break 'try_3 Err(e);
            }
            Ok(())
        };
        Database::close(db);
        if let Err(e) = part1 {
            return Err(e.into());
        }
        // Remove -wal while closed and reopen in EXCLUSIVE WAL so files.wal is .None
        // (checkpoint(TRUNCATE) only truncates the open descriptor to 0 bytes).
        let _ = fs::remove(&Str::from(format!("{path}-wal")));
        assert!(matches!(
            fs::stat(&Str::from(format!("{path}-wal"))),
            Err(_)
        ));
        let db2 = Database::open_writer(&path, dir)?;
        let mut db2_scope = Scoped::new(db2, Database::close);
        let db2 = &mut *db2_scope;
        assert!(w8x_text(db2, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        assert!(
            exclusive_wal(&db2.session.pager)
                && matches!(db2.session.pager.files.main, Some(_))
                && matches!(db2.session.pager.files.shm, Some(_))
                && matches!(db2.session.pager.files.wal, None)
        );
        let mut st2 = db2.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let ran2 = 'try_5: {
            let _ = match db2.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            if !(exclusive_wal(&db2.session.pager)
                && matches!(db2.session.pager.phase, Phase::Editing)
                && matches!(db2.session.pager.files.main, Some(_))
                && matches!(db2.session.pager.files.shm, Some(_))
                && matches!(db2.session.pager.files.wal, None))
            {
                break 'try_5 Err(Error::Corrupt);
            }
            match st2.bind(1, &OwnedVal::Int(4)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st2.bind(2, &OwnedVal::Int(40)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            if match fd_try(&mut st2, db2) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            } {
                break 'try_5 Err(Error::Corrupt);
            }
            // Ordinary DML still adopts/creates -wal cleanly on the same statement.
            match w8x_step_done(&mut st2, db2) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            let _ = match db2.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            if !(exclusive_wal(&db2.session.pager)
                && matches!(db2.session.pager.files.wal, Some(_)))
            {
                break 'try_5 Err(Error::Corrupt);
            }
            // Once -wal is pinned again, the exact same statement is admitted by fd_ready.
            let _ = match db2.exec("BEGIN") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st2.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st2.bind(2, &OwnedVal::Int(50)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            if !(match fd_try(&mut st2, db2) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }) {
                break 'try_5 Err(Error::Corrupt);
            }
            let _ = match db2.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(())
        };
        checked_finish(st2, db2)?;
        if let Err(e) = ran2 {
            return Err(e.into());
        }
        assert_eq!(w8x_int(db2, "SELECT COUNT(*) FROM t")?, 4);
        assert!(w8x_text(db2, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn exclusive_wal_external_shm_truncation_to_96_bytes_is_still_rejected_in_autocommit_and_begin()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8x-shm")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let db = Database::open_writer(&path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        assert!(w8x_text(db, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        w8x_insert_rows(db, 1, 20)?;
        let full = fs::stat(&Str::from(format!("{path}-shm")))?.len;
        let wal_len = fs::stat(&Str::from(format!("{path}-wal")))?.len;
        w8x_truncate(&Str::from(format!("{path}-shm")), 96)?;
        let mut st = db.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let ran = 'try_6: {
            match st.bind(1, &OwnedVal::Int(21)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(210)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            let res = w8x_step_done(&mut st, db);
            assert!(matches!(res, Err(Error::Busy)));
            Ok(())
        };
        let fin = checked_finish(st, db);
        assert!(
            (matches!(fin, Ok(_))
                || matches!(fin, Err(Error::Busy))
                || matches!(fin, Err(Error::Io)))
        );
        if let Err(e) = ran {
            return Err(e.into());
        }
        assert_eq!(fs::stat(&Str::from(format!("{path}-wal")))?.len, wal_len);
        w8x_truncate(&Str::from(format!("{path}-shm")), full)?;
        // Reopen cleanly and verify in-tx COMMIT also rejects truncated -shm.
        let p2 = Str::from(format!("{dir}/db2"));
        let db2 = Database::open_writer(&p2, dir)?;
        let mut db2_scope = Scoped::new(db2, Database::close);
        let db2 = &mut *db2_scope;
        let _ =
            db2.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        assert!(w8x_text(db2, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        w8x_insert_rows(db2, 1, 5)?;
        let full2 = fs::stat(&Str::from(format!("{p2}-shm")))?.len;
        let wal2 = fs::stat(&Str::from(format!("{p2}-wal")))?.len;
        let _ = db2.exec("BEGIN")?;
        w8x_insert_rows(db2, 6, 8)?;
        w8x_truncate(&Str::from(format!("{p2}-shm")), 96)?;
        assert!(matches!(db2.exec("COMMIT"), Err(Error::Busy)));
        assert_eq!(fs::stat(&Str::from(format!("{p2}-wal")))?.len, wal2);
        w8x_truncate(&Str::from(format!("{p2}-shm")), full2)?;
        Ok(())
    }
}

#[test]
fn exclusive_wal_parked_concurrent_reader_stays_intact_across_frame_recycling_autocommit_writes()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8x-park")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let db = Database::open_writer(&path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("PRAGMA page_size=4096; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")?;
        assert!(w8x_text(db, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        let _ = db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY, v INT)")?;
        w8x_insert_rows(db, 1, 300)?;
        let _ = db.exec("INSERT INTO u VALUES(1, 1)")?;
        let mut sel = db.prepare("SELECT id, v FROM t ORDER BY id")?;
        let outer = 'try_7: {
            let mut ins = match db.prepare("INSERT INTO u VALUES(?1, ?2)") {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            let ran = 'try_8: {
                let mut seen = 0i64;
                let mut next_u = 2i64;
                let mut prev_id = 0i64;
                loop {
                    let sr = match sel.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    if sr == StepResult::Done {
                        break;
                    }
                    let OwnedVal::Int(id) = (match sel.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) else {
                        break 'try_8 Err(Error::Corrupt);
                    };
                    let OwnedVal::Int(v) = (match sel.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }) else {
                        break 'try_8 Err(Error::Corrupt);
                    };
                    if *id != prev_id + 1 || *v != *id * 17 + 3 {
                        break 'try_8 Err(Error::Corrupt);
                    }
                    prev_id = *id;
                    seen += 1;
                    // Interleave autocommit writes on u (recycles frames and splits leaves).
                    for _ in 0u64..4 {
                        match ins.bind(1, &OwnedVal::Int(next_u)) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        match ins.bind(2, &OwnedVal::Int(next_u * 3)) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        match w8x_step_done(&mut ins, db) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        next_u += 1;
                    }
                }
                if seen != 300 || next_u != 1202 {
                    break 'try_8 Err(Error::Corrupt);
                }
                Ok(())
            };
            match checked_finish(ins, db) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            if let Err(e) = ran {
                break 'try_7 Err(e);
            }
            Ok(())
        };
        checked_finish(sel, db)?;
        if let Err(e) = outer {
            return Err(e.into());
        }
        assert!(db.session.pager.pool.frames.len() <= 128);
        assert_eq!(w8x_int(db, "SELECT COUNT(*) FROM u")?, 1201);
        // Same-table mutation while a reader stays parked on t (delete, update, and split-triggering inserts).
        let mut same = db.prepare("SELECT id, v FROM t WHERE id <= 300 ORDER BY id")?;
        let same_outer = 'try_9: {
            let mut ins_t = match db.prepare("INSERT INTO t VALUES(?1, ?2)") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            let same_ran = 'try_10: {
                if (match same.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                }) != StepResult::Row
                {
                    break 'try_10 Err(Error::Corrupt);
                }
                let OwnedVal::Int(first_id) = (match same.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                }) else {
                    break 'try_10 Err(Error::Corrupt);
                };
                if *first_id != 1 {
                    break 'try_10 Err(Error::Corrupt);
                }
                let _ = match db
                    .exec("DELETE FROM t WHERE id = 2; UPDATE t SET v = 9999 WHERE id = 3;")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                for n in 301u64..701 {
                    let id = n as i64;
                    match ins_t.bind(1, &OwnedVal::Int(id)) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    match ins_t.bind(2, &OwnedVal::Int(id * 17 + 3)) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    match w8x_step_done(&mut ins_t, db) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                }
                let mut prev = 1i64;
                let mut saw3 = false;
                let mut count = 1i64;
                loop {
                    let sr = match same.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    if sr == StepResult::Done {
                        break;
                    }
                    let OwnedVal::Int(k) = (match same.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    }) else {
                        break 'try_10 Err(Error::Corrupt);
                    };
                    let OwnedVal::Int(v) = (match same.column(1) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    }) else {
                        break 'try_10 Err(Error::Corrupt);
                    };
                    if *k <= prev || *k == 2 || *k > 300 {
                        break 'try_10 Err(Error::Corrupt);
                    }
                    if *k == 3 {
                        if *v != 9999 {
                            break 'try_10 Err(Error::Corrupt);
                        }
                        saw3 = true;
                    } else if *v != *k * 17 + 3 {
                        break 'try_10 Err(Error::Corrupt);
                    }
                    prev = *k;
                    count += 1;
                }
                if !saw3 || count != 299 {
                    break 'try_10 Err(Error::Corrupt);
                }
                Ok(())
            };
            match checked_finish(ins_t, db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            if let Err(e) = same_ran {
                break 'try_9 Err(e);
            }
            Ok(())
        };
        checked_finish(same, db)?;
        if let Err(e) = same_outer {
            return Err(e.into());
        }
        assert!(db.session.pager.pool.frames.len() <= 128);
        assert_eq!(w8x_int(db, "SELECT COUNT(*) FROM t")?, 699);
        assert!(w8x_text(db, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn exclusive_to_normal_handoff_exposes_all_rows_to_external_reader() -> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8x-hand")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        assert!(w8x_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        w8x_insert_rows(w, 1, 150)?;
        assert!(w8x_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        let _ = w.exec("INSERT INTO t VALUES(151, 999)")?;
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(w8x_int(r, "SELECT COUNT(*) FROM t")?, 151);
        assert_eq!(w8x_int(r, "SELECT v FROM t WHERE id=151")?, 999);
        assert!(w8x_text(r, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn exclusive_wal_savepoint_rollback_no_op_update_and_cache_size_shrink_stay_consistent()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8x-sp")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let db = Database::open_writer(&path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("PRAGMA page_size=4096; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")?;
        assert!(w8x_text(db, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        w8x_insert_rows(db, 1, 10)?;
        // SAVEPOINT + ROLLBACK TO + nested SAVEPOINT + RELEASE
        let _ = db.exec("BEGIN; SAVEPOINT s1")?;
        w8x_insert_rows(db, 11, 20)?;
        let _ = db.exec("SAVEPOINT s2")?;
        w8x_insert_rows(db, 21, 30)?;
        let _ = db.exec("ROLLBACK TO s2; RELEASE s2")?;
        assert_eq!(w8x_int(db, "SELECT COUNT(*) FROM t")?, 20);
        let _ = db.exec("ROLLBACK TO s1; RELEASE s1; COMMIT")?;
        assert_eq!(w8x_int(db, "SELECT COUNT(*) FROM t")?, 10);
        assert_eq!(db.session.pager.edits.superseded.len() as u64, 0);
        // Full ROLLBACK retains committed frame (no extra disk read on next SELECT).
        let _ = db.exec("BEGIN")?;
        w8x_insert_rows(db, 11, 15)?;
        let _ = db.exec("ROLLBACK")?;
        let bytes_before = db.session.pager.bytes_read;
        assert_eq!(w8x_int(db, "SELECT COUNT(*) FROM t")?, 10);
        assert_eq!(db.session.pager.bytes_read, bytes_before);
        // No-op UPDATE keeps committed frame resident (dropped by same_as_committed).
        let _ = db.exec("UPDATE t SET v = v WHERE id = 1")?;
        let b2 = db.session.pager.bytes_read;
        assert_eq!(w8x_int(db, "SELECT v FROM t WHERE id = 1")?, 20);
        assert_eq!(db.session.pager.bytes_read, b2);
        // Shrink PRAGMA cache_size to 10 pages (MIN_CACHE_FRAMES) before and during a write tx with spills.
        let _ = db.exec("PRAGMA cache_size = 10")?;
        assert!(db.session.pager.pool.ceiling == 10 && db.session.pager.pool.frames.len() <= 10);
        w8x_insert_rows(db, 11, 600)?;
        assert!(db.session.pager.pool.frames.len() <= 10);
        let _ = db.exec("BEGIN")?;
        w8x_insert_rows(db, 601, 2500)?;
        let _ = db.exec("PRAGMA cache_size = 16")?;
        assert_eq!(db.session.pager.pool.ceiling, 16);
        let _ = db.exec("PRAGMA cache_size = 10")?;
        assert!(db.session.pager.pool.ceiling == 10 && db.session.pager.pool.frames.len() <= 10);
        let _ = db.exec("COMMIT")?;
        assert_eq!(w8x_int(db, "SELECT COUNT(*) FROM t")?, 2500);
        assert!(w8x_text(db, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

pub fn w8x_run_parity(path: &str, dir: &str, fast: bool) -> Result<(i64, i64, i64, i64), Error> {
    let mut db = Database::open_writer(path, dir)?;
    let out = 'try_11: {
        db.session.pager.fast_paths = fast;
        let _ = match db.exec("PRAGMA page_size=4096; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA wal_autocheckpoint=0") { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
        if !(match w8x_text(&mut db, "PRAGMA locking_mode=EXCLUSIVE", "exclusive") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        }) {
            break 'try_11 Err(Error::Corrupt);
        }
        let _ = match db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT NOT NULL)") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        match w8x_insert_rows(&mut db, 1, 250) {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        // Duplicate PK and NOT NULL constraints must fail cleanly in both modes.
        if !matches!(
            db.exec("INSERT INTO t VALUES(10, 0)"),
            Err(Error::Constraint)
        ) {
            break 'try_11 Err(Error::Corrupt);
        }
        if !matches!(
            db.exec("INSERT INTO t VALUES(999, NULL)"),
            Err(Error::Constraint)
        ) {
            break 'try_11 Err(Error::Corrupt);
        }
        // Out-of-order insert, UPDATE, DELETE, SAVEPOINT, and no-op UPDATE.
        let _ = match db.exec("DELETE FROM t WHERE id = 100") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        let _ = match db.exec("INSERT INTO t VALUES(100, 777)") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        let _ = match db.exec("UPDATE t SET v = v + 5 WHERE id = 50") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        let _ = match db.exec("UPDATE t SET v = v WHERE id = 51") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        let _ = match db.exec("BEGIN; SAVEPOINT s; INSERT INTO t VALUES(300, 1); DELETE FROM t WHERE id = 2; ROLLBACK TO s; RELEASE s; COMMIT") { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
        if !(match w8x_text(&mut db, "PRAGMA locking_mode=NORMAL", "normal") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        }) {
            break 'try_11 Err(Error::Corrupt);
        }
        let _ = match db.exec("INSERT INTO t VALUES(251, 5)") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        if !(match w8x_text(&mut db, "PRAGMA integrity_check", "ok") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        }) {
            break 'try_11 Err(Error::Corrupt);
        }
        let cnt = match w8x_int(&mut db, "SELECT COUNT(*) FROM t") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        let sum = match w8x_int(&mut db, "SELECT SUM(v) FROM t") {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        Ok((
            cnt,
            sum,
            db.session.pager.sql.total_changes,
            db.session.pager.sql.last_insert_rowid,
        ))
    };
    Database::close(db);
    match out {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

#[test]
fn fast_paths_1_and_0_produce_identical_state_and_counters_under_exclusive_wal() -> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8x-par")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let a = w8x_run_parity(&Str::from(format!("{dir}/fast")), dir, true)?;
        let b = w8x_run_parity(&Str::from(format!("{dir}/slow")), dir, false)?;
        assert!(a.0 == b.0 && a.1 == b.1 && a.2 == b.2 && a.3 == b.3);
        Ok(())
    }
}

/// Fails every sync once a truncate has succeeded, proving empty-TRUNCATE
/// failures after the cut poison the pager.
pub struct W8xSyncFailFs {
    cut: Rc<RefCell<u32>>,
}
impl W8xSyncFailFs {
    pub fn provide() -> Rc<Self> {
        let cut = Rc::new(RefCell::new(0));
        Rc::new(Self { cut })
    }
}
impl FsLayer for W8xSyncFailFs {
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        fs::truncate(fd, len)?;
        (|v: &mut u32| -> () {
            *v = 1;
        })(&mut *self.cut.borrow_mut());
        Ok(())
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        let failed = (|v: &mut u32| *v != 0)(&mut *self.cut.borrow_mut());
        if failed {
            return Err(io_error(IoKind::Other(libc::EIO), "sync"));
        }
        fs::sync(fd, how)
    }
}

#[test]
fn exclusive_wal_failed_sync_after_empty_truncate_poisons_pager() -> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8x-empty-trunc")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let db = Database::open_writer(&path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("PRAGMA page_size=4096; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")?;
        assert!(w8x_text(db, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT)")?;
        w8x_insert_rows(db, 1, 5)?;
        let _ = db.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
        assert_eq!(fs::stat(&Str::from(format!("{path}-wal")))?.len, 0);
        let Base::Wal(log) = db.session.pager.snap.base else {
            return Err(Error::Corrupt.into());
        };
        assert_eq!(log.committed.frames, 0);
        let mut torn = h_wal_header(4096, 7, 9);
        let junk: &[u8] = b"\x01\x02\x03\x04\x05\x06\x07\x08";
        torn.extend_from_slice(junk);
        let wfd = fs::open(&Str::from(format!("{path}-wal")), OpenHow::ReadWrite)?;
        let _wfd_guard = Scoped::new(wfd, close_quiet);
        let _ = fs::write_at(wfd, 0, &torn)?;
        assert!(fs::stat(&Str::from(format!("{path}-wal")))?.len > WAL_HEADER_LEN);
        let failed = {
            let _layer_0 = provide_fs(W8xSyncFailFs::provide());

            match 'try_12: {
                let _ = match checkpoint(&mut db.session.pager, Checkpoint::Truncate) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Io),
            }
        };
        assert!(failed);
        assert!(matches!(db.session.pager.phase, Phase::Poisoned));
        assert!(matches!(db.session.pager.wal_token, None));
        assert_eq!(fs::stat(&Str::from(format!("{path}-wal")))?.len, 0);
        Ok(())
    }
}
