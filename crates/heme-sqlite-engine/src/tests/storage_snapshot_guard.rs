use super::*;

#[test]
fn guard_exclusive_writer_blocks_a_second_reader_and_release_permits_a_fresh_snapshot() -> TestResult
{
    let tmp = TempDir::with_prefix("w1-lock")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = format!("{dir}/plain.db");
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
    let path = format!("{dir}/w.db");
    fs::write(&path, &test_bytes(&FIXTURE_WAL_DB))?;
    fs::write(&format!("{path}-wal"), &test_bytes(&FIXTURE_WAL))?;
    // Alone, the maker removes the index it created when it closes.
    let solo = acquire(&path, Access::Reader, "")?;
    assert!(
        matches!(solo.lease.guard, Guard::Live(_))
            && solo.files.made_shm
            && fs::exists(&format!("{path}-shm"))?
    );
    Pager::close(solo);
    assert!(!fs::exists(&format!("{path}-shm"))?);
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
    assert!(fs::exists(&format!("{path}-shm"))?);
    Pager::close(second);
    assert!(fs::exists(&format!("{path}-shm"))?);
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
        let path = format!("{dir}/db");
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
        let shm_bytes = fs::read(&format!("{path}-shm"))?;
        for i in 0..96u64 {
            assert_eq!(shm_bytes[i as usize], 0);
        }
        let wal_len = fs::stat(&format!("{path}-wal"))?.len;
        let fd = fs::open(&format!("{path}-shm"), OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, close_quiet);
        fs::truncate(fd, 96)?;
        assert!(matches!(
            db.exec("INSERT INTO t VALUES(3, 30)"),
            Err(Error::Busy)
        ));
        assert_eq!(fs::stat(&format!("{path}-wal"))?.len, wal_len);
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
    let fd = Fd(shm.raw);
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
                peer.0,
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
        let shm_path = format!("{path}-shm");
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
        let path = format!("{dir}/index-shm");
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
        let ro = SharedReadMap::map(fd)?;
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
    pub target: String,
    pub main_path: String,
    pub peer_raw: i32,
    pub peer_id: Option<FileId>,
    pub removed: bool,
    pub remove_locks: SgRemoveLocks,
    pub reopen_faults: u32,
    pub truncate_faults: u32,
    pub pending_rw: bool,
    pub pending_recover: bool,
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

/// Outcome tag returned by `sg_classify_create_shm` for a `guard_create_shm` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SgShmOpenKind {
    Created,
    Adopted,
    Unavailable,
}
