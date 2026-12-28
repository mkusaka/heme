use super::*;

// Acceptance tests for wal_write. Each test checks the WAL publication and
// recovery ordering contract. Oracles are the stock fixture bytes, the
// public wal_cksum and TraceDisk's ordered durable-event log.
pub const WW_STRIDE: u64 = 4120;

pub fn ww_seed(dir: &str) -> Result<(), Error> {
    lp_seed(&Str::from(format!("{dir}/db")), &FIXTURE_WAL_DB)?;
    lp_seed(&Str::from(format!("{dir}/db-wal")), &FIXTURE_WAL)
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
    let p = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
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
    let log = lp_read(&Str::from(format!("{dir}/db-wal")))?;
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
        ww_file_is(&Str::from(format!("{dir}/db")), 0, &FIXTURE_WAL_DB[..8192])?
            && lp_read(&Str::from(format!("{dir}/db")))?.len() == 8192
    );
    let q = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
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
    lp_seed(&Str::from(format!("{dir}/db")), &FIXTURE_WAL_DB)?;
    lp_seed(&Str::from(format!("{dir}/db-wal")), &log)?;
    let p = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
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
    let after = lp_read(&Str::from(format!("{dir}/db-wal")))?;
    assert_eq!(after.len() as u64, WAL_HEADER_LEN + 4 * WW_STRIDE);
    assert!(matches!(
        ww_frame(&after, 4, 2, 2, ww_fixture_end()?)?,
        Some(_)
    ));
    assert_eq!(after[12392 + 24 + 4000], 12);
    Ok(())
}

#[test]
fn wal_write_first_adoption_drains_main_the_wal_prefix_and_the_parent_once_before_the_first_frame()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            lp_seed("/db", &FIXTURE_WAL_DB)?;
            lp_seed("/db-wal", &FIXTURE_WAL)?;
            let p = lp_open("/db", "/", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let start = trace_lines()?.len() as u64;
            lp_commit(
                p,
                2,
                4000,
                b"AAAA",
                Settings {
                    sync: SyncPolicy::Full,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            let ev = lp_events(
                start,
                &[Str::lit("/db"), Str::lit("/db-wal"), Str::lit("/")],
            )?;
            let first = lp_first(&ev, "write /db-wal ");
            assert!(first < ev.len() as u64 && lp_first(&ev, "EIO ") == ev.len() as u64);
            assert!(lp_first(&ev, "sync /db") < first);
            assert!(lp_first(&ev, "sync /db-wal") < first);
            assert!(lp_count(&ev, "sync /") == 1 && lp_first(&ev, "sync /") < first);
            assert!(lp_last(&ev, "sync /db-wal") > lp_last(&ev, "write /db-wal "));
            assert_eq!(lp_first(&ev, "write /db "), ev.len() as u64);
            Ok(())
        }
    }
}

#[test]
fn wal_write_warm_commits_drain_the_wal_once_under_full_extra_and_default_and_never_under_explicit_normal()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            lp_seed("/db", &FIXTURE_WAL_DB)?;
            lp_seed("/db-wal", &FIXTURE_WAL)?;
            let p = lp_open("/db", "/", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            lp_commit(
                p,
                2,
                4000,
                b"AAAA",
                Settings {
                    sync: SyncPolicy::Full,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            let mut round = 0u64;
            for &policy in [
                SyncPolicy::Full,
                SyncPolicy::Extra,
                SyncPolicy::Default,
                SyncPolicy::AppleWal,
                SyncPolicy::Normal,
                SyncPolicy::Full,
            ]
            .iter()
            {
                round += 1;
                let start = trace_lines()?.len() as u64;
                // A distinct marker per commit keeps page 2 genuinely dirty: seal
                // drops a byte-identical page, and a commit with nothing to publish
                // is a no-op, not a warm append.
                let mut mark = vec![0; 4];
                mark[0] = round as u8;
                lp_commit(
                    p,
                    2,
                    4000,
                    &mark,
                    Settings {
                        sync: policy,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                )?;
                let ev = lp_events(
                    start,
                    &[Str::lit("/db"), Str::lit("/db-wal"), Str::lit("/")],
                )?;
                let drains = if matches!(policy, SyncPolicy::Normal) {
                    0u64
                } else {
                    1
                };
                assert_eq!(lp_count(&ev, "sync /db-wal"), drains);
                assert!(lp_count(&ev, "sync /db") == 0 && lp_count(&ev, "sync /") == 0);
                assert!(
                    lp_first(&ev, "write /db ") == ev.len() as u64
                        && lp_first(&ev, "write /db-wal ") < ev.len() as u64
                );
                if drains == 1 {
                    assert_eq!(&*ev[ev.len() - 1], "sync /db-wal");
                }
            }
            assert_eq!(wal_pages(p), 3 + 7);
            Ok(())
        }
    }
}

#[test]
fn wal_write_a_header_only_commit_appends_exactly_one_page_1_frame_with_the_commit_size()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-walhdr")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    ww_seed(dir)?;
    let p = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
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
    let log = lp_read(&Str::from(format!("{dir}/db-wal")))?;
    assert!(log.len() as u64 == WAL_HEADER_LEN + 4 * WW_STRIDE && wal_pages(p) == 4);
    assert!(matches!(
        ww_frame(&log, 4, 1, 2, ww_fixture_end()?)?,
        Some(_)
    ));
    assert!(be32(&log, 12392 + 24 + 60)? == 9 && header(p).user_version == 9);
    begin(p, Transaction::Auto)?;
    vt_put(p, 2, 4000, &FIXTURE_WAL[8272 + 24 + 4000..8272 + 24 + 4004])?;
    let before = lp_read(&Str::from(format!("{dir}/db-wal")))?.len() as u64;
    let none = match seal(p)? {
        Some(batch) => {
            abort_sealed(p, batch);
            false
        }
        None => true,
    };
    assert!(none && lp_read(&Str::from(format!("{dir}/db-wal")))?.len() as u64 == before);
    Ok(())
}

#[test]
fn wal_write_truncate_checkpoint_installs_the_newest_committed_pages_drains_main_then_empties_the_wal()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            lp_seed("/db", &FIXTURE_WAL_DB)?;
            lp_seed("/db-wal", &FIXTURE_WAL)?;
            let p = lp_open("/db", "/", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let start = trace_lines()?.len() as u64;
            let r = checkpoint(p, Checkpoint::Truncate)?;
            assert!(r.log == 0 && r.installed == 0 && wal_pages(p) == 0);
            let main = lp_read("/db")?;
            assert!(main.len() == 8192 && &(&main)[..4096] == &FIXTURE_WAL_DB[..4096]);
            assert!(&(&main)[4096..8192] == &FIXTURE_WAL[8272 + 24..(8272 + WW_STRIDE) as usize]);
            assert!(
                lp_read("/db-wal")?.is_empty()
                    && lp_is(p, 2, 0, &FIXTURE_WAL[8272 + 24..8272 + 64])?
            );
            let ev = lp_events(
                start,
                &[Str::lit("/db"), Str::lit("/db-wal"), Str::lit("/")],
            )?;
            let first_main = lp_first(&ev, "write /db ");
            let main_sync = lp_last(&ev, "sync /db");
            let cut = lp_first(&ev, "trunc /db-wal 0");
            assert!(first_main < ev.len() as u64 && lp_first(&ev, "sync /db-wal") < first_main);
            assert!(
                lp_last(&ev, "write /db ") < main_sync && main_sync < cut && cut < ev.len() as u64
            );
            assert_eq!(&*ev[ev.len() - 1], "sync /db-wal");
            Ok(())
        }
    }
}

#[test]
fn wal_write_complete_exclusive_checkpoints_preserve_the_wal_until_the_next_append() -> TestResult {
    let modes: [Checkpoint; 3] = [Checkpoint::Passive, Checkpoint::Full, Checkpoint::Restart];
    for &mode in modes.iter() {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());
            let _layer_1 = heme_rt::sys::SimFs::provide();

            lp_seed("/db", &FIXTURE_WAL_DB)?;
            lp_seed("/db-wal", &FIXTURE_WAL)?;
            let p = lp_open("/db", "/", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let done = checkpoint(p, mode)?;
            assert!(done.log == 3 && done.installed == 3 && lp_read("/db-wal")?.len() == 12392);
            assert!(ww_file_is(
                "/db",
                4096,
                &FIXTURE_WAL[8272 + 24..(8272 + WW_STRIDE) as usize]
            )?);
            let start = trace_lines()?.len() as u64;
            lp_commit(
                p,
                2,
                4000,
                b"NEW!",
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
            assert!(log.len() as u64 == WAL_HEADER_LEN + WW_STRIDE && wal_pages(p) == 1);
            assert!(
                h.checkpoint_seq == old.checkpoint_seq + 1 && h.salt1 == old.salt1.wrapping_add(1)
            );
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
            let ev = lp_events(start, &[Str::lit("/db-wal")])?;
            let cut = lp_first(&ev, "trunc /db-wal 0");
            let head = lp_first(&ev, "write /db-wal 0 32");
            assert!(cut < head && head < ev.len() as u64 && lp_first(&ev, "sync /db-wal") > cut);
            assert!(lp_first(&ev, "sync /db-wal") < head);
            // FULL drains the new generation's frames after the last one lands.
            let frames_at = lp_last(&ev, "write /db-wal 32 ");
            assert!(frames_at < ev.len() as u64 && lp_last(&ev, "sync /db-wal") > frames_at);
        }
    }
    Ok(())
}

#[test]
fn wal_write_p10_a_checkpoint_with_no_committed_frame_reports_zeros_twice_and_never_creates_a_wal()
-> TestResult {
    for &len in [0u64, 17, 32].iter() {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                lp_seed("/db", &FIXTURE_WAL_DB)?;
                if len != 0 {
                    lp_seed("/db-wal", &FIXTURE_WAL[..len as usize])?;
                }
                let p = lp_open("/db", "/", 4)?;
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
                    let a = checkpoint(p, mode)?;
                    let b = checkpoint(p, mode)?;
                    assert!(a.log == 0 && a.installed == 0 && b.log == 0 && b.installed == 0);
                }
                assert!(lp_exists("/db-wal")? == (len != 0));
                if len != 0 {
                    assert_eq!(lp_read("/db-wal")?.len() as u64, 0);
                }
                assert!(
                    ww_file_is("/db", 0, &FIXTURE_WAL_DB[..8192])? && lp_read("/db")?.len() == 8192
                );
            }
        }
    }
    Ok(())
}

#[test]
fn wal_write_p10_an_acknowledged_full_commit_survives_every_simulated_power_loss() -> TestResult {
    for seed in 0u64..12 {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                lp_seed("/db", &FIXTURE_WAL_DB)?;
                lp_seed("/db-wal", &FIXTURE_WAL)?;
                let mut p = lp_open("/db", "/", 4)?;
                lp_commit(
                    &mut p,
                    2,
                    4000,
                    b"CCCC",
                    Settings {
                        sync: SyncPolicy::Full,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                )?;
                Pager::close(p);
                {
                    let got = disk::crash(seed);
                    got
                };
                let q = lp_open("/db", "/", 4)?;
                let mut q_scope = Scoped::new(q, Pager::close);
                let q = &mut *q_scope;
                assert!(lp_is(q, 2, 4000, b"CCCC")? && wal_pages(q) == 4);
            }
        }
    }
    Ok(())
}

#[test]
fn wal_write_integration_delete_to_wal_and_back_sets_both_version_bytes_and_leaves_no_data_wal()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            lp_seed("/db", &FIXTURE_BASIC)?;
            let p = lp_open("/db", "/", 8)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let mut cfg = Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            };
            change_mode(p, MainMode::Wal, &mut cfg)?;
            let main = lp_read("/db")?;
            assert!(main[18] == 2 && main[19] == 2 && !lp_exists("/db-journal")?);
            assert!((!lp_exists("/db-wal")? || lp_read("/db-wal")?.is_empty()));
            lp_commit(
                p,
                3,
                300,
                b"walx",
                Settings {
                    sync: SyncPolicy::Full,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            assert!(wal_pages(p) == 1 && lp_read("/db")?.len() == 6656);
            change_mode(p, MainMode::Rollback, &mut cfg)?;
            let back = lp_read("/db")?;
            assert!(back[18] == 1 && back[19] == 1 && !lp_exists("/db-wal")? && wal_pages(p) == 0);
            assert!(&(&back)[1024 + 300..1024 + 304] == b"walx");
            Ok(())
        }
    }
}

#[test]
fn wal_write_the_first_commit_of_a_fresh_generation_is_drained_under_full_and_survives_every_power_loss()
-> TestResult {
    for seed in 0u64..10 {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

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
                let start = trace_lines()?.len() as u64;
                lp_commit(
                    &mut p,
                    3,
                    300,
                    b"gen!",
                    Settings {
                        sync: SyncPolicy::Full,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                )?;
                let ev = lp_events(start, &[Str::lit("/db-wal")])?;
                let frames_at = lp_last(&ev, "write /db-wal 32 ");
                let sync_at = lp_last(&ev, "sync /db-wal");
                assert!(frames_at < sync_at && sync_at < ev.len() as u64);
                Pager::close(p);
                {
                    let got = disk::crash(seed);
                    got
                };
                // Reopen through Pager.open (pin_files + guard_recover): change_mode(.Wal)
                // created /db-shm, the commit's parent sync made its dirent durable, and
                // close unlinks the volatile -shm without syncing /, so a crash can leave
                // /db-shm behind (which the raw .Private lp_open helper rejects as Busy).
                let q = Pager::open("/db")?;
                let mut q_scope = Scoped::new(q, Pager::close);
                let q = &mut *q_scope;
                assert!(lp_is(q, 3, 300, b"gen!")? && wal_pages(q) == 1);
            }
        }
    }
    Ok(())
}

#[test]
fn wal_write_a_checkpoint_after_normal_commits_drains_the_log_before_the_first_main_write()
-> TestResult {
    for seed in 0u64..6 {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                lp_seed("/db", &FIXTURE_WAL_DB)?;
                lp_seed("/db-wal", &FIXTURE_WAL)?;
                let mut p = lp_open("/db", "/", 4)?;
                lp_commit(
                    &mut p,
                    2,
                    4000,
                    b"NRM1",
                    Settings {
                        sync: SyncPolicy::Normal,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                )?;
                lp_commit(
                    &mut p,
                    2,
                    4000,
                    b"NRM2",
                    Settings {
                        sync: SyncPolicy::Normal,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                )?;
                let start = trace_lines()?.len() as u64;
                let r = checkpoint(&mut p, Checkpoint::Passive)?;
                assert!(r.log == 5 && r.installed == 5);
                let ev = lp_events(start, &[Str::lit("/db"), Str::lit("/db-wal")])?;
                let first_main = lp_first(&ev, "write /db ");
                assert!(first_main < ev.len() as u64 && lp_first(&ev, "sync /db-wal") < first_main);
                assert!(lp_last(&ev, "sync /db") > lp_last(&ev, "write /db "));
                Pager::close(p);
                {
                    let got = disk::crash(seed);
                    got
                };
                let q = lp_open("/db", "/", 4)?;
                let mut q_scope = Scoped::new(q, Pager::close);
                let q = &mut *q_scope;
                assert!(lp_is(q, 2, 4000, b"NRM2")?);
            }
        }
    }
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
fn wal_write_p0_1_an_inherited_zero_wal_is_drained_before_rollback_publication_and_stays_empty()
-> TestResult {
    for seed in 0u64..6 {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                lp_seed("/db", &FIXTURE_BASIC)?;
                ww_durable("/db")?;
                lp_seed("/db-wal", &FIXTURE_WAL)?;
                ww_durable("/db-wal")?;
                // An unsynced truncate to zero, as a prior retire may leave.
                ww_cut_volatile("/db-wal")?;
                let mut p = lp_open("/db", "/", 8)?;
                let start = trace_lines()?.len() as u64;
                lp_commit(
                    &mut p,
                    3,
                    300,
                    b"zero",
                    Settings {
                        sync: SyncPolicy::Default,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                )?;
                let ev = lp_events(start, &[Str::lit("/db-wal"), Str::lit("/db-journal")])?;
                let drained = lp_first(&ev, "sync /db-wal");
                assert!(
                    drained < ev.len() as u64 && drained < lp_first(&ev, "write /db-journal 0 1")
                );
                assert!(drained < lp_first(&ev, "write /db-journal "));
                Pager::close(p);
                {
                    let got = disk::crash(seed);
                    got
                };
                assert_eq!(lp_read("/db-wal")?.len() as u64, 0);
                let q = lp_open("/db", "/", 8)?;
                let mut q_scope = Scoped::new(q, Pager::close);
                let q = &mut *q_scope;
                assert!(lp_is(q, 3, 300, b"zero")?);
            }
        }
    }
    Ok(())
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
        lp_seed(&Str::from(format!("{dir}/db-shm")), &index)?;
        ww_mark_index(&Str::from(format!("{dir}/db-shm")))?;
        let mut p = acquire(&Str::from(format!("{dir}/db")), Access::Exclusive, dir)?;
        assert!(matches!(p.lease.guard, Guard::IdleLocked));
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
        // Opening and reading never touch the index.
        assert!(
            lp_is(
                &mut p,
                2,
                4000,
                &FIXTURE_WAL[8272 + 24 + 4000..8272 + 24 + 4001]
            )? && !ww_index_idle(&Str::from(format!("{dir}/db-shm")))?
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
        assert!(ww_index_idle(&Str::from(format!("{dir}/db-shm")))?);
        ww_mark_index(&Str::from(format!("{dir}/db-shm")))?;
        let r = checkpoint(&mut p, Checkpoint::Truncate)?;
        assert!(
            r.log == 0
                && ww_index_idle(&Str::from(format!("{dir}/db-shm")))?
                && lp_read(&Str::from(format!("{dir}/db-wal")))?.is_empty()
        );
        ww_mark_index(&Str::from(format!("{dir}/db-shm")))?;
        let z = checkpoint(&mut p, Checkpoint::Truncate)?;
        assert!(z.log == 0 && ww_index_idle(&Str::from(format!("{dir}/db-shm")))?);
        ww_mark_index(&Str::from(format!("{dir}/db-shm")))?;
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
        assert!(ww_index_idle(&Str::from(format!("{dir}/db-shm")))?);
        let mut cfg = Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        };
        change_mode(&mut p, MainMode::Rollback, &mut cfg)?;
        assert!(
            !lp_exists(&Str::from(format!("{dir}/db-shm")))?
                && !lp_exists(&Str::from(format!("{dir}/db-wal")))?
                && matches!(p.lease.guard, Guard::Private)
        );
        assert!(matches!(p.files.shm, None));
        let main = lp_read(&Str::from(format!("{dir}/db")))?;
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
        let q = acquire(&Str::from(format!("{dir}/db")), Access::Exclusive, dir)?;
        let mut q_scope = Scoped::new(q, Pager::close);
        let q = &mut *q_scope;
        assert!(matches!(q.snap.base, Base::Main) && lp_is(q, 2, 100, b"dele")?);
        Ok(())
    }
}

#[test]
fn wal_write_a_missing_name_needs_one_parent_drain_an_empty_log_no_main_drain_and_a_new_inode_no_prior_header_to_retire()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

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
                b"new!",
                Settings {
                    sync: SyncPolicy::Full,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            let ev = lp_events(
                start,
                &[Str::lit("/db"), Str::lit("/db-wal"), Str::lit("/")],
            )?;
            let head = lp_first(&ev, "write /db-wal 0 ");
            let frame = lp_first(&ev, "write /db-wal 32 ");
            assert!(lp_count(&ev, "sync /db") == 0 && lp_count(&ev, "sync /") == 1);
            assert!(lp_first(&ev, "sync /") < head);
            assert_eq!(lp_count(&ev, "sync /db-wal"), 1);
            assert!(head < frame && frame < lp_last(&ev, "sync /db-wal"));
            Ok(())
        }
    }
}

#[test]
fn wal_write_fresh_generation_under_normal_still_drains_the_header_and_fullfsync_off_leaves_checkpoint_to_drain_stably()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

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
            let mut q = lp_open("/db", "/", 8)?;
            let start = trace_lines()?.len() as u64;
            lp_commit(
                &mut q,
                3,
                300,
                b"nrm!",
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
                &[Str::lit("/db"), Str::lit("/db-wal"), Str::lit("/")],
            )?;
            let head = lp_first(&ev, "write /db-wal 0 ");
            let frame = lp_first(&ev, "write /db-wal 32 ");
            assert_eq!(lp_count(&ev, "sync /db-wal"), 1);
            assert!(head < lp_first(&ev, "sync /db-wal") && lp_first(&ev, "sync /db-wal") < frame);
            // Default fullfsync=false uses the ordered drain and keeps stable=Unknown so checkpoint still drains /db-wal.
            lp_commit(
                &mut q,
                3,
                300,
                b"ord!",
                Settings {
                    sync: SyncPolicy::Full,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            let log = ww_log(&q)?;
            assert!(matches!(log.stable, Durability::Unknown));
            let ck_start = trace_lines()?.len() as u64;
            let _ = checkpoint(&mut q, Checkpoint::Passive)?;
            let ck_ev = lp_events(ck_start, &[Str::lit("/db"), Str::lit("/db-wal")])?;
            assert!(lp_first(&ck_ev, "sync /db-wal") < lp_first(&ck_ev, "write /db "));
            // Explicit fullfsync=true marks the WAL stable through the committed frame.
            lp_commit(
                &mut q,
                3,
                300,
                b"ful!",
                Settings {
                    sync: SyncPolicy::Full,
                    fullfsync: true,
                    threshold: 1000,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            let log2 = ww_log(&q)?;
            assert!(matches!(log2.stable, Durability::Through(..)));
            Pager::close(q);
            Ok(())
        }
    }
}

#[test]
fn wal_write_keeps_stable_unknown_on_restart_reset_non_empty_adopt_and_write_generation_failure_after_cut_or_write()
-> TestResult {
    // 1. Shared RESTART reset leaves -wal non-empty with stable = .Unknown; TRUNCATE clears to .Empty.
    if shared_wal_supported() {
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
                let _ = db.exec("PRAGMA wal_autocheckpoint=0; INSERT INTO t VALUES(2)")?;
                assert!(
                    matches!(db.session.pager.lease.access, Access::SharedWriter)
                        && matches!(db.session.pager.lease.guard, Guard::Live(_))
                );
                let r1 = checkpoint(&mut db.session.pager, Checkpoint::Restart)?;
                assert!(r1.log > 0 && r1.installed == r1.log && !lp_read("/db-wal")?.is_empty());
                let after_rst = ww_log(&db.session.pager)?;
                assert!(
                    matches!(after_rst.handoff, Handoff::Adopted)
                        && matches!(after_rst.stable, Durability::Unknown)
                );
                let _ = db.exec("INSERT INTO t VALUES(3)")?;
                let r2 = checkpoint(&mut db.session.pager, Checkpoint::Truncate)?;
                assert!(r2.log == 0 && lp_read("/db-wal")?.is_empty());
                let after_trn = ww_log(&db.session.pager)?;
                assert!(
                    matches!(after_trn.handoff, Handoff::Adopted)
                        && matches!(after_trn.stable, Durability::Empty)
                );
            }
        }
    }
    // 2. Same-handle write_generation retry after ww_cut succeeds and ww_stable_wal fails EIO
    //    must reset stable to .Unknown (even starting from stable = .Through(gen.id, 0)) and drain before write.
    let mut hit_cut_eio = false;
    for k in 1u64..10 {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                lp_seed("/db", &FIXTURE_BASIC)?;
                let p = lp_open("/db", "/", 8)?;
                let mut p_scope = Scoped::new(p, Pager::close);
                let p = &mut *p_scope;
                let mut cfg = Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                };
                change_mode(p, MainMode::Wal, &mut cfg)?;
                lp_commit(
                    p,
                    3,
                    300,
                    b"seed",
                    Settings {
                        sync: SyncPolicy::Full,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                )?;
                let _ = write_generation(p, HeaderDrain::Drain)?;
                let before = ww_log(p)?;
                let Some(bg) = before.generation else {
                    return Err(Error::Corrupt.into());
                };
                assert!(matches!(before.handoff, Handoff::Adopted));
                assert!(before.stable == Durability::Through(bg.id, 0));
                assert_eq!(lp_read("/db-wal")?.len() as u64, WAL_HEADER_LEN);
                let fail_start = trace_lines()?.len() as u64;
                {
                    let got = disk::faults(SimFsFaults {
                        eio_at: k,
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
                let res = write_generation(p, HeaderDrain::Defer);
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
                let len_after = lp_read("/db-wal")?.len() as u64;
                if matches!(res, Err(Error::Io)) && len_after == 0 {
                    let fev = lp_events(fail_start, &[Str::lit("/db-wal")])?;
                    if lp_count(&fev, "sync /db-wal") == 0 {
                        hit_cut_eio = true;
                        let mid = ww_log(p)?;
                        assert!(
                            matches!(mid.handoff, Handoff::Adopted)
                                && matches!(mid.stable, Durability::Unknown)
                        );
                        let retry_start = trace_lines()?.len() as u64;
                        let _ = write_generation(p, HeaderDrain::Defer)?;
                        let after_defer = ww_log(p)?;
                        assert!(matches!(after_defer.handoff, Handoff::Adopted));
                        assert!(matches!(after_defer.stable, Durability::Unknown));
                        assert_eq!(lp_read("/db-wal")?.len() as u64, WAL_HEADER_LEN);
                        let rev = lp_events(retry_start, &[Str::lit("/db-wal")])?;
                        let drained = lp_first(&rev, "sync /db-wal");
                        let wrote = lp_first(&rev, "write /db-wal 0 ");
                        assert!(drained < wrote && wrote < rev.len() as u64);
                    }
                }
            }
        }
        if hit_cut_eio {
            break;
        }
    }
    assert!(hit_cut_eio);
    // 3. write_generation failing on ww_write from a 0-byte .Empty WAL also resets stable to .Unknown.
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            lp_seed("/db", &FIXTURE_BASIC)?;
            let p = lp_open("/db", "/", 8)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let mut cfg = Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            };
            change_mode(p, MainMode::Wal, &mut cfg)?;
            lp_commit(
                p,
                3,
                300,
                b"z000",
                Settings {
                    sync: SyncPolicy::Full,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            let _ = checkpoint(p, Checkpoint::Truncate)?;
            let b0 = ww_log(p)?;
            assert!(
                matches!(b0.handoff, Handoff::Adopted)
                    && matches!(b0.stable, Durability::Empty)
                    && lp_read("/db-wal")?.is_empty()
            );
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
            let wres = write_generation(p, HeaderDrain::Defer);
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
            assert!(matches!(wres, Err(Error::Io)));
            let a0 = ww_log(p)?;
            assert!(
                matches!(a0.handoff, Handoff::Adopted) && matches!(a0.stable, Durability::Unknown)
            );
        }
    }
    // 4. adopt with generation == .None marks .Empty only when the drained WAL is 0 bytes
    //    (both existing -wal under .Keep and peer-created -wal adopted under .Keep / .Append).
    let junk = [0xAA; 32];
    for &wal_empty in [false, true].iter() {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                lp_seed("/db", &FIXTURE_BASIC)?;
                let mut p0 = lp_open("/db", "/", 8)?;
                let mut cfg = Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                };
                change_mode(&mut p0, MainMode::Wal, &mut cfg)?;
                Pager::close(p0);
                if wal_empty {
                    lp_seed("/db-wal", b"")?;
                } else {
                    lp_seed("/db-wal", &junk)?;
                }
                let q = lp_open("/db", "/", 8)?;
                let mut q_scope = Scoped::new(q, Pager::close);
                let q = &mut *q_scope;
                let b = ww_log(q)?;
                assert!(
                    matches!(b.handoff, Handoff::Inherited)
                        && matches!(b.generation, None)
                        && matches!(q.files.wal, Some(_))
                );
                adopt(q, LogUse::Keep)?;
                let a = ww_log(q)?;
                assert!(matches!(a.handoff, Handoff::Adopted));
                if wal_empty {
                    assert!(matches!(a.stable, Durability::Empty));
                } else {
                    assert!(matches!(a.stable, Durability::Unknown));
                }
            }
        }
    }
    if shared_wal_supported() {
        for &use_log in [LogUse::Keep, LogUse::Append].iter() {
            for &peer_empty in [false, true].iter() {
                {
                    let _layer_0 = provide_disk(TraceDisk::provide());

                    {
                        let _layer_0 = heme_rt::sys::SimFs::provide();

                        lp_seed("/db", &FIXTURE_BASIC)?;
                        let mut p0 = lp_open("/db", "/", 8)?;
                        let mut cfg = Settings {
                            sync: SyncPolicy::Default,
                            threshold: 1000,
                            fullfsync: false,
                            exclusive: false,
                            temp_store: 0,
                        };
                        change_mode(&mut p0, MainMode::Wal, &mut cfg)?;
                        Pager::close(p0);
                        let q = acquire("/db", Access::SharedWriter, "/")?;
                        let mut q_scope = Scoped::new(q, Pager::close);
                        let q = &mut *q_scope;
                        assert!(matches!(q.files.wal, None));
                        if peer_empty {
                            lp_seed("/db-wal", b"")?;
                        } else {
                            lp_seed("/db-wal", &junk)?;
                        }
                        let b = ww_log(q)?;
                        assert!(
                            matches!(b.handoff, Handoff::Inherited) && matches!(b.generation, None)
                        );
                        adopt(q, use_log)?;
                        let a = ww_log(q)?;
                        assert!(matches!(a.handoff, Handoff::Adopted));
                        if peer_empty {
                            assert!(matches!(a.stable, Durability::Empty));
                        } else {
                            assert!(matches!(a.stable, Durability::Unknown));
                        }
                    }
                }
            }
        }
    };
    Ok(())
}

#[test]
fn write_generation_fails_resourcelimit_on_an_exhausted_clock_before_touching_wal() -> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            lp_seed("/db", &FIXTURE_BASIC)?;
            let p = lp_open("/db", "/", 8)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let mut cfg = Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            };
            change_mode(p, MainMode::Wal, &mut cfg)?;
            lp_commit(
                p,
                3,
                300,
                b"clk!",
                Settings {
                    sync: SyncPolicy::Full,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            let prev = ww_log(p)?;
            let Some(pg) = prev.generation else {
                return Err(Error::Corrupt.into());
            };
            let wal_before = lp_read("/db-wal")?;
            let saved_clock = p.clock;
            p.clock = Epoch { raw: u64::MAX };
            assert!(matches!(
                write_generation(p, HeaderDrain::Drain),
                Err(Error::ResourceLimit)
            ));
            p.clock = saved_clock;
            assert!(!matches!(p.phase, Phase::Poisoned));
            let after = ww_log(p)?;
            let Some(ag) = after.generation else {
                return Err(Error::Corrupt.into());
            };
            assert!(ag.id == pg.id);
            assert!(&lp_read("/db-wal")? == &wal_before);
            Ok(())
        }
    }
}

#[test]
fn write_generation_installs_the_new_generation_and_poisons_when_the_old_map_drop_fails()
-> TestResult {
    for &hdr_mode in [HeaderDrain::Drain, HeaderDrain::Defer].iter() {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                lp_seed("/db", &FIXTURE_BASIC)?;
                let p = lp_open("/db", "/", 8)?;
                let mut p_scope = Scoped::new(p, Pager::close);
                let p = &mut *p_scope;
                let mut cfg = Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                };
                change_mode(p, MainMode::Wal, &mut cfg)?;
                lp_commit(
                    p,
                    3,
                    300,
                    b"drp!",
                    Settings {
                        sync: SyncPolicy::Full,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                )?;
                let _ = checkpoint(p, Checkpoint::Truncate)?;
                let mut stale = ww_log(p)?;
                assert!(matches!(stale.handoff, Handoff::Adopted));
                assert!(matches!(stale.stable, Durability::Empty));
                assert_eq!(lp_read("/db-wal")?.len() as u64, 0);
                let Some(og) = stale.generation else {
                    return Err(Error::Corrupt.into());
                };
                let mut bad_dir = empty_directory(DirectoryKind::Frames);
                bad_dir.mode = DirMode::Tiled(BlockId { raw: 999_999 });
                stale.map = PageLookup::Indexed(bad_dir);
                p.snap.base = Base::Wal(stale);
                p.wal_token = Some(Published {
                    change: 1,
                    end: 0,
                    pages: 0,
                    size: 4096,
                    big: false,
                    salt1: 1,
                    salt2: 2,
                    sum1: 0,
                    sum2: 0,
                });
                assert!(matches!(write_generation(p, hdr_mode), Err(_)));
                assert!(matches!(p.phase, Phase::Poisoned));
                assert!(matches!(p.wal_token, None));
                let cur = ww_log(p)?;
                let Some(ng) = cur.generation else {
                    return Err(Error::Corrupt.into());
                };
                assert!(og.id != ng.id);
                assert_eq!(cur.committed.frames, 0);
                assert!(matches!(cur.handoff, Handoff::Adopted));
                assert_eq!(lp_read("/db-wal")?.len() as u64, WAL_HEADER_LEN);
                let PageLookup::Indexed(cur_dir) = cur.map else {
                    return Err(Error::Corrupt.into());
                };
                assert!(matches!(cur_dir.mode, DirMode::Flat));
                assert_eq!(cur_dir.count, 0);
                match hdr_mode {
                    HeaderDrain::Drain => {
                        assert!(cur.stable == Durability::Through(ng.id, 0));
                    }
                    HeaderDrain::Defer => {
                        assert!(matches!(cur.stable, Durability::Unknown));
                    }
                }
            }
        }
    }
    Ok(())
}
