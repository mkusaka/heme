use super::*;

#[test]
fn guard_exclusive_writer_blocks_a_second_reader_and_release_permits_a_fresh_snapshot() -> TestResult
{
    let tmp = TempDir::with_prefix("w1-lock")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = Str::from(format!("{dir}/plain.db"));
    fs::write(&path, &test_bytes(&FIXTURE_BASIC))?;
    let p = acquire(&path, Access::Exclusive, dir)?;
    assert!(
        matches!(p.lease.access, Access::Exclusive)
            && matches!(p.files.main, Some(_))
            && page_count(&p) == 13
    );
    let busy = match 'try_1: {
        let q = match Pager::open(&path) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Pager::close(q);
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => matches!(e, Error::Busy),
    };
    Pager::close(p);
    assert!(busy);
    let reopened = Pager::open(&path)?;
    let mut reopened_scope = Scoped::new(reopened, Pager::close);
    let reopened = &mut *reopened_scope;
    assert_eq!(header(reopened).schema_format, 4);
    Ok(())
}

#[test]
fn guard_missing_database_remains_absent_and_shm_outranks_journal_which_outranks_wal() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let p = acquire("/new", Access::Exclusive, "/")?;
        assert!(
            matches!(p.lease.guard, Guard::Absent) && matches!(p.snap.head.extent, Extent::Virtual)
        );
        Pager::close(p);
        assert!(!fs::exists("/new")?);
        fs::write("/new-wal", &[1])?;
        fs::write("/new-journal", &[2])?;
        fs::write("/new-shm", &[3])?;
        assert!(
            (match 'try_2: {
                let q = match acquire("/new", Access::Exclusive, "/") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Pager::close(q);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        fs::remove("/new-shm")?;
        assert!(
            (match 'try_3: {
                let q = match acquire("/new", Access::Exclusive, "/") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Pager::close(q);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Unsupported),
            })
        );
        fs::remove("/new-journal")?;
        assert!(
            (match 'try_4: {
                let q = match acquire("/new", Access::Exclusive, "/") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Pager::close(q);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        assert!(!fs::exists("/new")?);
        Ok(())
    }
}

pub fn published_three() -> Bytes {
    // Independent native-endian WalIndexHdr for FIXTURE_WAL frame three.
    let one: &[u8] = b"\x18\xe2\x2d\x00\x00\x00\x00\x00\x07\x00\x00\x00\x01\x00\x00\x10\x03\x00\x00\x00\x02\x00\x00\x00\xe1\x13\x8d\x45\x0c\x3b\xa7\xe5\x16\x2a\x39\x65\x06\x71\x0e\xf2\x8c\x94\x12\x5c\xc1\xe0\x18\xcd";
    let mut hdr = Bytes::new();
    hdr.extend_from_slice(one);
    hdr.extend_from_slice(one);
    hdr.resize(104, 0);
    hdr.extend_from_slice(&3u32.to_le_bytes());
    hdr.resize(120, 255);
    hdr.resize(32768, 0);
    hdr
}

#[test]
fn guard_live_index_headers_require_two_matching_copies_native_checksum_and_zero_slot_0_mark()
-> TestResult {
    let mut b = published_three();
    let h = inspect_index(&b)?;
    assert!(h.end == 3 && h.pages == 2 && h.size == 4096 && h.change == 7 && !h.big);
    assert!(
        h.salt1 == 0x162a3965
            && h.salt2 == 0x06710ef2
            && h.sum1 == 0x458d13e1
            && h.sum2 == 0xe5a73b0c
    );
    b[8] = 9;
    assert!(
        (match 'try_5: {
            let _ = match inspect_index(&b) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    b[56] = 9;
    assert!(
        (match 'try_6: {
            let _ = match inspect_index(&b) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    b[8] = 7;
    b[56] = 7;
    // Slot 0 must remain zero; positive slots past mxFrame are ignored like SQLite.
    store_u32_le(&mut b, GUARD_SHM_MARKS, 1);
    assert!(
        (match 'try_7: {
            let _ = match inspect_index(&b) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    store_u32_le(&mut b, GUARD_SHM_MARKS, 0);
    store_u32_le(&mut b, GUARD_SHM_MARKS + 4, 4);
    store_u32_le(&mut b, GUARD_SHM_MARKS + 8, 0xffff);
    store_u32_le(&mut b, GUARD_SHM_MARKS + 12, 0xffff_fffe);
    store_u32_le(&mut b, GUARD_SHM_MARKS + 16, GUARD_MARK_UNUSED);
    assert_eq!(inspect_index(&b)?.end, 3);
    let mut z = published_zero();
    store_u32_le(&mut z, GUARD_SHM_MARKS + 4, 0xffff);
    assert_eq!(inspect_index(&z)?.end, 0);
    Ok(())
}

#[test]
fn guard_read_only_pin_uses_the_existing_mark_and_cannot_invent_one_on_an_unmarked_index()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut b = published_three();
        fs::write("/marks", &test_bytes(&b))?;
        let fd = fs::open("/marks", OpenHow::Read)?;
        let _fd_guard = Scoped::new(fd, close_quiet);
        let pin = pin_live(fd, IndexRights::ReadOnly, &None)?;
        assert!(
            pin.slot == ReadSlot::Positive(1, 3) && pin.published.end == 3 && pin.backfill == 0
        );
        store_u32_le(&mut b, 104, 0xffff_ffff);
        fs::write("/unmarked", &test_bytes(&b))?;
        let unmarked = fs::open("/unmarked", OpenHow::Read)?;
        let _unmarked_guard = Scoped::new(unmarked, close_quiet);
        assert!(
            (match 'try_8: {
                let _ = match pin_live(unmarked, IndexRights::ReadOnly, &None) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        Ok(())
    }
}

#[test]
fn guard_keeps_the_idle_shm_lock_and_invalidates_both_index_headers_together() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/idle", &test_bytes(&FIXTURE_WAL_DB))?;
        fs::write("/idle-wal", &test_bytes(&FIXTURE_WAL))?;
        fs::write("/idle-shm", &published_three())?;
        let p = acquire("/idle", Access::Exclusive, "/")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(matches!(p.lease.guard, Guard::IdleLocked));
        let before = fs::read("/idle-shm")?;
        assert!(before[12] == 1 && before[60] == 1);
        assert!(descriptor_pinned_wal(p));
        fs::link_os("/idle-shm", "/alias")?;
        assert!(matches!(invalidate_idle(p), Err(Error::Io)));
        assert!(fs::read("/alias")? == before);
        fs::remove("/alias")?;
        invalidate_idle(p)?;
        let after = fs::read("/idle-shm")?;
        assert_eq!(after.len() as u64, 32768);
        for i in 0u64..96 {
            assert_eq!(after[i as usize], 0);
        }
        assert!(&(&before)[96..32768] == &(&after)[96..32768]);
        // A previously admitted, unlinked descriptor still owns its index.
        let Some(shm) = p.files.shm else {
            return Err(Error::Busy.into());
        };
        guard_write(shm.raw, 0, &before)?;
        assert!(!idle_headers_zero(p)?);
        fs::remove("/idle-shm")?;
        fs::write("/idle-shm", &[99])?;
        invalidate_idle(p)?;
        assert!(idle_headers_zero(p)?);
        assert!(fs::read("/idle-shm")? == vec![99]);
        Ok(())
    }
}

#[test]
fn guard_rejects_an_incomplete_checkpoint_sample_before_a_reader_can_install_a_mark() -> TestResult
{
    let mut b = published_three();
    assert!(
        (match 'try_9: {
            let _ = match inspect_index(&b[..120]) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    store_u32_le(&mut b, 96, 2);
    store_u32_le(&mut b, 128, 1);
    assert!(
        (match 'try_10: {
            let _ = match inspect_index(&b) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    store_u32_le(&mut b, 128, 4);
    assert!(
        (match 'try_11: {
            let _ = match inspect_index(&b) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    store_u32_le(&mut b, 128, 3);
    assert_eq!(inspect_index(&b)?.end, 3);
    Ok(())
}

#[test]
fn guard_an_older_positive_mark_protects_the_published_end_not_a_later_checked_suffix() -> TestResult
{
    let b = published_three();
    let pub_ = inspect_index(&b)?;
    let mut pin = LivePin {
        published: pub_,
        slot: ReadSlot::Positive(2, 1),
        backfill: 1,
        attempted: 1,
    };
    let h = parse_wal_header(&FIXTURE_WAL)?;
    let sum = Pair {
        a: pub_.sum1,
        b: pub_.sum2,
    };
    let mut log = Rolling {
        header: h,
        checked: 3,
        sum,
        committed: Frontier {
            frames: 3,
            pages: 2,
            sum,
        },
    };
    validate_pin(pin, log)?;
    log.checked = 4;
    assert!(
        (match 'try_12: {
            match validate_pin(pin, log) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    log.checked = 3;
    log.sum.a ^= 1;
    assert!(
        (match 'try_13: {
            match validate_pin(pin, log) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    log.sum = sum;
    pin.backfill = 2;
    pin.attempted = 2;
    assert!(
        (match 'try_14: {
            match validate_pin(pin, log) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    pin.slot = ReadSlot::Positive(1, 3);
    log.header.salt2 ^= 1;
    assert!(
        (match 'try_15: {
            match validate_pin(pin, log) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    Ok(())
}

#[test]
fn guard_a_later_reader_joins_the_first_reader_s_index_and_only_the_index_s_maker_may_retire_it()
-> TestResult {
    let tmp = TempDir::with_prefix("l2-join")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = Str::from(format!("{dir}/w.db"));
    fs::write(&path, &test_bytes(&FIXTURE_WAL_DB))?;
    fs::write(&Str::from(format!("{path}-wal")), &test_bytes(&FIXTURE_WAL))?;
    // Alone, the maker removes the index it created when it closes.
    let solo = acquire(&path, Access::Reader, "")?;
    assert!(
        matches!(solo.lease.guard, Guard::Live(_))
            && solo.files.made_shm
            && fs::exists(&Str::from(format!("{path}-shm")))?
    );
    Pager::close(solo);
    assert!(!fs::exists(&Str::from(format!("{path}-shm")))?);
    let first = acquire(&path, Access::Reader, "")?;
    let Guard::Live(a) = first.lease.guard else {
        return Err(Error::Busy.into());
    };
    let second = acquire(&path, Access::Reader, "")?;
    let Guard::Live(b) = second.lease.guard else {
        return Err(Error::Busy.into());
    };
    assert!(first.files.recovered && !second.files.recovered && !second.files.made_shm);
    assert!(a.published.end == 3 && b.published.end == 3 && b.slot == ReadSlot::Positive(1, 3));
    // A shared owner bars the exclusive writer and the maker's retirement.
    assert!(
        (match 'try_16: {
            let w = match acquire(&path, Access::Exclusive, dir) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Pager::close(w);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Busy),
        })
    );
    Pager::close(first);
    assert!(fs::exists(&Str::from(format!("{path}-shm")))?);
    Pager::close(second);
    assert!(fs::exists(&Str::from(format!("{path}-shm")))?);
    // An idle index left behind is rebuilt by the next first opener.
    let again = acquire(&path, Access::Reader, "")?;
    assert!(
        matches!(again.lease.guard, Guard::Live(_))
            && again.files.recovered
            && !again.files.made_shm
    );
    Pager::close(again);
    let writer = acquire(&path, Access::Exclusive, dir)?;
    assert!(matches!(writer.lease.guard, Guard::IdleLocked));
    Pager::close(writer);
    Ok(())
}

#[test]
fn guard_a_word_past_a_live_map_s_end_falls_back_to_the_descriptor_instead_of_reading_zero()
-> TestResult {
    assert!(word_fits(0, 4) && word_fits(GUARD_SHM_PREFIX - 4, GUARD_SHM_PREFIX));
    assert!(
        !word_fits(GUARD_SHM_PREFIX - 3, GUARD_SHM_PREFIX)
            && !word_fits(5, 4)
            && !word_fits(u64::MAX, 8)
    );
    {
        let _fs = MemRoot::new();

        let mut index = Bytes::new();
        for i in 0u64..64 {
            index.extend_from_slice(&((i + 1) as u32).to_le_bytes());
        }
        fs::write("/shm", &test_bytes(&index))?;
        let mut mapped = Bytes::new();
        for i in 0u64..8 {
            mapped.extend_from_slice(&((i + 100) as u32).to_le_bytes());
        }
        let fd = fs::open("/shm", OpenHow::Read).map_err(|_| Error::Io)?;
        let mut maps = no_shm_maps();
        maps.push(ShmMap::ReadOnly {
            id: FileId {
                dev: 0,
                low: 0,
                high: 0,
            },
            map: SharedReadMap::from_bytes(&mapped),
        });
        let mut scratch = Bytes::new();
        let words = 'try_17: {
            assert_eq!(
                match guard_word(fd, &maps, 28, &mut scratch) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                },
                107
            );
            assert_eq!(
                match guard_word(fd, &maps, 32, &mut scratch) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                },
                9
            );
            assert_eq!(
                match guard_word(fd, &maps, 252, &mut scratch) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                },
                64
            );
            Ok(())
        };
        close_quiet(fd);
        drop_shm_maps(maps);
        if let Err(e) = words {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn guard_cold_exclusive_wal_commit_records_idle_append_and_still_rejects_shm_truncation()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-cold-idle")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/db"));
        let db = Database::open_writer(&path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); PRAGMA wal_checkpoint(TRUNCATE)")?;
        let mut st = db.prepare("PRAGMA locking_mode=EXCLUSIVE")?;
        let stepped = st.step(db);
        match Statement::finish(st, db) {
            StatementEnd::Closed => {}
            StatementEnd::Failed(e) => return Err(e.into()),
            StatementEnd::WrongOwner(still) => {
                release_statement(still);
                return Err(Error::Usage.into());
            }
        }
        if let Err(e) = stepped {
            return Err(e.into());
        }
        assert!(matches!(db.session.pager.idle_append, None));
        // First commit after TRUNCATE is cold and still records idle_append.
        let _ = db.exec("INSERT INTO t VALUES(1, 10)")?;
        assert!(matches!(db.session.pager.idle_append, Some(_)));
        let _ = db.exec("INSERT INTO t VALUES(2, 20)")?;
        let shm_bytes = fs::read(&Str::from(format!("{path}-shm")))?;
        for i in 0..96u64 {
            assert_eq!(shm_bytes[i as usize], 0);
        }
        let wal_len = fs::stat(&Str::from(format!("{path}-wal")))?.len;
        let fd = fs::open(&Str::from(format!("{path}-shm")), OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, close_quiet);
        fs::truncate(fd, 96)?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(3, 30)"),
            Err(Error::Busy)
        ));
        assert_eq!(fs::stat(&Str::from(format!("{path}-wal")))?.len, wal_len);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SgLockState {
    pub target_slot: u64,
    pub fail_shared: u64,
    pub shared_code: i32,
    pub fail_unlock: u64,
    pub unlock_code: i32,
    pub short_attempted: u64,
    pub excl_calls: u64,
    pub shared_calls: u64,
    pub unlock_calls: u64,
}

pub trait SgLockCtrl {
    fn reset(&self);
    fn set(
        &self,
        target_slot: u64,
        fail_shared: u64,
        shared_code: i32,
        fail_unlock: u64,
        unlock_code: i32,
        short_attempted: u64,
    );
    fn counts(&self) -> (u64, u64, u64);
    fn note_excl(&self, slot: u64);
    fn take_shared(&self, slot: u64) -> i32;
    fn take_unlock(&self, slot: u64) -> i32;
    fn take_short_attempted(&self) -> bool;
}
pub static SG_LOCK_CTRL: Service<dyn SgLockCtrl> = Service::new();

pub struct SgLockCtrlMem {
    st: Rc<RefCell<SgLockState>>,
}
impl SgLockCtrlMem {
    pub fn provide() -> Rc<Self> {
        let st = Rc::new(RefCell::new(SgLockState {
            target_slot: 1,
            fail_shared: 0,
            shared_code: 0,
            fail_unlock: 0,
            unlock_code: 0,
            short_attempted: 0,
            excl_calls: 0,
            shared_calls: 0,
            unlock_calls: 0,
        }));
        Rc::new(Self { st })
    }
}
impl SgLockCtrl for SgLockCtrlMem {
    fn reset(&self) {
        (|s: &mut SgLockState| -> () {
            *s = SgLockState {
                target_slot: 1,
                fail_shared: 0,
                shared_code: 0,
                fail_unlock: 0,
                unlock_code: 0,
                short_attempted: 0,
                excl_calls: 0,
                shared_calls: 0,
                unlock_calls: 0,
            };
        })(&mut *self.st.borrow_mut());
    }
    fn set(
        &self,
        target_slot: u64,
        fail_shared: u64,
        shared_code: i32,
        fail_unlock: u64,
        unlock_code: i32,
        short_attempted: u64,
    ) {
        (|s: &mut SgLockState| -> () {
            *s = SgLockState {
                target_slot,
                fail_shared,
                shared_code,
                fail_unlock,
                unlock_code,
                short_attempted,
                excl_calls: 0,
                shared_calls: 0,
                unlock_calls: 0,
            };
        })(&mut *self.st.borrow_mut());
    }
    fn counts(&self) -> (u64, u64, u64) {
        (|s: &mut SgLockState| (s.excl_calls, s.shared_calls, s.unlock_calls))(
            &mut *self.st.borrow_mut(),
        )
    }
    fn note_excl(&self, slot: u64) {
        (|s: &mut SgLockState| {
            if slot == s.target_slot {
                s.excl_calls += 1;
            }
        })(&mut *self.st.borrow_mut());
    }
    fn take_shared(&self, slot: u64) -> i32 {
        (|s: &mut SgLockState| -> i32 {
            if slot != s.target_slot {
                return 0;
            }
            s.shared_calls += 1;
            if s.fail_shared == 0 {
                return 0;
            }
            s.fail_shared -= 1;
            s.shared_code
        })(&mut *self.st.borrow_mut())
    }
    fn take_unlock(&self, slot: u64) -> i32 {
        (|s: &mut SgLockState| -> i32 {
            if slot != s.target_slot {
                return 0;
            }
            s.unlock_calls += 1;
            if s.fail_unlock == 0 {
                return 0;
            }
            s.fail_unlock -= 1;
            s.unlock_code
        })(&mut *self.st.borrow_mut())
    }
    fn take_short_attempted(&self) -> bool {
        (|s: &mut SgLockState| -> bool {
            if s.short_attempted == 0 {
                return false;
            }
            s.short_attempted -= 1;
            true
        })(&mut *self.st.borrow_mut())
    }
}

pub struct SgLockFs {}
impl SgLockFs {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self {})
    }
}
impl FsLayer for SgLockFs {
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        match how {
            FlockMode::RangeExclusive { start, len } => {
                if len == 1 && start >= GUARD_WAL_READ_LOCK && start < GUARD_SQLITE_SHM_DMS {
                    {
                        let got = service(&SG_LOCK_CTRL).note_excl(start - GUARD_WAL_READ_LOCK);
                        got
                    };
                }
            }
            FlockMode::RangeShared { start, len } => {
                if len == 1 && start >= GUARD_WAL_READ_LOCK && start < GUARD_SQLITE_SHM_DMS {
                    let code = {
                        let got = service(&SG_LOCK_CTRL).take_shared(start - GUARD_WAL_READ_LOCK);
                        got
                    };
                    if code != 0 {
                        return Err(io_of(code, ""));
                    }
                }
            }
            FlockMode::RangeUnlock { start, len } => {
                if len == 1 && start >= GUARD_WAL_READ_LOCK && start < GUARD_SQLITE_SHM_DMS {
                    let code = {
                        let got = service(&SG_LOCK_CTRL).take_unlock(start - GUARD_WAL_READ_LOCK);
                        got
                    };
                    if code != 0 {
                        return Err(io_of(code, ""));
                    }
                }
            }
            _ => {}
        }
        fs::lock(fd, how)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        if at == GUARD_SHM_ATTEMPTED && len == 4 && {
            let got = service(&SG_LOCK_CTRL).take_short_attempted();
            got
        } {
            return Ok(0);
        }
        fs::read_at(fd, at, len, into)
    }
}

pub fn sg_peer_can_share(path: &str, slot: u64) -> Result<bool, AnyError> {
    let peer = fs::open(path, OpenHow::Read)?;
    let _peer_guard = Scoped::new(peer, close_quiet);
    Ok(guard_try_lock(
        peer,
        FlockMode::RangeShared {
            start: GUARD_WAL_READ_LOCK + slot,
            len: 1,
        },
    )?)
}

pub fn sg_prepare_stale_mark(p: &mut Pager, hold_keep: bool) -> Result<(), AnyError> {
    release_read_lock(p);
    let Some(shm) = p.files.shm else {
        return Err(Error::Io.into());
    };
    let Guard::Live(old) = p.lease.guard else {
        return Err(Error::Corrupt.into());
    };
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    let fd = Fd { raw: shm.raw };
    for i in 1u64..GUARD_SHM_READERS {
        assert!(guard_try_lock(
            fd,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_READ_LOCK + i,
                len: 1
            }
        )?);
        let val: u32 = if i == 1 { 1 } else { GUARD_MARK_UNUSED };
        guard_write_u32(fd, GUARD_SHM_MARKS + i * 4, val)?;
        if i == 1 && hold_keep {
            assert!(guard_try_lock(
                fd,
                FlockMode::RangeShared {
                    start: GUARD_WAL_READ_LOCK + i,
                    len: 1
                }
            )?);
        } else {
            fs::lock(
                fd,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + i,
                    len: 1,
                },
            )?;
        }
    }
    let mut before = Bytes::new();
    let idx = guard_read_index(fd, none, &mut before)?;
    assert!(idx.published.end >= 2);
    let mut next_pin = old;
    next_pin.slot = ReadSlot::Positive(1, 1);
    p.lease.guard = Guard::Live(next_pin);
    p.read_lock_held = hold_keep;
    Ok(())
}

#[test]
fn guard_abandon_slot_surfaces_downgrade_and_unlock_failures_without_retrying() -> TestResult {
    {
        let _fs = MemRoot::new();
        let _layer_1 = provide(&SG_LOCK_CTRL, SgLockCtrlMem::provide());

        {
            let _layer_0 = provide_fs(SgLockFs::provide());

            let mut b = published_three();
            fs::write("/marked", &test_bytes(&b))?;
            store_u32_le(&mut b, GUARD_SHM_MARKS + 4, GUARD_MARK_UNUSED);
            fs::write("/unmarked", &test_bytes(&b))?;
            // Newly claimed slot: downgrade Busy plus unlock EIO stops retrying and fails Io, leaving the lock held.
            let fd = fs::open("/unmarked", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            {
                let got = service(&SG_LOCK_CTRL).set(1, 1, libc::EAGAIN, 1, libc::EIO, 0);
                got
            };
            let take_res = pin_live(fd, IndexRights::ReadWrite, &None);
            let (e1, s1, u1) = {
                let got = service(&SG_LOCK_CTRL).counts();
                got
            };
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(matches!(take_res, Err(Error::Io)));
            assert!(e1 == 1 && s1 == 1 && u1 == 1);
            assert!(!sg_peer_can_share("/unmarked", 1)?);
            let after_unmarked = fs::read("/unmarked")?;
            assert_eq!(
                le32(&after_unmarked, GUARD_SHM_MARKS + 4)?,
                GUARD_MARK_UNUSED
            );
            fs::lock(
                fd,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1,
                },
            )?;
            assert!(sg_peer_can_share("/unmarked", 1)?);
            // Control: when unlocking a newly claimed slot succeeds, downgrade Busy retries and pins cleanly.
            {
                let got = service(&SG_LOCK_CTRL).set(1, 1, libc::EAGAIN, 0, 0, 0);
                got
            };
            let retry_res = pin_live(fd, IndexRights::ReadWrite, &None);
            let (er, sr, ur) = {
                let got = service(&SG_LOCK_CTRL).counts();
                got
            };
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(matches!(retry_res, Ok(_)));
            assert!(er == 2 && sr == 2 && ur == 1);
            assert!(sg_peer_can_share("/unmarked", 1)?);
            fs::lock(
                fd,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1,
                },
            )?;
            // Sample confirm failure: unlock EIO on a provisional slot stops retrying and fails Io.
            let marked = fs::open("/marked", OpenHow::ReadWrite)?;
            let _marked_guard = Scoped::new(marked, close_quiet);
            {
                let got = service(&SG_LOCK_CTRL).set(1, 0, 0, 1, libc::EIO, 1);
                got
            };
            let sample_res = pin_live(marked, IndexRights::ReadWrite, &None);
            let (e2, s2, u2) = {
                let got = service(&SG_LOCK_CTRL).counts();
                got
            };
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(matches!(sample_res, Err(Error::Io)));
            assert!(e2 == 0 && s2 == 1 && u2 == 1);
            fs::lock(
                marked,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1,
                },
            )?;
            // Sample confirm failure on an already-shared kept slot skips redundant downgrade and retries cleanly.
            assert!(guard_try_lock(
                marked,
                FlockMode::RangeShared {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1
                }
            )?);
            let mut before = Bytes::new();
            let mut after = Bytes::new();
            let none = no_shm_maps();
            let mut none_scope = Scoped::new(none, drop_shm_maps);
            let none = &mut *none_scope;
            {
                let got = service(&SG_LOCK_CTRL).set(1, 0, 0, 0, 0, 1);
                got
            };
            let kept_res = guard_pin_live_keep(
                marked,
                IndexRights::ReadWrite,
                Some(1),
                none,
                &mut before,
                &mut after,
                &None,
            );
            let (e3, s3, u3) = {
                let got = service(&SG_LOCK_CTRL).counts();
                got
            };
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(matches!(kept_res, Ok(_)));
            assert!(e3 == 0 && s3 == 2 && u3 == 0);
            fs::lock(
                marked,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1,
                },
            )?;
            Ok(())
        }
    }
}

#[test]
fn guard_repin_poisons_pager_only_when_abandoning_a_slot_lock_fails() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();
        let _layer_1 = provide(&SG_LOCK_CTRL, SgLockCtrlMem::provide());

        {
            let _layer_0 = provide_fs(SgLockFs::provide());

            let none = no_shm_maps();
            let mut none_scope = Scoped::new(none, drop_shm_maps);
            let none = &mut *none_scope;
            let setup = "CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); PRAGMA journal_mode=WAL; INSERT INTO t VALUES(1, 10); INSERT INTO t VALUES(2, 20)";
            // Control: first downgrade fails EIO, abandon downgrade succeeds -> fails Io without poisoning.
            let db1 = Database::open_writer("/db1", "/")?;
            let mut db1_scope = Scoped::new(db1, Database::close);
            let db1 = &mut *db1_scope;
            let _ = db1.exec(setup)?;
            sg_prepare_stale_mark(&mut db1.session.pager, true)?;
            {
                let got = service(&SG_LOCK_CTRL).set(1, 1, libc::EIO, 0, 0, 0);
                got
            };
            let r1 = repin_live_in(&mut db1.session.pager, 0, none);
            let (e1, s1, _) = {
                let got = service(&SG_LOCK_CTRL).counts();
                got
            };
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(matches!(r1, Err(Error::Io)));
            assert!(!matches!(db1.session.pager.phase, Phase::Poisoned));
            assert!(e1 == 1 && s1 == 2);
            assert!(sg_peer_can_share("/db1-shm", 1)?);
            // Kept-slot downgrade contention in guard_abandon_slot -> .Lost poisons pager and fails Io without retrying.
            {
                let got = service(&SG_LOCK_CTRL).set(1, 2, libc::EAGAIN, 0, 0, 0);
                got
            };
            let r2 = repin_live_in(&mut db1.session.pager, 0, none);
            let (e2, s2, _) = {
                let got = service(&SG_LOCK_CTRL).counts();
                got
            };
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(matches!(r2, Err(Error::Io)));
            assert!(matches!(db1.session.pager.phase, Phase::Poisoned));
            assert!(e2 == 1 && s2 == 2);
            assert!(!sg_peer_can_share("/db1-shm", 1)?);
            let shm1 = fs::read("/db1-shm")?;
            assert_eq!(le32(&shm1, GUARD_SHM_MARKS + 4)?, 1);
            // Kept-slot downgrade EIO in guard_abandon_slot -> .Lost poisons pager and fails Io.
            let db2 = Database::open_writer("/db2", "/")?;
            let mut db2_scope = Scoped::new(db2, Database::close);
            let db2 = &mut *db2_scope;
            let _ = db2.exec(setup)?;
            sg_prepare_stale_mark(&mut db2.session.pager, true)?;
            {
                let got = service(&SG_LOCK_CTRL).set(1, 2, libc::EIO, 0, 0, 0);
                got
            };
            let r3 = repin_live_in(&mut db2.session.pager, 0, none);
            let (e3, s3, _) = {
                let got = service(&SG_LOCK_CTRL).counts();
                got
            };
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(matches!(r3, Err(Error::Io)));
            assert!(matches!(db2.session.pager.phase, Phase::Poisoned));
            assert!(e3 == 1 && s3 == 2);
            // Provisional slot unlock EIO during repin (keep = .None) -> .Lost poisons pager and fails Io without retrying.
            let db3 = Database::open_writer("/db3", "/")?;
            let mut db3_scope = Scoped::new(db3, Database::close);
            let db3 = &mut *db3_scope;
            let _ = db3.exec(setup)?;
            sg_prepare_stale_mark(&mut db3.session.pager, false)?;
            {
                let got = service(&SG_LOCK_CTRL).set(1, 1, libc::EAGAIN, 1, libc::EIO, 0);
                got
            };
            let r4 = repin_live_in(&mut db3.session.pager, 0, none);
            let (e4, s4, u4) = {
                let got = service(&SG_LOCK_CTRL).counts();
                got
            };
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(matches!(r4, Err(Error::Io)));
            assert!(matches!(db3.session.pager.phase, Phase::Poisoned));
            assert!(e4 == 1 && s4 == 1 && u4 == 1);
            Ok(())
        }
    }
}

#[test]
fn guard_post_commit_repin_keeps_poisoned_state_on_lost_slot_unlock() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();
        let _layer_1 = provide(&SG_LOCK_CTRL, SgLockCtrlMem::provide());

        {
            let _layer_0 = provide_fs(SgLockFs::provide());

            let setup = "CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; INSERT INTO t VALUES(1, 10); INSERT INTO t VALUES(2, 20)";
            // Failed provisional unlock during post-commit descriptor-based WAL
            // repin leaves the pager poisoned without installing a successor,
            // and subsequent operations fail Io until close releases the slot.
            {
                let seed = Database::open_writer("/db-post-lost", "/")?;
                let mut seed_scope = Scoped::new(seed, Database::close);
                let seed = &mut *seed_scope;
                let _ = seed.exec(setup)?;
            }
            // Keep a sibling connection holding shared DMS (with no read-mark
            // slot held) so closing `db` leaves the index in place to probe
            // release of the stranded slot lock and verify the committed row.
            let keeper = Database::open_writer("/db-post-lost", "/")?;
            let mut keeper_scope = Scoped::new(keeper, Database::close);
            let keeper = &mut *keeper_scope;
            assert!(!keeper.session.pager.read_lock_held && !keeper.session.pager.tx_write_lock);
            {
                let db = Database::open_writer("/db-post-lost", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                assert!(
                    matches!(db.session.pager.lease.access, Access::SharedWriter)
                        && matches!(db.session.pager.io.shm_rw, None)
                );
                let before_succ = db.session.pager.observed.successors;
                let _ = db.exec("BEGIN IMMEDIATE; INSERT INTO t VALUES(3, 30)")?;
                assert!(db.session.pager.tx_write_lock && !db.session.pager.read_lock_held);
                let mut read = db.prepare("SELECT count(*) FROM t")?;
                {
                    let got = service(&SG_LOCK_CTRL).set(1, 1, libc::EAGAIN, 1, libc::EIO, 0);
                    got
                };
                let commit_res = db.exec("COMMIT");
                let (e1, s1, u1) = {
                    let got = service(&SG_LOCK_CTRL).counts();
                    got
                };
                {
                    let got = service(&SG_LOCK_CTRL).reset();
                    got
                };
                let step_res = read.step(db);
                let retired = checked_finish(read, db);
                assert!(matches!(commit_res, Err(Error::Io)));
                assert!(e1 == 1 && s1 == 1 && u1 == 1);
                assert!(db.is_poisoned() && matches!(db.session.pager.phase, Phase::Poisoned));
                assert_eq!(db.session.pager.observed.successors, before_succ);
                assert!(!db.session.pager.tx_write_lock);
                assert!(!sg_peer_can_share("/db-post-lost-shm", 1)?);
                assert!(matches!(step_res, Err(Error::Io)));
                assert!(matches!(retired, Err(Error::Io)));
                assert!(matches!(db.query("SELECT count(*) FROM t"), Err(Error::Io)));
                assert!(matches!(
                    db.exec("INSERT INTO t VALUES(4, 40)"),
                    Err(Error::Io)
                ));
                assert!(matches!(db.exec("ROLLBACK"), Err(Error::Io)));
                assert!(matches!(prepare_error(db, "SELECT 1"), Some(Error::Io)));
            }
            assert!(sg_peer_can_share("/db-post-lost-shm", 1)?);
            assert_eq!(wr_int(keeper, "SELECT count(*) FROM t")?, 3);
            // Control: a non-poisoning repin Io (provisional unlock succeeds)
            // still completes the already-published commit and keeps the
            // connection usable.
            let ctrl = Database::open_writer("/db-post-io", "/")?;
            let mut ctrl_scope = Scoped::new(ctrl, Database::close);
            let ctrl = &mut *ctrl_scope;
            let _ = ctrl.exec(setup)?;
            assert!(
                matches!(ctrl.session.pager.lease.access, Access::SharedWriter)
                    && matches!(ctrl.session.pager.io.shm_rw, None)
            );
            let ctrl_before = ctrl.session.pager.observed.successors;
            let _ = ctrl.exec("BEGIN IMMEDIATE; INSERT INTO t VALUES(3, 30)")?;
            {
                let got = service(&SG_LOCK_CTRL).set(1, 1, libc::EIO, 0, 0, 0);
                got
            };
            let ctrl_res = ctrl.exec("COMMIT");
            let (e2, s2, u2) = {
                let got = service(&SG_LOCK_CTRL).counts();
                got
            };
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(matches!(ctrl_res, Ok(_)));
            assert!(e2 == 1 && s2 == 1 && u2 == 1);
            assert!(!ctrl.is_poisoned() && matches!(ctrl.session.pager.phase, Phase::Snapshot));
            assert_eq!(ctrl.session.pager.observed.successors, ctrl_before + 1);
            assert!(sg_peer_can_share("/db-post-io-shm", 1)?);
            let _ = ctrl.exec("INSERT INTO t VALUES(4, 40)")?;
            assert_eq!(wr_int(ctrl, "SELECT count(*) FROM t")?, 4);
            // Sibling phase transitions never clear a poisoned pager back to a live phase.
            let w1 = Database::open_writer("/db-sticky-rw", "/")?;
            let mut w1_scope = Scoped::new(w1, Database::close);
            let w1 = &mut *w1_scope;
            let _ = w1.exec(setup)?;
            let w2 = Database::open_writer("/db-sticky-rw", "/")?;
            let mut w2_scope = Scoped::new(w2, Database::close);
            let w2 = &mut *w2_scope;
            repin_live(&mut w1.session.pager)?;
            let Guard::Live(pin1) = w1.session.pager.lease.guard else {
                return Err(Error::Corrupt.into());
            };
            let slot1 = read_lock_index(pin1.slot);
            let _ = w2.exec("INSERT INTO t VALUES(3, 30)")?;
            acquire_wal_write_lock(&mut w1.session.pager)?;
            let none = no_shm_maps();
            let mut none_scope = Scoped::new(none, drop_shm_maps);
            let none = &mut *none_scope;
            {
                let got = service(&SG_LOCK_CTRL).set(slot1, 0, 0, 1, libc::EIO, 0);
                got
            };
            let rr = refresh_writer_locked_in(&mut w1.session.pager, none);
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(
                matches!(rr, Err(Error::Io)) && matches!(w1.session.pager.phase, Phase::Poisoned)
            );
            assert!(matches!(
                reload_snapshot(&mut w1.session.pager, Access::SharedWriter),
                Err(Error::Io)
            ));
            assert!(matches!(w1.session.pager.phase, Phase::Poisoned));
            let w1_head = w1.session.pager.snap.head;
            let w1_succ = w1.session.pager.observed.successors;
            assert!(matches!(
                install_successor(&mut w1.session.pager, w1_head, MainMode::Wal),
                Err(Error::Io)
            ));
            assert!(
                matches!(w1.session.pager.phase, Phase::Poisoned)
                    && w1.session.pager.observed.successors == w1_succ
            );
            let wa = Database::open_writer("/db-sticky-ab", "/")?;
            let mut wa_scope = Scoped::new(wa, Database::close);
            let wa = &mut *wa_scope;
            let _ = wa.exec(setup)?;
            repin_live(&mut wa.session.pager)?;
            let Guard::Live(pin_a) = wa.session.pager.lease.guard else {
                return Err(Error::Corrupt.into());
            };
            let slot_a = read_lock_index(pin_a.slot);
            begin(&mut wa.session.pager, Transaction::Explicit)?;
            {
                let got = service(&SG_LOCK_CTRL).set(slot_a, 0, 0, 1, libc::EIO, 0);
                got
            };
            let ar = abort(&mut wa.session.pager);
            {
                let got = service(&SG_LOCK_CTRL).reset();
                got
            };
            assert!(
                matches!(ar, Err(Error::Io)) && matches!(wa.session.pager.phase, Phase::Poisoned)
            );
            Ok(())
        }
    }
}

#[test]
fn guard_idle_recovery_of_a_pre_existing_non_empty_shm_still_requires_main_alone() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        fs::write("/idle.db", &test_bytes(&FIXTURE_WAL_DB))?;
        fs::write("/idle.db-wal", &test_bytes(&FIXTURE_WAL))?;
        let stale = published_three();
        fs::write("/idle.db-shm", &test_bytes(&stale))?;
        assert_eq!(fs::stat("/idle.db-shm")?.len, 32768);
        {
            let peer = fs::open("/idle.db", OpenHow::Read)?;
            let _peer_guard = Scoped::new(peer, close_quiet);
            assert!(guard_try_slot(
                peer.raw,
                FlockMode::RangeShared {
                    start: GUARD_LOCK_START,
                    len: GUARD_LOCK_LEN
                }
            )?);
            assert!(
                (match 'try_18: {
                    let bad = match acquire("/idle.db", Access::Reader, "") {
                        Ok(v) => v,
                        Err(e) => break 'try_18 Err(e),
                    };
                    Pager::close(bad);
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Busy),
                })
            );
            assert!(
                (match 'try_19: {
                    let bad = match acquire("/idle.db", Access::SharedWriter, "/") {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    };
                    Pager::close(bad);
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Busy),
                })
            );
            // Direct idle attach_index with shm_needs_sole_owner == .None resets guard to .Watch and releases SHM locks.
            let p = opening_pager("/idle.db", Access::Reader, "")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let main_ref = test_slot("/idle.db")?;
            assert!(guard_try_slot(
                main_ref.raw,
                FlockMode::RangeShared {
                    start: GUARD_LOCK_START,
                    len: GUARD_LOCK_LEN
                }
            )?);
            p.files.main = Some(main_ref);
            let st = fs::stat("/idle.db-shm")?;
            p.lease.guard = guard_pin_shm(&mut p.files, st, Access::Reader)?;
            assert!(
                matches!(p.lease.guard, Guard::IdleLocked)
                    && matches!(p.shm_needs_sole_owner, None)
            );
            assert!(matches!(attach_index(p), Err(Error::Busy)));
            assert!(matches!(p.lease.guard, Guard::Watch));
            assert!(sg_peer_can_share("/idle.db-shm", 0)?);
        }
        let ok = acquire("/idle.db", Access::Reader, "")?;
        let mut ok_scope = Scoped::new(ok, Pager::close);
        let ok = &mut *ok_scope;
        assert!(
            matches!(ok.lease.guard, Guard::Live(_))
                && ok.files.recovered
                && matches!(ok.shm_needs_sole_owner, None)
        );
        Ok(())
    }
}

#[test]
fn guard_reset_index_for_generation_poisons_pager_and_clears_wal_token_on_mid_reset_write_failure()
-> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    for &cut in [1u64, 2u64].iter() {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                let _ = write_test_script(
                    "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(x); INSERT INTO t VALUES(1)",
                )?;
                let db = Database::open_writer("/db", "/")?;
                let mut db_scope = Scoped::new(db, Database::close);
                let db = &mut *db_scope;
                let _ = db.exec("INSERT INTO t VALUES(2)")?;
                assert!(
                    matches!(db.session.pager.lease.access, Access::SharedWriter)
                        && matches!(db.session.pager.lease.guard, Guard::Live(_))
                );
                assert!(
                    matches!(db.session.pager.wal_token, Some(_))
                        && !matches!(db.session.pager.phase, Phase::Poisoned)
                );
                {
                    let got = disk::faults(SimFsFaults {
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
                let res = reset_index_for_generation(&mut db.session.pager);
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
                assert!(matches!(res, Err(Error::Io)));
                assert!(matches!(db.session.pager.phase, Phase::Poisoned));
                assert!(matches!(db.session.pager.wal_token, None));
            }
        }
    }
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(x); INSERT INTO t VALUES(1)",
        )?;
        let db = Database::open_writer("/db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("INSERT INTO t VALUES(2)")?;
        let Some(before) = db.session.pager.wal_token else {
            return Err(Error::Corrupt.into());
        };
        reset_index_for_generation(&mut db.session.pager)?;
        assert!(
            matches!(db.session.pager.phase, Phase::Snapshot) && !db.session.pager.read_lock_held
        );
        let Some(after) = db.session.pager.wal_token else {
            return Err(Error::Corrupt.into());
        };
        assert!(after.end == 0 && after.change == before.change.wrapping_add(1));
        Ok(())
    }
}

pub fn published_zero() -> Bytes {
    let mut one = Bytes::with_capacity(48);
    write_wal_index_hdr(1, false, 0, EMPTY_FRONTIER, 0, 0, &mut one);
    let mut hdr = Bytes::new();
    hdr.extend_from_slice(&one);
    hdr.extend_from_slice(&one);
    hdr.resize(104, 0);
    hdr.resize(120, 255);
    hdr.resize(32768, 0);
    hdr
}

#[test]
fn guard_pin_live_ignores_out_of_range_areadmark_slots_past_mxframe_and_respects_locked_slots()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Unlocked stale marks (> mxFrame) are ignored during matching and overwritten on claim.
        let mut b = published_three();
        store_u32_le(&mut b, GUARD_SHM_MARKS + 4, 4);
        store_u32_le(&mut b, GUARD_SHM_MARKS + 8, 0xffff);
        store_u32_le(&mut b, GUARD_SHM_MARKS + 12, 0xffff_fffe);
        store_u32_le(&mut b, GUARD_SHM_MARKS + 16, GUARD_MARK_UNUSED);
        fs::write("/stale-all", &test_bytes(&b))?;
        {
            let fd = fs::open("/stale-all", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            let pin = pin_live(fd, IndexRights::ReadWrite, &None)?;
            assert!(pin.slot == ReadSlot::Positive(1, 3) && pin.published.end == 3);
            let after = fs::read("/stale-all")?;
            assert_eq!(le32(&after, GUARD_SHM_MARKS + 4)?, 3);
            assert_eq!(le32(&after, GUARD_SHM_MARKS + 8)?, 0xffff);
            fs::lock(
                fd,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1,
                },
            )?;
        }
        // Read-only pin skips out-of-range slot 1: fails Busy when no valid match exists,
        // and shares a valid matching slot when one exists.
        let mut ro_miss = published_three();
        store_u32_le(&mut ro_miss, GUARD_SHM_MARKS + 4, 0xffff);
        fs::write("/stale-ro-miss", &test_bytes(&ro_miss))?;
        {
            let fd = fs::open("/stale-ro-miss", OpenHow::Read)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            assert!(matches!(
                pin_live(fd, IndexRights::ReadOnly, &None),
                Err(Error::Busy)
            ));
        }
        store_u32_le(&mut ro_miss, GUARD_SHM_MARKS + 8, 3);
        fs::write("/stale-ro-hit", &test_bytes(&ro_miss))?;
        {
            let fd = fs::open("/stale-ro-hit", OpenHow::Read)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            let pin = pin_live(fd, IndexRights::ReadOnly, &None)?;
            assert!(pin.slot == ReadSlot::Positive(2, 3) && pin.published.end == 3);
        }
        // Locked slot 1 with a stale mark (> mxFrame) is left untouched while slot 2 is claimed.
        let mut locked_one = published_three();
        store_u32_le(&mut locked_one, GUARD_SHM_MARKS + 4, 0xffff);
        store_u32_le(&mut locked_one, GUARD_SHM_MARKS + 8, 0xffff);
        fs::write("/stale-locked1", &test_bytes(&locked_one))?;
        {
            let peer = fs::open("/stale-locked1", OpenHow::ReadWrite)?;
            let _peer_guard = Scoped::new(peer, close_quiet);
            assert!(guard_try_lock(
                peer,
                FlockMode::RangeShared {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1
                }
            )?);
            let fd = fs::open("/stale-locked1", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            let pin = pin_live(fd, IndexRights::ReadWrite, &None)?;
            assert!(pin.slot == ReadSlot::Positive(2, 3) && pin.published.end == 3);
            let after = fs::read("/stale-locked1")?;
            assert_eq!(le32(&after, GUARD_SHM_MARKS + 4)?, 0xffff);
            assert_eq!(le32(&after, GUARD_SHM_MARKS + 8)?, 3);
            fs::lock(
                fd,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + 2,
                    len: 1,
                },
            )?;
        }
        // When all four positive slots are locked, stale slots (> mxFrame) are ignored:
        // a valid older mark (<= mxFrame) is shared, while all-stale locked slots stay Busy.
        let mut all_locked = published_three();
        store_u32_le(&mut all_locked, GUARD_SHM_MARKS + 4, 0xffff);
        store_u32_le(&mut all_locked, GUARD_SHM_MARKS + 8, 2);
        store_u32_le(&mut all_locked, GUARD_SHM_MARKS + 12, 4);
        store_u32_le(&mut all_locked, GUARD_SHM_MARKS + 16, GUARD_MARK_UNUSED);
        fs::write("/stale-all-locked", &test_bytes(&all_locked))?;
        {
            let peer = fs::open("/stale-all-locked", OpenHow::ReadWrite)?;
            let _peer_guard = Scoped::new(peer, close_quiet);
            assert!(guard_try_lock(
                peer,
                FlockMode::RangeShared {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 4
                }
            )?);
            let fd = fs::open("/stale-all-locked", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            let pin = pin_live(fd, IndexRights::ReadWrite, &None)?;
            assert!(pin.slot == ReadSlot::Positive(2, 2) && pin.published.end == 3);
            fs::lock(
                fd,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + 2,
                    len: 1,
                },
            )?;
            // Replacing slot 2 with an out-of-range mark leaves no usable slot while all are locked.
            guard_write_u32(peer, GUARD_SHM_MARKS + 8, 5)?;
            assert!(matches!(
                pin_live(fd, IndexRights::ReadWrite, &None),
                Err(Error::Busy)
            ));
        }
        // mxFrame == 0 pins slot 0 even when aReadMark[1..4] hold values past 0.
        let mut zero = published_zero();
        store_u32_le(&mut zero, GUARD_SHM_MARKS + 4, 0xffff);
        store_u32_le(&mut zero, GUARD_SHM_MARKS + 8, 1);
        fs::write("/stale-zero", &test_bytes(&zero))?;
        {
            let fd = fs::open("/stale-zero", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            let pin = pin_live(fd, IndexRights::ReadWrite, &None)?;
            assert!(pin.slot == ReadSlot::Zero && pin.published.end == 0);
            let after = fs::read("/stale-zero")?;
            assert_eq!(le32(&after, GUARD_SHM_MARKS + 4)?, 0xffff);
            fs::lock(
                fd,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK,
                    len: 1,
                },
            )?;
            Ok(())
        }
    }
}

#[test]
fn guard_wal_read_write_and_checkpoint_recover_from_areadmark_past_mxframe() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        let path = "/stale-wal.db";
        let keeper = Database::open_writer(path, "/")?;
        let mut keeper_scope = Scoped::new(keeper, Database::close);
        let keeper = &mut *keeper_scope;
        let _ = keeper.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")?;
        let _ = keeper.exec("CREATE TABLE t(n INT); INSERT INTO t VALUES(1), (2)")?;
        release_read_lock(&mut keeper.session.pager);
        let shm_path = Str::from(format!("{path}-shm"));
        let mx1 = le32(&fs::read(&shm_path)?, 16)?;
        assert!(mx1 >= 2);
        // Poke aReadMark[1] past mxFrame while keeper keeps the -shm live.
        {
            let raw_shm = fs::open(&shm_path, OpenHow::ReadWrite)?;
            let _raw_shm_guard = Scoped::new(raw_shm, close_quiet);
            guard_write_u32(raw_shm, GUARD_SHM_MARKS + 4, 0xffff)?;
        }
        // A reader succeeds instead of returning Busy and overwrites slot 1 with mxFrame.
        {
            let reader = Database::open(path)?;
            let mut reader_scope = Scoped::new(reader, Database::close);
            let reader = &mut *reader_scope;
            assert_eq!(wr_int(reader, "SELECT count(*) FROM t")?, 2);
        }
        assert_eq!(le32(&fs::read(&shm_path)?, GUARD_SHM_MARKS + 4)?, mx1);
        // Poke aReadMark[1] past mxFrame again; a writer succeeds and commits a new frame.
        {
            let raw_shm = fs::open(&shm_path, OpenHow::ReadWrite)?;
            let _raw_shm_guard = Scoped::new(raw_shm, close_quiet);
            guard_write_u32(raw_shm, GUARD_SHM_MARKS + 4, 0xffff)?;
        }
        let _ = keeper.exec("INSERT INTO t VALUES(3)")?;
        assert_eq!(wr_int(keeper, "SELECT count(*) FROM t")?, 3);
        release_read_lock(&mut keeper.session.pager);
        // With a stale slot (> mxFrame) and an active reader holding an older mark on another
        // slot, PASSIVE checkpoint leaves the stale slot untouched yet respects the reader.
        let mut mx_after = 0u32;
        {
            let holder = Database::open(path)?;
            let mut holder_scope = Scoped::new(holder, Database::close);
            let holder = &mut *holder_scope;
            let _ = holder.exec("BEGIN")?;
            assert_eq!(wr_int(holder, "SELECT count(*) FROM t")?, 3);
            let _ = keeper.exec("INSERT INTO t VALUES(4)")?;
            release_read_lock(&mut keeper.session.pager);
            mx_after = le32(&fs::read(&shm_path)?, 16)?;
            assert!(mx_after > mx1);
            let Guard::Live(hpin) = holder.session.pager.lease.guard else {
                return Err(Error::Busy.into());
            };
            let ReadSlot::Positive(hslot, hmark) = hpin.slot else {
                return Err(Error::Busy.into());
            };
            assert!(hmark < mx_after);
            let stale_slot: u64 = if hslot == 1 { 2 } else { 1 };
            let stale_off = GUARD_SHM_MARKS + stale_slot * 4;
            {
                let raw_shm = fs::open(&shm_path, OpenHow::ReadWrite)?;
                let _raw_shm_guard = Scoped::new(raw_shm, close_quiet);
                guard_write_u32(raw_shm, stale_off, 0xffff)?;
            }
            let p_res = checkpoint(&mut keeper.session.pager, Checkpoint::Passive)?;
            assert_eq!(p_res.log, mx_after as u64 as i64);
            assert_eq!(p_res.installed, hmark as u64 as i64);
            assert_eq!(le32(&fs::read(&shm_path)?, stale_off)?, 0xffff);
        }
        // Once the active reader closes, FULL checkpoint leaves a stale mark untouched and
        // finishes backfilling.
        {
            let raw_shm = fs::open(&shm_path, OpenHow::ReadWrite)?;
            let _raw_shm_guard = Scoped::new(raw_shm, close_quiet);
            guard_write_u32(raw_shm, GUARD_SHM_MARKS + 4, 0xffff)?;
        }
        let f_res = checkpoint(&mut keeper.session.pager, Checkpoint::Full)?;
        assert!(f_res.log == mx_after as u64 as i64 && f_res.installed == f_res.log);
        assert_eq!(le32(&fs::read(&shm_path)?, GUARD_SHM_MARKS + 4)?, 0xffff);
        // Commit another frame so PASSIVE advances backfill past a locked stale slot
        // (> mxFrame): FULL still fails Busy on the read lock, while PASSIVE skips it and
        // completes backfill without rewriting the slot.
        let _ = keeper.exec("PRAGMA user_version = 1")?;
        release_read_lock(&mut keeper.session.pager);
        let before_locked = fs::read(&shm_path)?;
        let mx_locked = le32(&before_locked, 16)?;
        let bf_locked = le32(&before_locked, GUARD_SHM_BACKFILL)?;
        assert!(mx_locked > 0 && bf_locked < mx_locked);
        {
            let peer = fs::open(&shm_path, OpenHow::ReadWrite)?;
            let _peer_guard = Scoped::new(peer, close_quiet);
            assert!(guard_try_lock(
                peer,
                FlockMode::RangeShared {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1
                }
            )?);
            guard_write_u32(peer, GUARD_SHM_MARKS + 4, 0xffff)?;
            assert!(matches!(
                checkpoint(&mut keeper.session.pager, Checkpoint::Full),
                Err(Error::Busy)
            ));
            assert_eq!(le32(&fs::read(&shm_path)?, GUARD_SHM_MARKS + 4)?, 0xffff);
            let lp_res = checkpoint(&mut keeper.session.pager, Checkpoint::Passive)?;
            assert!(lp_res.log == mx_locked as u64 as i64 && lp_res.installed == lp_res.log);
            assert_eq!(le32(&fs::read(&shm_path)?, GUARD_SHM_MARKS + 4)?, 0xffff);
            fs::lock(
                peer,
                FlockMode::RangeUnlock {
                    start: GUARD_WAL_READ_LOCK + 1,
                    len: 1,
                },
            )?;
        }
        // TRUNCATE resets mxFrame to 0 and clears aReadMark[1]; poking aReadMark[1] > 0 still
        // allows reads and writes.
        let t_res = checkpoint(&mut keeper.session.pager, Checkpoint::Truncate)?;
        assert!(t_res.log == 0 && t_res.installed == 0);
        let after_trunc = fs::read(&shm_path)?;
        assert_eq!(le32(&after_trunc, 16)?, 0);
        assert_eq!(le32(&after_trunc, GUARD_SHM_MARKS + 4)?, GUARD_MARK_UNUSED);
        {
            let raw_shm = fs::open(&shm_path, OpenHow::ReadWrite)?;
            let _raw_shm_guard = Scoped::new(raw_shm, close_quiet);
            guard_write_u32(raw_shm, GUARD_SHM_MARKS + 4, 0xffff)?;
        }
        assert_eq!(wr_int(keeper, "SELECT count(*) FROM t")?, 4);
        let _ = keeper.exec("INSERT INTO t VALUES(5)")?;
        assert_eq!(wr_int(keeper, "SELECT count(*) FROM t")?, 5);
        Ok(())
    }
}

#[test]
fn guard_read_prefix_rejects_a_torn_header_through_read_only_and_read_write_mappings() -> TestResult
{
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-shm-torn")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = Str::from(format!("{dir}/index-shm"));
        let init = published_three();
        fs::write(&path, &test_bytes(&init))?;
        let fd = fs::open(&path, OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, close_quiet);
        let Some(id) = fs::stat_fd(fd)?.file_id() else {
            return Err(Error::Io.into());
        };
        let rw = SharedReadWriteMap::map(fd)?;
        assert!(rw.is_live());
        let rw_maps: Vec<ShmMap> = vec![ShmMap::ReadWrite { id, map: rw }];
        let mut rw_maps_scope = Scoped::new(rw_maps, drop_shm_maps);
        let rw_maps = &mut *rw_maps_scope;
        let ro = map_shm_ro(fd)?;
        assert!(true);
        let ro_maps: Vec<ShmMap> = vec![ShmMap::ReadOnly { id, map: ro }];
        let mut ro_maps_scope = Scoped::new(ro_maps, drop_shm_maps);
        let ro_maps = &mut *ro_maps_scope;
        let mut buf = Bytes::new();
        let idx_rw = guard_read_index(fd, rw_maps, &mut buf)?;
        assert_eq!(buf.len() as u64, GUARD_SHM_PREFIX);
        assert_eq!(idx_rw.published.end, 3);
        let idx_ro = guard_read_index(fd, ro_maps, &mut buf)?;
        assert_eq!(buf.len() as u64, GUARD_SHM_PREFIX);
        assert_eq!(idx_ro.published.end, 3);
        // Tear copy 2 (offset 48 + 8 = 56) while leaving copy 1 intact.
        assert_eq!(fs::write_at(fd, 56, &[9])?, 1);
        assert!(matches!(
            guard_read_prefix(fd, rw_maps, &mut buf),
            Err(Error::Busy)
        ));
        assert!(matches!(
            guard_read_prefix(fd, ro_maps, &mut buf),
            Err(Error::Busy)
        ));
        // Restore copy 2 and verify both mappings recover; then tear copy 1 (offset 8).
        assert_eq!(fs::write_at(fd, 56, &[7])?, 1);
        guard_read_prefix(fd, rw_maps, &mut buf)?;
        assert_eq!(buf.len() as u64, GUARD_SHM_PREFIX);
        guard_read_prefix(fd, ro_maps, &mut buf)?;
        assert_eq!(buf.len() as u64, GUARD_SHM_PREFIX);
        assert_eq!(fs::write_at(fd, 8, &[9])?, 1);
        assert!(matches!(
            guard_read_prefix(fd, rw_maps, &mut buf),
            Err(Error::Busy)
        ));
        assert!(matches!(
            guard_read_prefix(fd, ro_maps, &mut buf),
            Err(Error::Busy)
        ));
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SgShmRaceMode {
    Off,
    PopulateLive,
    PopulateOnReopen,
    PopulateBeforeRecoverLock,
    PopulateShortExclusive,
    FailReopen,
    FailTruncateCheckLockedRemove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SgFaultKind {
    Reopen,
    Truncate,
}

#[derive(Clone, Copy, Debug)]
pub struct SgRemoveLocks {
    pub shm_span: bool,
    pub main: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct SgShmRaceReport {
    pub peer_id: Option<FileId>,
    pub removed: bool,
    pub remove_locks: SgRemoveLocks,
    pub reopen_faults: u32,
    pub truncate_faults: u32,
}

#[derive(Debug)]
pub struct SgShmRaceState {
    pub mode: SgShmRaceMode,
    pub target: Str,
    pub main_path: Str,
    pub peer_raw: i32,
    pub peer_id: Option<FileId>,
    pub removed: bool,
    pub remove_locks: SgRemoveLocks,
    pub reopen_faults: u32,
    pub truncate_faults: u32,
    pub pending_rw: bool,
    pub pending_recover: bool,
}

pub trait SgShmRaceControl {
    fn arm(&self, mode: SgShmRaceMode, target: &str, main_path: &str);
    fn mode_for(&self, path: &str) -> SgShmRaceMode;
    fn target_paths(&self) -> (SgShmRaceMode, Str, Str);
    fn record_peer(&self, raw: i32, id: Option<FileId>) -> bool;
    fn arm_pending_rw(&self);
    fn take_pending_rw(&self, path: &str) -> SgShmRaceMode;
    fn arm_pending_recover(&self);
    fn take_pending_recover(&self) -> Option<Str>;
    fn record_fault(&self, kind: SgFaultKind);
    fn record_remove(&self, locks: SgRemoveLocks);
    fn snapshot(&self) -> SgShmRaceReport;
    fn take_peer_raw(&self) -> i32;
}
pub static SG_SHM_RACE_CONTROL: Service<dyn SgShmRaceControl> = Service::new();

pub struct SgShmRaceControlMemory {
    st: Rc<RefCell<SgShmRaceState>>,
}
impl SgShmRaceControlMemory {
    pub fn provide() -> Rc<Self> {
        let st = Rc::new(RefCell::new(SgShmRaceState {
            mode: SgShmRaceMode::Off,
            target: Str::new(),
            main_path: Str::new(),
            peer_raw: -1,
            peer_id: None,
            removed: false,
            remove_locks: SgRemoveLocks {
                shm_span: false,
                main: false,
            },
            reopen_faults: 0,
            truncate_faults: 0,
            pending_rw: false,
            pending_recover: false,
        }));
        Rc::new(Self { st })
    }
}
impl SgShmRaceControl for SgShmRaceControlMemory {
    fn arm(&self, mode: SgShmRaceMode, target: &str, main_path: &str) {
        (|s: &mut SgShmRaceState| -> () {
            assert!(s.peer_raw < 0);
            *s = SgShmRaceState {
                mode,
                target: target.to_text(),
                main_path: main_path.to_text(),
                peer_raw: -1,
                peer_id: None,
                removed: false,
                remove_locks: SgRemoveLocks {
                    shm_span: false,
                    main: false,
                },
                reopen_faults: 0,
                truncate_faults: 0,
                pending_rw: false,
                pending_recover: false,
            };
        })(&mut *self.st.borrow_mut());
    }
    fn mode_for(&self, path: &str) -> SgShmRaceMode {
        (|s: &mut SgShmRaceState| {
            if s.target == *path {
                s.mode
            } else {
                SgShmRaceMode::Off
            }
        })(&mut *self.st.borrow_mut())
    }
    fn target_paths(&self) -> (SgShmRaceMode, Str, Str) {
        (|s: &mut SgShmRaceState| (s.mode, s.target.to_text(), s.main_path.to_text()))(
            &mut *self.st.borrow_mut(),
        )
    }
    fn record_peer(&self, raw: i32, id: Option<FileId>) -> bool {
        (|s: &mut SgShmRaceState| -> bool {
            if s.peer_raw >= 0 {
                return false;
            }
            s.peer_raw = raw;
            s.peer_id = id;
            true
        })(&mut *self.st.borrow_mut())
    }
    fn arm_pending_rw(&self) {
        (|s: &mut SgShmRaceState| -> () {
            s.pending_rw = true;
        })(&mut *self.st.borrow_mut());
    }
    fn take_pending_rw(&self, path: &str) -> SgShmRaceMode {
        (|s: &mut SgShmRaceState| -> SgShmRaceMode {
            if s.pending_rw && s.target == *path {
                s.pending_rw = false;
                return s.mode;
            }
            SgShmRaceMode::Off
        })(&mut *self.st.borrow_mut())
    }
    fn arm_pending_recover(&self) {
        (|s: &mut SgShmRaceState| -> () {
            s.pending_recover = true;
        })(&mut *self.st.borrow_mut());
    }
    fn take_pending_recover(&self) -> Option<Str> {
        (|s: &mut SgShmRaceState| -> Option<Str> {
            if s.pending_recover && matches!(s.mode, SgShmRaceMode::PopulateBeforeRecoverLock) {
                s.pending_recover = false;
                return Some(s.target.to_text());
            }
            None
        })(&mut *self.st.borrow_mut())
    }
    fn record_fault(&self, kind: SgFaultKind) {
        (|s: &mut SgShmRaceState| match kind {
            SgFaultKind::Reopen => {
                s.reopen_faults += 1;
            }
            SgFaultKind::Truncate => {
                s.truncate_faults += 1;
            }
        })(&mut *self.st.borrow_mut());
    }
    fn record_remove(&self, locks: SgRemoveLocks) {
        (|s: &mut SgShmRaceState| -> () {
            s.removed = true;
            s.remove_locks = locks;
        })(&mut *self.st.borrow_mut());
    }
    fn snapshot(&self) -> SgShmRaceReport {
        (|s: &mut SgShmRaceState| SgShmRaceReport {
            peer_id: s.peer_id,
            removed: s.removed,
            remove_locks: s.remove_locks,
            reopen_faults: s.reopen_faults,
            truncate_faults: s.truncate_faults,
        })(&mut *self.st.borrow_mut())
    }
    fn take_peer_raw(&self) -> i32 {
        (|s: &mut SgShmRaceState| -> i32 {
            let raw = s.peer_raw;
            s.peer_raw = -1;
            raw
        })(&mut *self.st.borrow_mut())
    }
}

/// Register the first peer descriptor for an armed scenario, closing any
/// unexpected duplicate without overwriting the original peer identity.
pub fn sg_save_race_peer(peer: Fd, id: Option<FileId>) {
    let raw = peer.raw;
    if !{
        let got = service(&SG_SHM_RACE_CONTROL).record_peer(raw, id);
        got
    } {
        close_quiet(Fd { raw });
    }
}

/// Open `path` as a racing peer, write a full live index for `FIXTURE_WAL`,
/// and hold a shared DMS lock on the saved peer descriptor.
pub fn sg_populate_live_peer(path: &str) -> Result<(), IoError> {
    let peer = fs::open(path, OpenHow::ReadWrite)?;
    let result: Result<_, IoError> = (|| {
        let id = fs::stat_fd(peer)?.file_id();
        let index = published_three();
        fs::write_all(peer, &index)?;
        fs::lock(
            peer,
            FlockMode::RangeShared {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )?;
        sg_save_race_peer(peer, id);
        Ok(())
    })();
    if result.is_err() {
        close_quiet(peer);
    }
    result
}

/// True iff every byte in `[start, start + len)` rejects an independent shared
/// lock probe specifically due to lock contention (`Error.Busy`).
pub fn sg_range_is_excl_locked(fd: Fd, start: u64, len: u64) -> bool {
    for slot in start..(start + len) {
        match fs::lock(
            fd,
            FlockMode::RangeShared {
                start: slot,
                len: 1,
            },
        ) {
            Ok(_) => return false,
            Err(e) => {
                if !matches!(guard_lock_error(&e), Error::Busy) {
                    return false;
                }
            }
        }
    }
    true
}

pub fn shm_race_after_create_new(path: &str, fd: Fd) -> Result<Fd, IoError> {
    let result: Result<_, IoError> = (|| match {
        let got = service(&SG_SHM_RACE_CONTROL).mode_for(path);
        got
    } {
        SgShmRaceMode::Off | SgShmRaceMode::FailTruncateCheckLockedRemove => Ok(fd),
        SgShmRaceMode::PopulateLive => {
            sg_populate_live_peer(path)?;
            Ok(fd)
        }
        SgShmRaceMode::PopulateOnReopen => {
            {
                let got = service(&SG_SHM_RACE_CONTROL).arm_pending_rw();
                got
            };
            Ok(fd)
        }
        SgShmRaceMode::PopulateBeforeRecoverLock => {
            {
                let got = service(&SG_SHM_RACE_CONTROL).arm_pending_recover();
                got
            };
            Ok(fd)
        }
        SgShmRaceMode::PopulateShortExclusive => {
            let peer = fs::open(path, OpenHow::ReadWrite)?;
            let result: Result<_, IoError> = (|| {
                let id = fs::stat_fd(peer)?.file_id();
                fs::lock(
                    peer,
                    FlockMode::RangeExclusive {
                        start: GUARD_SQLITE_SHM_DMS,
                        len: 1,
                    },
                )?;
                fs::write_all(peer, &[1, 2, 3, 4])?;
                sg_save_race_peer(peer, id);
                Ok(fd)
            })();
            if result.is_err() {
                close_quiet(peer);
            }
            result
        }
        SgShmRaceMode::FailReopen => {
            let peer = fs::open(path, OpenHow::ReadWrite)?;
            let result: Result<_, IoError> = (|| {
                let id = fs::stat_fd(peer)?.file_id();
                fs::lock(
                    peer,
                    FlockMode::RangeShared {
                        start: GUARD_SQLITE_SHM_DMS,
                        len: 1,
                    },
                )?;
                sg_save_race_peer(peer, id);
                {
                    let got = service(&SG_SHM_RACE_CONTROL).arm_pending_rw();
                    got
                };
                Ok(fd)
            })();
            if result.is_err() {
                close_quiet(peer);
            }
            result
        }
    })();
    if result.is_err() {
        close_quiet(fd);
    }
    result
}

pub struct SgShmRaceFs {}
impl SgShmRaceFs {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self {})
    }
}
impl FsLayer for SgShmRaceFs {
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        if matches!(how, OpenHow::ReadWrite) {
            match {
                let got = service(&SG_SHM_RACE_CONTROL).take_pending_rw(path);
                got
            } {
                SgShmRaceMode::FailReopen => {
                    {
                        let got = service(&SG_SHM_RACE_CONTROL).record_fault(SgFaultKind::Reopen);
                        got
                    };
                    return Err(io_error(IoKind::Other(libc::EIO), path));
                }
                SgShmRaceMode::PopulateOnReopen => sg_populate_live_peer(path)?,
                SgShmRaceMode::Off
                | SgShmRaceMode::PopulateLive
                | SgShmRaceMode::PopulateBeforeRecoverLock
                | SgShmRaceMode::PopulateShortExclusive
                | SgShmRaceMode::FailTruncateCheckLockedRemove => {}
            }
        }
        let fd = fs::open(path, how)?;
        if !matches!(how, OpenHow::CreateNew) {
            return Ok(fd);
        }
        shm_race_after_create_new(path, fd)
    }
    fn open_mode_os(&self, path: &str, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        let fd = fs::open_mode_os(path, how, mode)?;
        if !matches!(how, OpenHow::CreateNew) {
            return Ok(fd);
        }
        shm_race_after_create_new(path, fd)
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        if let FlockMode::RangeExclusive { start, len } = how
            && start == GUARD_WAL_RECOVER_LOCK
            && len == 1
        {
            if let Some(shm_path) = {
                let got = service(&SG_SHM_RACE_CONTROL).take_pending_recover();
                got
            } {
                sg_populate_live_peer(&shm_path)?;
            }
        }
        fs::lock(fd, how)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        if len == 0 {
            let (mode, target, _) = {
                let got = service(&SG_SHM_RACE_CONTROL).target_paths();
                got
            };
            if matches!(mode, SgShmRaceMode::FailTruncateCheckLockedRemove) && fs::exists(&target)?
            {
                let got = fs::stat_fd(fd)?;
                let want = fs::stat(&target)?;
                if same_regular_file(got, want) {
                    {
                        let got = service(&SG_SHM_RACE_CONTROL).record_fault(SgFaultKind::Truncate);
                        got
                    };
                    return Err(io_error(IoKind::Other(libc::EIO), &target));
                }
            }
        }
        fs::truncate(fd, len)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        let (mode, target, main_path) = {
            let got = service(&SG_SHM_RACE_CONTROL).target_paths();
            got
        };
        if matches!(mode, SgShmRaceMode::FailTruncateCheckLockedRemove) && *path == target {
            let shm_probe = fs::open(path, OpenHow::ReadWrite)?;
            let _shm_probe_guard = Scoped::new(shm_probe, close_quiet);
            let shm_len = GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK + 1;
            let shm_span = sg_range_is_excl_locked(shm_probe, GUARD_WAL_WRITE_LOCK, shm_len);
            let main_probe = fs::open(&main_path, OpenHow::Read)?;
            let _main_probe_guard = Scoped::new(main_probe, close_quiet);
            let main = sg_range_is_excl_locked(main_probe, GUARD_LOCK_START, GUARD_LOCK_LEN);
            {
                let got =
                    service(&SG_SHM_RACE_CONTROL).record_remove(SgRemoveLocks { shm_span, main });
                got
            };
        }
        fs::remove(path)
    }
}

/// Close any peer descriptor saved by `SgShmRaceFs`.
pub fn sg_close_race_peer() {
    let raw = {
        let got = service(&SG_SHM_RACE_CONTROL).take_peer_raw();
        got
    };
    if raw >= 0 {
        close_quiet(Fd { raw });
    }
}

/// Outcome tag returned by `sg_classify_create_shm` for a `guard_create_shm` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SgShmOpenKind {
    Created,
    Adopted,
    Unavailable,
}

/// Call `guard_create_shm` under `mode`, close any opened descriptor, and
/// return its classification before DMS joining can alter ownership state.
pub fn sg_classify_create_shm(shm: &str, mode: SgShmRaceMode) -> Result<SgShmOpenKind, Error> {
    {
        let got = service(&SG_SHM_RACE_CONTROL).arm(mode, shm, "");
        got
    };
    let result: Result<_, Error> = (|| {
        let _layer_0 = provide_fs(SgShmRaceFs::provide());

        match guard_create_shm(shm, ShmCreate::Required, DEFAULT_FILE_MODE)? {
            ShmOpen::Created(file) => {
                let mut slot: Option<FileRef> = Some(file);
                close_slot(&mut slot);
                Ok(SgShmOpenKind::Created)
            }
            ShmOpen::Adopted(file) => {
                let mut slot: Option<FileRef> = Some(file);
                close_slot(&mut slot);
                Ok(SgShmOpenKind::Adopted)
            }
            ShmOpen::Unavailable => Ok(SgShmOpenKind::Unavailable),
        }
    })();
    sg_close_race_peer();
    result
}

/// Verify a reader joins a racing peer's live index at `mode` without unlinking
/// or claiming ownership of the `-shm` inode.
pub fn sg_assert_live_adoption(
    dir: &str,
    label: &str,
    mode: SgShmRaceMode,
) -> Result<(), AnyError> {
    let db = Str::from(format!("{dir}/{label}.db"));
    let shm = Str::from(format!("{db}-shm"));
    fs::write(&db, &test_bytes(&FIXTURE_WAL_DB))?;
    fs::write(&Str::from(format!("{db}-wal")), &test_bytes(&FIXTURE_WAL))?;
    {
        let got = service(&SG_SHM_RACE_CONTROL).arm(mode, &shm, &db);
        got
    };
    let result: Result<_, AnyError> = (|| {
        {
            let _layer_0 = provide_fs(SgShmRaceFs::provide());

            let p = acquire(&db, Access::Reader, "")?;
            let Guard::Live(pin) = p.lease.guard else {
                Pager::close(p);
                return Err(Error::Busy.into());
            };
            assert_eq!(pin.published.end, 3);
            assert!(!p.files.made_shm);
            assert!(!p.files.recovered);
            assert!(matches!(p.shm_needs_sole_owner, None));
            Pager::close(p);
        }
        let rep = {
            let got = service(&SG_SHM_RACE_CONTROL).snapshot();
            got
        };
        assert!(matches!(rep.peer_id, Some(_)));
        assert!(fs::exists(&shm)?);
        let st = fs::stat(&shm)?;
        assert!(st.file_id() == rep.peer_id);
        assert_eq!(st.len, GUARD_SHM_REGION);
        Ok(())
    })();
    sg_close_race_peer();
    result
}

#[test]
fn guard_create_shm_distinguishes_created_from_adopted_inodes() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _layer_2 = provide(&SG_SHM_RACE_CONTROL, SgShmRaceControlMemory::provide());

        let tmp = TempDir::with_prefix("bsq-shm-kind")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let fresh = Str::from(format!("{dir}/fresh-shm"));
        assert!(matches!(
            sg_classify_create_shm(&fresh, SgShmRaceMode::Off)?,
            SgShmOpenKind::Created
        ));
        assert!(matches!(
            sg_classify_create_shm(&fresh, SgShmRaceMode::Off)?,
            SgShmOpenKind::Adopted
        ));
        let on_create = Str::from(format!("{dir}/on-create-shm"));
        assert!(matches!(
            sg_classify_create_shm(&on_create, SgShmRaceMode::PopulateLive)?,
            SgShmOpenKind::Adopted
        ));
        assert!(matches!(
            {
                let got = service(&SG_SHM_RACE_CONTROL).snapshot();
                got
            }
            .peer_id,
            Some(_)
        ));
        let on_reopen = Str::from(format!("{dir}/on-reopen-shm"));
        assert!(matches!(
            sg_classify_create_shm(&on_reopen, SgShmRaceMode::PopulateOnReopen)?,
            SgShmOpenKind::Adopted
        ));
        assert!(matches!(
            {
                let got = service(&SG_SHM_RACE_CONTROL).snapshot();
                got
            }
            .peer_id,
            Some(_)
        ));
        let fail_reopen = Str::from(format!("{dir}/fail-reopen-shm"));
        assert!(matches!(
            sg_classify_create_shm(&fail_reopen, SgShmRaceMode::FailReopen),
            Err(Error::Io)
        ));
        let rep = {
            let got = service(&SG_SHM_RACE_CONTROL).snapshot();
            got
        };
        assert_eq!(rep.reopen_faults, 1);
        assert!(matches!(rep.peer_id, Some(_)));
        assert!(fs::stat(&fail_reopen)?.file_id() == rep.peer_id);
        Ok(())
    }
}

#[test]
fn guard_never_unlinks_a_newly_created_shm_adopted_by_a_racing_peer() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _layer_2 = provide(&SG_SHM_RACE_CONTROL, SgShmRaceControlMemory::provide());

        let tmp = TempDir::with_prefix("bsq-shm-race")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        // 1. Peer populates the freshly created -shm in each race window:
        //    before first stat, between first stat and reopen, and after reopen
        //    right before WAL_RECOVER_LOCK / DMS acquisition.
        sg_assert_live_adoption(dir, "live-create", SgShmRaceMode::PopulateLive)?;
        sg_assert_live_adoption(dir, "live-reopen", SgShmRaceMode::PopulateOnReopen)?;
        sg_assert_live_adoption(dir, "live-lock", SgShmRaceMode::PopulateBeforeRecoverLock)?;
        // 2. Peer holds exclusive DMS and a partial -shm right after CreateNew:
        //    acquire fails Busy and preserves the peer's inode and bytes.
        let short_db = Str::from(format!("{dir}/short.db"));
        let short_shm = Str::from(format!("{short_db}-shm"));
        fs::write(&short_db, &test_bytes(&FIXTURE_WAL_DB))?;
        fs::write(
            &Str::from(format!("{short_db}-wal")),
            &test_bytes(&FIXTURE_WAL),
        )?;
        {
            let got = service(&SG_SHM_RACE_CONTROL).arm(
                SgShmRaceMode::PopulateShortExclusive,
                &short_shm,
                &short_db,
            );
            got
        };
        let result: Result<_, AnyError> = (|| {
            {
                let _layer_0 = provide_fs(SgShmRaceFs::provide());

                let busy = match 'try_20: {
                    let p = match acquire(&short_db, Access::Reader, "") {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    };
                    Pager::close(p);
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Error::Busy) => true,
                    Err(e) => return Err(e.into()),
                };
                assert!(busy);
            }
            let short_rep = {
                let got = service(&SG_SHM_RACE_CONTROL).snapshot();
                got
            };
            assert!(matches!(short_rep.peer_id, Some(_)));
            assert!(fs::exists(&short_shm)?);
            assert!(fs::stat(&short_shm)?.file_id() == short_rep.peer_id);
            assert!(fs::read(&short_shm)? == vec![1, 2, 3, 4]);
            sg_close_race_peer();
            // 3. Reopen fails with EIO after CreateNew while a peer holds the empty -shm:
            //    acquire fails Io and leaves the peer's inode linked.
            let io_db = Str::from(format!("{dir}/io.db"));
            let io_shm = Str::from(format!("{io_db}-shm"));
            fs::write(&io_db, &test_bytes(&FIXTURE_WAL_DB))?;
            fs::write(
                &Str::from(format!("{io_db}-wal")),
                &test_bytes(&FIXTURE_WAL),
            )?;
            {
                let got =
                    service(&SG_SHM_RACE_CONTROL).arm(SgShmRaceMode::FailReopen, &io_shm, &io_db);
                got
            };
            {
                let _layer_0 = provide_fs(SgShmRaceFs::provide());

                let failed_io = match 'try_21: {
                    let p = match acquire(&io_db, Access::Reader, "") {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    };
                    Pager::close(p);
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Error::Io) => true,
                    Err(e) => return Err(e.into()),
                };
                assert!(failed_io);
            }
            let io_rep = {
                let got = service(&SG_SHM_RACE_CONTROL).snapshot();
                got
            };
            assert_eq!(io_rep.reopen_faults, 1);
            assert!(matches!(io_rep.peer_id, Some(_)));
            assert!(fs::exists(&io_shm)?);
            assert!(fs::stat(&io_shm)?.file_id() == io_rep.peer_id);
            sg_close_race_peer();
            Ok(())
        })();
        sg_close_race_peer();
        result
    }
}

#[test]
fn claim_wal_index_removes_a_failed_fresh_shm_only_while_holding_exclusive_locks() -> TestResult {
    if !shared_wal_supported() {
        return Ok(());
    }
    {
        let _layer_2 = provide(&SG_SHM_RACE_CONTROL, SgShmRaceControlMemory::provide());

        let tmp = TempDir::with_prefix("bsq-shm-claim")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let db_path = Str::from(format!("{dir}/c.db"));
        let shm_path = Str::from(format!("{db_path}-shm"));
        let db = Database::open_writer(&db_path, dir)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(x INT);")?;
        {
            let got = service(&SG_SHM_RACE_CONTROL).arm(
                SgShmRaceMode::FailTruncateCheckLockedRemove,
                &shm_path,
                &db_path,
            );
            got
        };
        {
            let _layer_0 = provide_fs(SgShmRaceFs::provide());

            assert!(matches!(
                db.exec("PRAGMA journal_mode=WAL;"),
                Err(Error::Io)
            ));
        }
        let rep = {
            let got = service(&SG_SHM_RACE_CONTROL).snapshot();
            got
        };
        assert_eq!(rep.truncate_faults, 1);
        assert!(rep.removed);
        assert!(rep.remove_locks.shm_span);
        assert!(rep.remove_locks.main);
        assert!(!fs::exists(&shm_path)?);
        Ok(())
    }
}
