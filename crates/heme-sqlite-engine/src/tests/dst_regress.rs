use super::*;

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

pub fn run_refresh_case(w: &mut Database, kind: RefreshKind) -> Result<bool, Error> {
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    match kind {
        RefreshKind::WriterLocked => refresh_writer_locked_in(&mut w.session.pager, none),
        RefreshKind::Pager => refresh_pager_in(&mut w.session.pager, none),
    }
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
