use super::*;

// WAL writer/reader concurrency: shared presence, transaction write-lock
// scoping, deferred snapshot validation, busy_timeout waits and lock cleanup.
pub fn wc_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let result = db.query(sql)?;
    if matches!(result.cell(0, 0), Some(_))
        && let OwnedVal::Int(n) = &result.rows[0].vals[0]
    {
        return Ok(*n);
    }
    Err(Error::Corrupt)
}

pub fn wc_integer_cell(value: &OwnedVal) -> Result<i64, Error> {
    if let OwnedVal::Int(n) = value {
        return Ok(*n);
    }
    Err(Error::Corrupt)
}

pub fn wc_stmt_int(st: &Statement, column: u32) -> Result<i64, Error> {
    wc_integer_cell(st.column(column)?)
}

pub fn wc_finish_stmt(st: Statement, db: &mut Database) -> bool {
    match Statement::finish(st, db) {
        StatementEnd::Closed => true,
        StatementEnd::Failed(e) => {
            let _ = e;
            false
        }
        StatementEnd::WrongOwner(still_live) => {
            release_statement(still_live);
            false
        }
    }
}

pub fn wc_seed(path: &str, scratch: &str) -> Result<(), Error> {
    let mut db = Database::open_writer(path, scratch)?;
    let result: Result<_, Error> = (|| {
        let _ = db.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,0),(2,0)")?;
        Ok(())
    })();
    close_database_with(db, WalClose::Keep);
    result
}

pub fn wc_write_lock_free(path: &str, scratch: &str) -> bool {
    let mut db = match Database::open_writer(path, scratch) {
        Ok(d) => d,
        Err(_) => return false,
    };
    let got = match 'try_1: {
        let _ = match db.exec("BEGIN IMMEDIATE") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(e) => {
            let _ = e;
            false
        }
    };
    if got {
        let _ = db.exec("ROLLBACK");
    }
    Database::close(db);
    got
}

#[derive(Clone, Copy, Debug)]
pub struct WcContendResult {
    pub started: bool,
    pub elapsed_ns: u64,
    pub worker: i32,
    pub busy: bool,
}

/// Holds the write lock for `hold`; `ready` turns 1 once it does.
pub fn wc_holder(path: &str, scratch: &str, ready: &AtomicU64, hold: std::time::Duration) -> i32 {
    wc_hold(path, scratch, ready, &["BEGIN IMMEDIATE"], hold)
}

pub fn wc_hold(
    path: &str,
    scratch: &str,
    ready: &AtomicU64,
    sql: &[&str],
    hold: std::time::Duration,
) -> i32 {
    use std::sync::atomic::Ordering::Release;
    let Ok(mut db) = Database::open_writer(path, scratch) else {
        ready.store(91, Release);
        return -1;
    };
    Database::set_busy_timeout(
        &mut db,
        Duration {
            ns: if sql.len() > 1 { 4_000_000_000 } else { 0 },
        },
    );
    if !sql.iter().all(|s| db.exec(s).is_ok()) {
        ready.store(92, Release);
        Database::close(db);
        return -2;
    }
    ready.store(1, Release);
    std::thread::sleep(hold);
    let ended = db.exec("COMMIT").is_ok();
    Database::close(db);
    if ended { 0 } else { -3 }
}

fn wc_wait_ready(ready: &AtomicU64) {
    for _ in 0..4000 {
        if ready.load(std::sync::atomic::Ordering::Acquire) != 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

pub fn wc_contend_elapsed(
    path: &str,
    scratch: &str,
    timeout_ms: i64,
    hold_ns: u64,
) -> Result<WcContendResult, Error> {
    let mut db = Database::open_writer(path, scratch)?;
    Database::set_busy_timeout(
        &mut db,
        Duration {
            ns: timeout_ms * 1_000_000,
        },
    );
    let ready = AtomicU64::new(0);
    let mut failure = None;
    let outcome = std::thread::scope(|s| {
        let t = s.spawn(|| {
            wc_holder(
                path,
                scratch,
                &ready,
                std::time::Duration::from_nanos(hold_ns),
            )
        });
        wc_wait_ready(&ready);
        let at = now_ns();
        let begun = db.exec("BEGIN IMMEDIATE");
        let took = now_ns() - at;
        let started = begun.is_ok();
        let busy = matches!(begun, Err(Error::Busy));
        if started {
            let _ = db.exec("ROLLBACK");
        } else if !busy {
            failure = begun.err();
        }
        WcContendResult {
            started,
            elapsed_ns: took,
            worker: t.join().unwrap_or(-9),
            busy,
        }
    });
    Database::close(db);
    match failure {
        Some(e) => Err(e),
        None => Ok(outcome),
    }
}

/// Race both an absent-file lease and a fresh open against the final unlink.
pub struct FsCreateOnWalUnlink {
    peer: Rc<RefCell<Database>>,
    busy: Rc<RefCell<Option<bool>>>,
}
impl FsCreateOnWalUnlink {
    pub fn provide(peer: Rc<RefCell<Database>>, busy: Rc<RefCell<Option<bool>>>) -> Rc<Self> {
        Rc::new(Self { peer, busy })
    }
}
impl FsLayer for FsCreateOnWalUnlink {
    fn remove(&self, path: &str) -> Result<(), IoError> {
        if path == "/db-wal" {
            let refused = (|db: &mut Database| {
                matches!(db.exec("PRAGMA journal_mode=WAL"), Err(Error::Busy))
            })(&mut *self.peer.borrow_mut());
            let blocked = matches!(wc_seed("/db", "/"), Err(Error::Busy));
            (|seen: &mut Option<bool>| -> () {
                *seen = Some(seen.unwrap_or(true) && refused && blocked);
            })(&mut *self.busy.borrow_mut());
        }
        fs::remove(path)
    }
}

/// Read a little-endian `u16` at `at` for WAL-index hash slot reads.
pub fn le16(b: &[u8], at: u64) -> Result<u16, Error> {
    if !span_ok(b, at, 2) {
        return Err(Error::Corrupt);
    }
    Ok(load_u16_le(b, at))
}

#[test]
fn wal_concurrency_simultaneous_wal_creation_preserves_the_winning_commit() -> TestResult {
    let _disk = heme_rt::sim::SimDisk::provide();
    let _fs = heme_rt::sys::SimFs::provide();
    let peer = Rc::new(RefCell::new(Database::open_writer("/db", "/")?));
    let busy = Rc::new(RefCell::new(None));
    {
        let _layer = provide_fs(FsCreateOnWalUnlink::provide(peer.clone(), busy.clone()));
        wc_seed("/db", "/")?;
    }
    assert_eq!(*busy.borrow(), Some(true));
    let db = Database::open_writer("/db", "/")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    assert_eq!(wc_int(db, "SELECT count(*) FROM t")?, 2);
    assert_eq!(&*q_text(db, "PRAGMA journal_mode")?, "wal");
    let _ = db.exec("PRAGMA journal_mode=WAL; INSERT INTO t VALUES(3,0)")?;
    assert_eq!(wc_int(db, "SELECT count(*) FROM t")?, 3);
    let Ok(peer) = Rc::try_unwrap(peer) else {
        panic!("the peer has one owner")
    };
    Database::close(peer.into_inner());
    Ok(())
}

pub struct FsSidecarOnWalUnlink {
    sidecar: Str,
}
impl FsSidecarOnWalUnlink {
    pub fn provide(sidecar: Str) -> Rc<Self> {
        Rc::new(Self { sidecar })
    }
}
impl FsLayer for FsSidecarOnWalUnlink {
    fn remove(&self, path: &str) -> Result<(), IoError> {
        fs::remove(path)?;
        if path == "/db-wal" {
            fs::write(&self.sidecar, &[42])?;
        };
        Ok(())
    }
}

#[test]
fn wal_concurrency_a_sidecar_appearing_after_the_probe_blocks_page_one_publication() -> TestResult {
    for &sidecar in ["/db-shm", "/db-wal", "/db-journal"].iter() {
        {
            let _fs = MemRoot::new();

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            {
                let _layer_0 = provide_fs(FsSidecarOnWalUnlink::provide(sidecar.to_text()));

                assert!(matches!(
                    db.exec("PRAGMA journal_mode=WAL"),
                    Err(Error::Busy)
                ));
            }
            assert_eq!(fs::stat("/db")?.len, 0);
            assert_eq!(fs::stat(sidecar)?.len, 1);
        }
    }
    Ok(())
}

#[test]
fn wal_concurrency_idle_wal_writers_coexist_and_refresh_after_each_other_s_commits() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec("BEGIN IMMEDIATE; UPDATE t SET v=1 WHERE k=1; COMMIT")?;
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 1);
        let _ = b.exec("BEGIN IMMEDIATE; UPDATE t SET v=2 WHERE k=1; COMMIT")?;
        assert_eq!(wc_int(a, "SELECT v FROM t WHERE k=1")?, 2);
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        assert_eq!(wc_int(reader, "SELECT v FROM t WHERE k=1")?, 2);
        let _ = a.exec("UPDATE t SET v=3 WHERE k=1")?;
        assert_eq!(wc_int(reader, "SELECT v FROM t WHERE k=1")?, 3);
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 3);
        let _ = b.exec("BEGIN IMMEDIATE")?;
        assert!(!wc_write_lock_free("/db", "/"));
        let _ = b.exec("ROLLBACK")?;
        assert!(wc_write_lock_free("/db", "/"));
        Ok(())
    }
}

#[test]
fn wal_concurrency_reader_statement_keeps_its_snapshot_while_a_writer_commits() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let mut st = reader.prepare("SELECT k, v FROM t ORDER BY k")?;
        let run = match 'try_2: {
            assert!(
                (match st.step(reader) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match wc_stmt_int(&st, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
                0
            );
            let writer = match Database::open_writer("/db", "/") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let mut writer_scope = Scoped::new(writer, Database::close);
            let writer = &mut *writer_scope;
            let _ = match writer.exec("UPDATE t SET v=7") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match st.step(reader) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match wc_stmt_int(&st, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
                0
            );
            assert!(
                (match st.step(reader) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        let finished = match Statement::finish(st, reader) {
            StatementEnd::Closed => Ok(()),
            StatementEnd::Failed(e) => Err(e),
            StatementEnd::WrongOwner(still_live) => {
                release_statement(still_live);
                Err(Error::Usage)
            }
        };
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = finished {
            return Err(e.into());
        }
        assert_eq!(wc_int(reader, "SELECT sum(v) FROM t")?, 14);
        Ok(())
    }
}

#[test]
fn wal_concurrency_begin_immediate_holds_the_wal_write_lock_before_any_page_edit() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec("BEGIN IMMEDIATE")?;
        assert!(!wc_write_lock_free("/db", "/"));
        assert!(matches!(b.exec("BEGIN IMMEDIATE"), Err(Error::Busy)));
        assert!(!in_transaction(&b.session.pager));
        assert!(matches!(b.exec("BEGIN EXCLUSIVE"), Err(Error::Busy)));
        assert!(!in_transaction(&b.session.pager));
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 0);
        let _ = a.exec("ROLLBACK")?;
        assert!(wc_write_lock_free("/db", "/"));
        let _ = b.exec("BEGIN IMMEDIATE; UPDATE t SET v=4 WHERE k=1; COMMIT")?;
        assert_eq!(wc_int(a, "SELECT v FROM t WHERE k=1")?, 4);
        Ok(())
    }
}

#[test]
fn wal_concurrency_stale_begin_deferred_snapshot_fails_busy_on_first_write_and_keeps_newer_wal_frames()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec("BEGIN DEFERRED")?;
        assert_eq!(wc_int(a, "SELECT v FROM t WHERE k=1")?, 0);
        let _ = b.exec("BEGIN IMMEDIATE; UPDATE t SET v=5 WHERE k=1; COMMIT")?;
        assert_eq!(wc_int(a, "SELECT v FROM t WHERE k=1")?, 0);
        assert!(matches!(
            a.exec("UPDATE t SET v=9 WHERE k=1"),
            Err(Error::Busy)
        ));
        assert!(in_transaction(&a.session.pager));
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 5);
        assert!(wc_write_lock_free("/db", "/"));
        let _ = a.exec("ROLLBACK")?;
        assert_eq!(wc_int(a, "SELECT v FROM t WHERE k=1")?, 5);
        let _ = a.exec("BEGIN DEFERRED; UPDATE t SET v=9 WHERE k=1; COMMIT")?;
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 9);
        Ok(())
    }
}

pub fn wc_close_pending_tx(path: &str, scratch: &str) -> bool {
    let mut a = match Database::open_writer(path, scratch) {
        Ok(d) => d,
        Err(_) => return false,
    };
    let began = match 'try_3: {
        let _ = match a.exec("BEGIN IMMEDIATE") {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(e) => {
            let _ = e;
            false
        }
    };
    let locked = began && !wc_write_lock_free(path, scratch);
    Database::close(a);
    locked
}

#[test]
fn wal_concurrency_wal_write_lock_releases_on_rollback_failed_statement_close_and_stale_error()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ = a.exec("BEGIN IMMEDIATE")?;
        assert!(!wc_write_lock_free("/db", "/"));
        let _ = a.exec("ROLLBACK")?;
        assert!(wc_write_lock_free("/db", "/"));
        assert!(matches!(
            a.exec("INSERT INTO t VALUES(1, 99)"),
            Err(Error::Constraint)
        ));
        assert!(wc_write_lock_free("/db", "/"));
        assert!(wc_close_pending_tx("/db", "/"));
        assert!(wc_write_lock_free("/db", "/"));
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let c = Database::open_writer("/db", "/")?;
        let mut c_scope = Scoped::new(c, Database::close);
        let c = &mut *c_scope;
        let _ = b.exec("BEGIN DEFERRED")?;
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 0);
        let _ = c.exec("UPDATE t SET v=6 WHERE k=1")?;
        assert!(matches!(
            b.exec("UPDATE t SET v=8 WHERE k=1"),
            Err(Error::Busy)
        ));
        assert!(wc_write_lock_free("/db", "/"));
        let _ = b.exec("ROLLBACK")?;
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 6);
        Ok(())
    }
}

#[test]
fn wal_concurrency_busy_timeout_retries_a_live_wal_write_lock_and_times_out_cleanly() -> TestResult
{
    if target_os() as u8 == 2 || target_os() as u8 == 3 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-busy")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wc_seed(&path, dir)?;
        {
            let waited = wc_contend_elapsed(&path, dir, 2_000, 180_000_000)?;
            assert!(waited.worker == 0 && waited.started && !waited.busy);
            assert!(waited.elapsed_ns >= 80_000_000 && waited.elapsed_ns < 1_500_000_000);
            let timed = wc_contend_elapsed(&path, dir, 70, 320_000_000)?;
            assert!(timed.worker == 0 && !timed.started && timed.busy);
            assert!(timed.elapsed_ns >= 40_000_000 && timed.elapsed_ns < 300_000_000);
            assert!(wc_write_lock_free(&path, dir));
            Ok(())
        }
    }
}

pub fn wc_read(path: &str) -> Result<Vec<u8>, Error> {
    match fs::read(path) {
        Ok(v) => Ok(v),
        Err(e) => {
            let _ = e;
            Err(Error::Io)
        }
    }
}

pub fn wc_meta_free_blocks(p: &mut Pager) -> Result<u64, Error> {
    let mut count = 0u64;
    let mut cur = p.work.meta.free;
    loop {
        let Some(block) = cur else {
            break;
        };
        let slot = ws_meta_slot(&mut p.work, block)?;
        let next = load_u64_le(&p.work.meta.bytes[slot.raw as usize], 0);
        count += 1;
        if next == 0 {
            break;
        }
        cur = Some(BlockId { raw: next });
    }
    Ok(count)
}

pub fn wc_checkpoint(db: &mut Database, sql: &str) -> Result<(i64, i64, i64), Error> {
    let mut st = db.prepare(sql)?;
    let run = match 'try_4: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        }) != StepResult::Row
        {
            break 'try_4 Err(Error::Corrupt);
        }
        let busy = match wc_stmt_int(&st, 0) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        let log = match wc_stmt_int(&st, 1) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        let installed = match wc_stmt_int(&st, 2) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        }) != StepResult::Done
        {
            break 'try_4 Err(Error::Corrupt);
        }
        Ok(Ok((busy, log, installed)))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    };
    let finished = match Statement::finish(st, db) {
        StatementEnd::Closed => Ok(()),
        StatementEnd::Failed(e) => Err(e),
        StatementEnd::WrongOwner(still_live) => {
            release_statement(still_live);
            Err(Error::Usage)
        }
    };
    if let Err(e) = run {
        return Err(e);
    }
    if let Err(e) = finished {
        return Err(e);
    }
    let Ok(out) = run else {
        return Err(Error::Corrupt);
    };
    Ok(out)
}

#[test]
fn wal_concurrency_repinning_keeps_the_same_physical_read_slot_across_commits() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(
            "PRAGMA wal_autocheckpoint=0; BEGIN IMMEDIATE; UPDATE t SET v=1 WHERE k=1; COMMIT",
        )?;
        let Guard::Live(pin1) = db.session.pager.lease.guard else {
            return Err(Error::Busy.into());
        };
        let ReadSlot::Positive(slot1, _) = pin1.slot else {
            return Err(Error::Busy.into());
        };
        let _ = db.exec("BEGIN IMMEDIATE; UPDATE t SET v=2 WHERE k=1; COMMIT")?;
        let Guard::Live(pin2) = db.session.pager.lease.guard else {
            return Err(Error::Busy.into());
        };
        let ReadSlot::Positive(slot2, _) = pin2.slot else {
            return Err(Error::Busy.into());
        };
        assert!(slot1 == slot2 && pin2.published.end > pin1.published.end);
        assert!(!db.session.pager.read_lock_held);
        let shm = wc_read("/db-shm")?;
        assert_eq!(le32(&shm, 100 + slot2 as u64 * 4)?, pin2.published.end);
        let other = Database::open_writer("/db", "/")?;
        let mut other_scope = Scoped::new(other, Database::close);
        let other = &mut *other_scope;
        let _ = other.exec("UPDATE t SET v=3 WHERE k=1")?;
        assert_eq!(wc_int(db, "SELECT v FROM t WHERE k=1")?, 3);
        Ok(())
    }
}

#[test]
fn wal_concurrency_publishing_frames_preserves_walckptinfo_and_a_live_reader_mark() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        let mut st = reader.prepare("SELECT k, v FROM t ORDER BY k")?;
        let run = match 'try_5: {
            if (match st.step(reader) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }) != StepResult::Row
            {
                break 'try_5 Err(Error::Corrupt);
            }
            let Guard::Live(reader_pin) = reader.session.pager.lease.guard else {
                break 'try_5 Err(Error::Busy);
            };
            let ReadSlot::Positive(reader_slot, _) = reader_pin.slot else {
                break 'try_5 Err(Error::Busy);
            };
            let mark_at = 100 + reader_slot as u64 * 4;
            let before = match wc_read("/db-shm") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            let _ = match writer.exec("UPDATE t SET v=9 WHERE k=1") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            let after = match wc_read("/db-shm") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(before.len() >= 32768 && after.len() >= 32768);
            assert!(&(&after)[96..100] == &(&before)[96..100]);
            assert!(
                &(&after)[mark_at as usize..(mark_at + 4) as usize]
                    == &(&before)[mark_at as usize..(mark_at + 4) as usize]
            );
            assert!(&(&after)[120..136] == &(&before)[120..136]);
            if (match st.step(reader) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }) != StepResult::Row
            {
                break 'try_5 Err(Error::Corrupt);
            }
            if (match wc_stmt_int(&st, 1) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }) != 0
            {
                break 'try_5 Err(Error::Corrupt);
            }
            if (match st.step(reader) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }) != StepResult::Done
            {
                break 'try_5 Err(Error::Corrupt);
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        let finished = match Statement::finish(st, reader) {
            StatementEnd::Closed => Ok(()),
            StatementEnd::Failed(e) => Err(e),
            StatementEnd::WrongOwner(still_live) => {
                release_statement(still_live);
                Err(Error::Usage)
            }
        };
        if let Err(e) = run {
            return Err(e.into());
        }
        if let Err(e) = finished {
            return Err(e.into());
        }
        assert_eq!(wc_int(reader, "SELECT v FROM t WHERE k=1")?, 9);
        Ok(())
    }
}

#[test]
fn wal_concurrency_shm_append_clears_region_one_and_rehashes_stale_slots_preserving_probe_chains()
-> TestResult {
    let mut b0 = vec![0; SHM_BYTES as usize];
    for k in 0..SHM_SLOTS {
        store_u16_le(&mut b0, SHM_HASH_AT + k * 2, 9);
    }
    shm_append(&mut b0, 0, 1, 2)?;
    assert_eq!(le32(&b0, SHM_PREFIX)?, 2);
    let mut seen0 = 0u64;
    for k in 0..SHM_SLOTS {
        let v = le16(&b0, SHM_HASH_AT + k * 2)?;
        if v != 0 {
            assert_eq!(v, 1);
            seen0 += 1;
        }
    }
    assert_eq!(seen0, 1);
    let mut b1 = vec![0; SHM_BYTES as usize];
    for k in 0..SHM_SLOTS {
        store_u16_le(&mut b1, SHM_HASH_AT + k * 2, 9);
    }
    shm_append(&mut b1, 1, SHM_FIRST + 1, 3)?;
    assert_eq!(le32(&b1, 0)?, 3);
    let mut seen1 = 0u64;
    for k in 0..SHM_SLOTS {
        let v = le16(&b1, SHM_HASH_AT + k * 2)?;
        if v != 0 {
            assert_eq!(v, 1);
            seen1 += 1;
        }
    }
    assert_eq!(seen1, 1);
    let mut chain = vec![0; SHM_BYTES as usize];
    shm_append(&mut chain, 0, 1, 1)?;
    shm_append(&mut chain, 0, 2, 8193)?;
    let key = shm_hash(1);
    let next = (key + 1) & (SHM_SLOTS - 1);
    assert_eq!(shm_hash(8193), key);
    assert_eq!(le16(&chain, SHM_HASH_AT + key * 2)?, 1);
    assert_eq!(le16(&chain, SHM_HASH_AT + next * 2)?, 2);
    let mut planted = false;
    for k in 0..SHM_SLOTS {
        if le16(&chain, SHM_HASH_AT + k * 2)? == 0 {
            store_u16_le(&mut chain, SHM_HASH_AT + k * 2, 7);
            planted = true;
            break;
        }
    }
    assert!(planted);
    shm_append(&mut chain, 0, 3, 10)?;
    assert_eq!(le16(&chain, SHM_HASH_AT + key * 2)?, 1);
    assert_eq!(le16(&chain, SHM_HASH_AT + next * 2)?, 2);
    let mut seen = 0u64;
    for k in 0..SHM_SLOTS {
        let v = le16(&chain, SHM_HASH_AT + k * 2)?;
        assert!(v <= 3);
        if v != 0 {
            seen += 1;
        }
    }
    assert_eq!(seen, 3);
    let mut h = shm_hash(8193);
    let mut found = 0u64;
    for _ in 0..SHM_SLOTS {
        let v = le16(&chain, SHM_HASH_AT + h * 2)? as u64;
        if v == 0 {
            break;
        }
        if le32(&chain, SHM_PREFIX + (v - 1) * 4)? == 8193 {
            found = v;
            break;
        }
        h = (h + 1) & (SHM_SLOTS - 1);
    }
    assert_eq!(found, 2);
    Ok(())
}

#[test]
fn wal_concurrency_idle_sibling_finish_and_reset_keep_an_active_row_read_slot() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut a = db.prepare("SELECT k, v FROM t ORDER BY k")?;
        let b = match db.prepare("SELECT v FROM t ORDER BY k") {
            Ok(st) => st,
            Err(e) => {
                let _ = wc_finish_stmt(a, db);
                return Err(e.into());
            }
        };
        let mut c = match db.prepare("SELECT v FROM t ORDER BY k") {
            Ok(st) => st,
            Err(e) => {
                let _ = wc_finish_stmt(a, db);
                let _ = wc_finish_stmt(b, db);
                return Err(e.into());
            }
        };
        let mut d = match db.prepare("SELECT 1") {
            Ok(st) => st,
            Err(e) => {
                let _ = wc_finish_stmt(a, db);
                let _ = wc_finish_stmt(b, db);
                let _ = wc_finish_stmt(c, db);
                return Err(e.into());
            }
        };
        let seeded = match 'try_6: {
            if (match d.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            }) != StepResult::Row
            {
                break 'try_6 Err(Error::Corrupt);
            }
            if (match d.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            }) != StepResult::Done
            {
                break 'try_6 Err(Error::Corrupt);
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        if let Err(e) = seeded {
            let _ = wc_finish_stmt(a, db);
            let _ = wc_finish_stmt(b, db);
            let _ = wc_finish_stmt(c, db);
            let _ = wc_finish_stmt(d, db);
            return Err(e.into());
        }
        let active = match 'try_7: {
            if (match a.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            }) != StepResult::Row
            {
                break 'try_7 Err(Error::Corrupt);
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        if let Err(e) = active {
            let _ = wc_finish_stmt(a, db);
            let _ = wc_finish_stmt(b, db);
            let _ = wc_finish_stmt(c, db);
            let _ = wc_finish_stmt(d, db);
            return Err(e.into());
        }
        assert_eq!(db.active_serial, a.serial);
        assert!(db.session.pager.read_lock_held);
        assert!(wc_finish_stmt(b, db));
        assert!(db.active_serial == a.serial && db.session.pager.read_lock_held);
        let reset_c = match 'try_8: {
            match c.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        if let Err(e) = reset_c {
            let _ = wc_finish_stmt(a, db);
            let _ = wc_finish_stmt(c, db);
            let _ = wc_finish_stmt(d, db);
            return Err(e.into());
        }
        assert!(db.active_serial == a.serial && db.session.pager.read_lock_held);
        assert!(wc_finish_stmt(c, db));
        let reset_d = match 'try_9: {
            match d.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        if let Err(e) = reset_d {
            let _ = wc_finish_stmt(a, db);
            let _ = wc_finish_stmt(d, db);
            return Err(e.into());
        }
        assert!(db.active_serial == a.serial && db.session.pager.read_lock_held);
        assert!(wc_finish_stmt(d, db));
        assert!(db.active_serial == a.serial && db.session.pager.read_lock_held);
        assert!(wc_finish_stmt(a, db));
        assert_eq!(db.active_serial, 0);
        Ok(())
    }
}

#[test]
fn wal_concurrency_failed_sibling_step_keeps_an_active_row_read_slot() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut b = db.prepare("INSERT INTO t VALUES(1, 99)")?;
        let failed_first = match 'try_10: {
            let _ = match b.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e),
        };
        let first_ok = match failed_first {
            Some(e) => matches!(e, Error::Constraint),
            None => false,
        };
        if !first_ok {
            let _ = wc_finish_stmt(b, db);
            return Err(Error::Corrupt.into());
        }
        let mut a = match db.prepare("SELECT k, v FROM t ORDER BY k") {
            Ok(st) => st,
            Err(e) => {
                let _ = wc_finish_stmt(b, db);
                return Err(e.into());
            }
        };
        let active = match 'try_11: {
            if (match a.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            }) != StepResult::Row
            {
                break 'try_11 Err(Error::Corrupt);
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        if let Err(e) = active {
            let _ = wc_finish_stmt(a, db);
            let _ = wc_finish_stmt(b, db);
            return Err(e.into());
        }
        assert!(db.active_serial == a.serial && db.session.pager.read_lock_held);
        let failed_again = match 'try_12: {
            let _ = match b.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e),
        };
        let again_ok = match failed_again {
            Some(e) => matches!(e, Error::Constraint),
            None => false,
        };
        if !again_ok {
            let _ = wc_finish_stmt(a, db);
            let _ = wc_finish_stmt(b, db);
            return Err(Error::Corrupt.into());
        }
        assert!(db.active_serial == a.serial && db.session.pager.read_lock_held);
        let continued = match 'try_13: {
            if (match a.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) != StepResult::Row
            {
                break 'try_13 Err(Error::Corrupt);
            }
            if (match a.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) != StepResult::Done
            {
                break 'try_13 Err(Error::Corrupt);
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        let closed_a = wc_finish_stmt(a, db);
        let _ = wc_finish_stmt(b, db);
        if let Err(e) = continued {
            return Err(e.into());
        }
        assert!(closed_a);
        assert_eq!(wc_int(db, "SELECT count(*) FROM t")?, 2);
        Ok(())
    }
}

#[test]
fn wal_concurrency_dms_opener_rechecks_exclusive_crash_while_holding_shared_lock() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let zero = vec![0; 32768];
        fs::write("/db-shm", &zero)?;
        let holder = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _holder_guard = Scoped::new(holder, close_quiet);
        fs::lock(
            holder,
            FlockMode::RangeExclusive {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )?;
        let writer_busy = match 'try_14: {
            let db = match Database::open_writer("/db", "/") {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            Database::close(db);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        };
        assert!(writer_busy);
        let reader_busy = match 'try_15: {
            let db = match Database::open("/db") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Database::close(db);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        };
        assert!(reader_busy);
        // Simulate the exclusive recovering opener crashing before truncation.
        fs::lock(
            holder,
            FlockMode::RangeUnlock {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )?;
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        assert!(writer.session.pager.files.recovered);
        assert!(matches!(writer.session.pager.lease.guard, Guard::Live(_)));
        assert_eq!(wc_int(writer, "SELECT count(*) FROM t")?, 2);
        assert_eq!(wc_int(writer, "SELECT sum(v) FROM t")?, 0);
        let shm = wc_read("/db-shm")?;
        assert!(shm.len() == 32768 && inspect_index(&shm)?.end > 0);
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        assert!(matches!(reader.session.pager.lease.guard, Guard::Live(_)));
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 2);
        Ok(())
    }
}

#[test]
fn wal_concurrency_read_only_shm_fails_closed_instead_of_joining_unserialized() -> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-dms-ro")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let shm_path = Str::from(format!("{path}-shm"));
        wc_seed(&path, dir)?;
        // Leave a valid-looking index on disk with no live DMS owner.
        let setup = Database::open(&path)?;
        let saved_shm = match wc_read(&shm_path) {
            Ok(v) => v,
            Err(e) => {
                Database::close(setup);
                return Err(e.into());
            }
        };
        Database::close(setup);
        assert!(saved_shm.len() == 32768 && inspect_index(&saved_shm)?.end > 0);
        fs::write(&shm_path, &saved_shm)?;
        let holder = fs::open(&shm_path, OpenHow::ReadWrite)?;
        let _holder_guard = Scoped::new(holder, close_quiet);
        set_file_mode(holder, 292)?;
        let probe_rw = match 'try_16: {
            let p = match fs::open(&shm_path, OpenHow::ReadWrite) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            close_quiet(p);
            Ok(true)
        } {
            Ok(v) => v,
            Err(e) => {
                let _ = e;
                false
            }
        };
        if probe_rw {
            // Running as root or on a filesystem that ignores mode bits.
            set_file_mode(holder, 420)?;
            return Ok(());
        }
        fs::lock(
            holder,
            FlockMode::RangeExclusive {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )?;
        let busy_held = match 'try_17: {
            let db = match Database::open(&path) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            Database::close(db);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        };
        assert!(busy_held);
        // Exclusive drops as a crash; stale unowned shm still fails closed.
        fs::lock(
            holder,
            FlockMode::RangeUnlock {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )?;
        let busy_unowned = match 'try_18: {
            let db = match Database::open(&path) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            Database::close(db);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        };
        assert!(busy_unowned);
        // Even with a live shared DMS owner, O_RDONLY shm must never join unserialized.
        set_file_mode(holder, 420)?;
        let live = Database::open(&path)?;
        let mut live_scope = Scoped::new(live, Database::close);
        let live = &mut *live_scope;
        assert_eq!(wc_int(live, "SELECT count(*) FROM t")?, 2);
        set_file_mode(holder, 292)?;
        let busy_live = match 'try_19: {
            let db = match Database::open(&path) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            Database::close(db);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        };
        assert!(busy_live);
        set_file_mode(holder, 420)?;
        Ok(())
    }
}

#[test]
fn wal_concurrency_recover_lock_serializes_provisional_dms_openers() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let zero = vec![0; 32768];
        fs::write("/db-shm", &zero)?;
        let holder = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _holder_guard = Scoped::new(holder, close_quiet);
        fs::lock(
            holder,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_RECOVER_LOCK,
                len: 1,
            },
        )?;
        let writer_busy = match 'try_20: {
            let db = match Database::open_writer("/db", "/") {
                Ok(v) => v,
                Err(e) => break 'try_20 Err(e),
            };
            Database::close(db);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        };
        assert!(writer_busy);
        let reader_busy = match 'try_21: {
            let db = match Database::open("/db") {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            Database::close(db);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        };
        assert!(reader_busy);
        // Failed provisional openers leaked no shared DMS lock.
        fs::lock(
            holder,
            FlockMode::RangeExclusive {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )?;
        fs::lock(
            holder,
            FlockMode::RangeUnlock {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )?;
        // Once the recover lock releases, the first opener recovers and stays live.
        fs::lock(
            holder,
            FlockMode::RangeUnlock {
                start: GUARD_WAL_RECOVER_LOCK,
                len: 1,
            },
        )?;
        let live = Database::open("/db")?;
        let mut live_scope = Scoped::new(live, Database::close);
        let live = &mut *live_scope;
        assert!(live.session.pager.files.recovered);
        assert!(matches!(live.session.pager.lease.guard, Guard::Live(_)));
        assert_eq!(wc_int(live, "SELECT count(*) FROM t")?, 2);
        // The second opener now proves a live shared DMS owner and joins it.
        let joiner = Database::open("/db")?;
        let mut joiner_scope = Scoped::new(joiner, Database::close);
        let joiner = &mut *joiner_scope;
        assert!(!joiner.session.pager.files.recovered);
        assert!(matches!(joiner.session.pager.lease.guard, Guard::Live(_)));
        assert_eq!(wc_int(joiner, "SELECT count(*) FROM t")?, 2);
        Ok(())
    }
}

#[test]
fn wal_concurrency_reset_index_truncate_bumps_change_and_resets_read_marks() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA wal_autocheckpoint=0; UPDATE t SET v=1 WHERE k=1")?;
        let before_shm = wc_read("/db-shm")?;
        let before = inspect_index(&before_shm)?;
        let after = reset_index_truncate(&mut db.session.pager)?;
        let shm = wc_read("/db-shm")?;
        assert_eq!(after.change, before.change.wrapping_add(1));
        assert!(after.end == 0 && after.pages == 0 && after.size == 0);
        assert_eq!(after.salt1, before.salt1.wrapping_add(1));
        assert_eq!(after.salt2, before.salt2.wrapping_add(1));
        assert_eq!(le32(&shm, 8)?, after.change);
        assert_eq!(le32(&shm, 96)?, 0);
        assert_eq!(le32(&shm, 100)?, 0);
        for i in 1..GUARD_SHM_READERS {
            assert_eq!(le32(&shm, 100 + i * 4)?, GUARD_MARK_UNUSED);
        }
        assert_eq!(inspect_index(&shm)?.change, after.change);
        Ok(())
    }
}

#[test]
fn wal_concurrency_multi_connection_checkpoints_honor_read_marks_and_idle_peers() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec("PRAGMA wal_autocheckpoint=0; UPDATE t SET v=1 WHERE k=1")?;
        let (busy, log, installed) = wc_checkpoint(a, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(busy == 0 && log > 0 && installed == log);
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 1);
        let _ = a.exec("UPDATE t SET v=2 WHERE k=1")?;
        let (busy2, log2, installed2) = wc_checkpoint(a, "PRAGMA wal_checkpoint(FULL)")?;
        assert!(busy2 == 0 && log2 > 0 && installed2 == log2);
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 2);
        let _ = a.exec("UPDATE t SET v=3 WHERE k=1")?;
        let (busy3, log3, installed3) = wc_checkpoint(a, "PRAGMA wal_checkpoint(RESTART)")?;
        assert!(busy3 == 0 && log3 > 0 && installed3 == log3);
        assert!(!wc_read("/db-wal")?.is_empty());
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 3);
        // b pins a read snapshot; a PASSIVE must be non-blocking and partial.
        let _ = b.exec("BEGIN DEFERRED")?;
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 3);
        let _ = a.exec("UPDATE t SET v=4 WHERE k=1")?;
        let (busy4, log4, installed4) = wc_checkpoint(a, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(busy4 == 0 && installed4 < log4);
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 3);
        let _ = b.exec("ROLLBACK")?;
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 4);
        let (busy5, log5, installed5) = wc_checkpoint(a, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(busy5 == 0 && installed5 == log5);
        let (busy6, log6, installed6) = wc_checkpoint(a, "PRAGMA wal_checkpoint(TRUNCATE)")?;
        assert!(busy6 == 0 && log6 == 0 && installed6 == 0);
        assert_eq!(wc_read("/db-wal")?.len() as u64, 0);
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 4);
        Ok(())
    }
}

#[test]
fn wal_concurrency_auto_checkpoint_with_two_open_connections_never_stalls() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = b.exec("BEGIN DEFERRED")?;
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 0);
        let _ = a.exec("PRAGMA busy_timeout=3000; PRAGMA wal_autocheckpoint=1")?;
        let at = now_ns();
        let _ = a.exec("UPDATE t SET v=5 WHERE k=1")?;
        let took = now_ns() - at;
        assert!(took < 1_000_000_000);
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 0);
        let _ = b.exec("ROLLBACK")?;
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 5);
        let _ = a.exec("UPDATE t SET v=6 WHERE k=1")?;
        assert_eq!(wc_read("/db-wal")?.len() as u64, 0);
        assert_eq!(wc_int(b, "SELECT v FROM t WHERE k=1")?, 6);
        Ok(())
    }
}

pub fn wc_prepare_ddl(
    path: &str,
    scratch: &str,
    ready: &AtomicU64,
    ddl: &str,
    hold: std::time::Duration,
) -> i32 {
    wc_hold(path, scratch, ready, &["BEGIN IMMEDIATE", ddl], hold)
}

pub fn wc_prepared_ddl_check(
    path: &str,
    scratch: &str,
    ddl: &str,
    verify: &str,
    expected: i64,
) -> Result<bool, Error> {
    let db = Database::open_writer(path, scratch)?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    Database::set_busy_timeout(db, Duration { ns: 4_000_000_000 });
    let mut st = db.prepare("UPDATE t SET v=?1 WHERE k=1")?;
    let bound = st.bind(1, &OwnedVal::Int(7)).is_ok();
    let ready = AtomicU64::new(0);
    let (stepped, worker) = std::thread::scope(|s| {
        let t = s.spawn(|| {
            wc_prepare_ddl(
                path,
                scratch,
                &ready,
                ddl,
                std::time::Duration::from_millis(120),
            )
        });
        wc_wait_ready(&ready);
        let stepped = matches!(st.step(db), Ok(StepResult::Done));
        (stepped, t.join().unwrap_or(-9))
    });
    let finished = match Statement::finish(st, db) {
        StatementEnd::Closed => true,
        StatementEnd::Failed(_) => false,
        StatementEnd::WrongOwner(still_live) => {
            release_statement(still_live);
            false
        }
    };
    let got_v = wc_int(db, "SELECT v FROM t WHERE k=1").unwrap_or(-1);
    let got_verify = wc_int(db, verify).unwrap_or(-1);
    Ok(bound && stepped && finished && worker == 0 && got_v == 7 && got_verify == expected)
}

#[test]
fn wal_concurrency_prepared_dml_behind_concurrent_ddl_rebinds_to_the_refreshed_catalog()
-> TestResult {
    if target_os() as u8 == 2 || target_os() as u8 == 3 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-ddl")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        {
            wc_seed(&Str::from(format!("{dir}/a.db")), dir)?;
            assert!(wc_prepared_ddl_check(
                &Str::from(format!("{dir}/a.db")),
                dir,
                "ALTER TABLE t ADD COLUMN z INT DEFAULT 0",
                "SELECT z FROM t WHERE k=1",
                0
            )?);
            wc_seed(&Str::from(format!("{dir}/b.db")), dir)?;
            assert!(wc_prepared_ddl_check(
                &Str::from(format!("{dir}/b.db")),
                dir,
                "CREATE INDEX ix_v ON t(v)",
                "SELECT count(*) FROM sqlite_schema WHERE name='ix_v'",
                1
            )?);
            Ok(())
        }
    }
}

#[test]
fn wal_concurrency_poisoned_pager_releases_the_wal_write_lock() -> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let _ = write_test_script(
                "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE q(k); INSERT INTO q VALUES(0)",
            )?;
            let mut db = Database::open_writer("/db", "/")?;
            {
                let got = disk::faults(SimFsFaults {
                    eio_at: 1,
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
            let failed = match 'try_22: {
                let _ = match db.exec("UPDATE q SET k=1") {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => {
                    let _ = e;
                    true
                }
            };
            assert!(failed && matches!(db.session.pager.phase, Phase::Poisoned));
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
            let rolled = match 'try_23: {
                let _ = match db.exec("ROLLBACK") {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Io),
            };
            assert!(rolled);
            assert!(wc_write_lock_free("/db", "/"));
            Database::close(db);
            Ok(())
        }
    }
}

#[test]
fn wal_concurrency_vacuum_succeeds_with_an_idle_open_peer() -> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = a.exec("DELETE FROM t WHERE k=2")?;
        let _ = a.exec("VACUUM MAIN")?;
        assert_eq!(wc_int(a, "SELECT count(*) FROM t")?, 1);
        assert_eq!(wc_int(b, "SELECT count(*) FROM t")?, 1);
        let _ = b.exec("UPDATE t SET v=8 WHERE k=1")?;
        assert_eq!(wc_int(a, "SELECT v FROM t WHERE k=1")?, 8);
        Ok(())
    }
}

#[test]
fn wal_concurrency_an_already_open_peer_adopts_the_first_wal_created_later() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1,0); PRAGMA journal_mode=WAL",
        )?;
        assert!(!fs::exists("/db-wal")?);
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let peer = Database::open_writer("/db", "/")?;
        let mut peer_scope = Scoped::new(peer, Database::close);
        let peer = &mut *peer_scope;
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        assert_eq!(wc_int(reader, "SELECT v FROM t WHERE k=1")?, 0);
        let _ = writer.exec("PRAGMA wal_autocheckpoint=0; UPDATE t SET v=12 WHERE k=1")?;
        assert!(fs::exists("/db-wal")?);
        assert_eq!(wc_int(reader, "SELECT v FROM t WHERE k=1")?, 12);
        assert_eq!(wc_int(peer, "SELECT v FROM t WHERE k=1")?, 12);
        Ok(())
    }
}

#[test]
fn wal_concurrency_a_systemfs_connection_samples_its_pin_through_one_live_index_map_that_follows_other_writers()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-map")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wc_seed(&path, dir)?;
        let reader = Database::open(&path)?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let writer = Database::open_writer(&path, dir)?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        assert!(shm_map_fits(&reader.shm, &reader.session.pager));
        assert!(shm_map_fits(&writer.shm, &writer.session.pager));
        let mut st = reader.prepare("SELECT v FROM t WHERE k=?1")?;
        let run = 'try_24: {
            let mut round = 0i64;
            while round < 6 {
                round += 1;
                let _ = match writer.exec(&Str::from(format!("UPDATE t SET v={round} WHERE k=1"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                };
                match st.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                };
                assert!(
                    (match st.step(reader) {
                        Ok(v) => v,
                        Err(e) => break 'try_24 Err(e),
                    }) == StepResult::Row
                        && (match wc_stmt_int(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_24 Err(e),
                        }) == round
                );
                match st.reset(reader) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                };
                assert!(!reader.session.pager.read_lock_held);
                assert_eq!(
                    match wc_int(writer, "SELECT v FROM t WHERE k=1") {
                        Ok(v) => v,
                        Err(e) => break 'try_24 Err(e),
                    },
                    round
                );
            }
            // The mapped and descriptor samples agree on the published header.
            let mapped = match sample_published_in(&mut reader.session.pager, &reader.shm) {
                Ok(v) => v,
                Err(e) => break 'try_24 Err(e),
            };
            assert!(
                matches!(mapped, Some(_))
                    && mapped
                        == (match sample_published(&mut reader.session.pager) {
                            Ok(v) => v,
                            Err(e) => break 'try_24 Err(e),
                        })
            );
            assert!(mapped == reader.session.pager.wal_token);
            Ok(())
        };
        let _ = wc_finish_stmt(st, reader);
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn wal_concurrency_a_virtual_fs_index_snapshot_is_never_cached_as_a_live_map_across_other_writers_commits()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        assert!(reader.shm.is_empty() && writer.shm.is_empty());
        assert!(matches!(reader.shm_tried, Some(_)) && matches!(writer.shm_tried, Some(_)));
        let offered = match shm_map_open(&mut reader.session.pager) {
            Some(m) => {
                ShmMap::close(m);
                true
            }
            None => false,
        };
        assert!(!offered);
        let mut st = reader.prepare("SELECT v FROM t WHERE k=?1")?;
        let run = 'try_25: {
            let mut round = 0i64;
            while round < 4 {
                round += 1;
                let _ = match writer.exec(&Str::from(format!("UPDATE t SET v={round} WHERE k=1"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                };
                match st.bind(1, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                };
                assert!(
                    (match st.step(reader) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    }) == StepResult::Row
                        && (match wc_stmt_int(&st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_25 Err(e),
                        }) == round
                );
                match st.reset(reader) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                };
            }
            assert!(reader.shm.is_empty());
            Ok(())
        };
        let _ = wc_finish_stmt(st, reader);
        if let Err(e) = run {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn wal_concurrency_a_retired_and_recreated_index_drops_the_old_map_and_maps_the_new_file()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-remap")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wc_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(shm_map_fits(&w.shm, &w.session.pager) && w.session.pager.files.made_shm);
        let _ = w.exec("PRAGMA journal_mode=DELETE")?;
        assert!(w.shm.is_empty() && !fs::exists(&Str::from(format!("{path}-shm")))?);
        let _ = w.exec("PRAGMA journal_mode=WAL; UPDATE t SET v=42 WHERE k=2")?;
        assert!(shm_map_fits(&w.shm, &w.session.pager));
        assert_eq!(wc_int(w, "SELECT v FROM t WHERE k=2")?, 42);
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert!(shm_map_fits(&r.shm, &r.session.pager));
        let _ = w.exec("UPDATE t SET v=43 WHERE k=2")?;
        assert_eq!(wc_int(r, "SELECT v FROM t WHERE k=2")?, 43);
        Ok(())
    }
}

#[test]
fn wal_concurrency_a_shared_writer_s_reads_commit_and_new_writes_keep_to_its_pinned_files_under_a_replaced_name()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("BEGIN IMMEDIATE; UPDATE t SET v=7 WHERE k=1")?;
        fs::rename("/db", "/old")?;
        fs::write("/db", &[])?;
        // Reads, edits and publication stay on the pinned files, as in stock
        // SQLite: the held DMS and main locks bar any peer's retirement.
        assert_eq!(wc_int(db, "SELECT v FROM t WHERE k=1")?, 7);
        let _ = db.exec("UPDATE t SET v=8 WHERE k=2")?;
        let _ = db.exec("COMMIT")?;
        assert!(
            !in_transaction(&db.session.pager)
                && !matches!(db.session.pager.phase, Phase::Poisoned)
        );
        assert_eq!(fs::stat("/db")?.len, 0);
        assert_eq!(wc_int(db, "SELECT v FROM t WHERE k=1")?, 7);
        let _ = db.exec("UPDATE t SET v=9 WHERE k=1")?;
        assert!(!in_transaction(&db.session.pager) && !db.session.pager.tx_write_lock);
        assert_eq!(fs::stat("/db")?.len, 0);
        fs::remove("/db")?;
        fs::rename("/old", "/db")?;
        assert!(
            wc_int(db, "SELECT v FROM t WHERE k=1")? == 9
                && wc_int(db, "SELECT v FROM t WHERE k=2")? == 8
        );
        Ok(())
    }
}

#[test]
fn wal_concurrency_prepared_and_failing_scripted_journal_mode_switches_keep_the_index_map_in_step()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-mode-map")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wc_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(shm_map_fits(&w.shm, &w.session.pager));
        // A prepared switch syncs on its own row.
        let mut off = w.prepare("PRAGMA journal_mode=DELETE")?;
        let stepped = off.step(w);
        let _ = wc_finish_stmt(off, w);
        assert!(matches!(stepped, Ok(StepResult::Row)));
        assert!(w.shm.is_empty() && matches!(w.shm_tried, None));
        let mut on = w.prepare("PRAGMA journal_mode=WAL")?;
        let back = on.step(w);
        let _ = wc_finish_stmt(on, w);
        assert!(matches!(back, Ok(StepResult::Row)) && shm_map_fits(&w.shm, &w.session.pager));
        // A script that fails after its switch still drops the retired map.
        assert!(matches!(
            w.exec("PRAGMA journal_mode=DELETE; SELECT * FROM missing_table"),
            Err(_)
        ));
        assert!(w.shm.is_empty() && matches!(w.shm_tried, None));
        let _ = w.exec("PRAGMA journal_mode=WAL")?;
        assert!(shm_map_fits(&w.shm, &w.session.pager));
        assert_eq!(wc_int(w, "SELECT count(*) FROM t")?, 2);
        Ok(())
    }
}

#[test]
fn wal_concurrency_a_poisoned_connection_drops_its_index_map_and_refuses_to_use_one() -> TestResult
{
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-poison-map")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        wc_seed(&path, dir)?;
        let db = Database::open(&path)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(shm_map_fits(&db.shm, &db.session.pager));
        db.session.pager.phase = Phase::Poisoned;
        assert!(!shm_map_fits(&db.shm, &db.session.pager));
        signal_poison(db);
        assert!(db.shm.is_empty() && matches!(db.shm_tried, None));
        sync_shm_map(db);
        assert!(db.shm.is_empty());
        Ok(())
    }
}

/// Park an autocommit RETURNING of `key` on its row, replace the database
/// name, then complete it by step (0), reset (1) or finish (2): each commits
/// through the pinned files, as in stock SQLite, and leaves no transaction or
/// write lock behind.
pub fn wc_returning_completed(db: &mut Database, end: u8, key: i64) -> bool {
    let mut st = match db.prepare(&Str::from(format!(
        "INSERT INTO t VALUES({key}, 9) RETURNING k"
    ))) {
        Ok(st) => st,
        Err(_) => return false,
    };
    let stepped = matches!(st.step(db), Ok(StepResult::Row));
    let parked = stepped
        && (match wc_stmt_int(&st, 0) {
            Ok(n) => n == key,
            Err(_) => false,
        });
    let moved =
        matches!(fs::rename("/db", "/old"), Ok(_)) && matches!(fs::write("/db", &[]), Ok(_));
    let done = if end == 0 {
        matches!(st.step(db), Ok(StepResult::Done))
    } else if end == 1 {
        matches!(st.reset(db), Ok(_))
    } else {
        true
    };
    let closed = match Statement::finish(st, db) {
        StatementEnd::Closed => true,
        StatementEnd::Failed(_) => false,
        StatementEnd::WrongOwner(still_live) => {
            release_statement(still_live);
            false
        }
    };
    parked
        && moved
        && done
        && closed
        && !in_transaction(&db.session.pager)
        && !db.session.pager.tx_write_lock
}

#[test]
fn wal_concurrency_a_prepared_autocommit_returning_parked_on_its_row_commits_through_its_pinned_files_after_a_rename()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let ends: Vec<u8> = vec![0, 1, 2];
        let mut key = 9i64;
        for &end in (&ends).iter() {
            let mut db = Database::open_writer("/db", "/")?;
            let completed = wc_returning_completed(&mut db, end, key);
            Database::close(db);
            assert!(completed);
            fs::remove("/db")?;
            fs::rename("/old", "/db")?;
            let check = Database::open("/db")?;
            let mut check_scope = Scoped::new(check, Database::close);
            let check = &mut *check_scope;
            assert_eq!(wc_int(check, "SELECT count(*) FROM t")?, key - 6);
            key += 1;
        }
        Ok(())
    }
}

/// Run an automatic UPDATE through the direct statement path, replace the
/// database name, then accept it whole or as a retained RAISE(FAIL) prefix:
/// both publish through the pinned files and leave nothing open or poisoned.
pub fn wc_direct_published(db: &mut Database, fail_prefix: bool) -> bool {
    let mut out = Output {
        buf: Bytes::new(),
        destination: Destination::Discard,
        cells: Vec::new(),
        returning: spool_new(),
        scratch: Str::new(),
        spill: None,
        spilled: 0,
        sent: 0,
        sealed: 0,
        last_size: 0,
        repeats: Vec::new(),
    };
    let result = (|| {
        let boundary = match begin_statement(&mut db.session) {
            Ok(b) => b,
            Err(_) => return false,
        };
        let sql = if fail_prefix {
            "UPDATE t SET v=8 WHERE k=1"
        } else {
            "UPDATE t SET v=7 WHERE k=1"
        };
        let changed = matches!(
            cached_change(&mut db.session, sql, false, &mut out, None),
            Ok(_)
        );
        let moved =
            matches!(fs::rename("/db", "/old"), Ok(_)) && matches!(fs::write("/db", &[]), Ok(_));
        let published = if fail_prefix {
            db.session.rules.flow = TriggerFlow::Raise(RaiseAction::Fail(Str::new()));
            matches!(failed_change(&mut db.session, boundary), Ok(true))
        } else {
            matches!(accept_statement(&mut db.session, boundary), Ok(_))
        };
        let p = &db.session.pager;
        matches!(boundary, WriteBoundary::Automatic)
            && changed
            && moved
            && published
            && !in_transaction(p)
            && !p.tx_write_lock
            && !matches!(p.phase, Phase::Poisoned)
    })();
    out.release();
    result
}

#[test]
fn wal_concurrency_a_direct_automatic_write_or_raise_fail_prefix_publishes_through_the_pinned_files_of_a_renamed_database()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        for &fail_prefix in [false, true].iter() {
            assert!(wc_direct_published(db, fail_prefix));
            assert_eq!(fs::stat("/db")?.len, 0);
            fs::remove("/db")?;
            fs::rename("/old", "/db")?;
            assert_eq!(
                wc_int(db, "SELECT v FROM t WHERE k=1")?,
                (if fail_prefix { 8 } else { 7 })
            );
        }
        let r = Database::open("/db")?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wc_int(r, "SELECT v FROM t WHERE k=1")?, 8);
        Ok(())
    }
}

#[test]
fn wal_concurrency_a_shared_writer_s_refresh_after_a_rename_never_adopts_the_replacement_s_journal()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let a = Database::open_writer("/db", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer("/db", "/")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        assert_eq!(wc_int(a, "SELECT v FROM t WHERE k=1")?, 0);
        let _ = b.exec("UPDATE t SET v=5 WHERE k=1")?;
        fs::rename("/db", "/old")?;
        fs::write("/db", &[])?;
        fs::write("/db-journal", &[1, 2, 3])?;
        assert_eq!(wc_int(a, "SELECT v FROM t WHERE k=1")?, 5);
        assert!(
            matches!(a.session.pager.files.journal, None)
                && !matches!(a.session.pager.phase, Phase::Poisoned)
        );
        fs::remove("/db-journal")?;
        fs::remove("/db")?;
        fs::rename("/old", "/db")?;
        Ok(())
    }
}

#[test]
fn wal_concurrency_read_only_begin_and_begin_deferred_pin_snapshots_and_release_read_locks_cleanly()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        // BEGIN pins the pre-commit snapshot across concurrent writer commits.
        let _ = reader.exec("BEGIN")?;
        assert!(in_transaction(&reader.session.pager) && reader.session.pager.read_lock_held);
        assert!(
            matches!(reader.session.pager.phase, Phase::Snapshot)
                && matches!(reader.session.pager.edits.live, None)
        );
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 2);
        let _ = writer.exec("BEGIN IMMEDIATE; INSERT INTO t VALUES(3, 30); COMMIT")?;
        // Pinned snapshot still sees only 2 rows, and PASSIVE checkpoint cannot pass it.
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 2);
        let (busy1, log1, inst1) = wc_checkpoint(writer, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(busy1 == 0 && inst1 < log1);
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 2);
        let _ = reader.exec("COMMIT")?;
        assert!(!in_transaction(&reader.session.pager) && !reader.session.pager.read_lock_held);
        // Fresh read observes the writer's commit and TRUNCATE checkpoint is unblocked.
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 3);
        let (busy2, log2, inst2) = wc_checkpoint(writer, "PRAGMA wal_checkpoint(TRUNCATE)")?;
        assert!(busy2 == 0 && log2 == 0 && inst2 == 0);
        assert_eq!(wc_read("/db-wal")?.len() as u64, 0);
        // BEGIN DEFERRED pins even when the writer commits before the reader's first SELECT.
        let _ = reader.exec("BEGIN DEFERRED")?;
        assert!(in_transaction(&reader.session.pager) && reader.session.pager.read_lock_held);
        let _ = writer.exec("INSERT INTO t VALUES(4, 40)")?;
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 3);
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 3);
        let _ = reader.exec("ROLLBACK")?;
        assert!(!in_transaction(&reader.session.pager) && !reader.session.pager.read_lock_held);
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 4);
        let (busy3, log3, inst3) = wc_checkpoint(writer, "PRAGMA wal_checkpoint(TRUNCATE)")?;
        assert!(busy3 == 0 && log3 == 0 && inst3 == 0);
        Ok(())
    }
}

#[test]
fn wal_concurrency_read_only_savepoint_pins_snapshots_supports_rollback_to_and_releases_on_outermost_release()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        let _ = reader.exec("SAVEPOINT s1")?;
        assert!(in_transaction(&reader.session.pager) && reader.session.pager.read_lock_held);
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 2);
        let _ = writer.exec("INSERT INTO t VALUES(3, 30)")?;
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 2);
        // Nested savepoints, ROLLBACK TO and inner RELEASE keep the outer snapshot pinned.
        let _ = reader.exec("SAVEPOINT s2; ROLLBACK TO s1")?;
        assert!(in_transaction(&reader.session.pager) && reader.session.pager.read_lock_held);
        assert!(matches!(reader.exec("RELEASE s2"), Err(Error::Transaction)));
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 2);
        let _ = reader.exec("SAVEPOINT s3; RELEASE s3")?;
        assert!(in_transaction(&reader.session.pager) && reader.session.pager.read_lock_held);
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 2);
        // Outermost RELEASE ends the read transaction and frees the WAL read mark.
        let _ = reader.exec("RELEASE s1")?;
        assert!(!in_transaction(&reader.session.pager) && !reader.session.pager.read_lock_held);
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 3);
        let (busy, log, inst) = wc_checkpoint(writer, "PRAGMA wal_checkpoint(TRUNCATE)")?;
        assert!(busy == 0 && log == 0 && inst == 0);
        // Closing a read-only connection with an open SAVEPOINT releases its WAL read mark.
        {
            let leaked = Database::open("/db")?;
            let mut leaked_scope = Scoped::new(leaked, Database::close);
            let leaked = &mut *leaked_scope;
            let _ = leaked.exec("SAVEPOINT held")?;
            assert!(in_transaction(&leaked.session.pager) && leaked.session.pager.read_lock_held);
            let _ = writer.exec("INSERT INTO t VALUES(4, 40)")?;
            assert_eq!(wc_int(leaked, "SELECT count(*) FROM t")?, 3);
        }
        let (busy2, log2, inst2) = wc_checkpoint(writer, "PRAGMA wal_checkpoint(TRUNCATE)")?;
        assert!(busy2 == 0 && log2 == 0 && inst2 == 0);
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 4);
        Ok(())
    }
}

#[test]
fn wal_concurrency_read_only_connection_refuses_write_transactions_and_writes_inside_begin_savepoint_cleanly()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let reader = Database::open("/db")?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let writer = Database::open_writer("/db", "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        // BEGIN IMMEDIATE and BEGIN EXCLUSIVE stay refused and leak no transaction or lock.
        assert!(matches!(
            reader.exec("BEGIN IMMEDIATE"),
            Err(Error::Transaction)
        ));
        assert!(!in_transaction(&reader.session.pager) && !reader.session.pager.read_lock_held);
        assert!(matches!(
            reader.exec("BEGIN EXCLUSIVE"),
            Err(Error::Transaction)
        ));
        assert!(!in_transaction(&reader.session.pager) && !reader.session.pager.read_lock_held);
        // Writes inside an open read-only BEGIN fail cleanly and leave the snapshot intact.
        let _ = reader.exec("BEGIN")?;
        assert!(matches!(reader.exec("BEGIN"), Err(Error::Transaction)));
        for &bad in [
            "INSERT INTO t VALUES(9, 90)",
            "UPDATE t SET v=9 WHERE k=1",
            "DELETE FROM t WHERE k=1",
            "CREATE TABLE nope(x INT)",
            "DROP TABLE t",
            "PRAGMA user_version=7",
            "VACUUM MAIN",
            "REINDEX",
        ]
        .iter()
        {
            assert!(matches!(reader.exec(bad), Err(Error::Transaction)));
            assert!(in_transaction(&reader.session.pager) && reader.session.pager.read_lock_held);
            assert!(matches!(reader.session.pager.phase, Phase::Snapshot));
        }
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, 2);
        let _ = reader.exec("ROLLBACK")?;
        assert!(!in_transaction(&reader.session.pager) && !reader.session.pager.read_lock_held);
        assert_eq!(wc_int(writer, "SELECT count(*) FROM t")?, 2);
    }
    // Same for BEGIN and SAVEPOINT in rollback-journal mode.
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE r(k INTEGER PRIMARY KEY, v INT); INSERT INTO r VALUES(1, 10)",
        )?;
        let ro = Database::open("/db")?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert!(matches!(
            ro.exec("BEGIN IMMEDIATE"),
            Err(Error::Transaction)
        ));
        assert!(matches!(
            ro.exec("BEGIN EXCLUSIVE"),
            Err(Error::Transaction)
        ));
        let _ = ro.exec("BEGIN; SAVEPOINT a")?;
        assert!(in_transaction(&ro.session.pager));
        assert!(matches!(
            ro.exec("INSERT INTO r VALUES(2, 20)"),
            Err(Error::Transaction)
        ));
        assert!(matches!(
            ro.exec("CREATE TABLE bad(x)"),
            Err(Error::Transaction)
        ));
        assert_eq!(wc_int(ro, "SELECT v FROM r WHERE k=1")?, 10);
        let _ = ro.exec("ROLLBACK TO a; RELEASE a; COMMIT")?;
        assert!(!in_transaction(&ro.session.pager));
        Ok(())
    }
}

pub fn wc_corrupt_shm(len: u64) -> Vec<u8> {
    let out = vec![0xa5; len as usize];
    out
}

pub fn wc_integrity_ok(db: &mut Database) -> Result<bool, Error> {
    let mut st = db.prepare("PRAGMA integrity_check")?;
    let read = 'try_26: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_26 Err(e),
        }) != StepResult::Row
        {
            break 'try_26 Err(Error::Corrupt);
        }
        let ok = if let OwnedVal::Text(b) = (match st.column(0) {
            Ok(v) => v,
            Err(e) => break 'try_26 Err(e),
        })
        .clone()
        {
            &b == b"ok"
        } else {
            false
        };
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_26 Err(e),
        }) != StepResult::Done
        {
            break 'try_26 Err(Error::Corrupt);
        }
        Ok(ok)
    };
    let closed = wc_finish_stmt(st, db);
    match read {
        Ok(v) => Ok(v && closed),
        Err(e) => Err(e),
    }
}

#[test]
fn wal_concurrency_unowned_non_region_length_truncated_shm_repairs_on_both_reader_and_writer_opens()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        // Commit additional WAL rows (no checkpoint) so recovery must index real WAL frames.
        {
            let mut seed_w = Database::open_writer("/db", "/")?;
            let result: Result<_, AnyError> = (|| {
                let _ = seed_w
                    .exec("PRAGMA wal_autocheckpoint=0; INSERT INTO t VALUES(3, 30),(4, 40)")?;
                Ok(())
            })();
            close_database_with(seed_w, WalClose::Keep);
            result?;
        }
        assert!(wc_read("/db-wal")?.len() as u64 > WAL_HEADER_LEN);
        let mut expected_sum = 70i64;
        let mut next_key = 5i64;
        for &trunc_len in [1u64, 100u64, GUARD_SHM_REGION + 100].iter() {
            // 1. Fresh reader open repairs the truncated -shm and sees every committed WAL row.
            fs::write("/db-shm", &wc_corrupt_shm(trunc_len))?;
            {
                let reader = Database::open("/db")?;
                let mut reader_scope = Scoped::new(reader, Database::close);
                let reader = &mut *reader_scope;
                assert!(reader.session.pager.files.recovered);
                assert!(matches!(reader.session.pager.lease.guard, Guard::Live(_)));
                assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, next_key - 1);
                assert_eq!(wc_int(reader, "SELECT sum(v) FROM t")?, expected_sum);
                let repaired_r = wc_read("/db-shm")?;
                assert!(
                    repaired_r.len() as u64 == GUARD_SHM_REGION
                        && inspect_index(&repaired_r)?.end > 0
                );
            }
            // 2. Fresh writer open repairs the truncated -shm, reads every row, commits new rows and stays intact.
            fs::write("/db-shm", &wc_corrupt_shm(trunc_len))?;
            {
                let mut writer = Database::open_writer("/db", "/")?;
                let result: Result<_, AnyError> = (|| {
                    assert!(writer.session.pager.files.recovered);
                    assert!(matches!(writer.session.pager.lease.guard, Guard::Live(_)));
                    assert_eq!(wc_int(&mut writer, "SELECT count(*) FROM t")?, next_key - 1);
                    assert_eq!(wc_int(&mut writer, "SELECT sum(v) FROM t")?, expected_sum);
                    let repaired_w = wc_read("/db-shm")?;
                    assert!(
                        repaired_w.len() as u64 == GUARD_SHM_REGION
                            && inspect_index(&repaired_w)?.end > 0
                    );
                    let val = next_key * 10;
                    let _ = writer.exec(&Str::from(format!(
                        "PRAGMA wal_autocheckpoint=0; INSERT INTO t VALUES({next_key}, {val})"
                    )))?;
                    expected_sum += val;
                    next_key += 1;
                    assert_eq!(wc_int(&mut writer, "SELECT count(*) FROM t")?, next_key - 1);
                    assert_eq!(wc_int(&mut writer, "SELECT sum(v) FROM t")?, expected_sum);
                    assert!(wc_integrity_ok(&mut writer)?);
                    Ok(())
                })();
                close_database_with(writer, WalClose::Keep);
                result?;
            }
            // 3. Reopen verifies durable parity after the post-repair commit.
            {
                let check = Database::open("/db")?;
                let mut check_scope = Scoped::new(check, Database::close);
                let check = &mut *check_scope;
                assert_eq!(wc_int(check, "SELECT count(*) FROM t")?, next_key - 1);
                assert_eq!(wc_int(check, "SELECT sum(v) FROM t")?, expected_sum);
                assert!(wc_integrity_ok(check)?);
            }
        }
        Ok(())
    }
}

#[test]
fn wal_concurrency_contended_truncated_shm_refuses_busy_without_clobbering_and_read_only_truncated_shm_fails_closed()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-wal-shm-trunc")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let shm_path = Str::from(format!("{path}-shm"));
        wc_seed(&path, dir)?;
        {
            let w0 = Database::open_writer(&path, dir)?;
            let mut w0_scope = Scoped::new(w0, Database::close);
            let w0 = &mut *w0_scope;
            let _ = w0.exec("PRAGMA wal_autocheckpoint=0; INSERT INTO t VALUES(3, 30)")?;
        }
        // Contended exclusive DMS and shared DMS on a 100-byte -shm must refuse Busy without modifying bytes.
        let payload = wc_corrupt_shm(100);
        fs::write(&shm_path, &payload)?;
        let holder = fs::open(&shm_path, OpenHow::ReadWrite)?;
        let _holder_guard = Scoped::new(holder, close_quiet);
        for &mode in [
            FlockMode::RangeExclusive {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
            FlockMode::RangeShared {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        ]
        .iter()
        {
            fs::lock(holder, mode)?;
            let writer_busy = match 'try_27: {
                let db = match Database::open_writer(&path, dir) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                };
                Database::close(db);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            };
            let reader_busy = match 'try_28: {
                let db = match Database::open(&path) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                Database::close(db);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            };
            fs::lock(
                holder,
                FlockMode::RangeUnlock {
                    start: GUARD_SQLITE_SHM_DMS,
                    len: 1,
                },
            )?;
            assert!(writer_busy && reader_busy);
            let untouched = wc_read(&shm_path)?;
            assert!(&untouched == &payload);
        }
        // Read-only truncated -shm fails closed without panicking or mutating bytes.
        set_file_mode(holder, 292)?;
        let probe_rw = match 'try_29: {
            let p = match fs::open(&shm_path, OpenHow::ReadWrite) {
                Ok(v) => v,
                Err(e) => break 'try_29 Err(e),
            };
            close_quiet(p);
            Ok(true)
        } {
            Ok(v) => v,
            Err(e) => {
                let _ = e;
                false
            }
        };
        if !probe_rw {
            let ro_reader_busy = match 'try_30: {
                let db = match Database::open(&path) {
                    Ok(v) => v,
                    Err(e) => break 'try_30 Err(e),
                };
                Database::close(db);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            };
            let ro_writer_err = match 'try_31: {
                let db = match Database::open_writer(&path, dir) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                Database::close(db);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Io) || matches!(e, Error::Busy),
            };
            assert!(ro_reader_busy && ro_writer_err);
            let still_untouched = wc_read(&shm_path)?;
            assert!(&still_untouched == &payload);
        }
        set_file_mode(holder, 420)?;
        // Once uncontended and writable on host SystemFs (with real ftruncate + mmap), both repair cleanly.
        let repaired_w = Database::open_writer(&path, dir)?;
        let mut repaired_w_scope = Scoped::new(repaired_w, Database::close);
        let repaired_w = &mut *repaired_w_scope;
        assert!(
            repaired_w.session.pager.files.recovered
                && matches!(repaired_w.session.pager.lease.guard, Guard::Live(_))
        );
        assert!(shm_map_fits(&repaired_w.shm, &repaired_w.session.pager));
        assert_eq!(wc_int(repaired_w, "SELECT count(*) FROM t")?, 3);
        assert_eq!(wc_int(repaired_w, "SELECT sum(v) FROM t")?, 30);
        let _ = repaired_w.exec("INSERT INTO t VALUES(4, 40)")?;
        assert_eq!(wc_int(repaired_w, "SELECT sum(v) FROM t")?, 70);
        assert!(wc_integrity_ok(repaired_w)?);
        let peer_r = Database::open(&path)?;
        let mut peer_r_scope = Scoped::new(peer_r, Database::close);
        let peer_r = &mut *peer_r_scope;
        assert!(
            !peer_r.session.pager.files.recovered
                && matches!(peer_r.session.pager.lease.guard, Guard::Live(_))
        );
        assert_eq!(wc_int(peer_r, "SELECT sum(v) FROM t")?, 70);
        Ok(())
    }
}

pub fn wc_shm_locks_free(shm_fd: Fd) -> bool {
    let mut ok = true;
    if matches!(
        fs::lock(
            shm_fd,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_WRITE_LOCK,
                len: 1
            }
        ),
        Ok(_)
    ) {
        let _ = fs::lock(
            shm_fd,
            FlockMode::RangeUnlock {
                start: GUARD_WAL_WRITE_LOCK,
                len: 1,
            },
        );
    } else {
        ok = false;
    }
    if matches!(
        fs::lock(
            shm_fd,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_CKPT_LOCK,
                len: 1
            }
        ),
        Ok(_)
    ) {
        let _ = fs::lock(
            shm_fd,
            FlockMode::RangeUnlock {
                start: GUARD_WAL_CKPT_LOCK,
                len: 1,
            },
        );
    } else {
        ok = false;
    }
    if matches!(
        fs::lock(
            shm_fd,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_READ_LOCK,
                len: 1
            }
        ),
        Ok(_)
    ) {
        let _ = fs::lock(
            shm_fd,
            FlockMode::RangeUnlock {
                start: GUARD_WAL_READ_LOCK,
                len: 1,
            },
        );
    } else {
        ok = false;
    }
    if matches!(
        fs::lock(
            shm_fd,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_READ_LOCK + 1,
                len: GUARD_SHM_READERS - 1
            }
        ),
        Ok(_)
    ) {
        let _ = fs::lock(
            shm_fd,
            FlockMode::RangeUnlock {
                start: GUARD_WAL_READ_LOCK + 1,
                len: GUARD_SHM_READERS - 1,
            },
        );
    } else {
        ok = false;
    }
    ok
}

pub fn wc_bytes_eq(path: &str, want: &[u8]) -> Result<bool, Error> {
    let got = wc_read(path)?;
    Ok(&got == want)
}

#[test]
fn wal_concurrency_try_truncate_after_passive_verifies_writer_names_and_releases_locks()
-> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA wal_autocheckpoint=0; UPDATE t SET v=1 WHERE k=1")?;
        let (busy, log, installed) = wc_checkpoint(db, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(busy == 0 && log > 0 && installed == log);
        let probe_shm = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _probe_shm_guard = Scoped::new(probe_shm, close_quiet);
        let wal_before = wc_read("/db-wal")?;
        let wal_len = wal_before.len() as u64;
        let shm_before = wc_read("/db-shm")?;
        let idx_before = inspect_index(&shm_before)?;
        assert!(wal_len > 0 && le32(&shm_before, GUARD_SHM_BACKFILL)? == log as u32);
        let repl = vec![0x5a; 64];
        let saved_guard = db.session.pager.lease.guard;
        db.session.pager.lease.guard = Guard::Watch;
        assert!(!descriptor_pinned_wal(&db.session.pager));
        // Replaced -wal fails Busy without truncating either file, resetting shm, or leaking locks.
        fs::rename("/db-wal", "/old-wal")?;
        fs::write("/db-wal", &repl)?;
        assert!(matches!(
            try_truncate_after_passive(&mut db.session.pager),
            Err(Error::Busy)
        ));
        assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
        assert_eq!(wc_read("/old-wal")?.len() as u64, wal_len);
        assert!(wc_bytes_eq("/db-wal", &repl)?);
        assert!(wc_bytes_eq("/db-shm", &shm_before)?);
        assert!(wc_shm_locks_free(probe_shm));
        fs::remove("/db-wal")?;
        // Missing -wal also fails Busy cleanly.
        assert!(matches!(
            try_truncate_after_passive(&mut db.session.pager),
            Err(Error::Busy)
        ));
        assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
        assert_eq!(wc_read("/old-wal")?.len() as u64, wal_len);
        assert!(wc_bytes_eq("/db-shm", &shm_before)?);
        assert!(wc_shm_locks_free(probe_shm));
        fs::rename("/old-wal", "/db-wal")?;
        // Replaced main db fails Busy cleanly.
        fs::rename("/db", "/old-db")?;
        fs::write("/db", &repl)?;
        assert!(matches!(
            try_truncate_after_passive(&mut db.session.pager),
            Err(Error::Busy)
        ));
        assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
        assert_eq!(wc_read("/db-wal")?.len() as u64, wal_len);
        assert!(wc_bytes_eq("/db", &repl)?);
        assert!(wc_bytes_eq("/db-shm", &shm_before)?);
        assert!(wc_shm_locks_free(probe_shm));
        fs::remove("/db")?;
        fs::rename("/old-db", "/db")?;
        // Replaced -shm fails Busy cleanly without touching either shm file.
        fs::rename("/db-shm", "/old-shm")?;
        fs::write("/db-shm", &repl)?;
        assert!(matches!(
            try_truncate_after_passive(&mut db.session.pager),
            Err(Error::Busy)
        ));
        assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
        assert_eq!(wc_read("/db-wal")?.len() as u64, wal_len);
        assert!(wc_bytes_eq("/db-shm", &repl)?);
        assert!(wc_bytes_eq("/old-shm", &shm_before)?);
        assert!(wc_shm_locks_free(probe_shm));
        fs::remove("/db-shm")?;
        fs::rename("/old-shm", "/db-shm")?;
        // While the guard is .Watch, matching names are not enough: truncation
        // declines without truncating or leaking locks.
        assert!(!try_truncate_after_passive(&mut db.session.pager)?);
        assert!(wc_shm_locks_free(probe_shm));
        assert_eq!(wc_read("/db-wal")?.len() as u64, wal_len);
        // Restoring the live index pin lets truncation succeed and bumps the index change counter.
        db.session.pager.lease.guard = saved_guard;
        assert_eq!(wal_pages(&db.session.pager), log as u64);
        assert!(try_truncate_after_passive(&mut db.session.pager)?);
        assert_eq!(wc_read("/db-wal")?.len() as u64, 0);
        let shm_after = wc_read("/db-shm")?;
        assert_eq!(
            inspect_index(&shm_after)?.change,
            idx_before.change.wrapping_add(1)
        );
        assert!(wc_shm_locks_free(probe_shm));
        // Descriptor-pinned live writer follows SQLite parity: truncates only its
        // pinned WAL descriptor and leaves replacement path files untouched.
        wc_seed("/db_pin", "/")?;
        let pin_db = Database::open_writer("/db_pin", "/")?;
        let mut pin_db_scope = Scoped::new(pin_db, Database::close);
        let pin_db = &mut *pin_db_scope;
        let _ = pin_db.exec("PRAGMA wal_autocheckpoint=0; UPDATE t SET v=2 WHERE k=1")?;
        let (pbusy, plog, pinst) = wc_checkpoint(pin_db, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(pbusy == 0 && plog > 0 && pinst == plog);
        assert!(descriptor_pinned_wal(&pin_db.session.pager));
        let pin_probe = fs::open("/db_pin-shm", OpenHow::ReadWrite)?;
        let _pin_probe_guard = Scoped::new(pin_probe, close_quiet);
        fs::rename("/db_pin-wal", "/db_pin_old-wal")?;
        fs::write("/db_pin-wal", &repl)?;
        fs::rename("/db_pin", "/db_pin_old")?;
        fs::write("/db_pin", &repl)?;
        assert!(try_truncate_after_passive(&mut pin_db.session.pager)?);
        assert!(!matches!(pin_db.session.pager.phase, Phase::Poisoned));
        assert!(wc_bytes_eq("/db_pin-wal", &repl)?);
        assert!(wc_bytes_eq("/db_pin", &repl)?);
        assert_eq!(wc_read("/db_pin_old-wal")?.len() as u64, 0);
        assert!(wc_shm_locks_free(pin_probe));
        fs::remove("/db_pin-wal")?;
        fs::rename("/db_pin_old-wal", "/db_pin-wal")?;
        fs::remove("/db_pin")?;
        fs::rename("/db_pin_old", "/db_pin")?;
        Ok(())
    }
}

#[test]
fn wal_concurrency_shm_helpers_reject_region_0_past_shm_first_underflow_frames_and_huge_regions()
-> TestResult {
    let sentinel: u32 = 0x55aa_1234;
    let mut buf = vec![0; SHM_BYTES as usize];
    store_u32_le(&mut buf, SHM_HASH_AT, sentinel);
    let bad_pairs: [(u64, u64); 8] = [
        (0, 0),
        (0, SHM_FIRST + 1),
        (0, SHM_PAGES),
        (1, 0),
        (1, 1),
        (1, SHM_FIRST),
        (1, SHM_FIRST + SHM_PAGES + 1),
        (u64::MAX, u64::MAX),
    ];
    for &pair in bad_pairs.iter() {
        assert!(matches!(
            shm_region_prepare(&mut buf, pair.0, pair.1),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            shm_append_prepared(&mut buf, pair.0, pair.1, 7),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            shm_append(&mut buf, pair.0, pair.1, 7),
            Err(Error::Corrupt)
        ));
    }
    assert_eq!(le32(&buf, SHM_HASH_AT)?, sentinel);
    // Exact boundary slots succeed.
    let mut ok0 = vec![0; SHM_BYTES as usize];
    shm_append(&mut ok0, 0, SHM_FIRST, 9)?;
    assert_eq!(le32(&ok0, SHM_PREFIX + (SHM_FIRST - 1) * 4)?, 9);
    let mut ok1 = vec![0; SHM_BYTES as usize];
    shm_region_prepare(&mut ok1, 1, SHM_FIRST + 1)?;
    shm_append_prepared(&mut ok1, 1, SHM_FIRST + 1, 11)?;
    shm_append_prepared(&mut ok1, 1, SHM_FIRST + SHM_PAGES, 12)?;
    assert!(le32(&ok1, 0)? == 11 && le32(&ok1, (SHM_PAGES - 1) * 4)? == 12);
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let base = env_var("TMPDIR").unwrap_or_else(|| Str::lit("/tmp"));
        let (pid, nonce) = fs::temp_seed("bsq-shm-bounds");
        let path = Str::from(format!("{base}/bsq-shm-bounds-{pid}-{nonce}"));
        fs::write(&path, &vec![0; SHM_BYTES as usize])?;
        let result: Result<_, AnyError> = (|| {
            let fd = fs::open(&path, OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            let map = SharedReadWriteMap::map(fd)?;
            let result: Result<_, AnyError> = (|| {
                let Some(pin) = map.handle().try_pin() else {
                    return Err(Error::Io.into());
                };
                let mut pin_scope = Scoped::new(pin, drop);
                let pin = &mut *pin_scope;
                assert!(pin.store_u32_le(SHM_HASH_AT, sentinel));
                for &pair in bad_pairs.iter() {
                    assert!(matches!(
                        shm_pin_prepare(pin, pair.0, pair.1),
                        Err(Error::Corrupt)
                    ));
                    assert!(matches!(
                        shm_pin_append(pin, pair.0, pair.1, 7),
                        Err(Error::Corrupt)
                    ));
                }
                assert_eq!(pin.load_u32_le(SHM_HASH_AT), sentinel);
                shm_pin_prepare(pin, 0, SHM_FIRST)?;
                shm_pin_append(pin, 0, SHM_FIRST, 13)?;
                assert_eq!(pin.load_u32_le(SHM_PREFIX + (SHM_FIRST - 1) * 4), 13);
                Ok(())
            })();
            close_map(map)?;
            result
        })();
        fs::remove(&path)?;
        result
    }
}

/// Fails a header read of a WAL by reporting EOF before the header lands.
pub struct WcShortWalHeaderFs {}
impl WcShortWalHeaderFs {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self {})
    }
}
impl FsLayer for WcShortWalHeaderFs {
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        if at == 0 && len == WAL_HEADER_LEN {
            return Ok(0);
        }
        fs::read_at(fd, at, len, into)
    }
}

#[test]
fn wal_concurrency_partial_passive_backfill_keeps_pages_within_mxsafe_db_size_after_later_shrink()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let path = "/db";
        let writer = Database::open_writer(path, "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        let _ = writer
            .exec("PRAGMA page_size=1024; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")?;
        let _ = writer.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, pad TEXT)")?;
        let _ = writer.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
        let rows = 120i64;
        let _ = writer.exec("BEGIN")?;
        let mut i = 1i64;
        while i <= rows {
            let _ = writer.exec(&Str::from(format!(
                "INSERT INTO t VALUES({i}, hex(zeroblob(120)))"
            )))?;
            i += 1;
        }
        let _ = writer.exec("COMMIT")?;
        let Base::Wal(log1) = writer.session.pager.snap.base else {
            return Err(Error::Corrupt.into());
        };
        let mx1 = log1.committed.frames;
        let pages1 = log1.committed.pages;
        assert!(pages1 >= 8);
        let reader = Database::open(path)?;
        let mut reader_scope = Scoped::new(reader, Database::close);
        let reader = &mut *reader_scope;
        let _ = reader.exec("BEGIN")?;
        assert!(reader.session.pager.read_lock_held);
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, rows);
        let _ = writer.exec("DELETE FROM t WHERE id > 2")?;
        let _ = writer.exec("VACUUM MAIN")?;
        let Base::Wal(log2) = writer.session.pager.snap.base else {
            return Err(Error::Corrupt.into());
        };
        let mx2 = log2.committed.frames;
        let pages2 = log2.committed.pages;
        assert!(mx2 > mx1);
        assert!(pages2 < pages1 / 2);
        let raw = wc_read(&Str::from(format!("{path}-wal")))?;
        let h = parse_wal_header(&raw)?;
        assert_eq!(h.page_size, 1024);
        let stride = WAL_FRAME_HEADER_LEN + h.page_size;
        let mut p_hi: u32 = 0;
        let mut k = 0u64;
        while k < mx1 as u64 {
            let pg = be32(&raw, WAL_HEADER_LEN + k * stride)?;
            if pg != 1 && pg <= pages1 && pg > pages2 && pg as u64 * 2 > pages1 as u64 && pg > p_hi
            {
                p_hi = pg;
            }
            k += 1;
        }
        assert!(p_hi != 0);
        let mut frame_index = 0u64;
        let mut j = 0u64;
        while j < mx1 as u64 {
            let pg = be32(&raw, WAL_HEADER_LEN + j * stride)?;
            if pg == p_hi {
                frame_index = j + 1;
            }
            j += 1;
        }
        assert!(frame_index != 0);
        let (busy, log, installed) = wc_checkpoint(writer, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(
            busy == 0
                && installed == mx1 as u64 as i64
                && log == mx2 as u64 as i64
                && installed < log
        );
        let main_raw = wc_read(path)?;
        let mv = &main_raw;
        assert_eq!(be32(mv, 28)?, pages1);
        let ps = h.page_size;
        assert!(mv.len() as u64 >= p_hi as u64 * ps);
        let moff = (p_hi as u64 - 1) * ps;
        let foff = WAL_HEADER_LEN + (frame_index - 1) * stride + WAL_FRAME_HEADER_LEN;
        let wv = &raw;
        assert!(
            &mv[moff as usize..(moff + ps) as usize] == &wv[foff as usize..(foff + ps) as usize]
        );
        assert_eq!(wc_int(reader, "SELECT count(*) FROM t")?, rows);
        let _ = reader.exec("COMMIT")?;
        Ok(())
    }
}

#[test]
fn wal_concurrency_non_passive_checkpoint_fails_busy_immediately_under_tx_write_lock_when_ckpt_lock_held()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        Database::set_busy_timeout(
            db,
            Duration {
                ns: 5000 * 1_000_000,
            },
        );
        let probe_shm = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _probe_shm_guard = Scoped::new(probe_shm, close_quiet);
        assert!(guard_try_lock(
            probe_shm,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_CKPT_LOCK,
                len: 1
            }
        )?);
        let probe_raw = probe_shm.raw;
        let result: Result<_, AnyError> = (|| {
            acquire_wal_write_lock(&mut db.session.pager)?;
            let result: Result<_, AnyError> = (|| {
                assert!(db.session.pager.tx_write_lock);
                let at = now_ns();
                let cp = checkpoint(&mut db.session.pager, Checkpoint::Truncate);
                let took = now_ns() - at;
                assert!(matches!(cp, Err(Error::Busy)));
                assert!(took < 500_000_000);
                assert!(db.session.pager.tx_write_lock);
                assert!(!matches!(db.session.pager.phase, Phase::Poisoned));
                Ok(())
            })();
            release_wal_write_lock(&mut db.session.pager);
            result
        })();
        guard_unlock_raw(probe_raw, GUARD_WAL_CKPT_LOCK, 1);
        result
    }
}

#[test]
fn wal_concurrency_unpinned_scan_wal_treats_header_truncated_as_empty_log_and_spilled_shrink_prunes_bounded()
-> TestResult {
    {
        let _fs = MemRoot::new();

        wc_seed("/db", "/")?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("UPDATE t SET v=1 WHERE k=1")?;
        let Guard::Live(pin) = db.session.pager.lease.guard else {
            return Err(Error::Busy.into());
        };
        assert!(matches!(db.session.pager.files.wal, Some(_)));
        {
            let _layer_0 = provide_fs(WcShortWalHeaderFs::provide());

            let no_pin: Option<LivePin> = None;
            let unpinned = scan_wal(&mut db.session.pager, WAL_HEADER_LEN, no_pin);
            match unpinned {
                Ok(state) => {
                    assert!(state.committed.frames == 0 && matches!(state.generation, None));
                }
                Err(_) => return Err(Error::Corrupt.into()),
            }
            let pinned = scan_wal(&mut db.session.pager, WAL_HEADER_LEN, Some(pin));
            match pinned {
                Err(e) => {
                    assert!(matches!(e, Error::Truncated));
                }
                Ok(_) => return Err(Error::Corrupt.into()),
            }
        }
    }
    {
        let _fs = MemRoot::new();

        let page_size = 4096u64;
        let mut w = h_wal_header(page_size, 7, 9);
        let h = parse_wal_header(&w)?;
        let data = vec![0; page_size as usize];
        let (c1, c2) = h_wal_frame(&mut w, 2, 0, &data, 7, 9, h.cksum1, h.cksum2);
        let (c3, c4) = h_wal_frame(&mut w, 3, 0, &data, 7, 9, c1, c2);
        let (c5, c6) = h_wal_frame(&mut w, 4, 0, &data, 7, 9, c3, c4);
        let (c7, c8) = h_wal_frame(&mut w, 5, 0, &data, 7, 9, c5, c6);
        let (c9, c10) = h_wal_frame(&mut w, 1, 5, &data, 7, 9, c7, c8);
        let (c11, c12) = h_wal_frame(&mut w, 1, 2, &data, 7, 9, c9, c10);
        fs::write("/db-wal", &w)?;
        let p = opening_pager("/db", Access::Exclusive, "/")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.files.wal = Some(test_slot("/db-wal")?);
        p.work.limits.flat_keys = 2;
        let mut b = projection();
        for k in 1..6u32 {
            let fh = frame_head(p, h, k)?;
            project_frame(p, &mut b, fh, k)?;
        }
        assert!(matches!(b.dir.mode, DirMode::Tiled(_)));
        assert!(b.dir.count == 5 && b.top == 5 && b.observed == 5);
        let n_hi = p.work.meta.high;
        assert!(n_hi > 0);
        let free_before = wc_meta_free_blocks(p)?;
        let through = Frontier {
            frames: 6,
            pages: 2,
            sum: Pair { a: c11, b: c12 },
        };
        let got = finish_projection(p, h, through, &mut b)?;
        assert!(matches!(b.dir.mode, DirMode::Flat) && b.dir.count == 0);
        assert_eq!(p.work.meta.high, n_hi);
        assert!(wc_meta_free_blocks(p)? > free_before);
        match got {
            PageLookup::Indexed(d) => {
                assert_eq!(d.count, 2);
                let mut scan = scan_dir(d);
                let mut seen = 0u64;
                loop {
                    let Some((pg, entry)) = next_entry(&mut p.work, d, &mut scan)? else {
                        break;
                    };
                    assert!(pg.raw <= through.pages);
                    let Entry::Frame(f) = entry else {
                        return Err(Error::Corrupt.into());
                    };
                    if pg.raw == 1 {
                        assert_eq!(f.raw, 6);
                    } else if pg.raw == 2 {
                        assert_eq!(f.raw, 1);
                    } else {
                        return Err(Error::Corrupt.into());
                    }
                    seen += 1;
                }
                assert_eq!(seen, 2);
                Ok(())
            }
            PageLookup::Replay(_) => Err(Error::Corrupt.into()),
        }
    }
}

pub fn wc_passive_rejects_bad_mark(
    writer: &mut Database,
    path: &str,
    k: u32,
) -> Result<(i64, u32, u32, bool, u32, u32), Error> {
    let reader = Database::open(path)?;
    let mut reader_scope = Scoped::new(reader, Database::close);
    let reader = &mut *reader_scope;
    let _ = reader.exec("BEGIN")?;
    let seen = wc_int(reader, "SELECT count(*) FROM t")?;
    let Guard::Live(pin) = reader.session.pager.lease.guard else {
        return Err(Error::Busy);
    };
    let ReadSlot::Positive(slot, _) = pin.slot else {
        return Err(Error::Busy);
    };
    write_shm_u32(&reader.session.pager, GUARD_SHM_MARKS + slot as u64 * 4, k)?;
    let shm_before = wc_read(&Str::from(format!("{path}-shm")))?;
    let att_before = le32(&shm_before, GUARD_SHM_ATTEMPTED)?;
    let bf_before = le32(&shm_before, GUARD_SHM_BACKFILL)?;
    let cp = checkpoint(&mut writer.session.pager, Checkpoint::Passive);
    let is_corrupt = matches!(cp, Err(Error::Corrupt));
    let shm_after = wc_read(&Str::from(format!("{path}-shm")))?;
    let att_after = le32(&shm_after, GUARD_SHM_ATTEMPTED)?;
    let bf_after = le32(&shm_after, GUARD_SHM_BACKFILL)?;
    Ok((seen, att_before, bf_before, is_corrupt, att_after, bf_after))
}

#[test]
fn wal_concurrency_passive_checkpoint_rejects_non_commit_areadmark_without_writing_guard_shm_attempted()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let path = "/db";
        let writer = Database::open_writer(path, "/")?;
        let mut writer_scope = Scoped::new(writer, Database::close);
        let writer = &mut *writer_scope;
        let _ = writer
            .exec("PRAGMA page_size=1024; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")?;
        let _ = writer.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, pad TEXT)")?;
        let _ = writer.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
        let rows = 120i64;
        let _ = writer.exec("BEGIN")?;
        let mut i = 1i64;
        while i <= rows {
            let _ = writer.exec(&Str::from(format!(
                "INSERT INTO t VALUES({i}, hex(zeroblob(120)))"
            )))?;
            i += 1;
        }
        let _ = writer.exec("COMMIT")?;
        let Base::Wal(log) = writer.session.pager.snap.base else {
            return Err(Error::Corrupt.into());
        };
        let frames = log.committed.frames;
        assert!(frames >= 2 && log.committed.pages >= 8);
        let raw = wc_read(&Str::from(format!("{path}-wal")))?;
        let h = parse_wal_header(&raw)?;
        let mut k = 1u32;
        let mut found = false;
        while k < frames {
            let fh = frame_head(&mut writer.session.pager, h, k)?;
            if fh.pages == 0 {
                found = true;
                break;
            }
            k += 1;
        }
        assert!(found && k >= 1 && k < frames);
        let (seen, att_before, bf_before, is_corrupt, att_after, bf_after) =
            wc_passive_rejects_bad_mark(writer, path, k)?;
        assert!(seen == rows && att_before == 0 && bf_before == 0);
        assert!(is_corrupt && att_after == 0 && bf_after == 0);
        assert!(!matches!(writer.session.pager.phase, Phase::Poisoned));
        // A fresh opener succeeds before any subsequent checkpoint overwrites GUARD_SHM_ATTEMPTED.
        {
            let fresh = Database::open(path)?;
            let mut fresh_scope = Scoped::new(fresh, Database::close);
            let fresh = &mut *fresh_scope;
            assert_eq!(wc_int(fresh, "SELECT count(*) FROM t")?, rows);
        }
        let (busy, logn, installed) = wc_checkpoint(writer, "PRAGMA wal_checkpoint(PASSIVE)")?;
        assert!(busy == 0 && logn == frames as u64 as i64 && installed == logn);
        assert_eq!(
            le32(
                &wc_read(&Str::from(format!("{path}-shm")))?,
                GUARD_SHM_BACKFILL
            )?,
            frames
        );
        let peer = Database::open_writer(path, "/")?;
        let mut peer_scope = Scoped::new(peer, Database::close);
        let peer = &mut *peer_scope;
        assert_eq!(wc_int(peer, "SELECT count(*) FROM t")?, rows);
        Ok(())
    }
}
