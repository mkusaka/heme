use super::*;

// B8 acceptance: VACUUM MAIN through bounded 64 KiB journal and install runs,
// the allocation-free arrival spool, and CREATE INDEX parity. Judged by exact
// row digests and, where a sqlite3 binary is installed, stock SQLite's
// integrity_check and row listing (our integrity_check certifies only small
// secondary indexes).
/// Run sql against db with dir as scratch and return its text output.
pub fn b8_run(dir: &str, db: &str, sql: &str) -> Result<Str, Error> {
    let path = Str::from(format!("{dir}/out"));
    let fd = fs::open(&path, OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.raw;
    if let Err(e) = 'try_1: {
        let _ = match execute_script_in(db, sql, false, raw, dir) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(())
    } {
        close_quiet(Fd { raw });
        return Err(e);
    }
    close_quiet(Fd { raw });
    let bytes = fs::read(&path).map_err(|_| Error::Io)?;
    Ok(bytes_to_str(&bytes).unwrap_or_else(|_| Str::lit("<bad>")))
}

/// Whether a stock sqlite3 binary can be run at all.
pub fn b8_has_stock() -> bool {
    let mut cmd = command("/usr/bin/env");
    arg(&mut cmd, "sqlite3");
    arg(&mut cmd, "-version");
    let out = run_status(&cmd);
    match out {
        Ok(o) => matches!(o.status, Exit::Code(0)),
        Err(_) => false,
    }
}

/// Stock sqlite3's tab-separated answer with extra CLI flags; any failure to run it is Io.
pub fn run_stock_sqlite3(db: &str, sql: &str, extra: &[Str]) -> Result<Str, Error> {
    let mut cmd = command("/usr/bin/env");
    // SQLite's -tabs mode quotes spaces, non-ASCII, and empty strings.
    for &word in ["sqlite3", "-batch", "-list", "-separator", "\t"].iter() {
        arg(&mut cmd, word);
    }
    for word in extra.iter() {
        arg(&mut cmd, word);
    }
    arg(&mut cmd, db);
    arg(&mut cmd, sql);
    let out = match run_status(&cmd) {
        Ok(v) => v,
        Err(IoError { .. }) => return Err(Error::Io),
    };
    if !matches!(out.status, Exit::Code(0)) {
        return Err(Error::Io);
    }
    Ok(out.stdout)
}

/// Stock sqlite3's tab-separated answer; any failure to run it is Io.
pub fn b8_stock(db: &str, sql: &str) -> Result<Str, Error> {
    run_stock_sqlite3(db, sql, &[])
}

/// A decimal answer line.
pub fn b8_num(s: &str) -> Result<u64, Error> {
    Ok(parse_u64_text(s.trim()).map_err(|_| Error::Corrupt)?)
}

/// A 3,000-byte text that always spills to overflow pages.
pub fn b8_long() -> Str {
    let mut s = Str::new();
    for _ in 0u64..300 {
        s.push_str("qwertyuiop");
    }
    s
}

/// Seed sqlite_schema with an AUTOINCREMENT table, an index, a trigger and
/// rows 1..n (every 50th overflowing), then delete every third row.
pub fn b8_seed_sql(n: u64, pre: &str) -> Str {
    let long = b8_long();
    let mut sql = Str::from(format!(
        "{pre}CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, v TEXT, b BLOB); CREATE INDEX t_v ON t(v); CREATE TABLE log(n INTEGER); CREATE TRIGGER t_ai AFTER INSERT ON t BEGIN INSERT INTO log VALUES(new.id); END; BEGIN;"
    ));
    for i in 1..n + 1 {
        if i % 50 == 0 {
            sql.push_str(&Str::from(format!(
                " INSERT INTO t(v, b) VALUES('{long}{i}', zeroblob({}));",
                i % 7
            )));
        } else {
            sql.push_str(&Str::from(format!(
                " INSERT INTO t(v, b) VALUES('row-{i}-abcdefghijklmnopqrstuvwxyz', x'0{}ff');",
                i % 10
            )));
        }
    }
    sql.push_str(" COMMIT; DELETE FROM t WHERE id % 3 = 0;");
    sql
}

/// The exact digest of every row, the sequence, the trigger log and the index.
pub const B8_DIGEST: &str = "SELECT count(*), sum(id), sum(length(v)), sum(length(b)) FROM t; SELECT seq FROM sqlite_sequence WHERE name='t'; SELECT count(*), sum(n) FROM log; SELECT count(*) FROM t INDEXED BY t_v WHERE v >= ''; SELECT id, length(v), substr(v, 1, 12), hex(b) FROM t ORDER BY id";

/// The row listing stock SQLite must agree with byte for byte.
pub const B8_ROWS: &str = "SELECT id, length(v), substr(v, 1, 12), hex(b) FROM t ORDER BY id";

/// VACUUM db and prove parity, an empty freelist, a smaller or equal file,
/// no journal, stock integrity and a working AUTOINCREMENT afterwards.
pub fn b8_vacuum_parity(dir: &str, db: &str, stock: bool) -> Result<(), Error> {
    let before = b8_run(dir, db, B8_DIGEST)?;
    let pages = b8_run(dir, db, "PRAGMA page_count")?;
    assert_eq!(
        &*b8_run(dir, db, "VACUUM MAIN; PRAGMA freelist_count")?,
        "0\n"
    );
    assert_eq!(&*b8_run(dir, db, B8_DIGEST)?, &*before);
    let after = b8_run(dir, db, "PRAGMA page_count")?;
    assert!(b8_num(&after)? <= b8_num(&pages)?);
    assert!(!fs::exists(&Str::from(format!("{db}-journal"))).map_err(|_| Error::Io)?);
    if stock {
        assert_eq!(&*b8_stock(db, "PRAGMA integrity_check")?, "ok\n");
        assert_eq!(&*b8_stock(db, B8_ROWS)?, &*b8_run(dir, db, B8_ROWS)?);
    }
    let seq = b8_run(dir, db, "SELECT seq FROM sqlite_sequence WHERE name='t'")?;
    let next = b8_num(&seq)? + 1;
    assert_eq!(
        &*b8_run(
            dir,
            db,
            "INSERT INTO t(v) VALUES('after'); SELECT max(id) FROM t"
        )?,
        &*Str::from(format!("{next}\n"))
    );
    if stock {
        assert_eq!(&*b8_stock(db, "PRAGMA integrity_check")?, "ok\n");
    };
    Ok(())
}

#[test]
fn b8_vacuum_main_keeps_exact_rows_across_one_page_medium_and_multi_run_tables_in_delete_and_wal()
-> TestResult {
    let tmp = TempDir::with_prefix("b8-vac")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let stock = b8_has_stock();
    for &n in [4u64, 300, 2000].iter() {
        for &wal in [false, true].iter() {
            if wal && n != 2000 {
                continue;
            }
            let mode = if wal { "w" } else { "d" };
            let db = Str::from(format!("{dir}/t{n}{mode}"));
            let pre = if wal { "PRAGMA journal_mode=WAL; " } else { "" };
            let _ = b8_run(dir, &db, &b8_seed_sql(n, pre))?;
            b8_vacuum_parity(dir, &db, stock)?;
        }
    }
    Ok(())
}

#[test]
fn b8_vacuum_main_at_512_4096_and_65536_byte_pages_empties_a_real_freelist() -> TestResult {
    let tmp = TempDir::with_prefix("b8-ps")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let stock = b8_has_stock();
    for &ps in [512u64, 4096, 65536].iter() {
        let db = Str::from(format!("{dir}/p{ps}"));
        let mut junk = Str::lit("CREATE TABLE junk(x BLOB); BEGIN;");
        for i in 0..120u64 {
            junk.push_str(&Str::from(format!(
                " INSERT INTO junk VALUES(zeroblob({}));",
                2000 + i
            )));
        }
        junk.push_str(" COMMIT;");
        let _ = b8_run(
            dir,
            &db,
            &b8_seed_sql(600, &Str::from(format!("PRAGMA page_size={ps}; {junk} "))),
        )?;
        let _ = b8_run(dir, &db, "DROP TABLE junk")?;
        let free = b8_run(dir, &db, "PRAGMA freelist_count")?;
        assert!(b8_num(&free)? > 0);
        assert_eq!(
            &*b8_run(dir, &db, "PRAGMA page_size")?,
            &*Str::from(format!("{ps}\n"))
        );
        b8_vacuum_parity(dir, &db, stock)?;
        assert_eq!(
            &*b8_run(dir, &db, "PRAGMA page_size")?,
            &*Str::from(format!("{ps}\n"))
        );
    }
    Ok(())
}

/// Run sql against the simulated /db.
pub fn b8_sim(sql: &str) -> Result<Str, Error> {
    let fd = fs::open("/out", OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.raw;
    if let Err(e) = 'try_2: {
        let _ = match execute_script("/db", sql, false, raw) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(())
    } {
        close_quiet(Fd { raw });
        return Err(e);
    }
    close_quiet(Fd { raw });
    let bytes = fs::read("/out").map_err(|_| Error::Io)?;
    Ok(bytes_to_str(&bytes).unwrap_or_default())
}

#[test]
fn b8_vacuum_main_failing_at_any_write_or_sync_of_a_multi_run_batch_leaves_the_old_rows_after_a_crash()
-> TestResult {
    if target_os() as u8 == 2 {
        return Ok(());
    }
    let seeded = {
        let _fs = MemRoot::new();

        let _ = b8_sim(&b8_seed_sql(1500, ""))?;
        let digest = b8_sim(B8_DIGEST)?;
        (fs::read("/db")?, digest)
    };
    let (db, digest) = seeded;
    let mut finished = false;
    let mut failed = 0u64;
    // Op 1 is the seed write itself; the first possible VACUUM fault is op 2.
    for cut in 2..400u64 {
        if finished {
            break;
        }
        {
            let _layer_0 = heme_rt::sim::SimDisk::provide();

            let done = {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                fs::write("/db", &db)?;
                {
                    let got = disk::faults(SimFsFaults {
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
                let ran = b8_sim("VACUUM MAIN");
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
                matches!(ran, Ok(_))
            };
            if !done {
                failed += 1;
            }
            finished = done;
            {
                let got = disk::crash(cut);
                got
            };
            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                // VACUUM never changes content: old or new image, same rows.
                assert_eq!(&*b8_sim(B8_DIGEST)?, &*digest);
                // The next writer retires any hot journal the cut left.
                let _ = b8_sim("CREATE TABLE z(x); DROP TABLE z")?;
                assert!(!fs::exists("/db-journal")?);
                assert_eq!(&*b8_sim(B8_DIGEST)?, &*digest);
            }
        }
    }
    assert!(finished && failed > 8);
    Ok(())
}

#[test]
fn b8_spool_keeps_empty_boundary_and_spilled_rows_in_arrival_order() -> TestResult {
    let tmp = TempDir::with_prefix("b8-spool")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    // 0 bytes, an exact 64 KiB fill with its prefix, then rows past the spill.
    let mut widths: Vec<u64> = vec![0, 65_528, 0, 1, 7, 8, 9, 4096, 0];
    for i in 0..600u64 {
        widths.push((i * 131) % 700);
    }
    let mut s = spool_new();
    for i in 0..widths.len() as u64 {
        let row = tt_text(i, widths[i as usize]);
        spool_row(&mut p.work, &mut s, &row)?;
    }
    let mut got = Bytes::new();
    for i in 0..widths.len() as u64 {
        assert!(spool_next(&mut p.work, &mut s, &mut got)?);
        let want = tt_text(i, widths[i as usize]);
        assert!(got.len() as u64 == widths[i as usize] && &got == &want);
    }
    assert!(!spool_next(&mut p.work, &mut s, &mut got)? && got.is_empty());
    assert!(!spool_next(&mut p.work, &mut s, &mut got)?);
    Ok(())
}

#[test]
fn b8_create_index_and_spilled_update_targets_agree_with_stock_on_extreme_keys_nocase_and_overflow()
-> TestResult {
    let tmp = TempDir::with_prefix("b8-ix")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let db = Str::from(format!("{dir}/db"));
    let stock = b8_has_stock();
    let long = b8_long();
    let mut sql = Str::from(format!(
        "CREATE TABLE c(id INTEGER PRIMARY KEY, v TEXT, b BLOB); INSERT INTO c VALUES(-9223372036854775808, '', x''), (9223372036854775807, NULL, NULL), (-5, 'Abc', x'00ff'), (0, 'abc', zeroblob(4000)), (1, 'ABD', x'7f'), (2, '{long}', NULL), (3, 'abd', x''), (-1, NULL, x'00');"
    ));
    sql.push_str(" CREATE TABLE big(id INTEGER PRIMARY KEY, v TEXT); BEGIN;");
    for i in 0..3000u64 {
        let id = (i * 7919) % 3001;
        sql.push_str(&Str::from(format!(" INSERT INTO big VALUES({}, 'k{}-pad-pad-pad-pad-pad-pad-pad-pad-pad-pad-pad-pad-pad-pad');", id as i64 - 1500, (i * 37) % 997)));
    }
    sql.push_str(" COMMIT;");
    let _ = b8_run(dir, &db, &sql)?;
    let _ = b8_run(
        dir,
        &db,
        "CREATE INDEX c_v ON c(v COLLATE NOCASE); CREATE INDEX c_b ON c(b); CREATE INDEX big_v ON big(v)",
    )?;
    let listing = "SELECT id, v IS NULL, length(v), hex(b) FROM c INDEXED BY c_v WHERE v IS NOT NULL ORDER BY v COLLATE NOCASE, id; SELECT id FROM c INDEXED BY c_b WHERE b IS NOT NULL ORDER BY b, id; SELECT count(*), sum(id), sum(length(v)) FROM big INDEXED BY big_v WHERE v >= ''";
    let mine = b8_run(dir, &db, listing)?;
    if stock {
        assert_eq!(&*b8_stock(&db, "PRAGMA integrity_check")?, "ok\n");
    }
    // Every big row is an UPDATE target: the spool crosses its 64 KiB budget.
    let _ = b8_run(dir, &db, "UPDATE big SET v = v || '!'")?;
    assert_eq!(
        &*b8_run(dir, &db, "SELECT count(*) FROM big WHERE v LIKE '%!'")?,
        "3000\n"
    );
    assert_eq!(
        &*b8_run(
            dir,
            &db,
            "SELECT count(*) FROM big INDEXED BY big_v WHERE v >= ''"
        )?,
        "3000\n"
    );
    assert_eq!(
        &*b8_run(dir, &db, "VACUUM MAIN; PRAGMA freelist_count")?,
        "0\n"
    );
    assert!(b8_run(dir, &db, listing)? != mine);
    assert_eq!(
        &*b8_run(
            dir,
            &db,
            "SELECT count(*), min(id), max(id) FROM big INDEXED BY big_v WHERE v >= ''"
        )?,
        "3000\t-1500\t1500\n"
    );
    if stock {
        assert_eq!(&*b8_stock(&db, "PRAGMA integrity_check")?, "ok\n");
        let theirs = b8_stock(
            &db,
            "SELECT id, v IS NULL, length(v), hex(b) FROM c INDEXED BY c_v WHERE v IS NOT NULL ORDER BY v COLLATE NOCASE, id",
        )?;
        assert!(mine.starts_with(&*theirs));
    };
    Ok(())
}

/// The sector-closure pages a sealed batch must journal, in journal order:
/// page 1's band, then each touched page's band, merged and clipped to n.
pub fn b8_band_pages(size: u64, n: u64, touched: &[u32]) -> Vec<u64> {
    let q = 65_536 / size;
    let mut want = vec![false; (n + 1) as usize];
    let mut starts: Vec<u64> = vec![1];
    for &t in touched.iter() {
        starts.push(1 + q * ((t as u64 - 1) / q));
    }
    for &s in starts.iter() {
        for k in s..(s + q).min(n + 1) {
            want[k as usize] = true;
        }
    }
    let mut out: Vec<u64> = Vec::new();
    for k in 1..n + 1 {
        if want[k as usize] {
            out.push(k);
        }
    }
    out
}

#[test]
fn b8_undo_runs_journal_every_band_page_once_with_exact_preimages_at_512_4096_and_65536_bytes_then_install()
-> TestResult {
    let tmp = TempDir::with_prefix("b8-uj")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let sizes: Vec<u64> = vec![512, 4096, 65536];
    let counts: Vec<u64> = vec![300, 60, 6];
    let touches: Vec<Vec<u32>> = vec![vec![2, 130, 131, 299], vec![2, 17, 18, 40, 60], vec![2, 5]];
    for c in 0..3u64 {
        let size = sizes[c as usize];
        let n = counts[c as usize];
        let path = Str::from(format!("{dir}/db{size}"));
        let image = lp_pages(size, n)?;
        lp_seed(&path, &image)?;
        let old = lp_read(&path)?;
        let mut p = lp_open(&path, dir, 4)?;
        let batch = uj_seal_pages(&mut p, &touches[c as usize])?;
        let armed = arm_undo(&mut p, &batch, SyncPolicy::Default);
        abort_sealed(&mut p, batch);
        Pager::close(p);
        assert!(matches!(armed, Ok(_)));
        let j = lp_read(&Str::from(format!("{path}-journal")))?;
        let want = b8_band_pages(size, n, &touches[c as usize]);
        let stride = size + 8;
        assert!(j[0] == 0xd9 && be32(&j, 8)? as u64 == want.len() as u64);
        assert_eq!(j.len() as u64, 65_536 + want.len() as u64 * stride);
        let nonce = be32(&j, 12)?;
        for i in 0..want.len() as u64 {
            let off = 65_536 + i * stride;
            let page = want[i as usize];
            assert_eq!(be32(&j, off)? as u64, page);
            let body = &(&j)[(off + 4) as usize..(off + 4 + size) as usize];
            assert!(body == &(&old)[((page - 1) * size) as usize..(page * size) as usize]);
            assert_eq!(be32(&j, off + 4 + size)?, uj_sum(nonce, body));
        }
        // A full publication installs consecutive runs and page 1 last.
        let pub_path = Str::from(format!("{dir}/pub{size}"));
        lp_seed(&pub_path, &old)?;
        let mut q = lp_open(&pub_path, dir, 4)?;
        let sealed = uj_seal_pages(&mut q, &touches[c as usize])?;
        publish(
            &mut q,
            sealed,
            Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        )?;
        Pager::close(q);
        let main = lp_read(&pub_path)?;
        assert!(main.len() == old.len() && !lp_exists(&Str::from(format!("{pub_path}-journal")))?);
        for k in 2..n + 1 {
            let at = (k - 1) * size;
            let mut hit = false;
            for &t in touches[c as usize].iter() {
                if t as u64 == k {
                    hit = true;
                }
            }
            if hit {
                assert!(&(&main)[(at + 8) as usize..(at + 12) as usize] == b"undo");
            } else {
                assert!(
                    &(&main)[at as usize..(at + size) as usize]
                        == &(&old)[at as usize..(at + size) as usize]
                );
            }
        }
    }
    Ok(())
}

/// Deterministic byte payload for buffered spool/sorter tests (0 bytes stays empty).
pub fn b8b_bytes(tag: u64, width: u64) -> Vec<u8> {
    let mut out = vec![0; width as usize];
    let mut x = tag.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ width.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let mut i = 0u64;
    while i < width {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        out[i as usize] = ((x >> 33) & 0xff) as u8;
        i += 1;
    }
    out
}

#[test]
fn b8b_sorter_handles_3_pass_merge_boundary_straddling_empty_oversized_keys_rewind_and_reset()
-> TestResult {
    let tmp = TempDir::with_prefix("b8b-sort")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut cat = bk_catalog(p, &[3])?;
    cat.trees[1].order.clear();
    let tree = TreeId { raw: 1 };
    // Exact lengths straddling BK_HEAD_BUF (16 KiB) and BK_STREAM_BUF (64 KiB),
    // plus empty and oversized keys, and 33 pairs to force > 64 runs (3 passes).
    let mut widths: Vec<u64> = vec![
        0, 0, 0, 1, 7, 16_360, 16_361, 16_383, 16_384, 16_385, 65_512, 65_513, 65_535, 65_536,
        65_537, 80_000, 140_000,
    ];
    let mut tags: Vec<u64> = Vec::new();
    for i in 0..widths.len() as u64 {
        tags.push((i * 13 + 5) % 97);
    }
    for i in 0..33u64 {
        widths.push(1 + (i % 19));
        tags.push(1000 + i * 7);
        widths.push(65_536);
        tags.push(2000 + (32 - i) * 11);
    }
    for i in 0..320u64 {
        widths.push((i * 257) % 1500);
        tags.push(5000 + (i * 37) % 53);
    }
    let n = widths.len() as u64;
    let mut r = sort_new(StreamKind::BuildKeys);
    for i in 0..n {
        let k = b8b_bytes(tags[i as usize], widths[i as usize]);
        sort_add(&mut p.work, &mut r, &cat, tree, ChangeKind::Add, i, &k)?;
    }
    sort_seal(&mut p.work, &mut r, &cat)?;
    assert!(r.input.runs > 64);
    assert!(p.work.spool_top <= r.input.span.start + 2 * r.input.span.len);
    assert!((r.data.capacity() as u64) <= BK_STREAM_BUF * 2);
    let start = r.position;
    let mut key = Bytes::new();
    let mut prev = Bytes::new();
    for _ in 0..2u64 {
        let mut seen = vec![false; n as usize];
        let mut count = 0u64;
        let mut prev_seq = 0u64;
        prev.clear();
        while let Some(it) = sort_next(&mut p.work, &mut r, &mut key)? {
            assert!(it.sequence < n && !seen[it.sequence as usize]);
            seen[it.sequence as usize] = true;
            assert!(it.len == widths[it.sequence as usize] && key.len() as u64 == it.len);
            let want = b8b_bytes(tags[it.sequence as usize], widths[it.sequence as usize]);
            assert!(&key == &want);
            if count > 0 {
                let ord = cmp_bytes(&prev, &key);
                assert!(!matches!(ord, Ordering::Greater));
                if matches!(ord, Ordering::Equal) {
                    assert!(prev_seq < it.sequence);
                }
            }
            prev.clear();
            prev.extend_from_slice(&key);
            prev_seq = it.sequence;
            count += 1;
        }
        assert!(count == n && (r.data.capacity() as u64) <= BK_STREAM_BUF * 2);
        // Rewind like bk_sorted_check does between verification and build.
        r.position = start;
    }
    // Statement-work reset clears only public fields; a fresh run at offset 0 must not see stale bytes.
    r.data.clear();
    r.items.clear();
    r.input = bk_stream();
    r.output = bk_stream();
    r.heads.clear();
    r.position = 0;
    p.work.spool_top = 0;
    for i in 0..40u64 {
        let k = b8b_bytes(90_000 + i, 4000);
        sort_add(&mut p.work, &mut r, &cat, tree, ChangeKind::Add, i, &k)?;
    }
    sort_seal(&mut p.work, &mut r, &cat)?;
    assert!(r.input.runs >= 2);
    let mut count2 = 0u64;
    while let Some(it) = sort_next(&mut p.work, &mut r, &mut key)? {
        let want = b8b_bytes(90_000 + it.sequence, 4000);
        assert!(&key == &want);
        count2 += 1;
    }
    assert_eq!(count2, 40);
    Ok(())
}

#[test]
fn b8b_spool_handles_boundary_oversized_rewind_interleaved_append_and_reset() -> TestResult {
    let tmp = TempDir::with_prefix("b8b-spool")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut widths: Vec<u64> = vec![
        0, 1, 7, 65_528, 65_529, 65_536, 80_000, 140_000, 0, 65_520, 16, 65_528,
    ];
    for i in 0..300u64 {
        widths.push((i * 313) % 1024);
    }
    let mut s = spool_new();
    for i in 0..widths.len() as u64 {
        let row = b8b_bytes(i + 1, widths[i as usize]);
        spool_row(&mut p.work, &mut s, &row)?;
    }
    assert!(matches!(s.span, Some(_)) && (s.memory.capacity() as u64) <= BK_SPOOL_MEM * 2);
    let mut got = Bytes::new();
    // Read first 4 rows, then interleave writes (empty, oversized, small) before draining.
    for i in 0..4u64 {
        assert!(spool_next(&mut p.work, &mut s, &mut got)?);
        let want = b8b_bytes(i + 1, widths[i as usize]);
        assert!(&got == &want);
    }
    let extra: Vec<u64> = vec![0, 70_000, 17];
    for j in 0..extra.len() as u64 {
        let idx = widths.len() as u64;
        widths.push(extra[j as usize]);
        let row = b8b_bytes(idx + 1, extra[j as usize]);
        spool_row(&mut p.work, &mut s, &row)?;
    }
    for i in 4..widths.len() as u64 {
        assert!(spool_next(&mut p.work, &mut s, &mut got)?);
        let want = b8b_bytes(i + 1, widths[i as usize]);
        assert!(&got == &want);
    }
    assert!(!spool_next(&mut p.work, &mut s, &mut got)? && got.is_empty());
    assert!((s.memory.capacity() as u64) <= BK_SPOOL_MEM * 2);
    // Rewind to 0 like guard_actions and verify the full sequence including interleaved rows.
    s.pos = 0;
    for i in 0..widths.len() as u64 {
        assert!(spool_next(&mut p.work, &mut s, &mut got)?);
        let want = b8b_bytes(i + 1, widths[i as usize]);
        assert!(&got == &want);
    }
    assert!(!spool_next(&mut p.work, &mut s, &mut got)?);
    // Statement-work reset clears only public fields; a fresh spilled spool at offset 0 stays isolated.
    s.memory.clear();
    s.span = None;
    s.pos = 0;
    p.work.spool_top = 0;
    for i in 0..30u64 {
        let row = b8b_bytes(50_000 + i, 5000);
        spool_row(&mut p.work, &mut s, &row)?;
    }
    assert!(matches!(s.span, Some(_)));
    for i in 0..30u64 {
        assert!(spool_next(&mut p.work, &mut s, &mut got)?);
        let want = b8b_bytes(50_000 + i, 5000);
        assert!(&got == &want);
    }
    assert!(!spool_next(&mut p.work, &mut s, &mut got)?);
    Ok(())
}

#[test]
fn b8b_interleaved_spools_keep_their_reserved_ranges_and_charge_their_read_window() -> TestResult {
    let tmp = TempDir::with_prefix("b8b-two")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
    let p = tt_open(dir, "db", &image, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    // Each one-byte row spills its spool and stays buffered past the other's spill.
    let mut a = spool_new();
    let mut b = spool_new();
    let widths: Vec<u64> = vec![65_528, 1];
    for i in 0..2u64 {
        let row = b8b_bytes(100 + i, widths[i as usize]);
        spool_row(&mut p.work, &mut a, &row)?;
    }
    for i in 0..2u64 {
        let row = b8b_bytes(200 + i, widths[i as usize]);
        spool_row(&mut p.work, &mut b, &row)?;
    }
    assert!(matches!(a.span, Some(_)) && matches!(b.span, Some(_)));
    let mut got = Bytes::new();
    for i in 0..2u64 {
        assert!(spool_next(&mut p.work, &mut a, &mut got)?);
        let want = b8b_bytes(100 + i, widths[i as usize]);
        assert!(&got == &want);
    }
    assert!(!spool_next(&mut p.work, &mut a, &mut got)?);
    for i in 0..2u64 {
        assert!(spool_next(&mut p.work, &mut b, &mut got)?);
        let want = b8b_bytes(200 + i, widths[i as usize]);
        assert!(&got == &want);
    }
    assert!(!spool_next(&mut p.work, &mut b, &mut got)?);
    // A tiny row then a direct-written oversized row leave a small buffer;
    // the charge covers the window the first read allocates.
    let mut c = spool_new();
    let tiny = b8b_bytes(300, 100);
    let wide = b8b_bytes(301, 70_000);
    spool_row(&mut p.work, &mut c, &tiny)?;
    spool_row(&mut p.work, &mut c, &wide)?;
    let retained = spool_retained(&c);
    assert!(
        matches!(c.span, Some(_))
            && (c.memory.capacity() as u64) < BK_STREAM_BUF
            && retained == BK_STREAM_BUF
    );
    assert!(spool_next(&mut p.work, &mut c, &mut got)? && &got == &tiny);
    assert!(spool_next(&mut p.work, &mut c, &mut got)? && &got == &wide);
    assert!(!spool_next(&mut p.work, &mut c, &mut got)?);
    assert!((c.memory.capacity() as u64) <= retained);
    let mut d = spool_new();
    spool_row(&mut p.work, &mut d, &tiny)?;
    assert!(matches!(d.span, None) && spool_retained(&d) == d.memory.capacity() as u64);
    Ok(())
}

#[test]
fn b8b_truncated_spool_fails_cleanly_and_simdisk_eio_at_protects_spilled_create_index() -> TestResult
{
    {
        let tmp = TempDir::with_prefix("b8b-trunc")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
        let p = tt_open(dir, "db", &image, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut s = spool_new();
        for i in 0..20u64 {
            let row = b8b_bytes(i, 5000);
            spool_row(&mut p.work, &mut s, &row)?;
        }
        let mut got = Bytes::new();
        assert!(spool_next(&mut p.work, &mut s, &mut got)?);
        s.span = Some(SpillRange {
            start: 0,
            len: 500_000,
        });
        p.work.spool_top = 500_000;
        s.pos = 200_000;
        assert!(matches!(
            spool_next(&mut p.work, &mut s, &mut got),
            Err(Error::Io)
        ));
        let mut cat = bk_catalog(p, &[3])?;
        cat.trees[1].order.clear();
        let mut r = sort_new(StreamKind::BuildKeys);
        p.work.spool_top = 0;
        for i in 0..30u64 {
            let k = b8b_bytes(i, 4000);
            sort_add(
                &mut p.work,
                &mut r,
                &cat,
                TreeId { raw: 1 },
                ChangeKind::Add,
                i,
                &k,
            )?;
        }
        sort_seal(&mut p.work, &mut r, &cat)?;
        let real_end = r.output.span.start + r.output.span.len;
        r.output.span.len += 10;
        p.work.spool_top = real_end + 10;
        r.position = real_end;
        assert!(matches!(
            sort_next(&mut p.work, &mut r, &mut got),
            Err(Error::Corrupt)
        ));
        r.output.span.len = 500_000;
        p.work.spool_top = r.output.span.start + 500_000;
        r.position = r.output.span.start + 300_000;
        assert!(matches!(
            sort_next(&mut p.work, &mut r, &mut got),
            Err(Error::Io)
        ));
    }
    if target_os() as u8 == 2 {
        return Ok(());
    }
    let mut seed_sql = Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT); BEGIN;");
    for i in 1..1601u64 {
        seed_sql.push_str(&Str::from(format!(
            " INSERT INTO t VALUES({i}, 'k{}-abcdefghijklmnopqrstuvwxyz0123456789');",
            (i * 37) % 997
        )));
    }
    seed_sql.push_str(" COMMIT;");
    let check_sql = "SELECT count(*), sum(id), sum(length(v)) FROM t";
    let seeded = {
        let _fs = MemRoot::new();

        let _ = b8_sim(&seed_sql)?;
        let digest = b8_sim(check_sql)?;
        (fs::read("/db")?, digest)
    };
    let (db, digest) = seeded;
    let mut finished = false;
    let mut failed = 0u64;
    for cut in 2..400u64 {
        if finished {
            break;
        }
        {
            let _layer_0 = heme_rt::sim::SimDisk::provide();

            let done = {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                fs::write("/db", &db)?;
                {
                    let got = disk::faults(SimFsFaults {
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
                let ran = b8_sim("CREATE INDEX t_v ON t(v)");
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
                matches!(ran, Ok(_))
            };
            if !done {
                failed += 1;
            }
            finished = done;
            {
                let got = disk::crash(cut);
                got
            };
            {
                let _layer_0 = heme_rt::sys::SimFs::provide();

                assert_eq!(&*b8_sim(check_sql)?, &*digest);
                // The index is absent or complete: every row is reachable through it.
                let has = b8_sim("SELECT count(*) FROM sqlite_schema WHERE name = 't_v'")?;
                if done {
                    assert_eq!(&*has, "1\n");
                }
                if has == "1\n" {
                    assert_eq!(
                        &*b8_sim(&Str::from(format!(
                            "{check_sql} INDEXED BY t_v WHERE v >= ''"
                        )))?,
                        &*digest
                    );
                } else {
                    assert_eq!(&*has, "0\n");
                }
            }
        }
    }
    assert!(finished && failed > 0);
    Ok(())
}

// ---- CREATE INDEX on a single integer key ------------------------------------
#[test]
fn b8i_put_index_int_record_is_put_record_byte_for_byte_on_every_integer_width_boundary()
-> TestResult {
    let slots: Vec<Field> = vec![Field::Column(ColumnId { raw: 0 }), Field::Rowid];
    let edge: Vec<i64> = vec![
        i64::MIN,
        -140_737_488_355_329,
        -140_737_488_355_328,
        -2_147_483_649,
        -2_147_483_648,
        -8_388_609,
        -8_388_608,
        -32_769,
        -32_768,
        -129,
        -128,
        -1,
        0,
        1,
        2,
        127,
        128,
        32_767,
        32_768,
        8_388_607,
        8_388_608,
        2_147_483_647,
        2_147_483_648,
        140_737_488_355_327,
        140_737_488_355_328,
        i64::MAX,
    ];
    let mut mine = Bytes::new();
    let mut theirs = Bytes::new();
    for &rowid in edge.iter() {
        let null: Vec<OwnedVal> = vec![OwnedVal::Null];
        put_index_int_record(None, rowid, &mut mine);
        put_record(&null, rowid, &slots, &mut theirs)?;
        assert!(&mine == &theirs);
        for &key in edge.iter() {
            let vals: Vec<OwnedVal> = vec![OwnedVal::Int(key)];
            put_index_int_record(Some(key), rowid, &mut mine);
            put_record(&vals, rowid, &slots, &mut theirs)?;
            assert!(&mine == &theirs);
        }
    }
    Ok(())
}

/// t(id, a, s) with n rows in scrambled rowid order; s cycles through NULL,
/// ties and integer-width boundaries spanning exactly 2^44 - 1. Then tail.
pub fn b8i_seed(n: u64, tail: &str) -> Str {
    let keys: Vec<Str> = vec![
        Str::lit("NULL"),
        Str::lit("0"),
        Str::lit("1"),
        Str::lit("-1"),
        Str::lit("127"),
        Str::lit("128"),
        Str::lit("-128"),
        Str::lit("-129"),
        Str::lit("32767"),
        Str::lit("32768"),
        Str::lit("-32768"),
        Str::lit("-32769"),
        Str::lit("8388608"),
        Str::lit("-8388609"),
        Str::lit("2147483648"),
        Str::lit("-2147483649"),
        Str::lit("8796093022207"),
        Str::lit("-8796093022208"),
        Str::lit("5"),
        Str::lit("5"),
    ];
    let mut sql = Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, s INT); BEGIN;");
    for i in 0..n {
        let id = (i * 7919) % n;
        sql.push_str(&Str::from(format!(
            " INSERT INTO t VALUES({}, 'r{i}', {});",
            id as i64 - 50,
            keys[(i % keys.len() as u64) as usize]
        )));
    }
    sql.push_str(&Str::from(format!("{tail} COMMIT;")));
    sql
}

/// Index ix's rowids in index order, and whether the integer-key path takes
/// it now (it reads only the table).
pub fn b8i_index(dir: &str, db: &str) -> Result<(Vec<i64>, bool), Error> {
    let p = lp_open(db, dir, 16)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let cat = read_catalog(p, VisibilityAt::Committed)?;
    let mut ti: u64 = 0;
    while !name_eq(&cat.schema.tables[ti as usize].name, "t") {
        ti += 1;
    }
    let tree = cat.tables[ti as usize].secondaries[0];
    let fast = matches!(
        scan_int_keys(p, &cat, ti, tree, BK_INT_KEY_MEM)?,
        IntKeyScan::Ready(_)
    );
    Ok((
        tt_kscan(p, &cat.trees[tree.raw as usize], Direction::Asc)?,
        fast,
    ))
}

/// CREATE INDEX ix ON t(def) after seed: the entries follow a full scan's
/// ORDER BY order, the path taken is the expected one, and a range scan of
/// ix (when col can use it) and stock integrity_check agree.
pub fn b8i_case(
    dir: &str,
    name: &str,
    seed: &str,
    def: &str,
    order: &str,
    col: &str,
    fast: bool,
) -> Result<(), Error> {
    let db = Str::from(format!("{dir}/{name}"));
    let _ = b8_run(dir, &db, seed)?;
    let _ = b8_run(dir, &db, &Str::from(format!("CREATE INDEX ix ON t({def})")))?;
    let (ids, took) = b8i_index(dir, &db)?;
    assert!(took == fast);
    let mut got = Str::new();
    for &id in ids.iter() {
        got.push_str(&Str::from(format!("{id}\n")));
    }
    assert_eq!(
        &*got,
        &*b8_run(
            dir,
            &db,
            &Str::from(format!("SELECT id FROM t NOT INDEXED ORDER BY {order}, id"))
        )?
    );
    if col != "" {
        let range = Str::from(format!(
            "WHERE {col} >= -9000000000000 AND {col} <= 9000000000000"
        ));
        assert_eq!(
            &*b8_run(
                dir,
                &db,
                &Str::from(format!(
                    "SELECT count(*), sum(id) FROM t INDEXED BY ix {range}"
                ))
            )?,
            &*b8_run(
                dir,
                &db,
                &Str::from(format!(
                    "SELECT count(*), sum(id) FROM t NOT INDEXED {range}"
                ))
            )?
        );
    }
    if b8_has_stock() {
        assert_eq!(&*b8_stock(&db, "PRAGMA integrity_check")?, "ok\n");
    };
    Ok(())
}

#[test]
fn glob_partial_indexes_survive_reopen_and_track_writes_across_sqlite_engines() -> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-glob")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let db = Str::from(format!("{dir}/files.db"));
    let setup = "CREATE TABLE files(name TEXT);
INSERT INTO files VALUES('old.txt'),('keep.TXT'),(NULL);
CREATE INDEX docs ON files(name) WHERE name GLOB '*.txt';
CREATE TABLE other(x);
INSERT INTO other VALUES(7);";
    let stock = b8_has_stock();
    if stock {
        let _ = b8_stock(&db, setup)?;
    } else {
        let _ = b8_run(dir, &db, setup)?;
    }
    assert_eq!(&*b8_run(dir, &db, "SELECT x FROM other")?, "7\n");
    let indexed = "SELECT name FROM files INDEXED BY docs WHERE name GLOB '*.txt' ORDER BY name";
    assert_eq!(&*b8_run(dir, &db, indexed)?, "old.txt\n");
    let _ = b8_run(
        dir,
        &db,
        "CREATE INDEX rest ON files(name) WHERE name NOT GLOB '*.txt';
UPDATE files SET name='old.md' WHERE name='old.txt';
INSERT INTO files VALUES('β.txt'),('new.md'),(NULL);
DELETE FROM files WHERE name='keep.TXT';",
    )?;
    let rest = "SELECT name FROM files INDEXED BY rest WHERE name NOT GLOB '*.txt' ORDER BY name";
    assert_eq!(&*b8_run(dir, &db, indexed)?, "β.txt\n");
    assert_eq!(&*b8_run(dir, &db, rest)?, "new.md\nold.md\n");
    if stock {
        assert_eq!(&*b8_stock(&db, indexed)?, "β.txt\n");
        assert_eq!(&*b8_stock(&db, "PRAGMA integrity_check")?, "ok\n");
    };
    Ok(())
}

#[test]
fn glob_partial_indexes_keep_malformed_utf_8_entries_on_backfill_and_insert() -> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-glob-utf8")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let db = Str::from(format!("{dir}/files.db"));
    let stock = b8_has_stock();
    // Some distributions build SQLite with SQLITE_LIKE_DOESNT_MATCH_BLOBS.
    let name = if stock && b8_stock(&db, "SELECT X'61' GLOB 'a'")? == "0\n" {
        "CAST(X'C22E747874' AS TEXT)"
    } else {
        "X'C22E747874'"
    };
    let _ = b8_run(
        dir,
        &db,
        &Str::from(format!(
            "CREATE TABLE files(name TEXT);
INSERT INTO files VALUES(CAST(X'C32E747874' AS TEXT));
CREATE INDEX docs ON files(name) WHERE name GLOB '*.txt';
INSERT INTO files VALUES({name}),(CAST(X'FF2E747874' AS TEXT)),(X'C22E6D64');"
        )),
    )?;
    let indexed =
        "SELECT hex(name) FROM files INDEXED BY docs WHERE name GLOB '*.txt' ORDER BY rowid";
    let scan = "SELECT hex(name) FROM files NOT INDEXED WHERE name GLOB '*.txt' ORDER BY rowid";
    let expected = "C32E747874\nC22E747874\nFF2E747874\n";
    assert_eq!(&*b8_run(dir, &db, indexed)?, &*expected);
    assert_eq!(&*b8_run(dir, &db, scan)?, &*expected);
    if stock {
        assert_eq!(&*b8_stock(&db, "PRAGMA integrity_check")?, "ok\n");
        assert_eq!(&*b8_stock(&db, indexed)?, &*expected);
        assert_eq!(&*b8_stock(&db, scan)?, &*expected);
    };
    Ok(())
}

#[test]
fn b8i_create_index_on_one_integer_key_sorts_in_memory_with_null_ends_and_rowid_ties_else_falls_back_exactly()
-> TestResult {
    let tmp = TempDir::with_prefix("b8-intix")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let seed = b8i_seed(3000, "");
    b8i_case(dir, "asc", &seed, "s", "s", "s", true)?;
    b8i_case(dir, "desc", &seed, "s DESC", "s DESC", "s", true)?;
    b8i_case(dir, "alias", &seed, "id DESC", "id DESC", "id", true)?;
    b8i_case(dir, "empty", &b8i_seed(0, ""), "s", "s", "s", true)?;
    b8i_case(dir, "one", &b8i_seed(1, ""), "s DESC", "s DESC", "s", true)?;
    let long = b8_long();
    b8i_case(
        dir,
        "wide",
        &b8i_seed(3000, " INSERT INTO t VALUES(9000, 'w', 8796093022208);"),
        "s",
        "s",
        "s",
        true,
    )?;
    b8i_case(
        dir,
        "ends",
        &b8i_seed(
            300,
            " INSERT INTO t VALUES(9000, 'lo', -9223372036854775808), (9001, 'hi', 9223372036854775807);",
        ),
        "s DESC",
        "s DESC",
        "s",
        true,
    )?;
    b8i_case(
        dir,
        "text",
        &b8i_seed(3000, " INSERT INTO t VALUES(9000, 'x', 'z');"),
        "s",
        "s",
        "s",
        false,
    )?;
    b8i_case(
        dir,
        "real",
        &b8i_seed(3000, " INSERT INTO t VALUES(9000, 'x', 1.5);"),
        "s DESC",
        "s DESC",
        "s",
        false,
    )?;
    b8i_case(
        dir,
        "spill",
        &b8i_seed(
            300,
            &Str::from(format!(" INSERT INTO t VALUES(9000, '{long}{long}', 3);")),
        ),
        "s",
        "s",
        "s",
        false,
    )?;
    b8i_case(
        dir,
        "nocase",
        &seed,
        "s COLLATE NOCASE",
        "s COLLATE NOCASE",
        "",
        false,
    )?;
    let old = "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT); INSERT INTO t VALUES(4, 'a'), (2, 'b'); ALTER TABLE t ADD COLUMN s INT";
    let rest = "; INSERT INTO t VALUES(3, 'c', -4), (1, 'd', NULL), (5, 'e', 9), (6, 'f', 7)";
    b8i_case(
        dir,
        "added",
        &Str::from(format!("{old}{rest}")),
        "s",
        "s",
        "s",
        true,
    )?;
    b8i_case(
        dir,
        "dflt",
        &Str::from(format!("{old} DEFAULT 7{rest}")),
        "s",
        "s",
        "s",
        false,
    )?;
    Ok(())
}

#[test]
fn b8i_create_unique_index_on_an_integer_key_refuses_a_repeat_before_writing_and_lets_nulls_repeat()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, s INT); INSERT INTO t VALUES(1, 5), (2, NULL), (3, -5), (4, NULL), (5, 5)",
        )?;
        let s = write_session("/db", "/")?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let mut out = Output::memory();
        let result: Result<_, AnyError> = (|| {
            let auto_bad = execute_one(s, "CREATE UNIQUE INDEX ux ON t(s)", false, &mut out);
            assert!(matches!(auto_bad, Err(Error::Constraint)) && !in_transaction(&s.pager));
            let _ = execute_one(s, "BEGIN", false, &mut out)?;
            let bad = execute_one(s, "CREATE UNIQUE INDEX ux ON t(s DESC)", false, &mut out);
            assert!(matches!(bad, Err(Error::Constraint)) && in_transaction(&s.pager));
            let _ = execute_one(s, "DELETE FROM t WHERE id = 5", false, &mut out)?;
            let _ = execute_one(s, "CREATE UNIQUE INDEX ux ON t(s)", false, &mut out)?;
            let _ = execute_one(s, "COMMIT", false, &mut out)?;
            out.buf.clear();
            for &q in [
                "SELECT count(*) FROM sqlite_schema WHERE name='ux'",
                "SELECT id FROM t INDEXED BY ux WHERE s >= -9",
                "SELECT count(*) FROM t INDEXED BY ux WHERE s IS NULL",
            ]
            .iter()
            {
                let _ = execute_one(s, q, false, &mut out)?;
            }
            assert_eq!(&*bytes_to_str(&out.buf)?, "1\n3\n1\n2\n");
            let dup = execute_one(s, "INSERT INTO t VALUES(6, -5)", false, &mut out);
            assert!(matches!(dup, Err(Error::Constraint)));
            Ok(())
        })();
        out.release();
        result
    }
}

#[test]
fn b8b_bk_flush_rejects_interleaved_spool_append_without_overwriting_bytes_or_rewinding_spool_top()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_INDEX], 0)?;
        let p = tt_open("", "sort-interleave", &image, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut cat = bk_catalog(p, &[3])?;
        cat.trees[1].order.clear();
        let mut r = sort_new(StreamKind::BuildKeys);
        for i in 0..20u64 {
            let k = b8b_bytes(i, 4000);
            sort_add(
                &mut p.work,
                &mut r,
                &cat,
                TreeId { raw: 1 },
                ChangeKind::Add,
                i,
                &k,
            )?;
        }
        assert!(r.input.runs >= 1 && r.items.len() >= 1);
        let top_after_run = p.work.spool_top;
        let mut s = spool_new();
        let sentinel = b8b_bytes(999, 70_000);
        spool_row(&mut p.work, &mut s, &sentinel)?;
        let top_after_spool = p.work.spool_top;
        assert!(top_after_spool > top_after_run);
        assert!(matches!(
            sort_seal(&mut p.work, &mut r, &cat),
            Err(Error::Corrupt)
        ));
        assert_eq!(p.work.spool_top, top_after_spool);
        let mut got = Bytes::new();
        assert!(spool_next(&mut p.work, &mut s, &mut got)? && &got == &sentinel);
        assert!(!spool_next(&mut p.work, &mut s, &mut got)?);
        Ok(())
    }
}

#[test]
fn b8b_spool_row_spills_an_oversized_first_row_immediately_while_keeping_exact_budget_row_in_memory()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let image = tt_image(512, 0, &[PAGE_LEAF_TABLE], 0)?;
        let p = tt_open("", "spool-first", &image, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let exact = b8b_bytes(302, BK_SPOOL_MEM - 8);
        let mut s_exact = spool_new();
        spool_row(&mut p.work, &mut s_exact, &exact)?;
        assert!(matches!(s_exact.span, None));
        let over = b8b_bytes(303, BK_SPOOL_MEM - 7);
        let mut s_over = spool_new();
        spool_row(&mut p.work, &mut s_over, &over)?;
        assert!(
            matches!(s_over.span, Some(_))
                && s_over.memory.is_empty()
                && (s_over.memory.capacity() as u64) < BK_STREAM_BUF
        );
        let wide = b8b_bytes(304, 70_000);
        let mut s_wide = spool_new();
        spool_row(&mut p.work, &mut s_wide, &wide)?;
        assert!(
            matches!(s_wide.span, Some(_))
                && s_wide.memory.is_empty()
                && (s_wide.memory.capacity() as u64) < BK_STREAM_BUF
        );
        let mut got = Bytes::new();
        assert!(spool_next(&mut p.work, &mut s_exact, &mut got)? && &got == &exact);
        assert!(spool_next(&mut p.work, &mut s_over, &mut got)? && &got == &over);
        assert!(spool_next(&mut p.work, &mut s_wide, &mut got)? && &got == &wide);
        Ok(())
    }
}
