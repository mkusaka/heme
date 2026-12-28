use super::*;

pub fn read_index_records(dir: &str, db: &str, table_name: &str) -> Result<Vec<Vec<u8>>, Error> {
    let p = lp_open(db, dir, 16)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let cat = read_catalog(p, VisibilityAt::Committed)?;
    let Some(ti) = cat.schema.table_index(table_name) else {
        return Err(Error::NotFound);
    };
    let tree = cat.tables[ti as usize].secondaries[0];
    let spec = &cat.trees[tree.raw as usize];
    let mut c = open_cursor(p, spec, VisibilityAt::Committed, Direction::Asc);
    let mut d = decode_new();
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut at = first(p, spec, &mut c)?;
    while let Some(pos) = at {
        let data = payload_at(p, spec, &c, pos)?;
        load_payload(p, VisibilityAt::Committed, data, &mut d.bytes)?;
        out.push((&d.bytes).to_vec());
        at = advance(p, spec, &mut c, &mut d)?;
    }
    Ok(out)
}

pub fn assert_index_build_parity(
    dir: &str,
    name: &str,
    seed: &str,
    ddl: &str,
) -> Result<(), Error> {
    let fast_db = Str::from(format!("{dir}/{name}_fast.db"));
    let slow_db = Str::from(format!("{dir}/{name}_slow.db"));
    let _ = b8_run(dir, &fast_db, seed)?;
    let _ = b8_run(dir, &slow_db, seed)?;
    let _ = b8_run(
        dir,
        &fast_db,
        &Str::from(format!("PRAGMA bsqlite_fast_paths = 1; {ddl}")),
    )?;
    let _ = b8_run(
        dir,
        &slow_db,
        &Str::from(format!("PRAGMA bsqlite_fast_paths = 0; {ddl}")),
    )?;
    let fast_recs = read_index_records(dir, &fast_db, "t")?;
    let slow_recs = read_index_records(dir, &slow_db, "t")?;
    assert_eq!(fast_recs.len() as u64, slow_recs.len() as u64);
    for i in 0..fast_recs.len() as u64 {
        assert!(&fast_recs[i as usize] == &slow_recs[i as usize]);
    }
    let fast_bytes = fs::read(&fast_db).map_err(|_| Error::Io)?;
    let slow_bytes = fs::read(&slow_db).map_err(|_| Error::Io)?;
    assert!(&fast_bytes == &slow_bytes);
    if b8_has_stock() {
        assert_eq!(&*b8_stock(&fast_db, "PRAGMA integrity_check")?, "ok\n");
    };
    Ok(())
}

pub fn index_takes_general_fast_path(dir: &str, db: &str, mem_cap: u64) -> Result<bool, Error> {
    let p = lp_open(db, dir, 16)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let cat = read_catalog(p, VisibilityAt::Committed)?;
    let Some(ti) = cat.schema.table_index("t") else {
        return Err(Error::NotFound);
    };
    let tree = cat.tables[ti as usize].secondaries[0];
    Ok(matches!(
        scan_int_keys(p, &cat, ti, tree, mem_cap)?,
        IntKeyScan::TryGeneral
    ) && collect_index_keys(p, &cat, ti, tree, mem_cap)?.is_some())
}

pub fn index_takes_int_fast_path(dir: &str, db: &str, mem_cap: u64) -> Result<bool, Error> {
    let p = lp_open(db, dir, 16)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let cat = read_catalog(p, VisibilityAt::Committed)?;
    let Some(ti) = cat.schema.table_index("t") else {
        return Err(Error::NotFound);
    };
    let tree = cat.tables[ti as usize].secondaries[0];
    Ok(matches!(
        scan_int_keys(p, &cat, ti, tree, mem_cap)?,
        IntKeyScan::Ready(_)
    ))
}

pub fn mixed_index_seed() -> Str {
    let vals: Vec<Str> = vec![
        Str::lit("NULL"),
        Str::lit("NULL"),
        Str::lit("-9223372036854775808"),
        Str::lit("9223372036854775807"),
        Str::lit("-9223372036854775808.0"),
        Str::lit("9223372036854774784.0"),
        Str::lit("9223372036854775808.0"),
        Str::lit("-9007199254740993"),
        Str::lit("-9007199254740992"),
        Str::lit("-9007199254740992.0"),
        Str::lit("9007199254740992"),
        Str::lit("9007199254740992.0"),
        Str::lit("9007199254740993"),
        Str::lit("-0.0"),
        Str::lit("0.0"),
        Str::lit("0"),
        Str::lit("1"),
        Str::lit("-1"),
        Str::lit("1.5"),
        Str::lit("-1e999"),
        Str::lit("1e999"),
        Str::lit("''"),
        Str::lit("'   '"),
        Str::lit("'a'"),
        Str::lit("'A'"),
        Str::lit("'a '"),
        Str::lit("'a   '"),
        Str::lit("'A  '"),
        Str::lit("'a\t'"),
        Str::lit("'a b'"),
        Str::lit("CAST(X'6100' AS TEXT)"),
        Str::lit("CAST(X'61007A' AS TEXT)"),
        Str::lit("CAST(X'410061' AS TEXT)"),
        Str::lit("CAST(X'6101' AS TEXT)"),
        Str::lit("CAST(X'00' AS TEXT)"),
        Str::lit("'βeta'"),
        Str::lit("'Βeta'"),
        Str::lit("X''"),
        Str::lit("X'00'"),
        Str::lit("X'61'"),
        Str::lit("X'6100'"),
        Str::lit("X'6120'"),
        Str::lit("X'FF'"),
    ];
    let mut sql = Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, a, b, c, d, pad TEXT); BEGIN;");
    let n = vals.len() as u64;
    for i in 0..(n * 2) {
        let id = ((i * 37) % (n * 2)) as i64 - 20;
        let va = &vals[((i * 13) % n) as usize];
        let vb = &vals[((i * 7 + 3) % n) as usize];
        let vc = &vals[((i * 11 + 5) % n) as usize];
        let vd = (i % 5) as i64;
        sql.push_str(&Str::from(format!(
            " INSERT INTO t VALUES({id}, {va}, {vb}, {vc}, {vd}, '{{\"pad\":\"unindexed-{i}\"}}');"
        )));
    }
    // Add > 64 rows sharing a > 40B prefix (hits MSD_MAX_DEPTH fallback).
    let prefix = "shared_prefix_0123456789_abcdefghijklmnopqrstuv_";
    for i in 0..80u64 {
        let id = 1000 + ((i * 29) % 80) as i64;
        let tag = if i % 2 == 0 { "Ab" } else { "aB" };
        let tail = if i % 3 == 0 { "   " } else { "" };
        let k = (i * 17) % 25;
        sql.push_str(&Str::from(format!(" INSERT INTO t VALUES({id}, '{prefix}{tag}{k}{tail}', '{tag}{k}{tail}', {k}, {}, '{{\"p\":{i}}}');", i % 4)));
    }
    // Add 140 rows diverging inside bytes 5..40 with two 70-row NOCASE sub-buckets
    // to exercise recursive MSD radix splitting across BINARY, NOCASE, RTRIM, and DESC.
    let mid_prefix = "msd_p01234_";
    for i in 0..140u64 {
        let id = 2000 + ((i * 29) % 140) as i64;
        let grp = if i % 4 == 0 {
            "AA___"
        } else if i % 4 == 2 {
            "aa___"
        } else if i % 4 == 1 {
            "BB___"
        } else {
            "bb___"
        };
        let tail = if i % 3 == 0 { "   " } else { "" };
        let k = (i * 17) % 25;
        sql.push_str(&Str::from(format!(" INSERT INTO t VALUES({id}, '{mid_prefix}{grp}{k}{tail}', '{grp}{k}{tail}', {k}, {}, '{{\"m\":{i}}}');", i % 4)));
    }
    // Add >= 64 TEXT and >= 64 BLOB keys of >= 58 bytes (2-byte serial varint >= 128)
    // sharing a 10-byte prefix so both encoding and chunk40_0's page_varint path run.
    let long_suffix = "_01234567890123456789012345678901234567890123456789";
    for i in 0..70u64 {
        let tid = 3000 + ((i * 29) % 70) as i64;
        let bid = 4000 + ((i * 29) % 70) as i64;
        let tag = if i % 2 == 0 { "Cc" } else { "cC" };
        let tail = if i % 3 == 0 { "   " } else { "" };
        let k = (i * 17) % 25;
        sql.push_str(&Str::from(format!(" INSERT INTO t VALUES({tid}, 'long_txt__{tag}{k}{long_suffix}{tail}', '{tag}{k}', {k}, {}, '{{\"t\":{i}}}');", i % 4)));
        sql.push_str(&Str::from(format!(" INSERT INTO t VALUES({bid}, CAST('long_blb__{k}{long_suffix}' AS BLOB), '{tag}{k}', {k}, {}, '{{\"b\":{i}}}');", i % 4)));
    }
    sql.push_str(" COMMIT;");
    sql
}

#[test]
fn in_memory_index_build_matches_fallback_byte_for_byte_across_mixed_types_collations_and_composites()
-> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-ix-parity")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let seed = mixed_index_seed();
    let cases: Vec<(Str, Str)> = vec![
        (Str::lit("a_asc"), Str::lit("CREATE INDEX ix ON t(a);")),
        (
            Str::lit("a_desc"),
            Str::lit("CREATE INDEX ix ON t(a DESC);"),
        ),
        (
            Str::lit("a_nc_asc"),
            Str::lit("CREATE INDEX ix ON t(a COLLATE NOCASE);"),
        ),
        (
            Str::lit("a_nc_desc"),
            Str::lit("CREATE INDEX ix ON t(a COLLATE NOCASE DESC);"),
        ),
        (
            Str::lit("a_rt_asc"),
            Str::lit("CREATE INDEX ix ON t(a COLLATE RTRIM);"),
        ),
        (
            Str::lit("a_rt_desc"),
            Str::lit("CREATE INDEX ix ON t(a COLLATE RTRIM DESC);"),
        ),
        (
            Str::lit("ab_desc"),
            Str::lit("CREATE INDEX ix ON t(a, b DESC);"),
        ),
        (
            Str::lit("ad_b"),
            Str::lit("CREATE INDEX ix ON t(a DESC, b COLLATE NOCASE);"),
        ),
        (
            Str::lit("abc"),
            Str::lit("CREATE INDEX ix ON t(a COLLATE RTRIM, b DESC, c);"),
        ),
        (
            Str::lit("abcd"),
            Str::lit("CREATE INDEX ix ON t(d, a COLLATE NOCASE, b DESC, c);"),
        ),
        (
            Str::lit("dup_col"),
            Str::lit("CREATE INDEX ix ON t(a COLLATE NOCASE, a DESC);"),
        ),
        (
            Str::lit("a_id"),
            Str::lit("CREATE UNIQUE INDEX ix ON t(a, id);"),
        ),
        (
            Str::lit("id_desc_a"),
            Str::lit("CREATE INDEX ix ON t(id DESC, a);"),
        ),
    ];
    for (name, ddl) in cases.iter() {
        assert_index_build_parity(dir, name, &seed, ddl)?;
        assert!(index_takes_general_fast_path(
            dir,
            &Str::from(format!("{dir}/{name}_fast.db")),
            BK_INT_KEY_MEM
        )?);
    }
    Ok(())
}

#[test]
fn in_memory_index_build_normalizes_stored_nan_and_non_canonical_integer_serials() -> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-ix-nan")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let base = Str::from(format!("{dir}/base.db"));
    let _ = b8_run(
        dir,
        &base,
        "CREATE TABLE t(id INTEGER PRIMARY KEY, x); INSERT INTO t VALUES(1, 1.5), (2, -0.0), (3, NULL), (4, 42), (5, 1);",
    )?;
    // Replace row 1's 1.5 (0x3ff8000000000000) with a stored IEEE-754 quiet NaN (0x7ff8000000000001),
    // and row 4's [3, 0, 1, 42] with a non-canonical serial-1 zero [3, 0, 1, 0].
    let mut raw = fs::read(&base).map_err(|_| Error::Io)?;
    let needle: [u8; 8] = [0x3f, 0xf8, 0, 0, 0, 0, 0, 0];
    let int_needle: [u8; 4] = [3, 0, 1, 42];
    let mut patched_nan = false;
    let mut patched_int = false;
    for i in 4096..=(raw.len() as u64 - 4) {
        if !patched_nan
            && i + 8 <= raw.len() as u64
            && &(&raw)[i as usize..(i + 8) as usize] == &needle[..8]
        {
            raw[i as usize] = 0x7f;
            raw[(i + 1) as usize] = 0xf8;
            raw[(i + 7) as usize] = 0x01;
            patched_nan = true;
        }
        if !patched_int && &(&raw)[i as usize..(i + 4) as usize] == &int_needle[..4] {
            raw[(i + 3) as usize] = 0;
            patched_int = true;
        }
    }
    assert!(patched_nan && patched_int);
    let fast_db = Str::from(format!("{dir}/fast.db"));
    let slow_db = Str::from(format!("{dir}/slow.db"));
    fs::write(&fast_db, &raw).map_err(|_| Error::Io)?;
    fs::write(&slow_db, &raw).map_err(|_| Error::Io)?;
    let _ = b8_run(
        dir,
        &fast_db,
        "PRAGMA bsqlite_fast_paths = 1; CREATE INDEX ix ON t(x DESC);",
    )?;
    let _ = b8_run(
        dir,
        &slow_db,
        "PRAGMA bsqlite_fast_paths = 0; CREATE INDEX ix ON t(x DESC);",
    )?;
    assert!(index_takes_general_fast_path(
        dir,
        &fast_db,
        BK_INT_KEY_MEM
    )?);
    let fast_recs = read_index_records(dir, &fast_db, "t")?;
    let slow_recs = read_index_records(dir, &slow_db, "t")?;
    assert!(fast_recs.len() == 5 && slow_recs.len() == 5);
    for i in 0..5u64 {
        assert!(&fast_recs[i as usize] == &slow_recs[i as usize]);
    }
    // Non-canonical serial-1 zero must canonicalize to serial 8 (row 4, after -0.0 row 2),
    // and stored NaN must canonicalize to serial 0 (NULL), placed last under DESC.
    assert_eq!(fast_recs[2][1], 8);
    assert!(fast_recs[3][1] == 0 && fast_recs[4][1] == 0);
    if b8_has_stock() {
        assert_eq!(&*b8_stock(&fast_db, "PRAGMA integrity_check")?, "ok\n");
    };
    Ok(())
}

#[test]
fn wide_span_integer_index_build_sorts_low_bit_ties_in_memory_and_matches_fallback() -> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-ix-wide")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let mut seed = Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, w INT, pad TEXT); BEGIN;");
    let vals: Vec<Str> = vec![
        Str::lit("NULL"),
        Str::lit("-9223372036854775808"),
        Str::lit("-9223372036854775807"),
        Str::lit("-9223372036854775806"),
        Str::lit("9223372036854775805"),
        Str::lit("9223372036854775806"),
        Str::lit("9223372036854775807"),
        Str::lit("0"),
        Str::lit("1"),
        Str::lit("2"),
        Str::lit("1048575"),
        Str::lit("1048576"),
        Str::lit("-1"),
        Str::lit("-1048576"),
    ];
    for i in 0..200u64 {
        let v = &vals[((i * 5) % vals.len() as u64) as usize];
        seed.push_str(&Str::from(format!(
            " INSERT INTO t VALUES({}, {v}, 'p{i}');",
            i + 1
        )));
    }
    seed.push_str(" COMMIT;");
    assert_index_build_parity(dir, "wide_asc", &seed, "CREATE INDEX ix ON t(w);")?;
    assert_index_build_parity(dir, "wide_desc", &seed, "CREATE INDEX ix ON t(w DESC);")?;
    let (_, took) = b8i_index(dir, &Str::from(format!("{dir}/wide_asc_fast.db")))?;
    assert!(took);
    Ok(())
}

#[test]
fn in_memory_index_build_handles_alter_table_defaults_overflow_rows_and_memory_cap_fallback()
-> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-ix-fallback")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // Short records with NULL default take the fast path.
    let null_dflt = "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT); INSERT INTO t VALUES(2, 'b'), (1, 'a'); ALTER TABLE t ADD COLUMN b TEXT; INSERT INTO t VALUES(3, 'c', 'x'), (4, 'a', NULL);";
    assert_index_build_parity(dir, "null_dflt", null_dflt, "CREATE INDEX ix ON t(b, a);")?;
    assert!(index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/null_dflt_fast.db")),
        BK_INT_KEY_MEM
    )?);
    // Short records with non-NULL default on an indexed column fall back cleanly.
    let lit_dflt = "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT); INSERT INTO t VALUES(2, 'b'), (1, 'a'); ALTER TABLE t ADD COLUMN b TEXT DEFAULT 'mid'; INSERT INTO t VALUES(3, 'c', 'aaa'), (4, 'd', 'zzz');";
    assert_index_build_parity(dir, "lit_dflt", lit_dflt, "CREATE INDEX ix ON t(b, a);")?;
    assert!(!index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/lit_dflt_fast.db")),
        BK_INT_KEY_MEM
    )?);
    // Unindexed non-NULL literal default still uses the fast path.
    assert_index_build_parity(dir, "unidx_dflt", lit_dflt, "CREATE INDEX ix ON t(a);")?;
    assert!(index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/unidx_dflt_fast.db")),
        BK_INT_KEY_MEM
    )?);
    // Expression default (dflt_short_unsupported) on any column falls back cleanly.
    let expr_dflt = "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, e INT DEFAULT (1 + 2)); INSERT INTO t(id, a) VALUES(2, 'b'), (1, 'a');";
    assert_index_build_parity(dir, "expr_dflt", expr_dflt, "CREATE INDEX ix ON t(a);")?;
    assert!(!index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/expr_dflt_fast.db")),
        BK_INT_KEY_MEM
    )?);
    // Overflow/spilled row falls back cleanly and matches byte for byte.
    let big = b8_long();
    let spill = Str::from(format!(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT, pad TEXT); INSERT INTO t VALUES(1, 'z', 'ok'), (2, 'a', '{big}{big}'), (3, 'm', 'ok');"
    ));
    assert_index_build_parity(dir, "spill", &spill, "CREATE INDEX ix ON t(k);")?;
    assert!(!index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/spill_fast.db")),
        BK_INT_KEY_MEM
    )?);
    // WITHOUT ROWID, partial, and generated-column indexes fall back cleanly.
    let wr = "CREATE TABLE t(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID; INSERT INTO t VALUES('b', 2), ('a', 1), ('c', 2);";
    assert_index_build_parity(dir, "without_rowid", wr, "CREATE INDEX ix ON t(v, k);")?;
    assert!(!index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/without_rowid_fast.db")),
        BK_INT_KEY_MEM
    )?);
    let part = "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, keep INT); INSERT INTO t VALUES(1, 'z', 1), (2, 'a', 0), (3, 'm', 1);";
    assert_index_build_parity(
        dir,
        "partial",
        part,
        "CREATE INDEX ix ON t(a) WHERE keep = 1;",
    )?;
    assert!(!index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/partial_fast.db")),
        BK_INT_KEY_MEM
    )?);
    let gen_ = "CREATE TABLE t(id INTEGER PRIMARY KEY, a INT, s INT GENERATED ALWAYS AS (a * 2) STORED, v INT AS (a + 1) VIRTUAL); INSERT INTO t(id, a) VALUES(1, 5), (2, 2), (3, 9);";
    assert_index_build_parity(dir, "generated", gen_, "CREATE INDEX ix ON t(v, s);")?;
    assert!(!index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/generated_fast.db")),
        BK_INT_KEY_MEM
    )?);
    // Tight memory cap returns .None without touching the database.
    assert!(!index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/null_dflt_fast.db")),
        64
    )?);
    assert!(!index_takes_general_fast_path(
        dir,
        &Str::from(format!("{dir}/null_dflt_fast.db")),
        120
    )?);
    Ok(())
}

#[test]
fn in_memory_index_build_enforces_exact_radix_scratch_budget_boundaries_on_unordered_keys()
-> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-ix-budget")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    // General IndexKeys: 80 unordered TEXT rows, exact = sum(rec_len) + 48 * 80.
    let txt_db = Str::from(format!("{dir}/txt.db"));
    let mut txt_sql = Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT); BEGIN;");
    for i in 0..80u64 {
        let v = (i * 37) % 80;
        txt_sql.push_str(&Str::from(format!(
            " INSERT INTO t VALUES({}, 'key_{v}');",
            i + 1
        )));
    }
    txt_sql.push_str(" COMMIT; CREATE INDEX ix ON t(k);");
    let _ = b8_run(dir, &txt_db, &txt_sql)?;
    let recs = read_index_records(dir, &txt_db, "t")?;
    assert!(recs.len() == 80 && INDEX_KEY_ROW_BYTES == 48);
    let mut txt_exact = 0u64;
    for r in recs.iter() {
        txt_exact += r.len() as u64 + INDEX_KEY_ROW_BYTES;
    }
    assert!(index_takes_general_fast_path(dir, &txt_db, txt_exact)?);
    assert!(!index_takes_general_fast_path(dir, &txt_db, txt_exact - 1)?);
    // Excluding the 8 B/row sort_u64 scratch must spill.
    assert!(!index_takes_general_fast_path(
        dir,
        &txt_db,
        txt_exact - 8 * 80
    )?);
    // Narrow and wide IntKeys: 95 unordered non-NULL ints + 5 NULLs (i % 20 == 0).
    let narrow_db = Str::from(format!("{dir}/narrow.db"));
    let wide_db = Str::from(format!("{dir}/wide.db"));
    let mut narrow_sql = Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); BEGIN;");
    let mut wide_sql = Str::lit("CREATE TABLE t(id INTEGER PRIMARY KEY, v INT); BEGIN;");
    for i in 0..100u64 {
        let id = i + 1;
        if i % 20 == 0 {
            narrow_sql.push_str(&Str::from(format!(" INSERT INTO t VALUES({id}, NULL);")));
            wide_sql.push_str(&Str::from(format!(" INSERT INTO t VALUES({id}, NULL);")));
        } else {
            let nv = ((i * 37) % 100) as i64 - 50;
            let wv = if i == 1 {
                -9223372036854775807 - 1
            } else if i == 2 {
                9223372036854775807
            } else {
                nv * 1000000000000
            };
            narrow_sql.push_str(&Str::from(format!(" INSERT INTO t VALUES({id}, {nv});")));
            wide_sql.push_str(&Str::from(format!(" INSERT INTO t VALUES({id}, {wv});")));
        }
    }
    narrow_sql.push_str(" COMMIT; CREATE INDEX ix ON t(v);");
    wide_sql.push_str(" COMMIT; CREATE INDEX ix ON t(v);");
    let _ = b8_run(dir, &narrow_db, &narrow_sql)?;
    let _ = b8_run(dir, &wide_db, &wide_sql)?;
    assert!(
        INT_KEY_NARROW_ROW_BYTES == 24
            && INT_KEY_WIDE_ROW_BYTES == 32
            && INT_KEY_NULL_ROW_BYTES == 8
    );
    let narrow_exact = 95 * INT_KEY_NARROW_ROW_BYTES + 5 * INT_KEY_NULL_ROW_BYTES;
    assert!(index_takes_int_fast_path(dir, &narrow_db, narrow_exact)?);
    assert!(!index_takes_int_fast_path(
        dir,
        &narrow_db,
        narrow_exact - 1
    )?);
    let wide_exact = 95 * INT_KEY_WIDE_ROW_BYTES + 5 * INT_KEY_NULL_ROW_BYTES;
    assert!(index_takes_int_fast_path(dir, &wide_db, wide_exact)?);
    assert!(!index_takes_int_fast_path(dir, &wide_db, wide_exact - 1)?);
    // Excluding the 8 B/row sort_u64 scratch (24 B/row) must spill on wide span.
    assert!(!index_takes_int_fast_path(dir, &wide_db, narrow_exact)?);
    Ok(())
}

#[test]
fn in_memory_unique_index_build_allows_repeated_nulls_and_keeps_savepoint_live_on_conflict()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b INT, w INT);
INSERT INTO t VALUES
    (1, 'Alpha', 1, -9223372036854775808),
    (2, 'alpha', 1, 9223372036854775807),
    (3, 'same', NULL, NULL),
    (4, 'same', NULL, NULL),
    (5, NULL, NULL, 9223372036854775807),
    (6, NULL, NULL, 7),
    (7, 'pad', 2, 8),
    (8, 'pad   ', 2, 9);
CREATE TABLE u(id INTEGER PRIMARY KEY, x, z);
INSERT INTO u VALUES
    (1, 1, -0.0),
    (2, 1.0, 0.0),
    (3, NULL, NULL),
    (4, NULL, NULL);",
        )?;
        let s = write_session("/db", "/")?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let mut out = Output::memory();
        let result: Result<_, AnyError> = (|| {
            let _ = execute_one(s, "BEGIN", false, &mut out)?;
            let _ = execute_one(s, "SAVEPOINT sp", false, &mut out)?;
            // NOCASE conflict on ('Alpha', 1) vs ('alpha', 1).
            let bad_nc = execute_one(
                s,
                "CREATE UNIQUE INDEX u1 ON t(a COLLATE NOCASE, b)",
                false,
                &mut out,
            );
            assert!(
                matches!(bad_nc, Err(Error::Constraint))
                    && s.pager.err_ext == EXT_CONSTRAINT_UNIQUE
                    && !matches!(s.pager.phase, Phase::Poisoned)
                    && in_transaction(&s.pager)
            );
            // RTRIM conflict on ('pad', 2) vs ('pad   ', 2).
            let bad_rt = execute_one(
                s,
                "CREATE UNIQUE INDEX u2 ON t(a COLLATE RTRIM, b)",
                false,
                &mut out,
            );
            assert!(
                matches!(bad_rt, Err(Error::Constraint))
                    && s.pager.err_ext == EXT_CONSTRAINT_UNIQUE
                    && !matches!(s.pager.phase, Phase::Poisoned)
                    && in_transaction(&s.pager)
            );
            // Wide-span INT conflict on INT64_MAX.
            let bad_w = execute_one(s, "CREATE UNIQUE INDEX u3 ON t(w)", false, &mut out);
            assert!(
                matches!(bad_w, Err(Error::Constraint))
                    && s.pager.err_ext == EXT_CONSTRAINT_UNIQUE
                    && !matches!(s.pager.phase, Phase::Poisoned)
                    && in_transaction(&s.pager)
            );
            // Mixed INT vs REAL conflict on 1 vs 1.0 (untyped column preserves storage classes).
            let bad_ir = execute_one(s, "CREATE UNIQUE INDEX u4 ON u(x)", false, &mut out);
            assert!(
                matches!(bad_ir, Err(Error::Constraint))
                    && s.pager.err_ext == EXT_CONSTRAINT_UNIQUE
                    && !matches!(s.pager.phase, Phase::Poisoned)
                    && in_transaction(&s.pager)
            );
            // Signed-zero REAL conflict on -0.0 vs 0.0.
            let bad_z = execute_one(s, "CREATE UNIQUE INDEX u5 ON u(z)", false, &mut out);
            assert!(
                matches!(bad_z, Err(Error::Constraint))
                    && s.pager.err_ext == EXT_CONSTRAINT_UNIQUE
                    && !matches!(s.pager.phase, Phase::Poisoned)
                    && in_transaction(&s.pager)
            );
            let _ = execute_one(s, "ROLLBACK TO sp", false, &mut out)?;
            // BINARY (a, b) succeeds because repeated ('same', NULL) and (NULL, NULL) contain NULL.
            let _ = execute_one(s, "CREATE UNIQUE INDEX u_ok ON t(a, b)", false, &mut out)?;
            let _ = execute_one(s, "UPDATE t SET w = 42 WHERE id = 5", false, &mut out)?;
            let _ = execute_one(s, "CREATE UNIQUE INDEX u_w ON t(w DESC)", false, &mut out)?;
            let _ = execute_one(
                s,
                "UPDATE u SET x = 2.0, z = 1.0 WHERE id = 2",
                false,
                &mut out,
            )?;
            let _ = execute_one(s, "CREATE UNIQUE INDEX u_ir ON u(x)", false, &mut out)?;
            let _ = execute_one(s, "CREATE UNIQUE INDEX u_z ON u(z)", false, &mut out)?;
            let _ = execute_one(s, "RELEASE sp", false, &mut out)?;
            let _ = execute_one(s, "COMMIT", false, &mut out)?;
            out.buf.clear();
            let _ = execute_one(
                s,
                "SELECT name FROM sqlite_schema WHERE type='index' ORDER BY name",
                false,
                &mut out,
            )?;
            assert_eq!(&*bytes_to_str(&out.buf)?, "u_ir\nu_ok\nu_w\nu_z\n");
            Ok(())
        })();
        out.release();
        result
    }
}

#[test]
fn reindex_and_drop_index_clear_multi_level_overflow_indexes_and_honor_rollback_and_savepoint()
-> TestResult {
    let tmp = TempDir::with_prefix("bsqlite-reindex-ov")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let db = Str::from(format!("{dir}/ov.db"));
    let mut pad = Str::new();
    for _ in 0..70u64 {
        pad.push_str("0123456789");
    }
    let mut seed =
        Str::lit("PRAGMA page_size = 512; CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT); BEGIN;");
    for i in 0..90u64 {
        let n = (i * 41) % 90;
        seed.push_str(&Str::from(format!(
            " INSERT INTO t VALUES({}, 'k_{n}_{pad}');",
            i + 1
        )));
    }
    seed.push_str(" COMMIT; CREATE INDEX ix ON t(k);");
    let _ = b8_run(dir, &db, &seed)?;
    let before_recs = read_index_records(dir, &db, "t")?;
    assert_eq!(before_recs.len() as u64, 90);
    // Confirm the index is multi-level (interior root).
    let root_is_branch = {
        let p = lp_open(&db, dir, 16)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let cat = read_catalog(p, VisibilityAt::Committed)?;
        let Some(ti) = cat.schema.table_index("t") else {
            return Err(Error::NotFound.into());
        };
        let spec = &cat.trees[cat.tables[ti as usize].secondaries[0].raw as usize];
        matches!(
            tr_node(p, spec, VisibilityAt::Committed, spec.root)?.kind,
            NodeKind::IndexBranch
        )
    };
    assert!(root_is_branch);
    // ROLLBACK and SAVEPOINT ROLLBACK TO restore the index cleanly.
    let _ = b8_run(dir, &db, "BEGIN; REINDEX ix; ROLLBACK;")?;
    let _ = b8_run(
        dir,
        &db,
        "BEGIN; SAVEPOINT sp; REINDEX ix; ROLLBACK TO sp; RELEASE sp; COMMIT;",
    )?;
    let _ = b8_run(
        dir,
        &db,
        "BEGIN; SAVEPOINT sp; DROP INDEX ix; ROLLBACK TO sp; RELEASE sp; COMMIT;",
    )?;
    let after_rb = read_index_records(dir, &db, "t")?;
    assert_eq!(after_rb.len() as u64, before_recs.len() as u64);
    for i in 0..before_recs.len() as u64 {
        assert!(&after_rb[i as usize] == &before_recs[i as usize]);
    }
    // Committed REINDEX preserves every record and passes integrity_check.
    let _ = b8_run(dir, &db, "REINDEX ix;")?;
    let after_re = read_index_records(dir, &db, "t")?;
    assert_eq!(after_re.len() as u64, before_recs.len() as u64);
    for i in 0..before_recs.len() as u64 {
        assert!(&after_re[i as usize] == &before_recs[i as usize]);
    }
    if b8_has_stock() {
        assert_eq!(&*b8_stock(&db, "PRAGMA integrity_check")?, "ok\n");
    }
    // Empty index REINDEX and DROP INDEX reclaim pages cleanly.
    let _ = b8_run(
        dir,
        &db,
        "DROP INDEX ix; CREATE TABLE e(x TEXT); CREATE INDEX ie ON e(x); REINDEX ie; DROP INDEX ie;",
    )?;
    if b8_has_stock() {
        assert_eq!(&*b8_stock(&db, "PRAGMA integrity_check")?, "ok\n");
    }
    let free_cnt = b8_run(dir, &db, "PRAGMA freelist_count;")?;
    assert!(free_cnt != "0\n");
    Ok(())
}

/// Populate a 512-byte interior index page at `base` with 1 cell at offset 504
/// (4B left child + 1B len=3 + 3B record `[3, 8, 9]`).
pub fn write_one_cell_branch(img: &mut Vec<u8>, base: u64, left_child: u32, right_child: u32) {
    store_u16_be(img, base + 3, 1);
    store_u16_be(img, base + 5, 504);
    store_u32_be(img, base + 8, right_child);
    store_u16_be(img, base + 12, 504);
    store_u32_be(img, base + 504, left_child);
    img[(base + 508) as usize] = 3;
    img[(base + 509) as usize] = 3;
    img[(base + 510) as usize] = 8;
    img[(base + 511) as usize] = 9;
}

/// Populate a 512-byte leaf index page at `base` with 1 cell at offset 508
/// (1B len=3 + 3B record `[3, 8, 8]`).
pub fn write_one_cell_leaf(img: &mut Vec<u8>, base: u64) {
    store_u16_be(img, base + 3, 1);
    store_u16_be(img, base + 5, 508);
    store_u16_be(img, base + 8, 508);
    img[(base + 508) as usize] = 3;
    img[(base + 509) as usize] = 3;
    img[(base + 510) as usize] = 8;
    img[(base + 511) as usize] = 8;
}

/// Build a 512-byte 3-page image whose page 2 is a 1-cell interior index node
/// pointing to `left_child` and `right_child`, and page 3 is a 1-cell index leaf.
pub fn make_branch_index_image(left_child: u32, right_child: u32) -> Result<Vec<u8>, Error> {
    let mut img = tt_image(512, 0, &[PAGE_INTERIOR_INDEX, PAGE_LEAF_INDEX], 0)?;
    write_one_cell_branch(&mut img, 512, left_child, right_child);
    write_one_cell_leaf(&mut img, 1024);
    Ok(img)
}

pub fn assert_clear_rejects(name: &str, img: &[u8]) -> Result<(), Error> {
    let p = tt_open("", name, img, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let spec = tt_index(2);
    begin(p, Transaction::Explicit)?;
    let before_free = header(p).freelist_pages;
    let res = clear_index_cells(p, &spec);
    assert!(matches!(res, Err(Error::Corrupt)));
    assert!(!matches!(p.phase, Phase::Poisoned));
    assert_eq!(header(p).freelist_pages, before_free);
    assert!(p.work.bits.chunks.is_empty() && p.work.bits.blocks.is_empty());
    abort(p)
}

#[test]
fn clear_index_cells_rejects_cyclic_duplicate_and_out_of_bounds_links_without_mutating_or_poisoning()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let bad_links: Vec<(Str, u32, u32)> = vec![
            (Str::lit("self-left"), 2, 3),
            (Str::lit("self-right"), 3, 2),
            (Str::lit("dup-child"), 3, 3),
            (Str::lit("page-zero"), 0, 3),
            (Str::lit("page-one"), 1, 3),
            (Str::lit("oob-child"), 3, 99),
        ];
        for (name, left, right) in bad_links.iter() {
            let img = make_branch_index_image(*left, *right)?;
            assert_clear_rejects(name, &img)?;
        }
        // Two-hop branch cycle (2 -> 3 -> 2) with distinct sibling leaves 4 and 5.
        let mut hop = tt_image(
            512,
            0,
            &[
                PAGE_INTERIOR_INDEX,
                PAGE_INTERIOR_INDEX,
                PAGE_LEAF_INDEX,
                PAGE_LEAF_INDEX,
            ],
            0,
        )?;
        write_one_cell_branch(&mut hop, 512, 3, 4);
        write_one_cell_branch(&mut hop, 1024, 2, 5);
        write_one_cell_leaf(&mut hop, 1536);
        write_one_cell_leaf(&mut hop, 2048);
        assert_clear_rejects("two-hop-cycle", &hop)?;
        // Two-page overflow chain self-cycle (3 -> 3) on a 512-byte index leaf.
        let mut img = tt_image(
            512,
            0,
            &[PAGE_LEAF_INDEX, PAGE_LEAF_INDEX, PAGE_LEAF_INDEX],
            0,
        )?;
        let total = 700u64;
        let local = local_extent(&(&img)[512..1024], 0, total, 512, PayloadKind::Index)?;
        let cell_len = 2 + local + 4;
        let off = 512 - cell_len;
        let p2 = 512u64;
        store_u16_be(&mut img, p2 + 3, 1);
        store_u16_be(&mut img, p2 + 5, off as u16);
        store_u16_be(&mut img, p2 + 8, off as u16);
        // Varint 700 = (5 << 7) | 60 -> [0x85, 0x3c].
        img[(p2 + off) as usize] = 0x85;
        img[(p2 + off + 1) as usize] = 0x3c;
        store_u32_be(&mut img, p2 + off + 2 + local, 3);
        // Page 3 is an overflow page pointing to itself (3 -> 3).
        store_u32_be(&mut img, 1024, 3);
        assert_clear_rejects("ov-cycle", &img)?;
        // Two leaf cells sharing the same single-page overflow chain (page 3).
        let mut shared = tt_image(
            512,
            0,
            &[PAGE_LEAF_INDEX, PAGE_LEAF_INDEX, PAGE_LEAF_INDEX],
            0,
        )?;
        let stotal = 200u64;
        let slocal = local_extent(&(&shared)[512..1024], 0, stotal, 512, PayloadKind::Index)?;
        let slen = 2 + slocal + 4;
        let off0 = 512 - slen;
        let off1 = off0 - slen;
        store_u16_be(&mut shared, p2 + 3, 2);
        store_u16_be(&mut shared, p2 + 5, off1 as u16);
        store_u16_be(&mut shared, p2 + 8, off0 as u16);
        store_u16_be(&mut shared, p2 + 10, off1 as u16);
        // Varint 200 = (1 << 7) | 72 -> [0x81, 0x48].
        for &co in [off0, off1].iter() {
            shared[(p2 + co) as usize] = 0x81;
            shared[(p2 + co + 1) as usize] = 0x48;
            store_u32_be(&mut shared, p2 + co + 2 + slocal, 3);
        }
        store_u32_be(&mut shared, 1024, 0);
        assert_clear_rejects("ov-shared", &shared)?;
        // Header freelist_trunk aliasing root, overflow, or invalid pages fails in phase 1 without poisoning.
        store_u32_be(&mut img, 1024, 4);
        store_u32_be(&mut img, 1536, 0);
        store_u32_be(&mut img, 36, 1);
        for (name, trunk) in [
            (Str::lit("trunk-root-ov"), 2u32),
            (Str::lit("trunk-ov-head"), 3u32),
            (Str::lit("trunk-ov-tail"), 4u32),
            (Str::lit("trunk-p1"), 1u32),
            (Str::lit("trunk-oob"), 99u32),
        ]
        .iter()
        {
            store_u32_be(&mut img, 32, *trunk);
            assert_clear_rejects(name, &img)?;
        }
        // Single-page empty and non-empty leaves (no free_page call) must reject aliased or invalid freelist_trunk.
        let mut leaf_only = tt_image(512, 0, &[PAGE_LEAF_INDEX, PAGE_LEAF_INDEX], 0)?;
        store_u32_be(&mut leaf_only, 36, 1);
        store_u32_be(&mut leaf_only, 1024, 0);
        store_u32_be(&mut leaf_only, 1028, 0);
        for (name, trunk) in [
            (Str::lit("trunk-root-empty"), 2u32),
            (Str::lit("trunk-p1-empty"), 1u32),
            (Str::lit("trunk-oob-empty"), 99u32),
        ]
        .iter()
        {
            store_u32_be(&mut leaf_only, 32, *trunk);
            assert_clear_rejects(name, &leaf_only)?;
        }
        // Disjoint freelist_trunk (page 3, 0 leaves) remains accepted for both empty and non-empty leaves.
        for (tag, fill) in [
            (Str::lit("trunk-disjoint-empty"), false),
            (Str::lit("trunk-disjoint"), true),
        ]
        .iter()
        {
            if *fill {
                write_one_cell_leaf(&mut leaf_only, 512);
                store_u32_be(&mut leaf_only, 32, 2);
                assert_clear_rejects("trunk-root-leaf", &leaf_only)?;
            }
            store_u32_be(&mut leaf_only, 32, 3);
            let ok_p = tt_open("", tag, &leaf_only, 4)?;
            let mut ok_p_scope = Scoped::new(ok_p, Pager::close);
            let ok_p = &mut *ok_p_scope;
            begin(ok_p, Transaction::Explicit)?;
            clear_index_cells(ok_p, &tt_index(2))?;
            assert_eq!(header(ok_p).freelist_trunk, 3);
            assert_eq!(header(ok_p).freelist_pages, 1);
            abort(ok_p)?;
        }
        // Valid branch 2 -> (3, 4) rejects freelist_trunk aliasing child leaf 3.
        let mut br = tt_image(
            512,
            0,
            &[PAGE_INTERIOR_INDEX, PAGE_LEAF_INDEX, PAGE_LEAF_INDEX],
            0,
        )?;
        write_one_cell_branch(&mut br, 512, 3, 4);
        write_one_cell_leaf(&mut br, 1024);
        write_one_cell_leaf(&mut br, 1536);
        store_u32_be(&mut br, 32, 3);
        store_u32_be(&mut br, 36, 1);
        assert_clear_rejects("trunk-child", &br)?;
        Ok(())
    }
}

#[test]
fn compare_split_matches_slow_reference_for_3_to_8_terms_real_edge_values_and_malformed_tails()
-> TestResult {
    let qnan = f64::from_bits(0x7ff8_0000_0000_0001);
    let nnan = f64::from_bits(0xfff8_0000_0000_0001);
    let snan = f64::from_bits(0x7ff0_0000_0000_0001);
    let ninf = f64::from_bits(0xfff0_0000_0000_0000);
    let pinf = f64::from_bits(0x7ff0_0000_0000_0000);
    let nzero = f64::from_bits(0x8000_0000_0000_0000);
    let pzero = 0.0;
    let sub = f64::from_bits(1);
    let reals: Vec<Bytes> = vec![
        w9_encode_vals(&[OwnedVal::Null])?,
        w9_encode_vals(&[OwnedVal::Real(qnan)])?,
        w9_encode_vals(&[OwnedVal::Real(nnan)])?,
        w9_encode_vals(&[OwnedVal::Real(snan)])?,
        w9_encode_vals(&[OwnedVal::Real(ninf)])?,
        w9_encode_vals(&[OwnedVal::Real(-1.5)])?,
        w9_encode_vals(&[OwnedVal::Real(nzero)])?,
        w9_encode_vals(&[OwnedVal::Real(pzero)])?,
        w9_encode_vals(&[OwnedVal::Int(0)])?,
        w9_encode_vals(&[OwnedVal::Real(sub)])?,
        w9_encode_vals(&[OwnedVal::Real(1.5)])?,
        w9_encode_vals(&[OwnedVal::Int(9007199254740992)])?,
        w9_encode_vals(&[OwnedVal::Real(9007199254740992.0)])?,
        w9_encode_vals(&[OwnedVal::Int(9007199254740993)])?,
        w9_encode_vals(&[OwnedVal::Real(pinf)])?,
    ];
    let r_asc = w9_rec_spec(
        &[SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        }],
        1,
    );
    let r_desc = w9_rec_spec(
        &[SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Desc,
        }],
        1,
    );
    for i in 0..reals.len() as u64 {
        for j in 0..reals.len() as u64 {
            w9_assert_cmp_parity(&r_asc, &reals[i as usize], &reals[j as usize], 1);
            w9_assert_cmp_parity(&r_desc, &reals[i as usize], &reals[j as usize], 1);
        }
    }
    // 3..=8 sequential terms with mixed directions, collations, REALs, and trailing columns.
    let terms8: Vec<SortTerm> = vec![
        SortTerm {
            field: 0,
            coll: Collation::Binary,
            direction: Direction::Asc,
        },
        SortTerm {
            field: 1,
            coll: Collation::NoCase,
            direction: Direction::Desc,
        },
        SortTerm {
            field: 2,
            coll: Collation::Binary,
            direction: Direction::Asc,
        },
        SortTerm {
            field: 3,
            coll: Collation::RTrim,
            direction: Direction::Desc,
        },
        SortTerm {
            field: 4,
            coll: Collation::Binary,
            direction: Direction::Asc,
        },
        SortTerm {
            field: 5,
            coll: Collation::Binary,
            direction: Direction::Desc,
        },
        SortTerm {
            field: 6,
            coll: Collation::Binary,
            direction: Direction::Asc,
        },
        SortTerm {
            field: 7,
            coll: Collation::Binary,
            direction: Direction::Asc,
        },
    ];
    let spec8 = w9_rec_spec(&terms8, 10);
    let base = w9_encode_vals(&[
        OwnedVal::Int(10),
        OwnedVal::Text(b"Ab".to_vec()),
        OwnedVal::Real(nzero),
        OwnedVal::Text(b"x  ".to_vec()),
        OwnedVal::Int(1),
        OwnedVal::Real(qnan),
        OwnedVal::Blob(b"k".to_vec()),
        OwnedVal::Int(7),
        OwnedVal::Int(99),
    ])?;
    let same = w9_encode_vals(&[
        OwnedVal::Int(10),
        OwnedVal::Text(b"ab".to_vec()),
        OwnedVal::Real(pzero),
        OwnedVal::Text(b"x".to_vec()),
        OwnedVal::Int(1),
        OwnedVal::Null,
        OwnedVal::Blob(b"k".to_vec()),
        OwnedVal::Int(7),
        OwnedVal::Int(42),
    ])?;
    let diff_last = w9_encode_vals(&[
        OwnedVal::Int(10),
        OwnedVal::Text(b"ab".to_vec()),
        OwnedVal::Real(pzero),
        OwnedVal::Text(b"x".to_vec()),
        OwnedVal::Int(1),
        OwnedVal::Real(nnan),
        OwnedVal::Blob(b"k".to_vec()),
        OwnedVal::Int(8),
    ])?;
    let diff_mid = w9_encode_vals(&[
        OwnedVal::Int(10),
        OwnedVal::Text(b"ab".to_vec()),
        OwnedVal::Real(1.0),
        OwnedVal::Text(b"x".to_vec()),
        OwnedVal::Int(1),
        OwnedVal::Real(ninf),
        OwnedVal::Blob(b"k".to_vec()),
        OwnedVal::Int(0),
    ])?;
    for &t in [3u32, 4u32, 5u32, 6u32, 7u32, 8u32].iter() {
        w9_assert_cmp_parity(&spec8, &base, &same, t);
        w9_assert_cmp_parity(&spec8, &base, &diff_last, t);
        w9_assert_cmp_parity(&spec8, &diff_last, &base, t);
        w9_assert_cmp_parity(&spec8, &base, &diff_mid, t);
        w9_assert_cmp_parity(&spec8, &diff_mid, &base, t);
    }
    // Malformed 3-term records, including when term 0 already differs.
    let spec3 = w9_rec_spec(
        &[
            SortTerm {
                field: 0,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
            SortTerm {
                field: 1,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
            SortTerm {
                field: 2,
                coll: Collation::Binary,
                direction: Direction::Asc,
            },
        ],
        4,
    );
    let good = w9_encode_vals(&[OwnedVal::Int(5), OwnedVal::Int(0), OwnedVal::Int(1)])?;
    // Reserved serial 10 in term 2 while term 0 (0 vs 5) already differs.
    // Reserved serial 11 in trailing column 3 while term 0 differs.
    // Truncated body for term 2 (serial 1 expects 1 byte, 0 present).
    // Extra trailing byte after valid 3-term body.
    // Header shorter than 1 + terms.
    // Header claims more bytes than record length.
    let bads: Vec<Bytes> = vec![
        w9_raw_rec(&[4, 8, 8, 10]),
        w9_raw_rec(&[5, 8, 8, 8, 11]),
        w9_raw_rec(&[4, 8, 8, 1]),
        w9_raw_rec(&[4, 8, 8, 8, 0]),
        w9_raw_rec(&[3, 8, 8]),
        w9_raw_rec(&[9, 8, 8, 8]),
    ];
    for bad in bads.iter() {
        w9_assert_cmp_parity(&spec3, bad, &good, 3);
        w9_assert_cmp_parity(&spec3, &good, bad, 3);
    }
    Ok(())
}

#[test]
fn indexkeyorder_propagates_compare_split_errors_instead_of_returning_equal() -> TestResult {
    let trees = [tt_index(2)];
    // Three 3-byte records: valid (0, 0), truncated term 0 (serial 1, 0 body bytes -> Corrupt), reserved serial 10 (-> Unsupported).
    let arena: [u8; 9] = [3, 8, 8, 3, 1, 8, 3, 8, 10];
    let spans = [
        Span { off: 0, len: 3 },
        Span { off: 3, len: 3 },
        Span { off: 6, len: 3 },
    ];
    let ctx = IndexKeyOrder {
        arena: &arena[..9],
        spans: &spans[..3],
        trees: &trees[..1],
        tree_idx: 0,
        key_terms: 2,
    };
    // cmp_term0_body on the already-sorted probe and inside sort_packed_run.
    let opts1 = RadixSortOptions {
        desc0: false,
        coll0: Collation::Binary,
        single: true,
        ords_nd: true,
    };
    let mut s1: Vec<IntSortSlot> = vec![
        IntSortSlot {
            sort_key: 1,
            ord: 0,
            idx: 0,
            null_rank: 1,
        },
        IntSortSlot {
            sort_key: 1,
            ord: 1,
            idx: 1,
            null_rank: 1,
        },
    ];
    assert!(matches!(
        sort_radix_entries(&ctx, opts1, &mut s1),
        Err(Error::Corrupt)
    ));
    let mut s2: Vec<IntSortSlot> = vec![
        IntSortSlot {
            sort_key: 2,
            ord: 0,
            idx: 0,
            null_rank: 1,
        },
        IntSortSlot {
            sort_key: 1,
            ord: 1,
            idx: 0,
            null_rank: 1,
        },
        IntSortSlot {
            sort_key: 1,
            ord: 2,
            idx: 1,
            null_rank: 1,
        },
    ];
    assert!(matches!(
        sort_radix_entries(&ctx, opts1, &mut s2),
        Err(Error::Corrupt)
    ));
    // cmp_tail (null_rank 0 skips cmp_term0_body and enters cmp_tail directly).
    let opts2 = RadixSortOptions {
        desc0: false,
        coll0: Collation::Binary,
        single: false,
        ords_nd: true,
    };
    let mut s3: Vec<IntSortSlot> = vec![
        IntSortSlot {
            sort_key: 0,
            ord: 0,
            idx: 0,
            null_rank: 0,
        },
        IntSortSlot {
            sort_key: 0,
            ord: 1,
            idx: 2,
            null_rank: 0,
        },
    ];
    assert!(matches!(
        sort_radix_entries(&ctx, opts2, &mut s3),
        Err(Error::Unsupported)
    ));
    Ok(())
}
