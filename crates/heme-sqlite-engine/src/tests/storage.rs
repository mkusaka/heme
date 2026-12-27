use super::*;

// ---- real files: header, schema, rows, overflow, and a live WAL overlay ----
pub fn fixture(b: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    v.extend_from_slice(b);
    v
}

pub fn cell_text(rows: &Vec<Vec<OwnedVal>>, r: u64, c: u64) -> String {
    match &rows[r as usize][c as usize] {
        OwnedVal::Text(s) => bytes_to_str(s).unwrap_or_else(|_| "<malformed>".to_string()),
        OwnedVal::Null => "<null>".to_string(),
        _ => "<not-text>".to_string(),
    }
}

pub fn cell_int(rows: &Vec<Vec<OwnedVal>>, r: u64, c: u64) -> i64 {
    match &rows[r as usize][c as usize] {
        OwnedVal::Int(n) => *n,
        _ => -1,
    }
}

pub fn cell_is_null(rows: &Vec<Vec<OwnedVal>>, r: u64, c: u64) -> bool {
    matches!(rows[r as usize][c as usize], OwnedVal::Null)
}

#[test]
fn opens_a_real_512_byte_page_database() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/t.db", &fixture(&FIXTURE_BASIC))?;
        let p = Pager::open("/t.db")?;
        let h = header(&p);
        assert_eq!(h.page_size, 512);
        assert_eq!(h.page_count, 13);
        assert_eq!(page_count(&p), 13);
        Ok(())
    }
}

#[test]
fn parses_the_schema_of_a_real_database() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/t.db", &fixture(&FIXTURE_BASIC))?;
        let mut p = Pager::open("/t.db")?;
        let s = load_schema(&mut p)?;
        assert_eq!(s.tables.len() as u64, 3);
        let ti: u64 = match s.table_index("t") {
            Some(v) => v,
            None => 99,
        };
        assert_eq!(ti, 0);
        assert_eq!(s.tables[ti as usize].cols.len() as u64, 4);
        assert!(matches!(s.tables[ti as usize].rowid_alias, Some(_)));
        assert!(s.tables[ti as usize].cols[0].integer_pk);
        assert!(matches!(
            s.tables[ti as usize].cols[1].affinity,
            Affinity::Text
        ));
        assert!(matches!(
            s.tables[ti as usize].cols[2].affinity,
            Affinity::Real
        ));
        assert!(matches!(
            s.tables[ti as usize].cols[3].affinity,
            Affinity::Blob
        ));
        assert_eq!(s.indexes.len() as u64, 1);
        assert_eq!(s.indexes[0].layout.keys.len() as u64, 1);
        assert_eq!(s.indexes[0].layout.keys[0].column, 1);
        Ok(())
    }
}

#[test]
fn reads_every_row_including_an_overflowed_text() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/t.db", &fixture(&FIXTURE_BASIC))?;
        let mut p = Pager::open("/t.db")?;
        let s = load_schema(&mut p)?;
        let ti: u64 = match s.table_index("t") {
            Some(v) => v,
            None => 99,
        };
        let mut rows: Vec<Vec<OwnedVal>> = Vec::new();
        collect_rows(&mut p, s.tables[ti as usize].root, &mut rows)?;
        assert_eq!(rows.len() as u64, 8);
        // scanned in rowid order: MIN, -3, 1, 2, 7, 8, 9, MAX.
        // The INTEGER PRIMARY KEY column is stored as NULL; the value lives in the rowid.
        assert!(cell_is_null(&rows, 0, 0));
        assert_eq!(&*cell_text(&rows, 0, 1), "min");
        assert_eq!(&*cell_text(&rows, 1, 1), "béta");
        assert_eq!(&*cell_text(&rows, 2, 1), "alpha");
        assert!(cell_is_null(&rows, 3, 1));
        assert!(cell_is_null(&rows, 3, 2));
        assert_eq!(cell_text(&rows, 4, 1).len() as u64, 2000);
        assert_eq!(&*cell_text(&rows, 7, 1), "max");
        Ok(())
    }
}

pub fn run_sql(db: &str, sql: &str) -> Result<String, Error> {
    let mut p = Pager::open(db)?;
    let s = load_schema(&mut p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(256);
    let _res = execute(&mut p, &mut q, &s, &mut out)?;
    Pager::close(p);
    Ok(bytes_to_str(&out).unwrap_or_else(|_| "<bad>".to_string()))
}

#[test]
fn group_by_projects_the_group_column_and_its_count() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/g.db", &fixture(&FIXTURE_BASIC))?;
        let got = run_sql("/g.db", "SELECT b, count(*) FROM t GROUP BY b ORDER BY b")?;
        assert!(got.contains("alpha\t2\n"));
        Ok(())
    }
}

#[test]
fn distinct_collapses_repeated_values() -> TestResult {
    let qq = parse_select("SELECT DISTINCT b FROM t ORDER BY b")?;
    assert!(qq.distinct);
    assert_eq!(qq.cols.len() as u64, 1);
    {
        let _fs = MemRoot::new();

        fs::write("/d.db", &fixture(&FIXTURE_BASIC))?;
        let got = run_sql("/d.db", "SELECT DISTINCT b FROM t ORDER BY b")?;
        assert!(got.contains("\nalpha\n"));
        assert!(!got.contains("alpha\nalpha"));
        Ok(())
    }
}

#[test]
fn an_aggregate_over_an_empty_table_still_returns_one_row() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/e.db", &fixture(&FIXTURE_BASIC))?;
        let got = run_sql("/e.db", "SELECT count(*) FROM empty")?;
        assert_eq!(&*got, "0\n");
        Ok(())
    }
}

#[test]
fn a_live_uncheckpointed_wal_is_layered_over_the_main_file() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/w.db", &fixture(&FIXTURE_WAL_DB))?;
        fs::write("/w.db-wal", &fixture(&FIXTURE_WAL))?;
        let mut p = Pager::open("/w.db")?;
        assert!(wal_pages(&p) > 0);
        assert_eq!(page_count(&p), 2);
        let s = load_schema(&mut p)?;
        let ti: u64 = match s.table_index("w") {
            Some(v) => v,
            None => 99,
        };
        let mut rows: Vec<Vec<OwnedVal>> = Vec::new();
        collect_rows(&mut p, s.tables[ti as usize].root, &mut rows)?;
        assert_eq!(rows.len() as u64, 4);
        assert_eq!(&*cell_text(&rows, 0, 1), "updated");
        assert_eq!(&*cell_text(&rows, 2, 1), "inwal");
        assert_eq!(&*cell_text(&rows, 3, 1), "second");
        Ok(())
    }
}

#[test]
fn a_torn_wal_tail_is_ignored_past_the_last_commit_frame() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/w.db", &fixture(&FIXTURE_WAL_DB))?;
        let mut torn = fixture(&FIXTURE_WAL);
        let n = torn.len() as u64;
        let mut i: u64 = 0;
        while i < 200 && i < n {
            let at: u64 = n - 1 - i;
            let b = torn[at as usize];
            torn[at as usize] = b ^ 0xff;
            i += 1;
        }
        fs::write("/w.db-wal", &torn)?;
        let p = Pager::open("/w.db")?;
        // a mangled tail must not corrupt the committed prefix
        assert_eq!(page_count(&p), 2);
        Ok(())
    }
}

#[test]
fn a_wal_with_only_a_valid_header_maps_no_frames() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/w.db", &fixture(&FIXTURE_WAL_DB))?;
        let w = fixture(&FIXTURE_WAL);
        let mut head: Vec<u8> = Vec::new();
        let mut i: u64 = 0;
        while i < WAL_HEADER_LEN {
            head.push(w[i as usize]);
            i += 1;
        }
        fs::write("/w.db-wal", &head)?;
        let p = Pager::open("/w.db")?;
        assert_eq!(wal_pages(&p), 0);
        Ok(())
    }
}

#[test]
fn walks_the_index_b_tree_for_an_equality_key() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/ix.db", &fixture(&FIXTURE_BASIC))?;
        let mut p = Pager::open("/ix.db")?;
        let s = load_schema(&mut p)?;
        let ix = &s.indexes[0];
        assert_eq!(ix.layout.keys.len() as u64, 1);
        let edge = Edge {
            value: Val::LitText { off: 0, len: 5 },
            inclusive: true,
        };
        let span = Bounds {
            lo: Some(edge),
            hi: Some(edge),
            equal: true,
        };
        let plan = IndexPlan {
            root: ix.root,
            arity: ix.layout.arity,
            access: IndexAccess::Bounded(ix.layout.keys[0], Affinity::Text, span),
            tail: IndexTail::Rowid,
            unique_eq: false,
            all_stripped: false,
        };
        let lits = "alpha".as_bytes().to_vec();
        let mut rowids: Vec<i64> = Vec::new();
        index_rowids(&mut p, &plan, &lits, INDEX_PROBE_CAP, &mut rowids)?;
        assert_eq!(rowids.len() as u64, 2);
        assert_eq!(rowids[0], 1);
        assert_eq!(rowids[1], 9);
        Pager::close(p);
        Ok(())
    }
}

#[test]
fn an_equality_on_an_indexed_column_takes_the_index_probe() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/iq.db", &fixture(&FIXTURE_BASIC))?;
        let mut p = Pager::open("/iq.db")?;
        let s = load_schema(&mut p)?;
        let mut q = parse_select("SELECT a, b FROM t WHERE b = 'alpha' ORDER BY a")?;
        let mut out = Bytes::with_capacity(64);
        let res = execute(&mut p, &mut q, &s, &mut out)?;
        let got = bytes_to_str(&out).unwrap_or_default();
        assert_eq!(&*got, "1\talpha\n9\talpha\n");
        match res.plan {
            Plan::IndexEq => {}
            _ => return Err(Error::Usage.into()),
        }
        Pager::close(p);
        Ok(())
    }
}

#[test]
fn an_index_probe_for_an_absent_key_yields_no_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/in.db", &fixture(&FIXTURE_BASIC))?;
        let mut p = Pager::open("/in.db")?;
        let s = load_schema(&mut p)?;
        let mut q = parse_select("SELECT a FROM t WHERE b = 'nosuch'")?;
        let mut out = Bytes::with_capacity(64);
        let _res = execute(&mut p, &mut q, &s, &mut out)?;
        let got = bytes_to_str(&out).unwrap_or_else(|_| "<bad>".to_string());
        assert_eq!(&*got, "");
        Pager::close(p);
        Ok(())
    }
}

#[test]
fn take_chain_rejects_stale_revision_own_page_root_page_and_invalid_overflow_heads() -> TestResult {
    {
        let _fs = MemRoot::new();

        let image = tt_image(512, 0, &[PAGE_LEAF_TABLE, PAGE_LEAF_TABLE], 0)?;
        let p = tt_open("", "tc.db", &image, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        begin(p, Transaction::Explicit)?;
        let spec = tt_table(2);
        let stale_rev = p.mutation;
        let extra = allocate_page(p, PageUse::Overflow(spec.id))?;
        let ovf = detached_page(&extra);
        attach_page(p, extra, pg(3), 0)?;
        assert!(p.mutation != stale_rev);
        let good_pos = Place {
            page: pg(3),
            slot: CellId { raw: 0 },
            side: Side::At,
            height: 0,
            revision: p.mutation,
        };
        let stale_pos = Place {
            page: pg(3),
            slot: CellId { raw: 0 },
            side: Side::At,
            height: 0,
            revision: stale_rev,
        };
        let good_data = Payload {
            page: pg(3),
            off: 200,
            total: 1000,
            local: 100,
            first: Some(ovf),
        };
        assert!(take_chain_is_corrupt(p, &spec, stale_pos, good_data));
        assert!(take_chain_is_corrupt(
            p,
            &spec,
            good_pos,
            Payload {
                page: pg(3),
                off: 200,
                total: 1000,
                local: 100,
                first: Some(pg(3))
            }
        ));
        assert!(take_chain_is_corrupt(
            p,
            &spec,
            good_pos,
            Payload {
                page: pg(3),
                off: 200,
                total: 1000,
                local: 100,
                first: Some(pg(2))
            }
        ));
        assert!(take_chain_is_corrupt(
            p,
            &spec,
            good_pos,
            Payload {
                page: pg(3),
                off: 200,
                total: 1000,
                local: 100,
                first: Some(pg(1))
            }
        ));
        assert!(take_chain_is_corrupt(
            p,
            &spec,
            good_pos,
            Payload {
                page: pg(3),
                off: 200,
                total: 1000,
                local: 100,
                first: Some(PageId { raw: 999 })
            }
        ));
        // Valid overflow head succeeds and inline payload still returns .None.
        let none_data = Payload {
            page: pg(3),
            off: 200,
            total: 100,
            local: 100,
            first: None,
        };
        let got_none = match take_chain(p, &spec, good_pos, none_data)? {
            None => true,
            Some(ch) => {
                finish_chain(p, ch, pg(3), 200)?;
                false
            }
        };
        assert!(got_none);
        let got_some = match take_chain(p, &spec, good_pos, good_data)? {
            None => false,
            Some(ch) => {
                let ok = chain_first(&ch) == ovf && chain_bytes(&ch) == 900;
                finish_chain(p, ch, pg(3), 200)?;
                ok
            }
        };
        assert!(got_some);
        abort(p)?;
        Ok(())
    }
}

pub fn take_chain_is_corrupt(p: &mut Pager, spec: &TreeSpec, pos: Place, data: Payload) -> bool {
    match take_chain(p, spec, pos, data) {
        Err(Error::Corrupt) => true,
        Err(_) => false,
        Ok(None) => false,
        Ok(Some(ch)) => {
            if matches!(finish_chain(p, ch, pos.page, data.off), Err(_)) {}
            false
        }
    }
}
