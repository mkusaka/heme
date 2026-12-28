use super::*;

// Acceptance tests for undo_journal: hot reader,
// sector-closure bands, the verified DELETE publisher and hot replay. Oracles
// are the P09 tables, the stock journal codec and TraceDisk's ordered
// durable-event log.
pub const UJ_MAGIC: [u8; 8] = *b"\xd9\xd5\x05\xf9\x20\xa1\x63\xd7";

/// An armed stock header at sector d with count records, padded to d.
pub fn uj_header(count: u32, nonce: u32, original: u32, d: u32, size: u32) -> Bytes {
    let mut b = vec![0; d as u64 as usize];
    copy_bytes(&mut b, 0, &UJ_MAGIC, 0, 8);
    store_u32_le(&mut b, 8, count.swap_bytes());
    store_u32_le(&mut b, 12, nonce.swap_bytes());
    store_u32_le(&mut b, 16, original.swap_bytes());
    store_u32_le(&mut b, 20, d.swap_bytes());
    store_u32_le(&mut b, 24, size.swap_bytes());
    b
}

/// The independent stock checksum: nonce plus every 200th byte from the end.
pub fn uj_sum(nonce: u32, page: &[u8]) -> u32 {
    let mut s = nonce;
    let mut i = page.len() as u64;
    while i > 200 {
        i -= 200;
        s = s.wrapping_add(page[i as usize] as u32);
    }
    if i == 200 {
        s = s.wrapping_add(page[0] as u32);
    }
    s
}

/// Seal one transaction writing a marker into every listed page.
pub fn uj_seal_pages(p: &mut Pager, pages: &[u32]) -> Result<Sealed, Error> {
    begin(p, Transaction::Explicit)?;
    for &n in pages.iter() {
        vt_put(p, n, 8, b"undo")?;
    }
    match seal(p)? {
        Some(batch) => Ok(batch),
        None => Err(Error::Corrupt),
    }
}

/// All bands of a sealed batch: (first band, record total, band count, union size).
pub fn uj_band_totals(
    p: &mut Pager,
    batch: &Sealed,
    old: u32,
    gap: u32,
) -> Result<(Band, u64, u64, u64), Error> {
    let mut it = bands(p, batch, old)?;
    let mut first = Band { first: 0, last: 0 };
    let mut records = 0u64;
    let mut count = 0u64;
    let mut pages = 0u64;
    let mut last_end = 0u32;
    loop {
        let Some(b) = next_band(p, batch, &mut it)? else {
            break;
        };
        if count == 0 {
            first = b;
        } else if b.first <= last_end {
            return Err(Error::Corrupt);
        }
        records += band_records(b, gap)?;
        pages += b.last as u64 - b.first as u64 + 1;
        last_end = b.last;
        count += 1;
    }
    Ok((first, records, count, pages))
}

pub fn uj_sparse(path: &str, pages: u64) -> Result<(), Error> {
    let fd = fs::open(path, OpenHow::CreateNew).map_err(|_| Error::Io)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    let mut h = virtual_head();
    h.header.page_count = pages;
    let mut b = Bytes::new();
    make_virtual_page(h, &mut b)?;
    write_exact(fd, 0, &b)?;
    write_exact(fd, pages * 4096 - 4, b"tail")
}

/// Zero the first 1024 bytes of main and cut it to len, as a torn install would.
pub fn uj_damage(path: &str, len: u64) -> Result<(), Error> {
    let fd = fs::open(path, OpenHow::ReadWrite).map_err(|_| Error::Io)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    let zeros = vec![0; 1024];
    write_exact(fd, 0, &zeros)?;
    fs::truncate(fd, len).map_err(|_| Error::Io)?;
    Ok(())
}

#[test]
fn undo_journal_sum_adds_the_nonce_and_every_200th_byte_counted_from_the_end() -> TestResult {
    for &size in [512u64, 4096, 65536].iter() {
        let mut page = vec![0; size as usize];
        for i in 0..size {
            page[i as usize] = ((i * 7 + 3) % 251) as u8;
        }
        assert_eq!(journal_sum(0x1234_5678, &page), uj_sum(0x1234_5678, &page));
        assert_eq!(journal_sum(0xffff_ffff, &page), uj_sum(0xffff_ffff, &page));
    }
    let mut flat = vec![0; 512];
    flat[312] = 5;
    flat[112] = 6;
    flat[0] = 99;
    assert_eq!(journal_sum(10, &flat), 21);
    Ok(())
}

#[test]
fn undo_journal_header_parses_an_armed_stock_segment_and_treats_recognized_unarmed_prefixes_as_inert()
-> TestResult {
    let mut j = uj_header(1, 77, 3, 512, 512);
    let mut rec = vec![0; 520];
    store_u32_le(&mut rec, 0, 2u32.swap_bytes());
    let sum = uj_sum(77, &rec[4..516]).swap_bytes();
    store_u32_le(&mut rec, 516, sum);
    j.extend_from_slice(&rec);
    let Some(s) = journal_header(&j, 0, j.len() as u64)? else {
        return Err(Error::Corrupt.into());
    };
    assert!(
        s.start == 0
            && s.sector == 512
            && s.size == 512
            && s.count == 1
            && s.nonce == 77
            && s.original == 3
    );
    assert!(s.form == JournalForm::Stock);
    let mut unarmed = uj_header(1, 77, 3, 512, 512);
    unarmed[0] = 0;
    for &cut in [1u64, 2, 5, 7, 8, 16, 24, 31, 32, 512].iter() {
        assert!(matches!(
            journal_header(&unarmed[..cut as usize], 0, cut)?,
            None
        ));
    }
    for &bad in [
        *b"\x00\x62\x61\x64",
        *b"\xd9\xd5\x05\xf9",
        *b"\x00\xd5\x05\x78",
    ]
    .iter()
    {
        assert!(
            (match 'try_1: {
                let _ = match journal_header(&bad, 0, 4) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Unsupported),
            })
        );
    }
    let wrong = uj_header(1, 77, 3, 512, 1000);
    assert!(
        (match 'try_2: {
            let _ = match journal_header(&wrong, 0, wrong.len() as u64) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    Ok(())
}

#[test]
fn undo_p09_lock_gap_bands_merge_sector_closures_and_omit_the_lock_page_exactly_once() -> TestResult
{
    let tmp = TempDir::with_prefix("w1b-gap")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    uj_sparse(&Str::from(format!("{dir}/db")), 262177)?;
    let p = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let touch: Vec<u32> = vec![262146, 262146, 262160];
    let batch = uj_seal_pages(p, &touch)?;
    let got = uj_band_totals(p, &batch, 262177, 262145);
    abort_sealed(p, batch);
    let Ok((first, records, count, pages)) = got else {
        return Err(Error::Corrupt.into());
    };
    assert!(first.first == 1 && first.last == 16 && count == 2 && pages == 32);
    assert!(records == 31 && 65536 + records * (4096 + 8) == 192_760);
    let q = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut q_scope = Scoped::new(q, Pager::close);
    let q = &mut *q_scope;
    begin(q, Transaction::Explicit)?;
    set_extent(q, 262144)?;
    let mut h = header(q);
    h.user_version = 1;
    edit_header(q, h)?;
    let shrink = match seal(q)? {
        Some(b) => b,
        None => return Err(Error::Corrupt.into()),
    };
    let cut = uj_band_totals(q, &shrink, 262177, 262145);
    abort_sealed(q, shrink);
    let Ok((one, total, _, _)) = cut else {
        return Err(Error::Corrupt.into());
    };
    assert!(one.first == 1 && total == 48 && 65536 + total * 4104 == 262_528);
    Ok(())
}

#[test]
fn undo_p09_shared_sectors_cover_old_neighbors_of_an_appended_page_and_of_a_removed_tail()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-sector")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let small = lp_pages(4096, 17)?;
    lp_seed(&Str::from(format!("{dir}/db")), &small)?;
    let p = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    vt_put(p, 2, 8, b"two!")?;
    let w = {
        let permit = permit_page(p, pg(18), WriteCause::Extend)?;
        writable(p, permit)
    }?;
    patch_page(p, w, Patch::Replace(8, b"new!"))?;
    let batch = match seal(p)? {
        Some(b) => b,
        None => return Err(Error::Corrupt.into()),
    };
    let got = uj_band_totals(p, &batch, 17, 262145);
    abort_sealed(p, batch);
    let Ok((first, records, count, _)) = got else {
        return Err(Error::Corrupt.into());
    };
    assert!(first.first == 1 && first.last == 16 && count == 2 && records == 17);
    let wide = lp_pages(4096, 33)?;
    lp_seed(&Str::from(format!("{dir}/db2")), &wide)?;
    let q = lp_open(&Str::from(format!("{dir}/db2")), dir, 4)?;
    let mut q_scope = Scoped::new(q, Pager::close);
    let q = &mut *q_scope;
    begin(q, Transaction::Explicit)?;
    set_extent(q, 18)?;
    let mut h = header(q);
    h.user_version = 4;
    edit_header(q, h)?;
    let shrink = match seal(q)? {
        Some(b) => b,
        None => return Err(Error::Corrupt.into()),
    };
    let cut = uj_band_totals(q, &shrink, 33, 262145);
    abort_sealed(q, shrink);
    let Ok((one, total, _, _)) = cut else {
        return Err(Error::Corrupt.into());
    };
    assert!(one.first == 1 && total == 33);
    Ok(())
}

#[test]
fn undo_p09_armed_journal_geometry_at_512_4096_and_65536_bytes_per_page() -> TestResult {
    let tmp = TempDir::with_prefix("w1b-geom")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    for &size in [512u64, 4096, 65536].iter() {
        let q = 65536 / size;
        let old = 2 * q + 1;
        let path = Str::from(format!("{dir}/db{size}"));
        let original = lp_pages(size, old)?;
        lp_seed(&path, &original)?;
        let p = lp_open(&path, dir, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let touch: Vec<u32> = vec![old as u32];
        let batch = uj_seal_pages(p, &touch)?;
        let armed = arm_undo(p, &batch, SyncPolicy::Default);
        abort_sealed(p, batch);
        assert!(matches!(armed, Ok(_)));
        let j = lp_read(&Str::from(format!("{path}-journal")))?;
        let records = q + 1;
        let last = 65536 + (records - 1) * (size + 8);
        assert_eq!(j.len() as u64, 65536 + records * (size + 8));
        assert!(&(&j)[..8] == &UJ_MAGIC[..8] && be32(&j, 8)? == records as u32);
        assert!(be32(&j, 16)? == old as u32 && be32(&j, 24)? == size as u32);
        assert!(be32(&j, 65536)? == 1 && be32(&j, last)? == old as u32);
        assert!(&(&j)[65540..(65540 + size) as usize] == &(&original)[..size as usize]);
        let nonce = be32(&j, 12)?;
        let tail = last + 4;
        assert_eq!(
            be32(&j, tail + size)?,
            uj_sum(nonce, &(&j)[tail as usize..(tail + size) as usize])
        );
        let main = lp_read(&path)?;
        assert!(&main == &original);
    }
    Ok(())
}

#[test]
fn undo_delete_publication_follows_the_verified_journal_arm_main_unlink_and_directory_order()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let original = numbered_pages(12)?;
            lp_seed("/db", &original)?;
            let p = lp_open("/db", "/", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let start = trace_lines()?.len() as u64;
            lp_commit(
                p,
                3,
                8,
                b"pub!",
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            let ev = lp_events(
                start,
                &[Str::lit("/db"), Str::lit("/db-journal"), Str::lit("/")],
            )?;
            let mut kinds: Vec<Str> = Vec::new();
            for line in ev.iter() {
                let kind = if line == "write /db-journal 0 1" {
                    "arm"
                } else if line.starts_with("write /db-journal ") {
                    "write J"
                } else if line.starts_with("write /db ") {
                    "write M"
                } else if line.starts_with("trunc /db ") {
                    ""
                } else if line == "sync /db-journal" {
                    "sync J"
                } else if line == "sync /db" {
                    "sync M"
                } else if line == "sync /" {
                    "sync D"
                } else if line == "remove /db-journal" {
                    "remove J"
                } else {
                    line
                };
                if !kind.is_empty() && (kinds.is_empty() || kinds[kinds.len() - 1] != *kind) {
                    kinds.push(kind.to_text());
                }
            }
            let want = [
                "write J", "sync J", "arm", "sync J", "sync D", "write M", "sync M", "remove J",
                "sync D",
            ];
            assert_eq!(kinds.len() as u64, 9);
            for i in 0u64..9 {
                assert!(kinds[i as usize] == *want[i as usize]);
            }
            assert_eq!(&*ev[lp_last(&ev, "write /db ") as usize], "write /db 0 512");
            let main = lp_read("/db")?;
            assert!(main.len() as u64 == 12 * 512 && !lp_exists("/db-journal")?);
            assert!(&(&main)[1024 + 8..1024 + 12] == b"pub!" && be32(&main, 24)? == 1);
            assert!(&(&main)[512..1024] == &(&original)[512..1024]);
            assert!(&(&main)[1536..6144] == &(&original)[1536..6144]);
            assert!(lp_is(p, 3, 8, b"pub!")? && header(p).change_counter == 1);
            Ok(())
        }
    }
}

#[test]
fn undo_a_header_only_delete_commit_changes_only_page_1_counters_and_the_version_field()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-delhdr")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(12)?;
    lp_seed(&Str::from(format!("{dir}/db")), &original)?;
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
    let main = lp_read(&Str::from(format!("{dir}/db")))?;
    assert!(main.len() == original.len() && !lp_exists(&Str::from(format!("{dir}/db-journal")))?);
    for i in 0..main.len() as u64 {
        let header_field = (i >= 24 && i < 28) || (i >= 60 && i < 64) || (i >= 92 && i < 100);
        if !header_field {
            assert_eq!(main[i as usize], original[i as usize]);
        }
    }
    assert!(be32(&main, 60)? == 9 && be32(&main, 24)? == 1 && be32(&main, 92)? == 1);
    assert_eq!(be32(&main, 96)?, 3_055_000);
    let q = lp_open(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut q_scope = Scoped::new(q, Pager::close);
    let q = &mut *q_scope;
    assert_eq!(header(q).user_version, 9);
    Ok(())
}

#[test]
fn undo_p09_a_fault_at_every_durable_step_leaves_old_or_new_after_power_loss_never_a_mixture()
-> TestResult {
    let mut finished = false;
    for k in 1u64..48 {
        if finished {
            break;
        }
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                let original = numbered_pages(12)?;
                lp_seed("/db", &original)?;
                let mut p = lp_open("/db", "/", 4)?;
                begin(&mut p, Transaction::Explicit)?;
                vt_put(&mut p, 2, 8, b"newA")?;
                vt_put(&mut p, 11, 8, b"newB")?;
                let batch = match seal(&mut p)? {
                    Some(b) => b,
                    None => return Err(Error::Corrupt.into()),
                };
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
                let done = publish(
                    &mut p,
                    batch,
                    Settings {
                        sync: SyncPolicy::Default,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                );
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
                let log = trace_lines()?;
                let eio_at = lp_first(&log, "EIO ");
                let no_eio = eio_at == log.len() as u64;
                if matches!(done, Ok(_)) && !no_eio {
                    // Only post-commit best-effort truncation of the unlinked spill file may swallow EIO.
                    assert!(eio_at > lp_last(&log, "sync /"));
                    for li in eio_at..log.len() as u64 {
                        if log[li as usize].starts_with("EIO ") {
                            assert!(log[li as usize].starts_with("EIO trunc /.bsqlite-body."));
                        }
                    }
                }
                finished = matches!(done, Ok(_)) && no_eio;
                Pager::close(p);
                {
                    let got = disk::crash(k);
                    got
                };
                let q = lp_open("/db", "/", 4)?;
                let mut q_scope = Scoped::new(q, Pager::close);
                let q = &mut *q_scope;
                let a = lp_is(q, 2, 8, b"newA")?;
                let b = lp_is(q, 11, 8, b"newB")?;
                assert!(a == b);
                if matches!(done, Ok(_)) {
                    assert!(a);
                }
                if !a {
                    assert!(
                        lp_is(q, 2, 0, b"\x00\x00\x00\x02")?
                            && lp_is(q, 11, 0, b"\x00\x00\x00\x0b")?
                    );
                }
            }
        }
    }
    assert!(finished);
    Ok(())
}

#[test]
fn undo_hot_replay_restores_damaged_main_byte_for_byte_survives_a_second_crash_and_then_retires()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let original = numbered_pages(12)?;
            lp_seed("/db", &original)?;
            let mut p = lp_open("/db", "/", 4)?;
            let touch: Vec<u32> = vec![2, 11];
            let batch = uj_seal_pages(&mut p, &touch)?;
            let armed = arm_undo(&mut p, &batch, SyncPolicy::Default);
            abort_sealed(&mut p, batch);
            Pager::close(p);
            assert!(matches!(armed, Ok(_)) && lp_exists("/db-journal")?);
            uj_damage("/db", 12 * 512 - 1)?;
            let damaged = lp_read("/db")?;
            let mut r = lp_open("/db", "/", 4)?;
            assert!(lp_is(&mut r, 2, 0, b"\x00\x00\x00\x02")? && header(&r).page_count == 12);
            let unread = lp_read("/db")?;
            assert!(&unread == &damaged);
            {
                let got = disk::faults(SimFsFaults {
                    eio_at: 2,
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
            let first = restore_hot(&mut r);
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
            Pager::close(r);
            assert!(matches!(first, Err(_)));
            {
                let got = disk::crash(3);
                got
            };
            let s = lp_open("/db", "/", 4)?;
            let mut s_scope = Scoped::new(s, Pager::close);
            let s = &mut *s_scope;
            assert!(lp_is(s, 11, 0, b"\x00\x00\x00\x0b")?);
            restore_hot(s)?;
            let restored = lp_read("/db")?;
            assert!(&restored == &original && !lp_exists("/db-journal")?);
            assert!(lp_is(s, 2, 0, b"\x00\x00\x00\x02")?);
            Ok(())
        }
    }
}

#[test]
fn undo_inert_unarmed_journals_leave_main_visible_foreign_prefixes_refuse_unsupported() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let original = numbered_pages(12)?;
        let mut unarmed = uj_header(1, 77, 12, 512, 512);
        unarmed[0] = 0;
        for &cut in [1u64, 8, 32, 512].iter() {
            lp_seed("/db", &original)?;
            lp_seed("/db-journal", &unarmed[..cut as usize])?;
            let p = lp_open("/db", "/", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert!(matches!(p.snap.base, Base::Main) && lp_is(p, 5, 0, b"\x00\x00\x00\x05")?);
        }
        for &bad in [
            *b"\x00\x62\x61\x64",
            *b"\xd9\xd5\x05\xf9",
            *b"\x00\xd5\x05\x78",
        ]
        .iter()
        {
            lp_seed("/db-journal", &bad)?;
            assert!(
                (match 'try_3: {
                    let q = match lp_open("/db", "/", 4) {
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
        }
        Ok(())
    }
}

/// One stock record: BE page, the old bytes, the nonce checksum.
pub fn uj_record(n: u32, page: &[u8], nonce: u32) -> Bytes {
    let mut r = vec![0; 4];
    store_u32_le(&mut r, 0, n.swap_bytes());
    r.extend_from_slice(page);
    let mut tail = vec![0; 4];
    store_u32_le(&mut tail, 0, journal_sum(nonce, page).swap_bytes());
    r.extend_from_slice(&tail);
    r
}

#[test]
fn undo_a_stock_journal_with_512_byte_sectors_under_4096_byte_pages_replays_from_its_sector_boundary()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let original = lp_pages(4096, 4)?;
        let mut damaged = original.clone();
        for i in 4096u64..12288 {
            damaged[i as usize] = 0xee;
        }
        lp_seed("/db", &damaged)?;
        let mut j = uj_header(2, 99, 4, 512, 4096);
        let two = uj_record(2, &(&original)[4096..8192], 99);
        let three = uj_record(3, &(&original)[8192..12288], 99);
        j.extend_from_slice(&two);
        j.extend_from_slice(&three);
        lp_seed("/db-journal", &j)?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(matches!(p.snap.base, Base::Recovered(_)));
        assert!(lp_is(p, 2, 0, b"\x00\x00\x00\x02")? && lp_is(p, 3, 0, b"\x00\x00\x00\x03")?);
        restore_hot(p)?;
        let main = lp_read("/db")?;
        assert!(&main == &original && !lp_exists("/db-journal")?);
        Ok(())
    }
}

#[test]
fn undo_publication_refuses_a_journal_name_that_appeared_after_open_and_leaves_both_files()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let original = numbered_pages(12)?;
        lp_seed("/db", &original)?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let foreign = uj_header(1, 5, 12, 512, 512);
        lp_seed("/db-journal", &foreign)?;
        // The unslotted name is refused at the first lease check: a page
        // fault, or publication itself, whichever reaches it first.
        let done: Result<(), Error> = 'try_4: {
            match begin(p, Transaction::Auto) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match vt_put(p, 3, 8, b"nope") {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match match seal(p) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            } {
                Some(batch) => match publish(
                    p,
                    batch,
                    Settings {
                        sync: SyncPolicy::Default,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                },
                None => break 'try_4 Err(Error::Corrupt),
            }
            Ok(())
        };
        match done {
            Ok(_) => return Err(Error::Corrupt.into()),
            Err(e) => {
                assert!(matches!(e, Error::Busy));
            }
        }
        let main = lp_read("/db")?;
        let j = lp_read("/db-journal")?;
        assert!(&main == &original && &j == &foreign);
        Ok(())
    }
}

#[test]
fn undo_a_multi_segment_stock_spill_journal_replays_every_segment_from_its_own_sector() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let original = lp_pages(1024, 6)?;
        let mut damaged = original.clone();
        for i in 1024u64..6144 {
            damaged[i as usize] = 0x5a;
        }
        lp_seed("/db", &damaged)?;
        // Segment 0 at 0 holds page 2; segment 1 at the next 512-byte sector
        // holds pages 4 and 6 under its own nonce; a zeroed sector ends the chain.
        let mut j = uj_header(1, 11, 6, 512, 1024);
        let r2 = uj_record(2, &(&original)[1024..2048], 11);
        j.extend_from_slice(&r2);
        while j.len() as u64 % 512 != 0 {
            j.push(0);
        }
        let second = j.len() as u64;
        let h1 = uj_header(2, 2222, 6, 512, 1024);
        j.extend_from_slice(&h1);
        let r4 = uj_record(4, &(&original)[3072..4096], 2222);
        let r6 = uj_record(6, &(&original)[5120..6144], 2222);
        j.extend_from_slice(&r4);
        j.extend_from_slice(&r6);
        while j.len() as u64 % 512 != 0 {
            j.push(0);
        }
        let tail = vec![0; 512];
        j.extend_from_slice(&tail);
        assert_eq!(second, 2048);
        lp_seed("/db-journal", &j)?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(matches!(p.snap.base, Base::Recovered(_)));
        assert!(lp_is(p, 4, 0, b"\x00\x00\x00\x04")? && lp_is(p, 6, 0, b"\x00\x00\x00\x06")?);
        assert!(lp_is(p, 3, 0, b"\x5a\x5a\x5a\x5a")?);
        restore_hot(p)?;
        let main = lp_read("/db")?;
        assert!(!lp_exists("/db-journal")?);
        assert!(&(&main)[1024..2048] == &(&original)[1024..2048]);
        assert!(&(&main)[3072..4096] == &(&original)[3072..4096]);
        assert!(&(&main)[5120..6144] == &(&original)[5120..6144]);
        assert!(main[2048] == 0x5a && main[4096] == 0x5a);
        Ok(())
    }
}

// ---- Undo-journal regressions -----------------------------------------------
pub fn uj_kind(e: Error) -> Str {
    match e {
        Error::Corrupt => Str::lit("Corrupt"),
        Error::Unsupported => Str::lit("Unsupported"),
        Error::Truncated => Str::lit("Truncated"),
        Error::Busy => Str::lit("Busy"),
        _ => Str::lit("other"),
    }
}

/// Whether opening path is refused with exactly kind.
pub fn uj_refused(path: &str, kind: &str) -> bool {
    match 'try_5: {
        let q = match lp_open(path, "/", 4) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        Pager::close(q);
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => uj_kind(e) == *kind,
    }
}

/// A pinned Blood tagged header: tag at 28, local target at 32.
pub fn uj_tagged(tag: u32, target: u32, count: u32, original: u32, d: u32, size: u32) -> Bytes {
    let mut b = uj_header(count, 31, original, d, size);
    store_u32_le(&mut b, 28, tag.swap_bytes());
    store_u32_le(&mut b, 32, target.swap_bytes());
    b
}

/// Records for the listed pages of image, one after another.
pub fn uj_records(image: &[u8], size: u64, pages: &[u64], nonce: u32) -> Bytes {
    let mut out = Bytes::new();
    for &n in pages.iter() {
        let at = (n - 1) * size;
        let r = uj_record(n as u32, &image[at as usize..(at + size) as usize], nonce);
        out.extend_from_slice(&r);
    }
    out
}

pub fn uj_same(path: &str, want: &[u8]) -> Result<bool, Error> {
    let got = lp_read(path)?;
    Ok(&got == want)
}

/// Overwrite bytes of an existing file in place, keeping its identity.
pub fn uj_patch(path: &str, at: u64, bytes: &[u8]) -> Result<(), Error> {
    let fd = fs::open(path, OpenHow::ReadWrite).map_err(|_| Error::Io)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    write_exact(fd, at, bytes)
}

/// A hot journal of 12 pages over main with pages 1..2 zeroed and its last byte cut.
pub fn uj_hot_fixture() -> Result<Vec<u8>, Error> {
    let original = numbered_pages(12)?;
    lp_seed("/db", &original)?;
    let mut p = lp_open("/db", "/", 4)?;
    let touch: Vec<u32> = vec![2, 11];
    let batch = uj_seal_pages(&mut p, &touch)?;
    let armed = arm_undo(&mut p, &batch, SyncPolicy::Default);
    abort_sealed(&mut p, batch);
    Pager::close(p);
    if !matches!(armed, Ok(_)) {
        return Err(Error::Corrupt);
    }
    uj_damage("/db", 12 * 512 - 1)?;
    Ok(original)
}

#[test]
fn undo_p1_1_stock_persist_zeroed_headers_are_inert_and_the_next_commit_replaces_them() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let original = numbered_pages(12)?;
        // Stock PERSIST zeroes the first 28 header bytes and leaves the records.
        let mut j = uj_header(3, 55, 12, 512, 512);
        let listed: Vec<u64> = vec![2, 3, 4];
        let recs = uj_records(&original, 512, &listed, 55);
        j.extend_from_slice(&recs);
        for i in 0u64..28 {
            j[i as usize] = 0;
        }
        for &cut in [28u64, 32, 512, j.len() as u64].iter() {
            lp_seed("/db", &original)?;
            lp_seed("/db-journal", &j[..cut as usize])?;
            let p = lp_open("/db", "/", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert!(matches!(p.snap.base, Base::Main) && lp_is(p, 3, 0, b"\x00\x00\x00\x03")?);
            lp_commit(
                p,
                3,
                8,
                b"pers",
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            assert!(!lp_exists("/db-journal")? && lp_is(p, 3, 8, b"pers")?);
        }
        // A zeroed stock header that still counts records is not inert.
        let mut counted = vec![0; 512];
        store_u32_le(&mut counted, 8, 1u32.swap_bytes());
        lp_seed("/db", &original)?;
        lp_seed("/db-journal", &counted)?;
        assert!(uj_refused("/db", "Corrupt"));
        let mut foreign = vec![0; 512];
        store_u32_le(&mut foreign, 28, 0x4253_5199u32.swap_bytes());
        lp_seed("/db-journal", &foreign)?;
        assert!(uj_refused("/db", "Unsupported"));
        assert!(uj_same("/db", &original)?);
        Ok(())
    }
}

#[test]
fn undo_p0_2_a_super_journal_footer_a_corrupt_or_torn_armed_segment_2_and_foreign_tails_fail_closed()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let original = numbered_pages(12)?;
        let mut damaged = original.clone();
        for i in 512u64..1024 {
            damaged[i as usize] = 0xee;
        }
        let mut base = uj_header(1, 77, 12, 512, 512);
        let r2 = uj_record(2, &(&original)[512..1024], 77);
        base.extend_from_slice(&r2);
        while base.len() as u64 % 512 != 0 {
            base.push(0);
        }
        // Stock writeSuperJournal: BE32 lock page, name, BE32 len, BE32 sum, magic.
        let mut sj = Bytes::new();
        sj.extend_from_slice(&base);
        let mut pg_ = vec![0; 4];
        store_u32_le(&mut pg_, 0, (0x4000_0000u32 / 512 + 1).swap_bytes());
        sj.extend_from_slice(&pg_);
        sj.extend_from_slice(b"/tmp/db-mj0123ABCD");
        let mut tail = vec![0; 8];
        store_u32_le(&mut tail, 0, 18u32.swap_bytes());
        store_u32_le(&mut tail, 4, 1234u32.swap_bytes());
        sj.extend_from_slice(&tail);
        sj.extend_from_slice(&UJ_MAGIC[..8]);
        let mut bare = Bytes::new();
        bare.extend_from_slice(&base);
        bare.extend_from_slice(b"/tmp/db-mj0123ABCD\x00\x00\x00\x00\x12\x00\x00\x04\xd2");
        bare.extend_from_slice(&UJ_MAGIC[..8]);
        let mut corrupt = Bytes::new();
        corrupt.extend_from_slice(&base);
        let mut h2 = uj_header(1, 78, 12, 512, 512);
        store_u32_le(&mut h2, 20, 1000u32.swap_bytes());
        corrupt.extend_from_slice(&h2[..32]);
        let mut torn = Bytes::new();
        torn.extend_from_slice(&base);
        let h3 = uj_header(1, 78, 12, 512, 512);
        torn.extend_from_slice(&h3[..20]);
        let mut foreign = Bytes::new();
        foreign.extend_from_slice(&base);
        foreign.extend_from_slice(b"garbage!garbage!garbage!garbage!");
        let cases: Vec<(Bytes, Str)> = vec![
            (sj, Str::lit("Unsupported")),
            (bare, Str::lit("Unsupported")),
            (corrupt, Str::lit("Corrupt")),
            (torn, Str::lit("Truncated")),
            (foreign, Str::lit("Unsupported")),
        ];
        for c in cases.iter() {
            lp_seed("/db", &damaged)?;
            lp_seed("/db-journal", &c.0)?;
            assert!(uj_refused("/db", &c.1));
            assert!(uj_same("/db", &damaged)?);
            assert!(uj_same("/db-journal", &c.0)?);
        }
        // The same chain ended by an inert zero sector still recovers.
        let mut clean = Bytes::new();
        clean.extend_from_slice(&base);
        let pad = vec![0; 512];
        clean.extend_from_slice(&pad);
        lp_seed("/db", &damaged)?;
        lp_seed("/db-journal", &clean)?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        restore_hot(p)?;
        assert!(uj_same("/db", &original)? && !lp_exists("/db-journal")?);
        Ok(())
    }
}

#[test]
fn undo_p0_2_p09_a_short_main_needs_every_missing_original_page_in_the_journal_never_zero_fill()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Regression reproducer: 263 pages of 512 bytes, page 263 ends in 0xab,
        // journal 1..128 plus 263, main cut by one byte.
        let mut original = lp_pages(512, 263)?;
        original[(263 * 512 - 1) as usize] = 0xab;
        let mut listed: Vec<u64> = Vec::new();
        for n in 1u64..129 {
            listed.push(n);
        }
        listed.push(263);
        let mut j = uj_header(129, 4242, 263, 512, 512);
        let recs = uj_records(&original, 512, &listed, 4242);
        j.extend_from_slice(&recs);
        let short = &(&original)[..(263 * 512 - 1) as usize];
        lp_seed("/db", short)?;
        lp_seed("/db-journal", &j)?;
        let mut p = lp_open("/db", "/", 4)?;
        assert!(matches!(p.snap.base, Base::Recovered(_)) && lp_is(&mut p, 263, 511, b"\xab")?);
        // The replay-mode reader proves the same coverage with claim bits.
        p.work.limits.flat_keys = 4;
        let Some(again) = scan_hot(&mut p)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(matches!(again.map, PageLookup::Replay(_)));
        Pager::close(p);
        // Forge the last record's page number 263 -> 262; its checksum stays valid.
        let last = 512 + 128 * 520;
        let mut forged = j.clone();
        store_u32_le(&mut forged, last, 262u32.swap_bytes());
        lp_seed("/db-journal", &forged)?;
        assert!(uj_refused("/db", "Corrupt"));
        assert!(uj_same("/db", short)? && uj_same("/db-journal", &forged)?);
        // A duplicate page is never Corrupt in either directory mode: hot
        // playback writes every valid record in order, so its last record wins.
        lp_seed("/db", &original)?;
        lp_seed("/db-journal", &j)?;
        let q = lp_open("/db", "/", 4)?;
        let mut q_scope = Scoped::new(q, Pager::close);
        let q = &mut *q_scope;
        q.work.limits.flat_keys = 4;
        uj_patch("/db-journal", last, b"\x00\x00\x00\x05")?;
        let Some(dupe) = scan_hot(q)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(matches!(dupe.map, PageLookup::Replay(_)));
        let idx = lp_open("/db", "/", 4)?;
        let mut idx_scope = Scoped::new(idx, Pager::close);
        let idx = &mut *idx_scope;
        match idx.snap.base {
            Base::Recovered(rec) => {
                assert!(matches!(rec.map, PageLookup::Indexed(_)));
            }
            _ => return Err(Error::Corrupt.into()),
        }
        // The valid journal over the short main restores the lost byte.
        lp_seed("/db", short)?;
        lp_seed("/db-journal", &j)?;
        let r = lp_open("/db", "/", 4)?;
        let mut r_scope = Scoped::new(r, Pager::close);
        let r = &mut *r_scope;
        restore_hot(r)?;
        assert!(uj_same("/db", &original)?);
        Ok(())
    }
}

#[test]
fn undo_p0_3_a_commit_over_an_unrestored_hot_journal_restores_main_first_and_publishes()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let original = uj_hot_fixture()?;
            let p = lp_open("/db", "/", 4)?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            assert!(matches!(p.snap.base, Base::Recovered(_)));
            let start = trace_lines()?.len() as u64;
            lp_commit(
                p,
                3,
                8,
                b"post",
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            assert!(
                matches!(p.phase, Phase::Snapshot)
                    && matches!(p.snap.base, Base::Main)
                    && !lp_exists("/db-journal")?
            );
            let ev = lp_events(
                start,
                &[Str::lit("/db"), Str::lit("/db-journal"), Str::lit("/")],
            )?;
            // The old journal is retired after main is restored and drained,
            // before the new journal is written.
            let gone = lp_first(&ev, "remove /db-journal");
            assert!(lp_first(&ev, "write /db ") < gone && lp_first(&ev, "sync /db") < gone);
            assert!(gone < lp_first(&ev, "write /db-journal "));
            let main = lp_read("/db")?;
            assert_eq!(main.len() as u64, 12 * 512);
            assert!(&(&main)[512..1024] == &(&original)[512..1024]);
            assert!(&(&main)[1024 + 8..1024 + 12] == b"post");
            assert!(&(&main)[5120..6144] == &(&original)[5120..6144]);
            let q = lp_open("/db", "/", 4)?;
            let mut q_scope = Scoped::new(q, Pager::close);
            let q = &mut *q_scope;
            assert!(
                lp_is(q, 2, 0, b"\x00\x00\x00\x02")?
                    && lp_is(q, 3, 8, b"post")?
                    && header(q).change_counter == 1
            );
            Ok(())
        }
    }
}

#[test]
fn undo_p0_3_a_mode_switch_over_an_unrestored_hot_journal_restores_it_before_any_wal_exists()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let original = uj_hot_fixture()?;
        let p = lp_open("/db", "/", 4)?;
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
        assert!(!lp_exists("/db-journal")? && matches!(p.phase, Phase::Snapshot));
        let main = lp_read("/db")?;
        assert!(main[18] == 2 && main[19] == 2 && main.len() as u64 == 12 * 512);
        assert!(&(&main)[512..6144] == &(&original)[512..6144]);
        assert!((!lp_exists("/db-wal")? || lp_read("/db-wal")?.is_empty()));
        lp_commit(
            p,
            4,
            8,
            b"walw",
            Settings {
                sync: SyncPolicy::Full,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?;
        assert_eq!(wal_pages(p), 1);
        Ok(())
    }
}

#[test]
fn undo_p1_3_pinned_tagged_journals_recover_only_with_their_exact_layout() -> TestResult {
    {
        let _fs = MemRoot::new();

        // 0x42535101: sector 4096, every page 1..N in order.
        let full = numbered_pages(12)?;
        let mut damaged = full.clone();
        for i in 0u64..2048 {
            damaged[i as usize] = 0x77;
        }
        let mut all: Vec<u64> = Vec::new();
        for n in 1u64..13 {
            all.push(n);
        }
        let mut good = uj_tagged(0x4253_5101, 0, 12, 12, 4096, 512);
        let good_recs = uj_records(&full, 512, &all, 31);
        good.extend_from_slice(&good_recs);
        lp_seed("/db", &damaged)?;
        lp_seed("/db-journal", &good)?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        restore_hot(p)?;
        assert!(uj_same("/db", &full)? && !lp_exists("/db-journal")?);
        let mut swapped = good.clone();
        store_u32_le(&mut swapped, 4096 + 520, 3u32.swap_bytes());
        store_u32_le(&mut swapped, 4096 + 2 * 520, 2u32.swap_bytes());
        let mut short = uj_tagged(0x4253_5101, 0, 11, 12, 4096, 512);
        let short_recs = uj_records(&full, 512, &(&all)[..11], 31);
        short.extend_from_slice(&short_recs);
        let mut sector = uj_tagged(0x4253_5101, 0, 12, 12, 512, 512);
        sector.extend_from_slice(&good_recs);
        let mut longer = good.clone();
        let pad = vec![0; 512];
        longer.extend_from_slice(&pad);
        // 0x42535102: sector 65536, records 1..16 then 33..48 for target 40.
        let local = lp_pages(4096, 50)?;
        let mut ldamaged = local.clone();
        for i in 0u64..4096 {
            ldamaged[i as usize] = 0x66;
        }
        let mut order: Vec<u64> = Vec::new();
        for n in 1u64..17 {
            order.push(n);
        }
        for n in 33u64..49 {
            order.push(n);
        }
        let mut lgood = uj_tagged(0x4253_5102, 40, 32, 50, 65536, 4096);
        let lrecs = uj_records(&local, 4096, &order, 31);
        lgood.extend_from_slice(&lrecs);
        lp_seed("/ldb", &ldamaged)?;
        lp_seed("/ldb-journal", &lgood)?;
        let l = lp_open("/ldb", "/", 4)?;
        let mut l_scope = Scoped::new(l, Pager::close);
        let l = &mut *l_scope;
        assert!(matches!(l.snap.base, Base::Recovered(_)) && lp_is(l, 40, 0, b"\x00\x00\x00\x28")?);
        restore_hot(l)?;
        assert!(uj_same("/ldb", &local)? && !lp_exists("/ldb-journal")?);
        // Malformed local journal: 512-byte sector, one record.
        let mut one = uj_tagged(0x4253_5102, 40, 1, 50, 512, 4096);
        let first_only: Vec<u64> = vec![1];
        let one_rec = uj_records(&local, 4096, &first_only, 31);
        one.extend_from_slice(&one_rec);
        let mut ordinal = lgood.clone();
        store_u32_le(&mut ordinal, 65536 + 16 * 4104, 18u32.swap_bytes());
        // The old page 1 must describe exactly the replayed extent.
        let mut stale = local.clone();
        stale[31] = 49;
        let mut lheader = uj_tagged(0x4253_5102, 40, 32, 50, 65536, 4096);
        let stale_recs = uj_records(&stale, 4096, &order, 31);
        lheader.extend_from_slice(&stale_recs);
        let mut unknown = good.clone();
        store_u32_le(&mut unknown, 28, 0x4253_5103u32.swap_bytes());
        let cases: Vec<(Str, Bytes, Str)> = vec![
            (Str::lit("/db"), swapped, Str::lit("Corrupt")),
            (Str::lit("/db"), short, Str::lit("Corrupt")),
            (Str::lit("/db"), sector, Str::lit("Corrupt")),
            (Str::lit("/db"), longer, Str::lit("Corrupt")),
            (Str::lit("/db"), unknown, Str::lit("Unsupported")),
            (Str::lit("/ldb"), one, Str::lit("Corrupt")),
            (Str::lit("/ldb"), ordinal, Str::lit("Corrupt")),
            (Str::lit("/ldb"), lheader, Str::lit("Corrupt")),
        ];
        for c in cases.iter() {
            let image = if c.0 == "/db" { &damaged } else { &ldamaged };
            lp_seed(&c.0, image)?;
            lp_seed(&Str::from(format!("{}-journal", c.0)), &c.1)?;
            assert!(uj_refused(&c.0, &c.2));
            assert!(
                uj_same(&c.0, image)? && uj_same(&Str::from(format!("{}-journal", c.0)), &c.1)?
            );
        }
        Ok(())
    }
}

// ---- Additional undo-journal regressions ------------------------------------
/// An armed genesis journal: zero original pages, zero records, 64 KiB sector.
pub fn uj_genesis_journal() -> Bytes {
    uj_header(0, 5, 0, 65536, 4096)
}

pub fn uj_durable(path: &str) -> Result<(), Error> {
    let fd = fs::open(path, OpenHow::ReadWrite).map_err(|_| Error::Io)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    stable(fd)?;
    sync_parent(path)
}

/// One header-only commit of user_version v with the k-th durable effect failing.
pub fn uj_genesis_commit(v: u32, k: u64) -> Result<bool, Error> {
    let mut p = lp_open("/db", "/", 4)?;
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
    let done = 'try_6: {
        match begin(&mut p, Transaction::Auto) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        let mut h = header(&p);
        h.user_version = v;
        match edit_header(&mut p, h) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        match match seal(&mut p) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        } {
            Some(batch) => match publish(
                &mut p,
                batch,
                Settings {
                    sync: SyncPolicy::Default,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            },
            None => break 'try_6 Err(Error::Corrupt),
        }
        Ok(())
    };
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
    Pager::close(p);
    Ok(matches!(done, Ok(_)))
}

/// One header-only commit of user_version v through the public store API.
pub fn uj_commit_version(p: &mut Pager, v: u32) -> Result<(), Error> {
    begin(p, Transaction::Auto)?;
    let mut h = header(p);
    h.user_version = v;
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
        ),
        None => Err(Error::Corrupt),
    }
}

/// The user_version a fresh opener sees: a virtual genesis reads 0.
pub fn uj_seen_version() -> Result<u32, Error> {
    let q = lp_open("/db", "/", 4)?;
    let mut q_scope = Scoped::new(q, Pager::close);
    let q = &mut *q_scope;
    Ok(header(q).user_version)
}

#[test]
fn undo_r2_p0_1_a_torn_genesis_main_beside_its_armed_journal_is_truncated_before_the_journal_goes()
-> TestResult {
    for k in 0u64..12 {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                let mut torn = Bytes::new();
                for _ in 0u64..625 {
                    torn.extend_from_slice(b"\xde\xad\xbe\xef");
                }
                lp_seed("/db", &torn)?;
                uj_durable("/db")?;
                let j = uj_genesis_journal();
                lp_seed("/db-journal", &j)?;
                uj_durable("/db-journal")?;
                let start = trace_lines()?.len() as u64;
                let ok = uj_genesis_commit(9, k)?;
                let ev = lp_events(
                    start,
                    &[Str::lit("/db"), Str::lit("/db-journal"), Str::lit("/")],
                )?;
                let cut = lp_first(&ev, "trunc /db 0");
                let gone = lp_first(&ev, "remove /db-journal");
                // main is truncated and drained before the armed journal is unlinked.
                if gone < ev.len() as u64 {
                    assert!(cut < gone && lp_first(&ev, "sync /db") < gone);
                }
                if k == 0 {
                    assert!(ok);
                }
                {
                    let got = disk::crash(k);
                    got
                };
                let main = lp_read("/db")?;
                // Never torn bytes without the journal that explains them.
                assert!((lp_exists("/db-journal")? || main.is_empty() || be32(&main, 60)? == 9));
                let v = uj_seen_version()?;
                assert!((v == 0 || v == 9));
                if ok {
                    assert_eq!(v, 9);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn undo_r2_p0_1_a_crashed_genesis_commit_is_never_resurrected_by_a_later_failed_commit()
-> TestResult {
    for k1 in 1u64..12 {
        for k2 in 1u64..8 {
            {
                let _layer_0 = provide_disk(TraceDisk::provide());

                {
                    let _layer_0 = heme_rt::sys::SimFs::provide();

                    lp_seed("/db", b"")?;
                    uj_durable("/db")?;
                    let first = uj_genesis_commit(7, k1)?;
                    {
                        let got = disk::crash(k1);
                        got
                    };
                    let before = uj_seen_version()?;
                    assert!((before == 0 || before == 7));
                    if first {
                        assert_eq!(before, 7);
                    }
                    let second = uj_genesis_commit(9, k2)?;
                    {
                        let got = disk::crash(k2);
                        got
                    };
                    let after = uj_seen_version()?;
                    assert!((after == before || after == 9));
                    if second {
                        assert_eq!(after, 9);
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn undo_r2_p1_1_restore_hot_refuses_inside_a_transaction_or_without_exclusive_access_and_never_touches_a_stored_main()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let original = numbered_pages(12)?;
        lp_seed("/db", &original)?;
        let p = lp_open("/db", "/", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        begin(p, Transaction::Explicit)?;
        assert!(
            (match 'try_7: {
                match restore_hot(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Transaction),
            })
        );
        abort(p)?;
        p.lease.access = Access::Reader;
        assert!(
            (match 'try_8: {
                match restore_hot(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Transaction),
            })
        );
        p.lease.access = Access::Exclusive;
        // A zero-page journal beside a stored main is not this handle's genesis.
        let j = uj_genesis_journal();
        lp_seed("/db-journal", &j)?;
        p.files.journal = Some(test_slot("/db-journal")?);
        restore_hot(p)?;
        assert!(uj_same("/db", &original)? && uj_same("/db-journal", &j)?);
        assert!(matches!(p.snap.base, Base::Main));
        Ok(())
    }
}

pub fn uj_sync_trace(policy: SyncPolicy) -> Result<Vec<Str>, Error> {
    let original = numbered_pages(12)?;
    lp_seed("/db", &original)?;
    let p = lp_open("/db", "/", 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let start = trace_lines()?.len() as u64;
    lp_commit(
        p,
        3,
        8,
        b"pub!",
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
        &[Str::lit("/db"), Str::lit("/db-journal"), Str::lit("/")],
    )?;
    let mut kinds: Vec<Str> = Vec::new();
    for line in ev.iter() {
        let kind = if line == "write /db-journal 0 1" {
            "arm"
        } else if line.starts_with("write /db-journal ") {
            "write J"
        } else if line.starts_with("write /db ") {
            "write M"
        } else if line.starts_with("trunc /db ") {
            ""
        } else if line == "sync /db-journal" {
            "sync J"
        } else if line == "sync /db" {
            "sync M"
        } else if line == "sync /" {
            "sync D"
        } else if line == "remove /db-journal" {
            "remove J"
        } else {
            line
        };
        if !kind.is_empty() && (kinds.is_empty() || kinds[kinds.len() - 1] != *kind) {
            kinds.push(kind.to_text());
        }
    }
    Ok(kinds)
}

#[test]
fn undo_delete_honors_synchronous_full_extra_5_syncs_normal_3_syncs_and_off_0_syncs() -> TestResult
{
    let full: Vec<Str> = vec![
        Str::lit("write J"),
        Str::lit("sync J"),
        Str::lit("arm"),
        Str::lit("sync J"),
        Str::lit("sync D"),
        Str::lit("write M"),
        Str::lit("sync M"),
        Str::lit("remove J"),
        Str::lit("sync D"),
    ];
    let normal: Vec<Str> = vec![
        Str::lit("write J"),
        Str::lit("arm"),
        Str::lit("sync J"),
        Str::lit("sync D"),
        Str::lit("write M"),
        Str::lit("sync M"),
        Str::lit("remove J"),
    ];
    let off: Vec<Str> = vec![
        Str::lit("write J"),
        Str::lit("arm"),
        Str::lit("write M"),
        Str::lit("remove J"),
    ];
    for &policy in [
        SyncPolicy::Full,
        SyncPolicy::Extra,
        SyncPolicy::Default,
        SyncPolicy::Normal,
        SyncPolicy::Off,
    ]
    .iter()
    {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                let got = uj_sync_trace(policy)?;
                let want = match policy {
                    SyncPolicy::Normal => &normal,
                    SyncPolicy::Off => &off,
                    _ => &full,
                };
                assert_eq!(got.len() as u64, want.len() as u64);
                for i in 0..want.len() as u64 {
                    assert_eq!(&*got[i as usize], &*want[i as usize]);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn undo_1_mib_publication_run_coalesces_multi_sector_writes_preserves_extra_verification_and_shrink_tail()
-> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let size = 512u64;
            let n = 400u64;
            let image = lp_pages(size, n)?;
            lp_seed("/db", &image)?;
            let old = lp_read("/db")?;
            let mut p = lp_open("/db", "/", 16)?;
            begin(&mut p, Transaction::Explicit)?;
            for pg in 2u32..321 {
                vt_put(&mut p, pg, 8, b"bulk")?;
            }
            set_extent(&mut p, 320)?;
            let start = trace_lines()?.len() as u64;
            let batch = match seal(&mut p)? {
                Some(b) => b,
                None => return Err(Error::Corrupt.into()),
            };
            publish(
                &mut p,
                batch,
                Settings {
                    sync: SyncPolicy::Extra,
                    threshold: 1000,
                    fullfsync: false,
                    exclusive: false,
                    temp_store: 0,
                },
            )?;
            assert_eq!(p.io.batch.len() as u64, 0);
            Pager::close(p);
            let ev = lp_events(
                start,
                &[Str::lit("/db"), Str::lit("/db-journal"), Str::lit("/")],
            )?;
            let mut j_writes = 0u64;
            let mut m_writes = 0u64;
            for line in ev.iter() {
                if line.starts_with("write /db-journal ") {
                    j_writes += 1;
                }
                if line.starts_with("write /db ") {
                    m_writes += 1;
                }
            }
            // Header + page 1 + one coalesced 2..400 run (including truncated tail) + 1-byte arm = 4.
            assert_eq!(j_writes, 4);
            // One coalesced 2..320 run + page 1 last = 2.
            assert_eq!(m_writes, 2);
            assert_eq!(&*ev[lp_last(&ev, "write /db ") as usize], "write /db 0 512");
            let main = lp_read("/db")?;
            assert_eq!(main.len() as u64, 320 * size);
            for pg in 2u64..321 {
                let at = (pg - 1) * size;
                assert!(&(&main)[(at + 8) as usize..(at + 12) as usize] == b"bulk");
                assert!(
                    &(&main)[(at + 12) as usize..(at + size) as usize]
                        == &(&old)[(at + 12) as usize..(at + size) as usize]
                );
            }
            Ok(())
        }
    }
}

#[test]
fn undo_journal_uj_replay_genesis_retires_uj_count_eof_and_priorfull_zero_record_genesis_journals()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // .Stock armed genesis beside a torn non-empty main: original 0, count EOF, one 64 KiB sector.
        let eof_genesis = uj_header(0xffff_ffff, 5, 0, 65536, 4096);
        lp_seed("/sdb", b"\xde\xad\xbe\xef")?;
        lp_seed("/sdb-journal", &eof_genesis)?;
        let s = lp_open("/sdb", "/", 4)?;
        let mut s_scope = Scoped::new(s, Pager::close);
        let s = &mut *s_scope;
        assert!(matches!(s.snap.base, Base::Virtual) && header(s).user_version == 0);
        uj_commit_version(s, 9)?;
        assert!(!lp_exists("/sdb-journal")? && header(s).user_version == 9);
        // The same stock genesis retires on PRAGMA journal_mode=WAL.
        lp_seed("/swal", b"\xde\xad\xbe\xef")?;
        lp_seed("/swal-journal", &eof_genesis)?;
        let sw = lp_open("/swal", "/", 4)?;
        let mut sw_scope = Scoped::new(sw, Pager::close);
        let sw = &mut *sw_scope;
        let mut cfg = Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        };
        change_mode(sw, MainMode::Wal, &mut cfg)?;
        assert!(!lp_exists("/swal-journal")? && matches!(sw.phase, Phase::Snapshot));
        assert!(
            matches!(sw.snap.base, Base::Wal(_))
                && matches!(journal_mode(header(sw)), MainMode::Wal)
        );
        // .PriorFull armed genesis: original 0, count 0, 4096-byte sector.
        let full_genesis = uj_tagged(0x4253_5101, 0, 0, 0, 4096, 4096);
        lp_seed("/fdb", b"\xde\xad\xbe\xef")?;
        lp_seed("/fdb-journal", &full_genesis)?;
        let f = lp_open("/fdb", "/", 4)?;
        let mut f_scope = Scoped::new(f, Pager::close);
        let f = &mut *f_scope;
        assert!(matches!(f.snap.base, Base::Virtual) && header(f).user_version == 0);
        uj_commit_version(f, 7)?;
        assert!(!lp_exists("/fdb-journal")? && header(f).user_version == 7);
        lp_seed("/fwal", b"\xde\xad\xbe\xef")?;
        lp_seed("/fwal-journal", &full_genesis)?;
        let fw = lp_open("/fwal", "/", 4)?;
        let mut fw_scope = Scoped::new(fw, Pager::close);
        let fw = &mut *fw_scope;
        let mut fcfg = Settings {
            sync: SyncPolicy::Default,
            threshold: 1000,
            fullfsync: false,
            exclusive: false,
            temp_store: 0,
        };
        change_mode(fw, MainMode::Wal, &mut fcfg)?;
        assert!(!lp_exists("/fwal-journal")? && matches!(fw.phase, Phase::Snapshot));
        assert!(
            matches!(fw.snap.base, Base::Wal(_))
                && matches!(journal_mode(header(fw)), MainMode::Wal)
        );
        // A UJ_COUNT_EOF journal with a record is not genesis.
        let mut extra = uj_header(0xffff_ffff, 5, 0, 65536, 4096);
        let page = vec![0; 4096];
        let rec = uj_record(2, &page, 5);
        extra.extend_from_slice(&rec);
        lp_seed("/ndb", b"")?;
        let n = lp_open("/ndb", "/", 4)?;
        let mut n_scope = Scoped::new(n, Pager::close);
        let n = &mut *n_scope;
        lp_seed("/ndb-journal", &extra)?;
        n.files.journal = Some(test_slot("/ndb-journal")?);
        assert!(
            (match 'try_9: {
                let _ = match uj_replay_genesis(n) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(lp_exists("/ndb-journal")? && lp_read("/ndb")?.is_empty());
        // A local tagged journal cannot be genesis: uj_tagged_layout rejects zero pages.
        let local = uj_tagged(0x4253_5102, 2, 0, 0, 65536, 4096);
        lp_seed("/ldb", b"")?;
        let l = lp_open("/ldb", "/", 4)?;
        let mut l_scope = Scoped::new(l, Pager::close);
        let l = &mut *l_scope;
        lp_seed("/ldb-journal", &local)?;
        l.files.journal = Some(test_slot("/ldb-journal")?);
        assert!(
            (match 'try_10: {
                let _ = match uj_replay_genesis(l) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(lp_exists("/ldb-journal")? && lp_read("/ldb")?.is_empty());
        // A .PriorFull genesis header must end exactly at its sector.
        let mut bad = full_genesis.clone();
        let pad = vec![0; 512];
        bad.extend_from_slice(&pad);
        lp_seed("/bdb", b"")?;
        let b = lp_open("/bdb", "/", 4)?;
        let mut b_scope = Scoped::new(b, Pager::close);
        let b = &mut *b_scope;
        lp_seed("/bdb-journal", &bad)?;
        b.files.journal = Some(test_slot("/bdb-journal")?);
        assert!(
            (match 'try_11: {
                let _ = match uj_replay_genesis(b) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(lp_exists("/bdb-journal")? && lp_read("/bdb")?.is_empty());
        // UJ_COUNT_EOF refuses unaligned trailing bytes as truncated on a torn non-empty main.
        let mut unaligned = uj_header(0xffff_ffff, 5, 0, 65536, 4096);
        unaligned.push(0);
        lp_seed("/udb", b"\xde\xad\xbe\xef")?;
        lp_seed("/udb-journal", &unaligned)?;
        assert!(uj_refused("/udb", "Truncated"));
        assert!(lp_exists("/udb-journal")? && uj_same("/udb-journal", &unaligned)?);
        // A direct uj_replay_genesis on the same unaligned EOF tail fails Truncated
        // and leaves the journal untouched.
        lp_seed("/tdb", b"")?;
        let ut = lp_open("/tdb", "/", 4)?;
        let mut ut_scope = Scoped::new(ut, Pager::close);
        let ut = &mut *ut_scope;
        lp_seed("/tdb-journal", &unaligned)?;
        ut.files.journal = Some(test_slot("/tdb-journal")?);
        assert!(
            (match 'try_12: {
                let _ = match uj_replay_genesis(ut) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        assert!(
            lp_exists("/tdb-journal")?
                && uj_same("/tdb-journal", &unaligned)?
                && lp_read("/tdb")?.is_empty()
        );
        // A multi-segment zero-record .Stock genesis journal retires as a whole.
        let mut multi = uj_header(0, 5, 0, 512, 4096);
        let seg2 = uj_header(0, 9, 0, 512, 4096);
        multi.extend_from_slice(&seg2);
        lp_seed("/mdb", b"")?;
        let m = lp_open("/mdb", "/", 4)?;
        let mut m_scope = Scoped::new(m, Pager::close);
        let m = &mut *m_scope;
        lp_seed("/mdb-journal", &multi)?;
        m.files.journal = Some(test_slot("/mdb-journal")?);
        assert!(uj_replay_genesis(m)?);
        assert!(!lp_exists("/mdb-journal")? && lp_read("/mdb")?.is_empty());
        // A multi-segment .Stock genesis whose second segment is UJ_COUNT_EOF
        // with zero records also retires.
        let mut eof_multi = uj_header(0, 5, 0, 512, 4096);
        let eof_seg2 = uj_header(0xffff_ffff, 9, 0, 512, 4096);
        eof_multi.extend_from_slice(&eof_seg2);
        lp_seed("/edb", b"")?;
        let em = lp_open("/edb", "/", 4)?;
        let mut em_scope = Scoped::new(em, Pager::close);
        let em = &mut *em_scope;
        lp_seed("/edb-journal", &eof_multi)?;
        em.files.journal = Some(test_slot("/edb-journal")?);
        assert!(uj_replay_genesis(em)?);
        assert!(!lp_exists("/edb-journal")? && lp_read("/edb")?.is_empty());
        // A second segment that disagrees on original is not genesis.
        let mut wrong_orig = uj_header(0, 5, 0, 512, 4096);
        let orig_seg2 = uj_header(0, 9, 1, 512, 4096);
        wrong_orig.extend_from_slice(&orig_seg2);
        lp_seed("/odb", b"")?;
        let mo = lp_open("/odb", "/", 4)?;
        let mut mo_scope = Scoped::new(mo, Pager::close);
        let mo = &mut *mo_scope;
        lp_seed("/odb-journal", &wrong_orig)?;
        mo.files.journal = Some(test_slot("/odb-journal")?);
        assert!(
            (match 'try_13: {
                let _ = match uj_replay_genesis(mo) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(
            lp_exists("/odb-journal")?
                && uj_same("/odb-journal", &wrong_orig)?
                && lp_read("/odb")?.is_empty()
        );
        // A tagged second segment cannot continue a stock genesis chain.
        let mut nonstock = uj_header(0, 5, 0, 512, 4096);
        let pfull_seg2 = uj_tagged(0x4253_5101, 0, 0, 0, 4096, 4096);
        nonstock.extend_from_slice(&pfull_seg2);
        lp_seed("/gdb", b"")?;
        let ng = lp_open("/gdb", "/", 4)?;
        let mut ng_scope = Scoped::new(ng, Pager::close);
        let ng = &mut *ng_scope;
        lp_seed("/gdb-journal", &nonstock)?;
        ng.files.journal = Some(test_slot("/gdb-journal")?);
        assert!(
            (match 'try_14: {
                let _ = match uj_replay_genesis(ng) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(
            lp_exists("/gdb-journal")?
                && uj_same("/gdb-journal", &nonstock)?
                && lp_read("/gdb")?.is_empty()
        );
        // A second segment holding a record is not a zero-record genesis chain.
        let mut nonempty = uj_header(0, 5, 0, 512, 4096);
        let rec_seg2 = uj_header(1, 9, 0, 512, 4096);
        let one_page = vec![0; 4096];
        let one_rec = uj_record(2, &one_page, 9);
        nonempty.extend_from_slice(&rec_seg2);
        nonempty.extend_from_slice(&one_rec);
        lp_seed("/rdb", b"")?;
        let rn = lp_open("/rdb", "/", 4)?;
        let mut rn_scope = Scoped::new(rn, Pager::close);
        let rn = &mut *rn_scope;
        lp_seed("/rdb-journal", &nonempty)?;
        rn.files.journal = Some(test_slot("/rdb-journal")?);
        assert!(
            (match 'try_15: {
                let _ = match uj_replay_genesis(rn) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(
            lp_exists("/rdb-journal")?
                && uj_same("/rdb-journal", &nonempty)?
                && lp_read("/rdb")?.is_empty()
        );
        // A super-journal footer refuses Unsupported directly on uj_replay_genesis.
        let mut sup = uj_header(0, 5, 0, 512, 4096);
        sup.extend_from_slice(&UJ_MAGIC[..8]);
        lp_seed("/pdb", b"")?;
        let sp = lp_open("/pdb", "/", 4)?;
        let mut sp_scope = Scoped::new(sp, Pager::close);
        let sp = &mut *sp_scope;
        lp_seed("/pdb-journal", &sup)?;
        sp.files.journal = Some(test_slot("/pdb-journal")?);
        assert!(
            (match 'try_16: {
                let _ = match uj_replay_genesis(sp) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Unsupported),
            })
        );
        assert!(
            lp_exists("/pdb-journal")?
                && uj_same("/pdb-journal", &sup)?
                && lp_read("/pdb")?.is_empty()
        );
        Ok(())
    }
}

pub struct FsDenyRemove {
    kind: IoKind,
}
impl FsDenyRemove {
    pub fn provide(kind: IoKind) -> Rc<Self> {
        Rc::new(Self { kind })
    }
}
impl FsLayer for FsDenyRemove {
    fn remove(&self, path: &str) -> Result<(), IoError> {
        Err(io_error(self.kind, path))
    }
}

pub fn open_table_count(path: &str, access: Access) -> Result<i64, Error> {
    let db = if matches!(access, Access::Reader) {
        Database::open(path)?
    } else {
        Database::open_writer(path, "/")?
    };
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    wr_int(db, "SELECT count(*) FROM sqlite_master")
}

pub fn make_ghost_journal(path: &str, scratch: &str) -> Result<Bytes, Error> {
    {
        let src = Database::open_writer(path, scratch)?;
        let mut src_scope = Scoped::new(src, Database::close);
        let src = &mut *src_scope;
        let _ = src.exec("CREATE TABLE ghost(x INT); INSERT INTO ghost VALUES (42)")?;
    }
    let image = lp_read(path)?;
    let pages = image.len() as u64 / 4096;
    let mut listed: Vec<u64> = Vec::new();
    for n in 1..(pages + 1) {
        listed.push(n);
    }
    let mut journal = uj_header(pages as u32, 77, pages as u32, 512, 4096);
    let recs = uj_records(&image, 4096, &listed, 77);
    journal.push_bytes(&recs);
    Ok(journal)
}

#[test]
fn empty_database_drains_unsynced_truncate_before_removing_stale_journal() -> TestResult {
    for seed in 0u64..4 {
        {
            let _layer_0 = provide_disk(TraceDisk::provide());

            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                let mut torn = Bytes::new();
                for _ in 0u64..625 {
                    torn.push_bytes(b"\xde\xad\xbe\xef");
                }
                let j = uj_genesis_journal();
                lp_seed("/db", &torn)?;
                uj_durable("/db")?;
                lp_seed("/db-journal", &j)?;
                uj_durable("/db-journal")?;
                // Simulate uj_replay_genesis truncating main to 0 and stopping before sync.
                ww_cut_volatile("/db")?;
                let start = trace_lines()?.len() as u64;
                assert_eq!(open_table_count("/db", Access::Exclusive)?, 0);
                let ev = lp_events(
                    start,
                    &[Str::lit("/db"), Str::lit("/db-journal"), Str::lit("/")],
                )?;
                assert!(lp_first(&ev, "sync /db") < lp_first(&ev, "remove /db-journal"));
                // Deferred path through restore_hot / retire_virtual_journal also drains main first.
                lp_seed("/db2", &torn)?;
                uj_durable("/db2")?;
                ww_cut_volatile("/db2")?;
                {
                    let p = lp_open("/db2", "/", 4)?;
                    let mut p_scope = Scoped::new(p, Pager::close);
                    let p = &mut *p_scope;
                    lp_seed("/db2-journal", &j)?;
                    uj_durable("/db2-journal")?;
                    p.files.journal = Some(test_slot("/db2-journal")?);
                    let start2 = trace_lines()?.len() as u64;
                    restore_hot(p)?;
                    let ev2 = lp_events(
                        start2,
                        &[Str::lit("/db2"), Str::lit("/db2-journal"), Str::lit("/")],
                    )?;
                    assert!(lp_first(&ev2, "sync /db2") < lp_first(&ev2, "remove /db2-journal"));
                }
                {
                    let got = disk::crash(seed);
                    got
                };
                assert!(!lp_exists("/db-journal")?);
                assert_eq!(lp_read("/db")?.len() as u64, 0);
                assert!(!lp_exists("/db2-journal")?);
                assert_eq!(lp_read("/db2")?.len() as u64, 0);
            }
        }
    }
    Ok(())
}

#[test]
fn empty_database_writer_defers_stale_journal_unlink_while_a_reader_holds_a_shared_lock()
-> TestResult {
    if !rollback_dynamic_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-empty-sc")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let hot = make_ghost_journal(&format!("{dir}/src.db"), dir)?;
        let path = format!("{dir}/j.db");
        lp_seed(&path, b"")?;
        lp_seed(&format!("{path}-journal"), &hot)?;
        let rw = {
            let ro = Database::open(&path)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let _ = ro.exec("BEGIN")?;
            assert_eq!(wr_int(ro, "SELECT count(*) FROM sqlite_master")?, 0);
            let mut w = Database::open_writer(&path, dir)?;
            let mut w = Scoped::new(w, Database::close);
            assert!(lp_exists(&format!("{path}-journal"))?);
            assert_eq!(wr_int(ro, "SELECT count(*) FROM sqlite_master")?, 0);
            let _ = w.exec("BEGIN")?;
            assert_eq!(wr_int(&mut w, "SELECT count(*) FROM sqlite_master")?, 0);
            w.release()
        };
        let mut rw_scope = Scoped::new(rw, Database::close);
        let rw = &mut *rw_scope;
        let _ = rw.exec("CREATE TABLE fresh(a INT); COMMIT")?;
        assert!(!lp_exists(&format!("{path}-journal"))?);
        assert_eq!(wr_int(rw, "SELECT count(*) FROM sqlite_master")?, 1);
        let wpath = format!("{dir}/w.db");
        lp_seed(&wpath, b"")?;
        lp_seed(&format!("{wpath}-wal"), b"stale-wal")?;
        let holder = fs::open(&wpath, OpenHow::ReadWrite)?;
        let _holder_guard = Scoped::new(holder, close_quiet);
        assert!(matches!(
            guard_try_main_lock(holder.raw, false)?,
            MainLockTry::Acquired
        ));
        assert!(matches!(
            open_table_count(&wpath, Access::Reader),
            Err(Error::Busy)
        ));
        assert!(lp_exists(&format!("{wpath}-wal"))?);
        Ok(())
    }
}

#[test]
fn stale_sidecar_guards_reject_unlocked_main_read_only_main_handle_and_grown_main() -> TestResult {
    {
        let _layer_0 = provide_disk(TraceDisk::provide());
        let _layer_1 = heme_rt::sys::SimFs::provide();

        // Newly created main files record main_rw = true in uj_ensure_main.
        {
            let created = Database::open_writer("/new.db", "/")?;
            let mut created_scope = Scoped::new(created, Database::close);
            let created = &mut *created_scope;
            let _ = created.exec("CREATE TABLE t(a INT)")?;
            assert!(created.session.pager.files.main_rw);
        }
        // discard_stale_sidecars rejects MainLock.None with Busy and !main_rw with Io
        // before syncing main or unlinking a stale -wal.
        lp_seed("/g.db", b"")?;
        let gdb = Database::open_writer("/g.db", "/")?;
        let mut gdb_scope = Scoped::new(gdb, Database::close);
        let gdb = &mut *gdb_scope;
        assert!(gdb.session.pager.files.main_rw);
        lp_seed("/g.db-wal", b"stale-wal")?;
        gdb.session.pager.files.wal = Some(test_slot("/g.db-wal")?);
        let saved_lock = gdb.session.pager.main_lock;
        let t0 = trace_lines()?.len() as u64;
        gdb.session.pager.main_lock = MainLock::None;
        assert!(matches!(
            discard_stale_sidecars(&mut gdb.session.pager, 9),
            Err(Error::Busy)
        ));
        gdb.session.pager.main_lock = MainLock::Exclusive;
        gdb.session.pager.files.main_rw = false;
        assert!(matches!(
            discard_stale_sidecars(&mut gdb.session.pager, 9),
            Err(Error::Io)
        ));
        gdb.session.pager.files.main_rw = true;
        let ev = lp_events(t0, &[Str::lit("/g.db"), Str::lit("/g.db-wal")])?;
        assert_eq!(lp_first(&ev, "sync /g.db"), ev.len() as u64);
        assert!(lp_exists("/g.db-wal")?);
        discard_stale_sidecars(&mut gdb.session.pager, 9)?;
        gdb.session.pager.main_lock = saved_lock;
        assert!(!lp_exists("/g.db-wal")?);
        // retire_virtual_journal fails Busy (without truncating) when main grew past a 0-byte snapshot.
        let j = uj_genesis_journal();
        lp_seed("/g.db-journal", &j)?;
        gdb.session.pager.files.journal = Some(test_slot("/g.db-journal")?);
        assert_eq!(gdb.session.pager.snap.main_bytes, 0);
        let Some(gmain) = gdb.session.pager.files.main else {
            return Err(Error::Corrupt.into());
        };
        uj_write_ref(gmain, 0, b"grown-bytes")?;
        assert!(matches!(
            retire_virtual_journal(&mut gdb.session.pager),
            Err(Error::Busy)
        ));
        assert_eq!(lp_read("/g.db")?.len() as u64, 11);
        assert!(lp_exists("/g.db-journal")?);
        Ok(())
    }
}

#[test]
fn empty_database_ignores_stale_journal_and_discards_stale_wal() -> TestResult {
    {
        let _fs = MemRoot::new();

        let hot = make_ghost_journal("/src.db", "/")?;
        let (wal, shm) = {
            let wsrc = Database::open_writer("/wsrc.db", "/")?;
            let mut wsrc_scope = Scoped::new(wsrc, Database::close);
            let wsrc = &mut *wsrc_scope;
            let _ = wsrc.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE ghost(x INT); INSERT INTO ghost VALUES (42)")?;
            let w = lp_read("/wsrc.db-wal")?;
            let s = if lp_exists("/wsrc.db-shm")? {
                lp_read("/wsrc.db-shm")?
            } else {
                Vec::new()
            };
            (w, s)
        };
        // Hot journal: reader stays empty and keeps it; writer stays empty, unlinks it, and writes cleanly.
        lp_seed("/j.db", b"")?;
        lp_seed("/j.db-journal", &hot)?;
        assert_eq!(open_table_count("/j.db", Access::Reader)?, 0);
        assert!(lp_exists("/j.db-journal")?);
        {
            let jrw = Database::open_writer("/j.db", "/")?;
            let mut jrw_scope = Scoped::new(jrw, Database::close);
            let jrw = &mut *jrw_scope;
            assert_eq!(wr_int(jrw, "SELECT count(*) FROM sqlite_master")?, 0);
            assert!(!lp_exists("/j.db-journal")?);
            let _ = jrw.exec("CREATE TABLE fresh(a INT); INSERT INTO fresh VALUES (7)")?;
        }
        {
            let jcheck = Database::open("/j.db")?;
            let mut jcheck_scope = Scoped::new(jcheck, Database::close);
            let jcheck = &mut *jcheck_scope;
            assert_eq!(wr_int(jcheck, "SELECT count(*) FROM sqlite_master")?, 1);
            assert_eq!(wr_int(jcheck, "SELECT a FROM fresh")?, 7);
        }
        // Garbage journal and WAL together; zero-byte sidecars stay on a writer open without writes.
        lp_seed("/g.db", b"")?;
        lp_seed("/g.db-journal", b"not-a-journal")?;
        lp_seed("/g.db-wal", b"not-a-wal")?;
        assert_eq!(open_table_count("/g.db", Access::Reader)?, 0);
        assert!(lp_exists("/g.db-journal")?);
        assert!(!lp_exists("/g.db-wal")?);
        assert_eq!(open_table_count("/g.db", Access::Exclusive)?, 0);
        assert!(!lp_exists("/g.db-journal")?);
        lp_seed("/z.db", b"")?;
        lp_seed("/z.db-journal", b"")?;
        lp_seed("/z.db-wal", b"")?;
        assert_eq!(open_table_count("/z.db", Access::Exclusive)?, 0);
        assert!(lp_exists("/z.db-journal")?);
        assert!(lp_exists("/z.db-wal")?);
        // Committed WAL: reader removes it; writer with idle -shm removes WAL, keeps -shm, and re-enters WAL.
        lp_seed("/w.db", b"")?;
        lp_seed("/w.db-wal", &wal)?;
        assert_eq!(open_table_count("/w.db", Access::Reader)?, 0);
        assert!(!lp_exists("/w.db-wal")?);
        lp_seed("/ws.db", b"")?;
        lp_seed("/ws.db-wal", &wal)?;
        if shared_wal_supported() {
            assert!(!shm.is_empty());
        }
        if !shm.is_empty() {
            lp_seed("/ws.db-shm", &shm)?;
        }
        {
            let wsrw = Database::open_writer("/ws.db", "/")?;
            let mut wsrw_scope = Scoped::new(wsrw, Database::close);
            let wsrw = &mut *wsrw_scope;
            assert_eq!(wr_int(wsrw, "SELECT count(*) FROM sqlite_master")?, 0);
            assert!(!lp_exists("/ws.db-wal")?);
            if !shm.is_empty() {
                assert!(lp_exists("/ws.db-shm")?);
            }
            let _ = wsrw.exec(
                "PRAGMA journal_mode=WAL; CREATE TABLE fresh(a INT); INSERT INTO fresh VALUES (9)",
            )?;
            assert_eq!(wr_int(wsrw, "SELECT count(*) FROM sqlite_master")?, 1);
            assert_eq!(wr_int(wsrw, "SELECT a FROM fresh")?, 9);
        }
        // Unlink-denied directory: stale WAL fails Io; stale journal opens empty and fails Io on write.
        for &kind in [
            IoKind::Denied,
            IoKind::NotPermitted,
            IoKind::Other(libc::EROFS),
        ]
        .iter()
        {
            lp_seed("/dw.db", b"")?;
            lp_seed("/dw.db-wal", &wal)?;
            lp_seed("/dj.db", b"")?;
            lp_seed("/dj.db-journal", &hot)?;
            {
                let _layer_0 = provide_fs(FsDenyRemove::provide(kind.clone()));

                assert!(matches!(
                    open_table_count("/dw.db", Access::Reader),
                    Err(Error::Io)
                ));
                assert!(matches!(
                    open_table_count("/dw.db", Access::Exclusive),
                    Err(Error::Io)
                ));
                let dj = Database::open_writer("/dj.db", "/")?;
                let mut dj_scope = Scoped::new(dj, Database::close);
                let dj = &mut *dj_scope;
                assert_eq!(wr_int(dj, "SELECT count(*) FROM sqlite_master")?, 0);
                assert!(matches!(dj.exec("PRAGMA journal_mode=WAL"), Err(Error::Io)));
                assert!(matches!(
                    dj.exec("CREATE TABLE fresh(a INT)"),
                    Err(Error::Io)
                ));
            }
            assert!(lp_exists("/dw.db-wal")?);
            assert!(lp_exists("/dj.db-journal")?);
        }
        // Deferred stale journal under locking_mode=EXCLUSIVE retires on WAL switch once unlink succeeds.
        lp_seed("/ex.db", b"")?;
        lp_seed("/ex.db-journal", &hot)?;
        let ex = {
            let _layer_0 = provide_fs(FsDenyRemove::provide(IoKind::Denied));
            let d = Database::open_writer("/ex.db", "/")?;
            let mut d = Scoped::new(d, Database::close);
            let _ = d.exec("PRAGMA locking_mode=EXCLUSIVE")?;
            assert!(matches!(d.exec("PRAGMA journal_mode=WAL"), Err(Error::Io)));
            d.release()
        };
        let mut ex_scope = Scoped::new(ex, Database::close);
        let ex = &mut *ex_scope;
        assert!(lp_exists("/ex.db-journal")?);
        let _ = ex.exec("PRAGMA journal_mode=WAL; CREATE TABLE fresh(a INT)")?;
        assert!(!lp_exists("/ex.db-journal")?);
        assert_eq!(wr_int(ex, "SELECT count(*) FROM sqlite_master")?, 1);
        Ok(())
    }
}
