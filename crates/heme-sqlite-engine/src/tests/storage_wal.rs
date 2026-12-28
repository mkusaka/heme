use super::*;

pub fn empty_info() -> WalInfo {
    WalInfo {
        page_size: 0,
        frames: 0,
        last_db_size: 0,
        valid: false,
    }
}

#[test]
fn wal_header_and_checksum_respect_byte_order_complete_pairs_version_and_salt() -> TestResult {
    let data: &[u8] = b"\x00\x01\x02\x03\x04\x05\x06\x07\xff";
    let (a, b) = wal_cksum(data, 7, 9, true);
    assert!(a == 0x00010213 && b == 0x04060823);
    let h = parse_wal_header(&FIXTURE_WAL)?;
    assert!(h.page_size == 4096 && h.checkpoint_seq == 1 && !h.big_endian);
    assert!(h.salt1 == 0x162a3965 && h.salt2 == 0x06710ef2);
    assert!(h.cksum1 == 0x3b202d29 && h.cksum2 == 0xe61675d4);
    let mut broken = test_bytes(&FIXTURE_WAL[..32]);
    broken[16] ^= 1;
    assert!(
        (match 'try_1: {
            let _ = match parse_wal_header(&broken) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(
        (match 'try_2: {
            let _ = match parse_wal_header(&FIXTURE_WAL[..31]) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Truncated),
        })
    );
    Ok(())
}

#[test]
fn wal_newest_commit_wins_but_a_bad_middle_salt_changed_payload_or_torn_final_page_stops_the_chain()
-> TestResult {
    let mut index = SecureMap::with_key(default_hash_key());
    let mut info = empty_info();
    assert!(build_index(&FIXTURE_WAL, 4096, &mut index, &mut info)?);
    assert!(info.valid && info.frames == 3 && info.last_db_size == 2 && index.len() == 1);
    assert!(index.get_cloned(&2) == Some(3));
    assert!(build_index(
        &FIXTURE_WAL[..12391],
        4096,
        &mut index,
        &mut info
    )?);
    assert!(info.frames == 2 && index.get_cloned(&2) == Some(2));
    for &at in [4160u64, 4200].iter() {
        let mut log = test_bytes(&FIXTURE_WAL);
        log[at as usize] ^= 1;
        assert!(build_index(&log, 4096, &mut index, &mut info)?);
        assert!(info.frames == 1 && index.get_cloned(&2) == Some(1));
    }
    assert!(!build_index(
        &FIXTURE_WAL[..32],
        4096,
        &mut index,
        &mut info
    )?);
    assert!(!info.valid && info.frames == 0 && index.len() == 0);
    Ok(())
}

#[test]
fn wal_a_valid_uncommitted_suffix_advances_the_rolling_sum_without_mutating_the_committed_map()
-> TestResult {
    let mut log = test_bytes(&FIXTURE_WAL);
    // Replace frame three's dbSize with zero and independently recompute
    // its chain from 79135bf6:ce24b79e. It must validate, not disappear as torn.
    store_u32_le(&mut log, 8276, 0);
    store_u32_le(&mut log, 8288, 0xe1138dcf);
    store_u32_le(&mut log, 8292, 0x0c3ba7ab);
    let h = parse_wal_header(&log)?;
    let sum = Pair {
        a: h.cksum1,
        b: h.cksum2,
    };
    let mut r = Rolling {
        header: h,
        checked: 0,
        sum,
        committed: Frontier {
            frames: 0,
            pages: 0,
            sum,
        },
    };
    for i in 0u64..3 {
        let start = 32 + i * 4120;
        let Some(f) = check_frame(&mut r, &log[start as usize..(start + 4120) as usize])? else {
            return Err(Error::Corrupt.into());
        };
        assert!(f.page == pg(2));
    }
    assert!(r.checked == 3 && r.sum.a == 0xcf8d13e1 && r.sum.b == 0xaba73b0c);
    assert!(r.committed.frames == 2 && r.committed.pages == 2 && r.committed.sum.a == 0x79135bf6);
    let mut index = SecureMap::with_key(default_hash_key());
    let mut info = empty_info();
    assert!(build_index(&log, 4096, &mut index, &mut info)?);
    assert!(info.frames == 2 && index.get_cloned(&2) == Some(2));
    Ok(())
}

// Exercise the scanner on the actual pinned file descriptions. The
// synthetic private lease isolates the WAL leaf from stock lock sampling.
pub fn open_test_log() -> Result<Pager, Error> {
    let mut p = opening_pager("/wal", Access::Exclusive, "/")?;
    let mut p = Scoped::new(p, Pager::close);
    p.files.main = Some(test_slot("/wal")?);
    p.files.wal = Some(test_slot("/wal-wal")?);
    p.lease.guard = Guard::Private;
    finish_open(&mut p)?;
    limit_frames(&mut p, 4)?;
    Ok(p.release())
}

#[test]
fn wal_a_frame_supersedes_partial_main_and_stops_a_proof_window_before_the_override() -> TestResult
{
    {
        let _fs = MemRoot::new();

        fs::write("/wal", &test_bytes(&FIXTURE_WAL_DB[..4101]))?;
        fs::write("/wal-wal", &test_bytes(&FIXTURE_WAL))?;
        let p = open_test_log()?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(page_count(p) == 2 && wal_pages(p) == 3 && reachable_pages(p) == 2);
        let PageSource::Log(f) = resolve(p, pg(2), VisibilityAt::Committed)? else {
            return Err(Error::Corrupt.into());
        };
        assert_eq!(f.raw, 3);
        p.proof = Proof::Checking;
        let first = proof_page(p, pg(1))?;
        assert!(matches!(first, ProofPage::Window(..)) && p.io.read.len() == 4096);
        let second = proof_page(p, pg(2))?;
        assert!(proof_view(p, second)? == &FIXTURE_WAL[8296..12392]);
        assert!(p.pool.slabs.is_empty() && p.bytes_read == 8192);
        Ok(())
    }
}

#[test]
fn private_wal_writer_rejects_rewritten_frames_on_seek_and_read_ahead_misses_after_main_replacement()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/wal", &test_bytes(&FIXTURE_WAL_DB))?;
        fs::write("/wal-wal", &test_bytes(&FIXTURE_WAL))?;
        let p = open_test_log()?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
        begin(p, Transaction::Explicit)?;
        let tag = resolve_tag(p, pg(2), VisibilityAt::Current)?;
        assert!(
            matches!(tag.version, VersionKey::Wal(..)) && matches!(resident(&p.pool, tag), None)
        );
        // A new owner can reuse the same WAL file while our lock follows the old main.
        fs::rename("/wal", "/old")?;
        fs::write("/wal", &[])?;
        let wal = fs::open("/wal-wal", OpenHow::ReadWrite)?;
        let _wal_guard = Scoped::new(wal, close_quiet);
        write_exact(wal, stored_at(p, tag)?.offset, b"changed")?;
        assert!(matches!(
            fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek),
            Err(Error::Busy)
        ));
        p.pool.prior = ReadRun::Last(pg(1));
        assert!(matches!(
            fetch(p, pg(2), VisibilityAt::Current, ReadHint::Scan),
            Err(Error::Busy)
        ));
        fs::truncate(wal, 0)?;
        assert!(matches!(
            fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek),
            Err(Error::Busy)
        ));
        assert!(matches!(
            fetch(p, pg(2), VisibilityAt::Current, ReadHint::Scan),
            Err(Error::Busy)
        ));
        assert!(matches!(resident(&p.pool, tag), None) && matches!(p.io.proof_run, None));
        fs::remove("/wal")?;
        fs::rename("/old", "/wal")?;
        assert!(matches!(
            fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek),
            Err(Error::Truncated)
        ));
        Ok(())
    }
}

#[test]
fn wal_aligned_main_plus_one_distinct_old_page_override_cannot_cover_a_missing_third_page()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut main = test_bytes(&FIXTURE_WAL_DB);
        main[92] ^= 1;
        let mut log = test_bytes(&FIXTURE_WAL);
        // A checksum-valid commit of three pages with no frame for page 3.
        store_u32_le(&mut log, 8276, 0x03000000);
        store_u32_le(&mut log, 8288, 0xe1138d80);
        store_u32_le(&mut log, 8292, 0x0c3ba702);
        fs::write("/wal", &main)?;
        fs::write("/wal-wal", &log)?;
        assert!(
            (match 'try_3: {
                let p = match open_test_log() {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Pager::close(p);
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
fn wal_header_rejects_an_unknown_magic_an_unsupported_version_and_an_invalid_page_size()
-> TestResult {
    let mut magic = test_bytes(&FIXTURE_WAL[..32]);
    magic[3] = 0x80;
    assert!(
        (match 'try_4: {
            let _ = match parse_wal_header(&magic) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::InvalidHeader),
        })
    );
    let mut version = test_bytes(&FIXTURE_WAL[..32]);
    version[7] = 0x19;
    assert!(
        (match 'try_5: {
            let _ = match parse_wal_header(&version) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Unsupported),
        })
    );
    let mut shaped = test_bytes(&FIXTURE_WAL[..32]);
    shaped[8] = 0;
    shaped[9] = 0;
    shaped[10] = 3;
    shaped[11] = 0;
    assert!(
        (match 'try_6: {
            let _ = match parse_wal_header(&shaped) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::InvalidHeader),
        })
    );
    // A trailing partial pair is not part of the chain: 20 bytes prove what 16 do.
    let (a4, b4) = wal_cksum(&FIXTURE_WAL[..16], 0, 0, false);
    let (a5, b5) = wal_cksum(&FIXTURE_WAL[..20], 0, 0, false);
    let (c1, c2) = wal_cksum(&FIXTURE_WAL[..24], 0, 0, false);
    assert!(a4 == a5 && b4 == b5);
    assert!(c1 == 0x3b202d29 && c2 == 0xe61675d4);
    Ok(())
}

#[test]
fn wal_a_rejected_frame_never_advances_the_checked_chain_or_the_committed_frontier() -> TestResult {
    let mut log = test_bytes(&FIXTURE_WAL);
    let h = parse_wal_header(&log)?;
    let sum = Pair {
        a: h.cksum1,
        b: h.cksum2,
    };
    let mut r = Rolling {
        header: h,
        checked: 0,
        sum,
        committed: Frontier {
            frames: 0,
            pages: 0,
            sum,
        },
    };
    let Some(first) = check_frame(&mut r, &log[32..4152])? else {
        return Err(Error::Corrupt.into());
    };
    assert!(first.page == pg(2) && first.pages == 2);
    assert!(r.checked == 1 && r.committed.frames == 1 && r.committed.pages == 2);
    let kept = r.sum;
    let flipped = (&log)[4160] ^ 1;
    log[4160] = flipped;
    match check_frame(&mut r, &log[4152..8272])? {
        None => {}
        Some(_) => return Err(Error::Corrupt.into()),
    }
    assert!(r.checked == 1 && r.committed.frames == 1 && r.sum == kept);
    Ok(())
}

#[test]
fn wal_zero_frame_log_keeps_the_main_projection_and_probes_no_frame_directory() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/wal", &test_bytes(&FIXTURE_WAL_DB))?;
        fs::write("/wal-wal", &test_bytes(&FIXTURE_WAL[..32]))?;
        let p = open_test_log()?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(wal_pages(p) == 0 && page_count(p) == 2 && reachable_pages(p) == 2);
        assert!(p.work.source.slots.is_empty() && p.work.source.ordered.is_empty());
        assert!(matches!(
            resolve(p, pg(1), VisibilityAt::Current)?,
            PageSource::Main
        ));
        assert!(matches!(
            resolve(p, pg(2), VisibilityAt::Committed)?,
            PageSource::Main
        ));
        Ok(())
    }
}

#[test]
fn wal_a_torn_suffix_past_the_last_commit_leaves_the_newest_committed_frame_visible() -> TestResult
{
    {
        let _fs = MemRoot::new();

        fs::write("/wal", &test_bytes(&FIXTURE_WAL_DB))?;
        fs::write("/wal-wal", &test_bytes(&FIXTURE_WAL[..9272]))?;
        let p = open_test_log()?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(wal_pages(p) == 2 && page_count(p) == 2 && reachable_pages(p) == 3);
        let PageSource::Log(f) = resolve(p, pg(2), VisibilityAt::Committed)? else {
            return Err(Error::Corrupt.into());
        };
        assert_eq!(f.raw, 2);
        Ok(())
    }
}

#[test]
fn wal_a_valid_uncommitted_suffix_keeps_its_newer_bytes_out_of_the_committed_view() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut log = test_bytes(&FIXTURE_WAL);
        // Frame three stays checksum-valid but stops committing: dbSize zero, chain
        // recomputed from 79135bf6:ce24b79e.
        store_u32_le(&mut log, 8276, 0);
        store_u32_le(&mut log, 8288, 0xe1138dcf);
        store_u32_le(&mut log, 8292, 0x0c3ba7ab);
        fs::write("/wal", &test_bytes(&FIXTURE_WAL_DB))?;
        fs::write("/wal-wal", &log)?;
        let p = open_test_log()?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(wal_pages(p) == 2 && page_count(p) == 2);
        let PageSource::Log(f) = resolve(p, pg(2), VisibilityAt::Committed)? else {
            return Err(Error::Corrupt.into());
        };
        assert_eq!(f.raw, 2);
        p.proof = Proof::Checking;
        let hit = proof_page(p, pg(2))?;
        assert!(matches!(hit, ProofPage::Window(..)));
        assert!(proof_view(p, hit)? == &FIXTURE_WAL[4176..8272]);
        assert!(!(proof_view(p, hit)? == &FIXTURE_WAL[8296..12392]));
        Ok(())
    }
}

/// Synthetic little-endian checksums with ten distinct page numbers, a
/// replacement at the flat limit, and a committed last write of page two.
pub fn pressure_wal() -> Vec<u8> {
    let mut out = test_bytes(&FIXTURE_WAL[..32]);
    store_u32_le(&mut out, 8, 512u32.swap_bytes());
    let (mut x, mut y) = wal_cksum(&out[..24], 0, 0, false);
    store_u32_le(&mut out, 24, x.swap_bytes());
    store_u32_le(&mut out, 28, y.swap_bytes());
    for i in 0u64..12 {
        let k = if i == 8 || i == 11 {
            2u32
        } else if i < 8 {
            (i + 2) as u32
        } else {
            (i + 1) as u32
        };
        let start = out.len() as u64;
        out.extend_from_slice(&k.swap_bytes().to_le_bytes());
        out.extend_from_slice(&(if i == 11 { 11u32.swap_bytes() } else { 0 }).to_le_bytes());
        out.extend_from_slice(&FIXTURE_WAL[16..24]);
        out.resize((start + 24) as usize, 0);
        out.resize((start + 536) as usize, i as u8);
        let seed = wal_cksum(&out[start as usize..(start + 8) as usize], x, y, false);
        let sum = wal_cksum(
            &out[(start + 24) as usize..(start + 536) as usize],
            seed.0,
            seed.1,
            false,
        );
        x = sum.0;
        y = sum.1;
        store_u32_le(&mut out, start + 16, x.swap_bytes());
        store_u32_le(&mut out, start + 20, y.swap_bytes());
    }
    out
}

#[test]
fn wal_pressure_read_only_replay_and_spill_backed_views_agree_after_the_ninth_distinct_key()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut b = numbered_pages(11)?;
        b[18] = 2;
        b[19] = 2;
        fs::write("/tail", &test_bytes(&(&b)[..512]))?;
        fs::write("/tail-wal", &pressure_wal())?;
        for &access in [Access::Reader, Access::Exclusive].iter() {
            let p = opening_pager("/tail", access, "/")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            p.files.main = Some(test_slot("/tail")?);
            p.files.wal = Some(test_slot("/tail-wal")?);
            p.lease.guard = Guard::Private;
            p.work.limits = pressure_limits();
            finish_open(p)?;
            limit_frames(p, 4)?;
            let Base::Wal(log) = p.snap.base else {
                return Err(Error::Corrupt.into());
            };
            assert!(wal_pages(p) == 12 && page_count(p) == 11 && reachable_pages(p) == 11);
            if matches!(access, Access::Reader) {
                let PageLookup::Replay(n) = log.map else {
                    return Err(Error::Corrupt.into());
                };
                assert!(
                    n == 10 && matches!(p.work.meta_file, None) && p.work.meta.bytes.is_empty()
                );
            } else {
                let PageLookup::Indexed(dir) = log.map else {
                    return Err(Error::Corrupt.into());
                };
                assert!(
                    matches!(dir.mode, DirMode::Tiled(_))
                        && dir.count == 10
                        && p.work.meta.bytes.len() <= 4
                );
            }
            assert!(p.work.source.slots.is_empty() && p.work.source.ordered.is_empty());
            for k in 2u64..12 {
                let t = fetch(p, pg(k as u32), VisibilityAt::Current, ReadHint::Scan)?;
                let expected = if k == 2 {
                    11u8
                } else if k <= 9 {
                    (k - 2) as u8
                } else {
                    (k - 1) as u8
                };
                let bytes = page_view(p, t)?;
                assert!(bytes.len() == 512 && bytes[0] == expected && bytes[511] == expected);
            }
        }
        Ok(())
    }
}

#[test]
fn wal_pressure_rejects_the_lock_page_and_an_impossible_commit_without_advancing_the_chain()
-> TestResult {
    let mut frame = test_bytes(&FIXTURE_WAL[32..4152]);
    let h = parse_wal_header(&FIXTURE_WAL)?;
    let seed = Pair {
        a: h.cksum1,
        b: h.cksum2,
    };
    let mut r = Rolling {
        header: h,
        checked: 0,
        sum: seed,
        committed: Frontier {
            frames: 0,
            pages: 0,
            sum: seed,
        },
    };
    // Both frames have valid checksums. At S=4096 the lock page is 262145.
    store_u32_le(&mut frame, 0, 262145u32.swap_bytes());
    store_u32_le(&mut frame, 16, 0x811a9275);
    store_u32_le(&mut frame, 20, 0x2d96c33c);
    assert!(matches!(check_frame(&mut r, &frame)?, None));
    store_u32_le(&mut frame, 0, 2u32.swap_bytes());
    store_u32_le(&mut frame, 4, 0xffff_ffff);
    store_u32_le(&mut frame, 16, 0x46cc7e02);
    store_u32_le(&mut frame, 20, 0x10755a64);
    assert!(
        (match 'try_7: {
            let _ = match check_frame(&mut r, &frame) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(r.checked == 0 && r.sum == seed && r.committed.frames == 0);
    Ok(())
}

pub fn wal_peer_int(value: &OwnedVal) -> Result<i64, Error> {
    let OwnedVal::Int(v) = value else {
        return Err(Error::Corrupt);
    };
    Ok(*v)
}

/// Row 1's value through a prepared point read and through a query.
pub fn wal_peer_v(db: &mut Database, st: &mut Statement) -> Result<i64, Error> {
    st.bind(1, &OwnedVal::Int(1))?;
    if !matches!(st.step(db)?, StepResult::Row) {
        return Err(Error::Corrupt);
    }
    let point = wal_peer_int(st.column(0)?)?;
    st.reset(db)?;
    let rows = db.query("SELECT v FROM t WHERE id=1")?;
    let Some(cell) = rows.cell(0, 0) else {
        return Err(Error::Corrupt);
    };
    let v = wal_peer_int(cell)?;
    if v != point {
        return Err(Error::Corrupt);
    }
    Ok(v)
}

pub fn wal_peer_full(path: &str) -> Result<(), Error> {
    let b = Database::open_writer(path, "/")?;
    let mut b_scope = Scoped::new(b, Database::close);
    let b = &mut *b_scope;
    let _ = b.exec("PRAGMA wal_checkpoint(FULL)")?;
    Ok(())
}

#[test]
fn wal_a_peer_s_completed_backfill_retires_stale_main_frames_when_this_writer_truncates_or_restarts()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // A caches row 1 from main and updates it in its log, a peer
        // backfills the whole log, and A then retires the log with each mode.
        for &mode in ["TRUNCATE", "RESTART"].iter() {
            let path = Str::from(format!("/{mode}"));
            let a = Database::open_writer(&path, "/")?;
            let mut a_scope = Scoped::new(a, Database::close);
            let a = &mut *a_scope;
            let _ = a.exec("PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 10); PRAGMA wal_checkpoint(TRUNCATE)")?;
            let mut st = a.prepare("SELECT v FROM t WHERE id=?1")?;
            let run: Result<(), Error> = 'try_8: {
                assert_eq!(
                    match wal_peer_v(a, &mut st) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    },
                    10
                );
                let _ = match a.exec("UPDATE t SET v=20 WHERE id=1") {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                assert_eq!(
                    match wal_peer_v(a, &mut st) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    },
                    20
                );
                match wal_peer_full(&path) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                let _ = match a.exec(&Str::from(format!("PRAGMA wal_checkpoint({mode})"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                assert_eq!(
                    match wal_peer_v(a, &mut st) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    },
                    20
                );
                Ok(())
            };
            match Statement::finish(st, a) {
                StatementEnd::Closed => {}
                StatementEnd::Failed(e) => return Err(e.into()),
                StatementEnd::WrongOwner(still) => {
                    release_statement(still);
                    return Err(Error::Usage.into());
                }
            }
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        Ok(())
    }
}

pub fn wal_cksum_scalar_ref(data: &[u8], s1_in: u32, s2_in: u32, big_endian: bool) -> (u32, u32) {
    let mut s1 = s1_in;
    let mut s2 = s2_in;
    let mut i: u64 = 0;
    while i + 8 <= data.len() as u64 {
        let mut x0 = load_u32_le(data, i);
        let mut x1 = load_u32_le(data, i + 4);
        if big_endian {
            x0 = x0.swap_bytes();
            x1 = x1.swap_bytes();
        }
        s1 = s1.wrapping_add(x0).wrapping_add(s2);
        s2 = s2.wrapping_add(x1).wrapping_add(s1);
        i += 8;
    }
    (s1, s2)
}

#[test]
fn wal_cksum_unrolled_loop_matches_scalar_reference_across_endianness_tails_and_4096b_frames()
-> TestResult {
    let mut buf = Vec::with_capacity(4104);
    let mut state: u32 = 0x1357_9bdf;
    for _ in 0..4104u64 {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        buf.push(((state >> 24) & 0xff) as u8);
    }
    let raw = &buf;
    for &big in [false, true].iter() {
        for len in 0..42u64 {
            assert!(
                wal_cksum(&raw[..len as usize], 0, 0, big)
                    == wal_cksum_scalar_ref(&raw[..len as usize], 0, 0, big)
            );
            assert!(
                wal_cksum(&raw[1..(1 + len) as usize], 0xffff_fffd, 0x8000_0005, big)
                    == wal_cksum_scalar_ref(
                        &raw[1..(1 + len) as usize],
                        0xffff_fffd,
                        0x8000_0005,
                        big
                    )
            );
        }
        for &len in [512u64, 515, 4088, 4095, 4096, 4097, 4103].iter() {
            assert!(
                wal_cksum(&raw[..len as usize], 0xdead_beef, 0xcafe_babe, big)
                    == wal_cksum_scalar_ref(&raw[..len as usize], 0xdead_beef, 0xcafe_babe, big)
            );
        }
    }
    Ok(())
}

#[test]
fn count_cells_memo_keeps_wal_snapshot_isolation_warms_hits_and_bypasses_uncommitted_edits()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let a = Database::open_writer("/cnt-iso", "/")?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let mut seed = Str::lit(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(k INTEGER PRIMARY KEY, b BLOB); BEGIN;",
        );
        for i in 0..160u64 {
            seed.push_str(&Str::from(format!(
                " INSERT INTO t VALUES({i}, zeroblob(180));"
            )));
        }
        seed.push_str(" COMMIT");
        let _ = a.exec(&seed)?;
        let b = Database::open("/cnt-iso")?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let _ = b.exec("BEGIN")?;
        // Three passes warm the memo, promote leaves to Referenced, and drain via the memoized fast loop.
        assert_eq!(connection_int(b, "SELECT count(*) FROM t")?, 160);
        assert!(!b.session.pager.memo.pages.is_empty());
        let reads = b.session.pager.bytes_read;
        assert_eq!(connection_int(b, "SELECT count(*) FROM t")?, 160);
        assert_eq!(connection_int(b, "SELECT count(*) FROM t")?, 160);
        assert_eq!(b.session.pager.bytes_read, reads);
        // Peer writes new WAL frames; reader stays isolated on its frozen snapshot.
        let _ = a.exec("INSERT INTO t VALUES(200, zeroblob(180)); INSERT INTO t VALUES(201, zeroblob(180)); DELETE FROM t WHERE k=0")?;
        assert_eq!(connection_int(b, "SELECT count(*) FROM t")?, 160);
        assert_eq!(connection_int(b, "SELECT count(*) FROM t")?, 160);
        let _ = b.exec("COMMIT")?;
        assert_eq!(connection_int(b, "SELECT count(*) FROM t")?, 161);
        // Uncommitted edits on the writer bypass the memo and revert cleanly on rollback.
        let _ = a.exec("BEGIN; INSERT INTO t VALUES(202, zeroblob(180))")?;
        assert!(a.session.pager.edits.heads.count != 0);
        assert_eq!(connection_int(a, "SELECT count(*) FROM t")?, 162);
        let _ = a.exec("ROLLBACK")?;
        assert_eq!(connection_int(a, "SELECT count(*) FROM t")?, 161);
        Ok(())
    }
}
