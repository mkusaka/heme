use super::*;

// Targeted tests for WAL commit changes:
// - 4-way Fibonacci-parallel wal_cksum equivalence across native/big-endian & lengths
// - Fresh-WAL NORMAL header-sync-before-parent-sync ordering and SimFs EIO retry
// - Multi-frame batch commit spanning > 64 frames (> 256 KiB)
// - EXCLUSIVE autocommit, rollback after EXCLUSIVE write, and EXCLUSIVE -> NORMAL handoff
// - Warm SharedWriter prev_hint validation and SHM read EIO propagation
pub fn w8_ref_cksum(data: &[u8], s1_in: u32, s2_in: u32, big: bool) -> (u32, u32) {
    let mut s1 = s1_in;
    let mut s2 = s2_in;
    let n8 = data.len() as u64 - (data.len() as u64 & 7);
    let mut i = 0u64;
    while i < n8 {
        let w = load_u64_le(data, i);
        let x0: u32 = if big {
            ((w & 0xffff_ffff) as u32).swap_bytes()
        } else {
            (w & 0xffff_ffff) as u32
        };
        let x1: u32 = if big {
            ((w >> 32) as u32).swap_bytes()
        } else {
            (w >> 32) as u32
        };
        s1 = s1.wrapping_add(x0).wrapping_add(s2);
        s2 = s2.wrapping_add(x1).wrapping_add(s1);
        i += 8;
    }
    (s1, s2)
}

#[test]
fn wal_cksum_matches_scalar_reference_across_4_kib_blocks_tails_and_non_zero_seeds() -> TestResult {
    let mut buf = Bytes::with_capacity(16400);
    let mut rng = Rng::seeded(0x1357_9bdf);
    for _ in 0..4100u64 {
        buf.extend_from_slice(&((rng.next_u64() >> 32u64) as u32).to_le_bytes());
    }
    let lengths: [u64; 12] = [0, 7, 8, 24, 40, 1024, 4095, 4096, 4120, 8192, 12288, 16384];
    let seeds: [(u32, u32); 3] = [
        (0, 0),
        (0xdead_beef, 0xcafe_babe),
        (0xffff_ffff, 0x8000_0001),
    ];
    for &n in lengths.iter() {
        let slice = &buf[..n as usize];
        for &pair in seeds.iter() {
            let (l1, l2) = wal_cksum(slice, pair.0, pair.1, false);
            let (rl1, rl2) = w8_ref_cksum(slice, pair.0, pair.1, false);
            assert!(l1 == rl1 && l2 == rl2);
            let (b1, b2) = wal_cksum(slice, pair.0, pair.1, true);
            let (rb1, rb2) = w8_ref_cksum(slice, pair.0, pair.1, true);
            assert!(b1 == rb1 && b2 == rb2);
        }
    }
    Ok(())
}

#[test]
fn wal_exclusive_autocommit_rollback_and_exclusive_normal_handoff_preserve_all_committed_rows()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8-excl")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec("PRAGMA page_size=4096; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(k INTEGER PRIMARY KEY, v INT)")?;
        assert!(wr_text(w, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        assert!(
            matches!(w.session.pager.lease.access, Access::Exclusive)
                && matches!(w.session.pager.lease.guard, Guard::IdleLocked)
        );
        let mut i = 1i64;
        while i <= 40 {
            let v = i * 10;
            let _ = w.exec(&format!("INSERT INTO t VALUES({i}, {v})"))?;
            i += 1;
        }
        assert!(wr_headers_zero(&path)?);
        assert!(matches!(w.session.pager.idle_append, Some(_)));
        // Rollback after an EXCLUSIVE write must drop uncommitted rows and keep prior rows.
        let _ = w.exec(
            "BEGIN; INSERT INTO t VALUES(999, -1); UPDATE t SET v = -99 WHERE k <= 5; ROLLBACK",
        )?;
        assert_eq!(wr_int(w, "SELECT count(*) FROM t")?, 40);
        assert_eq!(wr_int(w, "SELECT sum(v) FROM t")?, 8200);
        // Commit another row after rollback, then hand back to NORMAL.
        let _ = w.exec("INSERT INTO t VALUES(41, 410)")?;
        assert!(wr_headers_zero(&path)?);
        assert!(wr_text(w, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(!wr_headers_zero(&path)?);
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wr_int(r, "SELECT count(*) FROM t")?, 41);
        assert_eq!(wr_int(r, "SELECT sum(v) FROM t")?, 8610);
        assert!(wr_text(r, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn wal_multi_frame_batch_commit_past_64_frames_256_kib_writes_valid_wal_and_rebuilds_across_readers()
-> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8-batch")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec("PRAGMA page_size=4096; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE big(k INTEGER PRIMARY KEY, pad TEXT)")?;
        // Force a fresh WAL on the large commit (mirrors bench_v2 wal_upd10k/wal_del10k).
        let _ = w.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
        let mut pad_bytes = Bytes::with_capacity(3000);
        pad_bytes.resize(3000, 120);
        let _ = w.exec("BEGIN")?;
        let mut st = w.prepare("INSERT INTO big VALUES(?1, ?2)")?;
        let ins = 'try_1: {
            match st.bind(2, &OwnedVal::Text(own_bytes(&pad_bytes))) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let mut k = 1i64;
            while k <= 90 {
                match st.bind(1, &OwnedVal::Int(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                assert!(
                    (match st.step(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == StepResult::Done
                );
                match st.reset(w) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                k += 1;
            }
            Ok(true)
        };
        checked_finish(st, w)?;
        if let Err(e) = ins {
            return Err(e.into());
        }
        let _ = w.exec("COMMIT")?;
        let frames = wal_pages(&w.session.pager);
        assert!(frames > WW_BATCH_FRAMES);
        let wal_len = fs::stat(&format!("{path}-wal"))?.len;
        assert_eq!(wal_len, WAL_HEADER_LEN + frames * WW_STRIDE);
        assert!(wal_len > 262_144);
        let r = Database::open(&path)?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        assert_eq!(wr_int(r, "SELECT count(*) FROM big")?, 90);
        assert_eq!(wr_int(r, "SELECT sum(length(pad)) FROM big")?, 270_000);
        assert!(wr_text(r, "PRAGMA integrity_check", "ok")?);
        Ok(())
    }
}

#[test]
fn fresh_wal_under_normal_drains_header_before_parent_dir_and_before_frames() -> TestResult {
    {
        let _layer_0 = provide(&DISK, TraceDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            lp_seed("/db", &FIXTURE_BASIC)?;
            let mut p = lp_open("/db", "/", 8)?;
            let mut cfg = Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            };
            change_mode(&mut p, MainMode::Wal, &mut cfg)?;
            Pager::close(p);
            let q = lp_open("/db", "/", 8)?;
            let mut q_scope = Scoped::new(q, Pager::close);
            let q = &mut *q_scope;
            assert!(matches!(q.files.wal, None));
            let start = trace_lines()?.len() as u64;
            lp_commit(
                q,
                3,
                300,
                b"w8ok",
                Settings {
                    sync: SyncPolicy::Normal,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            let ev = lp_events(
                start,
                &["/db".to_string(), "/db-wal".to_string(), "/".to_string()],
            )?;
            let head = lp_first(&ev, "write /db-wal 0 ");
            let wal_sync = lp_first(&ev, "sync /db-wal");
            let dir_sync = lp_first(&ev, "sync /");
            let frame = lp_first(&ev, "write /db-wal 32 ");
            assert_eq!(lp_count(&ev, "sync /db"), 0);
            assert_eq!(lp_count(&ev, "sync /db-wal"), 1);
            assert_eq!(lp_count(&ev, "sync /"), 1);
            assert!(head < wal_sync && wal_sync < dir_sync && dir_sync < frame);
            Ok(())
        }
    }
}

#[test]
fn simfs_eio_during_fresh_normal_wal_generation_resets_handoff_and_drains_parent_on_retry()
-> TestResult {
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            lp_seed("/db", &FIXTURE_BASIC)?;
            let mut init = lp_open("/db", "/", 8)?;
            let mut cfg = Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            };
            change_mode(&mut init, MainMode::Wal, &mut cfg)?;
            Pager::close(init);
            let p = lp_open("/db", "/", 8)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert!(matches!(p.files.wal, None));
            adopt(p, LogUse::Keep)?;
            assert!(matches!(ww_log(p)?.handoff, Handoff::Adopted));
            let mut failed = false;
            for eio_at in 1u64..8 {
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
                    failed = true;
                    break;
                }
            }
            assert!(failed);
            assert!(matches!(ww_log(p)?.handoff, Handoff::Inherited));
            // Retry on the same handle must finish syncing both header and parent directory.
            begin_generation(p)?;
            assert!(matches!(ww_log(p)?.handoff, Handoff::Adopted));
            dr_crash_drop_all();
            assert_eq!(fs::stat("/db-wal")?.len, WAL_HEADER_LEN);
            Ok(())
        }
    }
}

#[test]
fn sample_published_mapped_and_validate_shm_frontier_propagate_eio_and_reject_torn_headers()
-> TestResult {
    {
        let _layer_0 = provide(&DISK, DrDisk::provide());

        {
            let _layer_0 = provide(&FS, SimFsLayer::provide());

            let db = Database::open_writer("/db", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(k INT); INSERT INTO t VALUES(1); INSERT INTO t VALUES(2)")?;
            let Some(pub0) = sample_published(&mut db.session.pager)? else {
                return Err(Error::Busy.into());
            };
            let none = no_shm_maps();
            let mut none_scope = Scoped::new(none, drop_shm_maps);
            let none = &mut *none_scope;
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
            assert!(matches!(
                sample_published(&mut db.session.pager),
                Err(Error::Io)
            ));
            {
                let arg_0 = dr_clear();
                let got = service(&DISK).faults(arg_0);
                got
            };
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
            assert!(matches!(
                sample_published_mapped(&mut db.session.pager, none),
                Err(Error::Io)
            ));
            {
                let arg_0 = dr_clear();
                let got = service(&DISK).faults(arg_0);
                got
            };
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
            let v = 'try_3: {
                match validate_shm_frontier(&mut db.session.pager, pub0.end, pub0.salt1, pub0.salt2)
                {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(true)
            };
            {
                let arg_0 = dr_clear();
                let got = service(&DISK).faults(arg_0);
                got
            };
            assert!(matches!(v, Err(Error::Io)));
            // Flip copy 1 byte 0: must yield .None / .Busy without throwing .Io or panicking.
            let mut shm = fs::read("/db-shm")?;
            shm[0] = shm[0] ^ 1;
            let fd = fs::open("/db-shm", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            let _ = fs::write_at(fd, 0, &(&shm)[..1])?;
            assert!(matches!(sample_published(&mut db.session.pager)?, None));
            assert!(matches!(
                sample_published_mapped(&mut db.session.pager, none)?,
                None
            ));
            let vb = 'try_4: {
                match validate_shm_frontier(&mut db.session.pager, pub0.end, pub0.salt1, pub0.salt2)
                {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(true)
            };
            assert!(matches!(vb, Err(Error::Busy)));
            Ok(())
        }
    }
}

#[test]
fn publish_index_frames_after_rejects_stale_prev_hint_mxframe_and_ichange() -> TestResult {
    if target_os() as u8 != 0 && target_os() as u8 != 1 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-w8-hint")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        wr_seed(&path, dir)?;
        let w = Database::open_writer(&path, dir)?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        assert!(wr_has_rw(&w.session.pager));
        let Some(pub0) = sample_published(&mut w.session.pager)? else {
            return Err(Error::Busy.into());
        };
        let log = ww_log(&w.session.pager)?;
        let Some(gen_) = log.generation else {
            return Err(Error::Corrupt.into());
        };
        let next = Frontier {
            frames: pub0.end + 1,
            pages: pub0.pages,
            sum: Pair {
                a: pub0.sum1,
                b: pub0.sum2,
            },
        };
        let mut bad_change = pub0;
        bad_change.change = pub0.change.wrapping_add(1);
        let r1 = publish_index_frames_after(
            &mut w.session.pager,
            pub0.end,
            gen_,
            next,
            &[2],
            Some(bad_change),
        );
        assert!(matches!(r1, Err(Error::Busy)));
        let mut bad_end = pub0;
        bad_end.end = pub0.end + 1;
        let r2 = publish_index_frames_after(
            &mut w.session.pager,
            pub0.end,
            gen_,
            next,
            &[2],
            Some(bad_end),
        );
        assert!(matches!(r2, Err(Error::Busy)));
        let Some(pub1) = sample_published(&mut w.session.pager)? else {
            return Err(Error::Busy.into());
        };
        assert!(pub1.end == pub0.end && pub1.change == pub0.change);
        Ok(())
    }
}
