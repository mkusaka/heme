use super::*;

// Targeted regression tests for WAL/SHM crash-recovery and fault-handling fixes
// in wal_write.blood and snapshot_guard.blood.
pub fn dr_apply_faults(m: &mut SimFs, f: SimFsFaults) {
    let eio_at = if f.eio_at == 0 {
        0u64
    } else {
        m.ops + f.eio_at
    };
    let read_eio_at = if f.read_eio_at == 0 {
        0u64
    } else {
        m.read_ops + f.read_eio_at
    };
    let meta_eio_at = if f.meta_eio_at == 0 {
        0u64
    } else {
        m.meta_ops + f.meta_eio_at
    };
    let short_write_at = if f.short_write_at == 0 {
        0u64
    } else {
        m.write_ops + f.short_write_at
    };
    if f.eintr_mask != 0 || f.eintr_mask != m.faults.eintr_mask {
        m.eintr_ops = 0;
    }
    m.faults = SimFsFaults {
        eio_at,
        space: f.space,
        eintr_mask: f.eintr_mask,
        read_eio_at,
        meta_eio_at,
        short_write_at,
        drop_dirty_on_sync_eio: f.drop_dirty_on_sync_eio,
        ordered_volatile: f.ordered_volatile,
        subsector_tear: f.subsector_tear,
    };
}

pub struct DrDisk {
    fs: Rc<RefCell<SimFs>>,
}
impl DrDisk {
    pub fn provide() -> Rc<Self> {
        let fs = Rc::new(RefCell::new(sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        })));
        Rc::new(Self { fs })
    }
}
impl Disk for DrDisk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        let mut got: Result<SimOut, IoError> = Err(io_error(IoKind::Invalid, ""));
        (|m: &mut SimFs| -> () {
            got = sim_fs_run(m, op);
        })(&mut *self.fs.borrow_mut());
        match got {
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        }
    }
    fn crash(&self, seed: u64) {
        (|m: &mut SimFs| sim_fs_crash(m, seed))(&mut *self.fs.borrow_mut());
    }
    fn crash_from(&self, t: &mut Tape) {
        (|m: &mut SimFs| sim_fs_crash_from(m, t))(&mut *self.fs.borrow_mut());
    }
    fn faults(&self, f: SimFsFaults) {
        (|m: &mut SimFs| dr_apply_faults(m, f))(&mut *self.fs.borrow_mut());
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        let f = sim_fs_faults_from(t, max_eio_op, max_space);
        (|m: &mut SimFs| dr_apply_faults(m, f))(&mut *self.fs.borrow_mut());
    }
}

/// Deterministic worst-case crash: `StrictReplay` over an empty tape yields 0
/// on every `pick(2)`, dropping every unsynced directory entry instead of
/// letting a seed's hash parity auto-sync `"/"`.
pub fn dr_crash_drop_all() {
    let mut tape = Tape::replaying_strict(&[]);
    {
        let got = service(&DISK).crash_from(&mut tape);
        got
    }
}

pub fn dr_clear() -> SimFsFaults {
    SimFsFaults {
        eio_at: 0,
        space: 0,
        eintr_mask: 0,
        read_eio_at: 0,
        meta_eio_at: 0,
        short_write_at: 0,
        drop_dirty_on_sync_eio: false,
        ordered_volatile: false,
        subsector_tear: false,
    }
}

pub fn dr_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let rs = db.query(sql)?;
    if !rs.rows.is_empty() && !rs.rows[0].vals.is_empty() {
        if let OwnedVal::Int(n) = &rs.rows[0].vals[0] {
            return Ok(*n);
        }
    }
    Err(Error::Corrupt)
}

pub fn dr_count(db: &mut Database, sql: &str) -> Result<u64, Error> {
    let rs = db.query(sql)?;
    Ok(rs.rows.len() as u64)
}

pub fn dr_make_unsynced_zero_wal(path: &str) -> Result<bool, Error> {
    let wal_path = format!("{path}-wal");
    for eio_at in 1u64..12 {
        let mut failed = false;
        let mut skipped = false;
        {
            let db = Database::open_writer(path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE IF NOT EXISTS t(k INTEGER PRIMARY KEY, v INTEGER)")?;
            let _ = db.exec("PRAGMA journal_mode=WAL")?;
            if matches!(fs::stat(&wal_path), Ok(_)) {
                skipped = true;
            } else {
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at,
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
                failed = matches!(db.exec("INSERT INTO t VALUES(15, 469137)"), Err(_));
                {
                    let arg_0 = dr_clear();
                    let got = service(&DISK).faults(arg_0);
                    got
                };
            }
        }
        if skipped {
            return Ok(false);
        }
        if !failed {
            return Ok(false);
        }
        let left_zero = match fs::stat(&wal_path) {
            Ok(st) => st.len == 0,
            Err(_) => false,
        };
        if left_zero {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn dr_check_dirsync_after_eio(
    run_checkpoint: bool,
    explicit_full: bool,
) -> Result<bool, Error> {
    let mut hit = false;
    for eio_at in 1u64..12 {
        let path = format!("/db_{eio_at}");
        let wal_path = format!("{path}-wal");
        let mut failed = false;
        let mut skipped = false;
        {
            let db = Database::open_writer(&path, "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INTEGER)")?;
            let _ = db.exec("PRAGMA journal_mode=WAL")?;
            if matches!(fs::stat(&wal_path), Ok(_)) {
                skipped = true;
            } else {
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at,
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
                failed = matches!(db.exec("INSERT INTO t VALUES(15, 469137)"), Err(_));
                {
                    let arg_0 = dr_clear();
                    let got = service(&DISK).faults(arg_0);
                    got
                };
            }
        }
        if skipped || !failed {
            continue;
        }
        let left_zero = match fs::stat(&wal_path) {
            Ok(st) => st.len == 0,
            Err(_) => false,
        };
        if !left_zero {
            continue;
        }
        hit = true;
        {
            let db2 = Database::open_writer(&path, "/")?;
            let mut db2_scope = Scoped::new(db2, Database::close);
            let db2 = &mut *db2_scope;
            if explicit_full {
                let _ = db2.exec("PRAGMA synchronous=FULL")?;
            }
            if run_checkpoint {
                let _ = db2.exec("PRAGMA wal_checkpoint(PASSIVE)")?;
            }
            let _ = db2.exec("INSERT INTO t VALUES(7, 521479)")?;
            dr_crash_drop_all();
        }
        {
            let db3 = Database::open_writer(&path, "/")?;
            let mut db3_scope = Scoped::new(db3, Database::close);
            let db3 = &mut *db3_scope;
            let cnt = dr_count(db3, "SELECT v FROM t WHERE k = 7")?;
            let val = dr_int(db3, "SELECT v FROM t WHERE k = 7")?;
            if cnt != 1 || val != 521479 {
                return Err(Error::Corrupt);
            }
        }
    }
    Ok(hit)
}

pub fn dr_open_wal_pager_no_log() -> Result<Pager, Error> {
    lp_seed("/db", &FIXTURE_BASIC)?;
    {
        let p0 = lp_open("/db", "/", 8)?;
        let mut p0_scope = Scoped::new(p0, Pager::close);
        let p0 = &mut *p0_scope;
        let mut cfg = Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        };
        change_mode(p0, MainMode::Wal, &mut cfg)?;
    }
    lp_open("/db", "/", 8)
}

pub fn dr_fail_adopt_dirsync(p: &mut Pager) -> bool {
    for eio_at in 1u64..6 {
        {
            let got = service(&DISK).faults(SimFsFaults {
                eio_at,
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
        let r = 'try_1: {
            match adopt(p, LogUse::Append) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(true)
        };
        {
            let arg_0 = dr_clear();
            let got = service(&DISK).faults(arg_0);
            got
        };
        if matches!(r, Err(_)) && matches!(p.files.wal, Some(_)) {
            return true;
        }
    }
    false
}

pub fn dr_fail_begin_gen_dirsync(p: &mut Pager) -> Result<bool, Error> {
    adopt(p, LogUse::Keep)?;
    if matches!(p.files.wal, Some(_)) || !matches!(ww_log(p)?.handoff, Handoff::Adopted) {
        return Ok(false);
    }
    for eio_at in 1u64..6 {
        {
            let got = service(&DISK).faults(SimFsFaults {
                eio_at,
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
        let r = 'try_2: {
            match begin_generation(p) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(true)
        };
        {
            let arg_0 = dr_clear();
            let got = service(&DISK).faults(arg_0);
            got
        };
        if matches!(r, Err(_)) && matches!(p.files.wal, Some(_)) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[test]
fn dst_regress_1_reopened_unsynced_0_byte_wal_syncs_parent_before_acknowledging_full_commit()
-> TestResult {
    // Negative control: dr_crash_drop_all drops the unsynced 0-byte WAL when no reopen commits.
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let made = dr_make_unsynced_zero_wal("/db")?;
            assert!(made);
            dr_crash_drop_all();
            let gone = matches!(fs::stat("/db-wal"), Err(_));
            assert!(gone);
        }
    }
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            assert!(dr_check_dirsync_after_eio(false, false)?);
        }
    }
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            assert!(dr_check_dirsync_after_eio(true, false)?);
        }
    }
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            assert!(dr_check_dirsync_after_eio(false, true)?);
            Ok(())
        }
    }
}

#[test]
fn dst_regress_1b_retrying_adopt_after_sync_parent_eio_on_same_handle_still_drains_parent()
-> TestResult {
    // Negative control: without retrying adopt, worst-case crash drops /db-wal.
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let p = dr_open_wal_pager_no_log()?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert!(matches!(p.files.wal, None));
            assert!(dr_fail_adopt_dirsync(p));
            let log = ww_log(p)?;
            assert!(matches!(log.handoff, Handoff::Inherited));
            dr_crash_drop_all();
            assert!(matches!(fs::stat("/db-wal"), Err(_)));
        }
    }
    // Positive case: retrying adopt on the same handle drains the parent directory.
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let p = dr_open_wal_pager_no_log()?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert!(dr_fail_adopt_dirsync(p));
            let st1 = fs::stat("/db-wal")?;
            assert_eq!(st1.len, 0);
            adopt(p, LogUse::Append)?;
            let log = ww_log(p)?;
            assert!(matches!(log.handoff, Handoff::Adopted));
            dr_crash_drop_all();
            let st2 = fs::stat("/db-wal")?;
            assert_eq!(st2.len, 0);
            Ok(())
        }
    }
}

#[test]
fn dst_regress_1c_begin_generation_resets_handoff_on_sync_parent_eio_and_drains_on_retry()
-> TestResult {
    // Negative control: without retry, worst-case crash drops /db-wal.
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let p = dr_open_wal_pager_no_log()?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let injected = dr_fail_begin_gen_dirsync(p)?;
            assert!(injected);
            let log = ww_log(p)?;
            assert!(matches!(log.handoff, Handoff::Inherited));
            dr_crash_drop_all();
            assert!(matches!(fs::stat("/db-wal"), Err(_)));
        }
    }
    // Positive case: retrying begin_generation on the same handle drains the parent directory.
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let p = dr_open_wal_pager_no_log()?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let injected = dr_fail_begin_gen_dirsync(p)?;
            assert!(injected);
            let log0 = ww_log(p)?;
            assert!(matches!(log0.handoff, Handoff::Inherited));
            begin_generation(p)?;
            let log1 = ww_log(p)?;
            assert!(matches!(log1.handoff, Handoff::Adopted));
            dr_crash_drop_all();
            let st = fs::stat("/db-wal")?;
            assert_eq!(st.len, WAL_HEADER_LEN);
            Ok(())
        }
    }
}

#[test]
fn dst_regress_2_guard_recover_treats_torn_zeroed_and_multi_page_zeroed_wal_as_empty() -> TestResult
{
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            {
                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 10); PRAGMA wal_checkpoint(TRUNCATE)")?;
            }
            // 32-byte all-zero WAL header.
            let _ = fs::remove("/db-shm");
            fs::write("/db-wal", &vec![0; WAL_HEADER_LEN as usize])?;
            {
                let d1 = Database::open_writer("/db", "/")?;
                let mut d1_scope = Scoped::new(d1, Database::close);
                let d1 = &mut *d1_scope;
                let p1 = sample_published(&mut d1.session.pager)?;
                assert!(matches!(p1, Some(v1) if v1.end == 0));
                let r1 = dr_int(d1, "SELECT v FROM t WHERE k = 1")?;
                assert_eq!(r1, 10);
                let _ = d1.exec("INSERT INTO t VALUES(2, 20); PRAGMA wal_checkpoint(TRUNCATE)")?;
            }
            // 32-byte torn WAL header (trailing bytes 27..31 zeroed).
            let _ = fs::remove("/db-shm");
            let mut torn = h_wal_header(4096, 1, 2);
            for k in 27u64..32 {
                torn[k as usize] = 0;
            }
            fs::write("/db-wal", &torn)?;
            {
                let d2 = Database::open_writer("/db", "/")?;
                let mut d2_scope = Scoped::new(d2, Database::close);
                let d2 = &mut *d2_scope;
                let p2 = sample_published(&mut d2.session.pager)?;
                assert!(matches!(p2, Some(v2) if v2.end == 0));
                let r2 = dr_int(d2, "SELECT v FROM t WHERE k = 2")?;
                assert_eq!(r2, 20);
            }
            // Multi-page zero-extended WAL (32-byte header + 1 frame = 4,152 bytes).
            let _ = fs::remove("/db-shm");
            fs::write(
                "/db-wal",
                &vec![0; (WAL_HEADER_LEN + WAL_FRAME_HEADER_LEN + 4096) as usize],
            )?;
            {
                let mut d3 = Database::open_writer("/db", "/")?;
                let result: Result<_, AnyError> = (|| {
                    let p3 = sample_published(&mut d3.session.pager)?;
                    assert!(matches!(p3, Some(v3) if v3.end == 0));
                    let _ = d3.exec("INSERT INTO t VALUES(3, 30)")?;
                    let r3 = dr_int(&mut d3, "SELECT v FROM t WHERE k = 3")?;
                    assert_eq!(r3, 30);
                    Ok(())
                })();
                close_database_with(d3, WalClose::Keep);
                result?;
            }
            // Valid WAL with a stale idle /db-shm present preserves committed frames.
            fs::write("/db-shm", &vec![0; GUARD_SHM_REGION as usize])?;
            assert!(fs::exists("/db-shm")?);
            {
                let d3b = Database::open_writer("/db", "/")?;
                let mut d3b_scope = Scoped::new(d3b, Database::close);
                let d3b = &mut *d3b_scope;
                let p3b = sample_published(&mut d3b.session.pager)?;
                assert!(matches!(p3b, Some(v3b) if v3b.end >= 1));
                let r3b = dr_int(d3b, "SELECT v FROM t WHERE k = 3")?;
                assert_eq!(r3b, 30);
            }
            // Checksum-valid mismatched WAL page_size still fails closed with Corrupt.
            let _ = fs::remove("/db-shm");
            fs::write("/db-wal", &h_wal_header(8192, 1, 2))?;
            let bad_ps: Result<bool, Error> = 'try_3: {
                let d4p = match Database::open_writer("/db", "/") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                let mut d4p_scope = Scoped::new(d4p, Database::close);
                let d4p = &mut *d4p_scope;
                Ok(true)
            };
            assert!(matches!(bad_ps, Err(Error::Corrupt)));
            // Checksum-valid unsupported WAL version still fails closed.
            let _ = fs::remove("/db-shm");
            fs::write("/db-wal", &da_wal_header(WAL_VERSION + 1))?;
            let bad: Result<bool, Error> = 'try_4: {
                let d4 = match Database::open_writer("/db", "/") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                let mut d4_scope = Scoped::new(d4, Database::close);
                let d4 = &mut *d4_scope;
                Ok(true)
            };
            assert!(matches!(bad, Err(Error::Unsupported)));
            Ok(())
        }
    }
}

#[test]
fn dst_regress_3_short_write_on_fd_backed_shm_areadmark_restores_unused_mark_and_does_not_wedge_writer()
-> TestResult {
    let mut saw_restored_unused = false;
    for sw in 1u64..14 {
        {
            let _layer_0 = provide(&DISK, DrDisk::provide());

            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                // Create table before enabling WAL so mxFrame == 0 and aReadMark[1] == 0xffff_ffff.
                let _ = db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT, pad TEXT); PRAGMA journal_mode=WAL")?;
                let pre_shm = fs::read("/db-shm")?;
                let pre_m1 = le32(&pre_shm, GUARD_SHM_MARKS + 4)?;
                assert_eq!(pre_m1, GUARD_MARK_UNUSED);
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at: 0,
                        space: 0,
                        short_write_at: sw,
                        eintr_mask: 0,
                        read_eio_at: 0,
                        meta_eio_at: 0,
                        drop_dirty_on_sync_eio: false,
                        ordered_volatile: false,
                        subsector_tear: false,
                    });
                    got
                };
                let res = db.exec("INSERT OR REPLACE INTO t VALUES(27, 788781, 'bbbbbbbb')");
                {
                    let arg_0 = dr_clear();
                    let got = service(&DISK).faults(arg_0);
                    got
                };
                if matches!(res, Ok(_)) {
                    let shm = fs::read("/db-shm")?;
                    if shm.len() as u64 >= GUARD_SHM_PREFIX {
                        let end = le32(&shm, 16)?;
                        let m1 = le32(&shm, GUARD_SHM_MARKS + 4)?;
                        if end >= 1 && m1 == GUARD_MARK_UNUSED {
                            saw_restored_unused = true;
                        }
                        for i in 1u64..GUARD_SHM_READERS {
                            let mark = le32(&shm, GUARD_SHM_MARKS + i * 4)?;
                            assert!((mark == GUARD_MARK_UNUSED || mark <= end));
                        }
                    }
                    let _ = db.exec("INSERT OR REPLACE INTO t VALUES(28, 99, 'ok')")?;
                    let _ = db.exec("BEGIN DEFERRED")?;
                    let v27 = dr_int(db, "SELECT v FROM t WHERE k = 27")?;
                    let v28 = dr_int(db, "SELECT v FROM t WHERE k = 28")?;
                    assert!(v27 == 788781 && v28 == 99);
                    let _ = db.exec("COMMIT")?;
                }
            }
        }
    }
    assert!(saw_restored_unused);
    Ok(())
}

#[test]
fn dst_regress_3c_guard_take_slot_restores_prev_mark_when_upgrading_a_kept_slot_fails_short_write()
-> TestResult {
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); PRAGMA journal_mode=WAL; INSERT INTO t VALUES(1, 10); INSERT INTO t VALUES(2, 20)")?;
            release_read_lock(&mut db.session.pager);
            let Some(shm) = db.session.pager.files.shm else {
                return Err(Error::Io.into());
            };
            let fd = Fd(shm.raw);
            // Set aReadMark[1] = 1 and hold a shared lock on slot 1 while mxFrame >= 2.
            let prev = 1u32;
            assert!(guard_try_lock(
                fd,
                FlockMode::RangeExclusive {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1
                }
            )?);
            guard_write_u32(fd, GUARD_SHM_MARKS + 4, prev)?;
            assert!(guard_try_lock(
                fd,
                FlockMode::RangeShared {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1
                }
            )?);
            let result: Result<_, AnyError> = (|| {
                let none = no_shm_maps();
                let mut none_scope = Scoped::new(none, drop_shm_maps);
                let none = &mut *none_scope;
                let mut before = Bytes::new();
                let idx = guard_read_index(fd, none, &mut before)?;
                assert!(idx.published.end >= 2);
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at: 0,
                        space: 0,
                        short_write_at: 1,
                        eintr_mask: 0,
                        read_eio_at: 0,
                        meta_eio_at: 0,
                        drop_dirty_on_sync_eio: false,
                        ordered_volatile: false,
                        subsector_tear: false,
                    });
                    got
                };
                let got =
                    guard_take_slot(fd, none, &before, idx.published.end, true, Some(1), &None);
                {
                    let arg_0 = dr_clear();
                    let got = service(&DISK).faults(arg_0);
                    got
                };
                assert!(matches!(got, Err(Error::Io)));
                let after_shm = fs::read("/db-shm")?;
                let m1 = le32(&after_shm, GUARD_SHM_MARKS + 4)?;
                assert_eq!(m1, prev);
                Ok(())
            })();
            let _ = fs::lock(
                fd,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1,
                },
            );
            result
        }
    }
}

pub const DR_IO_PASS: u8 = 0;

pub const DR_IO_PARTIAL: u8 = 1;

pub const DR_IO_ZERO: u8 = 2;

pub const DR_IO_OVER: u8 = 3;

pub const DR_IO_WRITE_EINTR: u8 = 4;

pub const DR_IO_READ_EINTR: u8 = 5;

#[derive(Clone, Copy, Debug)]
pub struct DrIoState {
    pub mode: u8,
    pub remaining: u64,
    pub write_calls: u64,
    pub read_calls: u64,
}

pub trait DrIoCtrl {
    fn set(&self, mode: u8, remaining: u64);
    fn write_calls(&self) -> u64;
    fn read_calls(&self) -> u64;
    fn step_write(&self, len: u64) -> Result<u64, IoError>;
    fn step_read(&self) -> Result<(), IoError>;
}
pub static DR_IO_CTRL: Service<dyn DrIoCtrl> = Service::new();

pub struct DrIoCtrlMem {
    st: Rc<RefCell<DrIoState>>,
}
impl DrIoCtrlMem {
    pub fn provide() -> Rc<Self> {
        let st = Rc::new(RefCell::new(DrIoState {
            mode: 0,
            remaining: 0,
            write_calls: 0,
            read_calls: 0,
        }));
        Rc::new(Self { st })
    }
}
impl DrIoCtrl for DrIoCtrlMem {
    fn set(&self, mode: u8, remaining: u64) {
        (|s: &mut DrIoState| -> () {
            *s = DrIoState {
                mode,
                remaining,
                write_calls: 0,
                read_calls: 0,
            };
        })(&mut *self.st.borrow_mut());
    }
    fn write_calls(&self) -> u64 {
        (|s: &mut DrIoState| s.write_calls)(&mut *self.st.borrow_mut())
    }
    fn read_calls(&self) -> u64 {
        (|s: &mut DrIoState| s.read_calls)(&mut *self.st.borrow_mut())
    }
    fn step_write(&self, len: u64) -> Result<u64, IoError> {
        let mut out: Result<u64, IoError> = Ok(len);
        (|s: &mut DrIoState| -> () {
            s.write_calls += 1;
            if s.mode == DR_IO_PARTIAL {
                out = Ok(if len > 0 { 1 } else { 0 });
            } else if s.mode == DR_IO_ZERO {
                out = Ok(0);
            } else if s.mode == DR_IO_OVER {
                out = Ok(len + 1);
            } else if s.mode == DR_IO_WRITE_EINTR && s.remaining > 0 {
                s.remaining -= 1;
                out = Err(io_of(libc::EINTR, ""));
            }
        })(&mut *self.st.borrow_mut());
        match out {
            Ok(n) => Ok(n),
            Err(e) => Err(e),
        }
    }
    fn step_read(&self) -> Result<(), IoError> {
        let mut eintr = false;
        (|s: &mut DrIoState| -> () {
            s.read_calls += 1;
            if s.mode == DR_IO_READ_EINTR && s.remaining > 0 {
                s.remaining -= 1;
                eintr = true;
            }
        })(&mut *self.st.borrow_mut());
        if eintr {
            return Err(io_of(libc::EINTR, ""));
        };
        Ok(())
    }
}

pub struct DrIoFs {}
impl DrIoFs {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self {})
    }
}
impl FsLayer for DrIoFs {
    fn native(&self) -> bool {
        false
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        {
            let got = service(&DR_IO_CTRL).step_read();
            got
        }?;
        fs::read_at(fd, at, len, into)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        let want = {
            let arg_0 = bytes.len() as u64;
            let got = service(&DR_IO_CTRL).step_write(arg_0);
            got
        }?;
        if want == 0 || want > bytes.len() as u64 {
            return Ok(want);
        }
        let _ = fs::write_at(fd, at, &bytes[..want as usize])?;
        Ok(want)
    }
}

#[test]
fn dst_regress_3b_guard_write_exact_and_guard_append_fd_cover_partial_zero_overflow_and_eintr_limit()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let _layer_1 = provide(&DR_IO_CTRL, DrIoCtrlMem::provide());

        fs::write("/f", &vec![0; 8])?;
        let fd = fs::open("/f", OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, close_quiet);
        {
            let _layer_0 = provide(&FS, DrIoFs::provide());

            // Partial writes (.Ok(1)) chain until all 4 bytes are written.
            {
                let got = service(&DR_IO_CTRL).set(DR_IO_PARTIAL, 0);
                got
            };
            let payload: &[u8] = b"\x11\x22\x33\x44";
            guard_write_exact(fd, 2, payload)?;
            assert_eq!(
                {
                    let got = service(&DR_IO_CTRL).write_calls();
                    got
                },
                4
            );
            let got = fs::read("/f")?;
            assert!(got[2] == 0x11 && got[3] == 0x22 && got[4] == 0x33 && got[5] == 0x44);
            // Zero-byte write fails Error.Io.
            {
                let got = service(&DR_IO_CTRL).set(DR_IO_ZERO, 0);
                got
            };
            let z = 'try_5: {
                match guard_write_exact(fd, 0, payload) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(true)
            };
            assert!(matches!(z, Err(Error::Io)));
            // Over-length write return fails Error.Io.
            {
                let got = service(&DR_IO_CTRL).set(DR_IO_OVER, 0);
                got
            };
            let ov = 'try_6: {
                match guard_write_exact(fd, 0, payload) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(true)
            };
            assert!(matches!(ov, Err(Error::Io)));
            // EINTR retry below limit succeeds.
            {
                let got = service(&DR_IO_CTRL).set(DR_IO_WRITE_EINTR, 3);
                got
            };
            let payload2: &[u8] = b"\xaa\xbb\xcc\xdd";
            guard_write_exact(fd, 0, payload2)?;
            assert_eq!(
                {
                    let got = service(&DR_IO_CTRL).write_calls();
                    got
                },
                4
            );
            let got2 = fs::read("/f")?;
            assert!(got2[0] == 0xaa && got2[1] == 0xbb && got2[2] == 0xcc && got2[3] == 0xdd);
            // Consecutive EINTR exceeding GUARD_EINTR_LIMIT fails Error.Io on write.
            {
                let got = service(&DR_IO_CTRL).set(DR_IO_WRITE_EINTR, GUARD_EINTR_LIMIT + 1);
                got
            };
            let we = 'try_7: {
                match guard_write_exact(fd, 0, payload) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(true)
            };
            assert!(
                matches!(we, Err(Error::Io)) && {
                    let got = service(&DR_IO_CTRL).write_calls();
                    got
                } == GUARD_EINTR_LIMIT + 1
            );
            // Consecutive EINTR exceeding GUARD_EINTR_LIMIT fails Error.Io (not Busy) on read.
            {
                let got = service(&DR_IO_CTRL).set(DR_IO_READ_EINTR, GUARD_EINTR_LIMIT + 1);
                got
            };
            let mut dst = Bytes::new();
            let re = 'try_8: {
                match guard_append_fd(fd, 0, 4, &mut dst) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(true)
            };
            assert!(
                matches!(re, Err(Error::Io)) && {
                    let got = service(&DR_IO_CTRL).read_calls();
                    got
                } == GUARD_EINTR_LIMIT + 1
            );
            {
                let got = service(&DR_IO_CTRL).set(DR_IO_PASS, 0);
                got
            };
            Ok(())
        }
    }
}

#[test]
fn dst_regress_4_sample_published_retries_eintr_propagates_eio_and_returns_none_on_torn_header()
-> TestResult {
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ =
                db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(k INT); INSERT INTO t VALUES(1)")?;
            let none = no_shm_maps();
            let mut none_scope = Scoped::new(none, drop_shm_maps);
            let none = &mut *none_scope;
            let base = sample_published(&mut db.session.pager)?;
            let Some(pub0) = base else {
                return Err(Error::Corrupt.into());
            };
            assert!(pub0.end >= 1);
            // EINTR is retried transparently in guard_append_fd.
            {
                let got = service(&DISK).faults(SimFsFaults {
                    eio_at: 0,
                    space: 0,
                    eintr_mask: 0x3f,
                    read_eio_at: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                got
            };
            let after_eintr = sample_published(&mut db.session.pager)?;
            {
                let arg_0 = dr_clear();
                let got = service(&DISK).faults(arg_0);
                got
            };
            assert!(after_eintr == Some(pub0));
            {
                let got = service(&DISK).faults(SimFsFaults {
                    eio_at: 0,
                    space: 0,
                    eintr_mask: 0x3f,
                    read_eio_at: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                got
            };
            let mapped_eintr = sample_published_mapped(&mut db.session.pager, none)?;
            {
                let arg_0 = dr_clear();
                let got = service(&DISK).faults(arg_0);
                got
            };
            assert!(mapped_eintr == Some(pub0));
            // Genuine read EIO propagates as Error.Io, never Error.Busy.
            {
                let got = service(&DISK).faults(SimFsFaults {
                    eio_at: 0,
                    space: 0,
                    read_eio_at: 1,
                    eintr_mask: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                got
            };
            let got_io = sample_published(&mut db.session.pager);
            {
                let arg_0 = dr_clear();
                let got = service(&DISK).faults(arg_0);
                got
            };
            assert!(matches!(got_io, Err(Error::Io)));
            {
                let got = service(&DISK).faults(SimFsFaults {
                    eio_at: 0,
                    space: 0,
                    read_eio_at: 1,
                    eintr_mask: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                got
            };
            let mapped_io = sample_published_mapped(&mut db.session.pager, none);
            {
                let arg_0 = dr_clear();
                let got = service(&DISK).faults(arg_0);
                got
            };
            assert!(matches!(mapped_io, Err(Error::Io)));
            {
                let got = service(&DISK).faults(SimFsFaults {
                    eio_at: 0,
                    space: 0,
                    read_eio_at: 1,
                    eintr_mask: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                got
            };
            let val_io: Result<bool, Error> = 'try_9: {
                match validate_shm_frontier(&mut db.session.pager, pub0.end, pub0.salt1, pub0.salt2)
                {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(true)
            };
            {
                let arg_0 = dr_clear();
                let got = service(&DISK).faults(arg_0);
                got
            };
            assert!(matches!(val_io, Err(Error::Io)));
            // Torn header (copy 1 != copy 2) still returns .None and maps to Error.Busy.
            let mut shm_bytes = fs::read("/db-shm")?;
            shm_bytes[0] = shm_bytes[0] ^ 1;
            {
                let fd = fs::open("/db-shm", OpenHow::ReadWrite)?;
                let _fd_guard = Scoped::new(fd, close_quiet);
                let _ = fs::write_at(fd, 0, &(&shm_bytes)[..1])?;
            }
            let torn = sample_published(&mut db.session.pager)?;
            let torn_mapped = sample_published_mapped(&mut db.session.pager, none)?;
            assert!(matches!(torn, None) && matches!(torn_mapped, None));
            let val_busy: Result<bool, Error> = 'try_10: {
                match validate_shm_frontier(&mut db.session.pager, pub0.end, pub0.salt1, pub0.salt2)
                {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(true)
            };
            assert!(matches!(val_busy, Err(Error::Busy)));
            Ok(())
        }
    }
}

#[test]
fn dst_regress_4b_refresh_writer_locked_in_propagates_eio_and_returns_busy_on_torn_header()
-> TestResult {
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ =
                db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(k INT); INSERT INTO t VALUES(1)")?;
            assert!(matches!(
                db.session.pager.lease.access,
                Access::SharedWriter
            ));
            assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
            let none = no_shm_maps();
            let mut none_scope = Scoped::new(none, drop_shm_maps);
            let none = &mut *none_scope;
            acquire_wal_write_lock(&mut db.session.pager)?;
            let result: Result<_, AnyError> = (|| {
                assert!(!refresh_writer_locked_in(&mut db.session.pager, none)?);
                // Genuine -shm read EIO propagates as Error.Io, never Error.Busy.
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at: 0,
                        space: 0,
                        read_eio_at: 1,
                        eintr_mask: 0,
                        meta_eio_at: 0,
                        short_write_at: 0,
                        drop_dirty_on_sync_eio: false,
                        ordered_volatile: false,
                        subsector_tear: false,
                    });
                    got
                };
                let got_io = refresh_writer_locked_in(&mut db.session.pager, none);
                {
                    let arg_0 = dr_clear();
                    let got = service(&DISK).faults(arg_0);
                    got
                };
                assert!(matches!(got_io, Err(Error::Io)));
                assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
                // Genuine torn header (copy 1 != copy 2) still returns Error.Busy.
                let mut shm_bytes = fs::read("/db-shm")?;
                shm_bytes[0] = shm_bytes[0] ^ 1;
                {
                    let fd = fs::open("/db-shm", OpenHow::ReadWrite)?;
                    let _fd_guard = Scoped::new(fd, close_quiet);
                    let _ = fs::write_at(fd, 0, &(&shm_bytes)[..1])?;
                }
                let got_busy = refresh_writer_locked_in(&mut db.session.pager, none);
                assert!(matches!(got_busy, Err(Error::Busy)));
                Ok(())
            })();
            release_wal_write_lock(&mut db.session.pager);
            result
        }
    }
}

#[test]
fn dst_regress_trace_faults_preserves_optional_simfsfaults_fields_and_rebases_counters()
-> TestResult {
    let mut st = trace_state();
    st.sim.ops = 10;
    st.sim.read_ops = 20;
    st.sim.meta_ops = 30;
    st.sim.write_ops = 40;
    st.sim.eintr_ops = 5;
    trace_faults(
        &mut st,
        SimFsFaults {
            eio_at: 2,
            space: 4096,
            eintr_mask: 0x5,
            read_eio_at: 3,
            meta_eio_at: 4,
            short_write_at: 5,
            drop_dirty_on_sync_eio: true,
            ordered_volatile: true,
            subsector_tear: true,
        },
    );
    assert_eq!(st.sim.faults.eio_at, 12);
    assert_eq!(st.sim.faults.space, 4096);
    assert_eq!(st.sim.faults.eintr_mask, 0x5);
    assert_eq!(st.sim.faults.read_eio_at, 23);
    assert_eq!(st.sim.faults.meta_eio_at, 34);
    assert_eq!(st.sim.faults.short_write_at, 45);
    assert!(st.sim.faults.drop_dirty_on_sync_eio);
    assert!(st.sim.faults.ordered_volatile);
    assert!(st.sim.faults.subsector_tear);
    assert_eq!(st.sim.eintr_ops, 0);
    // Zero counters stay disabled instead of rebasing to current op counts.
    trace_faults(
        &mut st,
        SimFsFaults {
            eio_at: 0,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        },
    );
    assert_eq!(st.sim.faults.eio_at, 0);
    assert_eq!(st.sim.faults.read_eio_at, 0);
    assert_eq!(st.sim.faults.meta_eio_at, 0);
    assert_eq!(st.sim.faults.short_write_at, 0);
    assert!(!st.sim.faults.drop_dirty_on_sync_eio);
    assert!(!st.sim.faults.ordered_volatile);
    assert!(!st.sim.faults.subsector_tear);
    // End-to-end TraceDisk propagates and rebases read_eio_at after prior reads.
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            fs::write("/tf.bin", b"hello")?;
            let first = fs::read("/tf.bin")?;
            assert_eq!(first.len() as u64, 5);
            {
                let got = service(&DISK).faults(SimFsFaults {
                    eio_at: 0,
                    space: 0,
                    read_eio_at: 1,
                    eintr_mask: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                got
            };
            let failed = fs::read("/tf.bin");
            assert!(matches!(failed, Err(_)));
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
            let after = fs::read("/tf.bin")?;
            assert_eq!(after.len() as u64, 5);
            Ok(())
        }
    }
}

pub fn open_shared_wal_no_log() -> Result<Database, Error> {
    match wr_seed_wal_without_sidecars("/db") {
        Ok(()) => {}
        Err(_) => return Err(Error::Io),
    };
    // Persist the removal of the seed -wal/-shm entries so a later crash cannot resurrect them.
    sync_parent("/db")?;
    let db = Database::open_writer("/db", "/")?;
    let mut db = Scoped::new(db, Database::close);
    if !matches!(db.session.pager.lease.access, Access::SharedWriter)
        || !matches!(db.session.pager.lease.guard, Guard::Live(_))
        || !matches!(db.session.pager.files.wal, None)
        || !matches!(ww_log(&db.session.pager)?.handoff, Handoff::Inherited)
    {
        return Err(Error::Corrupt);
    }
    Ok(db.release())
}

pub fn touch_empty_wal(path: &str) -> Result<(), Error> {
    let fd = fs::open(path, OpenHow::CreateNew).map_err(|_| Error::Io)?;
    close_quiet(fd);
    Ok(())
}

pub fn prepare_shared_gen(p: &mut Pager) -> Result<(), Error> {
    if !p.tx_write_lock {
        acquire_wal_write_lock(p)?;
    }
    if !{
        let log = ww_log(p)?;
        let deadline = guard_deadline(p);
        prepare_generation(p, log, deadline)
    }? {
        return Err(Error::Busy);
    };
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirSyncPoint {
    PreWrite,
    PostHeader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirSyncRecovery {
    CrashImmediately,
    RetryThenCrash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdoptPath {
    AutocommitRefresh,
    DirectAdopt,
    AppendLogInTx,
}

pub fn run_adopted_begin_gen_dirsync(
    point: DirSyncPoint,
    recovery: DirSyncRecovery,
) -> Result<bool, Error> {
    let header = if matches!(point, DirSyncPoint::PostHeader) {
        HeaderDrain::Drain
    } else {
        HeaderDrain::Defer
    };
    let want_len = if matches!(point, DirSyncPoint::PostHeader) {
        WAL_HEADER_LEN
    } else {
        0
    };
    for eio_at in 1u64..10 {
        let mut matched = false;
        {
            let _layer_0 = provide(&DISK, TraceDisk::provide());

            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                let db = open_shared_wal_no_log()?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                adopt(&mut db.session.pager, LogUse::Keep)?;
                if matches!(db.session.pager.files.wal, Some(_)) {
                    return Err(Error::Corrupt);
                }
                let log_pre = ww_log(&db.session.pager)?;
                if !matches!(log_pre.handoff, Handoff::Adopted)
                    || !matches!(log_pre.stable, Durability::Unknown)
                {
                    return Err(Error::Corrupt);
                }
                touch_empty_wal("/db-wal")?;
                prepare_shared_gen(&mut db.session.pager)?;
                let t0 = trace_lines()?.len() as u64;
                {
                    let got = service(&DISK).faults(SimFsFaults {
                        eio_at,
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
                let r = write_generation(&mut db.session.pager, header);
                {
                    let arg_0 = dr_clear();
                    let got = service(&DISK).faults(arg_0);
                    got
                };
                let lines = trace_lines()?;
                let tail = &(&lines)[t0 as usize..lines.len()];
                if matches!(r, Err(_))
                    && matches!(db.session.pager.files.wal, Some(_))
                    && lp_first(tail, "EIO sync /") < tail.len() as u64
                {
                    let st = fs::stat("/db-wal").map_err(|_| Error::Io)?;
                    if st.len != want_len {
                        return Err(Error::Corrupt);
                    }
                    let log0 = ww_log(&db.session.pager)?;
                    if !matches!(log0.handoff, Handoff::Inherited)
                        || !matches!(log0.stable, Durability::Unknown)
                    {
                        return Err(Error::Corrupt);
                    }
                    match recovery {
                        DirSyncRecovery::RetryThenCrash => {
                            begin_generation(&mut db.session.pager)?;
                            let log1 = ww_log(&db.session.pager)?;
                            if !matches!(log1.handoff, Handoff::Adopted) {
                                return Err(Error::Corrupt);
                            }
                            dr_crash_drop_all();
                            let st2 = fs::stat("/db-wal").map_err(|_| Error::Io)?;
                            if st2.len != WAL_HEADER_LEN {
                                return Err(Error::Corrupt);
                            }
                        }
                        DirSyncRecovery::CrashImmediately => {
                            dr_crash_drop_all();
                            if !matches!(fs::stat("/db-wal"), Err(_)) {
                                return Err(Error::Corrupt);
                            }
                        }
                    }
                    matched = true;
                }
            }
        }
        if matched {
            return Ok(true);
        }
    }
    Ok(false)
}

#[test]
fn dst_regress_5_peer_adopted_wal_drains_before_write_and_reverts_handoff_on_sync_parent_eio()
-> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    // 1. adopt(.Append) tolerates a peer-created -wal (no spurious Busy) and syncs -wal before parent.
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = open_shared_wal_no_log()?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            touch_empty_wal("/db-wal")?;
            assert!(matches!(
                check_lease_names(&db.session.pager),
                Err(Error::Busy)
            ));
            let t0 = trace_lines()?.len() as u64;
            adopt(&mut db.session.pager, LogUse::Append)?;
            assert!(matches!(db.session.pager.files.wal, Some(_)));
            let log = ww_log(&db.session.pager)?;
            assert!(
                matches!(log.handoff, Handoff::Adopted) && matches!(log.stable, Durability::Empty)
            );
            let lines = trace_lines()?;
            let tail = &(&lines)[t0 as usize..lines.len()];
            let sw = lp_first(tail, "sync /db-wal");
            let sp = lp_first(tail, "sync /");
            assert!(sw < sp && sp < tail.len() as u64);
            dr_crash_drop_all();
            let st1 = fs::stat("/db-wal")?;
            assert_eq!(st1.len, 0);
        }
    }
    // 2. adopt(.Keep) re-attempts adopt_live_wal_sidecar and drains -wal before parent;
    //    adopt(.Retire) still rejects an unowned peer-created -wal with Busy.
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = open_shared_wal_no_log()?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            touch_empty_wal("/db-wal")?;
            let t0 = trace_lines()?.len() as u64;
            assert!(matches!(adopt(&mut db.session.pager, LogUse::Keep), Ok(_)));
            assert!(matches!(db.session.pager.files.wal, Some(_)));
            let log = ww_log(&db.session.pager)?;
            assert!(
                matches!(log.handoff, Handoff::Adopted) && matches!(log.stable, Durability::Empty)
            );
            let lines = trace_lines()?;
            let tail = &(&lines)[t0 as usize..lines.len()];
            let sw = lp_first(tail, "sync /db-wal");
            let sp = lp_first(tail, "sync /");
            assert!(sw < sp && sp < tail.len() as u64);
        }
    }
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = open_shared_wal_no_log()?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            touch_empty_wal("/db-wal")?;
            assert!(matches!(
                adopt(&mut db.session.pager, LogUse::Retire),
                Err(Error::Busy)
            ));
            // check_lease_names_allow_new_wal tolerates a peer -wal, still rejects a spurious
            // -journal (Busy), and rejects missing main / poisoned pager (Io) while files.wal is .None.
            check_lease_names_allow_new_wal(&db.session.pager)?;
            let jfd = fs::open("/db-journal", OpenHow::CreateNew)?;
            close_quiet(jfd);
            assert!(matches!(
                check_lease_names_allow_new_wal(&db.session.pager),
                Err(Error::Busy)
            ));
            fs::remove("/db-journal")?;
            assert!(can_adopt_live_wal(&db.session.pager));
            let saved_main = db.session.pager.files.main;
            db.session.pager.files.main = None;
            let no_main = check_lease_names_allow_new_wal(&db.session.pager);
            db.session.pager.files.main = saved_main;
            assert!(matches!(no_main, Err(Error::Io)));
            let saved_phase = db.session.pager.phase;
            db.session.pager.phase = Phase::Poisoned;
            let poisoned = check_lease_names_allow_new_wal(&db.session.pager);
            db.session.pager.phase = saved_phase;
            assert!(matches!(poisoned, Err(Error::Io)));
            let mut cfg = Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            };
            assert!(matches!(
                {
                    let deadline = guard_deadline(&db.session.pager);
                    change_mode_until(&mut db.session.pager, MainMode::Wal, &mut cfg, deadline)
                },
                Ok(_)
            ));
        }
    }
    // 3. write_generation with HeaderDrain.Defer drains a peer-adopted 0-byte -wal
    //    before writing the 32-byte header even when log was already .Adopted/.Unknown.
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = open_shared_wal_no_log()?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            adopt(&mut db.session.pager, LogUse::Keep)?;
            touch_empty_wal("/db-wal")?;
            prepare_shared_gen(&mut db.session.pager)?;
            let t0 = trace_lines()?.len() as u64;
            let bgr = write_generation(&mut db.session.pager, HeaderDrain::Defer);
            assert!(matches!(bgr, Ok(_)));
            let lines = trace_lines()?;
            let tail = &(&lines)[t0 as usize..lines.len()];
            let sw = lp_first(tail, "sync /db-wal");
            let wr = lp_first(tail, "write /db-wal 0 32");
            assert!(sw < wr && wr < tail.len() as u64);
        }
    }
    // 4. sync_parent EIO after peer-adopting -wal reverts handoff/stable so retry drains parent,
    //    for both PreWrite (HeaderDrain.Defer) and PostHeader (HeaderDrain.Drain).
    assert!(run_adopted_begin_gen_dirsync(
        DirSyncPoint::PreWrite,
        DirSyncRecovery::CrashImmediately
    )?);
    assert!(run_adopted_begin_gen_dirsync(
        DirSyncPoint::PreWrite,
        DirSyncRecovery::RetryThenCrash
    )?);
    assert!(run_adopted_begin_gen_dirsync(
        DirSyncPoint::PostHeader,
        DirSyncRecovery::CrashImmediately
    )?);
    assert!(run_adopted_begin_gen_dirsync(
        DirSyncPoint::PostHeader,
        DirSyncRecovery::RetryThenCrash
    )?);
    // 5. After PRAGMA wal_checkpoint(PASSIVE) leaves files.wal=.None with .Adopted/.Unknown,
    //    a peer-created unsynced 0-byte -wal adopted via refresh_writer_locked_in, direct
    //    adopt_live_wal_sidecar, or append_log (inside BEGIN IMMEDIATE) still drains -wal and
    //    parent dir before writing the WAL header so a FULL commit survives worst-case crash.
    let adopt_paths: [AdoptPath; 3] = [
        AdoptPath::AutocommitRefresh,
        AdoptPath::DirectAdopt,
        AdoptPath::AppendLogInTx,
    ];
    for &path_kind in adopt_paths.iter() {
        {
            let _layer_0 = provide(&DISK, TraceDisk::provide());

            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                let want: i64 = match path_kind {
                    AdoptPath::AutocommitRefresh => 7,
                    AdoptPath::DirectAdopt => 11,
                    AdoptPath::AppendLogInTx => 9,
                };
                {
                    let db = open_shared_wal_no_log()?;
                    let mut db_scope = Scoped::new(db, Database::close);
                    let db = &mut *db_scope;
                    let _ = db.exec("PRAGMA wal_checkpoint(PASSIVE)")?;
                    let _ = db.exec("PRAGMA synchronous=FULL")?;
                    if matches!(path_kind, AdoptPath::AppendLogInTx) {
                        let _ = db.exec("BEGIN IMMEDIATE")?;
                    }
                    assert!(matches!(db.session.pager.files.wal, None));
                    let log0 = ww_log(&db.session.pager)?;
                    assert!(
                        matches!(log0.handoff, Handoff::Adopted)
                            && matches!(log0.stable, Durability::Unknown)
                    );
                    touch_empty_wal("/db-wal")?;
                    if matches!(path_kind, AdoptPath::DirectAdopt) {
                        adopt_live_wal_sidecar(&mut db.session.pager)?;
                        assert!(matches!(db.session.pager.files.wal, Some(_)));
                        let log1 = ww_log(&db.session.pager)?;
                        assert!(
                            matches!(log1.handoff, Handoff::Inherited)
                                && matches!(log1.stable, Durability::Unknown)
                        );
                    }
                    let t0 = trace_lines()?.len() as u64;
                    if matches!(path_kind, AdoptPath::AppendLogInTx) {
                        let _ = db.exec(&format!("INSERT INTO t VALUES({want}); COMMIT"))?;
                    } else {
                        let _ = db.exec(&format!("INSERT INTO t VALUES({want})"))?;
                    }
                    let lines = trace_lines()?;
                    let tail = &(&lines)[t0 as usize..lines.len()];
                    let sw = lp_first(tail, "sync /db-wal");
                    let sp = lp_first(tail, "sync /");
                    let wr = lp_first(tail, "write /db-wal 0 32");
                    assert!(sw < sp && sp < wr && wr < tail.len() as u64);
                    dr_crash_drop_all();
                }
                let reopened = Database::open_writer("/db", "/")?;
                let mut reopened_scope = Scoped::new(reopened, Database::close);
                let reopened = &mut *reopened_scope;
                assert_eq!(
                    dr_int(
                        reopened,
                        &format!("SELECT count(*) FROM t WHERE x = {want}")
                    )?,
                    1
                );
            }
        }
    }
    Ok(())
}

#[test]
fn dst_regress_6_refresh_writer_locked_in_rejects_wal_hard_linked_to_main_or_shm_on_changed_token()
-> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-hl-adopt")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        for case_i in 0u64..2 {
            let path = format!("{dir}/hl_{case_i}.db");
            let wal_path = format!("{path}-wal");
            let shm_path = format!("{path}-shm");
            wr_seed_wal_without_sidecars(&path)?;
            let w = Database::open_rw(&path)?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            assert!(matches!(w.session.pager.files.wal, None));
            // Advance the published -shm token with end == 0 so refresh enters adopt_live_wal_for_refresh.
            let mut peer = Database::open_rw(&path)?;
            let pr = 'try_11: {
                let _ = match peer.exec("INSERT INTO t VALUES(2); PRAGMA wal_checkpoint(TRUNCATE);")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                Ok(())
            };
            Database::close(peer);
            pr?;
            let _ = fs::remove(&wal_path);
            let target = if case_i == 0 { path } else { shm_path };
            let before = fs::read(&target)?;
            acquire_wal_write_lock(&mut w.session.pager)?;
            let cur = sample_published(&mut w.session.pager)?;
            assert!(matches!(cur, Some(pub_cur) if pub_cur.end == 0));
            assert!(w.session.pager.wal_token != cur);
            // Linking after the grant reaches refresh; a linked -shm would
            // already be refused by the missing-WAL writer name proof.
            fs::link_os(&target, &wal_path)?;
            let none = no_shm_maps();
            let mut none_scope = Scoped::new(none, drop_shm_maps);
            let none = &mut *none_scope;
            let r = refresh_writer_locked_in(&mut w.session.pager, none);
            assert!(matches!(r, Err(Error::Io)));
            assert!(matches!(w.session.pager.files.wal, None));
            assert!(matches!(w.session.pager.phase, Phase::Poisoned));
            assert!(fs::read(&target)? == before);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapWhen {
    OnStat,
    OnOpen,
    OnCreate,
    OnParentSync,
    OnStatMain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapMode {
    KeepSwapped,
    RestoreOnMainStat,
    LinkWalThenSwap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapAction {
    None,
    Swap,
    LinkWalAndSwap,
    Restore,
}

#[derive(Clone, Copy, Debug)]
pub enum SwapPhase {
    Idle,
    Armed(SwapWhen, SwapMode),
    Swapped,
    AwaitingRestore,
    Restored,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshKind {
    WriterLocked,
    Pager,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapCase {
    OnStatWithWal,
    OnStatNoWalZeroEnd,
    OnStatNoWalNonzeroEnd,
    OnOpenWithWal,
    OnOpenHardLinkedZeroEnd,
    OnOpenHardLinkedNonzeroEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateSwapPath {
    FullViaAdopt,
    NormalViaWriteGen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParentSyncPath {
    AdoptAppend,
    AdoptKeep,
    WriteGenPreWrite,
    WriteGenPostHeader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalLinkMode {
    Distinct,
    HardLinked,
}

#[derive(Clone, Copy, Debug)]
pub enum DirWatch {
    Off,
    Unsynced(FileId),
    Synced,
}

pub trait SwapCtrl {
    fn arm(&self, when: SwapWhen, mode: SwapMode);
    fn step(&self, when: SwapWhen) -> SwapAction;
    fn fired(&self) -> bool;
    fn restored(&self) -> bool;
    fn watch_dir(&self, id: FileId);
    fn watching_dir(&self) -> bool;
    fn note_dir_sync(&self, id: FileId);
    fn watched_dir_synced(&self) -> bool;
}
pub static SWAP_CTRL: Service<dyn SwapCtrl> = Service::new();

pub struct SwapCtrlMem {
    st: Rc<RefCell<SwapPhase>>,
    dw: Rc<RefCell<DirWatch>>,
}
impl SwapCtrlMem {
    pub fn provide() -> Rc<Self> {
        let st = Rc::new(RefCell::new(SwapPhase::Idle));
        let dw = Rc::new(RefCell::new(DirWatch::Off));
        Rc::new(Self { st, dw })
    }
}
impl SwapCtrl for SwapCtrlMem {
    fn arm(&self, when: SwapWhen, mode: SwapMode) {
        (|phase: &mut SwapPhase| -> () {
            *phase = SwapPhase::Armed(when, mode);
        })(&mut *self.st.borrow_mut());
    }
    fn step(&self, when: SwapWhen) -> SwapAction {
        let mut act: SwapAction = SwapAction::None;
        (|phase: &mut SwapPhase| match *phase {
            SwapPhase::Armed(target, mode) if target == when => {
                *phase = if matches!(mode, SwapMode::RestoreOnMainStat) {
                    SwapPhase::AwaitingRestore
                } else {
                    SwapPhase::Swapped
                };
                act = if matches!(mode, SwapMode::LinkWalThenSwap) {
                    SwapAction::LinkWalAndSwap
                } else {
                    SwapAction::Swap
                };
            }
            SwapPhase::AwaitingRestore if matches!(when, SwapWhen::OnStatMain) => {
                *phase = SwapPhase::Restored;
                act = SwapAction::Restore;
            }
            _ => {}
        })(&mut *self.st.borrow_mut());
        act
    }
    fn fired(&self) -> bool {
        (|phase: &mut SwapPhase| {
            matches!(
                *phase,
                SwapPhase::Swapped | SwapPhase::AwaitingRestore | SwapPhase::Restored
            )
        })(&mut *self.st.borrow_mut())
    }
    fn restored(&self) -> bool {
        (|phase: &mut SwapPhase| matches!(*phase, SwapPhase::Restored))(&mut *self.st.borrow_mut())
    }
    fn watch_dir(&self, id: FileId) {
        (|w: &mut DirWatch| -> () {
            *w = DirWatch::Unsynced(id);
        })(&mut *self.dw.borrow_mut());
    }
    fn watching_dir(&self) -> bool {
        (|w: &mut DirWatch| matches!(*w, DirWatch::Unsynced(_)))(&mut *self.dw.borrow_mut())
    }
    fn note_dir_sync(&self, id: FileId) {
        (|w: &mut DirWatch| {
            if let DirWatch::Unsynced(want) = *w
                && want == id
            {
                *w = DirWatch::Synced;
            }
        })(&mut *self.dw.borrow_mut());
    }
    fn watched_dir_synced(&self) -> bool {
        (|w: &mut DirWatch| matches!(*w, DirWatch::Synced))(&mut *self.dw.borrow_mut())
    }
}

pub struct SwapDisk {}
impl SwapDisk {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self {})
    }
}
impl Disk for SwapDisk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        let hit = match op {
            SimOp::Stat(path) => {
                if path == "/a/db-wal" {
                    Some(SwapWhen::OnStat)
                } else if path == "/a/db" {
                    Some(SwapWhen::OnStatMain)
                } else {
                    None
                }
            }
            SimOp::Open { path, how } => {
                if path == "/a/db-wal" {
                    Some(if matches!(*how, OpenHow::CreateNew) {
                        SwapWhen::OnCreate
                    } else {
                        SwapWhen::OnOpen
                    })
                } else if path == "/a" {
                    Some(SwapWhen::OnParentSync)
                } else {
                    None
                }
            }
            _ => None,
        };
        let sync_fd = match op {
            SimOp::Sync(fd) => Some(*fd),
            _ => None,
        };
        let act = if let Some(w) = hit {
            {
                let got = service(&SWAP_CTRL).step(w);
                got
            }
        } else {
            SwapAction::None
        };
        match act {
            SwapAction::None => {}
            SwapAction::Swap | SwapAction::LinkWalAndSwap => {
                if matches!(act, SwapAction::LinkWalAndSwap) {
                    let _ = {
                        let arg_0 = &SimOp::Link {
                            from: "/a/db-wal".to_string(),
                            to: "/b/db-wal".to_string(),
                        };
                        let got = service(&DISK).run(arg_0);
                        got
                    }?;
                }
                let _ = {
                    let arg_0 = &SimOp::Rename {
                        from: "/a".to_string(),
                        to: "/old".to_string(),
                    };
                    let got = service(&DISK).run(arg_0);
                    got
                }?;
                let _ = {
                    let arg_0 = &SimOp::Rename {
                        from: "/b".to_string(),
                        to: "/a".to_string(),
                    };
                    let got = service(&DISK).run(arg_0);
                    got
                }?;
            }
            SwapAction::Restore => {
                let _ = {
                    let arg_0 = &SimOp::Rename {
                        from: "/a".to_string(),
                        to: "/b".to_string(),
                    };
                    let got = service(&DISK).run(arg_0);
                    got
                }?;
                let _ = {
                    let arg_0 = &SimOp::Rename {
                        from: "/old".to_string(),
                        to: "/a".to_string(),
                    };
                    let got = service(&DISK).run(arg_0);
                    got
                }?;
            }
        }
        let out = {
            let got = service(&DISK).run(op);
            got
        }?;
        if let Some(fd) = sync_fd
            && {
                let got = service(&SWAP_CTRL).watching_dir();
                got
            }
        {
            if let Ok(SimOut::Meta(stat)) = {
                let arg_0 = &SimOp::StatFd(fd);
                let got = service(&DISK).run(arg_0);
                got
            } {
                if matches!(stat.kind, FileKind::Dir) {
                    if let Some(id) = stat.file_id() {
                        {
                            let got = service(&SWAP_CTRL).note_dir_sync(id);
                            got
                        };
                    }
                }
            }
        }
        Ok(out)
    }
    fn crash(&self, seed: u64) {
        {
            let got = service(&DISK).crash(seed);
            got
        }
    }
    fn crash_from(&self, t: &mut Tape) {
        {
            let got = service(&DISK).crash_from(t);
            got
        }
    }
    fn faults(&self, f: SimFsFaults) {
        {
            let got = service(&DISK).faults(f);
            got
        }
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        {
            let got = service(&DISK).faults_from(t, max_eio_op, max_space);
            got
        }
    }
}

pub fn run_refresh_case(w: &mut Database, kind: RefreshKind) -> Result<bool, Error> {
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    match kind {
        RefreshKind::WriterLocked => refresh_writer_locked_in(&mut w.session.pager, none),
        RefreshKind::Pager => refresh_pager_in(&mut w.session.pager, none),
    }
}

#[test]
fn dst_regress_7_changed_token_refresh_refuses_linked_mutable_wals_and_rejects_cross_database_swaps_without_poisoning()
-> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    let kinds: [RefreshKind; 2] = [RefreshKind::WriterLocked, RefreshKind::Pager];
    let cases: [SwapCase; 6] = [
        SwapCase::OnStatWithWal,
        SwapCase::OnStatNoWalZeroEnd,
        SwapCase::OnStatNoWalNonzeroEnd,
        SwapCase::OnOpenWithWal,
        SwapCase::OnOpenHardLinkedZeroEnd,
        SwapCase::OnOpenHardLinkedNonzeroEnd,
    ];
    for &kind in kinds.iter() {
        for &sc in cases.iter() {
            {
                let _layer_0 = provide(&DISK, DrDisk::provide());

                {
                    let _layer_0 = provide(&SWAP_CTRL, SwapCtrlMem::provide());

                    {
                        let _layer_0 = provide(&DISK, SwapDisk::provide());

                        {
                            let _layer_0 = provide(&FS, SimFsLayer::provide());

                            fs::make_dir_all("/a")?;
                            fs::make_dir_all("/b")?;
                            wr_seed_wal_without_sidecars("/a/db")?;
                            let mut other_wal_before: Vec<u8> = Vec::new();
                            let other_has_wal =
                                matches!(sc, SwapCase::OnStatWithWal | SwapCase::OnOpenWithWal);
                            let is_hard_linked = matches!(
                                sc,
                                SwapCase::OnOpenHardLinkedZeroEnd
                                    | SwapCase::OnOpenHardLinkedNonzeroEnd
                            );
                            let is_nonzero_end = matches!(
                                sc,
                                SwapCase::OnStatNoWalNonzeroEnd
                                    | SwapCase::OnOpenHardLinkedNonzeroEnd
                            );
                            let is_on_open = matches!(
                                sc,
                                SwapCase::OnOpenWithWal
                                    | SwapCase::OnOpenHardLinkedZeroEnd
                                    | SwapCase::OnOpenHardLinkedNonzeroEnd
                            );
                            if other_has_wal {
                                let mut other = Database::open_writer("/b/db", "/")?;
                                let other_res = other.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(x INT); INSERT INTO t VALUES(99)");
                                close_database_with(other, WalClose::Keep);
                                other_res?;
                                other_wal_before = fs::read("/b/db-wal")?;
                                assert!(other_wal_before.len() as u64 > WAL_HEADER_LEN);
                            } else {
                                wr_seed_wal_without_sidecars("/b/db")?;
                            }
                            let w = if is_hard_linked && matches!(kind, RefreshKind::Pager) {
                                Database::open("/a/db")?
                            } else {
                                Database::open_writer("/a/db", "/")?
                            };
                            let mut w_scope = Scoped::new(w, Database::close);
                            let w = &mut *w_scope;
                            assert!(matches!(w.session.pager.files.wal, None));
                            let mut peer = Database::open_writer("/a/db", "/")?;
                            let peer_sql = if is_nonzero_end {
                                "INSERT INTO t VALUES(2)"
                            } else {
                                "INSERT INTO t VALUES(2); PRAGMA wal_checkpoint(TRUNCATE)"
                            };
                            let pr = peer.exec(peer_sql);
                            Database::close(peer);
                            pr?;
                            if is_on_open && !is_nonzero_end {
                                if matches!(fs::stat("/a/db-wal"), Err(_)) {
                                    touch_empty_wal("/a/db-wal")?;
                                }
                            } else if !is_nonzero_end {
                                let _ = fs::remove("/a/db-wal");
                            }
                            if is_hard_linked {
                                fs::link_os("/a/db-wal", "/b/db-wal")?;
                                assert!(
                                    fs::stat("/a/db-wal")?.file_id()
                                        == fs::stat("/b/db-wal")?.file_id()
                                );
                                assert!(
                                    fs::stat("/a/db")?.file_id() != fs::stat("/b/db")?.file_id()
                                );
                                other_wal_before = fs::read("/a/db-wal")?;
                            }
                            if matches!(kind, RefreshKind::WriterLocked) {
                                acquire_wal_write_lock(&mut w.session.pager)?;
                                let cur = sample_published(&mut w.session.pager)?;
                                if is_nonzero_end {
                                    assert!(matches!(cur, Some(pub_cur) if pub_cur.end > 0));
                                } else {
                                    assert!(matches!(cur, Some(pub_cur) if pub_cur.end == 0));
                                }
                                assert!(w.session.pager.wal_token != cur);
                            }
                            let linked_writer =
                                is_hard_linked && matches!(kind, RefreshKind::WriterLocked);
                            if !linked_writer {
                                let when = if is_on_open {
                                    SwapWhen::OnOpen
                                } else {
                                    SwapWhen::OnStat
                                };
                                {
                                    let got = service(&SWAP_CTRL).arm(when, SwapMode::KeepSwapped);
                                    got
                                };
                            }
                            let r = run_refresh_case(w, kind);
                            assert!(matches!(w.session.pager.files.wal, None));
                            if linked_writer {
                                // A pre-existing alias is refused before opening the WAL.
                                assert!(
                                    matches!(r, Err(Error::Io))
                                        && matches!(w.session.pager.phase, Phase::Poisoned)
                                );
                                assert!(fs::read("/a/db-wal")? == other_wal_before);
                                assert!(fs::read("/b/db-wal")? == other_wal_before);
                            } else {
                                assert!({
                                    let got = service(&SWAP_CTRL).fired();
                                    got
                                });
                                assert!(matches!(r, Err(Error::Busy)));
                                assert!(!matches!(w.session.pager.phase, Phase::Poisoned));
                                if other_has_wal || is_hard_linked {
                                    assert!(fs::read("/a/db-wal")? == other_wal_before);
                                } else {
                                    assert!(matches!(fs::stat("/a/db-wal"), Err(_)));
                                }
                                if !other_has_wal {
                                    // Restoring the names lets the original lease retry, including a reader of a linked WAL.
                                    fs::rename("/a", "/b")?;
                                    fs::rename("/old", "/a")?;
                                    let retry = run_refresh_case(w, kind);
                                    assert!(matches!(retry, Ok(true)));
                                    assert!(!matches!(w.session.pager.phase, Phase::Poisoned));
                                    if is_nonzero_end || is_hard_linked {
                                        assert!(matches!(w.session.pager.files.wal, Some(_)));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn run_parent_sync_path(w: &mut Database, path: ParentSyncPath) -> Result<(), Error> {
    match path {
        ParentSyncPath::AdoptAppend => adopt(&mut w.session.pager, LogUse::Append),
        ParentSyncPath::AdoptKeep => adopt(&mut w.session.pager, LogUse::Keep),
        ParentSyncPath::WriteGenPreWrite => {
            match write_generation(&mut w.session.pager, HeaderDrain::Defer) {
                Ok(_) => Ok(()),
                Err(e) => Err(e),
            }
        }
        ParentSyncPath::WriteGenPostHeader => {
            match write_generation(&mut w.session.pager, HeaderDrain::Drain) {
                Ok(_) => Ok(()),
                Err(e) => Err(e),
            }
        }
    }
}

#[test]
fn dst_regress_8_exclusive_wal_creation_rejects_directory_swap_and_swap_and_restore_without_writing_or_installing_wal()
-> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    let paths: [CreateSwapPath; 2] = [
        CreateSwapPath::FullViaAdopt,
        CreateSwapPath::NormalViaWriteGen,
    ];
    let modes: [SwapMode; 2] = [SwapMode::KeepSwapped, SwapMode::RestoreOnMainStat];
    for &cp in paths.iter() {
        for &mode in modes.iter() {
            {
                let _layer_0 = provide(&DISK, DrDisk::provide());

                {
                    let _layer_0 = provide(&SWAP_CTRL, SwapCtrlMem::provide());

                    {
                        let _layer_0 = provide(&DISK, SwapDisk::provide());

                        {
                            let _layer_0 = provide(&FS, SimFsLayer::provide());

                            fs::make_dir_all("/a")?;
                            fs::make_dir_all("/b")?;
                            wr_seed_wal_without_sidecars("/a/db")?;
                            wr_seed_wal_without_sidecars("/b/db")?;
                            let w = Database::open_writer("/a/db", "/")?;
                            let mut w_scope = Scoped::new(w, Database::close);
                            let w = &mut *w_scope;
                            assert!(matches!(w.session.pager.files.wal, None));
                            let sync_sql = match cp {
                                CreateSwapPath::FullViaAdopt => {
                                    "PRAGMA synchronous=FULL".to_string()
                                }
                                CreateSwapPath::NormalViaWriteGen => {
                                    "PRAGMA synchronous=NORMAL".to_string()
                                }
                            };
                            let _ = w.exec(&sync_sql)?;
                            {
                                let got = service(&SWAP_CTRL).arm(SwapWhen::OnCreate, mode);
                                got
                            };
                            let res = w.exec("INSERT INTO t VALUES(42)");
                            assert!({
                                let got = service(&SWAP_CTRL).fired();
                                got
                            });
                            assert!(matches!(res, Err(Error::Busy)));
                            assert!(matches!(w.session.pager.files.wal, None));
                            let other_db = match mode {
                                SwapMode::KeepSwapped | SwapMode::LinkWalThenSwap => {
                                    "/a/db".to_string()
                                }
                                SwapMode::RestoreOnMainStat => ({
                                    assert!({
                                        let got = service(&SWAP_CTRL).restored();
                                        got
                                    });
                                    assert!(matches!(fs::stat("/a/db-wal"), Err(_)));
                                    "/b/db"
                                })
                                .to_string(),
                            };
                            // No header or frames may be written to the replacement directory's -wal.
                            let other_st = fs::stat(&format!("{other_db}-wal"))?;
                            assert_eq!(other_st.len, 0);
                            let check_other = Database::open_writer(&other_db, "/")?;
                            let mut check_other_scope = Scoped::new(check_other, Database::close);
                            let check_other = &mut *check_other_scope;
                            assert_eq!(dr_int(check_other, "SELECT count(*) FROM t")?, 0);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn dst_regress_9_parent_dir_sync_rejects_directory_swap_including_hard_linked_wal_and_drains_on_retry()
-> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    let paths: [ParentSyncPath; 4] = [
        ParentSyncPath::AdoptAppend,
        ParentSyncPath::AdoptKeep,
        ParentSyncPath::WriteGenPreWrite,
        ParentSyncPath::WriteGenPostHeader,
    ];
    let links: [WalLinkMode; 2] = [WalLinkMode::Distinct, WalLinkMode::HardLinked];
    let recoveries: [DirSyncRecovery; 2] = [
        DirSyncRecovery::CrashImmediately,
        DirSyncRecovery::RetryThenCrash,
    ];
    for &path in paths.iter() {
        for &link_mode in links.iter() {
            for &recovery in recoveries.iter() {
                {
                    let _layer_0 = provide(&DISK, DrDisk::provide());

                    {
                        let _layer_0 = provide(&SWAP_CTRL, SwapCtrlMem::provide());

                        {
                            let _layer_0 = provide(&DISK, SwapDisk::provide());

                            {
                                let _layer_0 = provide(&FS, SimFsLayer::provide());

                                fs::make_dir_all("/a")?;
                                fs::make_dir_all("/b")?;
                                sync_parent("/a")?;
                                wr_seed_wal_without_sidecars("/a/db")?;
                                sync_parent("/a/db")?;
                                wr_seed_wal_without_sidecars("/b/db")?;
                                sync_parent("/b/db")?;
                                let w = Database::open_writer("/a/db", "/")?;
                                let mut w_scope = Scoped::new(w, Database::close);
                                let w = &mut *w_scope;
                                assert!(matches!(w.session.pager.files.wal, None));
                                if matches!(
                                    path,
                                    ParentSyncPath::WriteGenPreWrite
                                        | ParentSyncPath::WriteGenPostHeader
                                ) {
                                    adopt(&mut w.session.pager, LogUse::Keep)?;
                                    assert!(matches!(w.session.pager.files.wal, None));
                                    prepare_shared_gen(&mut w.session.pager)?;
                                }
                                let Some(dir_a) = fs::stat("/a")?.file_id() else {
                                    return Err(Error::Io.into());
                                };
                                let Some(dir_b) = fs::stat("/b")?.file_id() else {
                                    return Err(Error::Io.into());
                                };
                                assert!(dir_a != dir_b);
                                touch_empty_wal("/a/db-wal")?;
                                {
                                    let got = service(&SWAP_CTRL).watch_dir(dir_a);
                                    got
                                };
                                // Pre-existing mutable aliases are rejected at admission. Add the alias
                                // at the directory swap to keep testing the independent parent-drain proof.
                                let mode = if matches!(link_mode, WalLinkMode::HardLinked) {
                                    SwapMode::LinkWalThenSwap
                                } else {
                                    SwapMode::KeepSwapped
                                };
                                {
                                    let got = service(&SWAP_CTRL).arm(SwapWhen::OnParentSync, mode);
                                    got
                                };
                                let res = run_parent_sync_path(w, path);
                                assert!({
                                    let got = service(&SWAP_CTRL).fired();
                                    got
                                });
                                assert!(matches!(res, Err(Error::Busy)));
                                assert!(!{
                                    let got = service(&SWAP_CTRL).watched_dir_synced();
                                    got
                                });
                                assert!(matches!(w.session.pager.files.wal, Some(_)));
                                let log0 = ww_log(&w.session.pager)?;
                                assert!(
                                    matches!(log0.handoff, Handoff::Inherited)
                                        && matches!(log0.stable, Durability::Unknown)
                                );
                                if matches!(link_mode, WalLinkMode::HardLinked) {
                                    assert!(
                                        fs::stat("/a/db-wal")?.file_id()
                                            == fs::stat("/old/db-wal")?.file_id()
                                    );
                                    assert!(
                                        fs::stat("/a/db")?.file_id()
                                            != fs::stat("/old/db")?.file_id()
                                    );
                                    // Retrying while still swapped (now descriptor-pinned) still rejects via -shm.
                                    let again = run_parent_sync_path(w, path);
                                    assert!(matches!(again, Err(Error::Busy)));
                                    assert!(!{
                                        let got = service(&SWAP_CTRL).watched_dir_synced();
                                        got
                                    });
                                    let log_still = ww_log(&w.session.pager)?;
                                    assert!(
                                        matches!(log_still.handoff, Handoff::Inherited)
                                            && matches!(log_still.stable, Durability::Unknown)
                                    );
                                }
                                fs::rename("/a", "/b")?;
                                fs::rename("/old", "/a")?;
                                if matches!(link_mode, WalLinkMode::HardLinked) {
                                    fs::remove("/b/db-wal")?;
                                }
                                match recovery {
                                    DirSyncRecovery::CrashImmediately => {
                                        dr_crash_drop_all();
                                        // SimFs keys durable files by path, so syncing /b at /a lands /a/db-wal when
                                        // hard-linked; dir_a's non-sync is asserted directly via watched_dir_synced above.
                                        if matches!(link_mode, WalLinkMode::Distinct) {
                                            assert!(matches!(fs::stat("/a/db-wal"), Err(_)));
                                        }
                                    }
                                    DirSyncRecovery::RetryThenCrash => {
                                        run_parent_sync_path(w, path)?;
                                        assert!({
                                            let got = service(&SWAP_CTRL).watched_dir_synced();
                                            got
                                        });
                                        let log1 = ww_log(&w.session.pager)?;
                                        assert!(matches!(log1.handoff, Handoff::Adopted));
                                        dr_crash_drop_all();
                                        let st = fs::stat("/a/db-wal")?;
                                        if matches!(path, ParentSyncPath::WriteGenPostHeader) {
                                            assert_eq!(st.len, WAL_HEADER_LEN);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
