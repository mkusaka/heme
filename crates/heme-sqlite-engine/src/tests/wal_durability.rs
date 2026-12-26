use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use; 1 helper adapted where marked.
// Main has (10,20). Commit one updates b, commit two updates a. Each
// transaction writes one leaf and a committing page one.
pub fn two_table_wal() -> Result<(Vec<u8>, Vec<u8>), AnyError> {
    let _ = write_test_script(
        "CREATE TABLE a(x); CREATE TABLE b(x); INSERT INTO a VALUES(10); INSERT INTO b VALUES(20); PRAGMA journal_mode=WAL; UPDATE b SET x=21; UPDATE a SET x=11",
    )?;
    Ok((fs::read("/db")?, fs::read("/db-wal")?))
}

#[test]
fn a_partial_main_page_needs_committed_coverage_of_every_missing_page_before_publishing_a_snapshot()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let (mut db, wal) = two_table_wal()?;
        db.truncate(4096 + 512);
        fs::write("/db", &db)?;
        // The last commit is torn: pages 1 and 3 count, but page 2 does not.
        fs::write("/db-wal", &wal[..wal.len() - 1].to_vec())?;
        assert!(
            (match 'try_1: {
                let _ = match write_test_script("PRAGMA page_count") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        assert!(
            (match 'try_2: {
                let _ = match write_test_script("PRAGMA wal_checkpoint(TRUNCATE)") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        assert_eq!(fs::stat("/db-wal")?.len, wal.len() as u64 - 1);
        fs::write("/db-wal", &wal)?;
        let query = "SELECT x FROM a; SELECT x FROM b";
        assert_eq!(&*write_test_script(query)?, "11\n21\n");
        assert_eq!(
            &*write_test_script("PRAGMA wal_checkpoint(TRUNCATE)")?,
            "0\t0\t0\n"
        );
        assert_eq!(fs::stat("/db")?.len, 3 * 4096);
        assert_eq!(&*write_test_script(query)?, "11\n21\n");
        let mut extra = fs::read("/db")?;
        extra.push(1);
        fs::write("/db", &extra)?;
        fs::write("/db-wal", &wal)?;
        assert_eq!(&*write_test_script(query)?, "11\n21\n");
        fs::write("/db-wal", &wal[..WAL_HEADER_LEN as usize].to_vec())?;
        assert!(
            (match 'try_3: {
                let _ = match write_test_script("PRAGMA page_count") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        fs::remove("/db-wal")?;
        assert!(
            (match 'try_4: {
                let _ = match write_test_script("PRAGMA page_count") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        Ok(())
    }
}

#[test]
fn a_partial_checkpoint_cannot_retire_a_log_that_contradicts_the_effective_page_one() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let (mut db, _) = two_table_wal()?;
        let mut wal = h_wal_header(4096, 7, 9);
        let h = parse_wal_header(&wal)?;
        let _ = h_wal_frame(
            &mut wal,
            3,
            3,
            &(&db)[8192..12288],
            7,
            9,
            h.cksum1,
            h.cksum2,
        );
        db.truncate(8192 + 512);
        fs::write("/db-wal", &wal)?;
        for &n in [2u32, 4].iter() {
            put_be32(&mut db, 28, n);
            fs::write("/db", &db)?;
            assert!(
                (match 'try_5: {
                    let _ = match write_test_script("PRAGMA wal_checkpoint(TRUNCATE)") {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Truncated),
                })
            );
            assert_eq!(fs::stat("/db-wal")?.len, wal.len() as u64);
        }
        db[92] = db[92] ^ 1;
        fs::write("/db", &db)?;
        assert_eq!(
            &*write_test_script("PRAGMA wal_checkpoint(TRUNCATE)")?,
            "0\t0\t0\n"
        );
        assert_eq!(&*write_test_script("SELECT x FROM b")?, "20\n");
        Ok(())
    }
}

#[test]
fn an_aligned_wal_overlay_proves_exact_tail_coverage_and_a_wal_mode_page_one() -> TestResult {
    {
        let _fs = MemRoot::new();

        let (db, _) = two_table_wal()?;
        for &missing in [true, false].iter() {
            let mut first = db[..4096].to_vec();
            if missing {
                fs::write("/db", &db[..8192].to_vec())?;
            } else {
                first[18] = 1;
                first[19] = 1;
                fs::write("/db", &db)?;
            }
            let mut w = h_wal_header(4096, 7, 9);
            let h = parse_wal_header(&w)?;
            let _ = h_wal_frame(&mut w, 1, 3, &first, 7, 9, h.cksum1, h.cksum2);
            fs::write("/db-wal", &w)?;
            assert!(
                (match 'try_6: {
                    let p = match Pager::open("/db") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Pager::close(p);
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Truncated),
                })
            );
        }
        Ok(())
    }
}

// Adapted helper (the test body stays verbatim): the frozen version opened
// the removed writer_state; the island's writer is write_session.
pub fn verify_generations() -> Result<(), AnyError> {
    let _ = two_table_wal()?;
    let w = h_wal_header(4096, 0xffff_ffff, 9);
    fs::write("/db-wal", &w)?;
    let mut old = parse_wal_header(&w)?;
    let sql = "UPDATE a SET x=x+1";
    let s = write_session("/db", "/")?;
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    let mut out = Output::memory();
    let result: Result<_, AnyError> = (|| {
        for &kind in ["", "RESTART", "RESTART", "TRUNCATE"].iter() {
            if kind != "" {
                let cp = format!("PRAGMA wal_checkpoint({kind})");
                let _ = execute_one(s, &cp, false, &mut out)?;
            }
            let _ = execute_one(s, sql, false, &mut out)?;
            let curr = fs::read("/db-wal")?;
            let now = parse_wal_header(&curr)?;
            assert_eq!(now.checkpoint_seq, old.checkpoint_seq.wrapping_add(1));
            assert_eq!(now.salt1, old.salt1.wrapping_add(1));
            old = now;
        }
        Ok(())
    })();
    out.release();
    result
}

#[test]
fn a_wal_generation_advances_on_a_pinned_log_even_with_a_deterministic_seed() -> TestResult {
    {
        let _fs = MemRoot::new();

        verify_generations()?;
        assert_eq!(
            &*write_test_script("SELECT x FROM a; SELECT x FROM b")?,
            "14\n20\n"
        );
        Ok(())
    }
}

#[test]
fn a_regular_file_cannot_stand_in_for_the_parent_directory() -> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    {
        let _fs = MemRoot::new();

        fs::write("/notdir", &[])?;
        assert!(
            (match 'try_7: {
                match sync_parent("/notdir/db") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Io),
            })
        );
        Ok(())
    }
}

#[test]
fn an_empty_checkpoint_reports_no_success_when_an_inherited_flush_fails() -> TestResult {
    let (db, w) = {
        let _fs = MemRoot::new();

        two_table_wal()?
    };
    let last: u64 = if target_os() as u8 == 2 { 4 } else { 5 };
    for cut in 3..(last + 1) {
        {
            let _layer_0 = provide(&DISK, SimDisk::provide());

            {
                let _layer_0 = provide(&FS, SimFsLayer::provide());

                fs::write("/db", &db)?;
                fs::write("/db-wal", &w[..32].to_vec())?;
                {
                    let got = service(&DISK).faults(SimFsFaults {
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
                let cp = "PRAGMA wal_checkpoint(FULL)";
                assert!(
                    (match 'try_8: {
                        let _ = match write_test_script(cp) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Io),
                    })
                );
                assert!(fs::stat("/out")?.len == 0 && fs::stat("/db-wal")?.len == 32);
                assert_eq!(&*write_test_script(cp)?, "0\t0\t0\n");
            }
        }
    }
    Ok(())
}

#[test]
fn a_failed_wal_drain_probe_leaves_delete_mode_and_any_existing_sidecar_intact() -> TestResult {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let db = {
        let _fs = MemRoot::new();

        let _ = write_test_script("CREATE TABLE t(x); INSERT INTO t VALUES(8)")?;
        fs::read("/db")?
    };
    for &pinned in [false, true].iter() {
        // Main, the exact WAL (including a transient empty probe), parent.
        for position in 1..4u64 {
            {
                let _layer_0 = provide(&DISK, SimDisk::provide());

                {
                    let _layer_0 = provide(&FS, SimFsLayer::provide());

                    fs::write("/db", &db)?;
                    if pinned {
                        fs::write("/db-wal", &[])?;
                    }
                    let seeds: u64 = if pinned { 2 } else { 1 };
                    {
                        let got = service(&DISK).faults(SimFsFaults {
                            eio_at: seeds + position,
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
                    assert!(
                        (match 'try_9: {
                            let _ = match write_test_script("PRAGMA journal_mode=WAL") {
                                Ok(v) => v,
                                Err(e) => break 'try_9 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(e) => matches!(e, Error::Io),
                        })
                    );
                    assert_eq!(fs::stat("/out")?.len, 0);
                    assert!(fs::read("/db")? == db);
                    assert!(fs::exists("/db-wal")? == pinned);
                    assert!(!fs::exists("/db-journal")?);
                    assert_eq!(
                        &*write_test_script("UPDATE t SET x=9 RETURNING x; PRAGMA journal_mode")?,
                        "9\ndelete\n"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn an_inherited_wal_without_a_commit_cannot_coexist_with_a_new_rollback_journal() -> TestResult {
    // One two-page transaction: its first frame is valid but commits nothing.
    let wal = {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE a(x); CREATE TABLE b(x); INSERT INTO a VALUES(10); INSERT INTO b VALUES(20); PRAGMA journal_mode=WAL; BEGIN; UPDATE b SET x=21; UPDATE a SET x=11; COMMIT",
        )?;
        fs::read("/db-wal")?
    };
    for &n in [
        17u64,
        WAL_HEADER_LEN,
        WAL_HEADER_LEN + WAL_FRAME_HEADER_LEN + 4096,
    ]
    .iter()
    {
        {
            let _fs = MemRoot::new();

            let _ = write_test_script("CREATE TABLE a(x); INSERT INTO a VALUES(10)")?;
            let before = fs::read("/db")?;
            let prefix = wal[..n as usize].to_vec();
            fs::write("/db-wal", &prefix)?;
            assert_eq!(&*write_test_script("SELECT x FROM a")?, "10\n");
            for &sql in [
                "UPDATE a SET x=12 WHERE rowid=1 RETURNING x",
                "PRAGMA journal_mode=WAL",
            ]
            .iter()
            {
                assert!(
                    (match 'try_10: {
                        let _ = match write_test_script(sql) {
                            Ok(v) => v,
                            Err(e) => break 'try_10 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(e) => matches!(e, Error::Corrupt),
                    })
                );
                assert_eq!(fs::stat("/out")?.len, 0);
                assert!(fs::read("/db")? == before && fs::read("/db-wal")? == prefix);
                assert!(!fs::exists("/db-journal")?);
            }
        }
    }
    Ok(())
}
