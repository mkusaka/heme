use super::*;

/// Raw POSIX `S_IFREG` file-type bit.
pub const REGULAR_FILE_BIT: u16 = 0o100000;

#[derive(Debug)]
pub struct Create {
    pub path: Str,
    pub mode: u32,
    pub disk_mode: u16,
}

#[derive(Debug)]
pub struct SidecarModeSpy {
    pub main_path: Str,
    pub main_id: Option<FileId>,
    pub fd_mode: Option<u16>,
    pub path_mode: Option<u16>,
    pub fail_shm_create: bool,
    pub plain_creates: u64,
    pub creates: Vec<Create>,
}

impl SidecarModeSpy {
    pub fn note_main(&mut self, path: &str, id: Option<FileId>) {
        if *path == self.main_path && id.is_some() {
            self.main_id = id;
        }
    }
}

impl SidecarModeSpy {
    pub fn mask_path(&self, path: &str, st: Stat) -> Stat {
        if let Some(m) = self.path_mode
            && *path == self.main_path
        {
            Stat { mode: m, ..st }
        } else {
            st
        }
    }
}

impl SidecarModeSpy {
    pub fn modes_for(&self, path: &str) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        for c in self.creates.iter() {
            if c.path == *path {
                out.push(c.mode);
            }
        }
        out
    }
}

impl SidecarModeSpy {
    pub fn assert_all(&self, path: &str, want: u32) {
        let mut count: u64 = 0;
        for c in self.creates.iter() {
            if c.path == *path {
                assert_eq!(c.mode, want);
                count += 1;
            }
        }
        assert!(count > 0);
    }
}

impl SidecarModeSpy {
    pub fn assert_all_with_disk(&self, path: &str, want: u32, min_count: u64) -> u64 {
        let mut count: u64 = 0;
        for c in self.creates.iter() {
            if c.path == *path {
                assert_eq!(c.mode, want);
                assert_eq!((c.disk_mode as u32 & FILE_PERM_MASK), want);
                count += 1;
            }
        }
        assert!(count >= min_count);
        count
    }
}

pub struct FsSidecarModeSpy {
    state: Rc<RefCell<SidecarModeSpy>>,
}
impl FsSidecarModeSpy {
    pub fn provide(state: Rc<RefCell<SidecarModeSpy>>) -> Rc<Self> {
        Rc::new(Self { state })
    }
}
impl FsLayer for FsSidecarModeSpy {
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        if matches!(how, OpenHow::CreateNew) {
            (|s: &mut SidecarModeSpy| -> () {
                s.plain_creates += 1;
            })(&mut *self.state.borrow_mut());
        }
        let fd = fs::open(path, how)?;
        if let Ok(st) = fs::stat_fd(fd) {
            (|s: &mut SidecarModeSpy| s.note_main(path, st.file_id()))(
                &mut *self.state.borrow_mut(),
            );
        }
        Ok(fd)
    }
    fn open_mode_os(&self, path: &str, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        let shown = path;
        if matches!(how, OpenHow::CreateNew)
            && (|s: &mut SidecarModeSpy| {
                if s.fail_shm_create && shown.ends_with("-shm") {
                    s.fail_shm_create = false;
                    true
                } else {
                    false
                }
            })(&mut *self.state.borrow_mut())
        {
            return Err(io_of(libc::EIO, shown));
        }
        let fd = fs::open_mode_os(path, how, mode)?;
        let (id, disk_mode) = match fs::stat_fd(fd) {
            Ok(st) => (st.file_id(), st.mode),
            Err(_) => (None, 0),
        };
        (|s: &mut SidecarModeSpy| -> () {
            s.note_main(shown, id);
            if matches!(how, OpenHow::CreateNew) {
                s.creates.push(Create {
                    path: shown.to_text(),
                    mode,
                    disk_mode,
                });
            }
        })(&mut *self.state.borrow_mut());
        Ok(fd)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        let st = fs::stat(path)?;
        Ok((|s: &mut SidecarModeSpy| s.mask_path(path, st))(
            &mut *self.state.borrow_mut(),
        ))
    }
    fn stat_follow_os(&self, path: &str) -> Result<Stat, IoError> {
        let st = fs::stat_follow(path)?;
        let shown = path;
        Ok((|s: &mut SidecarModeSpy| s.mask_path(shown, st))(
            &mut *self.state.borrow_mut(),
        ))
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        let st = fs::stat_fd(fd)?;
        Ok((|s: &mut SidecarModeSpy| {
            if let Some(m) = s.fd_mode
                && s.main_id.is_some()
                && st.file_id() == s.main_id
            {
                Stat { mode: m, ..st }
            } else {
                st
            }
        })(&mut *self.state.borrow_mut()))
    }
}

pub fn chmod_path(path: &str, mode: u32) -> Result<(), IoError> {
    let fd = fs::open(path, OpenHow::Read)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    set_file_mode(fd, mode)
}

pub fn file_perm_bits(path: &str) -> Result<u32, IoError> {
    Ok(fs::stat(path)?.mode as u32 & FILE_PERM_MASK)
}

pub fn assert_owner_rw_within(path: &str, want_req: u32) -> Result<(), IoError> {
    let got = file_perm_bits(path)?;
    assert_eq!((got & OWNER_RW_MODE), OWNER_RW_MODE);
    assert_eq!((got & (FILE_PERM_MASK ^ want_req)), 0);
    Ok(())
}

#[test]
fn sidecar_mode_of_maps_raw_stat_mode_bits_and_fails_closed_without_main() -> TestResult {
    let cases: &[(u16, u32)] = &[
        (0, 0o644),
        (REGULAR_FILE_BIT, 0o600),
        (REGULAR_FILE_BIT | 0o400, 0o600),
        (REGULAR_FILE_BIT | 0o440, 0o640),
        (REGULAR_FILE_BIT | 0o444, 0o644),
        (REGULAR_FILE_BIT | 0o600, 0o600),
        (REGULAR_FILE_BIT | 0o640, 0o640),
        (REGULAR_FILE_BIT | 0o644, 0o644),
        (REGULAR_FILE_BIT | 0o660, 0o660),
        (REGULAR_FILE_BIT | 0o7755, 0o755),
        (REGULAR_FILE_BIT | 0o7600, 0o600),
    ];
    for &(raw, want) in cases.iter() {
        assert_eq!(sidecar_mode_of(raw), want);
    }
    {
        let _fs = MemRoot::new();

        assert!(matches!(sidecar_mode(None), Err(Error::Io)));
        Ok(())
    }
}

#[test]
fn sidecar_creation_reads_main_fd_mode_at_every_sidecar_site_and_keeps_new_main_0o644() -> TestResult
{
    // Virtual filesystem (Stat.mode == 0) keeps 0o644 everywhere.
    {
        let _fs = MemRoot::new();

        let spy = Rc::new(RefCell::new(SidecarModeSpy {
            main_path: Str::lit("/mem.db"),
            main_id: None,
            fd_mode: None,
            path_mode: None,
            fail_shm_create: false,
            plain_creates: 0,
            creates: Vec::new(),
        }));
        {
            let _layer_0 = provide_fs(FsSidecarModeSpy::provide(spy.clone()));

            let db = Database::open_writer("/mem.db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(
                "CREATE TABLE t(x INT); PRAGMA journal_mode=WAL; INSERT INTO t VALUES (1);",
            )?;
        }
        (|s: &mut SidecarModeSpy| -> () {
            assert_eq!(s.plain_creates, 0);
            assert!(s.modes_for("/mem.db") == vec![0o644]);
            s.assert_all("/mem.db-journal", 0o644);
            s.assert_all("/mem.db-wal", 0o644);
            if shared_wal_supported() {
                s.assert_all("/mem.db-shm", 0o644);
            }
        })(&mut *spy.borrow_mut());
    }
    // stat_fd returns 0o600 while path stat returns 0o644: every sidecar uses the
    // open main descriptor, while the new main DB itself stays 0o644.
    {
        let _fs = MemRoot::new();

        let spy = Rc::new(RefCell::new(SidecarModeSpy {
            main_path: Str::lit("/priv.db"),
            fd_mode: Some(REGULAR_FILE_BIT | 0o600),
            path_mode: Some(REGULAR_FILE_BIT | 0o644),
            main_id: None,
            fail_shm_create: false,
            plain_creates: 0,
            creates: Vec::new(),
        }));
        {
            let _layer_0 = provide_fs(FsSidecarModeSpy::provide(spy.clone()));

            {
                let db = Database::open_writer("/priv.db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("CREATE TABLE t(x INT);")?;
                (|s: &mut SidecarModeSpy| -> () {
                    assert!(s.modes_for("/priv.db") == vec![0o644]);
                    s.assert_all("/priv.db-journal", 0o600);
                    s.creates.clear();
                })(&mut *spy.borrow_mut());
                // WAL switch: ww_probe_wal (-wal), page-1 DELETE journal, acquire.blood (-shm).
                let _ = db.exec("PRAGMA journal_mode=WAL;")?;
                (|s: &mut SidecarModeSpy| -> () {
                    assert!(s.modes_for("/priv.db-wal") == vec![0o600]);
                    s.assert_all("/priv.db-journal", 0o600);
                    if shared_wal_supported() {
                        assert!(s.modes_for("/priv.db-shm") == vec![0o600]);
                    }
                    s.creates.clear();
                    s.fd_mode = Some(REGULAR_FILE_BIT | 0o640);
                })(&mut *spy.borrow_mut());
                // First WAL commit: ww_create_or_adopt_wal (-wal) sees updated open-fd mode.
                let _ = db.exec("INSERT INTO t VALUES (1);")?;
                (|s: &mut SidecarModeSpy| -> () {
                    assert!(s.modes_for("/priv.db-wal") == vec![0o640]);
                })(&mut *spy.borrow_mut());
            }
            if shared_wal_supported() {
                // Reopen without -shm: attach_index failed-shm empty -wal probe, then guard_create_shm.
                assert!(!fs::exists("/priv.db-shm")? && !fs::exists("/priv.db-wal")?);
                (|s: &mut SidecarModeSpy| -> () {
                    s.creates.clear();
                    s.fd_mode = Some(REGULAR_FILE_BIT | 0o600);
                    s.fail_shm_create = true;
                })(&mut *spy.borrow_mut());
                match Database::open_writer("/priv.db", "/") {
                    Ok(db) => {
                        Database::close(db);
                        assert!(false);
                    }
                    Err(e) => {
                        assert!(matches!(e, Error::Io));
                    }
                }
                (|s: &mut SidecarModeSpy| -> () {
                    assert!(s.modes_for("/priv.db-wal") == vec![0o600]);
                })(&mut *spy.borrow_mut());
                if fs::exists("/priv.db-wal")? {
                    fs::remove("/priv.db-wal")?;
                }
                (|s: &mut SidecarModeSpy| -> () {
                    s.creates.clear();
                    s.fd_mode = Some(REGULAR_FILE_BIT | 0o400);
                })(&mut *spy.borrow_mut());
                let rd = Database::open("/priv.db")?;
                let mut rd_scope = Scoped::new(rd, Database::close);
                let rd = &mut *rd_scope;
                (|s: &mut SidecarModeSpy| -> () {
                    assert!(s.modes_for("/priv.db-shm") == vec![0o600]);
                })(&mut *spy.borrow_mut());
            }
        }
        assert_eq!(
            (|s: &mut SidecarModeSpy| s.plain_creates)(&mut *spy.borrow_mut()),
            0
        );
        Ok(())
    }
}

#[test]
fn posix_sidecars_inherit_0o600_and_preserve_owner_rw_for_0o400_0o444_main_modes() -> TestResult {
    if !matches!(target_os(), Os::Linux | Os::MacOs) {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-sidecar-mode")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        // Pre-created 0o600 database: check both requested and on-disk modes across
        // -journal (including the WAL-switch rollback journal), -wal probe, -wal, and -shm.
        let db600 = format!("{dir}/p600.db");
        close_quiet(fs::open_mode_os(&db600, OpenHow::CreateNew, 0o600)?);
        {
            let spy = Rc::new(RefCell::new(SidecarModeSpy {
                main_path: db600.to_text(),
                main_id: None,
                fd_mode: None,
                path_mode: None,
                fail_shm_create: false,
                plain_creates: 0,
                creates: Vec::new(),
            }));
            {
                let _layer_0 = provide_fs(FsSidecarModeSpy::provide(spy.clone()));

                let db = Database::open_writer(&db600, dir)?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("CREATE TABLE t(x INT); INSERT INTO t VALUES (1);")?;
                let j_before = (|s: &mut SidecarModeSpy| {
                    s.assert_all_with_disk(&format!("{db600}-journal"), 0o600, 1)
                })(&mut *spy.borrow_mut());
                let _ = db.exec("PRAGMA journal_mode=WAL; INSERT INTO t VALUES (2);")?;
                (|s: &mut SidecarModeSpy| -> () {
                    let _ =
                        s.assert_all_with_disk(&format!("{db600}-journal"), 0o600, j_before + 1);
                    let _ = s.assert_all_with_disk(&format!("{db600}-wal"), 0o600, 2);
                    let _ = s.assert_all_with_disk(&format!("{db600}-shm"), 0o600, 1);
                    assert_eq!(s.plain_creates, 0);
                })(&mut *spy.borrow_mut());
                assert_eq!(file_perm_bits(&format!("{db600}-wal"))?, 0o600);
                assert_eq!(file_perm_bits(&format!("{db600}-shm"))?, 0o600);
            }
        }
        // Read-only 0o400 and 0o444 main modes retain owner rw so finish_claimed_file's
        // read-write reopen succeeds without EACCES on -journal, -wal, and -shm.
        for &(db_mode, want_req) in [(0o400u32, 0o600u32), (0o444u32, 0o644u32)].iter() {
            let ro_db = format!("{dir}/ro-{db_mode}.db");
            {
                let spy = Rc::new(RefCell::new(SidecarModeSpy {
                    main_path: ro_db.to_text(),
                    main_id: None,
                    fd_mode: None,
                    path_mode: None,
                    fail_shm_create: false,
                    plain_creates: 0,
                    creates: Vec::new(),
                }));
                {
                    let _layer_0 = provide_fs(FsSidecarModeSpy::provide(spy.clone()));

                    let mut db = Database::open_writer(&ro_db, dir)?;
                    let result: Result<_, AnyError> = (|| {
                        let _ = db.exec("CREATE TABLE t(x INT);")?;
                        chmod_path(&ro_db, db_mode)?;
                        (|s: &mut SidecarModeSpy| s.creates.clear())(&mut *spy.borrow_mut());
                        let _ = db.exec("INSERT INTO t VALUES (1); PRAGMA journal_mode=WAL; INSERT INTO t VALUES (2);")?;
                        (|s: &mut SidecarModeSpy| -> () {
                            s.assert_all(&format!("{ro_db}-journal"), want_req);
                            s.assert_all(&format!("{ro_db}-wal"), want_req);
                            assert!(s.modes_for(&format!("{ro_db}-shm")) == vec![want_req]);
                        })(&mut *spy.borrow_mut());
                        assert_owner_rw_within(&format!("{ro_db}-wal"), want_req)?;
                        assert_owner_rw_within(&format!("{ro_db}-shm"), want_req)?;
                        Ok(())
                    })();
                    {
                        Database::close(db);
                        let _ = chmod_path(&ro_db, 0o600);
                    }
                    result?;
                }
                assert_eq!(
                    (|s: &mut SidecarModeSpy| s.plain_creates)(&mut *spy.borrow_mut()),
                    0
                );
            }
            // Call sidecar_mode and guard_create_shm directly on an O_RDONLY main fd; full
            // Database.open without -shm still hits pre-existing guard_main_alone EBADF on O_RDONLY.
            chmod_path(&ro_db, db_mode)?;
            let result: Result<_, AnyError> = (|| {
                let ro_fd = fs::open(&ro_db, OpenHow::Read)?;
                let ro_st = match fs::stat_fd(ro_fd) {
                    Ok(st) => st,
                    Err(e) => {
                        close_quiet(ro_fd);
                        return Err(e.into());
                    }
                };
                let Some(ro_id) = ro_st.file_id() else {
                    close_quiet(ro_fd);
                    return Err(Error::Io.into());
                };
                let mut ro_slot: Option<FileRef> = Some(FileRef {
                    id: ro_id,
                    raw: adopt_fd(ro_fd),
                    reader: -1,
                });
                let result: Result<_, AnyError> = (|| {
                    let req = sidecar_mode(ro_slot)?;
                    assert_eq!(req, want_req);
                    let shm_probe = format!("{dir}/ro-{db_mode}-probe-shm");
                    match guard_create_shm(&shm_probe, ShmCreate::Required, req)? {
                        ShmOpen::Created(file) => {
                            let mut s: Option<FileRef> = Some(file);
                            close_slot(&mut s);
                        }
                        ShmOpen::Adopted(file) => {
                            let mut s: Option<FileRef> = Some(file);
                            close_slot(&mut s);
                            assert!(false);
                        }
                        ShmOpen::Unavailable => {
                            assert!(false);
                        }
                    }
                    assert_owner_rw_within(&shm_probe, want_req)?;
                    Ok(())
                })();
                close_slot(&mut ro_slot);
                result
            })();
            let _ = chmod_path(&ro_db, 0o600);
            result?;
        }
        Ok(())
    }
}
