use super::*;

// Acceptance tests for wal_write. Each test checks the WAL publication and
// recovery ordering contract. Oracles are the stock fixture bytes, the
// public wal_cksum and TraceDisk's ordered durable-event log.
pub const WW_STRIDE: u64 = 4120;

pub fn ww_seed(dir: &str) -> Result<(), Error> {
    lp_seed(&format!("{dir}/db"), &FIXTURE_WAL_DB)?;
    lp_seed(&format!("{dir}/db-wal"), &FIXTURE_WAL)
}

/// The expected checksum pair of one frame, chained from prior.
pub fn ww_sum(prior: Pair, frame: &[u8], big: bool) -> Pair {
    let head = wal_cksum(&frame[..8], prior.a, prior.b, big);
    let all = wal_cksum(&frame[24..frame.len()], head.0, head.1, big);
    Pair { a: all.0, b: all.1 }
}

/// Check frame k (one-based) of a log: page, commit size, salts and the
/// checksum chained from prior. Returns that frame's pair.
pub fn ww_frame(
    log: &[u8],
    k: u64,
    page: u32,
    pages: u32,
    prior: Pair,
) -> Result<Option<Pair>, Error> {
    let at = WAL_HEADER_LEN + (k - 1) * WW_STRIDE;
    if (log.len() as u64) < at + WW_STRIDE {
        return Ok(None);
    }
    let frame = &log[at as usize..(at + WW_STRIDE) as usize];
    let want = ww_sum(prior, frame, false);
    if be32(frame, 0)? != page
        || be32(frame, 4)? != pages
        || be32(frame, 8)? != be32(log, 16)?
        || be32(frame, 12)? != be32(log, 20)?
        || be32(frame, 16)? != want.a
        || be32(frame, 20)? != want.b
    {
        return Ok(None);
    }
    Ok(Some(want))
}

pub fn ww_file_is(path: &str, from: u64, want: &[u8]) -> Result<bool, Error> {
    let got = lp_read(path)?;
    Ok(got.len() as u64 >= from + want.len() as u64
        && &(&got)[from as usize..(from + want.len() as u64) as usize] == want)
}

pub fn ww_fixture_end() -> Result<Pair, Error> {
    let last = WAL_HEADER_LEN + 2 * WW_STRIDE;
    Ok(Pair {
        a: be32(&FIXTURE_WAL, last + 16)?,
        b: be32(&FIXTURE_WAL, last + 20)?,
    })
}

#[test]
fn wal_write_append_frame_re_encodes_the_stock_fixture_frames_byte_for_byte_and_chains_their_checksums()
-> TestResult {
    let h = parse_wal_header(&FIXTURE_WAL[..32])?;
    let g = Generation {
        id: Epoch { raw: 7 },
        header: h,
    };
    let mut prior = Pair {
        a: h.cksum1,
        b: h.cksum2,
    };
    let mut dst = Bytes::new();
    for k in 0u64..3 {
        let at = WAL_HEADER_LEN + k * WW_STRIDE;
        dst.clear();
        let next = append_frame(
            &mut dst,
            g,
            prior,
            pg(2),
            2,
            &FIXTURE_WAL[(at + 24) as usize..(at + WW_STRIDE) as usize],
        )?;
        assert!(
            dst.len() as u64 == WW_STRIDE
                && &dst == &FIXTURE_WAL[at as usize..(at + WW_STRIDE) as usize]
        );
        assert!(next.a == be32(&FIXTURE_WAL, at + 16)? && next.b == be32(&FIXTURE_WAL, at + 20)?);
        prior = next;
    }
    let mut big = h;
    big.big_endian = true;
    let data = &FIXTURE_WAL[56..4152];
    let got = append_frame(
        &mut dst,
        Generation {
            id: Epoch { raw: 8 },
            header: big,
        },
        Pair { a: 5, b: 9 },
        pg(3),
        0,
        data,
    )?;
    assert_eq!(dst.len() as u64, 2 * WW_STRIDE);
    let frame = &dst[WW_STRIDE as usize..(2 * WW_STRIDE) as usize];
    assert!(ww_sum(Pair { a: 5, b: 9 }, frame, true) == got);
    assert!(
        be32(frame, 0)? == 3
            && be32(frame, 4)? == 0
            && be32(frame, 8)? == h.salt1
            && be32(frame, 12)? == h.salt2
    );
    assert!(
        be32(frame, 16)? == got.a
            && be32(frame, 20)? == got.b
            && &frame[24..WW_STRIDE as usize] == data
    );
    assert!(
        (match 'try_1: {
            let _ = match append_frame(&mut dst, g, got, pg(4), 0, &data[..100]) {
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
            let _ = match append_frame(&mut dst, g, got, PageId { raw: 0 }, 0, data) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert_eq!(dst.len() as u64, 2 * WW_STRIDE);
    Ok(())
}

#[test]
fn wal_write_publish_appends_only_the_dirty_page_at_the_committed_frontier_its_last_frame_carrying_the_commit_size()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-walpub")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    ww_seed(dir)?;
    let p = lp_open(&format!("{dir}/db"), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    assert!(wal_pages(p) == 3 && header(p).change_counter == 2);
    lp_commit(
        p,
        2,
        4000,
        b"WXYZ",
        Settings {
            sync: SyncPolicy::Full,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        },
    )?;
    // Like SQLite's WAL commit, page 1 is untouched and no counter moves.
    assert!(
        wal_pages(p) == 4 && matches!(p.phase, Phase::Snapshot) && header(p).change_counter == 2
    );
    let log = lp_read(&format!("{dir}/db-wal"))?;
    assert!(
        log.len() as u64 == WAL_HEADER_LEN + 4 * WW_STRIDE
            && &(&log)[..12392] == &FIXTURE_WAL[..12392]
    );
    assert!(matches!(
        ww_frame(&log, 4, 2, 2, ww_fixture_end()?)?,
        Some(_)
    ));
    assert!(&(&log)[12392 + 24 + 4000..12392 + 24 + 4004] == b"WXYZ");
    assert!(
        ww_file_is(&format!("{dir}/db"), 0, &FIXTURE_WAL_DB[..8192])?
            && lp_read(&format!("{dir}/db"))?.len() == 8192
    );
    let q = lp_open(&format!("{dir}/db"), dir, 4)?;
    let mut q_scope = Scoped::new(q, Pager::close);
    let q = &mut *q_scope;
    assert!(wal_pages(q) == 4 && header(q).change_counter == 2 && lp_is(q, 2, 4000, b"WXYZ")?);
    Ok(())
}

#[test]
fn wal_write_p08_a_valid_uncommitted_suffix_is_overwritten_from_the_committed_checksum_never_continued()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-walsuffix")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let mut log = Bytes::new();
    log.extend_from_slice(&FIXTURE_WAL[..12392]);
    let mut extra = vec![0; WW_STRIDE as usize];
    store_u32_le(&mut extra, 0, 2u32.swap_bytes());
    copy_bytes(&mut extra, 8, &FIXTURE_WAL, 16, 8);
    extra[24 + 4000] = 99;
    let sum = ww_sum(ww_fixture_end()?, &extra, false);
    store_u32_le(&mut extra, 16, sum.a.swap_bytes());
    store_u32_le(&mut extra, 20, sum.b.swap_bytes());
    log.extend_from_slice(&extra);
    lp_seed(&format!("{dir}/db"), &FIXTURE_WAL_DB)?;
    lp_seed(&format!("{dir}/db-wal"), &log)?;
    let p = lp_open(&format!("{dir}/db"), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    assert!(
        wal_pages(p) == 3 && lp_is(p, 2, 4000, &FIXTURE_WAL[8272 + 24 + 4000..8272 + 24 + 4001])?
    );
    lp_commit(
        p,
        2,
        4000,
        b"\x0c",
        Settings {
            sync: SyncPolicy::Full,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        },
    )?;
    let after = lp_read(&format!("{dir}/db-wal"))?;
    assert_eq!(after.len() as u64, WAL_HEADER_LEN + 4 * WW_STRIDE);
    assert!(matches!(
        ww_frame(&after, 4, 2, 2, ww_fixture_end()?)?,
        Some(_)
    ));
    assert_eq!(after[12392 + 24 + 4000], 12);
    Ok(())
}

#[test]
fn wal_write_a_header_only_commit_appends_exactly_one_page_1_frame_with_the_commit_size()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-walhdr")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    ww_seed(dir)?;
    let p = lp_open(&format!("{dir}/db"), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Auto)?;
    let mut h = header(p);
    h.user_version = 9;
    edit_header(p, h)?;
    match seal(p)? {
        Some(batch) => publish(
            p,
            batch,
            Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?,
        None => return Err(Error::Corrupt.into()),
    }
    let log = lp_read(&format!("{dir}/db-wal"))?;
    assert!(log.len() as u64 == WAL_HEADER_LEN + 4 * WW_STRIDE && wal_pages(p) == 4);
    assert!(matches!(
        ww_frame(&log, 4, 1, 2, ww_fixture_end()?)?,
        Some(_)
    ));
    assert!(be32(&log, 12392 + 24 + 60)? == 9 && header(p).user_version == 9);
    begin(p, Transaction::Auto)?;
    vt_put(p, 2, 4000, &FIXTURE_WAL[8272 + 24 + 4000..8272 + 24 + 4004])?;
    let before = lp_read(&format!("{dir}/db-wal"))?.len() as u64;
    let none = match seal(p)? {
        Some(batch) => {
            abort_sealed(p, batch);
            false
        }
        None => true,
    };
    assert!(none && lp_read(&format!("{dir}/db-wal"))?.len() as u64 == before);
    Ok(())
}

#[test]
fn wal_write_an_inherited_header_only_log_is_reset_to_a_new_generation_by_the_first_commit()
-> TestResult {
    {
        let _fs = MemRoot::new();
        lp_seed("/db", &FIXTURE_WAL_DB)?;
        lp_seed("/db-wal", &FIXTURE_WAL[..32])?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert_eq!(wal_pages(p), 0);
        lp_commit(
            p,
            2,
            100,
            b"hdr0",
            Settings {
                sync: SyncPolicy::Full,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?;
        let log = lp_read("/db-wal")?;
        let old = parse_wal_header(&FIXTURE_WAL[..32])?;
        let h = parse_wal_header(&(&log)[..32])?;
        assert!(h.checkpoint_seq == old.checkpoint_seq + 1 && h.salt1 == old.salt1.wrapping_add(1));
        assert!(log.len() as u64 == WAL_HEADER_LEN + WW_STRIDE && wal_pages(p) == 1);
        assert!(matches!(
            ww_frame(
                &log,
                1,
                2,
                2,
                Pair {
                    a: h.cksum1,
                    b: h.cksum2
                }
            )?,
            Some(_)
        ));
        Ok(())
    }
}

#[test]
fn wal_write_checkpoint_outside_wal_mode_reports_minus_one_and_never_creates_a_log() -> TestResult {
    {
        let _fs = MemRoot::new();
        lp_seed("/db", &FIXTURE_BASIC)?;
        let p = lp_open("/db", "/", 8)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        for &mode in [
            Checkpoint::Passive,
            Checkpoint::Full,
            Checkpoint::Restart,
            Checkpoint::Truncate,
        ]
        .iter()
        {
            let r = checkpoint(p, mode)?;
            assert!(r.log == -1 && r.installed == -1);
        }
        assert!(!lp_exists("/db-wal")? && lp_read("/db")?.len() == FIXTURE_BASIC.len());
        Ok(())
    }
}

#[test]
fn wal_write_append_frame_refuses_the_reserved_lock_page_at_every_page_size_and_grows_nothing()
-> TestResult {
    for &size in [512u64, 4096, 65536].iter() {
        let mut h = parse_wal_header(&FIXTURE_WAL[..32])?;
        h.page_size = size;
        let g = Generation {
            id: Epoch { raw: 3 },
            header: h,
        };
        let data = vec![0; size as usize];
        let mut dst = Bytes::new();
        let lock = (0x4000_0000 / size + 1) as u32;
        assert!(
            (match 'try_3: {
                let _ = match append_frame(
                    &mut dst,
                    g,
                    Pair { a: 0, b: 0 },
                    PageId { raw: lock },
                    0,
                    &data,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        assert_eq!(dst.len() as u64, 0);
        let _ = append_frame(
            &mut dst,
            g,
            Pair { a: 0, b: 0 },
            PageId { raw: lock + 1 },
            lock + 1,
            &data,
        )?;
        assert!(dst.len() as u64 == 24 + size && be32(&dst, 0)? == lock + 1);
    }
    Ok(())
}

// ---- WAL-write regressions --------------------------------------------------
/// A valid native WAL header for size-byte pages with no frames.
pub fn ww_head(size: u64) -> Bytes {
    let mut raw = vec![0; WAL_HEADER_LEN as usize];
    store_u32_le(&mut raw, 0, WAL_MAGIC_NATIVE.swap_bytes());
    store_u32_le(&mut raw, 4, WAL_VERSION.swap_bytes());
    store_u32_le(&mut raw, 8, (size as u32).swap_bytes());
    store_u32_le(&mut raw, 12, 1u32.swap_bytes());
    store_u32_le(&mut raw, 16, 7u32.swap_bytes());
    store_u32_le(&mut raw, 20, 9u32.swap_bytes());
    let sums = wal_cksum(&raw[..24], 0, 0, false);
    store_u32_le(&mut raw, 24, sums.0.swap_bytes());
    store_u32_le(&mut raw, 28, sums.1.swap_bytes());
    raw
}

pub fn ww_same(path: &str, want: &[u8]) -> Result<bool, Error> {
    let got = lp_read(path)?;
    Ok(&got == want)
}

pub fn ww_refused(r: Result<(), Error>) -> bool {
    match r {
        Ok(_) => false,
        Err(e) => matches!(e, Error::Corrupt),
    }
}

/// Make a file's bytes and its name durable through the real seam.
pub fn ww_durable(path: &str) -> Result<(), Error> {
    let fd = fs::open(path, OpenHow::ReadWrite).map_err(|_| Error::Io)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    stable(fd)?;
    sync_parent(path)
}

/// Truncate a file to zero without draining it.
pub fn ww_cut_volatile(path: &str) -> Result<(), Error> {
    let fd = fs::open(path, OpenHow::ReadWrite).map_err(|_| Error::Io)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    fs::truncate(fd, 0).map_err(|_| Error::Io)?;
    Ok(())
}

/// Set both index header copies' isInit bytes, as an idle stock index has them.
pub fn ww_mark_index(path: &str) -> Result<(), Error> {
    let fd = fs::open(path, OpenHow::ReadWrite).map_err(|_| Error::Io)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    write_exact(fd, 12, b"\x01")?;
    write_exact(fd, 60, b"\x01")
}

pub fn ww_index_idle(path: &str) -> Result<bool, Error> {
    let shm = lp_read(path)?;
    Ok(shm.len() == 32768 && shm[12] == 0 && shm[60] == 0)
}

#[test]
fn wal_write_p0_1_a_leftover_wal_with_no_commit_beside_a_rollback_main_is_read_past_but_never_written_over()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let head = ww_head(512);
        // 17 bytes, a header alone, and a header with one torn frame.
        let lens: Vec<u64> = vec![17, WAL_HEADER_LEN, WAL_HEADER_LEN + 24 + 512];
        for &n in lens.iter() {
            let mut wal = vec![0; n as usize];
            copy_bytes(&mut wal, 0, &head, 0, n.min(WAL_HEADER_LEN));
            lp_seed("/db", &FIXTURE_BASIC)?;
            lp_seed("/db-wal", &wal)?;
            let p = lp_open("/db", "/", 8)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert!(
                matches!(p.snap.base, Base::Main)
                    && wal_pages(p) == 0
                    && header(p).write_version == 1
            );
            assert!(lp_is(p, 2, 0, &FIXTURE_BASIC[512..516])?);
            let wrote = lp_commit(
                p,
                3,
                300,
                b"nope",
                Settings {
                    sync: SyncPolicy::Full,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            );
            assert!(ww_refused(wrote));
            let q = lp_open("/db", "/", 8)?;
            let mut q_scope = Scoped::new(q, Pager::close);
            let q = &mut *q_scope;
            let mut cfg = Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            };
            assert!(ww_refused(change_mode(q, MainMode::Wal, &mut cfg)));
            assert!(ww_same("/db", &FIXTURE_BASIC)? && ww_same("/db-wal", &wal)?);
            assert!(!lp_exists("/db-journal")?);
        }
        // A committed log beside a rollback main is a contradiction.
        lp_seed("/db", &FIXTURE_BASIC)?;
        lp_seed("/db-wal", &FIXTURE_WAL)?;
        assert!(
            (match 'try_4: {
                let r = match lp_open("/db", "/", 8) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Pager::close(r);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt) || matches!(e, Error::Truncated),
            })
        );
        Ok(())
    }
}

#[test]
fn wal_write_p1_2_exclusive_publication_and_checkpoints_invalidate_an_idle_index_delete_removes_it()
-> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("w1b-idle")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        ww_seed(dir)?;
        let index = vec![0; 32768];
        lp_seed(&format!("{dir}/db-shm"), &index)?;
        ww_mark_index(&format!("{dir}/db-shm"))?;
        let mut p = acquire(&format!("{dir}/db"), Access::Exclusive, dir)?;
        assert!(matches!(p.lease.guard, Guard::IdleLocked));
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
        // Opening and reading never touch the index.
        assert!(
            lp_is(
                &mut p,
                2,
                4000,
                &FIXTURE_WAL[8272 + 24 + 4000..8272 + 24 + 4001]
            )? && !ww_index_idle(&format!("{dir}/db-shm"))?
        );
        lp_commit(
            &mut p,
            2,
            100,
            b"warm",
            Settings {
                sync: SyncPolicy::Full,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?;
        assert!(ww_index_idle(&format!("{dir}/db-shm"))?);
        ww_mark_index(&format!("{dir}/db-shm"))?;
        let r = checkpoint(&mut p, Checkpoint::Truncate)?;
        assert!(
            r.log == 0
                && ww_index_idle(&format!("{dir}/db-shm"))?
                && lp_read(&format!("{dir}/db-wal"))?.is_empty()
        );
        ww_mark_index(&format!("{dir}/db-shm"))?;
        let z = checkpoint(&mut p, Checkpoint::Truncate)?;
        assert!(z.log == 0 && ww_index_idle(&format!("{dir}/db-shm"))?);
        ww_mark_index(&format!("{dir}/db-shm"))?;
        // The next append starts a new generation and invalidates there.
        lp_commit(
            &mut p,
            2,
            100,
            b"cold",
            Settings {
                sync: SyncPolicy::Full,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?;
        assert!(ww_index_idle(&format!("{dir}/db-shm"))?);
        let mut cfg = Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        };
        change_mode(&mut p, MainMode::Rollback, &mut cfg)?;
        assert!(
            !lp_exists(&format!("{dir}/db-shm"))?
                && !lp_exists(&format!("{dir}/db-wal"))?
                && matches!(p.lease.guard, Guard::Private)
        );
        assert!(matches!(p.files.shm, None));
        let main = lp_read(&format!("{dir}/db"))?;
        assert!(main[18] == 1 && main[19] == 1);
        lp_commit(
            &mut p,
            2,
            100,
            b"dele",
            Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?;
        Pager::close(p);
        let q = acquire(&format!("{dir}/db"), Access::Exclusive, dir)?;
        let mut q_scope = Scoped::new(q, Pager::close);
        let q = &mut *q_scope;
        assert!(matches!(q.snap.base, Base::Main) && lp_is(q, 2, 100, b"dele")?);
        Ok(())
    }
}
