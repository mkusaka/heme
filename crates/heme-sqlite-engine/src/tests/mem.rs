use super::*;

// Frozen pkg/bsqlite/mem_tests.blood at 5b84331d: its 10 "public" consumer tests from
// frozen_test_ledger.json, verbatim, with the same-file helpers they (or another
// public file) use, verbatim. The ledger names an island
// witness for every internal test.
// ---- memory ceilings: what a query reads and what it holds ----
// Each pin is fail-first against the batch executor it replaced: a projection used to
// pull every overflow page of a row it never printed, and `ORDER BY ... LIMIT k` used
// to hold every scanned row before sorting. The fixtures are real sqlite3 files (the
// embedded `FIXTURE_BASIC`), patched only where a byte has to point at a bad page.
pub fn mem_fixture(b: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    v.extend_from_slice(b);
    v
}

/// Runs one query over the bytes at `/m.db`.
pub fn mem_run(sql: &str) -> Result<Outcome, Error> {
    let p = Pager::open("/m.db")?;
    // every exit, a failed `?` included, closes the descriptor
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(512);
    execute(p, &mut q, &s, &mut out)
}

pub fn mem_sql(sql: &str) -> Result<Str, Error> {
    let p = Pager::open("/m.db")?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(512);
    let _ = execute(p, &mut q, &s, &mut out)?;
    Ok(bytes_to_str(&out).unwrap_or_else(|_| Str::lit("<bad>")))
}

/// The failure text of one query, or `"ok"`.
pub fn mem_error(sql: &str) -> Str {
    (match 'try_1: {
        let _ = match mem_sql(sql) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(e) => error_text(e),
    })
    .to_text()
}

// Adapted helper: the frozen Pager's page_size and usable fields are the
// island's page_size(p) and usable(p) accessors.
/// A copy of `FIXTURE_BASIC` whose overflowing cell points at page 65535, a page no
/// file of this size has. Reading that row's blob must fail; reading any other column
/// of it must not even look.
pub fn mem_broken_overflow() -> Result<Vec<u8>, Error> {
    let mut v = mem_fixture(&FIXTURE_BASIC);
    let wrote = match 'try_2: {
        match fs::write("/m0.db", &v) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    };
    if !wrote {
        return Err(Error::Io);
    }
    let p = Pager::open("/m0.db")?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let ti: u64 = match s.table_index("t") {
        Some(x) => x,
        None => 0,
    };
    let root = s.tables[ti as usize].root;
    let mut pagebuf = Bytes::with_capacity(page_size(p) as usize);
    page_into(p, root, &mut pagebuf)?;
    let page = &pagebuf;
    let hdr = page_header_off(root);
    let n: u64 = page_ncells(page, hdr)?;
    let mut at: u64 = 0;
    let mut found = false;
    let mut i: u64 = 0;
    while i < n {
        let cell = table_leaf_cell(page, page_cell_off(page, hdr, i)?, usable(p))?;
        if cell.local < cell.total {
            // the 4-byte next-page link sits right after the local payload
            at = (root as u64 - 1) * page_size(p) + cell.payload_off + cell.local;
            found = true;
        }
        i += 1;
    }
    let ps = page_size(p);
    if !found {
        return Err(Error::Corrupt);
    }
    let _ = ps;
    // page 65535 is past the end of a 13-page file
    v[at as usize] = 0;
    v[(at + 1) as usize] = 0;
    v[(at + 2) as usize] = 0xff;
    v[(at + 3) as usize] = 0xff;
    Ok(v)
}

#[test]
fn a_projection_that_needs_no_payload_column_never_reads_an_overflow_page() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m.db", &mem_fixture(&FIXTURE_BASIC))?;
        let base = mem_sql("SELECT a FROM t ORDER BY a")?;
        assert_eq!(
            &*base,
            "-9223372036854775808\n-3\n1\n2\n7\n8\n9\n9223372036854775807\n"
        );
        // the same file with the overflow chain of row 5 pointing at no page at all:
        // `a` is the rowid, so the answer must not change by one byte
        let broken = mem_broken_overflow()?;
        fs::write("/m.db", &broken)?;
        let got = mem_sql("SELECT a FROM t ORDER BY a")?;
        assert_eq!(&*got, &*base);
        // the blob column itself still walks that chain, and it now points nowhere
        assert_eq!(&*mem_error("SELECT b FROM t"), "unexpected end of file");
        // a small row needs no chain at all
        assert_eq!(&*mem_error("SELECT c FROM t WHERE a = 1"), "ok");
        // the overflowing row's REAL sits past its 2,000-byte text: that one does
        assert_eq!(
            &*mem_error("SELECT c FROM t WHERE a = 7"),
            "unexpected end of file"
        );
        Ok(())
    }
}

#[test]
fn and_the_same_query_over_the_intact_file_still_prints_every_row() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m.db", &mem_fixture(&FIXTURE_BASIC))?;
        let got = mem_sql("SELECT a, b FROM t ORDER BY a")?;
        assert!(got.contains("alpha"));
        assert_eq!(mem_run("SELECT a FROM t")?.rows, 8);
        Ok(())
    }
}

#[test]
fn a_bounded_order_by_keeps_only_limit_plus_offset_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m.db", &mem_fixture(&FIXTURE_BASIC))?;
        // eight rows, one kept: a batch sort would have held all eight
        let one = mem_run("SELECT a FROM t ORDER BY a+0 LIMIT 1")?;
        assert_eq!(one.rows, 1);
        assert_eq!(one.peak_rows, 1);
        let two = mem_run("SELECT a FROM t ORDER BY a+0 DESC LIMIT 2 OFFSET 1")?;
        assert_eq!(two.rows, 2);
        assert_eq!(two.peak_rows, 3);
        // the cap never changes which rows come out
        let got = mem_sql("SELECT a FROM t ORDER BY a+0 DESC LIMIT 3")?;
        assert_eq!(&*got, "9223372036854775807\n9\n8\n");
        Ok(())
    }
}

#[test]
fn a_plain_where_streams_its_rows_and_holds_none_of_them() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m.db", &mem_fixture(&FIXTURE_BASIC))?;
        let res = mem_run("SELECT a FROM t WHERE a > 0")?;
        assert_eq!(res.rows, 6);
        assert_eq!(res.peak_rows, 0);
        let got = mem_sql("SELECT a FROM t WHERE a > 0")?;
        assert_eq!(&*got, "1\n2\n7\n8\n9\n9223372036854775807\n");
        Ok(())
    }
}

#[test]
fn the_payload_a_query_must_hold_is_only_what_it_compares_sorts_or_groups() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m.db", &mem_fixture(&FIXTURE_BASIC))?;
        let p = Pager::open("/m.db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        let ti: u64 = match s.table_index("t") {
            Some(x) => x,
            None => 0,
        };
        let t = TableRef {
            cols: &s.tables[ti as usize].cols,
            rowid_alias: s.tables[ti as usize].rowid_alias,
            root: s.tables[ti as usize].root,
            without_rowid: false,
            generated: None,
        };
        // `a` is the rowid alias, so a bare projection needs no payload at all
        let mut one = parse_select("SELECT a FROM t")?;
        bind_query(&mut one, t)?;
        assert_eq!(one.need_cmp, 0);
        // comparing `b` (a TEXT column) must hold its bytes
        let mut two = parse_select("SELECT a FROM t WHERE b LIKE 'a%'")?;
        bind_query(&mut two, t)?;
        assert_eq!(two.need_cmp, 2);
        // A computed key materializes its row; native rowid order can stream it.
        let mut three = parse_select("SELECT b FROM t ORDER BY a+0")?;
        bind_query(&mut three, t)?;
        assert_eq!(three.need_cmp, 2);
        Ok(())
    }
}

#[test]
fn a_limit_whose_offset_is_past_any_run_answers_without_wrapping() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m.db", &mem_fixture(&FIXTURE_BASIC))?;
        // The maximum signed OFFSET must never be added to a signed LIMIT.
        let res = mem_run("SELECT a FROM t ORDER BY a LIMIT 5 OFFSET 9223372036854775807")?;
        assert_eq!(res.rows, 0);
        let got = mem_sql("SELECT a FROM t ORDER BY a LIMIT 5 OFFSET 9223372036854775807")?;
        assert_eq!(&*got, "");
        Ok(())
    }
}

#[test]
fn a_real_column_past_an_overflow_prefix_still_prints_as_real() -> TestResult {
    {
        let _fs = MemRoot::new();

        // `x` sits after a 4,000-byte text, past the assembled prefix: its value is an
        // integer serial on disk and must still read back as `5.0`, never `5`
        fs::write("/m.db", &mem_fixture(&FIXTURE_REAL))?;
        let got = mem_sql("SELECT x FROM r")?;
        assert_eq!(&*got, "5.0\n");
        Ok(())
    }
}

#[test]
fn limit_stops_before_the_next_leaf_even_when_that_leaf_is_corrupt() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut bytes = mem_fixture(&FIXTURE_BASIC);
        // Replace the root with a two-child branch. The original leaf becomes
        // its left child; the right child has an invalid page type.
        let first: u64 = 512;
        let usable: u64 = first - bytes[20] as u64;
        let divider: u64 = usable - 13;
        bytes.extend_from_slice(&FIXTURE_BASIC[512..1024]);
        bytes.append(&mut h_zero_page(512, 0));
        h_put_be32(&mut bytes, 28, 15);
        for i in first..(first + 512) {
            bytes[i as usize] = 0;
        }
        bytes[first as usize] = PAGE_INTERIOR_TABLE;
        h_put_be16(&mut bytes, first + 3, 1);
        h_put_be16(&mut bytes, first + 5, divider as u16);
        h_put_be32(&mut bytes, first + 8, 15);
        h_put_be16(&mut bytes, first + 12, divider as u16);
        h_put_be32(&mut bytes, first + divider, 14);
        bytes[(first + divider + 4) as usize] = 0xbf;
        for i in (first + divider + 5)..(first + usable) {
            bytes[i as usize] = 0xff;
        }
        fs::write("/m.db", &bytes)?;
        let p = Pager::open("/m.db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        assert_eq!(s.tables[0].root, 2);
        let start = p.requests;
        let mut q = parse_select("SELECT a FROM t LIMIT 1")?;
        let mut out = Bytes::new();
        let result = execute(p, &mut q, &s, &mut out)?;
        assert!(result.rows == 1 && p.requests == start + 2);
        assert!(&out == b"-9223372036854775808\n");
        assert_eq!(
            &*mem_error("SELECT a FROM t"),
            "corrupt page, cell, or record"
        );
        Ok(())
    }
}

#[test]
fn a_repeated_rowid_pointer_and_a_freeblock_cycle_are_clean_errors() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut bytes = mem_fixture(&FIXTURE_BASIC);
        bytes[522] = bytes[520];
        bytes[523] = bytes[521];
        fs::write("/m.db", &bytes)?;
        assert_eq!(
            &*mem_error("SELECT a FROM t"),
            "corrupt page, cell, or record"
        );
        let mut bad = mem_fixture(&FIXTURE_BASIC);
        h_put_be16(&mut bad, 513, 480);
        h_put_be16(&mut bad, 512 + 480, 480);
        h_put_be16(&mut bad, 512 + 482, 4);
        fs::write("/m.db", &bad)?;
        assert_eq!(
            &*mem_error("SELECT a FROM t"),
            "corrupt page, cell, or record"
        );
        Ok(())
    }
}

#[test]
fn a_clipped_projection_can_advance_revisit_a_real_and_rewind_the_overflow_chain() -> TestResult {
    {
        let _fs = MemRoot::new();

        // r.big has 445 local z's followed by seven 512-byte pages.
        // Terminate in the first overflow page. r.x is the final byte.
        let mut image = mem_fixture(&FIXTURE_REAL);
        image[(2 * 512 + 4 + 19) as usize] = 0;
        fs::write("/m.db", &image)?;
        let p = Pager::open("/m.db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let schema = load_schema(p)?;
        let before = p.requests;
        let mut q = parse_select("SELECT big,x,x,big,x FROM r")?;
        let mut out = Bytes::new();
        let _ = execute(p, &mut q, &schema, &mut out)?;
        let z = vec![b'z'; 445 + 19];
        let text = bytes_to_str(&z)?;
        assert_eq!(
            &*bytes_to_str(&out)?,
            &*Str::from(format!("{text}\t5.0\t5.0\t{text}\t5.0\n"))
        );
        // Root once, overflow twice (one backward projection).
        assert_eq!(p.requests, before + 1 + 2 * 7);
        Ok(())
    }
}

pub fn mem_repeat_str(n: u64, ch: u8) -> Str {
    let mut out = Str::new();
    let unit = match ch {
        b'a' => Str::lit("a"),
        b'b' => Str::lit("b"),
        b'd' => Str::lit("d"),
        b'k' => Str::lit("k"),
        b'm' => Str::lit("m"),
        b'p' => Str::lit("p"),
        b'q' => Str::lit("q"),
        b'r' => Str::lit("r"),
        b'x' => Str::lit("x"),
        b'y' => Str::lit("y"),
        b'Y' => Str::lit("Y"),
        b'Z' => Str::lit("Z"),
        _ => Str::lit("?"),
    };
    for _ in 0..n {
        out.push_str(&unit);
    }
    out
}

#[test]
fn predicate_scratch_is_cleared_before_projection_and_aggregation() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m.db", &mem_fixture(&FIXTURE_REAL))?;
        // Each expression is MAX_BUFFERED_RECORD / 2 + 1 (33,554,433 bytes); together they
        // exceed 64 MiB if predicate scratch survives into projection or aggregation.
        assert_eq!(
            &*mem_sql(
                "SELECT length(zeroblob(33554433)) FROM r WHERE length(zeroblob(33554433)) = 33554433"
            )?,
            "33554433\n"
        );
        assert_eq!(
            &*mem_sql(
                "SELECT length(zeroblob(33554433)) FROM r WHERE length(zeroblob(33554433)) = 33554433 ORDER BY a+0"
            )?,
            "33554433\n"
        );
        assert_eq!(
            &*mem_sql(
                "SELECT count(length(zeroblob(33554433))) FROM r WHERE length(zeroblob(33554433)) = 33554433"
            )?,
            "1\n"
        );
        assert_eq!(
            &*mem_sql(
                "SELECT length(zeroblob(33554433)) FROM r WHERE length(zeroblob(33554433)) = 0"
            )?,
            ""
        );
        // A single expression above 64 MiB still hits ResourceLimit.
        assert!(matches!(
            mem_sql("SELECT length(zeroblob(67108865)) FROM r"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            mem_sql("SELECT length(zeroblob(33554433)) + length(zeroblob(33554433)) FROM r"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            mem_sql(
                "SELECT a FROM r WHERE length(zeroblob(33554433)) + length(zeroblob(33554433)) > 0"
            ),
            Err(Error::ResourceLimit)
        ));
        Ok(())
    }
}

#[test]
fn push_span_reuses_numeric_scratch_across_spilled_widths_boundaries_and_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut db = Database::open_writer("/sp.db", "")?;
        let setup = 'try_3: {
            let _ = match db.exec("CREATE TABLE sp(id INTEGER PRIMARY KEY, a TEXT, i8 INTEGER, b TEXT, fv REAL, i2 INTEGER, i1 INTEGER, rf REAL, i6 INTEGER, c TEXT)") { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
            // Varying middle padding places i8 across the local/overflow boundary on row 1
            // and spreads 8-, 6-, 2-, and 1-byte fields across overflow pages on later rows.
            let _ = match db.exec("INSERT INTO sp VALUES(1, printf('%.500c', 'a'), -9223372036854775807, printf('%.4076c', 'b'), -123456.789, -12345, -42, 7, 140737488355327, printf('%.8c', 'c'))") { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
            let _ = match db.exec("INSERT INTO sp VALUES(2, printf('%.500c', 'a'), 9223372036854775807, printf('%.4084c', 'b'), 3.25, 32000, 12, -9, -140737488355328, printf('%.4c', 'c'))") { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
            let _ = match db.exec("INSERT INTO sp VALUES(3, printf('%.4200c', 'a'), 0, printf('%.128c', 'b'), -0.5, 1, 0, 1, 4611686018427387903, '')") { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
            Ok(())
        };
        Database::close(db);
        if let Err(e) = setup {
            return Err(e.into());
        }
        let p = Pager::open("/sp.db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        let mut q_stream = parse_select("SELECT i8, fv, i2, i1, rf, i6, i1, i8 FROM sp")?;
        let mut out_stream = Bytes::new();
        let _ = execute(p, &mut q_stream, &s, &mut out_stream)?;
        let mut q_mat =
            parse_select("SELECT i8, fv, i2, i1, rf, i6, i1, i8 FROM sp ORDER BY id+0")?;
        let mut out_mat = Bytes::new();
        let _ = execute(p, &mut q_mat, &s, &mut out_mat)?;
        let got_stream = bytes_to_str(&out_stream).unwrap_or_else(|_| Str::lit("<bad>"));
        let got_mat = bytes_to_str(&out_mat).unwrap_or_else(|_| Str::lit("<bad>"));
        assert_eq!(&*got_stream, &*got_mat);
        let want = Str::lit(
            "-9223372036854775807\t-123456.789\t-12345\t-42\t7.0\t140737488355327\t-42\t-9223372036854775807\n9223372036854775807\t3.25\t32000\t12\t-9.0\t-140737488355328\t12\t9223372036854775807\n0\t-0.5\t1\t0\t1.0\t4611686018427387903\t0\t0\n",
        );
        assert_eq!(&*got_stream, &*want);
        Ok(())
    }
}

#[test]
fn skip_proj_skips_placeholder_outrow_allocation_in_emit_emit_join_row_and_union_all() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/sp_skip.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE a(x INT); CREATE TABLE b(y INT); INSERT INTO a VALUES(1),(2),(3),(4); INSERT INTO b VALUES(10),(20),(30);")?;
        // 1. Direct emit() check: skipped rows allocate 0 OutRows and 0 retained bytes.
        let mut q = parse_select("SELECT 1, 2, 3")?;
        let empty_cols: [ColSpec; 0] = [];
        let tref = TableRef {
            cols: &empty_cols,
            rowid_alias: None,
            root: 0,
            without_rowid: false,
            generated: None,
        };
        bind_query(&mut q, tref)?;
        q.stream = false;
        q.offset = 5;
        q.skip_proj = 5;
        q.limit = Some(2);
        let mut acc = accumulator(&q, false);
        let mut out = Output::memory();
        let row = RowView {
            table: tref,
            payload: b"",
            types: &[],
            offsets: &[],
            rowid: 0,
            values: &[],
            aggs: &[],
            sql: SqlState {
                rng: 0,
                changes: 0,
                total_changes: 0,
                last_insert_rowid: 0,
                now_ns: 0,
                now_set: false,
                zone_offset_s: 0,
                schema: false,
            },
            wins: None,
            missing: false,
        };
        acc.results.retained = MAX_RETAINED - 1;
        for i in 0u64..5 {
            let want = i + 1;
            emit(
                &mut db.session.pager,
                &q,
                &row,
                no_tail(),
                &mut acc,
                &mut out,
            )?;
            assert!(
                acc.seen == want
                    && acc.results.rows.is_empty()
                    && acc.results.skipped == want
                    && !acc.stopped
            );
        }
        acc.results.retained = 0;
        emit(
            &mut db.session.pager,
            &q,
            &row,
            no_tail(),
            &mut acc,
            &mut out,
        )?;
        assert!(acc.results.rows.len() == 1 && !acc.stopped);
        emit(
            &mut db.session.pager,
            &q,
            &row,
            no_tail(),
            &mut acc,
            &mut out,
        )?;
        assert!(acc.results.rows.len() == 2 && acc.results.skipped == 5 && acc.stopped);
        // 2. Direct emit_join_row() fast-path check: skipped rows allocate 0 OutRows and stop at offset + limit.
        let mut jq = parse_select("SELECT 1, 2")?;
        bind_query(&mut jq, tref)?;
        jq.stream = false;
        jq.offset = 4;
        jq.skip_proj = 4;
        jq.limit = Some(1);
        let mut jacc = accumulator(&jq, false);
        let tuple = Tuple {
            values: vec![Val::Int(42), Val::Int(99)],
            bytes: Bytes::new(),
            key: Bytes::new(),
            fast: true,
            skip_filter: true,
            direct_cols: vec![0, 1],
            key_peak: 0,
            steps: 0,
            sql: SqlState {
                rng: 0,
                changes: 0,
                total_changes: 0,
                last_insert_rowid: 0,
                now_ns: 0,
                now_set: false,
                zone_offset_s: 0,
                schema: false,
            },
            tvf_guard_end: 0,
            guard_skipped: false,
            pending_inner_res: Residual::None,
            memo_gen: 0,
            usable: 0,
            max_pg: 0,
            reachable: 0,
        };
        jacc.results.retained = MAX_RETAINED - 1;
        for i in 0u64..4 {
            let want = i + 1;
            emit_join_row(
                &mut db.session.pager,
                &jq,
                tref,
                &tuple,
                &mut jacc,
                &mut out,
            )?;
            assert!(
                jacc.seen == want
                    && jacc.results.rows.is_empty()
                    && jacc.results.skipped == want
                    && !jacc.stopped
            );
        }
        jacc.results.retained = 0;
        emit_join_row(
            &mut db.session.pager,
            &jq,
            tref,
            &tuple,
            &mut jacc,
            &mut out,
        )?;
        assert!(
            jacc.results.rows.len() == 1
                && jacc.results.skipped == 4
                && jacc.results.retained == 144
                && jacc.stopped
        );
        // 3. End-to-end join OFFSET + LIMIT and UNION ALL across arms and VALUES.
        let jr = db.query("SELECT a.x, b.y FROM a, b LIMIT 2 OFFSET 9")?;
        assert!(jr.rows.len() == 2 && jr.outcome.peak_rows <= 2);
        let je = db.query("SELECT a.x, b.y FROM a, b LIMIT 2 OFFSET 99")?;
        assert!(je.rows.is_empty() && je.outcome.peak_rows == 0);
        let jh = db.query("SELECT a.x, b.y FROM a, b LIMIT 2 OFFSET 9223372036854775807")?;
        assert!(jh.rows.is_empty() && jh.outcome.peak_rows == 0);
        let mut jst = db.prepare("SELECT a.x, b.y FROM a, b LIMIT ?1 OFFSET ?2")?;
        let jres: Result<(), Error> = 'try_4: {
            match jst.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match jst.bind(2, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            let mut c1 = 0u64;
            while (match jst.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            }) == StepResult::Row
            {
                c1 += 1;
            }
            assert_eq!(c1, 2);
            match jst.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match jst.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match jst.bind(2, &OwnedVal::Int(11)) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            let mut c2 = 0u64;
            while (match jst.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            }) == StepResult::Row
            {
                c2 += 1;
            }
            assert_eq!(c2, 1);
            Ok(())
        };
        checked_finish(jst, db)?;
        if let Err(e) = jres {
            return Err(e.into());
        }
        let ua = db.query("SELECT x FROM a UNION ALL SELECT y FROM b UNION ALL SELECT x + 100 FROM a LIMIT 3 OFFSET 5")?;
        assert_eq!(ua.rows.len() as u64, 3);
        assert!(matches!(ua.rows[0].vals[0], OwnedVal::Int(20)));
        assert!(matches!(ua.rows[1].vals[0], OwnedVal::Int(30)));
        assert!(matches!(ua.rows[2].vals[0], OwnedVal::Int(101)));
        let ua_vals =
            db.query("VALUES(1),(2) UNION ALL VALUES(3),(4) UNION ALL SELECT 5 LIMIT 2 OFFSET 3")?;
        assert_eq!(ua_vals.rows.len() as u64, 2);
        assert!(matches!(ua_vals.rows[0].vals[0], OwnedVal::Int(4)));
        assert!(matches!(ua_vals.rows[1].vals[0], OwnedVal::Int(5)));
        let ua_past = db.query("SELECT x FROM a UNION ALL SELECT y FROM b LIMIT 2 OFFSET 50")?;
        assert_eq!(ua_past.rows.len() as u64, 0);
        let ua_nolim =
            db.query("SELECT 1 UNION ALL SELECT 2 UNION ALL SELECT 3 LIMIT -1 OFFSET 1")?;
        assert_eq!(ua_nolim.rows.len() as u64, 2);
        assert!(matches!(ua_nolim.rows[0].vals[0], OwnedVal::Int(2)));
        assert!(matches!(ua_nolim.rows[1].vals[0], OwnedVal::Int(3)));
        Ok(())
    }
}

#[test]
fn length_of_an_overflowing_blob_reads_only_the_record_header() -> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/blob_len.db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("    CREATE TABLE f(id INTEGER PRIMARY KEY, b BLOB NOT NULL);
    INSERT INTO f(b) VALUES (zeroblob(200000)), (zeroblob(200000)), (zeroblob(200000)), (zeroblob(200000));
    CREATE TABLE mix(id INTEGER PRIMARY KEY, v, tail TEXT);
    INSERT INTO mix VALUES (1, zeroblob(100000), 'after-blob');
    INSERT INTO mix VALUES (2, x'', 'empty');
    INSERT INTO mix VALUES (3, replace(hex(zeroblob(5000)), '00', char(233)), 'utf8');
    INSERT INTO mix VALUES (4, 'abc' || char(0) || hex(zeroblob(5000)), 'nul');
    INSERT INTO mix VALUES (5, NULL, 'null');
    INSERT INTO mix VALUES (6, 12345, 'int');
    INSERT INTO mix VALUES (7, 1.5, 'real');
    CREATE TABLE wr(k INTEGER PRIMARY KEY, b BLOB NOT NULL) WITHOUT ROWID;
    INSERT INTO wr VALUES (1, zeroblob(100000));")?;
        }
        // Aggregate sum(length(b)) over 800 KB of overflowing blobs reads no overflow pages.
        {
            let db = Database::open("/blob_len.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let r0 = db.session.pager.requests;
            let b0 = db.session.pager.bytes_read;
            let rel = db.query("SELECT sum(length(b)) FROM f")?;
            let read_reqs = db.session.pager.requests - r0;
            let read_bytes = db.session.pager.bytes_read - b0;
            assert!(rel.rows.len() == 1 && matches!(rel.rows[0].vals[0], OwnedVal::Int(800000)));
            assert!(read_reqs <= 16 && read_bytes < 65536);
        }
        // Direct projection, filter, ORDER BY, and prepared pull all skip blob overflow pages.
        {
            let db = Database::open("/blob_len.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let b0 = db.session.pager.bytes_read;
            let rel = db.query("SELECT length(b) FROM f ORDER BY id DESC")?;
            assert!(rel.rows.len() == 4 && matches!(rel.rows[0].vals[0], OwnedVal::Int(200000)));
            let flt = db.query("SELECT id FROM f WHERE length(b) = 200000 ORDER BY id")?;
            assert!(flt.rows.len() == 4 && matches!(flt.rows[3].vals[0], OwnedVal::Int(4)));
            let mut st = db.prepare("SELECT length(b) FROM f")?;
            let mut count: u64 = 0;
            let sres = 'try_5: {
                while matches!(
                    match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    },
                    StepResult::Row
                ) {
                    assert!(matches!(
                        match st.column(0) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        },
                        OwnedVal::Int(200000)
                    ));
                    count += 1;
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = sres {
                return Err(e.into());
            }
            assert_eq!(count, 4);
            assert!(db.session.pager.bytes_read - b0 < 65536);
        }
        // Mixed storage classes in one column still load TEXT and numeric values accurately.
        {
            let db = Database::open("/blob_len.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let rel = db.query("SELECT id, length(v), tail FROM mix ORDER BY id")?;
            assert_eq!(rel.rows.len() as u64, 7);
            assert!(matches!(rel.rows[0].vals[1], OwnedVal::Int(100000)));
            assert!(matches!(rel.rows[1].vals[1], OwnedVal::Int(0)));
            assert!(matches!(rel.rows[2].vals[1], OwnedVal::Int(5000)));
            assert!(matches!(rel.rows[3].vals[1], OwnedVal::Int(3)));
            assert!(matches!(rel.rows[4].vals[1], OwnedVal::Null));
            assert!(matches!(rel.rows[5].vals[1], OwnedVal::Int(5)));
            assert!(matches!(rel.rows[6].vals[1], OwnedVal::Int(3)));
            let want_tails: &[Str] = &[
                Str::lit("after-blob"),
                Str::lit("empty"),
                Str::lit("utf8"),
                Str::lit("nul"),
                Str::lit("null"),
                Str::lit("int"),
                Str::lit("real"),
            ];
            for i in 0..want_tails.len() as u64 {
                assert!(
                    (match &rel.rows[i as usize].vals[2] {
                        OwnedVal::Text(xs) => xs == want_tails[i as usize].as_bytes(),
                        _ => false,
                    })
                );
            }
            // When the blob is also compared, projected non-streamed, or aliased, its bytes are still loaded.
            let cmp = db.query("SELECT length(b) FROM f WHERE b = zeroblob(200000)")?;
            assert!(cmp.rows.len() == 4 && matches!(cmp.rows[0].vals[0], OwnedVal::Int(200000)));
            let rv_eq =
                db.query("SELECT length(b) FROM f WHERE (id, b) = (1, zeroblob(200000))")?;
            assert!(
                rv_eq.rows.len() == 1 && matches!(rv_eq.rows[0].vals[0], OwnedVal::Int(200000))
            );
            let rv_in = db.query("SELECT length(b) FROM f WHERE (id, b) IN ((1, zeroblob(200000)), (3, zeroblob(200000))) ORDER BY id")?;
            assert!(
                rv_in.rows.len() == 2
                    && matches!(rv_in.rows[0].vals[0], OwnedVal::Int(200000))
                    && matches!(rv_in.rows[1].vals[0], OwnedVal::Int(200000))
            );
            let rv_sub = db.query(
                "SELECT length(b) FROM f WHERE (id, b) IN (SELECT id, b FROM f WHERE id = 2)",
            )?;
            assert!(
                rv_sub.rows.len() == 1 && matches!(rv_sub.rows[0].vals[0], OwnedVal::Int(200000))
            );
            let both = db.query("SELECT length(b), b FROM f WHERE id = 1")?;
            assert!(both.rows.len() == 1 && matches!(both.rows[0].vals[0], OwnedVal::Int(200000)));
            assert!(
                (match &both.rows[0].vals[1] {
                    OwnedVal::Blob(xs) => xs.len() == 200000,
                    _ => false,
                })
            );
            let al = db.query("SELECT b AS x FROM f WHERE id = 1 ORDER BY length(x)")?;
            assert_eq!(al.rows.len() as u64, 1);
            assert!(
                (match &al.rows[0].vals[0] {
                    OwnedVal::Blob(xs) => xs.len() == 200000,
                    _ => false,
                })
            );
            // Streamed `SELECT length(b), b` streams the bare blob from overflow while reading length from the header.
            let mut out = Output::memory();
            let result: Result<_, AnyError> = (|| {
                let _ = execute_one(
                    &mut db.session,
                    "SELECT length(b), b FROM f WHERE id = 1",
                    false,
                    &mut out,
                )?;
                assert_eq!(out.buf.len() as u64, 6 + 1 + 200000 + 1);
                // WITHOUT ROWID overflowing blob.
                let wr_b0 = db.session.pager.bytes_read;
                let wr = db.query("SELECT sum(length(b)) FROM wr")?;
                assert!(wr.rows.len() == 1 && matches!(wr.rows[0].vals[0], OwnedVal::Int(100000)));
                assert!(db.session.pager.bytes_read - wr_b0 < 65536);
                // A shared ExprId inside a SetTest argument slice disqualifies blob_len_only.
                let Some(cat) = &db.session.catalog else {
                    return Err(Error::Corrupt.into());
                };
                let Some(fi) = cat.schema.table_index("f") else {
                    return Err(Error::Corrupt.into());
                };
                let ft = &cat.schema.tables[fi as usize];
                let fref = TableRef {
                    cols: &ft.cols,
                    rowid_alias: ft.rowid_alias,
                    root: ft.root,
                    without_rowid: false,
                    generated: None,
                };
                let mut sq = parse_select("SELECT length(b) FROM f WHERE (id, b) = (1, x'00')")?;
                bind_query(&mut sq, fref)?;
                let ExprKind::Call(lc) = sq.exprs[sq.cols[0].expr.raw as usize].kind else {
                    return Err(Error::Corrupt.into());
                };
                let len_b = sq.args[lc.first as u64 as usize];
                let Some(fe) = sq.filter else {
                    return Err(Error::Corrupt.into());
                };
                let ExprKind::SetTest(st) = sq.exprs[fe.raw as usize].kind else {
                    return Err(Error::Corrupt.into());
                };
                let Some((base, cnt, _)) = set_test_children(&sq, st) else {
                    return Err(Error::Corrupt.into());
                };
                assert!(cnt >= 2);
                let orig_b = sq.args[(base + 1) as usize];
                sq.args[(base + 1) as usize] = len_b;
                sq.exprs[orig_b.raw as usize].kind = ExprKind::Lit(Val::Null);
                let demand = slot_demand(&sq, fref);
                assert_eq!(demand.blob_len_only.len() as u64, 0);
                // Out-of-range .Extension (not backed by q.operands) still disables blob_len_only.
                let mut eq = parse_select("SELECT length(b) FROM f")?;
                bind_query(&mut eq, fref)?;
                assert!(!slot_demand(&eq, fref).blob_len_only.is_empty());
                let _ = push_node(&mut eq, ExprKind::Extension(0));
                assert_eq!(slot_demand(&eq, fref).blob_len_only.len() as u64, 0);
                Ok(())
            })();
            out.release();
            result?;
        }
        // Parameterized queries (cold + cached DirectRead and prepared SelectPlan) skip blob overflow pages.
        {
            let db = Database::open("/blob_len.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let b0 = db.session.pager.bytes_read;
            let r1 =
                db.query_params("SELECT length(b) FROM f WHERE id = ?1", &[OwnedVal::Int(1)])?;
            assert!(r1.rows.len() == 1 && matches!(r1.rows[0].vals[0], OwnedVal::Int(200000)));
            assert_eq!(db.reads.len() as u64, 1);
            let r2 =
                db.query_params("SELECT length(b) FROM f WHERE id = ?1", &[OwnedVal::Int(2)])?;
            assert!(r2.rows.len() == 1 && matches!(r2.rows[0].vals[0], OwnedVal::Int(200000)));
            let mut sp = db.prepare("SELECT length(b) FROM f WHERE id = ?1")?;
            let sp_res = 'try_6: {
                match sp.bind(1, &OwnedVal::Int(3)) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                assert!(
                    matches!(
                        match sp.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        },
                        StepResult::Row
                    ) && matches!(
                        match sp.column(0) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        },
                        OwnedVal::Int(200000)
                    )
                );
                assert!(matches!(
                    match sp.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    },
                    StepResult::Done
                ));
                Ok(())
            };
            checked_finish(sp, db)?;
            if let Err(e) = sp_res {
                return Err(e.into());
            }
            let mut sc = db.prepare("SELECT length(b), ?1 FROM f")?;
            let mut seen: u64 = 0;
            let sc_res = 'try_7: {
                match sc.bind(1, &OwnedVal::Int(7)) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                while matches!(
                    match sc.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    StepResult::Row
                ) {
                    assert!(
                        matches!(
                            match sc.column(0) {
                                Ok(v) => v,
                                Err(e) => break 'try_7 Err(e),
                            },
                            OwnedVal::Int(200000)
                        ) && matches!(
                            match sc.column(1) {
                                Ok(v) => v,
                                Err(e) => break 'try_7 Err(e),
                            },
                            OwnedVal::Int(7)
                        )
                    );
                    seen += 1;
                }
                Ok(())
            };
            checked_finish(sc, db)?;
            if let Err(e) = sc_res {
                return Err(e.into());
            }
            assert_eq!(seen, 4);
            assert!(db.session.pager.bytes_read - b0 < 65536);
            Ok(())
        }
    }
}
