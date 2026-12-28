use super::*;

// Durability, crash-recovery, and MVCC audit regressions.
/// A symbolic link at `link` naming `target`, made by the host's `ln -s`.
pub fn da_symlink(target: &str, link: &str) -> Result<(), IoError> {
    let mut cmd = command("ln");
    arg(&mut cmd, "-s");
    arg(&mut cmd, target);
    arg(&mut cmd, link);
    let out = run_status(&cmd)?;
    let ok = Exit::Code(0);
    if out.status != ok {
        return Err(io_error(IoKind::Invalid, "ln -s failed"));
    };
    Ok(())
}

/// The length of the file open as `raw`; a failed fstat is an error, never 0.
pub fn da_fd_len(raw: i32) -> Result<u64, Error> {
    match fd_io(raw, |fd| fs::stat_fd(fd)) {
        Ok(st) => Ok(st.len),
        Err(_) => Err(Error::Io),
    }
}

/// A checksum-valid 4096-byte WAL header carrying `version`.
pub fn da_wal_header(version: u32) -> Vec<u8> {
    let w = h_wal_header(4096, 7, 9);
    let mut b = w;
    store_u32_le(&mut b, 4, version.swap_bytes());
    let (c1, c2) = wal_cksum(&b[..24], 0, 0, false);
    store_u32_le(&mut b, 24, c1.swap_bytes());
    store_u32_le(&mut b, 28, c2.swap_bytes());
    b
}

#[test]
fn durability_audit_p0_1_a_torn_or_zeroed_unpinned_wal_header_recovers_as_zero_frames() -> TestResult
{
    {
        let _fs = MemRoot::new();

        // Zero-filled 32-byte header.
        fs::write("/wal", &test_bytes(&FIXTURE_WAL_DB))?;
        let zeros = vec![0; 32];
        fs::write("/wal-wal", &zeros)?;
        let mut z = open_test_log()?;
        assert!(wal_pages(&z) == 0 && page_count(&z) == 2);
        assert!(matches!(
            resolve(&mut z, pg(1), VisibilityAt::Current)?,
            PageSource::Main
        ));
        Pager::close(z);
        // A torn header over a whole committed log: its checksum no longer
        // matches, so every frame behind it is ignored rather than refused.
        let mut torn = test_bytes(&FIXTURE_WAL);
        torn[24] = (&torn)[24] ^ 1;
        fs::write("/wal-wal", &torn)?;
        let mut t = open_test_log()?;
        assert!(wal_pages(&t) == 0 && page_count(&t) == 2);
        assert!(matches!(
            resolve(&mut t, pg(2), VisibilityAt::Current)?,
            PageSource::Main
        ));
        Pager::close(t);
        // A checksum-valid header of an unknown version still fails closed.
        let version = da_wal_header(WAL_VERSION + 1);
        let (s1, s2) = wal_cksum(&(&version)[..24], 0, 0, false);
        assert!(be32(&version, 24)? == s1 && be32(&version, 28)? == s2);
        fs::write("/wal-wal", &version)?;
        assert!(
            (match 'try_1: {
                let p = match open_test_log() {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Pager::close(p);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Unsupported),
            })
        );
        // A checksum-valid header for a different page size is still Corrupt.
        fs::write("/wal-wal", &h_wal_header(512, 7, 9))?;
        assert!(
            (match 'try_2: {
                let p = match open_test_log() {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Pager::close(p);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        Ok(())
    }
}

#[test]
fn durability_audit_p1_1_dangling_symlink_and_racing_empty_journal_are_refused_by_o_excl()
-> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("da-journal")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let original = numbered_pages(12)?;
        let empty = Bytes::new();
        // A dangling symlink at the journal name must never be followed or created.
        let db1 = Str::from(format!("{dir}/db1"));
        lp_seed(&db1, &original)?;
        let mut p = lp_open(&db1, dir, 4)?;
        // Seal first: faulting pages rechecks the lease, which would refuse
        // the planted name before the journal is ever created.
        let touch1: Vec<u32> = vec![3];
        let batch1 = uj_seal_pages(&mut p, &touch1)?;
        let target = Str::from(format!("{dir}/gone"));
        let linked = da_symlink(&target, &Str::from(format!("{db1}-journal")));
        let armed1 = match linked {
            Ok(_) => arm_undo(&mut p, &batch1, SyncPolicy::Default),
            Err(e) => {
                abort_sealed(&mut p, batch1);
                Pager::close(p);
                return Err(e.into());
            }
        };
        abort_sealed(&mut p, batch1);
        Pager::close(p);
        match armed1 {
            Ok(_) => return Err(Error::Corrupt.into()),
            Err(e) => {
                assert!(matches!(e, Error::Busy));
            }
        }
        assert!(!lp_exists(&target)?);
        assert!(matches!(
            fs::stat(&Str::from(format!("{db1}-journal")))?.kind,
            FileKind::Symlink
        ));
        let main1 = lp_read(&db1)?;
        assert!(&main1 == &original);
        // A racing zero-byte foreign journal is never adopted or unlinked.
        let db2 = Str::from(format!("{dir}/db2"));
        lp_seed(&db2, &original)?;
        let mut q = lp_open(&db2, dir, 4)?;
        let touch2: Vec<u32> = vec![4];
        let batch2 = uj_seal_pages(&mut q, &touch2)?;
        let seeded = lp_seed(&Str::from(format!("{db2}-journal")), &empty);
        let armed2 = match seeded {
            Ok(_) => arm_undo(&mut q, &batch2, SyncPolicy::Default),
            Err(e) => {
                abort_sealed(&mut q, batch2);
                Pager::close(q);
                return Err(e.into());
            }
        };
        abort_sealed(&mut q, batch2);
        Pager::close(q);
        match armed2 {
            Ok(_) => return Err(Error::Corrupt.into()),
            Err(e) => {
                assert!(matches!(e, Error::Busy));
            }
        }
        let raced = lp_read(&Str::from(format!("{db2}-journal")))?;
        let main2 = lp_read(&db2)?;
        assert!(lp_exists(&Str::from(format!("{db2}-journal")))? && raced.is_empty());
        assert!(&main2 == &original);
        Ok(())
    }
}

#[test]
fn durability_audit_p1_2_check_lease_refuses_sidecars_appearing_after_an_absent_slot() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let main = numbered_pages(4)?;
        lp_seed("/db", &main)?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        check_lease(p)?;
        let empty = Bytes::new();
        for &path in ["/db-shm", "/db-wal", "/db-journal"].iter() {
            lp_seed(path, &empty)?;
            assert!(
                (match 'try_3: {
                    match check_lease(p) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Busy),
                })
            );
            fs::remove(path)?;
            check_lease(p)?;
        }
        Ok(())
    }
}

#[test]
fn a_sealed_dynamic_rollback_pager_checks_sidecars_even_without_a_main_lock() -> TestResult {
    {
        let _fs = MemRoot::new();

        let main = numbered_pages(4)?;
        lp_seed("/db", &main)?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let batch = uj_seal_pages(p, &[4])?;
        let result: Result<_, AnyError> = (|| {
            p.rollback_dynamic = true;
            p.main_lock = MainLock::None;
            assert!(is_rollback_dynamic(p));
            assert!(matches!(p.lease.guard, Guard::Private));
            assert!(matches!(p.phase, Phase::Sealed));
            assert!(matches!(p.main_lock, MainLock::None));
            check_lease(p)?;
            fs::write("/db-wal", &[42])?;
            assert!(matches!(check_lease(p), Err(Error::Busy)));
            Ok(())
        })();
        abort_sealed(p, batch);
        result
    }
}

#[test]
fn durability_audit_p1_2_an_absent_main_refuses_a_new_or_replaced_empty_sidecar() -> TestResult {
    {
        let _fs = MemRoot::new();

        let empty = Bytes::new();
        lp_seed("/new-journal", &empty)?;
        let p = acquire("/new", Access::Exclusive, "/")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(
            matches!(p.lease.guard, Guard::Absent)
                && matches!(p.files.journal, Some(_))
                && matches!(p.files.wal, None)
        );
        check_lease(p)?;
        // A new empty WAL name belongs to another creator.
        lp_seed("/new-wal", &empty)?;
        assert!(
            (match 'try_4: {
                match check_lease(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        fs::remove("/new-wal")?;
        check_lease(p)?;
        // The sampled empty journal replaced by a different empty file.
        lp_seed("/stage", &empty)?;
        fs::rename("/stage", "/new-journal")?;
        assert!(
            (match 'try_5: {
                match check_lease(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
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
fn durability_audit_p1_3_restore_hot_never_forges_proof_closed_for_an_unadmitted_pager()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = uj_hot_fixture()?;
        let mut p = lp_open("/db", "/", 4)?;
        p.proof = Proof::Needed;
        restore_hot(&mut p)?;
        assert!(
            matches!(p.proof, Proof::Needed)
                && !vs_proven(&p)
                && matches!(p.phase, Phase::Snapshot)
        );
        assert!(
            (match 'try_6: {
                match begin(&mut p, Transaction::Auto) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Transaction),
            })
        );
        Pager::close(p);
        let _ = uj_hot_fixture()?;
        let mut q = lp_open("/db", "/", 4)?;
        assert!(vs_proven(&q));
        restore_hot(&mut q)?;
        assert!(vs_proven(&q) && matches!(q.proof, Proof::Closed(..)));
        Pager::close(q);
        Ok(())
    }
}

#[test]
fn durability_audit_p1_4_change_mode_refuses_an_unadmitted_wal_pager_without_unlinking_sidecars()
-> TestResult {
    let tmp = TempDir::with_prefix("da-mode")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    ww_seed(dir)?;
    let index = vec![0; 32768];
    lp_seed(&Str::from(format!("{dir}/db-shm")), &index)?;
    ww_mark_index(&Str::from(format!("{dir}/db-shm")))?;
    let wal_before = lp_read(&Str::from(format!("{dir}/db-wal")))?;
    let main_before = lp_read(&Str::from(format!("{dir}/db")))?;
    let shm_before = lp_read(&Str::from(format!("{dir}/db-shm")))?;
    {
        let p = acquire(&Str::from(format!("{dir}/db")), Access::Exclusive, dir)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(matches!(p.proof, Proof::Needed) && matches!(p.lease.guard, Guard::IdleLocked));
        let mut cfg = Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        };
        let refused = match 'try_7: {
            let _ = match change_mode(p, MainMode::Rollback, &mut cfg) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Transaction),
        };
        assert!(refused);
        assert!(matches!(p.phase, Phase::Snapshot) && matches!(p.snap.base, Base::Wal(_)));
        assert!(
            lp_exists(&Str::from(format!("{dir}/db-wal")))?
                && lp_exists(&Str::from(format!("{dir}/db-shm")))?
        );
    }
    // Close before reading: Windows mandatorily locks -shm[120, 129).
    let wal_after = lp_read(&Str::from(format!("{dir}/db-wal")))?;
    let shm_after = lp_read(&Str::from(format!("{dir}/db-shm")))?;
    let main_after = lp_read(&Str::from(format!("{dir}/db")))?;
    assert!(&wal_after == &wal_before);
    assert!(&shm_after == &shm_before);
    assert!(&main_after == &main_before);
    Ok(())
}

#[test]
fn durability_audit_p1_4_a_retire_that_fails_after_unlinking_the_log_poisons_the_pager()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let _layer_1 = provide(&DA_FAULT_CTRL, DaFaultCtrlMem::provide());

        lp_seed("/db", &FIXTURE_WAL_DB)?;
        lp_seed("/db-wal", &FIXTURE_WAL)?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        // An idle stock index held under the exclusive lock, adopted after open.
        let index = vec![0; 32768];
        lp_seed("/db-shm", &index)?;
        p.files.shm = Some(test_slot("/db-shm")?);
        p.lease.guard = Guard::IdleLocked;
        let mut cfg = Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        };
        {
            let got = service(&DA_FAULT_CTRL).arm(DA_FAIL_SHM_REMOVE);
            got
        };
        let mut failed = false;
        {
            let _layer_0 = provide_fs(DaFaultFs::provide());

            failed = match 'try_8: {
                match change_mode(p, MainMode::Rollback, &mut cfg) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Io),
            };
        }
        assert!(
            failed
                && matches!(p.phase, Phase::Poisoned)
                && !{
                    let got = service(&DA_FAULT_CTRL).take(DA_FAIL_SHM_REMOVE, "/db-shm");
                    got
                }
        );
        // The log was unlinked; the index whose unlink failed is still named.
        assert!(!lp_exists("/db-wal")? && lp_exists("/db-shm")?);
        Ok(())
    }
}

/// lp_open with the directory cap set before the hot journal is scanned, so a
/// journal with more records than flat_keys opens in replay mode.
pub fn da_open_capped(path: &str, flat_keys: u32) -> Result<Pager, Error> {
    let mut p = opening_pager(path, Access::Exclusive, "/")?;
    let mut p = Scoped::new(p, Pager::close);
    p.files.main = Some(test_slot(path)?);
    p.files.journal = Some(test_slot(&Str::from(format!("{path}-journal")))?);
    p.lease.guard = Guard::Private;
    p.work.limits.flat_keys = flat_keys;
    finish_open(&mut p)?;
    limit_frames(&mut p, 4)?;
    p.proof = Proof::Closed(p.lease.id, p.snap.id);
    Ok(p.release())
}

/// Two stock segments over a four-page main: segment 1 lists page 2, segment 2
/// lists page 2 again (with different bytes) and page 3.
pub fn da_dup_journal(original: &[u8], second_page: &[u8]) -> Bytes {
    let mut j = uj_header(1, 11, 4, 512, 512);
    let r2 = uj_record(2, &original[512..1024], 11);
    j.extend_from_slice(&r2);
    while j.len() as u64 % 512 != 0 {
        j.push(0);
    }
    let h1 = uj_header(2, 2222, 4, 512, 512);
    j.extend_from_slice(&h1);
    let r2b = uj_record(2, second_page, 2222);
    let r3 = uj_record(3, &original[1024..1536], 2222);
    j.extend_from_slice(&r2b);
    j.extend_from_slice(&r3);
    while j.len() as u64 % 512 != 0 {
        j.push(0);
    }
    let tail = vec![0; 512];
    j.extend_from_slice(&tail);
    j
}

#[test]
fn durability_audit_p1_5_multi_segment_hot_journal_duplicate_page_restores_its_last_valid_record()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let original = lp_pages(512, 4)?;
        let mut damaged = original.clone();
        for i in 512u64..1536 {
            damaged[i as usize] = 0xee;
        }
        let mut second = test_bytes(&(&original)[512..1024]);
        second[8] = 0x99;
        let j = da_dup_journal(&original, &second);
        // Indexed directory mode.
        lp_seed("/db", &damaged)?;
        lp_seed("/db-journal", &j)?;
        let mut p = lp_open("/db", "/", 4)?;
        assert!(matches!(p.snap.base, Base::Recovered(_)));
        match p.snap.base {
            Base::Recovered(rec) => {
                assert!(matches!(rec.map, PageLookup::Indexed(_)));
            }
            _ => return Err(Error::Corrupt.into()),
        }
        assert!(lp_is(&mut p, 2, 8, b"\x99\x00\x00\x00")?);
        restore_hot(&mut p)?;
        let restored = lp_read("/db")?;
        assert!(&(&restored)[512..1024] == &second);
        assert!(&(&restored)[1024..1536] == &(&original)[1024..1536]);
        assert!(!lp_exists("/db-journal")?);
        Pager::close(p);
        // Replay directory mode: three records exceed a two-key cap.
        lp_seed("/db", &damaged)?;
        lp_seed("/db-journal", &j)?;
        let mut q = da_open_capped("/db", 2)?;
        match q.snap.base {
            Base::Recovered(rec) => {
                assert!(matches!(rec.map, PageLookup::Replay(_)));
            }
            _ => return Err(Error::Corrupt.into()),
        }
        assert!(lp_is(&mut q, 2, 8, b"\x99\x00\x00\x00")?);
        restore_hot(&mut q)?;
        let replayed = lp_read("/db")?;
        assert!(&(&replayed)[512..1024] == &second);
        assert!(&(&replayed)[1024..1536] == &(&original)[1024..1536]);
        assert!(!lp_exists("/db-journal")?);
        Pager::close(q);
        Ok(())
    }
}

#[test]
fn durability_audit_p2_1_build_index_maps_only_the_final_extent_of_the_committed_log() -> TestResult
{
    let data = vec![0; 512];
    let mut w = h_wal_header(512, 7, 9);
    let h = parse_wal_header(&w)?;
    let (c1, c2) = h_wal_frame(&mut w, 4, 0, &data, 7, 9, h.cksum1, h.cksum2);
    let (c3, c4) = h_wal_frame(&mut w, 2, 0, &data, 7, 9, c1, c2);
    let (c5, c6) = h_wal_frame(&mut w, 1, 4, &data, 7, 9, c3, c4);
    let (c7, c8) = h_wal_frame(&mut w, 3, 0, &data, 7, 9, c5, c6);
    let (c9, c10) = h_wal_frame(&mut w, 1, 2, &data, 7, 9, c7, c8);
    let mut frames = SecureMap::with_key(default_hash_key());
    let mut info = WalInfo {
        page_size: 0,
        frames: 0,
        last_db_size: 0,
        valid: false,
    };
    assert!(build_index(&w, 512, &mut frames, &mut info)?);
    assert!(info.valid && info.frames == 5 && info.last_db_size == 2);
    assert_eq!(frames.len(), 2);
    assert!(frames.get_cloned(&1) == Some(5) && frames.get_cloned(&2) == Some(2));
    assert!(frames.get_cloned(&3) == None && frames.get_cloned(&4) == None);
    // Regrowing to 4 pages without new frames for 3 and 4 maps their newest
    // committed frames again, exactly as wal_directory reads the final extent.
    let _ = h_wal_frame(&mut w, 2, 4, &data, 7, 9, c9, c10);
    assert!(build_index(&w, 512, &mut frames, &mut info)?);
    assert!(info.frames == 6 && info.last_db_size == 4 && frames.len() == 4);
    assert!(frames.get_cloned(&1) == Some(5) && frames.get_cloned(&2) == Some(6));
    assert!(frames.get_cloned(&3) == Some(4) && frames.get_cloned(&4) == Some(1));
    Ok(())
}

#[test]
fn durability_audit_p2_2_parse_header_refuses_asymmetric_version_bytes() -> TestResult {
    let mut page = vec![0; 512];
    copy_bytes(&mut page, 0, &DB_MAGIC, 0, DB_MAGIC_LEN);
    page[16] = 0x02;
    page[17] = 0x00;
    page[18] = 1;
    page[19] = 2;
    page[21] = 64;
    page[22] = 32;
    page[23] = 32;
    assert!(
        (match 'try_9: {
            let _ = match parse_header(&page) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::InvalidHeader),
        })
    );
    page[18] = 2;
    page[19] = 1;
    assert!(
        (match 'try_10: {
            let _ = match parse_header(&page) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::InvalidHeader),
        })
    );
    page[18] = 1;
    page[19] = 1;
    assert_eq!(parse_header(&page)?.page_size, 512);
    page[18] = 2;
    page[19] = 2;
    assert_eq!(parse_header(&page)?.write_version, 2);
    Ok(())
}

#[test]
fn durability_audit_p2_4_clear_private_truncates_the_spilled_body_file() -> TestResult {
    let tmp = TempDir::with_prefix("da-bodies")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(30)?;
    fs::write(&Str::from(format!("{dir}/db")), &original)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    for n in 2u64..10 {
        let mut mark = vec![0; 4];
        store_u32_le(&mut mark, 0, ((n * 1111) as u32).swap_bytes());
        vt_put(p, n as u32, 8, &mark)?;
    }
    assert!(p.work.body_high > 0);
    let Some(body) = p.work.bodies else {
        return Err(Error::Io.into());
    };
    assert!(da_fd_len(body.write)? > 0);
    abort(p)?;
    assert_eq!(p.work.body_high, 0);
    let Some(after_body) = p.work.bodies else {
        return Err(Error::Io.into());
    };
    assert_eq!(da_fd_len(after_body.write)?, 0);
    Ok(())
}

/// Fail the next path stat.
pub const DA_FAIL_STAT: u8 = 1;

/// Fail the next unlink of a `-shm` name.
pub const DA_FAIL_SHM_REMOVE: u8 = 2;

pub trait DaFaultCtrl {
    fn arm(&self, mode: u8);
    fn take(&self, mode: u8, path: &str) -> bool;
}
pub static DA_FAULT_CTRL: Service<dyn DaFaultCtrl> = Service::new();

pub struct DaFaultCtrlMem {
    state: Rc<RefCell<u8>>,
}
impl DaFaultCtrlMem {
    pub fn provide() -> Rc<Self> {
        let state = Rc::new(RefCell::new(0));
        Rc::new(Self { state })
    }
}
impl DaFaultCtrl for DaFaultCtrlMem {
    fn arm(&self, mode: u8) {
        (|s: &mut u8| -> () {
            *s = mode;
        })(&mut *self.state.borrow_mut());
    }
    fn take(&self, mode: u8, path: &str) -> bool {
        (|s: &mut u8| {
            if *s == mode && (mode != DA_FAIL_SHM_REMOVE || path.ends_with("-shm")) {
                *s = 0;
                true
            } else {
                false
            }
        })(&mut *self.state.borrow_mut())
    }
}

pub struct DaFaultFs {}
impl DaFaultFs {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self {})
    }
}
impl FsLayer for DaFaultFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        fs::read(path)
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        fs::write(path, bytes)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        if {
            let got = service(&DA_FAULT_CTRL).take(DA_FAIL_STAT, path);
            got
        } {
            return Err(io_error(IoKind::Other(libc::EIO), path));
        }
        fs::stat(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        fs::stat_fd(fd)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        if {
            let got = service(&DA_FAULT_CTRL).take(DA_FAIL_SHM_REMOVE, path);
            got
        } {
            return Err(io_error(IoKind::Other(libc::EIO), path));
        }
        fs::remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        fs::rename(from, to)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        fs::exists(path)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        fs::make_dir_all(path)
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        fs::open(path, how)
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        fs::write_all(fd, bytes)
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        fs::sync(fd, how)
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        fs::lock(fd, how)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        fs::read_at(fd, at, len, into)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        fs::write_at(fd, at, bytes)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        fs::truncate(fd, len)
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        fs::temp_seed(leaf)
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        fs::close(fd)
    }
    fn open_mode_os(&self, path: &str, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        fs::open_mode_os(path, how, mode)
    }
    fn stat_follow_os(&self, path: &str) -> Result<Stat, IoError> {
        fs::stat_follow(path)
    }
    fn link_os(&self, from: &str, to: &str) -> Result<(), IoError> {
        fs::link_os(from, to)
    }
    fn sync_dir_os(&self, dir: &str) -> Result<(), IoError> {
        fs::sync_dir_os(dir)
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        map_shm_ro(fd)
    }
}

#[test]
fn durability_audit_p2_3_ws_unlinked_leaves_no_orphan_scratch_name_when_verification_fails()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let _layer_1 = provide(&DA_FAULT_CTRL, DaFaultCtrlMem::provide());

        let w = workspace_new(ScratchPolicy::Directory(Str::lit("/")));
        let mut w_scope = Scoped::new(w, close_workspace);
        let w = &mut *w_scope;
        {
            let got = service(&DA_FAULT_CTRL).arm(DA_FAIL_STAT);
            got
        };
        let mut failed = false;
        {
            let _layer_0 = provide_fs(DaFaultFs::provide());

            failed = match 'try_11: {
                match ensure_private(w, ScratchRole::Bodies) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Io),
            };
        }
        assert!(
            failed
                && !{
                    let got = service(&DA_FAULT_CTRL).take(DA_FAIL_STAT, "");
                    got
                }
        );
        assert_eq!(fs::list("/")?.len() as u64, 0);
        Ok(())
    }
}
