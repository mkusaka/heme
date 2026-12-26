use super::*;

// ---- round 9: FAIL-FIRST pins, each one a wrong answer before its fix ----
// Every pin here was written against real `sqlite3` output; the fixture is a real
// 512-byte-page database so a bug shows up as a value, never as a hand-mocked row.
pub fn r9_fixture(b: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    v.extend_from_slice(b);
    v
}

pub fn r9_exec(db: &str, sql: &str, out: &mut Bytes) -> Result<Outcome, Error> {
    let mut p = Pager::open(db)?;
    let s = load_schema(&mut p)?;
    let mut q = parse_select(sql)?;
    let res = execute(&mut p, &mut q, &s, out)?;
    Pager::close(p);
    Ok(res)
}

pub fn r9_sql(db: &str, sql: &str) -> Result<String, Error> {
    let mut out = Bytes::with_capacity(256);
    let _ = r9_exec(db, sql, &mut out)?;
    Ok(bytes_to_str(&out).unwrap_or_else(|_| "<bad>".to_string()))
}

pub fn r9_refused(sql: &str) -> bool {
    match 'try_1: {
        let _ = match parse_select(sql) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => match e {
            Error::Unsupported => true,
            Error::Sql(..) => true,
            _ => false,
        },
    }
}

pub fn r9_exec_refused(db: &str, sql: &str) -> bool {
    match 'try_2: {
        let _ = match r9_sql(db, sql) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => match e {
            Error::Unsupported => true,
            Error::Sql(..) => true,
            _ => false,
        },
    }
}

pub fn r9_unsupported(sql: &str) -> bool {
    match 'try_3: {
        let _ = match parse_select(sql) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => match e {
            Error::Unsupported => true,
            _ => false,
        },
    }
}

pub fn r9_wal_header(ps: u64, salt1: u32, salt2: u32) -> Vec<u8> {
    let mut w: Vec<u8> = Vec::new();
    r9_be32(&mut w, WAL_MAGIC_NATIVE);
    r9_be32(&mut w, WAL_VERSION);
    r9_be32(&mut w, ps as u32);
    r9_be32(&mut w, 1);
    r9_be32(&mut w, salt1);
    r9_be32(&mut w, salt2);
    let mut head: Vec<u8> = Vec::new();
    let mut i: u64 = 0;
    while i < 24 {
        head.push(w[i as usize]);
        i += 1;
    }
    let hv = &head;
    let (c1, c2) = wal_cksum(&hv[..24], 0, 0, false);
    r9_be32(&mut w, c1);
    r9_be32(&mut w, c2);
    w
}

pub fn r9_be32(v: &mut Vec<u8>, n: u32) {
    v.push((n >> 24) as u8);
    v.push((n >> 16) as u8);
    v.push((n >> 8) as u8);
    v.push(n as u8);
}

#[test]
fn r9_1_a_desc_index_seeks_in_physical_order_and_yields_every_match() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        let mut p = Pager::open("/r9.db")?;
        let s = load_schema(&mut p)?;
        Pager::close(p);
        assert_eq!(s.indexes.len() as u64, 1);
        assert_eq!(s.indexes[0].layout.keys[0].column, 1);
        assert!(s.indexes[0].layout.keys[0].desc);
        let mut out = Bytes::with_capacity(64);
        let res = r9_exec(
            "/r9.db",
            "SELECT id, a FROM d WHERE a = 10 ORDER BY id",
            &mut out,
        )?;
        let got = bytes_to_str(&out).unwrap_or_default();
        assert_eq!(&*got, "1\t10\n2\t10\n4\t10\n");
        match res.plan {
            Plan::IndexEq => Ok(()),
            _ => Err(Error::Usage.into()),
        }
    }
}

#[test]
fn r9_2_block_comments_are_whitespace_and_a_trailing_token_is_refused() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql(
                "/r9.db",
                "SELECT id FROM d WHERE a = 10 /* note */ ORDER BY id"
            )?,
            "1\n2\n4\n"
        );
        assert_eq!(
            &*r9_sql(
                "/r9.db",
                "SELECT id FROM d WHERE a = 10 -- note\n ORDER BY id"
            )?,
            "1\n2\n4\n"
        );
        assert_eq!(
            &*r9_sql(
                "/r9.db",
                "SELECT id /* proj */ , a FROM d ORDER BY id LIMIT 1"
            )?,
            "1\t10\n"
        );
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT id FROM d ORDER BY id LIMIT 1;")?,
            "1\n"
        );
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT id FROM d WHERE b GLOB 'x*'")?,
            "1\n"
        );
        assert!(r9_refused("SELECT id FROM d WHERE b GLOB"));
        assert!(r9_refused("SELECT id FROM d WHERE b COLLATE nowhere = 'x'"));
        assert!(r9_refused("SELECT b || FROM d WHERE"));
        assert!(r9_refused("SELECT id FROM d ORDER BY id; SELECT id FROM d"));
        assert!(r9_refused("SELECT id FROM d /* unterminated"));
        assert!(r9_unsupported("SELECT id FROM d WHERE b REGEXP 'x*'"));
        assert!(r9_unsupported(
            "SELECT id FROM d WHERE b COLLATE nowhere = 'x'"
        ));
        Ok(())
    }
}

#[test]
fn r9_3_a_column_added_by_alter_reads_its_declared_default_never_null() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        let got = r9_sql("/r9.db", "SELECT x, y, z, s, f, n, p, q FROM ad ORDER BY x")?;
        assert_eq!(
            &*got,
            "1\ta\t42\thi,there\t1.5\t\t7\t-3\n2\tb\t42\thi,there\t1.5\t\t7\t-3\n"
        );
        // and the declared literal is what the schema says it is
        let cols =
            parse_create_table("CREATE TABLE t(a INT DEFAULT 1, b TEXT DEFAULT 'x,y', c INT)");
        assert_eq!(cols.len() as u64, 3);
        match &cols[1].dflt {
            Dflt::Text(s) => {
                {
                    assert_eq!(&*s, "x,y");
                };
                Ok(())
            }
            _ => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    }
}

#[test]
fn r9_4_a_virtual_generated_column_does_not_shift_the_stored_slots() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        // v is (a, b VIRTUAL, c): a is record slot 0, c is slot 1, never 2
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT a, c FROM v ORDER BY a")?,
            "1\t100\n2\t200\n3\t300\n"
        );
        assert_eq!(&*r9_sql("/r9.db", "SELECT count(*) FROM v")?, "3\n");
        assert_eq!(&*r9_sql("/r9.db", "SELECT b FROM v")?, "2\n3\n4\n");
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT * FROM v")?,
            "1\t2\t100\n2\t3\t200\n3\t4\t300\n"
        );
        let cols = parse_create_table(
            "CREATE TABLE v(a INT, b INT GENERATED ALWAYS AS (a+1) VIRTUAL, c INT)",
        );
        assert!(cols[1].generated_virtual);
        assert_eq!(cols[1].slot, -1);
        assert_eq!(cols[2].slot, 1);
        Ok(())
    }
}

#[test]
fn r9_5_a_comma_inside_a_default_string_is_one_column_not_two() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT a, b, c FROM cd ORDER BY a")?,
            "1\tp\t2\n9\tx,y\t3\n"
        );
        let cols =
            parse_create_table("CREATE TABLE t(a INT DEFAULT 1, b TEXT DEFAULT 'x,y', c INT)");
        assert_eq!(cols.len() as u64, 3);
        assert_eq!(&*cols[2].name, "c");
        assert_eq!(cols[2].slot, 2);
        // a doubled quote inside a default, a blob, and a parenthesized literal
        let q = parse_create_table(
            "CREATE TABLE t(s TEXT DEFAULT 'it''s, fine', b BLOB DEFAULT x'00ff', r REAL DEFAULT (1.5))",
        );
        assert_eq!(q.len() as u64, 3);
        match &q[0].dflt {
            Dflt::Text(s) => {
                assert_eq!(&*s, "it's, fine");
            }
            _ => {
                assert!(false);
            }
        }
        match &q[1].dflt {
            Dflt::Blob(s) => {
                assert_eq!(&*s, "00ff");
            }
            _ => {
                assert!(false);
            }
        }
        match &q[2].dflt {
            Dflt::Real(f) => {
                {
                    assert!(*f == 1.5);
                };
                Ok(())
            }
            _ => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    }
}

#[test]
fn r9_6_a_wal_page_size_that_differs_from_the_database_is_corrupt() -> TestResult {
    let w = r9_wal_header(512, 7, 9);
    let mut frames = SecureMap::with_key(default_hash_key());
    let mut info = WalInfo {
        page_size: 0,
        frames: 0,
        last_db_size: 0,
        valid: false,
    };
    assert!(matches!(
        build_index(&w, 4096, &mut frames, &mut info),
        Err(Error::Corrupt)
    ));
    // the same WAL for a 512-byte database is accepted (it simply has no frames)
    let mut f2 = SecureMap::with_key(default_hash_key());
    let mut i2 = WalInfo {
        page_size: 0,
        frames: 0,
        last_db_size: 0,
        valid: false,
    };
    assert!(matches!(build_index(&w, 512, &mut f2, &mut i2), Ok(_)));
    Ok(())
}

#[test]
fn r9_7_the_count_fast_path_stays_off_for_having_offset_and_limit() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT count(*) FROM d HAVING count(*) > 999")?,
            ""
        );
        assert_eq!(&*r9_sql("/r9.db", "SELECT count(*) FROM d LIMIT 0")?, "");
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT count(*) FROM d LIMIT 1 OFFSET 1")?,
            ""
        );
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT count(*) FROM d GROUP BY a ORDER BY 1")?,
            "1\n3\n"
        );
        // OFFSET without LIMIT is a syntax error in SQLite, never a dropped clause
        assert!(r9_refused("SELECT count(*) FROM d OFFSET 1"));
        // the plain shape still uses the cell count
        let mut out = Bytes::with_capacity(64);
        let res = r9_exec("/r9.db", "SELECT count(*) FROM d", &mut out)?;
        assert_eq!(&*bytes_to_str(&out).unwrap_or_default(), "4\n");
        match res.plan {
            Plan::CountStar => Ok(()),
            _ => Err(Error::Usage.into()),
        }
    }
}

#[test]
fn r9_8_order_by_and_group_by_integers_are_select_list_ordinals() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT a, id FROM d ORDER BY 1 DESC, 2")?,
            "20\t3\n10\t1\n10\t2\n10\t4\n"
        );
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT a, id FROM d ORDER BY 2")?,
            "10\t1\n10\t2\n20\t3\n10\t4\n"
        );
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT a, count(*) FROM d GROUP BY 1 ORDER BY 1")?,
            "10\t3\n20\t1\n"
        );
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT a AS q FROM d ORDER BY 1")?,
            &*r9_sql("/r9.db", "SELECT a FROM d ORDER BY a")?
        );
        assert!(r9_exec_refused("/r9.db", "SELECT a FROM d ORDER BY 2"));
        assert!(r9_exec_refused("/r9.db", "SELECT a FROM d GROUP BY 9"));
        assert!(r9_exec_refused("/r9.db", "SELECT a FROM d ORDER BY 0"));
        Ok(())
    }
}

#[test]
fn r9_9_9223372036854775808_is_an_integer_not_a_real() -> TestResult {
    let q = parse_select("SELECT -9223372036854775808")?;
    match q.exprs[q.cols[0].expr.raw as usize].kind {
        ExprKind::Lit(v) => match v {
            Val::Int(n) => {
                assert_eq!(n, i64::MIN);
            }
            _ => {
                assert!(false);
            }
        },
        _ => {
            assert!(false);
        }
    }
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT -9223372036854775808")?,
            "-9223372036854775808\n"
        );
        Ok(())
    }
}

#[test]
fn r9_10_a_quoted_integer_primary_key_name_is_the_rowid_alias() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT label, row_id, n FROM qd ORDER BY row_id")?,
            "a\t1\t10\nb\t2\t20\nc\t3\t30\n"
        );
        assert_eq!(
            &*r9_sql(
                "/r9.db",
                "SELECT label FROM qd WHERE row_id BETWEEN 2 AND 3 ORDER BY row_id"
            )?,
            "b\nc\n"
        );
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT \"row_id\" FROM qd ORDER BY row_id")?,
            "1\n2\n3\n"
        );
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT label, bracket_id FROM qb")?,
            "y\t1\n"
        );
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT label, back_tick FROM qk")?,
            "x\t1\n"
        );
        let cols =
            parse_create_table("CREATE TABLE t(label TEXT, \"row\"\"id\" INTEGER PRIMARY KEY)");
        assert_eq!(cols.len() as u64, 2);
        assert_eq!(&*cols[1].name, "row\"id");
        assert!(cols[1].integer_pk);
        Ok(())
    }
}

#[test]
fn r9_11_limit_0_stops_before_order_by_and_materialization() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/r9.db", &r9_fixture(&FIXTURE_R9))?;
        let mut out = Bytes::with_capacity(64);
        let res = r9_exec(
            "/r9.db",
            "SELECT id, a FROM d ORDER BY a, id LIMIT 0",
            &mut out,
        )?;
        assert_eq!(&*bytes_to_str(&out).unwrap_or_default(), "");
        assert_eq!(res.rows, 0);
        match res.plan {
            Plan::LimitZero => {}
            _ => return Err(Error::Usage.into()),
        }
        assert_eq!(
            &*r9_sql("/r9.db", "SELECT DISTINCT a FROM d ORDER BY a LIMIT 0")?,
            ""
        );
        assert_eq!(&*r9_sql("/r9.db", "SELECT count(*) FROM d LIMIT 0")?, "");
        Ok(())
    }
}

// ---- M3 audit fixes (oracle-verified against system sqlite3) ----
#[test]
fn m3_1_table_level_primary_key_id_on_integer_column_aliases_rowid() -> TestResult {
    let cols = parse_create_table("CREATE TABLE t(id INTEGER, name TEXT, PRIMARY KEY(id))");
    assert!(cols.len() == 2 && cols[0].pk && cols[0].integer_pk);
    let c2 = parse_create_table(
        "CREATE TABLE t(id INTEGER, name TEXT, CONSTRAINT pk PRIMARY KEY(id DESC))",
    );
    assert!(c2.len() == 2 && c2[0].pk && c2[0].integer_pk);
    let c3 = parse_create_table("CREATE TABLE t(id INT, name TEXT, PRIMARY KEY(id))");
    assert!(c3.len() == 2 && c3[0].pk && !c3[0].integer_pk);
    let c4 = parse_create_table("CREATE TABLE t(a INTEGER, b INTEGER, PRIMARY KEY(a, b))");
    assert!(c4.len() == 2 && !c4[0].integer_pk && !c4[1].integer_pk);
    {
        let _fs = MemRoot::new();

        fs::write("/m3.db", &r9_fixture(&FIXTURE_M3))?;
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT rowid, id, name FROM pk_tbl ORDER BY id")?,
            "1\t1\talpha\n2\t2\tbeta\n"
        );
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT id, name FROM pk_tbl WHERE id = 2")?,
            "2\tbeta\n"
        );
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT rowid, id, name FROM pk_desc ORDER BY id")?,
            "1\t1\tone\n2\t2\ttwo\n"
        );
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT rowid, id, name FROM pk_int")?,
            "1\t\tnot_alias\n"
        );
        Ok(())
    }
}

#[test]
fn m3_2_declared_column_named_rowid_takes_precedence_over_pseudo_rowid() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m3.db", &r9_fixture(&FIXTURE_M3))?;
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT rowid, _rowid_, oid, x FROM shadow ORDER BY x"
            )?,
            "declared\t1\t1\t10\nsecond\t2\t2\t20\n"
        );
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT x FROM shadow WHERE rowid = 'declared'")?,
            "10\n"
        );
        Ok(())
    }
}

#[test]
fn m3_3_order_by_and_group_by_resolve_select_aliases_with_sqlite_precedence() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m3.db", &r9_fixture(&FIXTURE_M3))?;
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT v AS n FROM alias_t ORDER BY n DESC")?,
            "3\n2\n1\n"
        );
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT v AS m FROM alias_t ORDER BY m DESC")?,
            "3\n2\n1\n"
        );
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT v AS n FROM alias_t ORDER BY n + 0 DESC")?,
            "1\n3\n2\n"
        );
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT v AS m FROM alias_t ORDER BY m + 0 DESC")?,
            "3\n2\n1\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT v AS n, count(*) FROM alias_t GROUP BY n ORDER BY n"
            )?,
            "1\t1\n2\t1\n3\t1\n"
        );
        // SQLite permits a result alias in WHERE when no input column has that name.
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT v AS m FROM alias_t WHERE m = 1")?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn m3_4_alter_table_add_column_default_applies_declared_column_affinity() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m3.db", &r9_fixture(&FIXTURE_M3))?;
        assert_eq!(
            &*r9_sql("/m3.db", "SELECT a, n, nf, nr, nt FROM alter_t")?,
            "1\t4\t4\t2.5\t9\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT a FROM alter_t WHERE n = 4 AND nf = 4 AND nr = 2.5 AND nt = '9'"
            )?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn m3_5_in_and_between_apply_column_affinity_and_reversed_text_comparison_keeps_operand_order()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m3.db", &r9_fixture(&FIXTURE_M3))?;
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT id FROM aff_t WHERE id IN ('1', '3') ORDER BY id"
            )?,
            "1\n3\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT id FROM aff_t WHERE id BETWEEN '1' AND '2' ORDER BY id"
            )?,
            "1\n2\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT tag FROM aff_t WHERE tag IN (2, 10) ORDER BY tag"
            )?,
            "10\n2\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT tag, (1+1) < tag, tag > (1+1) FROM aff_t ORDER BY id"
            )?,
            "10\t0\t0\n2\t0\t0\n3\t1\t1\n"
        );
        Ok(())
    }
}

#[test]
fn m3_6_integer_vs_real_comparisons_preserve_full_64_bit_integer_precision() -> TestResult {
    assert!(cmp_int_real(9007199254740993, 9007199254740992.0) == Some(Ordering::Greater));
    assert!(cmp_int_real(9007199254740992, 9007199254740992.0) == Some(Ordering::Equal));
    assert!(cmp_int_real(-9007199254740993, -9007199254740992.0) == Some(Ordering::Less));
    assert!(cmp_int_real(9223372036854775807, 9223372036854775808.0) == Some(Ordering::Less));
    assert!(cmp_int_real(i64::MIN, -9223372036854775808.0) == Some(Ordering::Equal));
    {
        let _fs = MemRoot::new();

        fs::write("/m3.db", &r9_fixture(&FIXTURE_M3))?;
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT i, i = r, i > r, i < r FROM big_t ORDER BY i"
            )?,
            "-9007199254740993\t0\t0\t1\n9007199254740992\t1\t0\t0\n9007199254740993\t0\t1\t0\n9223372036854775807\t0\t0\t1\n"
        );
        Ok(())
    }
}

#[test]
fn m3_7_real_modulo_returns_real_and_preserves_real_division_afterwards() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m3.db", &r9_fixture(&FIXTURE_M3))?;
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT 7.5 % 2, (7.5 % 2) / 2, -7.5 % 2, 7 % 2, 7.5 % 0.9"
            )?,
            "1.0\t0.5\t-1.0\t1\t\n"
        );
        Ok(())
    }
}

#[test]
fn m3_8_like_matches_one_utf_8_codepoint_for_and_formats_numeric_operands() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/m3.db", &r9_fixture(&FIXTURE_M3))?;
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT id, s FROM utf_t WHERE s LIKE '_' ORDER BY id"
            )?,
            "1\té\n2\tA\n3\t猫\n4\t🦊\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT id, s FROM utf_t WHERE s LIKE '__' ORDER BY id"
            )?,
            "5\téa\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT id, s FROM utf_t WHERE s LIKE '%_' ORDER BY id"
            )?,
            "1\té\n2\tA\n3\t猫\n4\t🦊\n5\téa\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT id, n FROM utf_t WHERE n LIKE '1%' ORDER BY id"
            )?,
            "1\t12\n2\t13\n4\t100\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT id, f FROM utf_t WHERE f LIKE '12.%' ORDER BY id"
            )?,
            "1\t12.5\n"
        );
        assert_eq!(
            &*r9_sql(
                "/m3.db",
                "SELECT id, n FROM utf_t WHERE n LIKE 12 ORDER BY id"
            )?,
            "1\t12\n"
        );
        Ok(())
    }
}
