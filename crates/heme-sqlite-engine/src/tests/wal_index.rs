use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use.
// Construct an independent WalIndexHdr from the last frame on disk.
// The uncommitted/next commit tail is appended after taking this copy.
pub fn test_index(wal: &[u8]) -> Result<Vec<u8>, Error> {
    let mut b = Bytes::new();
    b.extend_from_slice(&3007000u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&7u32.to_le_bytes());
    b.push(1);
    b.push(0);
    if wal.is_empty() {
        b.resize(40, 0);
    } else {
        let ps = be32(wal, 8)? as u64;
        let tail: u64 = wal.len() as u64 - ps - 24;
        b.extend_from_slice(&(ps as u16).to_le_bytes());
        b.extend_from_slice(&(((wal.len() as u64 - 32) / (ps + 24)) as u32).to_le_bytes());
        b.extend_from_slice(&be32(wal, tail + 4)?.to_le_bytes());
        b.extend_from_slice(&be32(wal, tail + 16)?.to_le_bytes());
        b.extend_from_slice(&be32(wal, tail + 20)?.to_le_bytes());
        b.extend_from_slice(&wal[16..24]);
    }
    let (x, y) = wal_cksum(&b, 0, 0, false);
    b.extend_from_slice(&x.to_le_bytes());
    b.extend_from_slice(&y.to_le_bytes());
    let mut both = Bytes::new();
    both.extend_from_slice(&b);
    both.extend_from_slice(&b);
    both.resize(104, 0);
    both.resize(120, 255);
    both.resize(32768, 0);
    Ok(both)
}

#[test]
fn wal_index_slot_zero_reads_only_main_and_excludes_checkpoints_even_with_frames_at_eof()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(x); INSERT INTO t VALUES(5); PRAGMA journal_mode=WAL; UPDATE t SET x=6",
        )?;
        fs::write("/db-shm", &test_index(b"")?)?;
        let stock = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _stock_guard = Scoped::new(stock, close_quiet);
        fs::lock(stock, FlockMode::RangeShared { start: 128, len: 1 })?;
        assert_eq!(&*write_test_script("SELECT x FROM t")?, "5\n");
        fs::lock(stock, FlockMode::RangeExclusive { start: 123, len: 1 })?;
        assert!(
            (match 'try_1: {
                let _ = match write_test_script("SELECT x FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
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
fn wal_index_the_advertised_last_commit_must_validate_failed_open_releases_every_lock() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES(9)",
        )?;
        let mut wal = fs::read("/db-wal")?;
        fs::write("/db-shm", &test_index(&wal)?)?;
        wal.truncate(wal.len() - 1);
        fs::write("/db-wal", &wal)?;
        let stock = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _stock_guard = Scoped::new(stock, close_quiet);
        fs::lock(stock, FlockMode::RangeShared { start: 128, len: 1 })?;
        assert!(
            (match 'try_2: {
                let _ = match write_test_script("SELECT x FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        fs::lock(stock, FlockMode::RangeExclusive { start: 120, len: 9 })?;
        Ok(())
    }
}

#[test]
fn wal_index_a_shared_main_owner_without_a_visible_index_cannot_authorize_an_offline_scan()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES(9)",
        )?;
        let stock = fs::open("/db", OpenHow::Read)?;
        let _stock_guard = Scoped::new(stock, close_quiet);
        fs::lock(
            stock,
            FlockMode::RangeShared {
                start: 0x4000_0002,
                len: 510,
            },
        )?;
        assert!(
            (match 'try_3: {
                let _ = match write_test_script("SELECT x FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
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
fn wal_index_a_damaged_backfill_count_cannot_skip_an_update_still_absent_from_main() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(x); INSERT INTO t VALUES(41); PRAGMA journal_mode=WAL; UPDATE t SET x=42",
        )?;
        let wal = fs::read("/db-wal")?;
        let mut index = test_index(&wal)?;
        // Claim all frames are on main, although no checkpoint even started.
        // Both checksummed headers remain valid. The last frame is the table's page.
        assert!(le32(&index, 16)? >= 1);
        for i in 0u64..4 {
            index[(96 + i) as usize] = index[(16 + i) as usize];
        }
        fs::write("/db-shm", &index)?;
        let stock = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _stock_guard = Scoped::new(stock, close_quiet);
        fs::lock(stock, FlockMode::RangeShared { start: 128, len: 1 })?;
        assert!(
            (match 'try_4: {
                let _ = match write_test_script("SELECT x FROM t") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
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

pub fn wi_scan_pager(path: &str, wal: &str) -> Result<Pager, Error> {
    let mut p = opening_pager(path, Access::Reader, "/")?;
    let mut p = Scoped::new(p, Pager::close);
    p.files.main = Some(test_slot(path)?);
    p.files.wal = Some(test_slot(wal)?);
    p.lease.guard = Guard::Private;
    finish_open(&mut p)?;
    Ok(p.release())
}

#[test]
fn wal_index_the_first_reader_rebuilds_the_sqlite_index_pins_its_end_and_retires_the_name()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES(9); UPDATE t SET x=10",
        )?;
        let wal = fs::read("/db-wal")?;
        assert!(!fs::exists("/db-shm")?);
        let stride = be32(&wal, 8)? as u64 + 24;
        let frames = (wal.len() as u64 - 32) / stride;
        let p = acquire("/db", Access::Reader, "")?;
        let Guard::Live(pin) = p.lease.guard else {
            return Err(Error::Busy.into());
        };
        assert!(p.files.made_shm && p.files.recovered && frames >= 2);
        let index = fs::read("/db-shm")?;
        let b = &index;
        let pub_ = inspect_index(b)?;
        assert!(
            index.len() == 32768
                && pub_.end as u64 == frames
                && pin.slot == ReadSlot::Positive(1, pub_.end)
        );
        assert!(
            le32(b, 96)? == 0
                && le32(b, 100)? == 0
                && le32(b, 104)? == pub_.end
                && le32(b, 108)? == 0xffff_ffff
        );
        assert!(le32(b, 128)? == pub_.end && pub_.salt1 == be32(&wal, 16)? && pub_.size == 4096);
        // Every frame's page number is in aPgno and reachable along its probe.
        for f in 1..(frames + 1) {
            let page = be32(&wal, 32 + (f - 1) * stride)?;
            assert_eq!(le32(b, 136 + (f - 1) * 4)?, page);
            let mut key = (page as u64 * 383) & 8191;
            let mut found = false;
            for _ in 0u64..8192 {
                let slot = le16(b, 16384 + key * 2)? as u64;
                if slot == 0 || slot == f {
                    found = slot == f;
                    break;
                }
                key = (key + 1) & 8191;
            }
            assert!(found);
        }
        let Base::Wal(log) = p.snap.base else {
            return Err(Error::Corrupt.into());
        };
        assert!(matches!(log.shared, Some(_)) && log.committed.frames as u64 == frames);
        Pager::close(p);
        assert!(!fs::exists("/db-shm")?);
        assert_eq!(&*write_test_script("SELECT x FROM t")?, "10\n");
        Ok(())
    }
}

#[test]
fn wal_index_the_shared_map_and_the_single_checked_pass_agree_on_every_page() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut sql =
            Str::lit("PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT)");
        let pad = "abcdefghij".repeat(90);
        for i in 0u64..40 {
            sql.push_str(&Str::from(format!("; INSERT INTO t VALUES({i}, '{pad}')")));
        }
        sql.push_str("; UPDATE t SET v='x' WHERE id % 3 = 0; DELETE FROM t WHERE id > 30");
        let _ = write_test_script(&sql)?;
        assert!(!fs::exists("/db-shm")?);
        // Run and close the offline .Private scan before acquire creates /db-shm:
        // check_lease_names refuses a .Private pager with shm=.None once -shm exists.
        let mut pages = 0u64;
        let mut frames = 0u64;
        let mut ps = 0u64;
        let mut scan_frames: Vec<Option<u32>> = Vec::new();
        let mut scan_bytes = Bytes::new();
        {
            let b = wi_scan_pager("/db", "/db-wal")?;
            let mut b_scope = Scoped::new(b, Pager::close);
            let b = &mut *b_scope;
            let Base::Wal(scanned) = b.snap.base else {
                return Err(Error::Corrupt.into());
            };
            assert!(
                matches!(scanned.shared, None) && matches!(scanned.map, PageLookup::Indexed(_))
            );
            pages = page_count(b);
            frames = wal_pages(b);
            ps = page_size(b);
            assert!(pages > 4 && ps > 0);
            let mut y = Bytes::new();
            for n in 1..(pages + 1) {
                let fb = committed_frame(b, PageId { raw: n as u32 })?;
                scan_frames.push(match fb {
                    None => None,
                    Some(v) => Some(v.raw),
                });
                let _ = page_into(b, n as u32, &mut y)?;
                assert_eq!(y.len() as u64, ps);
                scan_bytes.extend_from_slice(&y);
            }
        }
        let a = acquire("/db", Access::Reader, "")?;
        let mut a_scope = Scoped::new(a, Pager::close);
        let a = &mut *a_scope;
        assert!(fs::exists("/db-shm")?);
        let Base::Wal(shared) = a.snap.base else {
            return Err(Error::Corrupt.into());
        };
        assert!(matches!(shared.shared, Some(_)));
        assert!(page_count(a) == pages && wal_pages(a) == frames && page_size(a) == ps);
        let mut x = Bytes::new();
        for n in 1..(pages + 1) {
            let fa = committed_frame(a, PageId { raw: n as u32 })?;
            let fb = scan_frames[(n - 1) as usize];
            assert!(
                ((matches!(fa, None) && matches!(fb, None))
                    || (if let Some(u) = fa
                        && let Some(v) = fb
                        && u.raw == v
                    {
                        true
                    } else {
                        false
                    }))
            );
            let _ = page_into(a, n as u32, &mut x)?;
            assert!(&x == &scan_bytes[((n - 1) * ps) as usize..(n * ps) as usize]);
        }
        Ok(())
    }
}

#[test]
fn wal_index_an_uncommitted_overwrite_never_hides_the_committed_frame_beneath_it() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/u", &h_fixture(&FIXTURE_WAL_DB))?;
        let mut w = h_wal_header(4096, 7, 9);
        let h = parse_wal_header(&w)?;
        let p41 = h_zero_page(4096, 0x41);
        let p42 = h_zero_page(4096, 0x42);
        let p43 = h_zero_page(4096, 0x43);
        let (a, b) = h_wal_frame(&mut w, 2, 2, &p41, 7, 9, h.cksum1, h.cksum2);
        let (c, d) = h_wal_frame(&mut w, 2, 0, &p42, 7, 9, a, b);
        let _ = h_wal_frame(&mut w, 2, 0, &p43, 7, 9, c, d);
        fs::write("/u-wal", &w)?;
        let scan = wi_scan_pager("/u", "/u-wal")?;
        let mut scan_scope = Scoped::new(scan, Pager::close);
        let scan = &mut *scan_scope;
        assert!(
            matches!(committed_frame(scan, PageId { raw: 2 })?, Some(f) if f.raw == 1 && wal_pages(scan) == 1)
        );
        let p = acquire("/u", Access::Reader, "")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let Guard::Live(pin) = p.lease.guard else {
            return Err(Error::Busy.into());
        };
        assert!(pin.published.end == 1 && p.files.recovered);
        assert!(matches!(committed_frame(p, PageId { raw: 2 })?, Some(g) if g.raw == 1));
        let mut out = Bytes::new();
        let _ = page_into(p, 2, &mut out)?;
        assert!((&out)[0] == 0x41 && (&out)[1] == 0);
        Ok(())
    }
}

#[test]
fn wal_index_a_live_index_without_page_numbers_for_its_frames_falls_back_to_the_checked_pass()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(x); INSERT INTO t VALUES(5); PRAGMA journal_mode=WAL; UPDATE t SET x=6",
        )?;
        let wal = fs::read("/db-wal")?;
        fs::write("/db-shm", &test_index(&wal)?)?;
        let stock = fs::open("/db-shm", OpenHow::ReadWrite)?;
        let _stock_guard = Scoped::new(stock, close_quiet);
        fs::lock(stock, FlockMode::RangeShared { start: 128, len: 1 })?;
        let p = acquire("/db", Access::Reader, "")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let Base::Wal(log) = p.snap.base else {
            return Err(Error::Corrupt.into());
        };
        assert!(matches!(p.lease.guard, Guard::Live(_)) && !p.files.recovered && !p.files.made_shm);
        assert!(
            matches!(log.shared, None)
                && matches!(log.map, PageLookup::Indexed(_))
                && wal_pages(p) >= 1
        );
        assert_eq!(&*write_test_script("SELECT x FROM t")?, "6\n");
        Ok(())
    }
}

#[test]
fn wal_index_shared_hash_lookup_rejects_out_of_range_slots_above_region_capacity() -> TestResult {
    {
        let _fs = MemRoot::new();

        // A header-only commit last, so the lookup of page 2 probes the hash.
        let _ = write_test_script(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES(9); UPDATE t SET x=10; PRAGMA user_version=1",
        )?;
        let p = acquire("/db", Access::Reader, "")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let Base::Wal(log) = p.snap.base else {
            return Err(Error::Corrupt.into());
        };
        assert!(matches!(log.shared, Some(_)));
        // Corrupt region 0's hash entry for page 2 to slot 4063 (> SHM_FIRST=4062) and 4097 (> SHM_PAGES=4096).
        let key = shm_hash(2);
        let off = SHM_HASH_AT + key * 2;
        let orig0 = (&p.io.shm)[off as usize];
        let orig1 = (&p.io.shm)[(off + 1) as usize];
        for &bad_slot in [4063u64, 4097u64].iter() {
            let mut copy = Bytes::new();
            copy.extend_from_slice(&p.io.shm);
            let mut raw = copy;
            raw[off as usize] = (bad_slot & 0xff) as u8;
            raw[(off + 1) as usize] = ((bad_slot >> 8) & 0xff) as u8;
            p.io.shm.clear();
            p.io.shm.extend_from_slice(&raw);
            assert!(
                (match 'try_5: {
                    let _ = match committed_frame(p, PageId { raw: 2 }) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Corrupt),
                })
            );
        }
        let mut restore = Bytes::new();
        restore.extend_from_slice(&p.io.shm);
        let mut raw2 = restore;
        raw2[off as usize] = orig0;
        raw2[(off + 1) as usize] = orig1;
        p.io.shm.clear();
        p.io.shm.extend_from_slice(&raw2);
        assert!(matches!(committed_frame(p, PageId { raw: 2 })?, Some(_)));
        Ok(())
    }
}
