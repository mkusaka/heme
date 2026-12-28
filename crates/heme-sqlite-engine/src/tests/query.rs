use super::*;

#[test]
fn rebinding_a_point_query_keeps_owned_rows_and_misses_on_the_same_snapshot() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut seed = Str::lit(
            "PRAGMA page_size=512; PRAGMA journal_mode=WAL; CREATE TABLE names(id INTEGER PRIMARY KEY, label TEXT); INSERT INTO names VALUES (-1,'negative')",
        );
        for i in 1..501u64 {
            seed.push_str(&Str::from(format!(",({i},'name {i}')")));
        }
        let _ = write_test_script(&seed)?;
        let sql = "SELECT id, label AS name, id*2 AS twice FROM names WHERE ?1=id";
        let first = {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let saved = db.query_params(sql, &[OwnedVal::Int(1)])?;
            let last = db.query_params(sql, &[OwnedVal::Int(500)])?;
            assert_eq!(&*last.columns[1].name, "name");
            assert!(matches!(&last.rows[0].vals[1], OwnedVal::Text(s) if s == b"name 500"));
            assert!(matches!(&last.rows[0].vals[2], OwnedVal::Int(n) if *n == 1000));
            assert!(matches!(last.outcome.plan, Plan::RowidSeek(key) if key == 500));
            assert_eq!(
                db.query_params(sql, &[OwnedVal::Int(501)])?.rows.len() as u64,
                0
            );
            assert_eq!(
                db.query_params(sql, &[OwnedVal::Null])?.rows.len() as u64,
                0
            );
            assert!(matches!(db.query_params(sql, &[]).ok(), None));
            assert!(matches!(
                db.query_params(sql, &[OwnedVal::Int(1), OwnedVal::Int(2)])
                    .ok(),
                None
            ));
            let neg = db.query_params(sql, &[OwnedVal::Int(-1)])?;
            assert!(matches!(&neg.rows[0].vals[1], OwnedVal::Text(s) if s == b"negative"));
            saved
        };
        let _ = write_test_script("UPDATE names SET label='new' WHERE id=1")?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let fresh = db.query_params(sql, &[OwnedVal::Int(1)])?;
        assert!(matches!(&fresh.rows[0].vals[1], OwnedVal::Text(s) if s == b"new"));
        assert!(matches!(&first.rows[0].vals[1], OwnedVal::Text(s) if s == b"name 1"));
        Ok(())
    }
}

#[test]
fn parameter_use_beyond_a_direct_rowid_operand_still_binds_the_entire_statement() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(k INTEGER PRIMARY KEY); INSERT INTO t VALUES(-2),(-1),(0),(1),(2)",
        )?;
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let repeated = "SELECT k, ?1 FROM t WHERE k=?1";
        let negated = "SELECT k FROM t WHERE k=-?";
        let limited = "SELECT k FROM t WHERE k=?1 LIMIT ?1";
        let nested = "SELECT k, (SELECT ?1) FROM t WHERE k=?1";
        for i in 1..3u64 {
            let n = i as i64;
            let a = db.query_params(repeated, &[OwnedVal::Int(n)])?;
            assert!(matches!(&a.rows[0].vals[1], OwnedVal::Int(x) if *x == n));
            let b = db.query_params(negated, &[OwnedVal::Int(n)])?;
            assert!(matches!(&b.rows[0].vals[0], OwnedVal::Int(x) if *x == 0 - n));
            let c = db.query_params(nested, &[OwnedVal::Int(n)])?;
            assert!(matches!(&c.rows[0].vals[1], OwnedVal::Int(x) if *x == n));
        }
        assert_eq!(
            db.query_params(limited, &[OwnedVal::Int(1)])?.rows.len() as u64,
            1
        );
        assert_eq!(
            db.query_params(limited, &[OwnedVal::Int(0)])?.rows.len() as u64,
            0
        );
        Ok(())
    }
}

#[test]
fn one_offline_handle_binds_typed_parameters_across_ctes_and_returns_owned_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        let (rows, nulls) = {
            let db = Database::open("/p")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let text = b"alpha".to_vec();
            let blob = b"\x00\xff?".to_vec();
            let params: Vec<OwnedVal> =
                vec![OwnedVal::Text(text), OwnedVal::Blob(blob), OwnedVal::Int(1)];
            let rows = db.query_params("WITH c(k, data) AS (SELECT a, ?2 FROM t WHERE b = ?1) SELECT k, data, NULL AS n, '?' FROM c ORDER BY k DESC LIMIT ? /* ? */", &params)?;
            let nulls = db.query("SELECT NULL, x'', '', 1.25, -7")?;
            (rows, nulls)
        };
        assert_eq!(rows.outcome.rows, 1);
        assert_eq!(&*rows.columns[0].name, "k");
        assert_eq!(&*rows.columns[2].name, "n");
        assert!(matches!(&rows.rows[0].vals[0], OwnedVal::Int(n) if *n == 9));
        assert!(matches!(&rows.rows[0].vals[1], OwnedVal::Blob(b) if b == b"\x00\xff?"));
        assert!(matches!(rows.cell(0, 2), Some(v) if matches!(v, OwnedVal::Null)));
        assert!(matches!(rows.cell(0, 4), None));
        assert!(matches!(rows.cell(1, 0), None));
        assert!(matches!(nulls.rows[0].vals[1], OwnedVal::Blob(_)));
        assert!(matches!(nulls.rows[0].vals[2], OwnedVal::Text(_)));
        assert!(matches!(&nulls.rows[0].vals[3], OwnedVal::Real(f) if *f == 1.25));
        assert!(matches!(&nulls.rows[0].vals[4], OwnedVal::Int(i) if *i == -7));
        Ok(())
    }
}

#[test]
fn binding_treats_punctuation_as_data_and_refuses_arity_errors_before_scanning() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let text = b"a'b;?1".to_vec();
        let params: Vec<OwnedVal> = vec![OwnedVal::Text(text)];
        let result = db.query_params("SELECT ?, ?1, '?2' -- ?", &params)?;
        assert!(matches!(&result.rows[0].vals[0], OwnedVal::Text(b) if b == b"a'b;?1"));
        assert!(matches!(&result.rows[0].vals[1], OwnedVal::Text(b) if b == b"a'b;?1"));
        assert!(matches!(&result.rows[0].vals[2], OwnedVal::Text(b) if b == b"?2"));
        assert!(matches!(db.query_params("SELECT ?2", &params).ok(), None));
        assert!(matches!(db.query_params("SELECT 1", &params).ok(), None));
        assert!(matches!(db.query_params("SELECT ?0", &params).ok(), None));
        assert!(matches!(db.query("DROP TABLE t").ok(), None));
        let total = db.query("SELECT count(*) FROM t")?;
        assert!(matches!(&total.rows[0].vals[0], OwnedVal::Int(n) if *n == 8));
        Ok(())
    }
}

#[test]
fn a_wrong_qualifier_and_an_ambiguous_self_join_are_both_binding_errors() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(db.query("SELECT d.id FROM d AS x").ok(), None));
        assert!(matches!(
            db.query("SELECT id FROM d x JOIN d y ON x.id=y.id").ok(),
            None
        ));
        assert!(matches!(db.query("SELECT z.* FROM d").ok(), None));
        let rows = db.query("SELECT l.id, count(r.id) AS matches FROM d l LEFT JOIN d r ON l.a=r.a AND l.id<>r.id GROUP BY l.id ORDER BY matches, l.id LIMIT 2")?;
        assert!(matches!(rows.outcome.plan, Plan::HashJoin));
        assert!(matches!(&rows.rows[0].vals[0], OwnedVal::Int(id) if *id == 3));
        assert!(matches!(&rows.rows[0].vals[1], OwnedVal::Int(n) if *n == 0));
        assert!(matches!(&rows.rows[1].vals[1], OwnedVal::Int(n) if *n == 2));
        Ok(())
    }
}

#[test]
fn a_repeated_cte_has_independent_relation_ids_merged_names_and_reusable_bytes() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        let sql = Str::lit(
            "WITH c(k, i) AS (SELECT a, id FROM d) SELECT k, x.i, y.i FROM c x JOIN c y USING (k) WHERE x.i<y.i ORDER BY 1,2,3",
        );
        assert_eq!(&*r9_sql("/p", &sql)?, "10\t1\t2\n10\t1\t4\n10\t2\t4\n");
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT t.b FROM (SELECT * FROM d WHERE a=10) AS t WHERE t.id IN (SELECT id FROM d WHERE id>1) ORDER BY t.id"
            )?,
            "y\nw\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT (SELECT max(id) FROM d), EXISTS(SELECT 1 FROM d WHERE 0), NULL IN (SELECT id FROM d WHERE 0)"
            )?,
            "4\t0\t0\n"
        );
        Ok(())
    }
}

#[test]
fn a_constant_row_is_filtered_and_reduced_like_every_other_input() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        assert_eq!(&*r9_sql("/p", "SELECT 1 WHERE 0")?, "");
        assert_eq!(&*r9_sql("/p", "SELECT 1 LIMIT 1 OFFSET 1")?, "");
        assert_eq!(
            &*r9_sql("/p", "SELECT count(*), sum(2), total(2), avg(2) WHERE NULL")?,
            "0\t\t0.0\t\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT CASE WHEN NULL THEN 1 ELSE 'x'||'y' END, ifnull(NULL,7), 2 IS TRUE, 3 IN (1 IN (1,2),3)"
            )?,
            "xy\t7\t1\t1\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT '9xyz'+1, x'31'+1, typeof(.5), 'A_%' LIKE 'a!_!%' ESCAPE '!'"
            )?,
            "10\t2\treal\t1\n"
        );
        Ok(())
    }
}

#[test]
fn grouping_distinct_limit_and_collation_use_one_admission_path() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT DISTINCT count(*)>0 FROM d GROUP BY a ORDER BY 1"
            )?,
            "1\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT count(DISTINCT a), sum(DISTINCT a), total(a) FROM d"
            )?,
            "2\t30\t50.0\n"
        );
        assert_eq!(&*r9_sql("/p", "SELECT b, max(id) FROM d")?, "w\t4\n");
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT 'a'='A' COLLATE NOCASE, 'a  ' COLLATE RTRIM='a', 'é'='É' COLLATE NOCASE"
            )?,
            "1\t1\t0\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT b FROM d ORDER BY a DESC, id DESC LIMIT -1 OFFSET 2"
            )?,
            "y\nx\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT id FROM d WHERE id BETWEEN 1 AND 3 ORDER BY id DESC LIMIT 2"
            )?,
            "3\n2\n"
        );
        let overflow = match 'try_1: {
            let _ = match r9_sql("/p", "SELECT sum(9223372036854775807) FROM d") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        assert!(overflow);
        Ok(())
    }
}

#[test]
fn correlation_evaluates_one_key_per_outer_row_and_respects_empty_sets() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        let sql = Str::lit(
            "SELECT x.id,(SELECT count(*) FROM d y WHERE y.a=x.a AND y.id<3),EXISTS(SELECT 1 FROM d y WHERE y.a=x.a AND y.id<3) FROM d x ORDER BY x.id",
        );
        assert_eq!(
            &*r9_sql("/p", &sql)?,
            "1\t2\t1\n2\t2\t1\n3\t0\t0\n4\t2\t1\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT id IN (VALUES(2),(NULL)),id NOT IN (SELECT id FROM d WHERE 0) FROM d ORDER BY id"
            )?,
            "\t1\n1\t1\n\t1\n\t1\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT x.id IN (SELECT x.id FROM d WHERE 0) FROM d x ORDER BY 1 LIMIT 1"
            )?,
            "0\n"
        );
        Ok(())
    }
}

#[test]
fn compound_operators_compare_storage_classes_without_column_affinity() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        let sql = Str::lit(
            "SELECT typeof(k) FROM (SELECT NULL AS k UNION SELECT NULL UNION SELECT 1 UNION SELECT 1.0 UNION SELECT '1' UNION SELECT x'31')",
        );
        assert_eq!(&*r9_sql("/p", &sql)?, "null\nreal\ntext\nblob\n");
        assert_eq!(
            &*r9_sql(
                "/p",
                "WITH c(i) AS (VALUES(2),(1),(2)) SELECT i FROM c UNION ALL SELECT i+1 FROM c ORDER BY 1 DESC LIMIT 3 OFFSET 2"
            )?,
            "2\n2\n2\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT 1 UNION SELECT 2 INTERSECT SELECT 2 EXCEPT SELECT 1"
            )?,
            "2\n"
        );
        assert_eq!(
            &*r9_sql("/p", "SELECT x.\"a:1\" FROM (SELECT 4 AS a, 5 AS a) x")?,
            "5\n"
        );
        Ok(())
    }
}

#[test]
fn aggregate_filters_and_heap_admission_preserve_the_first_distinct_representative() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql("/p", "SELECT count(*) FILTER (WHERE id>1) FROM d")?,
            "3\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT group_concat(b,'|') FILTER(WHERE id<>3),group_concat(DISTINCT a) FROM (SELECT * FROM d ORDER BY id)"
            )?,
            "x|y|w\t10,20\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "WITH x(i,s) AS (VALUES(1,10),(2,20),(3,30),(2,1)) SELECT DISTINCT i FROM x ORDER BY s LIMIT 1"
            )?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn an_index_hint_forces_a_real_walk_and_cannot_override_the_available_columns() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let a =
            db.query("SELECT id FROM d INDEXED BY d_a_desc WHERE a>=10 AND a<20 ORDER BY id DESC")?;
        let b = db.query("SELECT id FROM d NOT INDEXED WHERE a>=10 AND a<20 ORDER BY id DESC")?;
        assert!(matches!(a.outcome.plan, Plan::IndexRange));
        assert!(matches!(b.outcome.plan, Plan::TableScan));
        assert!(a.outcome.rows == 3 && b.outcome.rows == 3);
        for i in 0..3u64 {
            assert!(matches!(
                compare_owned(
                    &a.rows[i as usize].vals[0],
                    &b.rows[i as usize].vals[0],
                    Collation::Binary
                ),
                Ordering::Equal
            ));
        }
        assert!(matches!(
            db.query("SELECT id FROM d INDEXED BY nope LIMIT 0").ok(),
            None
        ));
        Ok(())
    }
}

#[test]
fn sql_separators_hexadecimal_integers_and_extreme_shifts_are_not_text_conversions() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT 1_000, 0xff_ff, '0xff'+0, '1_2'+0, ~'2.5', 1<<64, -2>>70, 1<<-2, '5e-1'%2.0"
            )?,
            "1000\t65535\t0\t1\t-3\t0\t-1\t0\t1.0\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT hex(char(0,65,128578)),min(2,1.5),max('a','B'),typeof(min(1,1.0)),typeof(max(1,1.0))"
            )?,
            "0041F09F9982\t1.5\ta\treal\tinteger\n"
        );
        Ok(())
    }
}

#[test]
fn a_complete_integer_before_nul_selects_real_arithmetic_not_integer_division() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_BASIC))?;
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT 11/x'350078', 11/CAST(x'350078' AS TEXT), 11/x'352000', 11/x'357800', 11/'5x'"
            )?,
            "2.2\t2.2\t2.2\t2\t2\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT typeof(9%x'3500'),typeof(1+x'3000'),11/x'2d3500',11/5"
            )?,
            "real\treal\t-2.2\t2\n"
        );
        Ok(())
    }
}

#[test]
fn numeric_storage_and_comparison_use_the_decimal_terminator_never_binary_truncation() -> TestResult
{
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "CREATE TABLE t(id INTEGER PRIMARY KEY, x NUMERIC); CREATE INDEX j ON t(x); INSERT INTO t VALUES(1,CAST(x'310078' AS TEXT)),(2,x'310078'),(3,CAST(x'317800' AS TEXT)) RETURNING id,typeof(x)"
            )?,
            "1\tinteger\n2\tblob\n3\ttext\n"
        );
        for &scan in ["NOT INDEXED", "INDEXED BY j"].iter() {
            let sql = Str::from(format!(
                "SELECT id,x FROM t {scan} WHERE x=CAST(x'312000' AS TEXT) LIMIT CAST(x'3100' AS TEXT)"
            ));
            assert_eq!(&*write_test_script(&sql)?, "1\t1\n");
        }
        assert!(matches!(
            write_test_script("SELECT 1 LIMIT '-9223372036854775808.0'"),
            Err(Error::Sql(_))
        ));
        assert_eq!(
            &*write_test_script("SELECT 1 LIMIT -9223372036854775808.0")?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT id FROM t WHERE id=CAST(x'310078' AS TEXT)")?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn the_catalog_maps_composite_primary_keys_virtual_columns_and_added_defaults() -> TestResult {
    let cols = parse_create_table(
        "CREATE TABLE t(x, a INTEGER, z AS (x), b TEXT, c REAL DEFAULT .5, PRIMARY KEY(b DESC,a)) WITHOUT ROWID",
    );
    assert_eq!(cols.len() as u64, 5);
    assert!(cols[0].slot == 2 && cols[1].slot == 1 && cols[2].slot == -1);
    assert!(cols[3].slot == 0 && cols[4].slot == 3);
    assert!(cols[1].pk && !cols[1].integer_pk && cols[3].pk);
    assert!(matches!(&cols[4].dflt, Dflt::Real(x) if *x == 0.5));
    Ok(())
}

#[test]
fn right_side_joins_skip_virtual_columns_unless_projected_and_resolve_unique_rowids() -> TestResult
{
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT d.id, v.a, v.c FROM d JOIN v ON d.id = v.a ORDER BY d.id"
            )?,
            "1\t1\t100\n2\t2\t200\n3\t3\t300\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT d.id, v.c FROM d LEFT JOIN v ON d.id = v.a AND d.id <= 2 ORDER BY d.id"
            )?,
            "1\t100\n2\t200\n3\t\n4\t\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT d.id, v.b FROM d JOIN v ON d.id = v.a ORDER BY d.id"
            )?,
            "1\t2\n2\t3\n3\t4\n"
        );
        assert_eq!(
            &*r9_sql("/p", "SELECT * FROM d JOIN v ON d.id = v.a ORDER BY d.id")?,
            "1\t10\tx\t1\t2\t100\n2\t10\ty\t2\t3\t200\n3\t20\tz\t3\t4\t300\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "WITH c(k) AS (VALUES(10)) SELECT rowid, _rowid_, oid, d.b FROM d JOIN c ON d.a = c.k ORDER BY d.id"
            )?,
            "1\t1\t1\tx\n2\t2\t2\ty\n4\t4\t4\tw\n"
        );
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let ambig = match 'try_2: {
            let _ = match db.query("SELECT rowid FROM d x JOIN d y ON x.id = y.id") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Ambiguous),
        };
        assert!(ambig);
        Ok(())
    }
}

#[test]
fn ctes_bind_forward_in_their_declaring_scope_including_over_a_real_table() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql(
                "/p",
                "WITH a AS (SELECT id FROM d), d(id) AS (VALUES(42)) SELECT * FROM a"
            )?,
            "42\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "WITH a AS (SELECT count(*) FROM main.d), d(id) AS (VALUES(42)) SELECT * FROM a"
            )?,
            "4\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "WITH a AS (WITH b(v) AS (VALUES(2)) SELECT n,v FROM d,b),
            d(n) AS (SELECT v FROM b), b(v) AS (VALUES(1)) SELECT * FROM a"
            )?,
            "1\t2\n"
        );
        assert_eq!(
            &*r9_sql("/p", "WITH a AS (SELECT * FROM missing) SELECT 9")?,
            "9\n"
        );
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(
            db.query("WITH a AS (SELECT * FROM d), d AS (SELECT * FROM a) SELECT * FROM a"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("WITH d AS (SELECT * FROM d) SELECT * FROM d"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.query("WITH a AS (SELECT (SELECT 1 + )) SELECT 9").ok(),
            None
        ));
        Ok(())
    }
}

#[test]
fn main_schema_qualification_bypasses_cte_shadowing_and_rejects_ephemeral_sources() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql("/p", "WITH d(id) AS (SELECT 99) SELECT count(*) FROM d")?,
            "1\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "WITH d(id) AS (SELECT 99) SELECT count(*) FROM main.d"
            )?,
            "4\n"
        );
        assert_eq!(
            &*r9_sql("/p", "SELECT main.d.b FROM d WHERE main.d.id = 3")?,
            "z\n"
        );
        assert_eq!(
            &*r9_sql("/p", "SELECT main.x.b FROM main.d AS x WHERE main.x.id = 2")?,
            "y\n"
        );
        let db = Database::open("/p")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(
            db.query("WITH only_cte(x) AS (SELECT 1) SELECT x FROM main.only_cte")
                .ok(),
            None
        ));
        assert!(matches!(
            db.query("SELECT main.d.id FROM d AS x").ok(),
            None
        ));
        assert!(matches!(
            db.query("WITH c(id) AS (SELECT 1) SELECT main.c.id FROM c")
                .ok(),
            None
        ));
        assert!(matches!(db.query("SELECT main.d.* FROM d").ok(), None));
        Ok(())
    }
}

#[test]
fn parenthesized_and_collated_ordinals_multi_word_cast_all_aggregates_and_expression_limit_match_sqlite()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT a, count(*) FROM d GROUP BY (1) ORDER BY (+1) DESC"
            )?,
            "20\t1\n10\t3\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT column1 FROM (VALUES('B'),('a '),('a')) ORDER BY 1 COLLATE NOCASE, 1 COLLATE BINARY"
            )?,
            "a\na \nB\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT column1, count(*) FROM (VALUES('B'),('a '),('a')) GROUP BY (1) COLLATE RTRIM ORDER BY (1)"
            )?,
            "B\t1\na \t2\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT 'b' UNION SELECT 'A' ORDER BY 1 COLLATE NOCASE"
            )?,
            "A\nb\n"
        );
        assert_eq!(
            &*r9_sql("/p", "SELECT 'b' UNION SELECT 'A' ORDER BY (1)")?,
            "A\nb\n"
        );
        assert!(r9_exec_refused("/p", "SELECT a FROM d ORDER BY (2)"));
        assert!(r9_exec_refused("/p", "SELECT a FROM d ORDER BY +2"));
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT CAST('hi' AS VARCHAR(2)), CAST('42' AS UNSIGNED BIG INT), CAST('3.5' AS DECIMAL(10, 2)), CAST('7' AS DOUBLE PRECISION)"
            )?,
            "hi\t42\t3.5\t7.0\n"
        );
        assert_eq!(
            &*r9_sql("/p", "SELECT count(ALL a), sum(ALL a), count(ALL) FROM d")?,
            "4\t50\t4\n"
        );
        assert!(r9_refused("SELECT count(ALL *) FROM d"));
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT id FROM d ORDER BY id LIMIT (1 + 1) OFFSET (3 - 2)"
            )?,
            "2\n3\n"
        );
        Ok(())
    }
}

#[test]
fn compound_set_operations_and_in_subqueries_follow_sqlite_arm_collation_rules() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql("/p", "SELECT 'A' UNION SELECT 'a' COLLATE NOCASE")?,
            "a\n"
        );
        assert_eq!(
            &*r9_sql("/p", "SELECT 'A' INTERSECT SELECT 'a' COLLATE NOCASE")?,
            "A\n"
        );
        assert_eq!(
            &*r9_sql("/p", "SELECT 'A' EXCEPT SELECT 'a' COLLATE NOCASE")?,
            ""
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT 'A' COLLATE BINARY UNION SELECT 'a' COLLATE NOCASE"
            )?,
            "A\na\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT 'B' UNION SELECT 'a ' COLLATE RTRIM UNION SELECT 'a' COLLATE NOCASE ORDER BY 1"
            )?,
            "B\na\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT x FROM (SELECT 'A' AS x UNION ALL SELECT 'a' COLLATE NOCASE AS x) WHERE x = 'A'"
            )?,
            "A\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT 'A' IN (SELECT 'x' UNION ALL SELECT 'a' COLLATE NOCASE), 'A' IN (SELECT 'a' COLLATE NOCASE UNION ALL SELECT 'x')"
            )?,
            "1\t0\n"
        );
        Ok(())
    }
}

#[test]
fn correlated_scalar_projections_self_key_in_and_schema_views_execute_cleanly() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/p", &fixture(&FIXTURE_R9))?;
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT x.id, (SELECT y.b FROM d y WHERE y.a = x.a ORDER BY y.id DESC LIMIT 1) FROM d x ORDER BY x.id"
            )?,
            "1\tw\n2\tw\n3\tz\n4\tw\n"
        );
        assert_eq!(
            &*r9_sql(
                "/p",
                "SELECT x.id, x.id IN (SELECT y.id FROM d y WHERE y.id = x.id AND y.a = 10), x.id NOT IN (SELECT y.id FROM d y WHERE y.id = x.id AND y.a = 10) FROM d x ORDER BY x.id"
            )?,
            "1\t1\t0\n2\t1\t0\n3\t0\t1\n4\t1\t0\n"
        );
        let unsupported = match 'try_3: {
            let _ = match r9_sql(
                "/p",
                "SELECT x.id FROM d x WHERE EXISTS (SELECT 1 FROM d y WHERE y.id < x.id)",
            ) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Unsupported),
        };
        assert!(unsupported);
        let p = Pager::open("/p")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut s = load_schema(p)?;
        let Some(v) = parse_create_view(
            "CREATE VIEW IF NOT EXISTS main.tens(k, label) AS SELECT id, b FROM d WHERE a = 10;",
            "tens",
        ) else {
            return Err(Error::Corrupt.into());
        };
        s.views.push(v);
        let mut q = parse_select("SELECT k, label FROM tens WHERE k >= 2 ORDER BY k")?;
        let mut out = Bytes::new();
        let _ = execute(p, &mut q, &s, &mut out)?;
        assert_eq!(&*bytes_to_str(&out).unwrap_or_default(), "2\ty\n4\tw\n");
        Ok(())
    }
}

#[test]
fn a_resident_range_larger_than_the_disk_budget_preserves_the_previous_signed_rowid_order()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let pad = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
        let mut sql = Str::lit(
            "PRAGMA page_size=4096; PRAGMA journal_mode=WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, k INTEGER, v TEXT); CREATE INDEX ix ON t(k DESC); INSERT INTO t VALUES(-1,0,'z')",
        );
        for i in 0..1400u64 {
            let id = i as i64 - 701;
            if id == -1 {
                continue;
            }
            let k = i % 4;
            sql.push_str(&Str::from(format!(",({id},{k},'{pad}{pad}{pad}{pad}')")));
        }
        sql.push_str("; PRAGMA wal_checkpoint(TRUNCATE)");
        let _ = write_test_script(&sql)?;
        let edits = "BEGIN; UPDATE t SET k=3 WHERE id=-1; SELECT id FROM t WHERE k=0 ORDER BY id DESC LIMIT 3; SELECT id FROM t WHERE k=0 ORDER BY id LIMIT 2 OFFSET 300; SELECT count(*),sum(id) FROM t WHERE k=0; ROLLBACK";
        assert_eq!(
            &*write_test_script(edits)?,
            "695\n691\n687\n503\n507\n349\t-1049\n"
        );
        Ok(())
    }
}

#[test]
fn correlated_membership_uses_the_outer_collation_and_meets_differing_collations() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE a(x TEXT COLLATE BINARY); CREATE TABLE b(y TEXT COLLATE NOCASE); INSERT INTO a VALUES('a'); INSERT INTO b VALUES('A')",
        )?;
        assert_eq!(
            &*write_test_script(
                "SELECT a.x IN (SELECT b.y FROM b WHERE b.y = a.x), a.x NOT IN (SELECT b.y FROM b WHERE b.y = a.x) FROM a"
            )?,
            "0\t1\n"
        );
        let _ = write_test_script(
            "DROP TABLE b; CREATE TABLE b(y TEXT COLLATE RTRIM); INSERT INTO b VALUES('a ')",
        )?;
        assert_eq!(
            &*write_test_script(
                "SELECT a.x IN (SELECT b.y FROM b WHERE b.y = a.x), a.x NOT IN (SELECT b.y FROM b WHERE b.y = a.x) FROM a"
            )?,
            "0\t1\n"
        );
        let _ = write_test_script(
            "DROP TABLE a; DROP TABLE b; CREATE TABLE a(x TEXT COLLATE NOCASE); CREATE TABLE b(y TEXT COLLATE RTRIM); INSERT INTO a VALUES('a'); INSERT INTO b VALUES('A'),('a ')",
        )?;
        assert_eq!(
            &*write_test_script(
                "SELECT a.x IN (SELECT b.y FROM b WHERE b.y = a.x), a.x NOT IN (SELECT b.y FROM b WHERE b.y = a.x) FROM a"
            )?,
            "0\t1\n"
        );
        let _ = write_test_script("DELETE FROM b; INSERT INTO b VALUES('a')")?;
        assert_eq!(
            &*write_test_script("SELECT a.x IN (SELECT b.y FROM b WHERE b.y = a.x) FROM a")?,
            "1\n"
        );
        let _ = write_test_script(
            "DROP TABLE a; DROP TABLE b; CREATE TABLE a(x TEXT COLLATE NOCASE); CREATE TABLE b(y TEXT COLLATE NOCASE); INSERT INTO a VALUES('a'); INSERT INTO b VALUES('A')",
        )?;
        assert_eq!(
            &*write_test_script(
                "SELECT a.x IN (SELECT b.y FROM b WHERE b.y = a.x), a.x NOT IN (SELECT b.y FROM b WHERE b.y = a.x) FROM a"
            )?,
            "1\t0\n"
        );
        Ok(())
    }
}

#[test]
fn correlated_self_key_membership_refuses_distinct_and_exists_drops_it() -> TestResult {
    {
        let _fs = MemRoot::new();

        // The lift compares under the WHERE comparison's left operand, so a
        // NOCASE outer column meets 'A' inside and the outer IN probe again.
        let _ = write_test_script(
            "CREATE TABLE a(x TEXT COLLATE NOCASE); CREATE TABLE b(y TEXT COLLATE BINARY); INSERT INTO a VALUES('a'); INSERT INTO b VALUES('A')",
        )?;
        assert_eq!(
            &*write_test_script(
                "SELECT a.x IN (SELECT b.y FROM b WHERE a.x = b.y), a.x NOT IN (SELECT b.y FROM b WHERE a.x = b.y) FROM a"
            )?,
            "1\t0\n"
        );
        // A DISTINCT projection deduplicates under the inner collation after the
        // lift compared under the outer one, so the set can lose a matching row.
        let _ = write_test_script(
            "DROP TABLE a; DROP TABLE b; CREATE TABLE a(x TEXT COLLATE BINARY); CREATE TABLE b(y TEXT COLLATE NOCASE); INSERT INTO a VALUES('a'); INSERT INTO b VALUES('A'),('a')",
        )?;
        let distinct_membership = match 'try_4: {
            let _ = match write_test_script(
                "SELECT a.x IN (SELECT DISTINCT b.y FROM b WHERE b.y = a.x) FROM a",
            ) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Unsupported),
        };
        assert!(distinct_membership);
        // DISTINCT cannot change whether a correlated EXISTS finds a row.
        assert_eq!(
            &*write_test_script("SELECT EXISTS (SELECT DISTINCT 1 FROM b WHERE a.x = b.y) FROM a")?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn count_cells_inside_begin_in_wal_mode_pools_pages_and_stays_exact_across_updates_and_tiny_caches()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/cnt", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut sql = Str::lit(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(k INTEGER PRIMARY KEY, b BLOB); BEGIN;",
        );
        for i in 0..300u64 {
            sql.push_str(&Str::from(format!(
                " INSERT INTO t VALUES({i}, zeroblob(400));"
            )));
        }
        sql.push_str(" COMMIT");
        let _ = db.exec(&sql)?;
        let _ = db.exec("PRAGMA wal_checkpoint(TRUNCATE)")?;
        let _ = db.exec("PRAGMA cache_size=4; PRAGMA cache_size=256")?;
        let _ = db.exec("BEGIN; UPDATE t SET b=zeroblob(400) WHERE k=0")?;
        let reads_before = db.session.pager.bytes_read;
        let first = connection_int(db, "SELECT count(*) FROM t")?;
        assert_eq!(first, 300);
        assert_eq!(db.session.pager.io.count_stack.len() as u64, 0);
        let reads_after_first = db.session.pager.bytes_read;
        assert!(reads_after_first > reads_before);
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 300);
        assert_eq!(db.session.pager.bytes_read, reads_after_first);
        let _ =
            db.exec("INSERT INTO t VALUES(300, zeroblob(400)); DELETE FROM t WHERE k=1 OR k=2")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 299);
        let _ = db.exec("PRAGMA cache_size=4")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 299);
        let _ = db.exec("ROLLBACK")?;
        assert_eq!(connection_int(db, "SELECT count(*) FROM t")?, 300);
        Ok(())
    }
}

#[test]
fn in_and_not_in_accept_bare_and_qualified_single_column_tables_views_and_ctes() -> TestResult {
    {
        let _fs = MemRoot::new();

        let seed = "CREATE TABLE t1(x INTEGER); INSERT INTO t1 VALUES(1),(2); CREATE TABLE te(x INTEGER); CREATE TABLE tn(x INTEGER); INSERT INTO tn VALUES(1),(NULL); CREATE TABLE t2(x INTEGER, y INTEGER); INSERT INTO t2 VALUES(1,2); CREATE TABLE \"my tab\"(x INTEGER); INSERT INTO \"my tab\" VALUES(42); CREATE TABLE tc(x TEXT COLLATE NOCASE); INSERT INTO tc VALUES('abc'); CREATE VIEW v1 AS SELECT x FROM t1;";
        let _ = write_test_script(seed)?;
        assert_eq!(
            &*write_test_script("SELECT 1 IN t1, 3 IN t1, 1 NOT IN t1, 3 NOT IN t1")?,
            "1\t0\t0\t1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT NULL IN t1, NULL NOT IN t1")?,
            "\t\n"
        );
        assert_eq!(
            &*write_test_script("SELECT 1 IN te, 1 NOT IN te, NULL IN te, NULL NOT IN te")?,
            "0\t1\t0\t1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT 1 IN tn, 3 IN tn, 3 NOT IN tn, NULL IN tn")?,
            "1\t\t\t\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT 42 IN \"my tab\", 1 IN [t1], 1 IN main.t1, 1 IN main.\"t1\""
            )?,
            "1\t1\t1\t1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT 'ABC' IN tc, 1 IN v1, 9 NOT IN v1")?,
            "1\t1\t1\n"
        );
        assert_eq!(
            &*write_test_script("WITH c(x) AS (VALUES(5),(6)) SELECT 5 IN c, 7 IN c")?,
            "1\t0\n"
        );
        assert_eq!(
            &*write_test_script("SELECT 1 IN (), NULL IN (), NULL NOT IN ()")?,
            "0\t0\t1\n"
        );
        assert!(matches!(
            write_test_script("SELECT 1 IN t2"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            write_test_script("SELECT 1 IN missing"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            write_test_script("SELECT 1 IN other.t1"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            write_test_script("SELECT 1 IN t1(1)"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            write_test_script("SELECT 1 IN select"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT 1 IN main.select"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT 1 IN 123"),
            Err(Error::Sql(_))
        ));
        // Stored view reference tracking for ALTER TABLE RENAME TO.
        let _ = write_test_script(
            "CREATE VIEW vin AS SELECT 1 IN t1, 2 NOT IN main.t1; ALTER TABLE t1 RENAME TO t9;",
        )?;
        assert_eq!(&*write_test_script("SELECT * FROM vin")?, "1\t0\n");
        assert_eq!(
            &*write_test_script("SELECT sql FROM sqlite_schema WHERE name='vin'")?,
            "CREATE VIEW vin AS SELECT 1 IN \"t9\", 2 NOT IN main.\"t9\"\n"
        );
        Ok(())
    }
}

#[test]
fn streaming_json_extract_and_arrows_preserve_validation_escapes_types_json5_and_nesting()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE jf(id INTEGER PRIMARY KEY, doc TEXT, p TEXT);");
        ddl.push_str("INSERT INTO jf VALUES(1, '{\"n\":42,\"s\":\"hello_world_swar_16b\",\"obj\": { \"k\" : [ 1 , 2 ] } }', '$.n');");
        ddl.push_str("INSERT INTO jf VALUES(2, '{\"n\":-0,\"s\":\"x\\\"y\\\\z\",\"obj\":[10,20,30]}', '$.s');");
        ddl.push_str("INSERT INTO jf VALUES(3, '{\"n\":9223372036854775807,\"m\":-9223372036854775808,\"o\":9223372036854775808,\"r\":1.5,\"b\":true,\"f\":false,\"z\":null}', '$.o');");
        let _ = write_test_script(&ddl)?;
        assert_eq!(
            &*write_test_script(
                "SELECT id, json_extract(doc,'$.n'), typeof(json_extract(doc,'$.n')), json_extract(doc,'$.s'), json_extract(doc,'$.obj') FROM jf ORDER BY id"
            )?,
            "1\t42\tinteger\thello_world_swar_16b\t{\"k\":[1,2]}\n2\t0\tinteger\tx\"y\\z\t[10,20,30]\n3\t9223372036854775807\tinteger\t\t\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT typeof(json_extract(doc,'$.m')), json_extract(doc,'$.m'), typeof(json_extract(doc,'$.o')), json_extract(doc,'$.r'), json_extract(doc,'$.b'), json_extract(doc,'$.f'), quote(json_extract(doc,'$.z')) FROM jf WHERE id=3"
            )?,
            "integer\t-9223372036854775808\treal\t1.5\t1\t0\tNULL\n"
        );
        // Multi-path extraction, whitespace compaction, and arrows (including chained & computed docs).
        assert_eq!(
            &*write_test_script(
                "SELECT json_extract(doc,'$.n','$.obj','$.missing'), doc -> '$.s', doc ->> '$.s', doc -> 'obj' ->> '$[0]' FROM jf WHERE id=2"
            )?,
            "[-0,[10,20,30],null]\t\"x\\\"y\\\\z\"\tx\"y\\z\t10\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT json_extract(doc || '','$.n'), json_extract(doc || '','$.obj'), json_extract(doc || '','$.n','$.s'), (doc || '') -> 'n', (doc || '') ->> '$.s' FROM jf WHERE id=1"
            )?,
            "42\t{\"k\":[1,2]}\t[42,\"hello_world_swar_16b\"]\t42\thello_world_swar_16b\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT json_quote(json_extract(doc,'$.obj')), json_quote(doc -> '$.obj'), json_quote(doc ->> '$.obj') FROM jf WHERE id=1"
            )?,
            "{\"k\":[1,2]}\t{\"k\":[1,2]}\t\"{\\\"k\\\":[1,2]}\"\n"
        );
        // Dynamic path column, negative array indices, quoted/escaped keys, duplicate keys, surrogate pairs.
        assert_eq!(
            &*write_test_script("SELECT json_extract(doc, p) FROM jf ORDER BY id")?,
            "42\nx\"y\\z\n9.2233720368547758e+18\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT json_extract('[10,20,30]','$[#-1]'), quote(json_extract('[10,20,30]','$[#-0]')), quote(json_extract('[10,20,30]','$[#]')), '[10,20,30]' -> -1, '[10,20,30]' ->> -1"
            )?,
            "30\tNULL\tNULL\t30\t30\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT json_extract('{\"a.b\":7,\"a\\\"b\":8,\"\\\\u0061\":9}','$.\"a.b\"'), json_extract('{\"a\":1,\"a\":2}','$.a'), quote(json_extract('{\"a\":{\"b\":1},\"a\":{\"c\":2}}','$.a.c'))"
            )?,
            "7\t1\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT hex(json_extract('{\"a\":\"\\uD83D\\uDE00\"}','$.a')), json_extract('{\"a\\\"b\":4}','$.\"a\\\"b\"'), json_extract('{\"\\u0061\":5}','$.a')"
            )?,
            "F09F9880\t4\t5\n"
        );
        // JSON5, JSON-text blob, and control chars fall back cleanly to the general parser.
        assert_eq!(
            &*write_test_script(
                "SELECT json_extract('/*c*/{a:0x10,b:+5,c:.5,d:5.,e:''hi'',}//x','$.a'), json_extract('{a:0x10,b:+5,c:.5,d:5.,e:''hi'',}','$.e'), json_extract(x'7b7d','$'), json_extract('{\"a\":1,\"b\":\"' || char(1) || '\"}','$.a')"
            )?,
            "16\thi\t{}\t1\n"
        );
        // 16-step and 17-step paths, 9-path multi-extract, and NULL path/doc behavior.
        assert_eq!(
            &*write_test_script(
                "SELECT json_extract('{\"a\":{\"b\":{\"c\":{\"d\":{\"e\":{\"f\":{\"g\":{\"h\":{\"i\":{\"j\":{\"k\":{\"l\":{\"m\":{\"n\":{\"o\":{\"p\":{\"q\":17}}}}}}}}}}}}}}}}}','$.a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q')"
            )?,
            "17\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT json_extract('{\"a\":1,\"b\":2,\"c\":3,\"d\":4,\"e\":5,\"f\":6,\"g\":7,\"h\":8,\"i\":9}','$.a','$.b','$.c','$.d','$.e','$.f','$.g','$.h','$.i')"
            )?,
            "[1,2,3,4,5,6,7,8,9]\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(json_extract(NULL,'$.a')), quote(json_extract(NULL,'badpath')), quote(json_extract('{\"a\":1}',NULL)), quote(NULL -> '$.a')"
            )?,
            "NULL\tNULL\tNULL\tNULL\n"
        );
        // Malformed tails after a match and bad paths must still fail.
        assert!(matches!(
            write_test_script("SELECT json_extract('{\"n\":1, bad}','$.n')"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT json_extract('{\"n\":1} trailing','$.n')"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT json_extract('{\"n\":1,\"a\":}','$.n')"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT json_extract('{\"a\":01}','$.a')"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT json_extract('{bad}',NULL)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT json_extract('{\"a\":1}','a')"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT json_extract('{\"a\":1}','$.')"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '{\"n\":1} garbage' -> '$.n'"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '{\"n\":1, bad}' ->> '$.n'"),
            Err(Error::Sql(_))
        ));
        // Nesting limit (250 accepted, 260 rejected).
        let mut ok_deep = Str::lit("SELECT json_extract('");
        for _ in 0u64..250 {
            ok_deep.push_str("[");
        }
        ok_deep.push_str("1");
        for _ in 0u64..250 {
            ok_deep.push_str("]");
        }
        ok_deep.push_str("','$[0]')");
        let _ = write_test_script(&ok_deep)?;
        let mut too_deep = Str::lit("SELECT json_extract('");
        for _ in 0u64..260 {
            too_deep.push_str("[");
        }
        too_deep.push_str("1");
        for _ in 0u64..260 {
            too_deep.push_str("]");
        }
        too_deep.push_str("','$[0]')");
        assert!(matches!(
            write_test_script(&too_deep),
            Err(Error::ResourceLimit)
        ));
        Ok(())
    }
}

#[test]
fn streaming_json_extract_skips_virtual_generated_paths_and_keeps_error_order() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=65536; CREATE TABLE gv(id INT, doc TEXT, p TEXT, gp TEXT GENERATED ALWAYS AS ('$.' || p) VIRTUAL);")?;
        let mut st = db.prepare("INSERT INTO gv(id, doc, p) VALUES(?1, ?2, ?3)")?;
        let ins = 'try_5: {
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(b"{\"\\u0061\":1}".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(3, &OwnedVal::Text(vec![b'a'; 20_000_000])) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(b"{bad}".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(3, &OwnedVal::Text(vec![b'a'; 25_000_000])) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(b"{\"\\u0061\":7}".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match st.bind(3, &OwnedVal::Text(b"a".to_vec())) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = ins {
            return Err(e.into());
        }
        let single = db.query("SELECT json_extract(doc, gp) FROM gv WHERE id=1")?;
        assert!(single.rows.len() == 1 && matches!(single.rows[0].vals[0], OwnedVal::Null));
        let multi = db.query("SELECT json_extract(doc, '$.x', gp) FROM gv WHERE id=1")?;
        assert!(
            multi.rows.len() == 1
                && matches!(&multi.rows[0].vals[0], OwnedVal::Text(s) if s == b"[null,null]")
        );
        let hit = db.query("SELECT json_extract(doc, gp) FROM gv WHERE id=3")?;
        assert!(hit.rows.len() == 1 && matches!(&hit.rows[0].vals[0], OwnedVal::Int(v) if *v == 7));
        assert!(matches!(
            db.query("SELECT length(p || 'x'), json_extract(doc, gp) FROM gv WHERE id=2"),
            Err(Error::Sql(_))
        ));
        Ok(())
    }
}

#[test]
fn streaming_json_extraction_delegates_whitespace_padded_containers_near_scratch_limit()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=65536; CREATE TABLE tb(id INT, d TEXT, p TEXT);")?;
        let mut doc = Bytes::new();
        doc.extend_from_slice(b"{\"a\":[");
        doc.resize(1_000_006, b' ');
        doc.extend_from_slice(b"]}");
        let mut st = db.prepare("INSERT INTO tb VALUES(?1, ?2, ?3)")?;
        let ins = 'try_6: {
            match st.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match st.bind(2, &OwnedVal::Text(doc)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match st.bind(3, &OwnedVal::Text(vec![b'p'; 65_000_000])) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = ins {
            return Err(e.into());
        }
        let multi = db.query(
            "SELECT length(p || 'x'), json_extract(d, '$.a', '$.a', '$.a') FROM tb WHERE id=1",
        )?;
        assert_eq!(multi.rows.len() as u64, 1);
        assert!(matches!(&multi.rows[0].vals[0], OwnedVal::Int(n) if *n == 65_000_001));
        assert!(matches!(&multi.rows[0].vals[1], OwnedVal::Text(s) if s == b"[[],[],[]]"));
        let one = db.query(
            "SELECT length(printf('%66500000s', '')), json_extract(d, '$.a') FROM tb WHERE id=1",
        )?;
        assert!(matches!(&one.rows[0].vals[0], OwnedVal::Int(n) if *n == 66_500_000));
        assert!(matches!(&one.rows[0].vals[1], OwnedVal::Text(s) if s == b"[]"));
        let arr1 =
            db.query("SELECT length(printf('%66500000s', '')), d -> '$.a' FROM tb WHERE id=1")?;
        assert!(matches!(&arr1.rows[0].vals[1], OwnedVal::Text(s) if s == b"[]"));
        let arr2 =
            db.query("SELECT length(printf('%66500000s', '')), d ->> '$.a' FROM tb WHERE id=1")?;
        assert!(matches!(&arr2.rows[0].vals[1], OwnedVal::Text(s) if s == b"[]"));
        Ok(())
    }
}

#[test]
fn json_arrow_shorthand_matches_sqlite_bracket_empty_escape_and_nul_rules() -> TestResult {
    {
        let _fs = MemRoot::new();

        // Empty and NUL-only shorthand fail as bad JSON paths.
        assert!(matches!(
            write_test_script("SELECT '[10,20]' -> ''"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '{\"\":7}' -> ''"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '{\"\":7}' ->> ''"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '{\"\":7}' -> char(0)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '{\"\":7}' -> X''"),
            Err(Error::Sql(_))
        ));
        assert_eq!(&*write_test_script("SELECT quote(NULL -> '')")?, "NULL\n");
        // Bracket indexing vs object keys.
        assert_eq!(
            &*write_test_script(
                "SELECT '[10,20]' -> '[0]', '[10,20]' ->> '[0]', '[[1,20]]' -> '[0][1]', '[10,20]' ->> '[#-1]', quote('[10,20]' -> '[#-0]'), quote('[10,20]' -> '[#]')"
            )?,
            "10\t10\t20\t20\tNULL\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote('{\"[0]\":42}' ->> '[0]'), quote('{\"[x]\":7}' -> '[x]'), quote('{\"[-1]\":7}' -> '[-1]'), '{\"[0]a\":7}' -> '[0]a', '{\"[]\":7}' -> '[]', '{\"[\":7}' -> '['"
            )?,
            "NULL\tNULL\tNULL\t7\t7\t7\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT '[{\"a\":[1,2]}]' ->> '[0].a[1]', '{\"[0].a\":7}' ->> '[0].a', quote('[{\"a\":7}]' -> '[0].a'), '{\"a.b\":7}' ->> 'a.b', quote('{\"a\":{\"b\":7}}' -> 'a.b'), '{\".a\":7}' ->> '.a'"
            )?,
            "2\t7\tNULL\t7\tNULL\t7\n"
        );
        assert!(matches!(
            write_test_script("SELECT '[10,20]' -> '[-1]'"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '[10,20]' -> '[x]'"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '[[1,20]]' -> '[0][x]'"),
            Err(Error::Sql(_))
        ));
        // Escape sequences, quotes, trailing backslash, embedded NUL, and BLOB operands.
        assert_eq!(
            &*write_test_script(
                "SELECT '{\"a\":7}' ->> '\\u0061', '{\"\\n\":7}' ->> '\\n', '{\"a\\\"b\":7}' ->> 'a\\\"b', '{\"a\\\\b\":7}' ->> 'a\\\\b', quote('{\"a\":7}' ->> '\\q'), quote('{\"q\":7}' ->> '\\q'), quote('{\"\\\\q\":7}' ->> '\\q')"
            )?,
            "7\t7\t7\t7\tNULL\tNULL\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote('{\"\\\"a\\\"\":7}' ->> '\"a\"'), '{\"\\\"a\\\"\":7}' ->> '\\\"a\\\"', quote('{\"b\":7}' -> 'a\"b'), quote('[1]' -> 'a\"\\'), '{\"a\":7}' ->> ('a' || char(0) || 'b'), '{\"a\\u0000b\":7}' ->> ('a' || char(0) || 'b')"
            )?,
            "NULL\t7\tNULL\tNULL\t7\t7\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT '{\"a\":7}' ->> X'61', '[10,20]' ->> X'5b305d', '{\"a\":7}' ->> X'610062', '{\"' || char(128512) || '\":7}' ->> '\\uD83D\\uDE00'"
            )?,
            "7\t10\t7\t7\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT '{\"a\":7}' ->> 'a\\u0000b', '{\"a\\u0000c\":7}' ->> 'a\\u0000b', '{\"a\":7}' ->> 'a\\0b', quote('{\"a\":7}' ->> 'a\\00'), '{\"a\":7}' ->> 'a\\x00b', '{\"\\u000b\":7}' ->> '\\v'"
            )?,
            "7\t7\t7\tNULL\t7\t7\n"
        );
        assert!(matches!(
            write_test_script("SELECT '{\"a\":7}' -> 'a\\'"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '[1]' -> 'a\\'"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '{\"a\":7}' -> 'a\"b'"),
            Err(Error::Sql(_))
        ));
        // Unknown escape inside a document object fails like SQLite.
        assert!(matches!(
            write_test_script("SELECT '{\"a\":1,\"b\":\"\\q\"}' -> '$.a'"),
            Err(Error::Sql(_))
        ));
        // Lone surrogate escapes stay distinct from U+FFFD and each other.
        assert_eq!(
            &*write_test_script(
                "SELECT quote('{\"\\uFFFD\":7}' ->> '\\uD800'), '{\"\\uD800\":1,\"\\uFFFD\":2}' ->> '\\uFFFD', '{\"\\uD800\":1}' ->> '\\uD800', quote('{\"\\uD800\":1}' ->> '\\uD801')"
            )?,
            "NULL\t2\t1\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT '{\"\\uDC00\":1}' ->> '\\uDC00', '{\"\\uD800\\u0061\":1}' ->> '\\uD800a', '{\"\\uD800\\uD800\":1}' ->> '\\uD800\\uD800', '{\"\\uD800\":1}' ->> char(55296)"
            )?,
            "1\t1\t1\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT json_extract('{\"\\uD800\":1}','$.\"\\uD800\"'), quote(json_extract('{\"\\uFFFD\":7}','$.\"\\uD800\"')), ('{\"\\uD800\":\"v\"}') -> '\\uD800', quote(('{\"\\uD800\":1}') ->> char(65533))"
            )?,
            "1\tNULL\t\"v\"\tNULL\n"
        );
        // Scalar extraction of lone surrogates preserves U+FFFD semantics for unicode/LIKE/glob.
        assert_eq!(
            &*write_test_script(
                "SELECT unicode('{\"x\":\"\\uD800\"}' ->> 'x'), ('{\"x\":\"\\uD800\"}' ->> 'x') LIKE char(65533), like(char(65533), '{\"x\":\"\\uD800\"}' ->> 'x'), glob(char(65533), '{\"x\":\"\\uD800\"}' ->> 'x'), unicode('{\"x\":\"\\uD800\\u0061\"}' ->> 'x'), unicode('{\"x\":\"\\uDC00\"}' ->> 'x'), unicode(json_extract('{x:\"\\uD800\"}', '$.x'))"
            )?,
            "65533\t1\t1\t1\t65533\t65533\t65533\n"
        );
        // JSON5 U+2028/U+2029 line continuations in both strings and arrow shorthand.
        assert_eq!(
            &*write_test_script(
                "SELECT ('{\"x\":\"' || char(92,8232) || '\",\"b\":42}') ->> 'b', ('{\"x\":\"' || char(92,8233) || '\",\"b\":42}') ->> 'b', ('{\"x\":\"a' || char(92,8232) || 'b\"}') ->> 'x'"
            )?,
            "42\t42\tab\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT '{\"ab\":42}' ->> ('a' || char(92,8232) || 'b'), '{\"ab\":42}' ->> ('a' || char(92,8233) || 'b')"
            )?,
            "42\t42\n"
        );
        // Surrogates separated by a JSON5 line continuation stay unpaired while canonical JSON drops the break.
        assert_eq!(
            &*write_test_script(
                "SELECT ('{\"\\uD800'||char(92,8232)||'\\uDC00\":1,\"\\uD800\\uDC00\":2}') ->> '\\uD800\\uDC00', ('{\"\\uD800'||char(92,10)||'\\uDC00\":1,\"\\uD800\\uDC00\":2}') ->> '\\uD800\\uDC00', ('{\"\\uD800'||char(92,13)||'\\uDC00\":1,\"\\uD800\\uDC00\":2}') ->> '\\uD800\\uDC00', ('{\"\\uD800'||char(92,13,10)||'\\uDC00\":1,\"\\uD800\\uDC00\":2}') ->> '\\uD800\\uDC00', ('{\"\\uD800'||char(92,8233)||'\\uDC00\":1,\"\\uD800\\uDC00\":2}') ->> '\\uD800\\uDC00'"
            )?,
            "2\t2\t2\t2\t2\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT ('{\"\\uD800'||char(92,8232)||'\\uDC00\":1}') ->> ('\\uD800'||char(92,8232)||'\\uDC00'), ('{\"\\uD800'||char(92,10)||'\\uDC00\":1}') ->> ('\\uD800'||char(92,10)||'\\uDC00'), ('{\"\\uD800'||char(92,8232)||'\\uDC00\":1}') ->> (char(55296)||char(56320)), quote(('{\"\\uD800'||char(92,8232)||'\\uDC00\":1}') ->> '\\uD800\\uDC00')"
            )?,
            "1\t1\t1\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT ('{\"\\uD800'||char(92,8232)||'\\uD800\\uDC00\":1}') ->> ('\\uD800'||char(65536)), ('{\"\\uD800'||char(92,8232)||char(92,8233)||'\\uDC00\":1}') ->> ('\\uD800'||char(92,10)||'\\uDC00'), json_extract('{\"\\uD800'||char(92,8232)||'\\uDC00\":1,\"\\uD800\\uDC00\":2}', '$.\"\\uD800\\uDC00\"'), json_extract('{\"\\uD800'||char(92,8232)||'\\uDC00\":1}', '$.\"'||'\\uD800'||char(92,8232)||'\\uDC00'||'\"'), json_extract('{\"\\uD800'||char(92,13,10)||'\\uDC00\":1}', '$.\"'||'\\uD800'||char(92,13,10)||'\\uDC00'||'\"')"
            )?,
            "1\t1\t2\t1\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT json('{\"\\uD800'||char(92,8232)||'\\uDC00\":1}'), ('{\"x\":\"\\uD800'||char(92,8232)||'\\uDC00\"}') -> 'x', json_patch('{\"\\uD800'||char(92,8232)||'\\uDC00\":1}', '{\"\\uD800\\uDC00\":2}'), json('{\"x\":\"\\\\\\uD800'||char(92,8232)||'\\uDC00\"}')"
            )?,
            "{\"\\uD800\\uDC00\":1}\t\"\\uD800\\uDC00\"\t{\"\\uD800\\uDC00\":1,\"\\uD800\\uDC00\":2}\t{\"x\":\"\\\\\\uD800\\uDC00\"}\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT unicode('{\"x\":\"\\uD800'||char(92,8232)||'\\uDC00\"}' ->> 'x'), length('{\"x\":\"\\uD800'||char(92,8232)||'\\uDC00\"}' ->> 'x'), ('{\"x\":\"\\uD800'||char(92,8232)||'\\uDC00\"}' ->> 'x') LIKE (char(65533)||char(65533)), unicode('{\"x\":\"\\uD800\\uDC00\"}' ->> 'x')"
            )?,
            "65533\t2\t1\t65536\n"
        );
        // Quoted path insertions preserve escaped JSON spelling without leaking raw WTF-8 surrogates.
        assert_eq!(
            &*write_test_script(
                "SELECT json_set('{}', '$.\"\\uD800'||char(92,13,10)||'\\uDC00\"', 1), json_set('{}', '$.\"\\uD800'||char(92,13,10)||'\\uDC00\"', 1) ->> '\\uD800\\uDC00', json_insert('{}', '$.\"\\uD800'||char(92,13,10)||'\\uDC00\"', 1) ->> '\\uD800\\uDC00', json_set('{}', '$.\"\\uD800\"', 1), json_insert('{}', '$.\"\\uD800\"', 1) ->> '\\uD800'"
            )?,
            "{\"\\uD800\\uDC00\":1}\t1\t1\t{\"\\uD800\":1}\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT json_set('{}', '$.\"\\uD800'||char(92,8232)||'\\uDC00\".x', 1), json_set('{}', '$.\"\\uD800'||char(92,8232)||'\\uDC00\".x', 1) ->> '\\uD800\\uDC00', json_set('{\"\\uD800\\uDC00\":1}', '$.\"\\uD800'||char(92,13,10)||'\\uDC00\"', 2), json_set('{}', '$.\"\\uD800\\q\"', 1), json_set('{}', '$.\"\\u0041\"', 1), json_set('{}', '$.\"\\x41\"', 1)"
            )?,
            "{\"\\uD800\\uDC00\":{\"x\":1}}\t{\"x\":1}\t{\"\\uD800\\uDC00\":1,\"\\uD800\\uDC00\":2}\t{\"\\uD800\\q\":1}\t{\"\\u0041\":1}\t{\"\\u0041\":1}\n"
        );
        // Arrow shorthand stops decoding at the first escaped NUL.
        assert_eq!(
            &*write_test_script(
                "SELECT '{\"a\":7}' ->> 'a\\u0000\\q', '{\"a\":7}' ->> 'a\\0\\q', '{\"a\":7}' ->> 'a\\x00\\q', '{\"\":7}' ->> '\\u0000\\q', '{\"a\":7}' ->> 'a\\u0000\\uZZZZ'"
            )?,
            "7\t7\t7\t7\t7\n"
        );
        assert!(matches!(
            write_test_script("SELECT '{\"a\":7}' ->> 'a\\u0000\\'"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            write_test_script("SELECT '{\"a\":7}' ->> 'a\\u0000\"b'"),
            Err(Error::Sql(_))
        ));
        Ok(())
    }
}

pub fn jc_run_all(
    db: &mut Database,
    st: &mut Statement,
    params: &[OwnedVal],
) -> Result<Vec<Vec<OwnedVal>>, Error> {
    st.reset(db)?;
    for i in 0..params.len() as u64 {
        st.bind((i + 1) as u32, &params[i as usize].clone())?;
    }
    let mut rows: Vec<Vec<OwnedVal>> = Vec::new();
    while st.step(db)? == StepResult::Row {
        let cols = st.column_count();
        let mut row = Vec::with_capacity(cols as u64 as usize);
        for c in 0..cols {
            row.push(jc_copy_val(st.column(c)?));
        }
        rows.push(row);
    }
    Ok(rows)
}

pub fn jc_copy_val(v: &OwnedVal) -> OwnedVal {
    match v {
        OwnedVal::Null => OwnedVal::Null,
        OwnedVal::Int(x) => OwnedVal::Int(*x),
        OwnedVal::Real(x) => OwnedVal::Real(*x),
        OwnedVal::Text(b) => OwnedVal::Text(own_bytes(b)),
        OwnedVal::Blob(b) => OwnedVal::Blob(own_bytes(b)),
    }
}

pub fn jc_val_eq(a: &OwnedVal, b: &OwnedVal) -> bool {
    match a {
        OwnedVal::Null => matches!(b, OwnedVal::Null),
        OwnedVal::Int(x) => matches!(b, OwnedVal::Int(y) if *x == *y),
        OwnedVal::Real(x) => matches!(b, OwnedVal::Real(y) if *x == *y),
        OwnedVal::Text(x) => matches!(b, OwnedVal::Text(y) if mu_bytes(x, y)),
        OwnedVal::Blob(x) => matches!(b, OwnedVal::Blob(y) if mu_bytes(x, y)),
    }
}

pub fn jc_has_cached_steps(st: &Statement) -> bool {
    match &st.plan.body {
        PreparedBody::Join(plans) => plans.len() == 1 && matches!(plans[0].cached, Some(_)),
        _ => false,
    }
}

pub fn jc_cached_outer_root(st: &Statement) -> u32 {
    match &st.plan.body {
        PreparedBody::Join(plans) => {
            if plans.len() == 1 {
                match &plans[0].cached {
                    Some(cs) => (&**cs).outer_index_root,
                    None => 0,
                }
            } else {
                0
            }
        }
        _ => 0,
    }
}

pub fn jc_has_cached_probe_index(st: &Statement) -> bool {
    match &st.plan.body {
        PreparedBody::Join(plans) => {
            if plans.len() == 1 {
                match &plans[0].cached {
                    Some(cs) => {
                        (&**cs).steps.len() >= 2
                            && matches!((&**cs).steps[1].step, JoinStep::ProbeIndex(..))
                    }
                    None => false,
                }
            } else {
                false
            }
        }
        _ => false,
    }
}

pub fn jc_seed_4way(db: &mut Database, n: u64) -> Result<(), Error> {
    let mut sql = Str::lit(
        "CREATE TABLE t1(a INTEGER PRIMARY KEY, b INT, c TEXT); CREATE TABLE t2(a INTEGER PRIMARY KEY, b INT, c TEXT); CREATE TABLE t3(a INTEGER PRIMARY KEY, b INT, c TEXT); CREATE TABLE t4(a INTEGER PRIMARY KEY, b INT, c TEXT);",
    );
    sql.push_str("CREATE TABLE u1(a INT UNIQUE, b INT, c TEXT); CREATE TABLE u2(a INT UNIQUE, b INT, c TEXT); CREATE TABLE u3(a INT UNIQUE, b INT, c TEXT); CREATE TABLE u4(a INT UNIQUE, b INT, c TEXT);");
    let _ = db.exec(&sql)?;
    for &tbl in ["t1", "t2", "t3", "t4", "u1", "u2", "u3", "u4"].iter() {
        let mut ins = Str::from(format!("INSERT INTO {tbl} VALUES"));
        for i in 1..(n + 1) {
            if i > 1 {
                ins.push_str(",");
            }
            let b: u64 = ((i + 6) % n) + 1;
            ins.push_str(&Str::from(format!("({i},{b},'r{tbl}_{i}')")));
        }
        let _ = db.exec(&ins)?;
    }
    Ok(())
}

pub fn jc_assert_4way_row(rows: &[Vec<OwnedVal>], idx: u64, n: i64, a4: i64, tag: &str) -> bool {
    if idx >= rows.len() as u64 || rows[idx as usize].len() != 3 {
        return false;
    }
    let a3: i64 = ((a4 + 6) % n) + 1;
    let a2: i64 = ((a3 + 6) % n) + 1;
    let a1: i64 = ((a2 + 6) % n) + 1;
    let want_c = Str::from(format!("r{tag}_{a1}"));
    jc_val_eq(&rows[idx as usize][0], &OwnedVal::Int(a1))
        && text_is(&rows[idx as usize][1], want_c.as_bytes())
        && jc_val_eq(&rows[idx as usize][2], &OwnedVal::Int(a4))
}

#[test]
fn cached_join_plan_4_way_ipk_and_unique_repeated_binds_null_coercion_edges_clear_bindings()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let n: u64 = 100;
        jc_seed_4way(db, n)?;
        let ni = n as i64;
        let mut st_ipk = db.prepare("SELECT t1.a, t1.c, t4.a FROM t1, t2, t3, t4 WHERE t1.a=t2.b AND t2.a=t3.b AND t3.a=t4.b AND t4.a BETWEEN ?1 AND ?2 ORDER BY t4.a")?;
        assert!(matches!(st_ipk.plan.body, PreparedBody::Join(_)));
        let compiles0 = db.session.pager.observed.compiles;
        let run1 = 'try_7: {
            let r1 = match jc_run_all(db, &mut st_ipk, &[OwnedVal::Int(10), OwnedVal::Int(12)]) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert_eq!(r1.len() as u64, 3);
            assert!(jc_has_cached_steps(&st_ipk));
            assert!(jc_assert_4way_row(&r1, 0, ni, 10, "t1"));
            assert!(jc_assert_4way_row(&r1, 1, ni, 11, "t1"));
            assert!(jc_assert_4way_row(&r1, 2, ni, 12, "t1"));
            let r2 = match jc_run_all(db, &mut st_ipk, &[OwnedVal::Int(50), OwnedVal::Int(50)]) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(r2.len() == 1 && jc_assert_4way_row(&r2, 0, ni, 50, "t1"));
            assert_eq!(
                (match jc_run_all(db, &mut st_ipk, &[OwnedVal::Int(20), OwnedVal::Int(10)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_ipk, &[OwnedVal::Null, OwnedVal::Int(12)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_ipk, &[OwnedVal::Int(10), OwnedVal::Null]) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_ipk, &[OwnedVal::Null, OwnedVal::Null]) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
                .len() as u64,
                0
            );
            let r3 = match jc_run_all(
                db,
                &mut st_ipk,
                &[OwnedVal::Text(own_bytes(b"10")), OwnedVal::Real(11.0)],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(
                r3.len() == 2
                    && jc_assert_4way_row(&r3, 0, ni, 10, "t1")
                    && jc_assert_4way_row(&r3, 1, ni, 11, "t1")
            );
            let r4 = match jc_run_all(
                db,
                &mut st_ipk,
                &[OwnedVal::Real(10.5), OwnedVal::Real(11.5)],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(r4.len() == 1 && jc_assert_4way_row(&r4, 0, ni, 11, "t1"));
            assert_eq!(
                (match jc_run_all(
                    db,
                    &mut st_ipk,
                    &[
                        OwnedVal::Text(own_bytes(b"abc")),
                        OwnedVal::Text(own_bytes(b"xyz"))
                    ]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(
                    db,
                    &mut st_ipk,
                    &[OwnedVal::Blob(vec![1, 2]), OwnedVal::Int(100)]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(
                    db,
                    &mut st_ipk,
                    &[
                        OwnedVal::Real(9999999999999999999.0),
                        OwnedVal::Real(9999999999999999999.0)
                    ]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(
                    db,
                    &mut st_ipk,
                    &[OwnedVal::Int(i64::MIN), OwnedVal::Int(-1)]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(
                    db,
                    &mut st_ipk,
                    &[OwnedVal::Int(i64::MAX), OwnedVal::Int(i64::MAX)]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                })
                .len() as u64,
                0
            );
            let r5 = match jc_run_all(
                db,
                &mut st_ipk,
                &[OwnedVal::Int(100), OwnedVal::Real(9999999999999999999.0)],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(r5.len() == 1 && jc_assert_4way_row(&r5, 0, ni, 100, "t1"));
            match st_ipk.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match st_ipk.clear_bindings() {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(
                (match st_ipk.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            let r6 = match jc_run_all(db, &mut st_ipk, &[OwnedVal::Int(1), OwnedVal::Int(1)]) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(r6.len() == 1 && jc_assert_4way_row(&r6, 0, ni, 1, "t1"));
            assert_eq!(db.session.pager.observed.compiles, compiles0);
            Ok(())
        };
        checked_finish(st_ipk, db)?;
        if let Err(e) = run1 {
            return Err(e.into());
        }
        // Equality predicate on IPK starting with NULL (must not cache empty plan)
        let mut st_eq = db.prepare("SELECT t1.a, t1.c, t4.a FROM t1, t2, t3, t4 WHERE t1.a=t2.b AND t2.a=t3.b AND t3.a=t4.b AND t4.a = :k")?;
        assert!(matches!(st_eq.plan.body, PreparedBody::Join(_)));
        let run2 = 'try_8: {
            assert_eq!(
                (match jc_run_all(db, &mut st_eq, &[OwnedVal::Null]) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
                .len() as u64,
                0
            );
            assert!(!jc_has_cached_steps(&st_eq));
            let r1 = match jc_run_all(db, &mut st_eq, &[OwnedVal::Int(7)]) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(r1.len() == 1 && jc_assert_4way_row(&r1, 0, ni, 7, "t1"));
            assert!(jc_has_cached_steps(&st_eq));
            assert_eq!(
                (match jc_run_all(db, &mut st_eq, &[OwnedVal::Null]) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
                .len() as u64,
                0
            );
            let r2 = match jc_run_all(db, &mut st_eq, &[OwnedVal::Text(own_bytes(b"7"))]) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(r2.len() == 1 && jc_assert_4way_row(&r2, 0, ni, 7, "t1"));
            assert_eq!(
                (match jc_run_all(db, &mut st_eq, &[OwnedVal::Text(own_bytes(b"abc"))]) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
                .len() as u64,
                0
            );
            let r3 = match jc_run_all(db, &mut st_eq, &[OwnedVal::Real(7.0)]) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            assert!(r3.len() == 1 && jc_assert_4way_row(&r3, 0, ni, 7, "t1"));
            assert_eq!(
                (match jc_run_all(db, &mut st_eq, &[OwnedVal::Real(7.5)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_eq, &[OwnedVal::Real(9999999999999999999.0)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_eq, &[OwnedVal::Int(9999)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                })
                .len() as u64,
                0
            );
            Ok(())
        };
        checked_finish(st_eq, db)?;
        if let Err(e) = run2 {
            return Err(e.into());
        }
        // UNIQUE index 4-way join (BETWEEN + NULL + coercion)
        let mut st_u = db.prepare("SELECT u1.a, u1.c, u4.a FROM u1, u2, u3, u4 WHERE u1.a=u2.b AND u2.a=u3.b AND u3.a=u4.b AND u4.a BETWEEN ?1 AND ?2 ORDER BY u4.a")?;
        assert!(matches!(st_u.plan.body, PreparedBody::Join(_)));
        let run3 = 'try_9: {
            let r1 = match jc_run_all(db, &mut st_u, &[OwnedVal::Int(20), OwnedVal::Int(22)]) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(r1.len() == 3 && jc_has_cached_steps(&st_u));
            assert!(jc_assert_4way_row(&r1, 0, ni, 20, "u1"));
            assert!(jc_assert_4way_row(&r1, 2, ni, 22, "u1"));
            assert_eq!(
                (match jc_run_all(db, &mut st_u, &[OwnedVal::Null, OwnedVal::Int(22)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_u, &[OwnedVal::Int(22), OwnedVal::Int(20)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                })
                .len() as u64,
                0
            );
            let r2 = match jc_run_all(
                db,
                &mut st_u,
                &[OwnedVal::Text(own_bytes(b"21")), OwnedVal::Real(21.0)],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(r2.len() == 1 && jc_assert_4way_row(&r2, 0, ni, 21, "u1"));
            assert_eq!(
                (match jc_run_all(
                    db,
                    &mut st_u,
                    &[
                        OwnedVal::Text(own_bytes(b"nope")),
                        OwnedVal::Text(own_bytes(b"zzzz"))
                    ]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                })
                .len() as u64,
                0
            );
            match st_u.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            match st_u.clear_bindings() {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            assert!(
                (match st_u.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st_u, db)?;
        if let Err(e) = run3 {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn cached_join_plan_2_way_3_way_left_cross_self_join_without_rowid_using_group_by_limit()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE a(id INTEGER PRIMARY KEY, k INT, s TEXT); CREATE TABLE b(id INTEGER PRIMARY KEY, aid INT, v INT); CREATE TABLE c(id INTEGER PRIMARY KEY, bid INT, w INT); CREATE INDEX idx_a_k ON a(k); CREATE INDEX idx_b_aid ON b(aid); CREATE INDEX idx_c_bid ON c(bid);")?;
        let mut ia = Str::lit("INSERT INTO a VALUES");
        let mut ib = Str::lit("INSERT INTO b VALUES");
        let mut ic = Str::lit("INSERT INTO c VALUES");
        let mut bn: u64 = 0;
        let mut cn: u64 = 0;
        for i in 1..101u64 {
            if i > 1 {
                ia.push_str(",");
            }
            ia.push_str(&Str::from(format!("({i},{},'tag_{i}')", i % 20)));
            if i % 2 == 0 {
                bn += 1;
                if bn > 1 {
                    ib.push_str(",");
                }
                ib.push_str(&Str::from(format!("({bn},{i},{})", i * 10)));
                if i == 4 {
                    bn += 1;
                    ib.push_str(&Str::from(format!(",({bn},4,45)")));
                }
            }
            if i % 4 == 0 {
                cn += 1;
                if cn > 1 {
                    ic.push_str(",");
                }
                ic.push_str(&Str::from(format!("({cn},{i},{})", i * 100)));
            }
        }
        let _ = db.exec(&ia)?;
        let _ = db.exec(&ib)?;
        let _ = db.exec(&ic)?;
        let mut st_left = db.prepare("SELECT a.id, b.v, c.w FROM a LEFT JOIN b ON a.id = b.aid LEFT JOIN c ON b.aid = c.bid WHERE a.id BETWEEN ?1 AND ?2 ORDER BY a.id, b.v")?;
        assert!(matches!(st_left.plan.body, PreparedBody::Join(_)));
        let rl = 'try_10: {
            let r = match jc_run_all(db, &mut st_left, &[OwnedVal::Int(1), OwnedVal::Int(4)]) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert_eq!(r.len() as u64, 5);
            assert!(
                jc_val_eq(&r[0][0], &OwnedVal::Int(1))
                    && null_cell(&r[0][1])
                    && null_cell(&r[0][2])
            );
            assert!(
                jc_val_eq(&r[1][0], &OwnedVal::Int(2))
                    && jc_val_eq(&r[1][1], &OwnedVal::Int(20))
                    && null_cell(&r[1][2])
            );
            assert!(
                jc_val_eq(&r[2][0], &OwnedVal::Int(3))
                    && null_cell(&r[2][1])
                    && null_cell(&r[2][2])
            );
            assert!(
                jc_val_eq(&r[3][0], &OwnedVal::Int(4))
                    && jc_val_eq(&r[3][1], &OwnedVal::Int(40))
                    && jc_val_eq(&r[3][2], &OwnedVal::Int(400))
            );
            assert!(
                jc_val_eq(&r[4][0], &OwnedVal::Int(4))
                    && jc_val_eq(&r[4][1], &OwnedVal::Int(45))
                    && jc_val_eq(&r[4][2], &OwnedVal::Int(400))
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_left, &[OwnedVal::Null, OwnedVal::Int(4)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                })
                .len() as u64,
                0
            );
            let r2 = match jc_run_all(db, &mut st_left, &[OwnedVal::Int(3), OwnedVal::Int(3)]) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            assert!(r2.len() == 1 && null_cell(&r2[0][1]));
            Ok(())
        };
        checked_finish(st_left, db)?;
        if let Err(e) = rl {
            return Err(e.into());
        }
        let mut st_mix = db.prepare("SELECT a.id FROM a JOIN b ON a.id = b.aid WHERE a.k = ?1 AND a.id IN (?2, ?3) AND a.s LIKE ?4 AND (b.v > 0 OR b.v IS NOT NULL) ORDER BY a.id")?;
        assert!(matches!(st_mix.plan.body, PreparedBody::Join(_)));
        let rm = 'try_11: {
            let r1 = match jc_run_all(
                db,
                &mut st_mix,
                &[
                    OwnedVal::Int(2),
                    OwnedVal::Int(2),
                    OwnedVal::Int(22),
                    OwnedVal::Text(own_bytes(b"tag_2%")),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(
                r1.len() == 2
                    && jc_val_eq(&r1[0][0], &OwnedVal::Int(2))
                    && jc_val_eq(&r1[1][0], &OwnedVal::Int(22))
            );
            let r2 = match jc_run_all(
                db,
                &mut st_mix,
                &[
                    OwnedVal::Int(2),
                    OwnedVal::Int(2),
                    OwnedVal::Int(22),
                    OwnedVal::Text(own_bytes(b"tag_22")),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(r2.len() == 1 && jc_val_eq(&r2[0][0], &OwnedVal::Int(22)));
            assert_eq!(
                (match jc_run_all(
                    db,
                    &mut st_mix,
                    &[
                        OwnedVal::Int(2),
                        OwnedVal::Int(2),
                        OwnedVal::Int(22),
                        OwnedVal::Null
                    ]
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                })
                .len() as u64,
                0
            );
            Ok(())
        };
        checked_finish(st_mix, db)?;
        if let Err(e) = rm {
            return Err(e.into());
        }
        let _ = db.exec("CREATE TABLE p(x INT); CREATE TABLE q(y INT); INSERT INTO p VALUES(1),(2),(3); INSERT INTO q VALUES(10),(20);")?;
        let mut st_cr =
            db.prepare("SELECT p.x, q.y FROM p CROSS JOIN q ORDER BY p.x, q.y LIMIT ?1 OFFSET ?2")?;
        assert!(matches!(st_cr.plan.body, PreparedBody::Join(_)));
        let rc = 'try_12: {
            let r1 = match jc_run_all(db, &mut st_cr, &[OwnedVal::Int(2), OwnedVal::Int(1)]) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            assert!(
                r1.len() == 2
                    && jc_val_eq(&r1[0][0], &OwnedVal::Int(1))
                    && jc_val_eq(&r1[0][1], &OwnedVal::Int(20))
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_cr, &[OwnedVal::Int(0), OwnedVal::Int(0)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                })
                .len() as u64,
                0
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_cr, &[OwnedVal::Int(10), OwnedVal::Int(5)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                })
                .len() as u64,
                1
            );
            Ok(())
        };
        checked_finish(st_cr, db)?;
        if let Err(e) = rc {
            return Err(e.into());
        }
        let mut st_gb = db.prepare("SELECT a.k, COUNT(*) FROM a JOIN b ON a.id = b.aid WHERE a.id >= ?1 GROUP BY a.k HAVING COUNT(*) >= ?2 ORDER BY a.k")?;
        assert!(matches!(st_gb.plan.body, PreparedBody::Join(_)));
        let rg = 'try_13: {
            let r1 = match jc_run_all(db, &mut st_gb, &[OwnedVal::Int(1), OwnedVal::Int(6)]) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            assert!(
                r1.len() == 1
                    && jc_val_eq(&r1[0][0], &OwnedVal::Int(4))
                    && jc_val_eq(&r1[0][1], &OwnedVal::Int(6))
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_gb, &[OwnedVal::Int(1000), OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                })
                .len() as u64,
                0
            );
            Ok(())
        };
        checked_finish(st_gb, db)?;
        if let Err(e) = rg {
            return Err(e.into());
        }
        // Scalar COUNT(*) with empty outer still returns 1 row of 0; LIMIT 0 returns 0 rows.
        let mut st_cnt =
            db.prepare("SELECT COUNT(*) FROM a JOIN b ON a.id = b.aid WHERE a.id = ?1 LIMIT ?2")?;
        let rcnt = 'try_14: {
            let r1 = match jc_run_all(db, &mut st_cnt, &[OwnedVal::Int(4), OwnedVal::Int(5)]) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(r1.len() == 1 && jc_val_eq(&r1[0][0], &OwnedVal::Int(2)));
            let r2 = match jc_run_all(db, &mut st_cnt, &[OwnedVal::Null, OwnedVal::Int(5)]) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(r2.len() == 1 && jc_val_eq(&r2[0][0], &OwnedVal::Int(0)));
            assert_eq!(
                (match jc_run_all(db, &mut st_cnt, &[OwnedVal::Int(4), OwnedVal::Int(0)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                })
                .len() as u64,
                0
            );
            Ok(())
        };
        checked_finish(st_cnt, db)?;
        if let Err(e) = rcnt {
            return Err(e.into());
        }
        // WITHOUT ROWID join with USING and self-join
        let _ = db.exec("CREATE TABLE wr1(k TEXT PRIMARY KEY, v INT) WITHOUT ROWID; CREATE TABLE wr2(k TEXT PRIMARY KEY, w INT) WITHOUT ROWID;")?;
        let mut iwr1 = Str::lit("INSERT INTO wr1 VALUES");
        let mut iwr2 = Str::lit("INSERT INTO wr2 VALUES");
        for i in 1..81u64 {
            if i > 1 {
                iwr1.push_str(",");
                iwr2.push_str(",");
            }
            iwr1.push_str(&Str::from(format!("('k{i}',{i})")));
            iwr2.push_str(&Str::from(format!("('k{i}',{})", i * 3)));
        }
        let _ = db.exec(&iwr1)?;
        let _ = db.exec(&iwr2)?;
        let mut st_wr =
            db.prepare("SELECT k, wr1.v, wr2.w FROM wr1 JOIN wr2 USING (k) WHERE k = ?1")?;
        assert!(matches!(st_wr.plan.body, PreparedBody::Join(_)));
        let rwr = 'try_15: {
            let r1 = match jc_run_all(db, &mut st_wr, &[OwnedVal::Text(own_bytes(b"k12"))]) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            assert!(
                r1.len() == 1
                    && jc_val_eq(&r1[0][1], &OwnedVal::Int(12))
                    && jc_val_eq(&r1[0][2], &OwnedVal::Int(36))
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_wr, &[OwnedVal::Null]) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                })
                .len() as u64,
                0
            );
            let r2 = match jc_run_all(db, &mut st_wr, &[OwnedVal::Text(own_bytes(b"k80"))]) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            assert!(r2.len() == 1 && jc_val_eq(&r2[0][2], &OwnedVal::Int(240)));
            Ok(())
        };
        checked_finish(st_wr, db)?;
        if let Err(e) = rwr {
            return Err(e.into());
        }
        let mut st_self =
            db.prepare("SELECT x.id, y.id FROM a x JOIN a y ON x.k = y.id WHERE x.id = ?1")?;
        assert!(matches!(st_self.plan.body, PreparedBody::Join(_)));
        let rsf = 'try_16: {
            let r1 = match jc_run_all(db, &mut st_self, &[OwnedVal::Int(25)]) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            assert!(
                r1.len() == 1
                    && jc_val_eq(&r1[0][0], &OwnedVal::Int(25))
                    && jc_val_eq(&r1[0][1], &OwnedVal::Int(5))
                    && jc_has_cached_steps(&st_self)
            );
            assert_eq!(
                (match jc_run_all(db, &mut st_self, &[OwnedVal::Int(20)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                })
                .len() as u64,
                0
            );
            Ok(())
        };
        checked_finish(st_self, db)?;
        if let Err(e) = rsf {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn cached_join_plan_ddl_invalidation_dml_empty_non_empty_rollback_vacuum_error_recovery_interleaving()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE x(id INTEGER PRIMARY KEY, v INT); CREATE TABLE y(id INTEGER PRIMARY KEY, xid INT, w INT);")?;
        let mut st_dml =
            db.prepare("SELECT x.id, y.w FROM x JOIN y ON x.id = y.xid WHERE x.id = ?1")?;
        assert!(matches!(st_dml.plan.body, PreparedBody::Join(_)));
        let rd = 'try_17: {
            assert_eq!(
                (match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                })
                .len() as u64,
                0
            );
            assert!(!jc_has_cached_steps(&st_dml));
            let _ = match db.exec("INSERT INTO x VALUES(1,10); INSERT INTO y VALUES(1,1,100);") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            let r1 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(1)]) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(r1.len() == 1 && jc_val_eq(&r1[0][1], &OwnedVal::Int(100)));
            let _ = match db.exec("UPDATE y SET w = 200 WHERE xid = 1;") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            let r2 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(1)]) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(r2.len() == 1 && jc_val_eq(&r2[0][1], &OwnedVal::Int(200)));
            let _ = match db.exec("DELETE FROM y;") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert_eq!(
                (match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                })
                .len() as u64,
                0
            );
            let _ = match db.exec("DELETE FROM x;") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert_eq!(
                (match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                })
                .len() as u64,
                0
            );
            let mut ix = Str::lit("INSERT INTO x VALUES");
            let mut iy = Str::lit("INSERT INTO y VALUES");
            for i in 1..81u64 {
                if i > 1 {
                    ix.push_str(",");
                    iy.push_str(",");
                }
                ix.push_str(&Str::from(format!("({i},{i})")));
                iy.push_str(&Str::from(format!("({i},{i},{})", i * 5)));
            }
            let _ = match db.exec(&ix) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            let _ = match db.exec(&iy) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            let _ = match db.exec("CREATE INDEX idx_y_xid ON y(xid);") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            let r3 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(40)]) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(
                r3.len() == 1
                    && jc_val_eq(&r3[0][1], &OwnedVal::Int(200))
                    && jc_has_cached_steps(&st_dml)
            );
            let _ = match db.exec("DROP INDEX idx_y_xid;") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            let r4 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(40)]) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(r4.len() == 1 && jc_val_eq(&r4[0][1], &OwnedVal::Int(200)));
            let _ = match db.exec("CREATE INDEX idx_y_xid ON y(xid);") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            let _ = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(40)]) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(jc_has_cached_steps(&st_dml));
            let _ = match db.exec("VACUUM;") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            let r4b = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(40)]) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert!(r4b.len() == 1 && jc_val_eq(&r4b[0][1], &OwnedVal::Int(200)));
            let _ = match db.exec("DELETE FROM x; DELETE FROM y;") {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            assert_eq!(
                (match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(40)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                })
                .len() as u64,
                0
            );
            Ok(())
        };
        checked_finish(st_dml, db)?;
        if let Err(e) = rd {
            return Err(e.into());
        }
        // SELECT * after ALTER TABLE ADD COLUMN, DROP/CREATE, ROLLBACK, SAVEPOINT rollback
        let _ = db.exec("INSERT INTO x VALUES(1,10); INSERT INTO y VALUES(1,1,99);")?;
        let mut st_star = db.prepare("SELECT * FROM x JOIN y ON x.id = y.xid")?;
        assert_eq!(st_star.column_count(), 5);
        let rs = 'try_18: {
            let r1 = match jc_run_all(db, &mut st_star, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(r1.len() == 1 && r1[0].len() == 5);
            let _ = match db.exec("ALTER TABLE x ADD COLUMN z INT DEFAULT 77;") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            let r2 = match jc_run_all(db, &mut st_star, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert_eq!(st_star.column_count(), 6);
            assert!(mu_bytes(
                match st_star.column_name(2) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                },
                b"z"
            ));
            assert!(r2.len() == 1 && r2[0].len() == 6 && jc_val_eq(&r2[0][2], &OwnedVal::Int(77)));
            let _ = match db
                .exec("DROP TABLE y; CREATE TABLE y(w INT, xid INT); INSERT INTO y VALUES(555, 1);")
            {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            let r3 = match jc_run_all(db, &mut st_star, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert_eq!(st_star.column_count(), 5);
            assert!(r3.len() == 1 && jc_val_eq(&r3[0][3], &OwnedVal::Int(555)));
            let _ = match db.exec("BEGIN; CREATE INDEX idx_yx ON y(xid);") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert_eq!(
                (match jc_run_all(db, &mut st_star, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                })
                .len() as u64,
                1
            );
            let _ = match db.exec("ROLLBACK;") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            let r5 = match jc_run_all(db, &mut st_star, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(r5.len() == 1 && jc_val_eq(&r5[0][3], &OwnedVal::Int(555)));
            let _ = match db.exec("SAVEPOINT sp1; ALTER TABLE x ADD COLUMN q INT DEFAULT 11;") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert_eq!(
                (match jc_run_all(db, &mut st_star, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                })[0]
                    .len() as u64,
                6
            );
            let _ = match db.exec("ROLLBACK TO sp1; RELEASE sp1;") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert_eq!(
                (match jc_run_all(db, &mut st_star, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                })[0]
                    .len() as u64,
                5
            );
            Ok(())
        };
        checked_finish(st_star, db)?;
        if let Err(e) = rs {
            return Err(e.into());
        }
        // Mid-query error recovery (abs(i64::MIN)) and early reset
        let _ = db.exec("CREATE TABLE e1(id INTEGER PRIMARY KEY, v INT); CREATE TABLE e2(id INTEGER PRIMARY KEY, e1id INT);")?;
        let _ = db.exec("INSERT INTO e1 VALUES(1, 5), (2, -9223372036854775808), (3, 9); INSERT INTO e2 VALUES(1,1),(2,2),(3,3),(4,1);")?;
        let mut st_err = db.prepare(
            "SELECT e1.id, abs(e1.v) FROM e1 JOIN e2 ON e1.id = e2.e1id WHERE e1.id = ?1",
        )?;
        let re = 'try_19: {
            match st_err.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            let bad = st_err.step(db);
            assert!(matches!(bad, Err(_)));
            let _ = st_err.reset(db);
            let r_ok = match jc_run_all(db, &mut st_err, &[OwnedVal::Int(3)]) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            assert!(r_ok.len() == 1 && jc_val_eq(&r_ok[0][1], &OwnedVal::Int(9)));
            match st_err.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            match st_err.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            assert!(
                (match st_err.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match test_integer(&st_err, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                },
                5
            );
            match st_err.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            assert_eq!(
                (match jc_run_all(db, &mut st_err, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                })
                .len() as u64,
                2
            );
            Ok(())
        };
        checked_finish(st_err, db)?;
        if let Err(e) = re {
            return Err(e.into());
        }
        // Interleaved two prepared statements over the same tables
        let mut s1 = db.prepare("SELECT e1.id, e2.id FROM e1 JOIN e2 ON e1.id = e2.e1id WHERE e1.id = ?1 ORDER BY e2.id")?;
        let s2_res = db.prepare("SELECT e1.id, e2.id FROM e1 JOIN e2 ON e1.id = e2.e1id WHERE e1.id = ?1 ORDER BY e2.id");
        match s2_res {
            Err(e) => {
                checked_finish(s1, db)?;
                return Err(e.into());
            }
            Ok(mut s2) => {
                let ri = 'try_20: {
                    match s1.bind(1, &OwnedVal::Int(1)) {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    };
                    match s2.bind(1, &OwnedVal::Int(3)) {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    };
                    assert!(
                        (match s1.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_20 Err(e),
                        }) == StepResult::Row
                            && (match test_integer(&s1, 1) {
                                Ok(v) => v,
                                Err(e) => break 'try_20 Err(e),
                            }) == 1
                    );
                    assert!(
                        (match s2.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_20 Err(e),
                        }) == StepResult::Row
                            && (match test_integer(&s2, 1) {
                                Ok(v) => v,
                                Err(e) => break 'try_20 Err(e),
                            }) == 3
                    );
                    assert!(
                        (match s1.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_20 Err(e),
                        }) == StepResult::Row
                            && (match test_integer(&s1, 1) {
                                Ok(v) => v,
                                Err(e) => break 'try_20 Err(e),
                            }) == 4
                    );
                    assert!(
                        (match s2.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_20 Err(e),
                        }) == StepResult::Done
                    );
                    assert!(
                        (match s1.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_20 Err(e),
                        }) == StepResult::Done
                    );
                    Ok(())
                };
                let f1 = checked_finish(s1, db);
                checked_finish(s2, db)?;
                if let Err(e) = f1 {
                    return Err(e.into());
                }
                if let Err(e) = ri {
                    return Err(e.into());
                }
            }
        }
        // PRAGMA bsqlite_fast_paths = OFF falls back to .Data cleanly
        let mut sf =
            db.prepare("SELECT e1.id, e2.id FROM e1 JOIN e2 ON e1.id = e2.e1id WHERE e1.id = ?1")?;
        assert!(matches!(sf.plan.body, PreparedBody::Join(_)));
        let rf = 'try_21: {
            let _ = match db.exec("PRAGMA bsqlite_fast_paths = 0;") {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            let r = match jc_run_all(db, &mut sf, &[OwnedVal::Int(3)]) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(r.len() == 1 && !matches!(sf.plan.body, PreparedBody::Join(_)));
            let _ = match db.exec("PRAGMA bsqlite_fast_paths = 1;") {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            let r2 = match jc_run_all(db, &mut sf, &[OwnedVal::Int(3)]) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            assert!(r2.len() == 1 && matches!(sf.plan.body, PreparedBody::Join(_)));
            Ok(())
        };
        checked_finish(sf, db)?;
        if let Err(e) = rf {
            return Err(e.into());
        }
        // Non-integer LIMIT fails at step and leaves cached join plan usable afterward
        let mut sl = db.prepare(
            "SELECT e1.id, e2.id FROM e1 JOIN e2 ON e1.id = e2.e1id ORDER BY e1.id, e2.id LIMIT ?1",
        )?;
        let rlim = 'try_22: {
            match sl.bind(1, &OwnedVal::Text(own_bytes(b"not_an_int"))) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            assert!(matches!(sl.step(db), Err(_)));
            let _ = sl.reset(db);
            assert_eq!(
                (match jc_run_all(db, &mut sl, &[OwnedVal::Int(2)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                })
                .len() as u64,
                2
            );
            Ok(())
        };
        checked_finish(sl, db)?;
        if let Err(e) = rlim {
            return Err(e.into());
        }
        // External writer DDL commit bumps schema cookie and invalidates cached join plan
        {
            let w = Database::open_writer("/wdb", "/")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA journal_mode=WAL; CREATE TABLE a(id INTEGER PRIMARY KEY, v INT); CREATE TABLE b(id INTEGER PRIMARY KEY, aid INT, w INT);")?;
            let mut ia = Str::lit("INSERT INTO a VALUES");
            let mut ib = Str::lit("INSERT INTO b VALUES");
            for i in 1..71u64 {
                if i > 1 {
                    ia.push_str(",");
                    ib.push_str(",");
                }
                ia.push_str(&Str::from(format!("({i},{i})")));
                ib.push_str(&Str::from(format!("({i},{i},{})", i * 2)));
            }
            let _ = w.exec(&ia)?;
            let _ = w.exec(&ib)?;
            let _ = w.exec("CREATE INDEX idx_wb ON b(aid);")?;
        }
        let rdb = Database::open("/wdb")?;
        let mut rdb_scope = Scoped::new(rdb, Database::close);
        let rdb = &mut *rdb_scope;
        let mut rst = rdb.prepare("SELECT * FROM a JOIN b ON a.id = b.aid WHERE a.id = ?1")?;
        assert!(matches!(rst.plan.body, PreparedBody::Join(_)));
        let rw_res = 'try_23: {
            let r1 = match jc_run_all(rdb, &mut rst, &[OwnedVal::Int(10)]) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            assert!(r1.len() == 1 && r1[0].len() == 5 && jc_has_cached_steps(&rst));
            match rst.reset(rdb) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            {
                let w2 = match Database::open_writer("/wdb", "/") {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                let mut w2_scope = Scoped::new(w2, Database::close);
                let w2 = &mut *w2_scope;
                let _ = match w2
                    .exec("DROP INDEX idx_wb; ALTER TABLE a ADD COLUMN extra INT DEFAULT 42;")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
            }
            let r2 = match jc_run_all(rdb, &mut rst, &[OwnedVal::Int(10)]) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            assert!(
                rst.column_count() == 6
                    && r2.len() == 1
                    && r2[0].len() == 6
                    && jc_val_eq(&r2[0][2], &OwnedVal::Int(42))
            );
            Ok(())
        };
        checked_finish(rst, rdb)?;
        if let Err(e) = rw_res {
            return Err(e.into());
        }
        // Unsupported features (TEMP TABLE, ATTACH, ANALYZE) still report Unsupported cleanly
        assert!(matches!(
            prepare_error(db, "CREATE TEMP TABLE tmp_t(a INT)"),
            Some(Error::Unsupported)
        ));
        assert!(matches!(
            prepare_error(db, "ATTACH 'other.db' AS other"),
            Some(Error::Unsupported)
        ));
        assert!(matches!(
            prepare_error(db, "ANALYZE"),
            Some(Error::Unsupported)
        ));
        Ok(())
    }
}

pub fn jc_rows_eq(a: &[Vec<OwnedVal>], b: &[Vec<OwnedVal>]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if a[i as usize].len() != b[i as usize].len() {
            return false;
        }
        for c in 0..a[i as usize].len() as u64 {
            if !jc_val_eq(&a[i as usize][c as usize], &b[i as usize][c as usize]) {
                return false;
            }
        }
    }
    true
}

pub fn jc_run_once_slow(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
) -> Result<Vec<Vec<OwnedVal>>, Error> {
    let mut st = db.prepare(sql)?;
    let is_join = matches!(st.plan.body, PreparedBody::Join(_));
    let mut out: Vec<Vec<OwnedVal>> = Vec::new();
    let r = 'try_24: {
        out = match jc_run_all(db, &mut st, params) {
            Ok(v) => v,
            Err(e) => break 'try_24 Err(e),
        };
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = r {
        return Err(e);
    }
    assert!(!is_join);
    Ok(out)
}

#[test]
fn cached_join_plan_indexed_by_rejects_as_unsupported_and_not_indexed_matches_uncached()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/hintdb", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE t1(id INTEGER PRIMARY KEY, k INT, v TEXT); CREATE TABLE t2(id INTEGER PRIMARY KEY, k INT, v TEXT);")?;
            let mut i1 = Str::lit("INSERT INTO t1 VALUES");
            let mut i2 = Str::lit("INSERT INTO t2 VALUES");
            for i in 1..81u64 {
                if i > 1 {
                    i1.push_str(",");
                    i2.push_str(",");
                }
                let k1 = if i % 10 == 0 {
                    Str::lit("NULL")
                } else {
                    Str::from(format!("{}", i % 25))
                };
                let k2 = if i % 15 == 0 {
                    Str::lit("NULL")
                } else {
                    Str::from(format!("{}", i % 25))
                };
                i1.push_str(&Str::from(format!("({i},{k1},'a{i}')")));
                i2.push_str(&Str::from(format!("({i},{k2},'b{i}')")));
            }
            let _ = w.exec(&i1)?;
            let _ = w.exec(&i2)?;
            let _ = w.exec("CREATE INDEX idx_t1_k ON t1(k); CREATE INDEX idx_t2_k ON t2(k);")?;
        }
        {
            let db = Database::open_writer("/hintdb", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            // INDEXED BY on any join source must fail with Error.Unsupported under both fast_paths settings.
            for &fp in ["1", "0"].iter() {
                let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp};")))?;
                assert!(matches!(
                    prepare_error(
                        db,
                        "SELECT t1.id, t2.v FROM t1 INDEXED BY idx_t1_k JOIN t2 ON t1.k = t2.k"
                    ),
                    Some(Error::Unsupported)
                ));
                assert!(matches!(
                    prepare_error(
                        db,
                        "SELECT t1.id, t2.v FROM t1 INDEXED BY no_such_idx JOIN t2 ON t1.k = t2.k"
                    ),
                    Some(Error::Unsupported)
                ));
                assert!(matches!(
                    prepare_error(
                        db,
                        "SELECT t1.id, t2.v FROM t1 JOIN t2 INDEXED BY idx_t2_k ON t1.k = t2.k"
                    ),
                    Some(Error::Unsupported)
                ));
                assert!(matches!(
                    prepare_error(
                        db,
                        "SELECT t1.id, t2.v FROM t1 INDEXED BY idx_t1_k JOIN t2 ON t1.k = t2.k WHERE t1.k = ?1"
                    ),
                    Some(Error::Unsupported)
                ));
                assert!(matches!(
                    prepare_error(
                        db,
                        "SELECT t1.id, t2.v FROM t1 JOIN t2 INDEXED BY no_such_idx ON t1.k = t2.k WHERE t1.k = ?1"
                    ),
                    Some(Error::Unsupported)
                ));
                assert!(matches!(
                    prepare_error(
                        db,
                        "SELECT t1.id FROM t1 JOIN t2 ON t1.k = t2.k JOIN t1 AS t3 INDEXED BY idx_t1_k ON t2.k = t3.k"
                    ),
                    Some(Error::Unsupported)
                ));
            }
            // NOT INDEXED stays supported and matches fast_paths = 0 across repeated binds.
            let queries = [
                "SELECT t1.id, t2.id, t2.v FROM t1 NOT INDEXED JOIN t2 ON t1.k = t2.k WHERE t1.k = ?1 ORDER BY t1.id, t2.id",
                "SELECT t1.id, t2.id, t2.v FROM t1 JOIN t2 NOT INDEXED ON t1.k = t2.k WHERE t1.k = ?1 ORDER BY t1.id, t2.id",
                "SELECT t1.id, t2.id, t2.v FROM t1 NOT INDEXED JOIN t2 NOT INDEXED ON t1.k = t2.k WHERE t1.k = ?1 ORDER BY t1.id, t2.id",
                "SELECT t1.id, t2.id, t2.v FROM t1 NOT INDEXED JOIN t2 ON t1.k = t2.id WHERE t1.k = ?1 ORDER BY t1.id, t2.id",
            ];
            for &sql in queries.iter() {
                let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
                let mut st_fast = db.prepare(sql)?;
                let is_join = matches!(st_fast.plan.body, PreparedBody::Join(_));
                let mut f_hit1: Vec<Vec<OwnedVal>> = Vec::new();
                let mut f_null: Vec<Vec<OwnedVal>> = Vec::new();
                let mut f_miss: Vec<Vec<OwnedVal>> = Vec::new();
                let mut f_hit2: Vec<Vec<OwnedVal>> = Vec::new();
                let rf = 'try_25: {
                    f_hit1 = match jc_run_all(db, &mut st_fast, &[OwnedVal::Int(7)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    };
                    f_null = match jc_run_all(db, &mut st_fast, &[OwnedVal::Null]) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    };
                    f_miss = match jc_run_all(db, &mut st_fast, &[OwnedVal::Int(999)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    };
                    f_hit2 = match jc_run_all(db, &mut st_fast, &[OwnedVal::Int(13)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_25 Err(e),
                    };
                    Ok(())
                };
                checked_finish(st_fast, db)?;
                if let Err(e) = rf {
                    return Err(e.into());
                }
                assert!(
                    is_join
                        && !f_hit1.is_empty()
                        && f_null.is_empty()
                        && f_miss.is_empty()
                        && !f_hit2.is_empty()
                );
                let _ = db.exec("PRAGMA bsqlite_fast_paths = 0;")?;
                let s_hit1 = jc_run_once_slow(db, sql, &[OwnedVal::Int(7)])?;
                let s_null = jc_run_once_slow(db, sql, &[OwnedVal::Null])?;
                let s_miss = jc_run_once_slow(db, sql, &[OwnedVal::Int(999)])?;
                let s_hit2 = jc_run_once_slow(db, sql, &[OwnedVal::Int(13)])?;
                assert!(jc_rows_eq(&f_hit1, &s_hit1));
                assert!(jc_rows_eq(&f_null, &s_null));
                assert!(jc_rows_eq(&f_miss, &s_miss));
                assert!(jc_rows_eq(&f_hit2, &s_hit2));
            }
            let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
            Ok(())
        }
    }
}

pub fn jc_check_vs_slow(
    db: &mut Database,
    sql: &str,
    st: &mut Statement,
    cases: &[Vec<OwnedVal>],
) -> Result<(), Error> {
    let mut fast_out = Vec::with_capacity(cases.len());
    for ci in 0..cases.len() as u64 {
        let rows = jc_run_all(db, st, &cases[ci as usize])?;
        fast_out.push(rows);
    }
    st.reset(db)?;
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 0;")?;
    for ci in 0..cases.len() as u64 {
        let slow = jc_run_once_slow(db, sql, &cases[ci as usize])?;
        assert!(jc_rows_eq(&fast_out[ci as usize], &slow));
    }
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
    Ok(())
}

#[test]
fn cached_join_plan_selectivity_inner_params_virtual_abs_overflow_resource_limit_null_switch()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. Virtual column abs(i64::MIN) overflow counterexample (both parameter orders) + inner NULL switch.
        {
            let w = Database::open_writer("/sel1", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, x INT);")?;
            let mut ins = Str::lit("INSERT INTO t VALUES");
            for i in 1..65u64 {
                if i > 1 {
                    ins.push_str(",");
                }
                let xv = if i == 2 { "-9223372036854775808" } else { "1" };
                ins.push_str(&Str::from(format!("({i},{xv})")));
            }
            let _ = w.exec(&ins)?;
            let _ = w.exec("ALTER TABLE t ADD COLUMN g INT AS (abs(x)) VIRTUAL;")?;
        }
        {
            let db = Database::open_writer("/sel1", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let sql_virt = "SELECT b.g FROM t a JOIN t b ON a.id=b.id WHERE a.id BETWEEN 1 AND ?1 AND b.id BETWEEN 1 AND ?2";
            let mut st1 = db.prepare(sql_virt)?;
            let r1 = 'try_26: {
                let a = match jc_run_all(db, &mut st1, &[OwnedVal::Int(1), OwnedVal::Int(64)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                };
                assert!(a.len() == 1 && jc_val_eq(&a[0][0], &OwnedVal::Int(1)));
                assert!(!jc_has_cached_steps(&st1));
                let b = match jc_run_all(db, &mut st1, &[OwnedVal::Int(2), OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                };
                assert!(b.len() == 1 && jc_val_eq(&b[0][0], &OwnedVal::Int(1)));
                match st1.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                }
                Ok(())
            };
            checked_finish(st1, db)?;
            if let Err(e) = r1 {
                return Err(e.into());
            }
            let mut st2 = db.prepare(sql_virt)?;
            let r2 = 'try_27: {
                let a = match jc_run_all(db, &mut st2, &[OwnedVal::Int(2), OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                };
                assert!(a.len() == 1 && jc_val_eq(&a[0][0], &OwnedVal::Int(1)));
                let b = match jc_run_all(db, &mut st2, &[OwnedVal::Int(1), OwnedVal::Int(64)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                };
                assert!(b.len() == 1 && jc_val_eq(&b[0][0], &OwnedVal::Int(1)));
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(1), OwnedVal::Int(64)],
                    vec![OwnedVal::Int(2), OwnedVal::Int(1)],
                ];
                match jc_check_vs_slow(db, sql_virt, &mut st2, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                }
                Ok(())
            };
            checked_finish(st2, db)?;
            if let Err(e) = r2 {
                return Err(e.into());
            }
            // Inner NULL / empty switch must not touch virtual abs(i64::MIN) on a.id = 2.
            let sql_null = "SELECT a.g FROM t a JOIN t b ON a.id=b.id WHERE a.id BETWEEN 1 AND ?1 AND b.id = ?2";
            let mut stn = db.prepare(sql_null)?;
            let rn = 'try_28: {
                let a = match jc_run_all(db, &mut stn, &[OwnedVal::Int(1), OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                assert!(a.len() == 1 && jc_val_eq(&a[0][0], &OwnedVal::Int(1)));
                assert!(!jc_has_cached_steps(&stn));
                let b = match jc_run_all(db, &mut stn, &[OwnedVal::Int(2), OwnedVal::Null]) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                assert_eq!(b.len() as u64, 0);
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(1), OwnedVal::Int(1)],
                    vec![OwnedVal::Int(2), OwnedVal::Null],
                    vec![OwnedVal::Null, OwnedVal::Int(2)],
                ];
                match jc_check_vs_slow(db, sql_null, &mut stn, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                }
                Ok(())
            };
            checked_finish(stn, db)?;
            if let Err(e) = rn {
                return Err(e.into());
            }
        }
        // 2. Resource-limit counterexample (5001 rows, all k = 1, INDEX tk(k)) + outer range widening with literal inner.
        {
            let w = Database::open_writer("/sel2", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, k INT);")?;
            let _ = w.exec("BEGIN;")?;
            let mut base: u64 = 1;
            while base <= 5001 {
                let end = (base + 500).min(5002);
                let mut ins = Str::lit("INSERT INTO t VALUES");
                for i in base..end {
                    if i > base {
                        ins.push_str(",");
                    }
                    ins.push_str(&Str::from(format!("({i},1)")));
                }
                let _ = w.exec(&ins)?;
                base = end;
            }
            let _ = w.exec("CREATE INDEX tk ON t(k); COMMIT;")?;
        }
        {
            let db = Database::open_writer("/sel2", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let sql_rl = "SELECT count(*) FROM t a JOIN t b ON a.k=b.k WHERE a.id BETWEEN 1 AND ?1 AND b.id BETWEEN 1 AND ?2";
            let mut st_rl = db.prepare(sql_rl)?;
            let rrl = 'try_29: {
                let a = match jc_run_all(db, &mut st_rl, &[OwnedVal::Int(1), OwnedVal::Int(5001)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_29 Err(e),
                };
                assert!(a.len() == 1 && jc_val_eq(&a[0][0], &OwnedVal::Int(5001)));
                assert!(!jc_has_cached_steps(&st_rl));
                let b = match jc_run_all(db, &mut st_rl, &[OwnedVal::Int(5001), OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_29 Err(e),
                };
                assert!(b.len() == 1 && jc_val_eq(&b[0][0], &OwnedVal::Int(5001)));
                match st_rl.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_29 Err(e),
                }
                Ok(())
            };
            checked_finish(st_rl, db)?;
            if let Err(e) = rrl {
                return Err(e.into());
            }
            let mut st_rl2 = db.prepare(sql_rl)?;
            let rrl2 = 'try_30: {
                let a = match jc_run_all(db, &mut st_rl2, &[OwnedVal::Int(5001), OwnedVal::Int(1)])
                {
                    Ok(v) => v,
                    Err(e) => break 'try_30 Err(e),
                };
                assert!(a.len() == 1 && jc_val_eq(&a[0][0], &OwnedVal::Int(5001)));
                let b = match jc_run_all(db, &mut st_rl2, &[OwnedVal::Int(1), OwnedVal::Int(5001)])
                {
                    Ok(v) => v,
                    Err(e) => break 'try_30 Err(e),
                };
                assert!(b.len() == 1 && jc_val_eq(&b[0][0], &OwnedVal::Int(5001)));
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(1), OwnedVal::Int(5001)],
                    vec![OwnedVal::Int(5001), OwnedVal::Int(1)],
                ];
                match jc_check_vs_slow(db, sql_rl, &mut st_rl2, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_30 Err(e),
                }
                Ok(())
            };
            checked_finish(st_rl2, db)?;
            if let Err(e) = rrl2 {
                return Err(e.into());
            }
            // Outer range widening with literal inner filter: (1) -> (5001) and (5001) -> (1).
            let sql_w1 = "SELECT count(*) FROM t a JOIN t b ON a.k=b.k WHERE a.id BETWEEN 1 AND ?1 AND b.id = 1";
            let mut st_w1 = db.prepare(sql_w1)?;
            let rw1 = 'try_31: {
                let a = match jc_run_all(db, &mut st_w1, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert!(a.len() == 1 && jc_val_eq(&a[0][0], &OwnedVal::Int(1)));
                let b = match jc_run_all(db, &mut st_w1, &[OwnedVal::Int(5001)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                };
                assert!(b.len() == 1 && jc_val_eq(&b[0][0], &OwnedVal::Int(5001)));
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(1)],
                    vec![OwnedVal::Int(5001)],
                    vec![OwnedVal::Int(1)],
                ];
                match jc_check_vs_slow(db, sql_w1, &mut st_w1, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_31 Err(e),
                }
                Ok(())
            };
            checked_finish(st_w1, db)?;
            if let Err(e) = rw1 {
                return Err(e.into());
            }
            let mut st_w2 = db.prepare(sql_w1)?;
            let rw2 = 'try_32: {
                let a = match jc_run_all(db, &mut st_w2, &[OwnedVal::Int(5001)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                assert!(a.len() == 1 && jc_val_eq(&a[0][0], &OwnedVal::Int(5001)));
                let b = match jc_run_all(db, &mut st_w2, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
                assert!(b.len() == 1 && jc_val_eq(&b[0][0], &OwnedVal::Int(1)));
                let cases: Vec<Vec<OwnedVal>> =
                    vec![vec![OwnedVal::Int(5001)], vec![OwnedVal::Int(1)]];
                match jc_check_vs_slow(db, sql_w1, &mut st_w2, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                }
                Ok(())
            };
            checked_finish(st_w2, db)?;
            if let Err(e) = rw2 {
                return Err(e.into());
            };
            Ok(())
        }
    }
}

#[test]
fn cached_join_plan_type_switches_multi_index_left_on_param_limit_offset_dml_invalidation()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/sel3", "/")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("PRAGMA journal_mode=WAL; CREATE TABLE m(id INTEGER PRIMARY KEY, x INT, y INT, u INT UNIQUE, v INT); CREATE TABLE r(id INTEGER PRIMARY KEY, mid INT, tag INT);")?;
            let mut im = Str::lit("INSERT INTO m VALUES");
            let mut ir = Str::lit("INSERT INTO r VALUES");
            for i in 1..121u64 {
                if i > 1 {
                    im.push_str(",");
                    ir.push_str(",");
                }
                let xv: u64 = ((i * 7) % 120) + 1;
                let yv: u64 = ((i * 13) % 120) + 1;
                im.push_str(&Str::from(format!("({i},{xv},{yv},{},{i})", i * 2)));
                ir.push_str(&Str::from(format!("({i},{i},{})", i * 3)));
            }
            let _ = w.exec(&im)?;
            let _ = w.exec(&ir)?;
            let _ = w.exec("CREATE INDEX idx_mx ON m(x); CREATE INDEX idx_my ON m(y); CREATE INDEX idx_rmid ON r(mid);")?;
        }
        {
            let db = Database::open_writer("/sel3", "/")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            // Type switches on IPK and unique secondary index (INT -> TEXT -> REAL -> BLOB -> NULL -> INT).
            let sql_ipk =
                "SELECT m.id, r.tag FROM m JOIN r ON m.id = r.id WHERE m.id = ?1 ORDER BY m.id";
            let mut st_ipk = db.prepare(sql_ipk)?;
            let ri = 'try_33: {
                let first = match jc_run_all(db, &mut st_ipk, &[OwnedVal::Int(10)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_33 Err(e),
                };
                assert!(first.len() == 1 && jc_has_cached_steps(&st_ipk));
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(10)],
                    vec![OwnedVal::Text(own_bytes(b"10"))],
                    vec![OwnedVal::Text(own_bytes(b"notnum"))],
                    vec![OwnedVal::Real(10.0)],
                    vec![OwnedVal::Real(10.5)],
                    vec![OwnedVal::Blob(own_bytes(b"10"))],
                    vec![OwnedVal::Null],
                    vec![OwnedVal::Int(11)],
                ];
                match jc_check_vs_slow(db, sql_ipk, &mut st_ipk, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_33 Err(e),
                }
                Ok(())
            };
            checked_finish(st_ipk, db)?;
            if let Err(e) = ri {
                return Err(e.into());
            }
            let sql_uniq =
                "SELECT m.id, r.tag FROM m JOIN r ON m.id = r.id WHERE m.u = ?1 ORDER BY m.id";
            let mut st_uniq = db.prepare(sql_uniq)?;
            let ru = 'try_34: {
                let first = match jc_run_all(db, &mut st_uniq, &[OwnedVal::Int(20)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_34 Err(e),
                };
                assert!(first.len() == 1 && jc_has_cached_steps(&st_uniq));
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(20)],
                    vec![OwnedVal::Text(own_bytes(b"20"))],
                    vec![OwnedVal::Text(own_bytes(b"abc"))],
                    vec![OwnedVal::Real(20.0)],
                    vec![OwnedVal::Real(20.25)],
                    vec![OwnedVal::Blob(own_bytes(b"x"))],
                    vec![OwnedVal::Null],
                    vec![OwnedVal::Int(22)],
                ];
                match jc_check_vs_slow(db, sql_uniq, &mut st_uniq, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_34 Err(e),
                }
                Ok(())
            };
            checked_finish(st_uniq, db)?;
            if let Err(e) = ru {
                return Err(e.into());
            }
            // Multi-index table: flip access_score between idx_mx and idx_my so outer_index_root changes
            // (closed range 44 vs open range 19 when a BETWEEN bound turns NULL, plus closed vs open/none).
            let sql_mi = "SELECT m.id, r.tag FROM m JOIN r ON m.id = r.id WHERE m.x BETWEEN 1 AND ?1 AND m.y BETWEEN 1 AND ?2 ORDER BY m.id";
            let mut root_mx: u32 = 0;
            let mut root_my: u32 = 0;
            let mut st_mi = db.prepare(sql_mi)?;
            let rmi = 'try_35: {
                let _ = match jc_run_all(db, &mut st_mi, &[OwnedVal::Int(5), OwnedVal::Int(100)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_35 Err(e),
                };
                root_mx = jc_cached_outer_root(&st_mi);
                assert!(root_mx != 0);
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(5), OwnedVal::Int(100)],
                    vec![OwnedVal::Null, OwnedVal::Int(10)],
                    vec![OwnedVal::Int(100), OwnedVal::Int(5)],
                    vec![OwnedVal::Null, OwnedVal::Null],
                    vec![OwnedVal::Int(10), OwnedVal::Null],
                    vec![OwnedVal::Text(own_bytes(b"10")), OwnedVal::Real(25.5)],
                    vec![OwnedVal::Blob(own_bytes(b"z")), OwnedVal::Int(10)],
                    vec![OwnedVal::Int(5), OwnedVal::Int(100)],
                ];
                match jc_check_vs_slow(db, sql_mi, &mut st_mi, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_35 Err(e),
                }
                Ok(())
            };
            checked_finish(st_mi, db)?;
            if let Err(e) = rmi {
                return Err(e.into());
            }
            let mut st_miy = db.prepare(sql_mi)?;
            let rmiy = 'try_36: {
                let _ = match jc_run_all(db, &mut st_miy, &[OwnedVal::Null, OwnedVal::Int(10)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_36 Err(e),
                };
                root_my = jc_cached_outer_root(&st_miy);
                assert!(root_my != 0 && root_my != root_mx);
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Null, OwnedVal::Int(10)],
                    vec![OwnedVal::Int(5), OwnedVal::Int(100)],
                    vec![OwnedVal::Null, OwnedVal::Null],
                    vec![OwnedVal::Null, OwnedVal::Int(10)],
                ];
                match jc_check_vs_slow(db, sql_mi, &mut st_miy, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_36 Err(e),
                }
                Ok(())
            };
            checked_finish(st_miy, db)?;
            if let Err(e) = rmiy {
                return Err(e.into());
            }
            // FullTable outer with operand declines step caching.
            let sql_ft =
                "SELECT m.id, r.tag FROM m JOIN r ON m.id = r.id WHERE m.v = ?1 ORDER BY m.id";
            let mut st_ft = db.prepare(sql_ft)?;
            let rft = 'try_37: {
                let _ = match jc_run_all(db, &mut st_ft, &[OwnedVal::Int(15)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                };
                assert!(!jc_has_cached_steps(&st_ft));
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(15)],
                    vec![OwnedVal::Null],
                    vec![OwnedVal::Int(30)],
                ];
                match jc_check_vs_slow(db, sql_ft, &mut st_ft, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                }
                Ok(())
            };
            checked_finish(st_ft, db)?;
            if let Err(e) = rft {
                return Err(e.into());
            }
            // LEFT JOIN with parameterized inner ON declines step caching and matches fresh.
            let sql_lo = "SELECT m.id, r.tag FROM m LEFT JOIN r ON m.id = r.mid AND r.tag BETWEEN 1 AND ?2 WHERE m.id BETWEEN 1 AND ?1 ORDER BY m.id, r.tag";
            let mut st_lo = db.prepare(sql_lo)?;
            let rlo = 'try_38: {
                let _ = match jc_run_all(db, &mut st_lo, &[OwnedVal::Int(5), OwnedVal::Int(300)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                };
                assert!(!jc_has_cached_steps(&st_lo));
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(5), OwnedVal::Int(300)],
                    vec![OwnedVal::Int(20), OwnedVal::Int(6)],
                    vec![OwnedVal::Int(5), OwnedVal::Null],
                    vec![OwnedVal::Null, OwnedVal::Int(300)],
                    vec![OwnedVal::Int(3), OwnedVal::Int(9)],
                ];
                match jc_check_vs_slow(db, sql_lo, &mut st_lo, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                }
                Ok(())
            };
            checked_finish(st_lo, db)?;
            if let Err(e) = rlo {
                return Err(e.into());
            }
            // Parameterized LIMIT ?1 OFFSET ?2 switching (1,0), (5000,0), (0,0), (3,2), (-1,0).
            let sql_lim = "SELECT m.id, r.tag FROM m JOIN r ON m.id = r.id WHERE m.id BETWEEN 1 AND 120 LIMIT ?1 OFFSET ?2";
            let mut st_lim = db.prepare(sql_lim)?;
            let rlim = 'try_39: {
                let _ = match jc_run_all(db, &mut st_lim, &[OwnedVal::Int(1), OwnedVal::Int(0)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                };
                assert!(jc_has_cached_steps(&st_lim));
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(1), OwnedVal::Int(0)],
                    vec![OwnedVal::Int(5000), OwnedVal::Int(0)],
                    vec![OwnedVal::Int(0), OwnedVal::Int(0)],
                    vec![OwnedVal::Int(3), OwnedVal::Int(2)],
                    vec![OwnedVal::Int(-1), OwnedVal::Int(0)],
                    vec![OwnedVal::Int(1), OwnedVal::Int(0)],
                ];
                match jc_check_vs_slow(db, sql_lim, &mut st_lim, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_39 Err(e),
                }
                Ok(())
            };
            checked_finish(st_lim, db)?;
            if let Err(e) = rlim {
                return Err(e.into());
            }
            // DML invalidation without DDL: shrink 120 -> 0, grow -> 1, uncommitted txn rollback, external WAL DML, grow -> 5000.
            let sql_dml =
                "SELECT count(*) FROM m JOIN r ON m.id = r.id WHERE m.id BETWEEN 1 AND ?1";
            let mut st_dml = db.prepare(sql_dml)?;
            let rdml = 'try_40: {
                let c0 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(120)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                assert!(
                    c0.len() == 1
                        && jc_val_eq(&c0[0][0], &OwnedVal::Int(120))
                        && jc_has_cached_steps(&st_dml)
                );
                let _ = match db.exec("DELETE FROM m; DELETE FROM r;") {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                let c1 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(120)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                assert!(
                    c1.len() == 1
                        && jc_val_eq(&c1[0][0], &OwnedVal::Int(0))
                        && !jc_has_cached_steps(&st_dml)
                );
                let _ = match db
                    .exec("INSERT INTO m VALUES(1,1,1,2,1); INSERT INTO r VALUES(1,1,3);")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                let c2 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(120)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                assert!(c2.len() == 1 && jc_val_eq(&c2[0][0], &OwnedVal::Int(1)));
                // Uncommitted insert and rollback inside a transaction (p.mutation).
                let _ = match db
                    .exec("BEGIN; INSERT INTO m VALUES(2,2,2,4,2); INSERT INTO r VALUES(2,2,6);")
                {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                let c3 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(120)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                assert!(c3.len() == 1 && jc_val_eq(&c3[0][0], &OwnedVal::Int(2)));
                let _ = match db.exec("ROLLBACK;") {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                let c4 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(120)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                assert!(c4.len() == 1 && jc_val_eq(&c4[0][0], &OwnedVal::Int(1)));
                // Grow to 5000 rows without DDL.
                let _ = match db.exec("BEGIN;") {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                let mut base: u64 = 2;
                while base <= 5000 {
                    let end = (base + 500).min(5001);
                    let mut im = Str::lit("INSERT INTO m VALUES");
                    let mut ir = Str::lit("INSERT INTO r VALUES");
                    for i in base..end {
                        if i > base {
                            im.push_str(",");
                            ir.push_str(",");
                        }
                        im.push_str(&Str::from(format!("({i},{i},{i},{},{i})", i * 2)));
                        ir.push_str(&Str::from(format!("({i},{i},{})", i * 3)));
                    }
                    let _ = match db.exec(&im) {
                        Ok(v) => v,
                        Err(e) => break 'try_40 Err(e),
                    };
                    let _ = match db.exec(&ir) {
                        Ok(v) => v,
                        Err(e) => break 'try_40 Err(e),
                    };
                    base = end;
                }
                let _ = match db.exec("COMMIT;") {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                let c5 = match jc_run_all(db, &mut st_dml, &[OwnedVal::Int(5000)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                assert!(c5.len() == 1 && jc_val_eq(&c5[0][0], &OwnedVal::Int(5000)));
                let cases: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(10)],
                    vec![OwnedVal::Int(5000)],
                    vec![OwnedVal::Int(0)],
                ];
                match jc_check_vs_slow(db, sql_dml, &mut st_dml, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                }
                Ok(())
            };
            checked_finish(st_dml, db)?;
            if let Err(e) = rdml {
                return Err(e.into());
            }
            // External WAL writer DML-only commit (no DDL) invalidates cached steps on separate reader.
            let rdb = Database::open("/sel3")?;
            let mut rdb_scope = Scoped::new(rdb, Database::close);
            let rdb = &mut *rdb_scope;
            let mut rst =
                rdb.prepare("SELECT m.id, r.tag FROM m JOIN r ON m.id = r.id WHERE m.id = ?1")?;
            let rwal = 'try_41: {
                let before = match jc_run_all(rdb, &mut rst, &[OwnedVal::Int(50)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                assert!(
                    before.len() == 1
                        && jc_val_eq(&before[0][1], &OwnedVal::Int(150))
                        && jc_has_cached_steps(&rst)
                );
                match rst.reset(rdb) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                let _ = match db.exec("DELETE FROM r WHERE id = 50;") {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                let after = match jc_run_all(rdb, &mut rst, &[OwnedVal::Int(50)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                assert_eq!(after.len() as u64, 0);
                let other = match jc_run_all(rdb, &mut rst, &[OwnedVal::Int(51)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_41 Err(e),
                };
                assert!(other.len() == 1 && jc_val_eq(&other[0][1], &OwnedVal::Int(153)));
                Ok(())
            };
            checked_finish(rst, rdb)?;
            if let Err(e) = rwal {
                return Err(e.into());
            };
            Ok(())
        }
    }
}

#[test]
fn cached_join_plan_failing_finish_defers_cache_install_warmed_indexed_probe_recovery_and_interleaving()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/sel4", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE a(id INTEGER PRIMARY KEY, k INT); CREATE TABLE b(id INTEGER PRIMARY KEY, x INT); CREATE TABLE c(id INTEGER PRIMARY KEY, ak INT, x INT);")?;
            let mut ia = Str::lit("INSERT INTO a VALUES");
            let mut ib = Str::lit("INSERT INTO b VALUES");
            let mut ic = Str::lit("INSERT INTO c VALUES");
            for i in 1..101u64 {
                if i > 1 {
                    ia.push_str(",");
                    ib.push_str(",");
                    ic.push_str(",");
                }
                let xv = if i == 2 {
                    Str::lit("-9223372036854775808")
                } else {
                    Str::from(format!("{i}"))
                };
                ia.push_str(&Str::from(format!("({i},{i})")));
                ib.push_str(&Str::from(format!("({i},{xv})")));
                ic.push_str(&Str::from(format!("({i},{i},{xv})")));
            }
            let _ = w.exec(&ia)?;
            let _ = w.exec(&ib)?;
            let _ = w.exec(&ic)?;
            let _ = w.exec("CREATE INDEX idx_ak ON a(k); CREATE INDEX idx_bx ON b(x); CREATE INDEX idx_cak ON c(ak);")?;
        }
        {
            let db = Database::open_writer("/sel4", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            // 1. Failing finish() (abs(min(b.x)) on i64::MIN in finish_groups) must not install jp.cached.
            let mut st_fin =
                db.prepare("SELECT abs(min(b.x)) FROM a JOIN b ON a.k = b.id WHERE a.id = ?1")?;
            assert!(matches!(st_fin.plan.body, PreparedBody::Join(_)));
            let rfin = 'try_42: {
                let bad = jc_run_all(db, &mut st_fin, &[OwnedVal::Int(2)]);
                assert!(matches!(bad, Err(_)));
                assert!(!jc_has_cached_steps(&st_fin));
                let _ = st_fin.reset(db);
                let ok = match jc_run_all(db, &mut st_fin, &[OwnedVal::Int(7)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_42 Err(e),
                };
                assert!(
                    ok.len() == 1
                        && jc_val_eq(&ok[0][0], &OwnedVal::Int(7))
                        && jc_has_cached_steps(&st_fin)
                );
                let bad2 = jc_run_all(db, &mut st_fin, &[OwnedVal::Int(2)]);
                assert!(matches!(bad2, Err(_)));
                let _ = st_fin.reset(db);
                let ok2 = match jc_run_all(db, &mut st_fin, &[OwnedVal::Int(9)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_42 Err(e),
                };
                assert!(ok2.len() == 1 && jc_val_eq(&ok2[0][0], &OwnedVal::Int(9)));
                Ok(())
            };
            checked_finish(st_fin, db)?;
            if let Err(e) = rfin {
                return Err(e.into());
            }
            // 2. Warmed cached indexed probe steps: abs(i64::MIN) error recovery.
            let mut st_err =
                db.prepare("SELECT a.id, abs(b.x) FROM a JOIN b ON a.k = b.id WHERE a.id = ?1")?;
            let rerr = 'try_43: {
                let warm = match jc_run_all(db, &mut st_err, &[OwnedVal::Int(5)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_43 Err(e),
                };
                assert!(
                    warm.len() == 1
                        && jc_val_eq(&warm[0][1], &OwnedVal::Int(5))
                        && jc_has_cached_steps(&st_err)
                );
                let bad = jc_run_all(db, &mut st_err, &[OwnedVal::Int(2)]);
                assert!(matches!(bad, Err(_)));
                let _ = st_err.reset(db);
                let rec = match jc_run_all(db, &mut st_err, &[OwnedVal::Int(8)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_43 Err(e),
                };
                assert!(rec.len() == 1 && jc_val_eq(&rec[0][1], &OwnedVal::Int(8)));
                Ok(())
            };
            checked_finish(st_err, db)?;
            if let Err(e) = rerr {
                return Err(e.into());
            }
            // 2b. Warmed cached secondary-index ProbeIndex steps: abs(i64::MIN) error recovery.
            let mut st_pidx =
                db.prepare("SELECT a.id, abs(c.x) FROM a JOIN c ON a.k = c.ak WHERE a.id = ?1")?;
            let rpidx = 'try_44: {
                let warm = match jc_run_all(db, &mut st_pidx, &[OwnedVal::Int(5)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_44 Err(e),
                };
                assert!(
                    warm.len() == 1
                        && jc_val_eq(&warm[0][1], &OwnedVal::Int(5))
                        && jc_has_cached_probe_index(&st_pidx)
                );
                let bad = jc_run_all(db, &mut st_pidx, &[OwnedVal::Int(2)]);
                assert!(matches!(bad, Err(Error::IntegerOverflow)));
                let _ = st_pidx.reset(db);
                let rec = match jc_run_all(db, &mut st_pidx, &[OwnedVal::Int(8)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_44 Err(e),
                };
                assert!(rec.len() == 1 && jc_val_eq(&rec[0][1], &OwnedVal::Int(8)));
                Ok(())
            };
            checked_finish(st_pidx, db)?;
            if let Err(e) = rpidx {
                return Err(e.into());
            }
            // 3. Interleaved two prepared statements using warmed cached probe steps.
            let mut s1 = db.prepare("SELECT a.id, b.x FROM a JOIN b ON a.k = b.id WHERE a.id BETWEEN ?1 AND ?2 ORDER BY a.id")?;
            let s2_res = db.prepare("SELECT a.id, b.x FROM a JOIN b ON a.k = b.id WHERE a.id BETWEEN ?1 AND ?2 ORDER BY a.id");
            match s2_res {
                Err(e) => {
                    checked_finish(s1, db)?;
                    Err(e.into())
                }
                Ok(mut s2) => {
                    let ri = 'try_45: {
                        let w1 = match jc_run_all(
                            db,
                            &mut s1,
                            &[OwnedVal::Int(10), OwnedVal::Int(11)],
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_45 Err(e),
                        };
                        let w2 = match jc_run_all(
                            db,
                            &mut s2,
                            &[OwnedVal::Int(20), OwnedVal::Int(21)],
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_45 Err(e),
                        };
                        assert!(
                            w1.len() == 2
                                && w2.len() == 2
                                && jc_has_cached_steps(&s1)
                                && jc_has_cached_steps(&s2)
                        );
                        match s1.reset(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_45 Err(e),
                        };
                        match s2.reset(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_45 Err(e),
                        };
                        match s1.bind(1, &OwnedVal::Int(30)) {
                            Ok(v) => v,
                            Err(e) => break 'try_45 Err(e),
                        };
                        match s1.bind(2, &OwnedVal::Int(31)) {
                            Ok(v) => v,
                            Err(e) => break 'try_45 Err(e),
                        };
                        match s2.bind(1, &OwnedVal::Int(40)) {
                            Ok(v) => v,
                            Err(e) => break 'try_45 Err(e),
                        };
                        match s2.bind(2, &OwnedVal::Int(41)) {
                            Ok(v) => v,
                            Err(e) => break 'try_45 Err(e),
                        };
                        assert!(
                            (match s1.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_45 Err(e),
                            }) == StepResult::Row
                                && (match test_integer(&s1, 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_45 Err(e),
                                }) == 30
                                && (match test_integer(&s1, 1) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_45 Err(e),
                                }) == 30
                        );
                        assert!(
                            (match s2.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_45 Err(e),
                            }) == StepResult::Row
                                && (match test_integer(&s2, 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_45 Err(e),
                                }) == 40
                                && (match test_integer(&s2, 1) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_45 Err(e),
                                }) == 40
                        );
                        assert!(
                            (match s1.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_45 Err(e),
                            }) == StepResult::Row
                                && (match test_integer(&s1, 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_45 Err(e),
                                }) == 31
                                && (match test_integer(&s1, 1) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_45 Err(e),
                                }) == 31
                        );
                        assert!(
                            (match s2.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_45 Err(e),
                            }) == StepResult::Row
                                && (match test_integer(&s2, 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_45 Err(e),
                                }) == 41
                                && (match test_integer(&s2, 1) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_45 Err(e),
                                }) == 41
                        );
                        assert!(
                            (match s1.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_45 Err(e),
                            }) == StepResult::Done
                        );
                        assert!(
                            (match s2.step(db) {
                                Ok(v) => v,
                                Err(e) => break 'try_45 Err(e),
                            }) == StepResult::Done
                        );
                        Ok(())
                    };
                    let f1 = checked_finish(s1, db);
                    checked_finish(s2, db)?;
                    if let Err(e) = f1 {
                        return Err(e.into());
                    }
                    if let Err(e) = ri {
                        return Err(e.into());
                    };
                    Ok(())
                }
            }
        }
    }
}

#[test]
fn cached_join_plan_between_null_preserves_baseline_virtual_overflow_and_cached_outer_transitions()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. Exact virtual-column abs(i64::MIN) counterexample on unindexed t.
        {
            let w = Database::open_writer("/bnull1", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, x INT); INSERT INTO t VALUES(1, -9223372036854775808); ALTER TABLE t ADD COLUMN g INT AS (abs(x)) VIRTUAL;")?;
        }
        {
            let db = Database::open_writer("/bnull1", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for &fp in [1u64, 0u64].iter() {
                let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp};")))?;
                assert!(matches!(
                    db.query("SELECT b.g FROM t a LEFT JOIN t b ON b.x BETWEEN NULL AND 0"),
                    Err(Error::IntegerOverflow)
                ));
                assert!(matches!(
                    db.query("SELECT b.g FROM t a LEFT JOIN t b ON b.x BETWEEN 0 AND NULL"),
                    Err(Error::IntegerOverflow)
                ));
                let mut st_bs =
                    db.prepare("SELECT b.g FROM t a LEFT JOIN t b ON b.x BETWEEN NULL AND 0")?;
                let rbs_ok = matches!(jc_run_all(db, &mut st_bs, &[]), Err(Error::IntegerOverflow));
                let _ = st_bs.reset(db);
                checked_finish(st_bs, db)?;
                assert!(rbs_ok);
                // Rowid BETWEEN NULL stays .Empty (matching baseline extract_src_rowid_range).
                let mut st_rid =
                    db.prepare("SELECT b.g FROM t a LEFT JOIN t b ON b.id BETWEEN NULL AND 0")?;
                let rrid = 'try_46: {
                    let rows = match jc_run_all(db, &mut st_rid, &[]) {
                        Ok(v) => v,
                        Err(e) => break 'try_46 Err(e),
                    };
                    assert!(rows.len() == 1 && matches!(rows[0][0], OwnedVal::Null));
                    Ok(())
                };
                checked_finish(st_rid, db)?;
                if let Err(e) = rrid {
                    return Err(e.into());
                }
                // Static and parameterized equality with NULL match baseline CmpCol fold (.Empty).
                let mut st_eqs = db.prepare("SELECT b.g FROM t a LEFT JOIN t b ON b.x = NULL")?;
                let reqs = 'try_47: {
                    let rows = match jc_run_all(db, &mut st_eqs, &[]) {
                        Ok(v) => v,
                        Err(e) => break 'try_47 Err(e),
                    };
                    assert!(rows.len() == 1 && matches!(rows[0][0], OwnedVal::Null));
                    Ok(())
                };
                checked_finish(st_eqs, db)?;
                if let Err(e) = reqs {
                    return Err(e.into());
                }
                let mut st_eqp = db.prepare("SELECT b.g FROM t a LEFT JOIN t b ON b.x = ?1")?;
                let reqp = 'try_48: {
                    let rows = match jc_run_all(db, &mut st_eqp, &[OwnedVal::Null]) {
                        Ok(v) => v,
                        Err(e) => break 'try_48 Err(e),
                    };
                    assert!(rows.len() == 1 && matches!(rows[0][0], OwnedVal::Null));
                    Ok(())
                };
                checked_finish(st_eqp, db)?;
                if let Err(e) = reqp {
                    return Err(e.into());
                }
                // Prepared b.x BETWEEN ?1 AND 0 re-bound (1) -> (NULL) -> (1).
                let mut st_bp =
                    db.prepare("SELECT b.g FROM t a LEFT JOIN t b ON b.x BETWEEN ?1 AND 0")?;
                let mut rbp_ok = true;
                let params: Vec<OwnedVal> =
                    vec![OwnedVal::Int(1), OwnedVal::Null, OwnedVal::Int(1)];
                for p in params.iter() {
                    if !matches!(
                        jc_run_all(db, &mut st_bp, &[p.clone()]),
                        Err(Error::IntegerOverflow)
                    ) {
                        rbp_ok = false;
                    }
                    let _ = st_bp.reset(db);
                }
                checked_finish(st_bp, db)?;
                assert!(rbp_ok);
            }
            let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
        }
        // 2. Indexed b.x: (1) skips i64::MIN via closed [1,0], (NULL) hits overflow, (1) recovers.
        {
            let w = Database::open_writer("/bnull2", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE t2(id INTEGER PRIMARY KEY, x INT); INSERT INTO t2 VALUES(1, -9223372036854775808), (2, 10); CREATE INDEX idx_t2x ON t2(x); ALTER TABLE t2 ADD COLUMN g INT AS (abs(x)) VIRTUAL;")?;
        }
        {
            let db = Database::open_writer("/bnull2", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            for &fp in [1u64, 0u64].iter() {
                let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp};")))?;
                let mut st = db.prepare(
                    "SELECT b.g FROM t2 a LEFT JOIN t2 b ON b.x BETWEEN ?1 AND 0 ORDER BY a.id",
                )?;
                let r = 'try_49: {
                    let r1 = match jc_run_all(db, &mut st, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_49 Err(e),
                    };
                    assert!(
                        r1.len() == 2
                            && matches!(r1[0][0], OwnedVal::Null)
                            && matches!(r1[1][0], OwnedVal::Null)
                    );
                    let r2 = jc_run_all(db, &mut st, &[OwnedVal::Null]);
                    assert!(matches!(r2, Err(Error::IntegerOverflow)));
                    let _ = st.reset(db);
                    let r3 = match jc_run_all(db, &mut st, &[OwnedVal::Int(1)]) {
                        Ok(v) => v,
                        Err(e) => break 'try_49 Err(e),
                    };
                    assert!(
                        r3.len() == 2
                            && matches!(r3[0][0], OwnedVal::Null)
                            && matches!(r3[1][0], OwnedVal::Null)
                    );
                    Ok(())
                };
                checked_finish(st, db)?;
                if let Err(e) = r {
                    return Err(e.into());
                }
            }
            let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
        }
        // 3. Cached outer re-evaluation: (1, 5) -> (NULL, 5) -> (NULL, NULL) -> (1, 5) on rowid and indexed x.
        {
            let w = Database::open_writer("/bnull3", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE u(id INTEGER PRIMARY KEY, x INT); CREATE TABLE v(id INTEGER PRIMARY KEY, tag INT);")?;
            let mut iu = Str::lit("INSERT INTO u VALUES");
            let mut iv = Str::lit("INSERT INTO v VALUES");
            for i in 1..101u64 {
                if i > 1 {
                    iu.push_str(",");
                    iv.push_str(",");
                }
                iu.push_str(&Str::from(format!("({i},{i})")));
                iv.push_str(&Str::from(format!("({i},{})", i * 2)));
            }
            let _ = w.exec(&iu)?;
            let _ = w.exec(&iv)?;
            let _ = w.exec("CREATE INDEX idx_ux ON u(x);")?;
        }
        {
            let db = Database::open_writer("/bnull3", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let cases: Vec<Vec<OwnedVal>> = vec![
                vec![OwnedVal::Int(1), OwnedVal::Int(5)],
                vec![OwnedVal::Null, OwnedVal::Int(5)],
                vec![OwnedVal::Int(1), OwnedVal::Null],
                vec![OwnedVal::Null, OwnedVal::Null],
                vec![OwnedVal::Int(1), OwnedVal::Int(5)],
            ];
            for &sql in ["SELECT u.id, v.tag FROM u JOIN v ON u.id = v.id WHERE u.id BETWEEN ?1 AND ?2 ORDER BY u.id", "SELECT u.id, v.tag FROM u JOIN v ON u.id = v.id WHERE u.x BETWEEN ?1 AND ?2 ORDER BY u.id"].iter() {
let mut st = db.prepare(sql)?;
let r = 'try_50: {
let warm = match jc_run_all(db, &mut st, &[OwnedVal::Int(1), OwnedVal::Int(5)]) { Ok(v) => v, Err(e) => break 'try_50 Err(e) };
assert!(warm.len() == 5 && jc_has_cached_steps(&st));
match jc_check_vs_slow(db, sql, &mut st, &cases) { Ok(v) => v, Err(e) => break 'try_50 Err(e) }
Ok(())
};
checked_finish(st, db)?;
if let Err(e) = r {
return Err(e.into());
}
}
            Ok(())
        }
    }
}

pub fn jp_check(db: &mut Database, sql: &str, cases: &[Vec<OwnedVal>]) -> Result<(), Error> {
    let mut st = db.prepare(sql)?;
    let r = jc_check_vs_slow(db, sql, &mut st, cases);
    checked_finish(st, db)?;
    if let Err(e) = r {
        return Err(e);
    };
    Ok(())
}

pub fn jp_cached_outer_fast_kind(st: &Statement) -> u8 {
    match &st.plan.body {
        PreparedBody::Join(plans) => {
            if plans.len() == 1 {
                match &plans[0].cached {
                    Some(cs) => (&**cs).outer_fast_kind,
                    None => 0,
                }
            } else {
                0
            }
        }
        _ => 0,
    }
}

pub fn jp_cached_filter_done(st: &Statement) -> bool {
    match &st.plan.body {
        PreparedBody::Join(plans) => {
            if plans.len() == 1 {
                match &plans[0].cached {
                    Some(cs) => (&**cs).filter_done,
                    None => false,
                }
            } else {
                false
            }
        }
        _ => false,
    }
}

pub fn jp_has_direct_cols(st: &Statement) -> bool {
    match &st.plan.body {
        PreparedBody::Join(plans) => plans.len() == 1 && !plans[0].tuple.direct_cols.is_empty(),
        _ => false,
    }
}

pub fn jp_check_err(db: &mut Database, sql: &str, params: &[OwnedVal]) -> Result<(), Error> {
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
    let mut st1 = db.prepare(sql)?;
    let r1 = jc_run_all(db, &mut st1, params);
    let _ = st1.reset(db);
    checked_finish(st1, db)?;
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 0;")?;
    let mut st0 = db.prepare(sql)?;
    let r0 = jc_run_all(db, &mut st0, params);
    let _ = st0.reset(db);
    checked_finish(st0, db)?;
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
    match (r1, r0) {
        (Err(e1), Err(e0)) => {
            {
                assert!(e1 == e0);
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

#[test]
fn join_probe_fast_leaf_seek_load_local_fast_emit_join_row_overflow_defaults_generated_eviction()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/jpf1", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec(
                "CREATE TABLE a(id INTEGER PRIMARY KEY, k INT, r REAL, s TEXT, b BLOB, pad TEXT);",
            )?;
            let _ = w.exec("CREATE TABLE b(id INTEGER PRIMARY KEY, v INT, r REAL, tag TEXT);")?;
            let _ = w.exec("CREATE TABLE wide(id INTEGER PRIMARY KEY, c1 INT, c2 INT, c3 INT, c4 INT, c5 INT, c6 INT, c7 INT, c8 INT, c9 INT, c10 INT);")?;
            let _ = w.exec("CREATE TABLE gen(id INTEGER PRIMARY KEY, x INT, st INT AS (x * 2) STORED, vt INT AS (x + 10) VIRTUAL);")?;
            let _ = w.exec("CREATE TABLE wr(k INT PRIMARY KEY, v TEXT) WITHOUT ROWID;")?;
            let _ = w.exec("CREATE TABLE emp(id INTEGER PRIMARY KEY, x INT);")?;
            let mut ia = Str::lit("INSERT INTO a VALUES");
            let mut ib = Str::lit("INSERT INTO b VALUES");
            for i in 1..261u64 {
                if i > 1 {
                    ia.push_str(",");
                    ib.push_str(",");
                }
                let k: u64 = ((i * 7) % 260) + 1;
                let rv = if i % 5 == 0 {
                    Str::lit("1.5")
                } else if i % 3 == 0 {
                    Str::lit("0")
                } else if i % 2 == 0 {
                    Str::lit("1")
                } else {
                    Str::from(format!("{i}"))
                };
                let sv = if i % 11 == 0 {
                    Str::lit("''")
                } else if i % 13 == 0 {
                    Str::lit("NULL")
                } else {
                    Str::from(format!("'t{i}'"))
                };
                let bv = if i % 17 == 0 {
                    Str::lit("X''")
                } else {
                    Str::lit("X'010203'")
                };
                let pad = Str::lit(
                    "'pppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppp'",
                );
                ia.push_str(&Str::from(format!("({i},{k},{rv},{sv},{bv},{pad})")));
                ib.push_str(&Str::from(format!("({i},{},{rv},'b{i}')", i * 3)));
            }
            let _ = w.exec(&ia)?;
            let _ = w.exec(&ib)?;
            let _ = w.exec("INSERT INTO a VALUES(-9223372036854775808, -1, 0, 'min', X'00', 'p'), (-5, -5, -0.0, 'neg', X'ff', 'p'), (500, 500, 1.0, 'sparse', X'aa', 'p'), (501, 501, NULL, 'ovf', zeroblob(5000), 'p'), (502, 502, 2, printf('%0100d', 7), X'bb', 'p'), (9223372036854775807, 999, 1e999 - 1e999, 'max', X'01', 'p');")?;
            let _ = w.exec("INSERT INTO b VALUES(-9223372036854775808, -10, 0.0, 'bmin'), (-5, -50, 0, 'bneg'), (500, 5000, 1, 'bsp'), (501, 5010, 2.5, 'bovf'), (502, 5020, 3, 'blong'), (9223372036854775807, 9990, 4, 'bmax');")?;
            let _ = w.exec(
                "INSERT INTO b(id, v, r, tag) VALUES(-1, 11, 1, 'bm1'), (999, 99, 9, 'b999');",
            )?;
            let _ = w.exec(
                "INSERT INTO wide VALUES(1,1,2,3,4,5,6,7,8,9,10), (2,2,3,4,5,6,7,8,9,10,11);",
            )?;
            let _ = w.exec("INSERT INTO gen(id, x) VALUES(1, 5), (2, -3), (500, 100);")?;
            let _ = w.exec("INSERT INTO wr VALUES(1,'w1'), (2,'w2'), (500,'w500');")?;
            let _ = w.exec("ALTER TABLE b ADD COLUMN d_int INT DEFAULT 42; ALTER TABLE b ADD COLUMN d_txt TEXT DEFAULT 'def'; ALTER TABLE b ADD COLUMN d_null INT;")?;
            let _ = w.exec("INSERT INTO b VALUES(503, 5030, 5.5, 'new', 77, 'set', 88);")?;
            let _ = w.exec("INSERT INTO a VALUES(503, 503, 5.5, 'newa', X'cc', 'p');")?;
        }
        {
            let db = Database::open_writer("/jpf1", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let sql_direct = "SELECT a.id, b.v, b.r, a.s, a.b FROM a JOIN b ON a.k = b.id WHERE a.id BETWEEN ?1 AND ?2";
            let mut st_d = db.prepare(sql_direct)?;
            let rd = 'try_51: {
                assert!(jp_has_direct_cols(&st_d));
                let c_d: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(1), OwnedVal::Int(8)],
                    vec![OwnedVal::Int(1), OwnedVal::Int(180)],
                    vec![OwnedVal::Int(250), OwnedVal::Int(510)],
                    vec![OwnedVal::Int(10), OwnedVal::Int(5)],
                    vec![OwnedVal::Int(7), OwnedVal::Int(7)],
                    vec![OwnedVal::Int(300), OwnedVal::Int(350)],
                    vec![OwnedVal::Int(-9223372036854775808), OwnedVal::Int(-1)],
                    vec![OwnedVal::Int(500), OwnedVal::Int(9223372036854775807)],
                    vec![OwnedVal::Int(1), OwnedVal::Int(8)],
                ];
                match jc_check_vs_slow(db, sql_direct, &mut st_d, &c_d) {
                    Ok(v) => v,
                    Err(e) => break 'try_51 Err(e),
                }
                Ok(())
            };
            checked_finish(st_d, db)?;
            if let Err(e) = rd {
                return Err(e.into());
            }
            let pts: Vec<Vec<OwnedVal>> = vec![
                vec![OwnedVal::Int(1)],
                vec![OwnedVal::Int(2)],
                vec![OwnedVal::Int(5)],
                vec![OwnedVal::Int(11)],
                vec![OwnedVal::Int(13)],
                vec![OwnedVal::Int(17)],
                vec![OwnedVal::Int(127)],
                vec![OwnedVal::Int(128)],
                vec![OwnedVal::Int(129)],
                vec![OwnedVal::Int(260)],
                vec![OwnedVal::Int(499)],
                vec![OwnedVal::Int(-9223372036854775808)],
                vec![OwnedVal::Int(-5)],
                vec![OwnedVal::Int(500)],
                vec![OwnedVal::Int(501)],
                vec![OwnedVal::Int(502)],
                vec![OwnedVal::Int(503)],
                vec![OwnedVal::Int(9223372036854775807)],
                vec![OwnedVal::Null],
                vec![OwnedVal::Real(5.0)],
                vec![OwnedVal::Text(own_bytes(b"5"))],
                vec![OwnedVal::Int(1)],
            ];
            jp_check(
                db,
                "SELECT a.id, a.r, a.s, a.b, b.v, b.d_int, b.d_txt, b.d_null FROM a JOIN b ON a.id = b.id WHERE a.id = ?1",
                &pts,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.id = ?1",
                &pts,
            )?;
            let c_empty: Vec<Vec<OwnedVal>> = vec![Vec::new()];
            jp_check(
                db,
                "SELECT a.id, w.c1, w.c2, w.c3, w.c4, w.c9, w.c10 FROM a JOIN wide w ON a.id = w.id ORDER BY a.id",
                &c_empty,
            )?;
            jp_check(
                db,
                "SELECT a.id, g.st, g.vt FROM a JOIN gen g ON a.id = g.id ORDER BY a.id",
                &c_empty,
            )?;
            jp_check(
                db,
                "SELECT a.id, wr.v FROM a JOIN wr ON a.id = wr.k ORDER BY a.id",
                &c_empty,
            )?;
            jp_check(
                db,
                "SELECT a.id, wr.v FROM a LEFT JOIN wr ON a.id = wr.k WHERE a.id IN (1, 2, 3, 500) ORDER BY a.id",
                &c_empty,
            )?;
            jp_check(
                db,
                "SELECT e.id, a.id FROM emp e JOIN a ON e.id = a.id",
                &c_empty,
            )?;
            jp_check(
                db,
                "SELECT a.id, e.id FROM a JOIN emp e ON a.id = e.id WHERE a.id = 1",
                &c_empty,
            )?;
            jp_check(
                db,
                "SELECT a.id, e.id FROM a LEFT JOIN emp e ON a.id = e.id WHERE a.id BETWEEN 1 AND 3 ORDER BY a.id",
                &c_empty,
            )?;
            let _ = db.exec("PRAGMA cache_size = 4;")?;
            let c_ev: Vec<Vec<OwnedVal>> = vec![
                vec![OwnedVal::Int(1), OwnedVal::Int(260)],
                vec![OwnedVal::Int(100), OwnedVal::Int(150)],
            ];
            jp_check(
                db,
                "SELECT a.id, b.v, a.s, b.tag FROM a JOIN b ON a.k = b.id WHERE a.id BETWEEN ?1 AND ?2 ORDER BY a.id",
                &c_ev,
            )?;
            let _ = db.exec("PRAGMA cache_size = 256;")?;
            let mut st_mut =
                db.prepare("SELECT a.id, b.v FROM a JOIN b ON a.k = b.id WHERE a.id = ?1")?;
            let rmut = 'try_52: {
                let r1 = match jc_run_all(db, &mut st_mut, &[OwnedVal::Int(10)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                assert!(
                    r1.len() == 1
                        && jc_has_cached_steps(&st_mut)
                        && jp_cached_outer_fast_kind(&st_mut) == 1
                );
                match st_mut.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                let _ = match db.exec(
                    "UPDATE a SET k = 500 WHERE id = 10; UPDATE b SET v = 99999 WHERE id = 500;",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                let c_m: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(10)],
                    vec![OwnedVal::Int(11)],
                    vec![OwnedVal::Int(500)],
                ];
                match jc_check_vs_slow(
                    db,
                    "SELECT a.id, b.v FROM a JOIN b ON a.k = b.id WHERE a.id = ?1",
                    &mut st_mut,
                    &c_m,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                let _ = match db.exec("CREATE INDEX idx_ak ON a(k);") {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                match jc_check_vs_slow(
                    db,
                    "SELECT a.id, b.v FROM a JOIN b ON a.k = b.id WHERE a.id = ?1",
                    &mut st_mut,
                    &c_m,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                }
                Ok(())
            };
            checked_finish(st_mut, db)?;
            if let Err(e) = rmut {
                return Err(e.into());
            };
            Ok(())
        }
    }
}

#[test]
fn join_probe_fast_secondary_index_batching_asc_desc_nulls_text_real_nocase_composite_partial()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/jpf2", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE drv(id INTEGER PRIMARY KEY, k INT);")?;
            let _ = w.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, k INT, kd INT, u INT UNIQUE, ud INT, kt TEXT, kn TEXT COLLATE NOCASE, kr REAL, km NUMERIC, kp INT, k2 INT);")?;
            let _ = w.exec("CREATE UNIQUE INDEX idx_ud ON t(ud DESC); CREATE INDEX idx_k ON t(k); CREATE INDEX idx_kd ON t(kd DESC); CREATE INDEX idx_kt ON t(kt); CREATE INDEX idx_kn ON t(kn); CREATE INDEX idx_kr ON t(kr); CREATE INDEX idx_km ON t(km); CREATE INDEX idx_comp ON t(k, k2); CREATE INDEX idx_part ON t(kp) WHERE kp > 0;")?;
            let mut ins = Str::lit("INSERT INTO t VALUES");
            let mut id: u64 = 1;
            for i in 1..221u64 {
                if id > 1 {
                    ins.push_str(",");
                }
                let kv: u64 = i * 10;
                ins.push_str(&Str::from(format!(
                    "({id},{kv},{kv},{id},{id},'{kv}','Ab{kv}',{kv},{kv},{kv},{})",
                    i % 3
                )));
                id += 1;
            }
            let buckets: [(u64, u64); 5] = [(5001, 1), (5007, 7), (5008, 8), (5009, 9), (5012, 12)];
            for bi in 0..5u64 {
                let (kv, cnt) = buckets[bi as usize];
                for j in 0..cnt {
                    let kpv: i64 = if j % 2 == 0 { kv as i64 } else { -1 };
                    ins.push_str(&Str::from(format!(
                        ",({id},{kv},{kv},{id},{id},'{kv}','ab{kv}',{kv},{kv},{kpv},{j})"
                    )));
                    id += 1;
                }
            }
            ins.push_str(&Str::from(format!(
                ",({id},NULL,NULL,NULL,NULL,'42','42',1.0,1.0,-5,0)"
            )));
            id += 1;
            ins.push_str(&Str::from(format!(
                ",({id},NULL,NULL,NULL,NULL,'abc','ABC',1.5,1.5,42,0)"
            )));
            id += 1;
            ins.push_str(&Str::from(format!(
                ",({id},1,1,90001,90001,'1','1',1,1,42,1)"
            )));
            id += 1;
            ins.push_str(&Str::from(format!(
                ",({id},2,2,90002,90002,'2','2',2.0,2,42,2)"
            )));
            let _ = w.exec(&ins)?;
            let mut idrv = Str::lit("INSERT INTO drv VALUES");
            let dkeys: [i64; 18] = [
                -10, 0, 1, 2, 10, 50, 1000, 1500, 2200, 2205, 5000, 5001, 5007, 5008, 5009, 5012,
                9999, 42,
            ];
            for i in 0..18u64 {
                if i > 0 {
                    idrv.push_str(",");
                }
                idrv.push_str(&Str::from(format!("({},{})", i + 1, dkeys[i as usize])));
            }
            idrv.push_str(",(19,NULL)");
            let _ = w.exec(&idrv)?;
        }
        {
            let db = Database::open_writer("/jpf2", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let c_all: Vec<Vec<OwnedVal>> = vec![Vec::new()];
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.k ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.kd ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d LEFT JOIN t ON d.k = t.k ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.u ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.ud ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.kt ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.kn ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.kr ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.km ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.k AND t.k2 = 1 ORDER BY d.id, t.id",
                &c_all,
            )?;
            jp_check(
                db,
                "SELECT d.id, t.id FROM drv d JOIN t ON d.k = t.kp WHERE t.kp > 0 ORDER BY d.id, t.id",
                &c_all,
            )?;
            let c_eq: Vec<Vec<OwnedVal>> = vec![
                vec![OwnedVal::Int(10)],
                vec![OwnedVal::Int(5001)],
                vec![OwnedVal::Int(5007)],
                vec![OwnedVal::Int(5008)],
                vec![OwnedVal::Int(5009)],
                vec![OwnedVal::Int(5012)],
                vec![OwnedVal::Int(0)],
                vec![OwnedVal::Int(15)],
                vec![OwnedVal::Int(99999)],
                vec![OwnedVal::Null],
                vec![OwnedVal::Real(10.0)],
                vec![OwnedVal::Text(own_bytes(b"10"))],
                vec![OwnedVal::Int(20)],
            ];
            jp_check(
                db,
                "SELECT t.id, d.id FROM t JOIN drv d ON t.k = d.k WHERE t.k = ?1 ORDER BY t.id, d.id",
                &c_eq,
            )?;
            jp_check(
                db,
                "SELECT t.id, d.id FROM t JOIN drv d ON t.kd = d.k WHERE t.kd = ?1 ORDER BY t.id, d.id",
                &c_eq,
            )?;
            let c_rng: Vec<Vec<OwnedVal>> = vec![
                vec![OwnedVal::Int(10), OwnedVal::Int(60)],
                vec![OwnedVal::Int(100), OwnedVal::Int(150)],
                vec![OwnedVal::Int(10), OwnedVal::Int(2000)],
                vec![OwnedVal::Int(5007), OwnedVal::Int(5008)],
                vec![OwnedVal::Int(11), OwnedVal::Int(19)],
                vec![OwnedVal::Int(60), OwnedVal::Int(10)],
                vec![OwnedVal::Int(10), OwnedVal::Int(10)],
                vec![OwnedVal::Null, OwnedVal::Int(60)],
                vec![OwnedVal::Int(10), OwnedVal::Null],
                vec![OwnedVal::Int(10), OwnedVal::Int(60)],
            ];
            jp_check(
                db,
                "SELECT t.id, t2.id FROM t JOIN t t2 ON t.u = t2.u WHERE t.u BETWEEN ?1 AND ?2 ORDER BY t.id",
                &c_rng,
            )?;
            jp_check(
                db,
                "SELECT t.id, t2.id FROM t JOIN t t2 ON t.ud = t2.ud WHERE t.ud BETWEEN ?1 AND ?2 ORDER BY t.id",
                &c_rng,
            )?;
            let mut st_txt = db.prepare(
                "SELECT t.id, d.id FROM t JOIN drv d ON d.id = 1 WHERE t.kt = ?1 ORDER BY t.id",
            )?;
            let rtxt = 'try_53: {
                let c_txt: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Text(own_bytes(b"42"))],
                    vec![OwnedVal::Int(42)],
                    vec![OwnedVal::Null],
                    vec![OwnedVal::Text(own_bytes(b"10"))],
                    vec![OwnedVal::Int(10)],
                ];
                match jc_check_vs_slow(
                    db,
                    "SELECT t.id, d.id FROM t JOIN drv d ON d.id = 1 WHERE t.kt = ?1 ORDER BY t.id",
                    &mut st_txt,
                    &c_txt,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_53 Err(e),
                };
                assert_eq!(jp_cached_outer_fast_kind(&st_txt), 0);
                Ok(())
            };
            checked_finish(st_txt, db)?;
            if let Err(e) = rtxt {
                return Err(e.into());
            };
            Ok(())
        }
    }
}

#[test]
fn join_probe_fast_eval_pred_fast_filter_done_left_on_vs_where_limit_offset_distinct_group_by_error_recovery()
-> TestResult {
    {
        let _fs = MemRoot::new();

        {
            let w = Database::open_writer("/jpf3", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE a(id INTEGER PRIMARY KEY, x INT, y INT, s TEXT);")?;
            let _ = w.exec("CREATE TABLE b(id INTEGER PRIMARY KEY, x INT, y INT, z INT);")?;
            let _ = w.exec("CREATE TABLE c(id INTEGER PRIMARY KEY, x INT);")?;
            let _ = w.exec("INSERT INTO a VALUES(1,10,1,'a'),(2,20,2,'b'),(3,30,1,'A'),(4,NULL,4,'c'),(5,10,5,'d'),(6,-9223372036854775808,6,'e'),(7,9223372036854775807,7,'f');")?;
            let _ = w.exec("INSERT INTO b VALUES(1,10,100,1),(2,25,200,2),(3,30,NULL,3),(4,40,400,4),(5,10,500,-9223372036854775808),(6,-9223372036854775808,600,6);")?;
            let _ = w.exec("INSERT INTO c VALUES(1,10),(2,20),(3,30),(5,10);")?;
        }
        {
            let db = Database::open_writer("/jpf3", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let c0: Vec<Vec<OwnedVal>> = vec![Vec::new()];
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.x = b.x ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.x != b.x ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.x < b.x ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.x <= b.x ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.x > b.x ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.x >= b.x ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE 10 <= a.x AND b.y >= 100 ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.x BETWEEN 10 AND 30 ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.x NOT BETWEEN 10 AND 30 ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE a.x IS NULL OR b.y IS NULL ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE b.y IS NOT NULL ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a JOIN b ON a.id = b.id WHERE 1 = 0",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id, b.x FROM a LEFT JOIN b ON a.id = b.id AND b.x > 15 ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id, b.x FROM a LEFT JOIN b ON a.id = b.id WHERE b.x > 15 ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a LEFT JOIN b ON a.id = b.id WHERE b.id IS NULL ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id, c.id FROM a LEFT JOIN b ON a.id = b.id LEFT JOIN c ON b.id = c.id WHERE a.id >= 2 ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id, c.id FROM a LEFT JOIN b ON a.id = b.id JOIN c ON a.id = c.id WHERE c.x >= 20 ORDER BY a.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.id FROM a LEFT JOIN b ON a.id = b.id WHERE 1 = 0",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.x FROM a JOIN b ON a.id = b.id LIMIT 3 OFFSET 2",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id, b.x FROM a JOIN b ON a.id = b.id LIMIT 0",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT DISTINCT a.x FROM a JOIN b ON a.id = b.id WHERE a.x IS NOT NULL ORDER BY a.x",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.x, count(*), sum(b.y) FROM a JOIN b ON a.id = b.id GROUP BY a.x HAVING count(*) >= 1 ORDER BY a.x",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a1.id, a2.id, a3.id FROM a a1 JOIN a a2 ON a1.x = a2.x JOIN a a3 ON a2.id = a3.id WHERE a1.id BETWEEN 1 AND 5 ORDER BY a1.id, a2.id",
                &c0,
            )?;
            jp_check(
                db,
                "SELECT a.id FROM a JOIN b ON a.id = b.id WHERE b.z = 1.0 AND (a.id - a.id) = -0.0 ORDER BY a.id",
                &c0,
            )?;
            // Pad a and b past MIN_INDEX_PROBE_ROWS (64) and add a virtual abs(z) column so
            // ProbeRowid + CachedJoinSteps + filter_done + outer_fast_kind all activate.
            let mut pa = Str::lit("INSERT INTO a VALUES");
            let mut pb = Str::lit("INSERT INTO b VALUES");
            for i in 10..210u64 {
                if i > 10 {
                    pa.push_str(",");
                    pb.push_str(",");
                }
                pa.push_str(&Str::from(format!("({i},{i},{i},'p{i}')")));
                pb.push_str(&Str::from(format!("({i},{i},{},{i})", i * 10)));
            }
            let _ = db.exec(&pa)?;
            let _ = db.exec(&pb)?;
            let _ = db.exec(
                "ALTER TABLE b ADD COLUMN g INT AS (abs(z)) VIRTUAL; CREATE INDEX idx_ax ON a(x);",
            )?;
            let sql_err =
                "SELECT a.id, b.y, b.g FROM a JOIN b ON a.id = b.id WHERE a.id = ?1 AND b.y > 100";
            let mut st_e = db.prepare(sql_err)?;
            let re = 'try_54: {
                let ok1 = match jc_run_all(db, &mut st_e, &[OwnedVal::Int(2)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_54 Err(e),
                };
                assert!(
                    ok1.len() == 1
                        && jc_val_eq(&ok1[0][0], &OwnedVal::Int(2))
                        && jc_has_cached_steps(&st_e)
                );
                assert_eq!(jp_cached_outer_fast_kind(&st_e), 1);
                assert!(jp_cached_filter_done(&st_e));
                let bad = jc_run_all(db, &mut st_e, &[OwnedVal::Int(5)]);
                assert!(matches!(bad, Err(Error::IntegerOverflow)));
                let _ = st_e.reset(db);
                let filt = match jc_run_all(db, &mut st_e, &[OwnedVal::Int(1)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_54 Err(e),
                };
                assert_eq!(filt.len() as u64, 0);
                let ok2 = match jc_run_all(db, &mut st_e, &[OwnedVal::Int(4)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_54 Err(e),
                };
                assert!(ok2.len() == 1 && jc_val_eq(&ok2[0][0], &OwnedVal::Int(4)));
                let miss = match jc_run_all(db, &mut st_e, &[OwnedVal::Int(999)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_54 Err(e),
                };
                assert_eq!(miss.len() as u64, 0);
                let c_e: Vec<Vec<OwnedVal>> = vec![
                    vec![OwnedVal::Int(1)],
                    vec![OwnedVal::Int(2)],
                    vec![OwnedVal::Int(3)],
                    vec![OwnedVal::Int(4)],
                    vec![OwnedVal::Int(999)],
                ];
                match jc_check_vs_slow(db, sql_err, &mut st_e, &c_e) {
                    Ok(v) => v,
                    Err(e) => break 'try_54 Err(e),
                }
                Ok(())
            };
            checked_finish(st_e, db)?;
            if let Err(e) = re {
                return Err(e.into());
            }
            jp_check_err(
                db,
                "SELECT a.id, b.y FROM a JOIN b ON a.id = b.id WHERE a.id = ?1 AND abs(b.z) > 0",
                &[OwnedVal::Int(5)],
            )?;
            // Verify outer_fast_kind = 2 (rowid BETWEEN), 3 (index EQ), 4 (index BETWEEN).
            let mut st_fk2 = db.prepare(
                "SELECT a.id, b.y FROM a JOIN b ON a.id = b.id WHERE a.id BETWEEN ?1 AND ?2",
            )?;
            let r2 = 'try_55: {
                let _ = match jc_run_all(db, &mut st_fk2, &[OwnedVal::Int(10), OwnedVal::Int(15)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_55 Err(e),
                };
                assert_eq!(jp_cached_outer_fast_kind(&st_fk2), 2);
                Ok(())
            };
            checked_finish(st_fk2, db)?;
            if let Err(e) = r2 {
                return Err(e.into());
            }
            let mut st_fk3 =
                db.prepare("SELECT a.id, b.y FROM a JOIN b ON a.id = b.id WHERE a.x = ?1")?;
            let r3 = 'try_56: {
                let _ = match jc_run_all(db, &mut st_fk3, &[OwnedVal::Int(15)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_56 Err(e),
                };
                assert_eq!(jp_cached_outer_fast_kind(&st_fk3), 3);
                Ok(())
            };
            checked_finish(st_fk3, db)?;
            if let Err(e) = r3 {
                return Err(e.into());
            }
            let mut st_fk4 = db.prepare(
                "SELECT a.id, b.y FROM a JOIN b ON a.id = b.id WHERE a.x BETWEEN ?1 AND ?2",
            )?;
            let r4 = 'try_57: {
                let _ = match jc_run_all(db, &mut st_fk4, &[OwnedVal::Int(10), OwnedVal::Int(15)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_57 Err(e),
                };
                assert_eq!(jp_cached_outer_fast_kind(&st_fk4), 4);
                Ok(())
            };
            checked_finish(st_fk4, db)?;
            if let Err(e) = r4 {
                return Err(e.into());
            };
            Ok(())
        }
    }
}

pub fn jp_has_cached_probe_rowid(st: &Statement) -> bool {
    match &st.plan.body {
        PreparedBody::Join(plans) => {
            if plans.len() == 1 {
                match &plans[0].cached {
                    Some(cs) => {
                        (&**cs).steps.len() >= 2
                            && matches!((&**cs).steps[1].step, JoinStep::ProbeRowid(..))
                    }
                    None => false,
                }
            } else {
                false
            }
        }
        _ => false,
    }
}

pub fn jp_table_root(path: &str, name: &str) -> Result<u32, Error> {
    let p = Pager::open(path)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    match s.table_index(name) {
        Some(ti) => Ok(s.tables[ti as usize].root),
        None => Err(Error::NotFound),
    }
}

pub fn jp_interior_div_at(img: &[u8], pgno: u32, idx: u64) -> Result<(u64, u8, u32), Error> {
    let base: u64 = (pgno as u64 - 1) * 4096;
    let off: u64 = base + be16(img, base + 12 + idx * 2)? as u64;
    let child: u32 = be32(img, off)?;
    let key_at: u64 = off + 4;
    let key = img[key_at as usize];
    assert!(key < 0x80);
    Ok((key_at, key, child))
}

pub fn jp_interior_child(img: &[u8], pgno: u32, idx: u64) -> Result<u32, Error> {
    let base: u64 = (pgno as u64 - 1) * 4096;
    let cnt = be16(img, base + 3)? as u64;
    if idx < cnt {
        let off: u64 = base + be16(img, base + 12 + idx * 2)? as u64;
        be32(img, off)
    } else {
        be32(img, base + 8)
    }
}

pub fn jp_leaf_first_rowid_at(img: &[u8], pgno: u32) -> Result<(u64, u8), Error> {
    let base: u64 = (pgno as u64 - 1) * 4096;
    assert_eq!(img[base as usize], PAGE_LEAF_TABLE);
    let off: u64 = base + be16(img, base + 8)? as u64;
    assert!(img[off as usize] < 0x80);
    let key_at: u64 = off + 1;
    assert!(img[key_at as usize] < 0x80);
    Ok((key_at, img[key_at as usize]))
}

pub fn jp_collect_table_leaves(img: &[u8], root: u32, out: &mut Vec<u32>) -> Result<(), Error> {
    let base: u64 = (root as u64 - 1) * 4096;
    let kind = img[base as usize];
    if kind == PAGE_LEAF_TABLE {
        out.push(root);
        return Ok(());
    }
    assert_eq!(kind, PAGE_INTERIOR_TABLE);
    let cnt = be16(img, base + 3)? as u64;
    for i in 0..(cnt + 1) {
        jp_collect_table_leaves(img, jp_interior_child(img, root, i)?, out)?;
    }
    Ok(())
}

pub fn jp_patch_in_pages(
    img: &mut Vec<u8>,
    pages: &[u32],
    pat: &[u8],
    rep_idx: u64,
    rep_val: u8,
) -> u64 {
    let mut hits: u64 = 0;
    for &pg in pages.iter() {
        let base: u64 = (pg as u64 - 1) * 4096;
        let stop: u64 = base + 4096 - pat.len() as u64 + 1;
        let mut pos = base;
        while pos < stop {
            let mut ok = true;
            for j in 0..pat.len() as u64 {
                if img[(pos + j) as usize] != pat[j as usize] {
                    ok = false;
                    break;
                }
            }
            if ok {
                img[(pos + rep_idx) as usize] = rep_val;
                hits += 1;
            }
            pos += 1;
        }
    }
    hits
}

pub fn jp_put_u16(b: &mut Vec<u8>, at: u64, v: u16) {
    b[at as usize] = ((v >> 8) & 0xff) as u8;
    b[(at + 1) as usize] = (v & 0xff) as u8;
}

pub fn jp_put_u32(b: &mut Vec<u8>, at: u64, v: u32) {
    b[at as usize] = ((v >> 24) & 0xff) as u8;
    b[(at + 1) as usize] = ((v >> 16) & 0xff) as u8;
    b[(at + 2) as usize] = ((v >> 8) & 0xff) as u8;
    b[(at + 3) as usize] = (v & 0xff) as u8;
}

pub fn jp_seed_drv(path: &str, t_ddl: &str) -> Result<Vec<u8>, AnyError> {
    {
        let w = Database::open_writer(path, "")?;
        let mut w_scope = Scoped::new(w, Database::close);
        let w = &mut *w_scope;
        let _ = w.exec(&Str::from(format!(
            "{t_ddl}; CREATE TABLE drv(id INTEGER PRIMARY KEY);"
        )))?;
        let mut idrv = Str::lit("INSERT INTO drv VALUES");
        for i in 1..101u64 {
            if i > 1 {
                idrv.push_str(",");
            }
            idrv.push_str(&Str::from(format!("({i})")));
        }
        let _ = w.exec(&idrv)?;
    }
    assert_eq!(jp_table_root(path, "t")?, 2);
    assert_eq!(jp_table_root(path, "drv")?, 3);
    let img = fs::read(path)?;
    assert_eq!(img.len() as u64, 3 * 4096);
    Ok(img)
}

pub fn jp_grow_pages(img: &mut Vec<u8>, n_pages: u32) {
    let want: u64 = n_pages as u64 * 4096;
    assert!((img.len() as u64) <= want);
    while (img.len() as u64) < want {
        img.push(0);
    }
    jp_put_u32(img, 28, n_pages);
}

pub fn jp_put_interior(img: &mut Vec<u8>, pgno: u32, cells: &[(u32, u8)], right: u32) {
    let base: u64 = (pgno as u64 - 1) * 4096;
    for i in 0..4096u64 {
        img[(base + i) as usize] = 0;
    }
    let mut pos: u64 = 4096;
    for i in 0..cells.len() as u64 {
        let (child, key) = cells[i as usize];
        assert!(key < 0x80);
        pos -= 5;
        jp_put_u32(img, base + pos, child);
        img[(base + pos + 4) as usize] = key;
        jp_put_u16(img, base + 12 + i * 2, pos as u16);
    }
    img[base as usize] = PAGE_INTERIOR_TABLE;
    jp_put_u16(img, base + 3, cells.len() as u64 as u16);
    jp_put_u16(img, base + 5, (pos & 0xffff) as u16);
    jp_put_u32(img, base + 8, right);
}

pub fn jp_put_leaf(img: &mut Vec<u8>, pgno: u32, rows: &[(u8, bool)]) {
    let base: u64 = (pgno as u64 - 1) * 4096;
    for i in 0..4096u64 {
        img[(base + i) as usize] = 0;
    }
    let mut pos: u64 = 4096;
    for i in 0..rows.len() as u64 {
        let (rid, is_real) = rows[i as usize];
        assert!(rid < 0x80);
        if is_real {
            pos -= 13;
            img[(base + pos) as usize] = 11;
            img[(base + pos + 1) as usize] = rid;
            img[(base + pos + 2) as usize] = 3;
            img[(base + pos + 3) as usize] = 0;
            img[(base + pos + 4) as usize] = 7;
            img[(base + pos + 5) as usize] = 0x3f;
            img[(base + pos + 6) as usize] = 0xf8;
        } else {
            pos -= 5;
            img[(base + pos) as usize] = 3;
            img[(base + pos + 1) as usize] = rid;
            img[(base + pos + 2) as usize] = 3;
            img[(base + pos + 3) as usize] = 0;
            img[(base + pos + 4) as usize] = 8;
        }
        jp_put_u16(img, base + 8 + i * 2, pos as u16);
    }
    img[base as usize] = PAGE_LEAF_TABLE;
    jp_put_u16(img, base + 3, rows.len() as u64 as u16);
    jp_put_u16(img, base + 5, (pos & 0xffff) as u16);
}

pub fn jp_check_err_want(
    db: &mut Database,
    sql: &str,
    params: &[OwnedVal],
    want: Error,
) -> Result<(), Error> {
    for &fp in [1u64, 0u64].iter() {
        let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp};")))?;
        let mut st = db.prepare(sql)?;
        let r = jc_run_all(db, &mut st, params);
        let _ = st.reset(db);
        checked_finish(st, db)?;
        match &r {
            Err(e) => {
                assert!(*e == want);
            }
            _ => {
                assert!(false);
            }
        }
    }
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
    Ok(())
}

pub fn jp_has_cached_probe_index_at(st: &Statement, idx: u64) -> bool {
    match &st.plan.body {
        PreparedBody::Join(plans) => {
            if plans.len() == 1 {
                match &plans[0].cached {
                    Some(cs) => {
                        idx < (&**cs).steps.len() as u64
                            && matches!((&**cs).steps[idx as usize].step, JoinStep::ProbeIndex(..))
                    }
                    None => false,
                }
            } else {
                false
            }
        }
        _ => false,
    }
}

pub fn jp_check_two_runs_count0(
    db: &mut Database,
    sql: &str,
    probe_idx_step: u64,
) -> Result<(), Error> {
    for &fp in [1u64, 0u64].iter() {
        let _ = db.exec(&Str::from(format!("PRAGMA bsqlite_fast_paths = {fp};")))?;
        let mut st = db.prepare(sql)?;
        let mut ok = false;
        let r = 'try_58: {
            let r1 = match jc_run_all(db, &mut st, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            let ok1 = r1.len() == 1 && jc_val_eq(&r1[0][0], &OwnedVal::Int(0));
            let okc = fp != 1
                || (jc_has_cached_steps(&st)
                    && jp_has_cached_probe_index_at(&st, probe_idx_step)
                    && jp_cached_filter_done(&st));
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            let r2 = match jc_run_all(db, &mut st, &[]) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            let ok2 = r2.len() == 1 && jc_val_eq(&r2[0][0], &OwnedVal::Int(0));
            ok = ok1 && okc && ok2;
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = r {
            return Err(e);
        }
        assert!(ok);
    }
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
    Ok(())
}

#[test]
fn join_probe_fast_malformed_ro_db_parity_leaf_bounds_cross_leaf_order_stale_index_where()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let pad60 = Str::lit("pppppppppppppppppppppppppppppppppppppppppppppppppppppppppppp");
        let pad100 = Str::lit(
            "qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq",
        );
        // (a) Malformed divider (d - 1) with left leaf [1..d] and right leaf [d+1..100]:
        // consecutive probes for d - 1 and d must miss d (matching reference seek).
        {
            let w = Database::open_writer("/jpf_m1", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, pad TEXT); CREATE TABLE drv(id INTEGER PRIMARY KEY, k INT);")?;
            let mut ins = Str::lit("INSERT INTO t VALUES");
            for i in 1..101u64 {
                if i > 1 {
                    ins.push_str(",");
                }
                ins.push_str(&Str::from(format!("({i},'{pad60}')")));
            }
            let _ = w.exec(&ins)?;
        }
        let root1: u32 = jp_table_root("/jpf_m1", "t")?;
        let img1_probe = fs::read("/jpf_m1")?;
        let (_, d1_u8, _) = jp_interior_div_at(&img1_probe, root1, 0)?;
        let d1 = d1_u8 as i64;
        assert!(d1 >= 3 && d1 <= 95);
        {
            let w = Database::open_writer("/jpf_m1", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec(&Str::from(format!(
                "INSERT INTO drv VALUES(1, {}), (2, {d1});",
                d1 - 1
            )))?;
        }
        let mut img1 = fs::read("/jpf_m1")?;
        let (div_at, div_old, _) = jp_interior_div_at(&img1, root1, 0)?;
        assert_eq!(div_old, d1_u8);
        img1[div_at as usize] = (d1 - 1) as u8;
        fs::write("/jpf_m1", &img1)?;
        {
            let db = Database::open("/jpf_m1")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let sql_all =
                "SELECT drv.id, t.id FROM drv CROSS JOIN t WHERE drv.k = t.id ORDER BY drv.id";
            let mut st = db.prepare(sql_all)?;
            let mut ok_a = false;
            let r = 'try_59: {
                let r1 = match jc_run_all(db, &mut st, &[]) {
                    Ok(v) => v,
                    Err(e) => break 'try_59 Err(e),
                };
                let ok1 = r1.len() == 1
                    && jc_val_eq(&r1[0][0], &OwnedVal::Int(1))
                    && jc_val_eq(&r1[0][1], &OwnedVal::Int(d1 - 1));
                let okc = jc_has_cached_steps(&st) && jp_has_cached_probe_rowid(&st);
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_59 Err(e),
                };
                let c0: Vec<Vec<OwnedVal>> = vec![Vec::new()];
                match jc_check_vs_slow(db, sql_all, &mut st, &c0) {
                    Ok(v) => v,
                    Err(e) => break 'try_59 Err(e),
                };
                ok_a = ok1 && okc;
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = r {
                return Err(e.into());
            }
            assert!(ok_a);
            let c_seq: Vec<Vec<OwnedVal>> = vec![
                vec![OwnedVal::Int(1)],
                vec![OwnedVal::Int(2)],
                vec![OwnedVal::Int(1)],
            ];
            jp_check(
                db,
                "SELECT drv.id, t.id FROM drv CROSS JOIN t WHERE drv.k = t.id AND drv.id = ?1",
                &c_seq,
            )?;
            let c_rng: Vec<Vec<OwnedVal>> =
                vec![vec![OwnedVal::Int(d1 - 1), OwnedVal::Int(d1 + 1)]];
            jp_check(
                db,
                "SELECT t.id, drv.id FROM t CROSS JOIN drv WHERE t.id = drv.k AND t.id BETWEEN ?1 AND ?2 ORDER BY t.id",
                &c_rng,
            )?;
        }
        // (b) Duplicate boundary key across adjacent leaves: [1..d] and [d, d+2..100],
        // plus 3-leaf mid-scan st==7 fallback preserving cross-leaf ordering.
        {
            let w = Database::open_writer("/jpf_m2", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, pad TEXT); CREATE TABLE drv(id INTEGER PRIMARY KEY, v INT);")?;
            let mut it = Str::lit("INSERT INTO t VALUES");
            let mut idrv = Str::lit("INSERT INTO drv VALUES");
            for i in 1..101u64 {
                if i > 1 {
                    it.push_str(",");
                    idrv.push_str(",");
                }
                it.push_str(&Str::from(format!("({i},'{pad60}')")));
                idrv.push_str(&Str::from(format!("({i},{})", i * 10)));
            }
            let _ = w.exec(&it)?;
            let _ = w.exec(&idrv)?;
        }
        let root2: u32 = jp_table_root("/jpf_m2", "t")?;
        let mut img2 = fs::read("/jpf_m2")?;
        let (_, d2_u8, _) = jp_interior_div_at(&img2, root2, 0)?;
        let d2 = d2_u8 as i64;
        let right2: u32 = jp_interior_child(&img2, root2, 1)?;
        let (r0_at, r0_old) = jp_leaf_first_rowid_at(&img2, right2)?;
        assert_eq!(r0_old, (d2 + 1) as u8);
        img2[r0_at as usize] = d2_u8;
        fs::write("/jpf_m2", &img2)?;
        {
            let db = Database::open("/jpf_m2")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            jp_check_err_want(
                db,
                "SELECT t.id, drv.v FROM t CROSS JOIN drv WHERE t.id = drv.id AND t.id BETWEEN ?1 AND ?2",
                &[OwnedVal::Int(d2 - 1), OwnedVal::Int(d2 + 1)],
                Error::Corrupt,
            )?;
        }
        {
            let w = Database::open_writer("/jpf_m2b", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, r REAL, pad TEXT); CREATE TABLE drv(id INTEGER PRIMARY KEY, v INT);")?;
            let mut it = Str::lit("INSERT INTO t VALUES");
            let mut idrv = Str::lit("INSERT INTO drv VALUES");
            for i in 1..111u64 {
                if i > 1 {
                    it.push_str(",");
                    idrv.push_str(",");
                }
                it.push_str(&Str::from(format!("({i},0,'{pad100}')")));
                idrv.push_str(&Str::from(format!("({i},{})", i * 3)));
            }
            let _ = w.exec(&it)?;
            let _ = w.exec(&idrv)?;
        }
        let root2b: u32 = jp_table_root("/jpf_m2b", "t")?;
        let img2b_p = fs::read("/jpf_m2b")?;
        let (_, da_u8, _) = jp_interior_div_at(&img2b_p, root2b, 0)?;
        let mid_row: i64 = da_u8 as i64 + 2;
        {
            let w = Database::open_writer("/jpf_m2b", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec(&Str::from(format!(
                "UPDATE t SET r = 1.5 WHERE id = {mid_row};"
            )))?;
        }
        let mut img2b = fs::read("/jpf_m2b")?;
        let (_, da2_u8, _) = jp_interior_div_at(&img2b, root2b, 0)?;
        let (_, db2_u8, _) = jp_interior_div_at(&img2b, root2b, 1)?;
        let da2 = da2_u8 as i64;
        let db2 = db2_u8 as i64;
        assert!(da2 < mid_row && mid_row < db2 && db2 < 109);
        {
            let db = Database::open("/jpf_m2b")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let c_mid: Vec<Vec<OwnedVal>> =
                vec![vec![OwnedVal::Int(da2 - 1), OwnedVal::Int(db2 + 2)]];
            jp_check(
                db,
                "SELECT t.id, t.r, drv.v FROM t CROSS JOIN drv WHERE t.id = drv.id AND t.id BETWEEN ?1 AND ?2 ORDER BY t.id",
                &c_mid,
            )?;
        }
        let leaf2_pg: u32 = jp_interior_child(&img2b, root2b, 2)?;
        let (l2_at, l2_old) = jp_leaf_first_rowid_at(&img2b, leaf2_pg)?;
        assert_eq!(l2_old, (db2 + 1) as u8);
        img2b[l2_at as usize] = db2_u8;
        fs::write("/jpf_m2b", &img2b)?;
        {
            let db = Database::open("/jpf_m2b")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            jp_check_err_want(
                db,
                "SELECT t.id, t.r, drv.v FROM t CROSS JOIN drv WHERE t.id = drv.id AND t.id BETWEEN ?1 AND ?2",
                &[OwnedVal::Int(da2 - 1), OwnedVal::Int(db2 + 2)],
                Error::Corrupt,
            )?;
        }
        // (c) Stale binary TEXT, untyped, and INT secondary indexes:
        // WHERE d.k = t.k must be rechecked against the fetched table row before and after reset.
        {
            let w = Database::open_writer("/jpf_m3", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec("CREATE TABLE d(id INTEGER PRIMARY KEY, k TEXT, u, n INT); CREATE TABLE l(id INTEGER PRIMARY KEY); CREATE TABLE t(id INTEGER PRIMARY KEY, k TEXT, u, n INT);")?;
            let _ = w.exec("INSERT INTO d VALUES(1, 'zqx1', 1193046, 1193046);")?;
            let mut insl = Str::lit("INSERT INTO l VALUES(1)");
            for i in 2..101u64 {
                insl.push_str(&Str::from(format!(",({i})")));
            }
            let _ = w.exec(&insl)?;
            let mut ins = Str::lit("INSERT INTO t VALUES(1, 'zqx1', 1193046, 1193046)");
            for i in 2..102u64 {
                ins.push_str(&Str::from(format!(",({i},'kp{i}',{i},{i})")));
            }
            let _ = w.exec(&ins)?;
            let _ = w.exec("CREATE INDEX idx_tk ON t(k); CREATE INDEX idx_tu ON t(u); CREATE INDEX idx_tn ON t(n);")?;
        }
        let root3: u32 = jp_table_root("/jpf_m3", "t")?;
        let mut img3 = fs::read("/jpf_m3")?;
        let mut leaves3: Vec<u32> = Vec::new();
        jp_collect_table_leaves(&img3, root3, &mut leaves3)?;
        assert_eq!(jp_patch_in_pages(&mut img3, &leaves3, b"zqx1", 3, 0x32), 1);
        assert_eq!(
            jp_patch_in_pages(&mut img3, &leaves3, &[0x12, 0x34, 0x56], 2, 0x57),
            2
        );
        fs::write("/jpf_m3", &img3)?;
        {
            let db = Database::open("/jpf_m3")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            jp_check_two_runs_count0(db, "SELECT count(*) FROM d CROSS JOIN t WHERE d.k = t.k", 1)?;
            jp_check_two_runs_count0(db, "SELECT count(*) FROM d CROSS JOIN t WHERE d.u = t.u", 1)?;
            jp_check_two_runs_count0(db, "SELECT count(*) FROM d CROSS JOIN t WHERE d.n = t.n", 1)?;
            jp_check_two_runs_count0(
                db,
                "SELECT count(*) FROM d LEFT JOIN l ON d.id = l.id CROSS JOIN t WHERE d.k = t.k",
                2,
            )?;
            let c_empty: Vec<Vec<OwnedVal>> = vec![Vec::new(), Vec::new()];
            jp_check(
                db,
                "SELECT d.k, t.k FROM d CROSS JOIN t WHERE d.k = t.k",
                &c_empty,
            )?;
        }
        // (d) Cross-subtree TableCursor.expand page-budget exhaustion (8-page RO DB
        // with duplicate child pointers in right sibling subtree): must fail Corrupt
        // at 8 pages and succeed with 4 rows once a 9th page raises reachable_pages.
        let sql4 = "SELECT t.id, drv.id FROM t CROSS JOIN drv WHERE t.id = drv.id AND t.id BETWEEN ?1 AND ?2";
        let mut img4 = jp_seed_drv("/jpf_m4", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT)")?;
        jp_grow_pages(&mut img4, 8);
        jp_put_interior(&mut img4, 2, &[(4, 30)], 7);
        jp_put_interior(&mut img4, 4, &[(5, 15)], 6);
        jp_put_leaf(&mut img4, 5, &[(15, false)]);
        jp_put_leaf(&mut img4, 6, &[(29, false), (30, false)]);
        jp_put_interior(&mut img4, 7, &[(8, 40), (8, 50), (8, 60), (8, 70)], 8);
        jp_put_leaf(&mut img4, 8, &[(31, false), (32, false)]);
        fs::write("/jpf_m4", &img4)?;
        {
            let db = Database::open("/jpf_m4")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            jp_check_err_want(
                db,
                sql4,
                &[OwnedVal::Int(29), OwnedVal::Int(32)],
                Error::Corrupt,
            )?;
        }
        jp_grow_pages(&mut img4, 9);
        fs::write("/jpf_m4", &img4)?;
        {
            let db = Database::open("/jpf_m4")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let mut st = db.prepare(sql4)?;
            let mut ok_d = false;
            let r = 'try_60: {
                let rows = match jc_run_all(db, &mut st, &[OwnedVal::Int(29), OwnedVal::Int(32)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_60 Err(e),
                };
                let fk = jp_cached_outer_fast_kind(&st) == 2;
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_60 Err(e),
                };
                let cases: Vec<Vec<OwnedVal>> = vec![vec![OwnedVal::Int(29), OwnedVal::Int(32)]];
                match jc_check_vs_slow(db, sql4, &mut st, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_60 Err(e),
                };
                ok_d = rows.len() == 4 && fk;
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = r {
                return Err(e.into());
            }
            assert!(ok_d);
        }
        // (e) Mid-leaf status == 2u8 (st == 7 REAL) fallback on a non-final leaf (9-page
        // RO DB): resuming must keep full range.lo so TableCursor tracks cumulative budget.
        let sql5 = "SELECT t.id, t.r, drv.id FROM t CROSS JOIN drv WHERE t.id = drv.id AND t.id BETWEEN ?1 AND ?2";
        let mut img5 = jp_seed_drv("/jpf_m5", "CREATE TABLE t(id INTEGER PRIMARY KEY, r REAL)")?;
        jp_grow_pages(&mut img5, 9);
        jp_put_interior(&mut img5, 2, &[(4, 30), (5, 60)], 6);
        jp_put_interior(&mut img5, 4, &[(7, 15)], 8);
        jp_put_leaf(&mut img5, 5, &[(31, false), (35, true)]);
        jp_put_interior(&mut img5, 6, &[(9, 70), (9, 80), (9, 90), (9, 100)], 9);
        jp_put_leaf(&mut img5, 7, &[(15, false)]);
        jp_put_leaf(&mut img5, 8, &[(29, false), (30, false)]);
        jp_put_leaf(&mut img5, 9, &[(61, false), (62, false)]);
        fs::write("/jpf_m5", &img5)?;
        {
            let db = Database::open("/jpf_m5")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            jp_check_err_want(
                db,
                sql5,
                &[OwnedVal::Int(29), OwnedVal::Int(62)],
                Error::Corrupt,
            )?;
        }
        jp_grow_pages(&mut img5, 10);
        fs::write("/jpf_m5", &img5)?;
        {
            let db = Database::open("/jpf_m5")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let cases: Vec<Vec<OwnedVal>> = vec![vec![OwnedVal::Int(29), OwnedVal::Int(62)]];
            jp_check(db, sql5, &cases)?;
        }
        // (f) First-leaf status == 2u8 fallback when bounds.hi < range.hi and a right
        // sibling has a malformed divider between range.lo and cur_lo (must not skip it).
        let mut img6 = jp_seed_drv("/jpf_m6", "CREATE TABLE t(id INTEGER PRIMARY KEY, r REAL)")?;
        jp_grow_pages(&mut img6, 7);
        jp_put_interior(&mut img6, 2, &[(4, 35)], 5);
        jp_put_leaf(&mut img6, 4, &[(29, false), (30, false), (35, true)]);
        jp_put_interior(&mut img6, 5, &[(6, 30)], 7);
        jp_put_leaf(&mut img6, 6, &[(42, false)]);
        jp_put_leaf(&mut img6, 7, &[(40, false), (41, false)]);
        fs::write("/jpf_m6", &img6)?;
        {
            let db = Database::open("/jpf_m6")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            jp_check_err_want(
                db,
                sql5,
                &[OwnedVal::Int(29), OwnedVal::Int(45)],
                Error::Corrupt,
            )?;
        }
        // (g) Duplicate leaf page (Corrupt) and empty middle leaf (fallback parity).
        let mut img7 = jp_seed_drv("/jpf_m7", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT)")?;
        jp_grow_pages(&mut img7, 5);
        jp_put_interior(&mut img7, 2, &[(4, 30)], 4);
        jp_put_leaf(&mut img7, 4, &[(29, false), (30, false)]);
        fs::write("/jpf_m7", &img7)?;
        {
            let db = Database::open("/jpf_m7")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            jp_check_err_want(
                db,
                sql4,
                &[OwnedVal::Int(29), OwnedVal::Int(35)],
                Error::Corrupt,
            )?;
        }
        let mut img8 = jp_seed_drv("/jpf_m8", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT)")?;
        jp_grow_pages(&mut img8, 6);
        let no_rows: Vec<(u8, bool)> = Vec::new();
        jp_put_interior(&mut img8, 2, &[(4, 30), (5, 40)], 6);
        jp_put_leaf(&mut img8, 4, &[(29, false), (30, false)]);
        jp_put_leaf(&mut img8, 5, &no_rows);
        jp_put_leaf(&mut img8, 6, &[(41, false)]);
        fs::write("/jpf_m8", &img8)?;
        {
            let db = Database::open("/jpf_m8")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let cases: Vec<Vec<OwnedVal>> = vec![vec![OwnedVal::Int(29), OwnedVal::Int(45)]];
            jp_check(db, sql4, &cases)?;
        }
        // (h) Speculative seek_layout failure on a trailing duplicate past range.hi must
        // fall back through TableCursor: bounded scans before the duplicate return the
        // matching rows on both fast_paths = 1 and 0; scans reaching it fail Corrupt.
        let mut img9 = jp_seed_drv("/jpf_m9", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT)")?;
        jp_grow_pages(&mut img9, 5);
        jp_put_interior(&mut img9, 2, &[(4, 30)], 5);
        jp_put_leaf(&mut img9, 4, &[(29, false), (30, false)]);
        jp_put_leaf(
            &mut img9,
            5,
            &[(31, false), (32, false), (33, false), (33, false)],
        );
        fs::write("/jpf_m9", &img9)?;
        {
            let db = Database::open("/jpf_m9")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let mut st = db.prepare(sql4)?;
            let mut ok_h = false;
            let r = 'try_61: {
                let rows = match jc_run_all(db, &mut st, &[OwnedVal::Int(29), OwnedVal::Int(32)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_61 Err(e),
                };
                let fk = jp_cached_outer_fast_kind(&st) == 2;
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_61 Err(e),
                };
                let cases: Vec<Vec<OwnedVal>> = vec![vec![OwnedVal::Int(29), OwnedVal::Int(32)]];
                match jc_check_vs_slow(db, sql4, &mut st, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_61 Err(e),
                };
                ok_h = rows.len() == 4
                    && fk
                    && jc_val_eq(&rows[0][0], &OwnedVal::Int(29))
                    && jc_val_eq(&rows[1][0], &OwnedVal::Int(30))
                    && jc_val_eq(&rows[2][0], &OwnedVal::Int(31))
                    && jc_val_eq(&rows[3][0], &OwnedVal::Int(32));
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = r {
                return Err(e.into());
            }
            assert!(ok_h);
            jp_check_err_want(
                db,
                sql4,
                &[OwnedVal::Int(29), OwnedVal::Int(33)],
                Error::Corrupt,
            )?;
            jp_check_err_want(
                db,
                sql4,
                &[OwnedVal::Int(29), OwnedVal::Int(34)],
                Error::Corrupt,
            )?;
        }
        let mut img10 = jp_seed_drv("/jpf_m10", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT)")?;
        jp_put_leaf(
            &mut img10,
            2,
            &[(29, false), (30, false), (31, false), (31, false)],
        );
        fs::write("/jpf_m10", &img10)?;
        {
            let db = Database::open("/jpf_m10")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let mut st = db.prepare(sql4)?;
            let mut ok_h2 = false;
            let r = 'try_62: {
                let rows = match jc_run_all(db, &mut st, &[OwnedVal::Int(29), OwnedVal::Int(30)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_62 Err(e),
                };
                let fk = jp_cached_outer_fast_kind(&st) == 2;
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_62 Err(e),
                };
                let cases: Vec<Vec<OwnedVal>> = vec![vec![OwnedVal::Int(29), OwnedVal::Int(30)]];
                match jc_check_vs_slow(db, sql4, &mut st, &cases) {
                    Ok(v) => v,
                    Err(e) => break 'try_62 Err(e),
                };
                ok_h2 = rows.len() == 2
                    && fk
                    && jc_val_eq(&rows[0][0], &OwnedVal::Int(29))
                    && jc_val_eq(&rows[1][0], &OwnedVal::Int(30));
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = r {
                return Err(e.into());
            }
            assert!(ok_h2);
            jp_check_err_want(
                db,
                sql4,
                &[OwnedVal::Int(29), OwnedVal::Int(31)],
                Error::Corrupt,
            )?;
            Ok(())
        }
    }
}

#[test]
fn boxed_cachedjoinsteps_and_simple_join_acc_reuse_across_repeated_executions_and_modifiers()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/w9_join", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let n: u64 = 100;
        jc_seed_4way(db, n)?;
        let ni = n as i64;
        // Simple 4-way IPK join (no ORDER BY/LIMIT/OFFSET/DISTINCT/GROUP BY) caches Box<CachedJoinSteps> and reuses JoinPlan.acc.
        let sql_simple = "SELECT t1.a, t1.c, t4.a FROM t1, t2, t3, t4 WHERE t1.a=t2.b AND t2.a=t3.b AND t3.a=t4.b AND t4.a BETWEEN ?1 AND ?2";
        let mut st = db.prepare(sql_simple)?;
        assert!(matches!(st.plan.body, PreparedBody::Join(_)));
        let mut ok = false;
        let r: Result<(), Error> = 'try_63: {
            let r1 = match jc_run_all(db, &mut st, &[OwnedVal::Int(10), OwnedVal::Int(12)]) {
                Ok(v) => v,
                Err(e) => break 'try_63 Err(e),
            };
            let r2 = match jc_run_all(db, &mut st, &[OwnedVal::Int(20), OwnedVal::Int(10)]) {
                Ok(v) => v,
                Err(e) => break 'try_63 Err(e),
            };
            let r3 = match jc_run_all(db, &mut st, &[OwnedVal::Int(50), OwnedVal::Int(50)]) {
                Ok(v) => v,
                Err(e) => break 'try_63 Err(e),
            };
            let cached = match &st.plan.body {
                PreparedBody::Join(plans) => {
                    plans.len() == 1
                        && matches!(plans[0].cached, Some(_))
                        && plans[0].acc.len() == 1
                }
                _ => false,
            };
            ok = cached
                && r1.len() == 3
                && jc_assert_4way_row(&r1, 0, ni, 10, "t1")
                && r2.is_empty()
                && r3.len() == 1
                && jc_assert_4way_row(&r3, 0, ni, 50, "t1");
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = r {
            return Err(e.into());
        }
        assert!(ok);
        // Non-simple joins (DISTINCT, ORDER BY, LIMIT, OFFSET, LIMIT 0) skip Acc reuse and remain exact.
        let sql_mod = "SELECT DISTINCT t1.a, t1.c, t4.a FROM t1, t2, t3, t4 WHERE t1.a=t2.b AND t2.a=t3.b AND t3.a=t4.b AND t4.a BETWEEN 5 AND 8 ORDER BY t4.a DESC LIMIT ?1 OFFSET ?2";
        let mut sm = db.prepare(sql_mod)?;
        let mut okm = false;
        let rm: Result<(), Error> = 'try_64: {
            let m1 = match jc_run_all(db, &mut sm, &[OwnedVal::Int(1), OwnedVal::Int(0)]) {
                Ok(v) => v,
                Err(e) => break 'try_64 Err(e),
            };
            let m2 = match jc_run_all(db, &mut sm, &[OwnedVal::Int(1), OwnedVal::Int(2)]) {
                Ok(v) => v,
                Err(e) => break 'try_64 Err(e),
            };
            let m3 = match jc_run_all(db, &mut sm, &[OwnedVal::Int(0), OwnedVal::Int(0)]) {
                Ok(v) => v,
                Err(e) => break 'try_64 Err(e),
            };
            let no_acc = match &sm.plan.body {
                PreparedBody::Join(plans) => plans.len() == 1 && plans[0].acc.is_empty(),
                _ => false,
            };
            okm = no_acc
                && m1.len() == 1
                && jc_val_eq(&m1[0][2], &OwnedVal::Int(8))
                && m2.len() == 1
                && jc_val_eq(&m2[0][2], &OwnedVal::Int(6))
                && m3.is_empty();
            Ok(())
        };
        checked_finish(sm, db)?;
        if let Err(e) = rm {
            return Err(e.into());
        }
        assert!(okm);
        // Exhausting a .Flat PendingRead (query == .None) transitions to .End and returns .Done cleanly.
        let mut sf = db.prepare("SELECT a, c FROM t1 WHERE a <= 4 ORDER BY c")?;
        let mut okf = false;
        let rf: Result<(), Error> = 'try_65: {
            let mut cnt = 0u64;
            while (match sf.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_65 Err(e),
            }) == StepResult::Row
            {
                cnt += 1;
            }
            okf = cnt == 4
                && (match sf.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_65 Err(e),
                }) == StepResult::Done;
            Ok(())
        };
        checked_finish(sf, db)?;
        if let Err(e) = rf {
            return Err(e.into());
        }
        assert!(okf);
        Ok(())
    }
}

pub fn q_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let r = db.query(sql)?;
    assert!(r.rows.len() == 1 && r.rows[0].vals.len() == 1);
    let OwnedVal::Int(n) = &r.rows[0].vals[0] else {
        return Err(Error::Mismatch);
    };
    Ok(*n)
}

pub fn q_text(db: &mut Database, sql: &str) -> Result<Str, Error> {
    let r = db.query(sql)?;
    assert!(r.rows.len() == 1 && r.rows[0].vals.len() == 1);
    let OwnedVal::Text(b) = &r.rows[0].vals[0] else {
        return Err(Error::Mismatch);
    };
    Ok(bytes_to_str(b).unwrap_or_default())
}

#[test]
fn correlated_scalar_subqueries_defer_runtime_errors_per_correlation_key_b631() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/b631", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE op(k INT); CREATE TABLE op2(k INT); CREATE TABLE op_empty(k INT); CREATE TABLE op_null(k INT); CREATE TABLE op_f(k INT, f INT); INSERT INTO op VALUES (1); INSERT INTO op2 VALUES (2); INSERT INTO op_null VALUES (NULL); INSERT INTO op_f VALUES (1, 1), (2, 0);")?;
        let _ = db.exec("CREATE TABLE ic(k INT, x INT); INSERT INTO ic VALUES (1, 5), (2, -9223372036854775808); CREATE TABLE ic_null(k INT, x INT); INSERT INTO ic_null VALUES (NULL, -9223372036854775808);")?;
        let _ = db.exec("CREATE TABLE oc(id INT, k INT, x INT); INSERT INTO oc VALUES (1, 1, 5), (2, 1, -9223372036854775808); CREATE TABLE oc2(id INT, k INT, x INT); INSERT INTO oc2 VALUES (1, 1, -9223372036854775808), (2, 1, 5);")?;
        let _ = db.exec("CREATE TABLE ic_sum(k INT, x INT); INSERT INTO ic_sum VALUES (1, 5), (2, 9223372036854775807), (2, 1); CREATE TABLE ic_txt(k TEXT COLLATE NOCASE, x INT); INSERT INTO ic_txt VALUES ('A', 7), ('B', -9223372036854775808); CREATE TABLE op_txt(k TEXT COLLATE NOCASE); INSERT INTO op_txt VALUES ('a');")?;
        let _ = db.exec("CREATE TABLE p(id INT, cid INT); INSERT INTO p VALUES (1, 10); CREATE TABLE c(id INT, pid INT, name TEXT, v INT); INSERT INTO c VALUES (10, 1, 'beta', 3), (11, 1, 'alpha', 9);")?;
        // Unmatched projection, WHERE, and ORDER BY overflows do not abort.
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT abs(ic.x) FROM ic WHERE ic.k = op.k) FROM op"
            )?,
            5
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT ic.x FROM ic WHERE ic.k = op.k AND abs(ic.x) > 0) FROM op"
            )?,
            5
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT ic.x FROM ic WHERE abs(ic.x) > 0 AND ic.k = op.k) FROM op"
            )?,
            5
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT ic.x FROM ic WHERE ic.k = op.k ORDER BY abs(ic.x)) FROM op"
            )?,
            5
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT DISTINCT abs(ic.x) FROM ic WHERE ic.k = op.k) FROM op"
            )?,
            5
        );
        // Matched overflows still fail with IntegerOverflow.
        assert!(matches!(
            db.query("SELECT (SELECT abs(ic.x) FROM ic WHERE ic.k = op2.k) FROM op2"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            db.query("SELECT (SELECT abs(ic.x) FROM ic WHERE ic.k = op_f.k) FROM op_f"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op2.k AND abs(ic.x) > 0) FROM op2"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op2.k ORDER BY abs(ic.x)) FROM op2"),
            Err(Error::IntegerOverflow)
        ));
        // Same-key ordering, OFFSET, and DISTINCT parity with SQLite.
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT abs(oc.x) FROM oc WHERE oc.k = op.k) FROM op"
            )?,
            5
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT abs(oc.x) FROM oc WHERE oc.k = op.k ORDER BY oc.rowid) FROM op"
            )?,
            5
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT DISTINCT abs(oc.x) FROM oc WHERE oc.k = op.k) FROM op"
            )?,
            5
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT oc.x FROM oc WHERE oc.k = op.k AND abs(oc.x) > 0) FROM op"
            )?,
            5
        );
        assert!(matches!(
            db.query("SELECT (SELECT abs(oc.x) FROM oc WHERE oc.k = op.k ORDER BY oc.id) FROM op"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(db.query("SELECT (SELECT oc.x FROM oc WHERE oc.k = op.k AND abs(oc.x) > 0 ORDER BY oc.id) FROM op"), Err(Error::IntegerOverflow)));
        assert!(matches!(
            db.query("SELECT (SELECT abs(oc2.x) FROM oc2 WHERE oc2.k = op.k) FROM op"),
            Err(Error::IntegerOverflow)
        ));
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT abs(oc2.x) FROM oc2 WHERE oc2.k = op.k LIMIT 1 OFFSET 1) FROM op"
            )?,
            5
        );
        assert!(matches!(db.query("SELECT (SELECT oc2.x FROM oc2 WHERE oc2.k = op.k AND abs(oc2.x) > 0 LIMIT 1 OFFSET 1) FROM op"), Err(Error::IntegerOverflow)));
        // Empty outer, LIMIT 0, NULL keys, and skipped outer rows stay clean.
        assert_eq!(
            db.query("SELECT (SELECT abs(ic.x) FROM ic WHERE ic.k = op_empty.k) FROM op_empty")?
                .rows
                .len() as u64,
            0
        );
        assert!(null_cell(
            &db.query("SELECT (SELECT abs(ic.x) FROM ic WHERE ic.k = op2.k LIMIT 0) FROM op2")?
                .rows[0]
                .vals[0]
        ));
        assert!(null_cell(&db.query("SELECT (SELECT abs(ic_null.x) FROM ic_null WHERE ic_null.k = op_null.k) FROM op_null")?.rows[0].vals[0]));
        let r_case = db.query("SELECT CASE WHEN op_f.f = 1 THEN (SELECT abs(ic.x) FROM ic WHERE ic.k = op_f.k) ELSE 99 END FROM op_f ORDER BY op_f.k")?;
        assert!(
            r_case.rows.len() == 2
                && matches!(r_case.rows[0].vals[0], OwnedVal::Int(5))
                && matches!(r_case.rows[1].vals[0], OwnedVal::Int(99))
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT abs(ic.x) FROM ic WHERE ic.k = op_f.k) FROM op_f WHERE op_f.f = 1"
            )?,
            5
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT abs(ic.x) FROM ic WHERE ic.k = op_f.k) FROM op_f LIMIT 1"
            )?,
            5
        );
        // Row-scalar with WHERE/ORDER BY overflow, CTE child, and NOCASE text keys.
        assert_eq!(
            q_int(
                db,
                "SELECT (5, 0) = (SELECT ic.x, 0 FROM ic WHERE ic.k = op.k) FROM op"
            )?,
            1
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (5, 0) = (SELECT ic.x, 0 FROM ic WHERE ic.k = op.k AND abs(ic.x) > 0) FROM op"
            )?,
            1
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (5, 0) = (SELECT ic.x, 0 FROM ic WHERE ic.k = op.k ORDER BY abs(ic.x)) FROM op"
            )?,
            1
        );
        assert!(matches!(db.query("SELECT (5, 0) = (SELECT ic.x, 0 FROM ic WHERE ic.k = op2.k AND abs(ic.x) > 0) FROM op2"), Err(Error::IntegerOverflow)));
        assert!(matches!(db.query("SELECT (5, 0) = (SELECT ic.x, 0 FROM ic WHERE ic.k = op2.k ORDER BY abs(ic.x)) FROM op2"), Err(Error::IntegerOverflow)));
        assert_eq!(
            q_int(
                db,
                "WITH w(k, x) AS (SELECT k, x FROM ic) SELECT (SELECT abs(w.x) FROM w WHERE w.k = op.k) FROM op"
            )?,
            5
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT abs(ic_txt.x) FROM ic_txt WHERE ic_txt.k = op_txt.k) FROM op_txt"
            )?,
            7
        );
        // Grouped aggregate correlated scalar subqueries defer per group key.
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT sum(abs(ic.x)) FROM ic WHERE ic.k = op.k) FROM op"
            )?,
            5
        );
        assert!(matches!(
            db.query("SELECT (SELECT sum(abs(ic.x)) FROM ic WHERE ic.k = op2.k) FROM op2"),
            Err(Error::IntegerOverflow)
        ));
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT sum(ic_sum.x) FROM ic_sum WHERE ic_sum.k = op.k) FROM op"
            )?,
            5
        );
        assert!(matches!(
            db.query("SELECT (SELECT sum(ic_sum.x) FROM ic_sum WHERE ic_sum.k = op2.k) FROM op2"),
            Err(Error::IntegerOverflow)
        ));
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT count(*) FROM ic WHERE ic.k = op.k AND abs(ic.x) > 0) FROM op"
            )?,
            1
        );
        assert!(matches!(
            db.query(
                "SELECT (SELECT count(*) FROM ic WHERE ic.k = op2.k AND abs(ic.x) > 0) FROM op2"
            ),
            Err(Error::IntegerOverflow)
        ));
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT count(*) FROM ic_null WHERE ic_null.k = op_null.k AND abs(ic_null.x) > 0) FROM op_null"
            )?,
            0
        );
        // Ordinary calls, concat, LIKE, ORDER BY lower, and prepared bound params keep working.
        assert_eq!(
            &*q_text(
                db,
                "SELECT (SELECT upper(c.name) FROM c WHERE c.id = p.cid) FROM p"
            )?,
            "BETA"
        );
        assert_eq!(
            &*q_text(
                db,
                "SELECT (SELECT c.name || 'x' FROM c WHERE c.id = p.cid) FROM p"
            )?,
            "betax"
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT c.v FROM c WHERE c.pid = p.id AND c.name LIKE 'a%') FROM p"
            )?,
            9
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT c.v FROM c WHERE c.pid = p.id ORDER BY lower(c.name)) FROM p"
            )?,
            9
        );
        let mut st =
            db.prepare("SELECT (SELECT c.v FROM c WHERE c.pid = p.id AND c.v > ?1) FROM p")?;
        let run = 'try_66: {
            match st.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_66 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_66 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_66 Err(e),
                    }) == 9
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_66 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_66 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_66 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_66 Err(e),
                }) == StepResult::Row
                    && null_cell(match st.column(0) {
                        Ok(v) => v,
                        Err(e) => break 'try_66 Err(e),
                    })
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_66 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        let mut sr =
            db.prepare("SELECT (5, 0) = (SELECT ?1, 0 FROM c WHERE c.pid = p.id LIMIT 1) FROM p")?;
        let rrun = 'try_67: {
            match sr.bind(1, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_67 Err(e),
            };
            assert!(
                (match sr.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_67 Err(e),
                }) == StepResult::Row
                    && (match test_integer(&sr, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_67 Err(e),
                    }) == 1
            );
            assert!(
                (match sr.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_67 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(sr, db)?;
        if let Err(e) = rrun {
            return Err(e.into());
        }
        // Aliased fallible expression in WHERE is deferred after alias binding.
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT abs(ic.x) AS ax FROM ic WHERE ic.k = op.k AND ax > 0) FROM op"
            )?,
            5
        );
        assert!(matches!(
            db.query(
                "SELECT (SELECT abs(ic.x) AS ax FROM ic WHERE ic.k = op2.k AND ax > 0) FROM op2"
            ),
            Err(Error::IntegerOverflow)
        ));
        assert_eq!(db.query("SELECT (SELECT abs(ic.x) AS ax FROM ic WHERE ic.k = op_empty.k AND ax > 0) FROM op_empty")?.rows.len() as u64, 0);
        // Nested uncorrelated failing subqueries inside a deferred child stay deferred per key.
        let _ = db.exec("CREATE TABLE op99(k INT); INSERT INTO op99 VALUES (99); CREATE TABLE il(k INT, x INT); INSERT INTO il VALUES (1, -9223372036854775808), (2, 10), (1, 5);")?;
        assert_eq!(db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op_empty.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op_empty")?.rows.len() as u64, 0);
        assert_eq!(db.query("SELECT (SELECT (SELECT abs(-9223372036854775808)) FROM ic WHERE ic.k = op_empty.k) FROM op_empty")?.rows.len() as u64, 0);
        assert!(matches!(db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op"), Err(Error::IntegerOverflow)));
        assert!(null_cell(&db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op99.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op99")?.rows[0].vals[0]));
        assert_eq!(db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op_empty.k AND ic.x IN (SELECT abs(-9223372036854775808))) FROM op_empty")?.rows.len() as u64, 0);
        assert!(matches!(db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op.k AND ic.x IN (SELECT abs(-9223372036854775808))) FROM op"), Err(Error::IntegerOverflow)));
        assert_eq!(db.query("SELECT (SELECT count(*) FROM ic WHERE ic.k = op_empty.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op_empty")?.rows.len() as u64, 0);
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT count(*) FROM ic WHERE ic.k = op99.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op99"
            )?,
            0
        );
        assert!(matches!(db.query("SELECT (SELECT count(*) FROM ic WHERE ic.k = op.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op"), Err(Error::IntegerOverflow)));
        // Compile-time errors inside nested uncorrelated subqueries still fail eagerly.
        assert!(matches!(db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op_empty.k AND (SELECT 1, 2) > 0) FROM op_empty"), Err(Error::Unsupported)));
        assert!(matches!(db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op_empty.k AND (SELECT no_such_col) > 0) FROM op_empty"), Err(Error::NotFound)));
        // Interleaved keys with OFFSET 1 skip only the first matching row per key.
        let r_il = db.query("SELECT op_f.k, (SELECT abs(il.x) FROM il WHERE il.k = op_f.k LIMIT 1 OFFSET 1) FROM op_f ORDER BY op_f.k")?;
        assert!(
            r_il.rows.len() == 2
                && matches!(r_il.rows[0].vals[1], OwnedVal::Int(5))
                && null_cell(&r_il.rows[1].vals[1])
        );
        // Folded CmpCol on a VIRTUAL generated column still defers per key.
        let _ = db.exec("CREATE TABLE ig(k INT, x INT); INSERT INTO ig VALUES (1, 5), (2, -9223372036854775808); ALTER TABLE ig ADD COLUMN g INT AS (abs(x)) VIRTUAL;")?;
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT ig.x FROM ig WHERE ig.k = op.k AND ig.g > 0) FROM op"
            )?,
            5
        );
        assert!(matches!(
            db.query("SELECT (SELECT ig.x FROM ig WHERE ig.k = op2.k AND ig.g > 0) FROM op2"),
            Err(Error::IntegerOverflow)
        ));
        assert_eq!(
            db.query(
                "SELECT (SELECT ig.x FROM ig WHERE ig.k = op_empty.k AND ig.g > 0) FROM op_empty"
            )?
            .rows
            .len() as u64,
            0
        );
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT count(*) FROM ig WHERE ig.k = op.k AND ig.g > 0) FROM op"
            )?,
            1
        );
        assert!(matches!(
            db.query("SELECT (SELECT count(*) FROM ig WHERE ig.k = op2.k AND ig.g > 0) FROM op2"),
            Err(Error::IntegerOverflow)
        ));
        // Double-nested uncorrelated scalar and RowScalar with nested failing subquery stay deferred.
        assert_eq!(db.query("SELECT (SELECT ic.x FROM ic WHERE ic.k = op_empty.k AND (SELECT (SELECT abs(-9223372036854775808))) > 0) FROM op_empty")?.rows.len() as u64, 0);
        assert_eq!(db.query("SELECT (5, 0) = (SELECT ic.x, 0 FROM ic WHERE ic.k = op_empty.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op_empty")?.rows.len() as u64, 0);
        // FTS5 post-MATCH and non-MATCH residual predicates defer per key.
        let _ = db.exec("CREATE TABLE fc(id INTEGER PRIMARY KEY, k TEXT, body TEXT); CREATE VIRTUAL TABLE f USING fts5(k, body, content='fc', content_rowid='id'); INSERT INTO fc VALUES (1, '5', 'hello'), (2, '-9223372036854775808', 'world'), (3, '-9223372036854775808', 'hello'); INSERT INTO f(rowid, k, body) VALUES (1, '5', 'hello'), (2, '-9223372036854775808', 'world'), (3, '-9223372036854775808', 'hello');")?;
        let _ = db.exec("CREATE TABLE op3(k INT); INSERT INTO op3 VALUES (3);")?;
        assert_eq!(db.query("SELECT (SELECT f.rowid FROM f WHERE f.rowid = op_empty.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op_empty")?.rows.len() as u64, 0);
        assert!(matches!(db.query("SELECT (SELECT f.rowid FROM f WHERE f.rowid = op.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op"), Err(Error::IntegerOverflow)));
        assert!(null_cell(&db.query("SELECT (SELECT f.rowid FROM f WHERE f.rowid = op99.k AND (SELECT abs(-9223372036854775808)) > 0) FROM op99")?.rows[0].vals[0]));
        assert_eq!(
            q_int(
                db,
                "SELECT (SELECT f.rowid FROM f WHERE f.rowid = op.k AND f MATCH 'hello' AND abs(CAST(f.k AS INT)) > 0) FROM op"
            )?,
            1
        );
        assert!(matches!(db.query("SELECT (SELECT f.rowid FROM f WHERE f.rowid = op3.k AND f MATCH 'hello' AND abs(CAST(f.k AS INT)) > 0) FROM op3"), Err(Error::IntegerOverflow)));
        assert_eq!(db.query("SELECT (SELECT f.rowid FROM f WHERE f.rowid = op_empty.k AND f MATCH 'hello' AND abs(CAST(f.k AS INT)) > 0) FROM op_empty")?.rows.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn likelihood_requires_bare_real_literal_in_0_0_1_0_and_min_max_accept_all() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT min(ALL 1, 2), max(ALL 1, 2), min(ALL 3, 1, 2), max(ALL 3, 1, 2), min(ALL 'b', 'a'), min(ALL 1, NULL) IS NULL, max(ALL NULL, 2) IS NULL"
            )?,
            "1\t2\t1\t3\ta\t1\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT likelihood(5, 0.0), likelihood(5, 1.0), likelihood(5, 0e0), likelihood(5, 1e0), likelihood(5, .5)"
            )?,
            "5\t5\t5\t5\t5\n"
        );
        assert!(r9_refused("SELECT likelihood(5, 0)"));
        assert!(r9_refused("SELECT likelihood(5, 1)"));
        assert!(r9_refused("SELECT likelihood(5, -0.0)"));
        assert!(r9_refused("SELECT likelihood(5, +0.5)"));
        assert!(r9_refused("SELECT likelihood(5, 1.1)"));
        assert!(r9_refused("SELECT likelihood(5, 0.5 COLLATE BINARY)"));
        assert!(r9_refused("SELECT likelihood(5, 0.5 COLLATE NOCASE)"));
        assert!(r9_refused("SELECT likelihood(5, (0.5 COLLATE BINARY))"));
        Ok(())
    }
}

#[test]
fn lower_using_accepts_case_insensitive_duplicate_columns_in_using_clause() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "CREATE TABLE a(x INT, y INT); CREATE TABLE b(x INT, z INT); INSERT INTO a VALUES(1, 10); INSERT INTO b VALUES(1, 20); SELECT * FROM a JOIN b USING (x, x); SELECT * FROM a JOIN b USING (x, X); SELECT x FROM a JOIN b USING (x, x)"
            )?,
            "1\t10\t20\n1\t10\t20\n1\n"
        );
        Ok(())
    }
}

#[test]
fn correlated_where_accepts_unqualified_inner_columns_across_forms_aliases_shadowing_and_reversed_operands()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/corr_unqual", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE mum(id INTEGER PRIMARY KEY, v TEXT, shared INT, only_m INT); CREATE TABLE kid(parent INTEGER, v TEXT, shared INT, val INT); INSERT INTO mum VALUES (1, 'a', 10, 5), (2, 'b', 20, 6), (3, 'A', 30, 7); INSERT INTO kid VALUES (1, 'a', 99, 100), (1, 'x', 10, 200), (NULL, 'b', 20, 300);"
            ),
            "OK"
        );
        // Core forms: EXISTS, NOT EXISTS, IN, NOT IN, scalar agg, scalar non-agg, RowScalar.
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE NOT EXISTS (SELECT 1 FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id NOT IN (SELECT parent FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT kid.parent FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT max(val) FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 0 = (SELECT count(*) FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY val DESC LIMIT 1) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 100) = (SELECT parent, val FROM kid WHERE parent = mum.id ORDER BY val LIMIT 1) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE val = 200 AND parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id AND val = 200) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = kid.parent AND parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE (\"parent\") = (mum.id)) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE PaReNt = MuM.Id) ORDER BY id"
            ),
            "1"
        );
        // Reversed operands and LHS collation precedence.
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE mum.id = parent) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE NOT EXISTS (SELECT 1 FROM kid WHERE mum.id = parent) ORDER BY id"
            ),
            "2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent FROM kid WHERE mum.id = parent) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT max(val) FROM kid WHERE mum.id = parent) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE ca(x TEXT COLLATE NOCASE); CREATE TABLE cb(y TEXT COLLATE BINARY, val INT); INSERT INTO ca VALUES ('a'), ('c'); INSERT INTO cb VALUES ('A', 77), ('b', 88);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT x FROM ca WHERE EXISTS (SELECT 1 FROM cb WHERE y = ca.x) ORDER BY x"
            ),
            ""
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT x FROM ca WHERE EXISTS (SELECT 1 FROM cb WHERE ca.x = y) ORDER BY x"
            ),
            "a"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT x FROM ca WHERE x IN (SELECT y FROM cb WHERE y = ca.x) ORDER BY x"
            ),
            ""
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT x FROM ca WHERE x IN (SELECT y FROM cb WHERE ca.x = y) ORDER BY x"
            ),
            "a"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT x FROM ca WHERE x NOT IN (SELECT y FROM cb WHERE y = ca.x) ORDER BY x"
            ),
            "a;c"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT x FROM ca WHERE x NOT IN (SELECT y FROM cb WHERE ca.x = y) ORDER BY x"
            ),
            "c"
        );
        // NULL keys and empty inner/outer tables.
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE mn(id INT); INSERT INTO mn VALUES (1), (2), (NULL); CREATE TABLE empty_k(parent INT); CREATE TABLE empty_m(id INT);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mn WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mn.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mn WHERE id IN (SELECT parent FROM kid WHERE parent = mn.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mn WHERE id NOT IN (SELECT parent FROM kid WHERE parent = mn.id) ORDER BY id"
            ),
            "NULL;2"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM empty_k WHERE parent = mum.id)"
            ),
            ""
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE NOT EXISTS (SELECT 1 FROM empty_k WHERE parent = mum.id) ORDER BY id"
            ),
            "1;2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 0 = (SELECT count(*) FROM empty_k WHERE parent = mum.id) ORDER BY id"
            ),
            "1;2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM empty_m WHERE EXISTS (SELECT 1 FROM kid WHERE parent = empty_m.id)"
            ),
            ""
        );
        // Table aliases, outer alias hiding, and SELECT aliases.
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid AS k WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT m.id FROM mum AS m WHERE EXISTS (SELECT 1 FROM kid WHERE parent = m.id) ORDER BY m.id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT m.id FROM mum AS m WHERE EXISTS (SELECT 1 FROM kid AS k WHERE parent = m.id) ORDER BY m.id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT m.id FROM mum AS m WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 2 AS parent FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT max(val) AS parent FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 100 = (SELECT val AS parent FROM kid WHERE parent = mum.id ORDER BY parent ASC LIMIT 1) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val AS parent FROM kid WHERE parent = mum.id ORDER BY parent DESC LIMIT 1) ORDER BY id"
            ),
            "1"
        );
        // Column, self-table, and alias shadowing.
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE shared = mum.shared) ORDER BY id"
            ),
            "1;2"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE mum.shared = shared) ORDER BY id"
            ),
            "1;2"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT m.id FROM mum m WHERE EXISTS (SELECT 1 FROM mum k WHERE id = m.id AND k.id = 2) ORDER BY m.id"
            ),
            "2"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM mum WHERE id = mum.id) ORDER BY id"
            ),
            "1;2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT m.id FROM mum m WHERE EXISTS (SELECT 1 FROM mum m WHERE id = m.id) ORDER BY m.id"
            ),
            "1;2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = kid.parent) ORDER BY id"
            ),
            "1;2;3"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE kid_id(id INT, parent INT); INSERT INTO kid_id VALUES (1, 1), (2, 1);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid_id AS mum WHERE parent = mum.id) ORDER BY id"
            ),
            "1;2;3"
        );
        // Note: partial-alias shadowing where `kid AS mum` lacks `id` resolves `mum.id`
        // outward to outer `mum` ("1") in SQLite, but is a preexisting WHERE-subquery
        // limitation in `bsqlite` (`find_correlation` and `references_outer` treat any
        // qualifier matching the inner source as inner without checking column ownership,
        // returning NotFound for both `parent = mum.id` and `mum.parent = mum.id`).
        // Intentionally not pinned as expected SQLite behavior here.
        // Derived, view, CTE (including inner CTE shadowing base table), main., TVF, sqlite_schema, joins, 3-level.
        assert_eq!(
            &*tp_exec_err(db, "CREATE VIEW kv AS SELECT parent, val FROM kid;"),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kv WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM (SELECT parent FROM kid) WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "WITH k AS (SELECT parent FROM kid) SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM k WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "WITH kid AS (SELECT 2 AS parent) SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "2"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "WITH kid AS (SELECT 2 AS other) SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM main.kid WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (WITH k AS (SELECT parent FROM kid) SELECT 1 FROM k WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (WITH kid AS (SELECT 2 AS parent) SELECT 1 FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "2"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (WITH kid AS (SELECT 2 AS other) SELECT 1 FROM main.kid WHERE parent = mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (WITH k AS (SELECT 2 AS p) SELECT 1 FROM (SELECT p FROM k) WHERE p = mum.id) ORDER BY id"
            ),
            "2"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = main.mum.id) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "WITH mum(id) AS (SELECT 1) SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "WITH mum(id) AS (SELECT 1) SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = main.mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT m.id FROM (SELECT 1 AS id UNION ALL SELECT 2 AS id) AS m WHERE EXISTS (SELECT 1 FROM kid WHERE parent = m.id) ORDER BY m.id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT m1.id FROM mum m1 JOIN mum m2 ON m1.id = m2.id WHERE EXISTS (SELECT 1 FROM kid WHERE parent = m1.id) ORDER BY m1.id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT a.id FROM mum a WHERE EXISTS (SELECT 1 FROM mum b WHERE id = a.id AND EXISTS (SELECT 1 FROM kid WHERE parent = b.id)) ORDER BY a.id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE jt(kind TEXT); INSERT INTO jt VALUES ('integer'), ('text'); CREATE TABLE tn(n TEXT); INSERT INTO tn VALUES ('mum'), ('nope');"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT kind FROM jt WHERE EXISTS (SELECT 1 FROM json_each('[42]') WHERE type = jt.kind) ORDER BY kind"
            ),
            "integer"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT n FROM tn WHERE EXISTS (SELECT 1 FROM sqlite_schema WHERE name = tn.n) ORDER BY n"
            ),
            "mum"
        );
        // rowid / WITHOUT ROWID and literal-named columns ("true").
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE wr(p INT PRIMARY KEY) WITHOUT ROWID; INSERT INTO wr VALUES (1); CREATE TABLE wr_r(rowid INT PRIMARY KEY) WITHOUT ROWID; INSERT INTO wr_r VALUES (2); CREATE TABLE tf(\"true\" INT); INSERT INTO tf VALUES (2);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE rowid = mum.id) ORDER BY id"
            ),
            "1;2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM wr_r WHERE rowid = mum.id) ORDER BY id"
            ),
            "2"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM tf WHERE true = mum.id) ORDER BY id"
            ),
            "2"
        );
        // Other clauses and preserved SELECT-list per-row behavior (mismatched affinity/collation, trigger NEW).
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id, (SELECT max(val) FROM kid WHERE parent = mum.id) AS mv FROM mum WHERE mv > 100 ORDER BY id"
            ),
            "1,200"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id, count(*) FROM mum GROUP BY id HAVING EXISTS (SELECT 1 FROM kid WHERE parent = mum.id) ORDER BY id"
            ),
            "1,1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum ORDER BY (SELECT count(*) FROM kid WHERE parent = mum.id) DESC, id ASC"
            ),
            "1;2;3"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT (SELECT val FROM kid WHERE parent = m.id ORDER BY val LIMIT 1) FROM (SELECT '1' AS id) AS m"
            ),
            "100"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT (SELECT val FROM cb WHERE ca.x = y) FROM ca ORDER BY ca.x"
            ),
            "77;NULL"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE tr_s(x INT); CREATE TABLE tr_u(x INT); INSERT INTO tr_u VALUES (99); CREATE TABLE tr_log(v INT); CREATE TRIGGER tr_sel AFTER INSERT ON tr_s WHEN (SELECT (SELECT max(val) FROM kid WHERE parent = new.x) FROM tr_u AS new) = 200 BEGIN INSERT INTO tr_log VALUES (1); END; INSERT INTO tr_s VALUES (1);"
            ),
            "OK"
        );
        assert_eq!(&*tp_rows(db, "SELECT v FROM tr_log"), "1");
        assert_eq!(&*tp_exec_err(db, "DROP TRIGGER tr_sel;"), "OK");
        // View rename tracking rewrites both unqualified inner and qualified outer columns.
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE rm(id INT); CREATE TABLE rk(parent INT); INSERT INTO rm VALUES (1), (2); INSERT INTO rk VALUES (1); CREATE VIEW rv AS SELECT id FROM rm WHERE EXISTS (SELECT 1 FROM rk WHERE parent = rm.id);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "ALTER TABLE rk RENAME COLUMN parent TO pid; ALTER TABLE rm RENAME COLUMN id TO mid;"
            ),
            "OK"
        );
        assert_eq!(&*tp_rows(db, "SELECT * FROM rv"), "1");
        // Unsupported and invalid queries are refused cleanly.
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE id = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE mum.id = id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM wr WHERE rowid = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE true = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 AS x FROM kid WHERE x = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 2 AS id FROM kid WHERE id = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent < mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent <> mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent IS mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id OR parent = 99)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE NOT (parent = mum.id))"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent COLLATE BINARY = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id COLLATE BINARY)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent + 0 = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE v = mum.v AND parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id AND parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE only_m = 5 AND parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE id = mum.id AND parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (WITH k AS (SELECT 1 AS a) SELECT 1 FROM k WHERE a = mum.id AND only_m = 5)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (WITH k AS (SELECT mum.id AS a) SELECT 1 FROM k WHERE a = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT val FROM kid WHERE parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT DISTINCT parent FROM kid WHERE parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid k1, kid k2 WHERE k1.parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.bogus)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id AND bogus = 1)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = no_such.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id AND parent = no_such.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (WITH kid AS (SELECT 2 AS other) SELECT 1 FROM kid WHERE parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "WITH kid AS (SELECT 2 AS other) SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE bogus = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "DELETE FROM tr_u WHERE EXISTS (SELECT 1 FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id));"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE tr_d(x INT); CREATE TRIGGER tr_dec_u AFTER INSERT ON tr_s BEGIN DELETE FROM tr_d WHERE EXISTS (SELECT 1 FROM tr_u AS new WHERE EXISTS (SELECT 1 FROM tr_u AS v WHERE x = new.x)); END;"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_exec_err(db, "INSERT INTO tr_s VALUES (2);"),
            "ERR:Unsupported"
        );
        assert_eq!(&*tp_exec_err(db, "DROP TRIGGER tr_dec_u;"), "OK");
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE dm(id INT, tag TEXT); INSERT INTO dm VALUES (1, 'a'), (2, 'b'); UPDATE dm SET tag = 'hit' WHERE EXISTS (SELECT 1 FROM kid WHERE parent = dm.id);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(db, "SELECT id, tag FROM dm ORDER BY id"),
            "1,hit;2,b"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "DELETE FROM dm WHERE EXISTS (SELECT 1 FROM kid WHERE parent = dm.id);"
            ),
            "OK"
        );
        assert_eq!(&*tp_rows(db, "SELECT id FROM dm ORDER BY id"), "2");
        // Reversed main. qualifier, nested CTE shadowing outer CTE, and per-row projection fallback with extra outer ref.
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE main.mum.id = parent) ORDER BY id"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "WITH k AS (SELECT 1 AS a, 99 AS secret) SELECT id FROM mum WHERE EXISTS (WITH k AS (SELECT 2 AS a) SELECT 1 FROM k WHERE a = mum.id) ORDER BY id"
            ),
            "2"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "WITH k AS (SELECT 1 AS secret) SELECT id FROM mum WHERE EXISTS (WITH k AS (SELECT 2 AS a) SELECT 1 FROM k WHERE secret = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT (SELECT max(val) FROM kid WHERE parent = mum.id AND mum.only_m = 5) FROM mum ORDER BY id"
            ),
            "200;NULL;NULL"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT (SELECT max(val) FROM kid WHERE parent = mum.id AND only_m = 5) FROM mum ORDER BY id"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT (SELECT value FROM json_each(j) WHERE type = d.kind) FROM (SELECT '[42]' AS j, 'integer' AS kind) d"
            ),
            "42"
        );
        assert_eq!(
            &*tp_prep_err(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id AND val = ?1)"
            ),
            "OK"
        );
        // Decorrelated EXISTS and SelfIn validate the original projection before replacing it with the key.
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT bogus.* FROM kid WHERE parent = mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT bogus.* FROM kid WHERE kid.parent = mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT DISTINCT bogus.* FROM kid WHERE parent = mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_prep_err(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT bogus.* FROM kid WHERE parent = mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT kid.* FROM kid WHERE parent = mum.id)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT k.* FROM kid AS k WHERE parent = mum.id)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT kid.* FROM kid AS k WHERE parent = mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT nonexistent FROM kid WHERE parent = mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT only_m AS x FROM kid WHERE parent = mum.id)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT val AS x FROM kid WHERE parent = mum.id AND x = 200)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT val AS x FROM kid WHERE kid.parent = mum.id AND x = 200)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT DISTINCT val AS x FROM kid WHERE parent = mum.id AND x = 200)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT val AS x FROM kid WHERE parent = mum.id AND x = 999)"
            ),
            ""
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT val AS only_m FROM kid WHERE parent = mum.id AND only_m = 200)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT val AS x FROM kid WHERE parent = mum.id ORDER BY x)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT val AS x FROM kid WHERE parent = mum.id ORDER BY nope)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1, 2 FROM kid WHERE parent = mum.id ORDER BY 2)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1, 2 FROM kid WHERE kid.parent = mum.id ORDER BY 2)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1, 2 FROM kid WHERE parent = mum.id ORDER BY 3)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id ORDER BY 2)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT * FROM kid WHERE parent = mum.id ORDER BY 4)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT * FROM kid WHERE parent = mum.id ORDER BY 5)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 AS a, 2 AS a FROM kid WHERE parent = mum.id ORDER BY a)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT abs(-9223372036854775808) FROM kid WHERE parent = mum.id)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT abs(-9223372036854775808) FROM kid WHERE parent = mum.id ORDER BY 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1, abs(-9223372036854775808) FROM kid WHERE parent = mum.id ORDER BY 2)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id ORDER BY abs(-9223372036854775808))"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT (SELECT abs(-9223372036854775808)) FROM kid WHERE parent = mum.id)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE EXISTS (SELECT (SELECT abs(-9223372036854775808)) AS parent FROM kid WHERE parent = mum.id)"
            ),
            "1"
        );
        assert!(matches!(db.query("SELECT id FROM mum WHERE EXISTS (SELECT abs(-9223372036854775808) AS x FROM kid WHERE parent = mum.id AND x = 1)"), Err(Error::IntegerOverflow)));
        assert!(matches!(db.query("SELECT id FROM mum WHERE EXISTS (SELECT (SELECT abs(-9223372036854775808)) AS x FROM kid WHERE parent = mum.id AND x = 1)"), Err(Error::IntegerOverflow)));
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent AS x FROM kid WHERE parent = mum.id AND x = 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent AS x FROM kid WHERE kid.parent = mum.id AND x = 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent AS x FROM kid WHERE parent = mum.id AND x = 2)"
            ),
            ""
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent AS x FROM kid WHERE parent = mum.id ORDER BY x)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent FROM kid WHERE parent = mum.id ORDER BY 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent FROM kid WHERE parent = mum.id ORDER BY 2)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent FROM kid WHERE parent = mum.id ORDER BY 0)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE id IN (SELECT parent FROM kid WHERE parent = mum.id ORDER BY -1)"
            ),
            "ERR:Sql"
        );
        assert!(matches!(db.query("SELECT id FROM mum WHERE id IN (SELECT parent FROM kid WHERE parent = mum.id ORDER BY abs(-9223372036854775808))"), Err(Error::IntegerOverflow)));
        // Composition with UPDATE target alias.
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE um(id INT, tag TEXT); INSERT INTO um VALUES (1, 'a'), (2, 'b'); UPDATE um AS u SET tag = 'hit' WHERE EXISTS (SELECT 1 FROM kid WHERE parent = u.id);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(db, "SELECT id, tag FROM um ORDER BY id"),
            "1,hit;2,b"
        );
        // P1: lifted SelfIn defers ORDER BY errors per correlation key (never fails on unmatched NULL or non-NULL rows, still fails on matched rows).
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE sm(id INT); CREATE TABLE sk(parent INT, val INT); INSERT INTO sm VALUES (1); INSERT INTO sk VALUES (NULL, -9223372036854775808), (1, 1);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE sk.parent = sm.id ORDER BY abs(val))"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id NOT IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            ""
        );
        assert_eq!(
            &*tp_exec_err(db, "INSERT INTO sk VALUES (2, -9223372036854775808);"),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE sk.parent = sm.id ORDER BY abs(val))"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id NOT IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            ""
        );
        // Unmatched outer NULL and empty outer table do not trigger inner ORDER BY errors.
        assert_eq!(
            &*tp_exec_err(db, "DELETE FROM sm; INSERT INTO sm VALUES (NULL);"),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            ""
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id NOT IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            "NULL"
        );
        assert_eq!(&*tp_exec_err(db, "DELETE FROM sm;"), "OK");
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            ""
        );
        // Unmatched outer non-NULL key with only failing non-matching inner rows.
        assert_eq!(&*tp_exec_err(db, "INSERT INTO sm VALUES (99);"), "OK");
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            ""
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id NOT IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            "99"
        );
        // Matched failing key overflows for both IN and NOT IN (and when a good row precedes the failing row).
        assert_eq!(
            &*tp_exec_err(db, "DELETE FROM sm; INSERT INTO sm VALUES (2);"),
            "OK"
        );
        assert!(matches!(db.query("SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"), Err(Error::IntegerOverflow)));
        assert!(matches!(db.query("SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE sk.parent = sm.id ORDER BY abs(val))"), Err(Error::IntegerOverflow)));
        assert!(matches!(db.query("SELECT id FROM sm WHERE id NOT IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"), Err(Error::IntegerOverflow)));
        assert_eq!(
            &*tp_prep_err(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "DELETE FROM sm; INSERT INTO sm VALUES (1); INSERT INTO sk VALUES (1, -9223372036854775808);"
            ),
            "OK"
        );
        assert!(matches!(db.query("SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"), Err(Error::IntegerOverflow)));
        // Filtered-out failing row and short-circuited outer AND do not overflow.
        assert_eq!(
            &*tp_exec_err(
                db,
                "DELETE FROM sm; INSERT INTO sm VALUES (1), (2); DELETE FROM sk; INSERT INTO sk VALUES (1, -9223372036854775808), (1, 5), (2, -9223372036854775808);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id = 1 AND id IN (SELECT parent FROM sk WHERE parent = sm.id AND val > 0 ORDER BY abs(val))"
            ),
            "1"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "DELETE FROM sk; INSERT INTO sk VALUES (1, 1), (2, -9223372036854775808);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id = 1 AND id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"
            ),
            "1"
        );
        assert!(matches!(db.query("SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(val))"), Err(Error::IntegerOverflow)));
        // Constant failing ORDER BY only fires when at least one inner row matches.
        assert_eq!(
            &*tp_exec_err(
                db,
                "DELETE FROM sm; INSERT INTO sm VALUES (1); DELETE FROM sk;"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(-9223372036854775808))"
            ),
            ""
        );
        assert_eq!(&*tp_exec_err(db, "INSERT INTO sk VALUES (2, 1);"), "OK");
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(-9223372036854775808))"
            ),
            ""
        );
        assert_eq!(&*tp_exec_err(db, "INSERT INTO sk VALUES (1, 1);"), "OK");
        assert!(matches!(db.query("SELECT id FROM sm WHERE id IN (SELECT parent FROM sk WHERE parent = sm.id ORDER BY abs(-9223372036854775808))"), Err(Error::IntegerOverflow)));
        // Deferred error via ORDER BY rowid (moved to row_order, clearing q.order) with failing WHERE after good row.
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE skr(id INTEGER PRIMARY KEY, parent INT, val INT); INSERT INTO skr VALUES (10, 1, 1), (11, 1, -9223372036854775808), (12, 2, -9223372036854775808);"
            ),
            "OK"
        );
        assert!(matches!(db.query("SELECT id FROM sm WHERE id IN (SELECT parent FROM skr WHERE parent = sm.id AND abs(val) > 0 ORDER BY id)"), Err(Error::IntegerOverflow)));
        assert_eq!(&*tp_exec_err(db, "DELETE FROM skr WHERE id = 11;"), "OK");
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM sm WHERE id IN (SELECT parent FROM skr WHERE parent = sm.id AND abs(val) > 0 ORDER BY id)"
            ),
            "1"
        );
        // Non-overflow deferrable ORDER BY error (malformed JSON) and TEXT key handling.
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE sjm(k TEXT); CREATE TABLE sjk(parent TEXT, j TEXT); INSERT INTO sjm VALUES ('a'); INSERT INTO sjk VALUES ('b', 'bad'), ('a', '{}');"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT k FROM sjm WHERE k IN (SELECT parent FROM sjk WHERE parent = sjm.k ORDER BY json(j))"
            ),
            "a"
        );
        assert_eq!(&*tp_exec_err(db, "INSERT INTO sjm VALUES ('b');"), "OK");
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT k FROM sjm WHERE k IN (SELECT parent FROM sjk WHERE parent = sjm.k ORDER BY json(j))"
            ),
            "ERR:Sql"
        );
        // SelfIn collation narrowing: fail closed when deferred error exists under wider where_coll; exact when coll == where_coll.
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE scm(x TEXT COLLATE BINARY); CREATE TABLE sck(y TEXT COLLATE NOCASE, val INT); INSERT INTO scm VALUES ('a'); INSERT INTO sck VALUES ('A', -9223372036854775808);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT x FROM scm WHERE x IN (SELECT y FROM sck WHERE y = scm.x ORDER BY abs(val))"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE scm2(x TEXT COLLATE NOCASE); CREATE TABLE sck2(y TEXT COLLATE BINARY, val INT); INSERT INTO scm2 VALUES ('a'); INSERT INTO sck2 VALUES ('A', -9223372036854775808);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT x FROM scm2 WHERE x IN (SELECT y FROM sck2 WHERE y = scm2.x ORDER BY abs(val))"
            ),
            ""
        );
        assert!(matches!(db.query("SELECT x FROM scm2 WHERE x IN (SELECT y FROM sck2 WHERE scm2.x = y ORDER BY abs(val))"), Err(Error::IntegerOverflow)));
        // P2: Scalar and RowScalar validate ORDER BY ordinals against the original (post-star) width before appending the correlation key.
        assert_eq!(
            &*tp_exec_err(
                db,
                "CREATE TABLE kid1(parent INT); INSERT INTO kid1 VALUES (1); CREATE TABLE kid2(parent INT, val INT); INSERT INTO kid2 VALUES (1, 100), (1, 200);"
            ),
            "OK"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY 1 DESC LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val FROM kid WHERE kid.parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY 0 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY -1 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_prep_err(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val AS x FROM kid WHERE parent = mum.id ORDER BY 1 DESC LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val AS x FROM kid WHERE parent = mum.id ORDER BY x DESC LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val AS x FROM kid WHERE parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 100 = (SELECT val AS \"2\" FROM kid WHERE parent = mum.id ORDER BY \"2\" LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 1 = (SELECT * FROM kid1 WHERE parent = mum.id ORDER BY 1 LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 1 = (SELECT * FROM kid1 WHERE parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 1 = (SELECT k.* FROM kid1 k WHERE parent = mum.id ORDER BY 1 LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 1 = (SELECT k.* FROM kid1 k WHERE parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 100 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY parent, val LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT DISTINCT val FROM kid WHERE parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 200 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY 2 LIMIT 0)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 100 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY 1 DESC LIMIT 1 OFFSET 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 100 = (SELECT val FROM kid WHERE parent = mum.id ORDER BY 2 LIMIT 1 OFFSET 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT parent, val FROM kid WHERE parent = mum.id ORDER BY 2 DESC LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT parent, val FROM kid WHERE parent = mum.id ORDER BY 3 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT parent, val FROM kid WHERE kid.parent = mum.id ORDER BY 3 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT parent, val FROM kid WHERE parent = mum.id ORDER BY 2 DESC, 3 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT parent AS a, val AS b FROM kid WHERE parent = mum.id ORDER BY 2 DESC LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT parent AS a, val AS b FROM kid WHERE parent = mum.id ORDER BY b DESC LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT parent AS a, val AS b FROM kid WHERE parent = mum.id ORDER BY 3 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT * FROM kid2 WHERE parent = mum.id ORDER BY 2 DESC LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT * FROM kid2 WHERE parent = mum.id ORDER BY 3 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT k.* FROM kid2 k WHERE parent = mum.id ORDER BY 2 DESC LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT k.* FROM kid2 k WHERE parent = mum.id ORDER BY 3 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 7) = (SELECT *, 7 FROM kid1 WHERE parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "1"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 7) = (SELECT *, 7 FROM kid1 WHERE parent = mum.id ORDER BY 3 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT parent, val FROM kid WHERE parent = mum.id ORDER BY 3 LIMIT 0)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 1 = (SELECT bogus.* FROM kid WHERE parent = mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 2) = (SELECT bogus.* FROM kid WHERE parent = mum.id)"
            ),
            "ERR:NotFound"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 1 = (SELECT * FROM kid2 WHERE parent = mum.id ORDER BY 3 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 1 = (SELECT * FROM kid2 WHERE parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "ERR:Unsupported"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE (1, 200) = (SELECT * FROM kid WHERE parent = mum.id ORDER BY 2 LIMIT 1)"
            ),
            "ERR:Sql"
        );
        assert_eq!(
            &*tp_rows(
                db,
                "SELECT id FROM mum WHERE 300 = (SELECT sum(val) FROM kid WHERE parent = mum.id)"
            ),
            "1"
        );
        Ok(())
    }
}
