use super::*;

// ---- malformed files: cycles, oversized cells, bad headers, WAL edges -----
// Every test here pins a fail-first fix: before the hardening these inputs hung,
// recursed without end, allocated from an untrusted size, or read out of bounds.
pub fn h_fixture(b: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    v.extend_from_slice(b);
    v
}

pub fn h_is_corrupt(e: Error) -> bool {
    match e {
        Error::Corrupt => true,
        _ => false,
    }
}

pub fn h_is_invalid_header(e: Error) -> bool {
    match e {
        Error::InvalidHeader => true,
        _ => false,
    }
}

pub fn h_put_be16(v: &mut Vec<u8>, at: u64, n: u16) {
    v[at as usize] = (n >> 8) as u8;
    v[(at + 1) as usize] = n as u8;
}

pub fn h_put_be32(v: &mut Vec<u8>, at: u64, n: u32) {
    v[at as usize] = (n >> 24) as u8;
    v[(at + 1) as usize] = (n >> 16) as u8;
    v[(at + 2) as usize] = (n >> 8) as u8;
    v[(at + 3) as usize] = n as u8;
}

pub fn h_push_be32(v: &mut Vec<u8>, n: u32) {
    v.push((n >> 24) as u8);
    v.push((n >> 16) as u8);
    v.push((n >> 8) as u8);
    v.push(n as u8);
}

pub fn h_run(db: &str, sql: &str) -> Result<String, Error> {
    let mut p = Pager::open(db)?;
    let s = load_schema(&mut p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(512);
    let _ = execute(&mut p, &mut q, &s, &mut out)?;
    Pager::close(p);
    Ok(bytes_to_str(&out).unwrap_or_else(|_| "<bad>".to_string()))
}

pub fn h_zero_page(n: u64, tag: u8) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    let mut i: u64 = 0;
    while i < n {
        v.push(if i == 0 { tag } else { 0 });
        i += 1;
    }
    v
}

/// A WAL header with a correct checksum over its first 24 bytes.
pub fn h_wal_header(ps: u64, salt1: u32, salt2: u32) -> Vec<u8> {
    let mut w: Vec<u8> = Vec::new();
    h_push_be32(&mut w, WAL_MAGIC_NATIVE);
    h_push_be32(&mut w, WAL_VERSION);
    h_push_be32(&mut w, ps as u32);
    h_push_be32(&mut w, 1);
    h_push_be32(&mut w, salt1);
    h_push_be32(&mut w, salt2);
    let mut head: Vec<u8> = Vec::new();
    let mut i: u64 = 0;
    while i < 24 {
        head.push(w[i as usize]);
        i += 1;
    }
    let hv = &head;
    let (c1, c2) = wal_cksum(&hv[..24], 0, 0, false);
    h_push_be32(&mut w, c1);
    h_push_be32(&mut w, c2);
    w
}

/// Appends one checksum-chained frame; returns the running checksum.
pub fn h_wal_frame(
    w: &mut Vec<u8>,
    pgno: u32,
    dbsize: u32,
    page: &[u8],
    salt1: u32,
    salt2: u32,
    c1: u32,
    c2: u32,
) -> (u32, u32) {
    let mut fh: Vec<u8> = Vec::new();
    h_push_be32(&mut fh, pgno);
    h_push_be32(&mut fh, dbsize);
    h_push_be32(&mut fh, salt1);
    h_push_be32(&mut fh, salt2);
    h_push_be32(&mut fh, 0);
    h_push_be32(&mut fh, 0);
    let fhv = &fh;
    let start = w.len() as u64;
    w.extend_from_slice(fhv);
    let (n1, n2) = wal_cksum(&fhv[..8], c1, c2, false);
    let (f1, f2) = wal_cksum(page, n1, n2, false);
    h_put_be32(w, start + 16, f1);
    h_put_be32(w, start + 20, f2);
    w.extend_from_slice(page);
    (f1, f2)
}

#[test]
fn a_b_tree_page_that_points_at_itself_fails_corrupt_not_hang() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/loop.db", &h_fixture(&FIXTURE_BASIC))?;
        let mut p = Pager::open("/loop.db")?;
        let s = load_schema(&mut p)?;
        let ti: u64 = match s.table_index("t") {
            Some(v) => v,
            None => return Err(Error::NotFound.into()),
        };
        let root = s.tables[ti as usize].root;
        Pager::close(p);
        let mut v = h_fixture(&FIXTURE_BASIC);
        let base: u64 = (root as u64 - 1) * 512;
        // interior table page whose only child is itself
        v[base as usize] = PAGE_INTERIOR_TABLE;
        h_put_be16(&mut v, base + 3, 1);
        h_put_be32(&mut v, base + 8, root);
        h_put_be16(&mut v, base + 12, 20);
        h_put_be32(&mut v, base + 20, root);
        v[(base + 24) as usize] = 0;
        fs::write("/loop.db", &v)?;
        let scan = match 'try_1: {
            let _ = match h_run("/loop.db", "SELECT a FROM t") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => h_is_corrupt(e),
        };
        assert!(scan);
        let count = match 'try_2: {
            let _ = match h_run("/loop.db", "SELECT count(*) FROM t") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => h_is_corrupt(e),
        };
        assert!(count);
        Ok(())
    }
}

#[test]
fn a_leaf_cell_claiming_an_8_kib_payload_is_refused_not_allocated() -> TestResult {
    {
        let _fs = MemRoot::new();

        let probe = h_fixture(&FIXTURE_BASIC);
        let pv = &probe;
        let off = be16(pv, 512 + 8)? as u64;
        let mut v = h_fixture(&FIXTURE_BASIC);
        // a 2-byte varint of 8191 as the payload length: more than every page holds
        v[(512 + off) as usize] = 0xbf;
        v[(512 + off + 1) as usize] = 0x7f;
        fs::write("/huge.db", &v)?;
        let hit = match 'try_3: {
            let _ = match h_run("/huge.db", "SELECT a FROM t") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => h_is_corrupt(e),
        };
        assert!(hit);
        Ok(())
    }
}

#[test]
fn a_header_with_fewer_than_480_usable_bytes_is_refused() -> TestResult {
    let mut v = h_fixture(&FIXTURE_BASIC);
    v.truncate(512);
    v[20] = 200;
    let bad = match 'try_4: {
        let _ = match parse_header(&v) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => h_is_invalid_header(e),
    };
    assert!(bad);
    Ok(())
}

#[test]
fn a_trusted_size_past_eof_fails_a_stale_page_count_falls_back_to_file_size() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/big.db", &h_fixture(&FIXTURE_BASIC))?;
        // a valid WAL header: the old pager sized its frame map from this page count
        let w = h_wal_header(512, 0x1234_5678, 0x0bad_f00d);
        fs::write("/big.db-wal", &w)?;
        let mut raw = h_fixture(&FIXTURE_BASIC);
        h_put_be32(&mut raw, 28, 0x7fff_ffff);
        fs::write("/big.db", &raw)?;
        let bad = match 'try_5: {
            let p = match Pager::open("/big.db") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Pager::close(p);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Truncated),
        };
        assert!(bad);
        raw[92] = raw[92] ^ 1;
        fs::write("/big.db", &raw)?;
        let p = Pager::open("/big.db")?;
        assert_eq!(page_count(&p), 13);
        assert_eq!(wal_pages(&p), 0);
        Pager::close(p);
        assert_eq!(&*h_run("/big.db", "SELECT count(*) FROM t")?, "8\n");
        Ok(())
    }
}

#[test]
fn a_wal_whose_page_size_differs_from_the_database_is_refused() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m.db", &h_fixture(&FIXTURE_WAL_DB))?;
        let page = h_zero_page(512, 0);
        let mut w = h_wal_header(512, 7, 9);
        let _ = {
            let c1 = be32(&w, 24)?;
            let c2 = be32(&w, 28)?;
            h_wal_frame(&mut w, 1, 2, &page, 7, 9, c1, c2)
        };
        fs::write("/m.db-wal", &w)?;
        let hit = match 'try_6: {
            let _ = match Pager::open("/m.db") {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => h_is_corrupt(e),
        };
        assert!(hit);
        Ok(())
    }
}

#[test]
fn a_wal_that_grows_the_database_by_two_pages_reads_them_cleanly() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/g.db", &h_fixture(&FIXTURE_WAL_DB))?;
        let ps: u64 = 4096;
        let salt1: u32 = 0x00c0_ffee;
        let salt2: u32 = 0x0000_5eed;
        let mut w = h_wal_header(ps, salt1, salt2);
        let seed1: u32 = be32(&w, 24)?;
        let seed2: u32 = be32(&w, 28)?;
        let p3 = h_zero_page(ps, 0x33);
        let p4 = h_zero_page(ps, 0x34);
        let (c1, c2) = h_wal_frame(&mut w, 3, 0, &p3, salt1, salt2, seed1, seed2);
        let _ = h_wal_frame(&mut w, 4, 4, &p4, salt1, salt2, c1, c2);
        fs::write("/g.db-wal", &w)?;
        // The fixture has a trusted count of two. Installing four pages
        // without changing that header would make pages 3 and 4 disappear.
        assert!(
            (match 'try_7: {
                let p = match Pager::open("/g.db") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Pager::close(p);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        // An outdated counter instead defers to the committed size.
        let mut main = h_fixture(&FIXTURE_WAL_DB);
        main[92] = main[92] ^ 1;
        fs::write("/g.db", &main)?;
        let mut p = Pager::open("/g.db")?;
        assert_eq!(wal_pages(&p), 2);
        assert_eq!(page_count(&p), 4);
        let mut buf = Bytes::with_capacity(ps as usize);
        let _n3: u64 = page_into(&mut p, 3, &mut buf)?;
        assert_eq!(buf[0], 0x33);
        let _n4: u64 = page_into(&mut p, 4, &mut buf)?;
        assert_eq!(buf[0], 0x34);
        let s = load_schema(&mut p)?;
        let mut q = parse_select("SELECT count(*) FROM w")?;
        let mut out = Bytes::with_capacity(64);
        let _ = execute(&mut p, &mut q, &s, &mut out)?;
        assert_eq!(&*bytes_to_str(&out).unwrap_or_default(), "2\n");
        Pager::close(p);
        Ok(())
    }
}

// ---- SQL edges: grouping, HAVING aggregates, LIMIT, ties, "virtual" -------
pub fn h_sql(q: &str) -> Result<String, AnyError> {
    {
        let _fs = MemRoot::new();

        fs::write("/s.db", &h_fixture(&FIXTURE_SQL))?;
        let got = h_run("/s.db", q)?;
        Ok(got)
    }
}

#[test]
fn group_by_projects_the_real_rowid_of_an_integer_primary_key() -> TestResult {
    assert_eq!(
        &*h_sql("SELECT id, count(*) FROM p GROUP BY id ORDER BY id")?,
        "1\t1\n2\t1\n3\t1\n4\t1\n"
    );
    Ok(())
}

#[test]
fn having_compares_a_min_aggregate_never_null() -> TestResult {
    assert_eq!(
        &*h_sql("SELECT k, min(v) FROM t GROUP BY k HAVING min(v) > 0 ORDER BY k")?,
        "\t7\n1\t20\n"
    );
    Ok(())
}

#[test]
fn having_compares_a_max_aggregate_never_null() -> TestResult {
    assert_eq!(
        &*h_sql("SELECT k, max(v) FROM t GROUP BY k HAVING max(v) < 25 ORDER BY k")?,
        "\t7\n2\t10\n3\t0\n"
    );
    Ok(())
}

#[test]
fn limit_0_emits_zero_rows_not_every_row() -> TestResult {
    assert_eq!(&*h_sql("SELECT k FROM t ORDER BY k LIMIT 0")?, "");
    assert_eq!(&*h_sql("SELECT count(*) FROM t LIMIT 0")?, "");
    Ok(())
}

#[test]
fn a_wrapped_count_is_not_the_cell_counting_fast_path() -> TestResult {
    assert_eq!(&*h_sql("SELECT count(*) + 1 FROM t")?, "7\n");
    Ok(())
}

#[test]
fn order_by_desc_keeps_rowid_order_across_equal_keys() -> TestResult {
    assert_eq!(
        &*h_sql("SELECT k, v FROM t ORDER BY k DESC")?,
        "3\t0\n2\t10\n2\t-5\n1\t20\n1\t30\n\t7\n"
    );
    Ok(())
}

#[test]
fn a_column_named_virtual_flag_does_not_hide_its_table() -> TestResult {
    assert_eq!(&*h_sql("SELECT count(*) FROM t")?, "6\n");
    assert_eq!(
        &*h_sql("SELECT virtual_flag FROM t ORDER BY rowid")?,
        "a\n\nb\nc\nd\ne\n"
    );
    assert_eq!(&*h_sql("SELECT count(*) FROM c")?, "0\n");
    Ok(())
}

#[test]
fn a_column_list_groups_nulls_like_sqlite() -> TestResult {
    assert_eq!(
        &*h_sql("SELECT k, count(*) FROM t GROUP BY k ORDER BY k")?,
        "\t1\n1\t2\n2\t2\n3\t1\n"
    );
    Ok(())
}
