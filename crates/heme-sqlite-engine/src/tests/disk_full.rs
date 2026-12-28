use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultOp {
    None,
    WriteAt,
    OpenCreate,
    OpenReadWrite,
    OpenReadWriteShm,
    Sync,
    SyncWal,
    SyncDir,
    Truncate,
    MakeDir,
}

#[derive(Clone, Copy, Debug)]
pub struct FaultState {
    pub op: FaultOp,
    pub kind: IoKind,
}

pub trait FaultCtrl {
    fn arm(&self, op: FaultOp, kind: IoKind);
    fn armed(&self, op: FaultOp) -> bool;
    fn take(&self, op: FaultOp) -> Option<IoKind>;
}
pub static FAULT_CTRL: Service<dyn FaultCtrl> = Service::new();

pub struct FaultCtrlMemory {
    state: Rc<RefCell<FaultState>>,
}
impl FaultCtrlMemory {
    pub fn provide() -> Rc<Self> {
        let state = Rc::new(RefCell::new(FaultState {
            op: FaultOp::None,
            kind: IoKind::Other(libc::EIO),
        }));
        Rc::new(Self { state })
    }
}
impl FaultCtrl for FaultCtrlMemory {
    fn arm(&self, op: FaultOp, kind: IoKind) {
        (|s: &mut FaultState| -> () {
            s.op = op;
            s.kind = kind;
        })(&mut *self.state.borrow_mut());
    }
    fn armed(&self, op: FaultOp) -> bool {
        (|s: &mut FaultState| s.op == op)(&mut *self.state.borrow_mut())
    }
    fn take(&self, op: FaultOp) -> Option<IoKind> {
        (|s: &mut FaultState| {
            if s.op == op {
                s.op = FaultOp::None;
                Some(s.kind)
            } else {
                None
            }
        })(&mut *self.state.borrow_mut())
    }
}

pub struct FsFault {}
impl FsFault {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self {})
    }
}
impl FsLayer for FsFault {
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        if let Some(kind) = {
            let got = service(&FAULT_CTRL).take(FaultOp::MakeDir);
            got
        } {
            return Err(io_error(kind, path));
        }
        fs::make_dir_all(path)
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        if matches!(how, OpenHow::CreateNew) {
            if let Some(kind) = {
                let got = service(&FAULT_CTRL).take(FaultOp::OpenCreate);
                got
            } {
                return Err(io_error(kind, path));
            }
        } else if matches!(how, OpenHow::ReadWrite) {
            if path.ends_with("-shm") {
                if let Some(kind) = {
                    let got = service(&FAULT_CTRL).take(FaultOp::OpenReadWriteShm);
                    got
                } {
                    return Err(io_error(kind, path));
                }
            }
            if let Some(kind) = {
                let got = service(&FAULT_CTRL).take(FaultOp::OpenReadWrite);
                got
            } {
                return Err(io_error(kind, path));
            }
        }
        fs::open(path, how)
    }
    fn open_mode_os(&self, path: &str, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        if matches!(how, OpenHow::CreateNew) {
            if let Some(kind) = {
                let got = service(&FAULT_CTRL).take(FaultOp::OpenCreate);
                got
            } {
                return Err(io_error(kind, path));
            }
        }
        fs::open_mode_os(path, how, mode)
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        if let Some(kind) = {
            let got = service(&FAULT_CTRL).take(FaultOp::Sync);
            got
        } {
            return Err(io_error(kind, ""));
        }
        fs::sync(fd, how)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        if let Some(kind) = {
            let got = service(&FAULT_CTRL).take(FaultOp::WriteAt);
            got
        } {
            return Err(io_error(kind, ""));
        }
        fs::write_at(fd, at, bytes)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        if let Some(kind) = {
            let got = service(&FAULT_CTRL).take(FaultOp::Truncate);
            got
        } {
            return Err(io_error(kind, ""));
        }
        fs::truncate(fd, len)
    }
    fn sync_dir_os(&self, dir: &str) -> Result<(), IoError> {
        if let Some(kind) = {
            let got = service(&FAULT_CTRL).take(FaultOp::SyncDir);
            got
        } {
            return Err(io_error(kind, dir));
        }
        fs::sync_dir_os(dir)
    }
}

pub fn integrity_ok(db: &mut Database) -> Result<bool, Error> {
    let rs = db.query("PRAGMA integrity_check")?;
    Ok(rs.rows.len() == 1
        && rs.rows[0].vals.len() == 1
        && matches!(&rs.rows[0].vals[0], OwnedVal::Text(b) if b == b"ok"))
}

pub fn query_count(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let rs = db.query(sql)?;
    match &rs.rows[0].vals[0] {
        OwnedVal::Int(n) => Ok(*n),
        _ => Ok(-1),
    }
}

pub fn exec_writer(path: &str, sql: &str) -> Result<(), Error> {
    let db = Database::open_writer(path, "/")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let _ = db.exec(sql)?;
    Ok(())
}

pub fn exec_writer_error(path: &str, sql: &str) -> Result<Option<Error>, Error> {
    let db = Database::open_writer(path, "/")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    match db.exec(sql) {
        Ok(_) => Ok(None),
        Err(e) => Ok(Some(e)),
    }
}

#[test]
fn io_to_err_maps_enospc_and_target_edquot_to_full_and_other_ioerrors_to_io() -> TestResult {
    assert!(io_to_err(&io_of(libc::ENOSPC, "/db")) == Error::Full);
    assert_eq!(&*error_text(Error::Full), "database or disk is full");
    if let Some(code) = posix_edquot() {
        assert!(io_to_err(&io_error(IoKind::Other(code), "/db")) == Error::Full);
    }
    assert!(io_to_err(&io_error(IoKind::Denied, "/db")) == Error::Io);
    assert!(io_to_err(&io_error(IoKind::NotFound, "/db")) == Error::Io);
    assert!(io_to_err(&io_error(IoKind::BrokenPipe, "/db")) == Error::Io);
    assert!(io_to_err(&io_error(IoKind::Invalid, "/db")) == Error::Io);
    assert!(io_to_err(&io_error(IoKind::Other(libc::EIO), "/db")) == Error::Io);
    assert!(io_to_err(&io_of(libc::EROFS, "/db")) == Error::Io);
    assert!(io_to_err(&io_of(libc::EFBIG, "/db")) == Error::Io);
    Ok(())
}

#[test]
fn disk_full_on_exact_1733_repro_reports_error_full() -> TestResult {
    {
        let _layer_0 = heme_rt::sim::SimDisk::provide();

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            fs::make_dir_all("/small")?;
            {
                let got = disk::faults(SimFsFaults {
                    eio_at: 0,
                    space: 200_000,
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
            let db = Database::open_writer("/small/app.db", "/small")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let res =
                db.exec("CREATE TABLE t(body TEXT); INSERT INTO t VALUES (hex(zeroblob(300000)))");
            assert!(matches!(res, Err(Error::Full)));
            Ok(())
        }
    }
}

#[test]
fn rollback_journal_disk_full_mid_commit_returns_error_full_and_leaves_db_intact() -> TestResult {
    {
        let _layer_0 = heme_rt::sim::SimDisk::provide();

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            exec_writer(
                "/rb.db",
                "PRAGMA journal_mode=DELETE; CREATE TABLE t(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO t VALUES(1,'keep-1'),(2,'keep-2')",
            )?;
            let base_bytes = fs::stat("/rb.db")?.len;
            for &extra in [16_384u64, 49_152u64, 131_072u64].iter() {
                {
                    let got = disk::faults(SimFsFaults {
                        eio_at: 0,
                        space: base_bytes + extra,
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
                assert!(
                    exec_writer_error(
                        "/rb.db",
                        "BEGIN; INSERT INTO t VALUES(3, hex(zeroblob(150000))); COMMIT"
                    )? == Some(Error::Full)
                );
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
                {
                    let r = Database::open_writer("/rb.db", "/")?;
                    let mut r_scope = Scoped::new(r, Database::close);
                    let r = &mut *r_scope;
                    assert!(integrity_ok(r)?);
                    assert_eq!(query_count(r, "SELECT count(*) FROM t")?, 2);
                    let _ = r.exec(
                        "INSERT INTO t VALUES(100, 'after-recover'); DELETE FROM t WHERE id=100",
                    )?;
                    assert_eq!(query_count(r, "SELECT count(*) FROM t")?, 2);
                }
                assert!(!fs::exists("/rb.db-journal")?);
            }
            Ok(())
        }
    }
}

#[test]
fn wal_disk_full_mid_commit_and_during_checkpoint_returns_error_full_and_leaves_db_intact()
-> TestResult {
    {
        let _layer_0 = heme_rt::sim::SimDisk::provide();

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            exec_writer(
                "/wal.db",
                "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO t VALUES(1,'seed-1'),(2,'seed-2'); PRAGMA wal_checkpoint(TRUNCATE)",
            )?;
            let used = fs::stat("/wal.db")?.len
                + (if fs::exists("/wal.db-shm")? {
                    fs::stat("/wal.db-shm")?.len
                } else {
                    0
                });
            {
                let got = disk::faults(SimFsFaults {
                    eio_at: 0,
                    space: used + 65_536,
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
            assert!(
                exec_writer_error(
                    "/wal.db",
                    "BEGIN; INSERT INTO t VALUES(3, hex(zeroblob(150000))); COMMIT"
                )? == Some(Error::Full)
            );
            {
                let ro = Database::open("/wal.db")?;
                let mut ro_scope = Scoped::new(ro, Database::close);
                let ro = &mut *ro_scope;
                assert_eq!(query_count(ro, "SELECT count(*) FROM t")?, 2);
            }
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
            {
                let mut ok_w = Database::open_writer("/wal.db", "/")?;
                let result: Result<_, AnyError> = (|| {
                    assert!(integrity_ok(&mut ok_w)?);
                    assert_eq!(query_count(&mut ok_w, "SELECT count(*) FROM t")?, 2);
                    let _ = ok_w.exec("INSERT INTO t VALUES(3, hex(zeroblob(40000)))")?;
                    assert_eq!(query_count(&mut ok_w, "SELECT count(*) FROM t")?, 3);
                    Ok(())
                })();
                close_database_with(ok_w, WalClose::Keep);
                result?;
            }
            let db_sz = fs::stat("/wal.db")?.len;
            let wal_sz = fs::stat("/wal.db-wal")?.len;
            if shared_wal_supported() {
                {
                    let got = disk::faults(SimFsFaults {
                        eio_at: 0,
                        space: db_sz + wal_sz + 4_096,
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
                let open_shm_full = 'try_1: {
                    let d = match Database::open_writer("/wal.db", "/") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Database::close(d);
                    Ok(())
                };
                assert!(matches!(open_shm_full, Err(Error::Full)));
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
            }
            {
                let ck = Database::open_writer("/wal.db", "/")?;
                let mut ck_scope = Scoped::new(ck, Database::close);
                let ck = &mut *ck_scope;
                let shm_sz = if fs::exists("/wal.db-shm")? {
                    fs::stat("/wal.db-shm")?.len
                } else {
                    0
                };
                {
                    let got = disk::faults(SimFsFaults {
                        eio_at: 0,
                        space: db_sz + wal_sz + shm_sz + 4_096,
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
                assert!(matches!(
                    ck.exec("PRAGMA wal_checkpoint(TRUNCATE)"),
                    Err(Error::Full)
                ));
            }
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
            {
                let final_w = Database::open_writer("/wal.db", "/")?;
                let mut final_w_scope = Scoped::new(final_w, Database::close);
                let final_w = &mut *final_w_scope;
                assert!(integrity_ok(final_w)?);
                assert_eq!(query_count(final_w, "SELECT count(*) FROM t")?, 3);
                let _ = final_w.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
                assert!(integrity_ok(final_w)?);
                Ok(())
            }
        }
    }
}

#[test]
fn vacuum_hitting_disk_full_in_delete_and_wal_modes_returns_error_full_and_preserves_db()
-> TestResult {
    for &mode in ["DELETE", "WAL"].iter() {
        {
            let _layer_0 = heme_rt::sim::SimDisk::provide();

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                {
                    let db = Database::open_writer("/vac.db", "/")?;
                    let mut db_scope = Scoped::new(db, Database::close);
                    let db = &mut *db_scope;
                    let _ = db.exec(&Str::from(format!("PRAGMA journal_mode={mode}; CREATE TABLE t(id INTEGER PRIMARY KEY, body TEXT)")))?;
                    for i in 1..25u64 {
                        let _ = db.exec(&Str::from(format!(
                            "INSERT INTO t VALUES({i}, hex(zeroblob(2000)))"
                        )))?;
                    }
                    let _ = db.exec("DELETE FROM t WHERE id <= 12")?;
                    if mode == "WAL" {
                        let _ = db.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
                    }
                }
                {
                    let vw = Database::open_writer("/vac.db", "/")?;
                    let mut vw_scope = Scoped::new(vw, Database::close);
                    let vw = &mut *vw_scope;
                    let db_sz = fs::stat("/vac.db")?.len;
                    let shm_sz = if fs::exists("/vac.db-shm")? {
                        fs::stat("/vac.db-shm")?.len
                    } else {
                        0
                    };
                    {
                        let got = disk::faults(SimFsFaults {
                            eio_at: 0,
                            space: db_sz + shm_sz + 8_192,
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
                    assert!(matches!(vw.exec("VACUUM"), Err(Error::Full)));
                }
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
                {
                    let check = Database::open_writer("/vac.db", "/")?;
                    let mut check_scope = Scoped::new(check, Database::close);
                    let check = &mut *check_scope;
                    assert!(integrity_ok(check)?);
                    assert_eq!(query_count(check, "SELECT count(*) FROM t")?, 12);
                    let _ = check.exec("VACUUM")?;
                    assert!(integrity_ok(check)?);
                    assert_eq!(query_count(check, "SELECT count(*) FROM t")?, 12);
                }
            }
        }
    }
    Ok(())
}

pub struct FsWalProbeFault {
    path: Str,
}
impl FsWalProbeFault {
    pub fn provide(path: Str) -> Rc<Self> {
        Rc::new(Self { path })
    }
}
impl FsLayer for FsWalProbeFault {
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        if matches!(how, SyncMode::Stable)
            && {
                let got = service(&FAULT_CTRL).armed(FaultOp::SyncWal);
                got
            }
            && fs::exists(&self.path)?
            && same_regular_file(fs::stat_fd(fd)?, fs::stat(&self.path)?)
        {
            if let Some(kind) = {
                let got = service(&FAULT_CTRL).take(FaultOp::SyncWal);
                got
            } {
                return Err(io_error(kind, &self.path));
            }
        }
        fs::sync(fd, how)
    }
}

#[test]
fn wal_creation_recovers_after_a_full_disk_during_main_probe_or_directory_sync() -> TestResult {
    for &op in [FaultOp::Sync, FaultOp::SyncWal, FaultOp::SyncDir].iter() {
        {
            let _fs = MemRoot::new();
            let _layer_1 = provide(&FAULT_CTRL, FaultCtrlMemory::provide());

            {
                let _layer_0 = provide_fs(FsFault::provide());

                {
                    let creator = Database::open_writer("/new.db", "/")?;
                    let mut creator_scope = Scoped::new(creator, Database::close);
                    let creator = &mut *creator_scope;
                    {
                        let arg_1 = IoKind::Other(libc::ENOSPC);
                        let got = service(&FAULT_CTRL).arm(op, arg_1);
                        got
                    };
                    {
                        let _layer_0 =
                            provide_fs(FsWalProbeFault::provide(Str::lit("/new.db-wal")));

                        assert!(matches!(
                            creator.exec("PRAGMA journal_mode=WAL"),
                            Err(Error::Full)
                        ));
                    }
                    assert_eq!(fs::stat("/new.db")?.len, 0);
                    assert!(!fs::exists("/new.db-wal")?);
                    assert!(!fs::exists("/new.db-shm")?);
                    if rollback_dynamic_supported() {
                        exec_writer("/new.db", "PRAGMA journal_mode=WAL; CREATE TABLE t(v INT)")?;
                    }
                    assert_eq!(&*q_text(creator, "PRAGMA journal_mode=WAL")?, "wal");
                    if !rollback_dynamic_supported() {
                        let _ = creator.exec("CREATE TABLE t(v INT)")?;
                    }
                    assert_eq!(query_count(creator, "SELECT count(*) FROM t")?, 0);
                }
                let db = Database::open_writer("/new.db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                assert_eq!(&*q_text(db, "PRAGMA journal_mode")?, "wal");
                assert_eq!(query_count(db, "SELECT count(*) FROM t")?, 0);
            }
        }
    }
    Ok(())
}

#[test]
fn fault_injected_fs_maps_edquot_and_enospc_across_ops_to_full_while_preserving_io() -> TestResult {
    let enospc = IoKind::Other(libc::ENOSPC);
    let edquot = IoKind::Other(posix_edquot().unwrap_or(libc::ENOSPC));
    {
        let _fs = MemRoot::new();

        {
            let _layer_0 = provide(&FAULT_CTRL, FaultCtrlMemory::provide());

            {
                let _layer_0 = provide_fs(FsFault::provide());

                exec_writer("/fi.db", "CREATE TABLE t(v INT); INSERT INTO t VALUES(1)")?;
                {
                    let w0 = Database::open_writer("/fi.db", "/")?;
                    let mut w0_scope = Scoped::new(w0, Database::close);
                    let w0 = &mut *w0_scope;
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::OpenCreate, enospc);
                        got
                    };
                    assert!(matches!(
                        w0.exec("INSERT INTO t VALUES(2)"),
                        Err(Error::Full)
                    ));
                }
                {
                    let w1 = Database::open_writer("/fi.db", "/")?;
                    let mut w1_scope = Scoped::new(w1, Database::close);
                    let w1 = &mut *w1_scope;
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::WriteAt, edquot);
                        got
                    };
                    assert!(matches!(
                        w1.exec("INSERT INTO t VALUES(3)"),
                        Err(Error::Full)
                    ));
                }
                {
                    let w3 = Database::open_writer("/fi.db", "/")?;
                    let mut w3_scope = Scoped::new(w3, Database::close);
                    let w3 = &mut *w3_scope;
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::Sync, enospc);
                        got
                    };
                    assert!(matches!(
                        w3.exec("INSERT INTO t VALUES(4)"),
                        Err(Error::Full)
                    ));
                }
                {
                    let w4 = Database::open_writer("/fi.db", "/")?;
                    let mut w4_scope = Scoped::new(w4, Database::close);
                    let w4 = &mut *w4_scope;
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::SyncDir, enospc);
                        got
                    };
                    assert!(matches!(
                        w4.exec("INSERT INTO t VALUES(5)"),
                        Err(Error::Full)
                    ));
                }
                {
                    let got = service(&FAULT_CTRL).arm(FaultOp::MakeDir, enospc);
                    got
                };
                let open_full = 'try_2: {
                    let d = match Database::open_rw("/newdir/sub.db") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Database::close(d);
                    Ok(())
                };
                assert!(matches!(open_full, Err(Error::Full)));
                for &kind in [
                    IoKind::Denied,
                    IoKind::Other(libc::EIO),
                    IoKind::Other(libc::EROFS),
                ]
                .iter()
                {
                    let w = Database::open_writer("/fi.db", "/")?;
                    let mut w_scope = Scoped::new(w, Database::close);
                    let w = &mut *w_scope;
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::WriteAt, kind);
                        got
                    };
                    assert!(matches!(w.exec("INSERT INTO t VALUES(99)"), Err(Error::Io)));
                }
                {
                    let verify = Database::open_writer("/fi.db", "/")?;
                    let mut verify_scope = Scoped::new(verify, Database::close);
                    let verify = &mut *verify_scope;
                    assert!(integrity_ok(verify)?);
                    assert_eq!(query_count(verify, "SELECT count(*) FROM t")?, 1);
                }
                {
                    let mut seed_t = Database::open_writer("/fi_trunc.db", "/")?;
                    let result: Result<_, AnyError> = (|| {
                        let _ = seed_t.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(v INT); INSERT INTO t VALUES(1)")?;
                        Ok(())
                    })();
                    close_database_with(seed_t, WalClose::Keep);
                    result?;
                }
                {
                    let wt = Database::open_writer("/fi_trunc.db", "/")?;
                    let mut wt_scope = Scoped::new(wt, Database::close);
                    let wt = &mut *wt_scope;
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::Truncate, enospc);
                        got
                    };
                    assert!(matches!(
                        wt.exec("PRAGMA wal_checkpoint(TRUNCATE)"),
                        Err(Error::Full)
                    ));
                    Ok(())
                }
            }
        }
    }
}

#[test]
fn reader_open_falls_back_to_read_only_when_readwrite_open_hits_enospc() -> TestResult {
    let enospc = IoKind::Other(libc::ENOSPC);
    {
        let _fs = MemRoot::new();

        {
            let _layer_0 = provide(&FAULT_CTRL, FaultCtrlMemory::provide());

            {
                let _layer_0 = provide_fs(FsFault::provide());

                exec_writer(
                    "/ro_del.db",
                    "PRAGMA journal_mode=DELETE; CREATE TABLE t(v INT); INSERT INTO t VALUES(7)",
                )?;
                {
                    let got = service(&FAULT_CTRL).arm(FaultOp::OpenReadWrite, enospc);
                    got
                };
                {
                    let r = Database::open("/ro_del.db")?;
                    let mut r_scope = Scoped::new(r, Database::close);
                    let r = &mut *r_scope;
                    assert!(!r.session.pager.files.main_rw);
                    assert_eq!(query_count(r, "SELECT v FROM t")?, 7);
                }
                if shared_wal_supported() {
                    exec_writer(
                        "/ro_wal.db",
                        "PRAGMA journal_mode=WAL; CREATE TABLE t(v INT); INSERT INTO t VALUES(11)",
                    )?;
                    // Keep a writer open so `-shm` exists while a reader hits ENOSPC on ReadWrite open.
                    let holder = Database::open_writer("/ro_wal.db", "/")?;
                    let mut holder_scope = Scoped::new(holder, Database::close);
                    let holder = &mut *holder_scope;
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::OpenReadWrite, enospc);
                        got
                    };
                    let r1 = Database::open("/ro_wal.db")?;
                    let mut r1_scope = Scoped::new(r1, Database::close);
                    let r1 = &mut *r1_scope;
                    assert_eq!(query_count(r1, "SELECT v FROM t")?, 11);
                    let shm_st = fs::stat("/ro_wal.db-shm")?;
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::OpenReadWriteShm, enospc);
                        got
                    };
                    let (shm_ro, shm_rw) =
                        guard_open_shm("/ro_wal.db-shm", shm_st, Access::Reader)?;
                    let mut shm_slot: Option<FileRef> = Some(shm_ro);
                    close_slot(&mut shm_slot);
                    assert!(!shm_rw);
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::OpenReadWriteShm, enospc);
                        got
                    };
                    let ro_shm_open = 'try_3: {
                        let r2 = match Database::open("/ro_wal.db") {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Database::close(r2);
                        Ok(())
                    };
                    assert!(matches!(ro_shm_open, Err(Error::Busy)));
                };
                Ok(())
            }
        }
    }
}

#[test]
fn workspace_scratch_preserves_full_on_enospc_and_maps_scratch_eof_to_io() -> TestResult {
    let enospc = IoKind::Other(libc::ENOSPC);
    {
        let _fs = MemRoot::new();

        {
            let _layer_0 = provide(&FAULT_CTRL, FaultCtrlMemory::provide());

            {
                let _layer_0 = provide_fs(FsFault::provide());

                let file = ws_unlinked("/", "df-ws")?;
                let result: Result<_, AnyError> = (|| {
                    ws_write(file, 0, b"0123456789abcdef")?;
                    let mut buf = Bytes::new();
                    assert!(matches!(ws_read(file, 0, 64, &mut buf), Err(Error::Io)));
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::WriteAt, enospc);
                        got
                    };
                    assert!(matches!(ws_write(file, 0, b"full"), Err(Error::Full)));
                    {
                        let arg_1 = IoKind::Other(libc::EIO);
                        let got = service(&FAULT_CTRL).arm(FaultOp::WriteAt, arg_1);
                        got
                    };
                    assert!(matches!(ws_write(file, 0, b"eio"), Err(Error::Io)));
                    Ok(())
                })();
                {
                    let mut f = file;
                    close_fd(&mut f.read);
                    close_fd(&mut f.write);
                }
                result
            }
        }
    }
}

#[test]
fn wal_disk_full_during_automatic_checkpoint_keeps_committed_insert_successful() -> TestResult {
    {
        let _layer_0 = heme_rt::sim::SimDisk::provide();

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            exec_writer(
                "/auto.db",
                "PRAGMA journal_mode=WAL; CREATE TABLE fruit(name TEXT, notes TEXT)",
            )?;
            {
                let w = Database::open_writer("/auto.db", "/")?;
                let mut w_scope = Scoped::new(w, Database::close);
                let w = &mut *w_scope;
                let db_sz = fs::stat("/auto.db")?.len;
                let shm_sz = if fs::exists("/auto.db-shm")? {
                    fs::stat("/auto.db-shm")?.len
                } else {
                    0
                };
                // Enough room to commit the ~140 KiB row to -wal, not enough to backfill main.
                {
                    let got = disk::faults(SimFsFaults {
                        eio_at: 0,
                        space: db_sz + shm_sz + 220_000,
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
                let _ = w.exec("PRAGMA wal_autocheckpoint=10; INSERT INTO fruit VALUES('pear', hex(zeroblob(70000)))")?;
                assert_eq!(query_count(w, "SELECT count(*) FROM fruit")?, 1);
                assert!(matches!(
                    w.exec("PRAGMA wal_checkpoint(PASSIVE)"),
                    Err(Error::Full)
                ));
            }
            assert!(fs::exists("/auto.db-wal")?);
            assert!(fs::stat("/auto.db-wal")?.len > 0);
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
            {
                let after = Database::open_writer("/auto.db", "/")?;
                let mut after_scope = Scoped::new(after, Database::close);
                let after = &mut *after_scope;
                assert!(integrity_ok(after)?);
                assert_eq!(query_count(after, "SELECT count(*) FROM fruit")?, 1);
                let _ = after.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
                assert!(integrity_ok(after)?);
            }
            {
                let ex = Database::open_writer("/auto_ex.db", "/")?;
                let mut ex_scope = Scoped::new(ex, Database::close);
                let ex = &mut *ex_scope;
                let _ = ex.exec("PRAGMA journal_mode=WAL; PRAGMA locking_mode=EXCLUSIVE; CREATE TABLE fruit(name TEXT, notes TEXT); PRAGMA wal_checkpoint(TRUNCATE)")?;
                let used = fs::stat("/auto.db")?.len
                    + fs::stat("/auto_ex.db")?.len
                    + (if fs::exists("/auto_ex.db-shm")? {
                        fs::stat("/auto_ex.db-shm")?.len
                    } else {
                        0
                    });
                {
                    let got = disk::faults(SimFsFaults {
                        eio_at: 0,
                        space: used + 220_000,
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
                let _ = ex.exec("PRAGMA wal_autocheckpoint=10; INSERT INTO fruit VALUES('pear', hex(zeroblob(70000)))")?;
                assert_eq!(query_count(ex, "SELECT count(*) FROM fruit")?, 1);
                assert!(matches!(
                    ex.exec("PRAGMA wal_checkpoint(TRUNCATE)"),
                    Err(Error::Full)
                ));
            }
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
            {
                let after_ex = Database::open_writer("/auto_ex.db", "/")?;
                let mut after_ex_scope = Scoped::new(after_ex, Database::close);
                let after_ex = &mut *after_ex_scope;
                assert!(integrity_ok(after_ex)?);
                assert_eq!(query_count(after_ex, "SELECT count(*) FROM fruit")?, 1);
                let _ = after_ex.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
                assert!(integrity_ok(after_ex)?);
                Ok(())
            }
        }
    }
}

#[test]
fn exclusive_wal_truncate_skips_rewriting_main_after_passive_and_failed_backfill_keeps_wal()
-> TestResult {
    let enospc = IoKind::Other(libc::ENOSPC);
    {
        let _fs = MemRoot::new();

        {
            let _layer_0 = provide(&FAULT_CTRL, FaultCtrlMemory::provide());

            {
                let _layer_0 = provide_fs(FsFault::provide());

                {
                    let db = Database::open_writer("/ex_skip.db", "/")?;
                    let mut db_scope = Scoped::new(db, Database::close);
                    let db = &mut *db_scope;
                    let _ = db.exec("PRAGMA journal_mode=WAL; PRAGMA locking_mode=EXCLUSIVE; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(v INT); INSERT INTO t VALUES(1),(2)")?;
                    // Seed stale marks for an earlier frontier so failed backfill exercises the reset.
                    let Base::Wal(mut seeded) = db.session.pager.snap.base else {
                        return Err(Error::Corrupt.into());
                    };
                    let Some(gen_) = seeded.generation else {
                        return Err(Error::Corrupt.into());
                    };
                    seeded.installed = Install::Through(gen_.id, 0);
                    seeded.restart = Restart::NextAppend;
                    db.session.pager.snap.base = Base::Wal(seeded);
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::WriteAt, enospc);
                        got
                    };
                    assert!(matches!(
                        db.exec("PRAGMA wal_checkpoint(PASSIVE)"),
                        Err(Error::Full)
                    ));
                    assert!(!db.is_poisoned());
                    let Base::Wal(after_fail) = db.session.pager.snap.base else {
                        return Err(Error::Corrupt.into());
                    };
                    assert!(
                        matches!(after_fail.installed, Install::Unknown)
                            && matches!(after_fail.restart, Restart::Continuing)
                    );
                    let _ = db.exec("PRAGMA wal_checkpoint(PASSIVE)")?;
                    assert!(fs::stat("/ex_skip.db-wal")?.len > 0);
                    // Already installed and drained: TRUNCATE must not rewrite main.
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::WriteAt, enospc);
                        got
                    };
                    let _ = db.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
                    assert!({
                        let got = service(&FAULT_CTRL).armed(FaultOp::WriteAt);
                        got
                    });
                    let _ = {
                        let got = service(&FAULT_CTRL).take(FaultOp::WriteAt);
                        got
                    };
                    assert_eq!(fs::stat("/ex_skip.db-wal")?.len, 0);
                    let _ = db.exec("INSERT INTO t VALUES(3)")?;
                    assert!(integrity_ok(db)?);
                    assert_eq!(query_count(db, "SELECT count(*) FROM t")?, 3);
                }
                {
                    let verify = Database::open_writer("/ex_skip.db", "/")?;
                    let mut verify_scope = Scoped::new(verify, Database::close);
                    let verify = &mut *verify_scope;
                    assert!(integrity_ok(verify)?);
                    assert_eq!(query_count(verify, "SELECT count(*) FROM t")?, 3);
                    Ok(())
                }
            }
        }
    }
}

#[test]
fn wal_automatic_checkpoint_propagates_sync_eio_and_poisoning_truncate_enospc() -> TestResult {
    let enospc = IoKind::Other(libc::ENOSPC);
    let eio = IoKind::Other(libc::EIO);
    {
        let _fs = MemRoot::new();

        {
            let _layer_0 = provide(&FAULT_CTRL, FaultCtrlMemory::provide());

            {
                let _layer_0 = provide_fs(FsFault::provide());

                {
                    let db = Database::open_writer("/auto_eio.db", "/")?;
                    let mut db_scope = Scoped::new(db, Database::close);
                    let db = &mut *db_scope;
                    let _ = db.exec("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(v INT); INSERT INTO t VALUES(0); PRAGMA wal_autocheckpoint=1")?;
                    // Keep the WAL generation warm so synchronous=NORMAL skips the commit sync
                    // and the first sync is ww_stable_wal inside auto_checkpoint_after_commit.
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::Sync, eio);
                        got
                    };
                    assert!(matches!(db.exec("INSERT INTO t VALUES(1)"), Err(Error::Io)));
                    assert!(!{
                        let got = service(&FAULT_CTRL).armed(FaultOp::Sync);
                        got
                    });
                    assert!(db.is_poisoned());
                }
                {
                    let verify = Database::open_writer("/auto_eio.db", "/")?;
                    let mut verify_scope = Scoped::new(verify, Database::close);
                    let verify = &mut *verify_scope;
                    assert_eq!(
                        query_count(verify, "SELECT count(*) FROM t WHERE v = 1")?,
                        1
                    );
                }
                // ENOSPC/EDQUOT from ww_stable_wal poisons the pager and propagates Error.Full
                // in both shared (when supported) and exclusive WAL modes.
                let mut full_codes: Vec<i32> = vec![libc::ENOSPC];
                if let Some(q) = posix_edquot() {
                    full_codes.push(q);
                }
                for ci in 0..full_codes.len() as u64 {
                    let kind = IoKind::Other(full_codes[ci as usize]);
                    for &excl in [false, true].iter() {
                        let tag = if excl { "ex" } else { "sh" };
                        let path = format!("/auto_full_{tag}_{ci}.db");
                        let db = Database::open_writer(&path, "/")?;
                        let mut db_scope = Scoped::new(db, Database::close);
                        let db = &mut *db_scope;
                        let lock_sql = if excl {
                            "PRAGMA locking_mode=EXCLUSIVE; "
                        } else {
                            ""
                        };
                        let _ = db.exec(&format!("PRAGMA journal_mode=WAL; {lock_sql}PRAGMA synchronous=NORMAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(v INT); INSERT INTO t VALUES(0); PRAGMA wal_autocheckpoint=1"))?;
                        {
                            let got = service(&FAULT_CTRL).arm(FaultOp::Sync, kind);
                            got
                        };
                        assert!(matches!(
                            db.exec("INSERT INTO t VALUES(1)"),
                            Err(Error::Full)
                        ));
                        assert!(!{
                            let got = service(&FAULT_CTRL).armed(FaultOp::Sync);
                            got
                        });
                        assert!(db.is_poisoned());
                    }
                }
                {
                    let db = Database::open_writer("/auto_trunc.db", "/")?;
                    let mut db_scope = Scoped::new(db, Database::close);
                    let db = &mut *db_scope;
                    let _ = db.exec("PRAGMA journal_mode=WAL; PRAGMA locking_mode=EXCLUSIVE; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(v INT); PRAGMA wal_checkpoint(TRUNCATE); PRAGMA wal_autocheckpoint=1")?;
                    // Failing ww_cut poisons the pager and must preserve Error.Full (not downgrade to Error.Io).
                    {
                        let got = service(&FAULT_CTRL).arm(FaultOp::Truncate, enospc);
                        got
                    };
                    assert!(matches!(
                        db.exec("INSERT INTO t VALUES(1)"),
                        Err(Error::Full)
                    ));
                    assert!(db.is_poisoned());
                    Ok(())
                }
            }
        }
    }
}
