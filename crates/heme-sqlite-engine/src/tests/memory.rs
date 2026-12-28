use super::*;

// Private volumes run on MemoryBase alone. Under MmNoFs every file-service
// call is counted and refused, so a passing run made none.
pub trait MmCalls {
    fn bump(&self);
    fn total(&self) -> u64;
}
pub static MM_CALLS: Service<dyn MmCalls> = Service::new();

pub struct MmCallsMem {
    calls: Rc<RefCell<u64>>,
}
impl MmCallsMem {
    pub fn provide() -> Rc<Self> {
        let calls = Rc::new(RefCell::new(0));
        Rc::new(Self { calls })
    }
}
impl MmCalls for MmCallsMem {
    fn bump(&self) {
        (|n: &mut u64| -> () {
            *n += 1;
        })(&mut *self.calls.borrow_mut());
    }
    fn total(&self) -> u64 {
        (|n: &mut u64| *n)(&mut *self.calls.borrow_mut())
    }
}

pub fn mm_refuse() -> IoError {
    {
        let got = service(&MM_CALLS).bump();
        got
    };
    io_error(IoKind::Denied, "private volume")
}

pub struct MmNoFs {}
impl MmNoFs {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self {})
    }
}
impl FsLayer for MmNoFs {
    fn read(&self, _path: &str) -> Result<Vec<u8>, IoError> {
        Err(mm_refuse())
    }
    fn write(&self, _path: &str, _bytes: &Vec<u8>) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn stat(&self, _path: &str) -> Result<Stat, IoError> {
        Err(mm_refuse())
    }
    fn stat_fd(&self, _fd: Fd) -> Result<Stat, IoError> {
        Err(mm_refuse())
    }
    fn remove(&self, _path: &str) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn rename(&self, _from: &str, _to: &str) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn exists(&self, _path: &str) -> Result<bool, IoError> {
        Err(mm_refuse())
    }
    fn make_dir_all(&self, _path: &str) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn open(&self, _path: &str, _how: OpenHow) -> Result<Fd, IoError> {
        Err(mm_refuse())
    }
    fn write_all(&self, _fd: Fd, _bytes: &[u8]) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn sync(&self, _fd: Fd, _how: SyncMode) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn lock(&self, _fd: Fd, _how: FlockMode) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn read_at(&self, _fd: Fd, _at: u64, _len: u64, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(mm_refuse())
    }
    fn write_at(&self, _fd: Fd, _at: u64, _bytes: &[u8]) -> Result<u64, IoError> {
        Err(mm_refuse())
    }
    fn truncate(&self, _fd: Fd, _len: u64) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
        {
            let got = service(&MM_CALLS).bump();
            got
        };
        (7, 11)
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        {
            let got = service(&MM_CALLS).bump();
            got
        };
        {
            let _layer_0 = provide_fs(EmptyFs::provide());

            fs::close(fd)
        }
    }
    fn open_mode_os(&self, _path: &str, _how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
        Err(mm_refuse())
    }
    fn stat_follow_os(&self, _path: &str) -> Result<Stat, IoError> {
        Err(mm_refuse())
    }
    fn link_os(&self, _from: &str, _to: &str) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn sync_dir_os(&self, _dir: &str) -> Result<(), IoError> {
        Err(mm_refuse())
    }
    fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
        Err(mm_refuse())
    }
}

/// Whether a one-row statement answers exactly the text `want`.
pub fn mm_text(db: &mut Database, sql: &str, want: &[u8]) -> Result<bool, Error> {
    let mut st = db.prepare(sql)?;
    let read: Result<bool, Error> = 'try_1: {
        if !matches!(
            match st.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
            StepResult::Row
        ) {
            break 'try_1 Err(Error::Corrupt);
        }
        Ok(text_is(
            match st.column(0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
            want,
        ))
    };
    checked_finish(st, db)?;
    match read {
        Ok(same) => Ok(same),
        Err(e) => Err(e),
    }
}

/// No scratch descriptor and no main, journal or log file behind the pager.
pub fn mm_no_files(p: &Pager) -> bool {
    matches!(p.work.meta_file, None)
        && matches!(p.work.bodies, None)
        && matches!(p.work.spool_file, None)
        && matches!(p.files.main, None)
        && matches!(p.files.journal, None)
        && matches!(p.files.wal, None)
        && matches!(p.files.shm, None)
}
