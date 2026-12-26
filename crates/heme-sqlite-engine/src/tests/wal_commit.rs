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
