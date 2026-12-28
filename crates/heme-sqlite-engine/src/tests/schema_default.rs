use super::*;

#[test]
fn parse_default_preserves_hex_provenance_and_rejects_negated_parenthesized_i64_min_hex()
-> TestResult {
    for &bad in [
        "CREATE TABLE t(a DEFAULT (-(0x8000000000000000)), b)",
        "CREATE TABLE t(a DEFAULT (-(+0x8000000000000000)), b)",
        "CREATE TABLE t(a DEFAULT (-(+(0x8000000000000000))), b)",
        "CREATE TABLE t(a DEFAULT (-((0x8000000000000000))), b)",
        "CREATE TABLE t(a DEFAULT (-(0X8000000000000000)), b)",
        "CREATE TABLE t(a DEFAULT (-(-(0x8000000000000000))), b)",
    ]
    .iter()
    {
        let mut pks: Vec<IndexKey> = Vec::new();
        let cols = table_columns(bad, &mut pks);
        assert!(cols.len() == 2 && matches!(cols[0].dflt, Dflt::Expr(_)));
        assert!(matches!(write_table(bad), Err(Error::Sql(..))));
        assert!(matches!(
            write_table_with_key_mode(bad, default_hash_key(), DefaultExprMode::DeferUnsupported),
            Err(Error::Sql(..))
        ));
    }
    let mut pks_ok: Vec<IndexKey> = Vec::new();
    let ok_sql = "CREATE TABLE t(a DEFAULT (-(-9223372036854775808)), b DEFAULT (-(-(-9223372036854775808))), c DEFAULT (-(+9223372036854775808.0)), d DEFAULT (0x8000000000000000), e DEFAULT (+0x8000000000000000), f DEFAULT (+(0x8000000000000000)), g DEFAULT (0X8000000000000000), h DEFAULT (-(0x0000000000000001)), i DEFAULT (-(0x7fffffffffffffff)), j DEFAULT (-(-0x7fffffffffffffff)))";
    let ok_cols = table_columns(ok_sql, &mut pks_ok);
    assert_eq!(ok_cols.len() as u64, 10);
    assert!(matches!(&ok_cols[0].dflt, Dflt::Real(v) if *v == 9223372036854775808.0));
    assert!(matches!(&ok_cols[1].dflt, Dflt::Real(v) if *v == -9223372036854775808.0));
    assert!(matches!(&ok_cols[2].dflt, Dflt::Real(v) if *v == -9223372036854775808.0));
    assert!(matches!(&ok_cols[3].dflt, Dflt::Int(v) if *v == i64::MIN));
    assert!(matches!(&ok_cols[4].dflt, Dflt::Int(v) if *v == i64::MIN));
    assert!(matches!(&ok_cols[5].dflt, Dflt::Int(v) if *v == i64::MIN));
    assert!(matches!(&ok_cols[6].dflt, Dflt::Int(v) if *v == i64::MIN));
    assert!(matches!(&ok_cols[7].dflt, Dflt::Int(v) if *v == -1));
    assert!(matches!(&ok_cols[8].dflt, Dflt::Int(v) if *v == -9223372036854775807));
    assert!(matches!(&ok_cols[9].dflt, Dflt::Int(v) if *v == 9223372036854775807));
    let parsed = write_table(ok_sql)?;
    assert_eq!(parsed.table.cols.len() as u64, 10);
    Ok(())
}

#[test]
fn intminlit_folds_parenthesized_and_unary_plus_decimal_2_63_to_integer_while_rejecting_hex()
-> TestResult {
    let dec_sql = "CREATE TABLE t(a BLOB DEFAULT (-(+9223372036854775808)), b BLOB DEFAULT (-(9223372036854775808)), c BLOB DEFAULT (-(+(+9223372036854775808))), d BLOB DEFAULT (-((9223372036854775808))), e BLOB DEFAULT (+(-(+9223372036854775808))), f BLOB DEFAULT (-(0009223372036854775808)), g BLOB DEFAULT (-(9223_3720_3685_4775_808)), h BLOB DEFAULT (-(-(+9223372036854775808))), i BLOB DEFAULT (-(+9223372036854775808e0)), j BLOB DEFAULT (-+9223372036854775808), k BLOB DEFAULT (+-9223372036854775808), m BLOB DEFAULT (- -9223372036854775808), n REAL DEFAULT -0.0, p REAL DEFAULT (-(0.0)), z INT)";
    let mut pks: Vec<IndexKey> = Vec::new();
    let cols = table_columns(dec_sql, &mut pks);
    assert_eq!(cols.len() as u64, 15);
    for idx in 0..7u64 {
        assert!(matches!(&cols[idx as usize].dflt, Dflt::Int(v) if *v == i64::MIN));
    }
    assert!(matches!(&cols[7].dflt, Dflt::Real(v) if *v == 9223372036854775808.0));
    assert!(matches!(&cols[8].dflt, Dflt::Real(v) if *v == -9223372036854775808.0));
    assert!(matches!(cols[9].dflt, Dflt::Expr(_)));
    assert!(matches!(cols[10].dflt, Dflt::Expr(_)));
    assert!(matches!(cols[11].dflt, Dflt::Expr(_)));
    assert!(matches!(&cols[12].dflt, Dflt::Real(v) if *v == 0.0 && 1.0 / *v < 0.0));
    assert!(matches!(&cols[13].dflt, Dflt::Real(v) if *v == 0.0 && 1.0 / *v < 0.0));
    // Existing bsqlite behavior: `write_table` eagerly rejects negated leading-zero
    // hex 2^63 at DDL time, whereas SQLite 3.55.0 accepts CREATE TABLE and an
    // INSERT supplying `a`, failing only when INSERT evaluates the default.
    let bad_lz = "CREATE TABLE t(a DEFAULT (-(0x00008000000000000000)), b)";
    assert!(matches!(write_table(bad_lz), Err(Error::Sql(..))));
    {
        let _fs = MemRoot::new();

        let path = "/int_min_lit_test.db";
        let db = Database::open_writer(path, "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(dec_sql)?;
        let _ = db.exec("INSERT INTO t(z) VALUES (1)")?;
        let row = db.query("SELECT a, b, c, d, e, f, g, h, i, j, k, m, n, p FROM t")?;
        assert_eq!(row.rows.len() as u64, 1);
        for &idx in [0u64, 1, 2, 3, 4, 5, 6, 9, 10].iter() {
            assert!(matches!(&row.rows[0].vals[idx as usize], OwnedVal::Int(v) if *v == i64::MIN));
        }
        assert!(matches!(&row.rows[0].vals[7], OwnedVal::Real(v) if *v == 9223372036854775808.0));
        assert!(matches!(&row.rows[0].vals[8], OwnedVal::Real(v) if *v == -9223372036854775808.0));
        assert!(matches!(&row.rows[0].vals[11], OwnedVal::Real(v) if *v == 9223372036854775808.0));
        assert!(matches!(&row.rows[0].vals[12], OwnedVal::Real(v) if *v == 0.0 && 1.0 / *v < 0.0));
        assert!(matches!(&row.rows[0].vals[13], OwnedVal::Real(v) if *v == 0.0 && 1.0 / *v < 0.0));
        for &int_expr in [
            "-9223372036854775808",
            "-(+9223372036854775808)",
            "-(9223372036854775808)",
            "-+9223372036854775808",
            "+-9223372036854775808",
            "-(+(+9223372036854775808))",
            "-(0009223372036854775808)",
            "-(+(9223_3720_3685_4775_808))",
            "-+9223_3720_3685_4775_808",
            "-9223372036854775808 COLLATE BINARY",
            "-+9223372036854775808 COLLATE BINARY",
            "-(9223372036854775808) COLLATE BINARY",
            "0x8000000000000000",
        ]
        .iter()
        {
            let r = db.query(&Str::from(format!("SELECT {int_expr}")))?;
            assert!(matches!(&r.rows[0].vals[0], OwnedVal::Int(v) if *v == i64::MIN));
        }
        let neg_real: f64 = -9223372036854775808.0;
        let pos_real: f64 = 9223372036854775808.0;
        for (real_expr, want) in [
            (Str::lit("+(9223372036854775808)"), pos_real),
            (Str::lit("-(+9223372036854775808.0)"), neg_real),
            (Str::lit("-(+9223372036854775808e0)"), neg_real),
            (Str::lit("- -9223372036854775808"), pos_real),
            (Str::lit("-(-9223372036854775808)"), pos_real),
            (Str::lit("-(-(-9223372036854775808))"), neg_real),
            (Str::lit("-(9223372036854775808 COLLATE BINARY)"), neg_real),
            (Str::lit("-(+9223372036854775808 COLLATE BINARY)"), neg_real),
            (Str::lit("-(0x8000000000000000 COLLATE BINARY)"), pos_real),
            (Str::lit("-(+0x8000000000000000 COLLATE BINARY)"), pos_real),
        ]
        .iter()
        {
            let r = db.query(&Str::from(format!("SELECT {real_expr}")))?;
            assert!(matches!(&r.rows[0].vals[0], OwnedVal::Real(v) if *v == *want));
        }
        for &bad_expr in [
            "-0x8000000000000000",
            "-(0x8000000000000000)",
            "-(+0x8000000000000000)",
            "-+0x8000000000000000",
            "+-0x8000000000000000",
            "-0x8000000000000000 COLLATE BINARY",
            "-+0x8000000000000000 COLLATE BINARY",
            "-(0x8000000000000000) COLLATE BINARY",
            "-(0x00008000000000000000)",
        ]
        .iter()
        {
            assert!(matches!(
                db.query(&Str::from(format!("SELECT {bad_expr}"))),
                Err(Error::Sql(..))
            ));
        }
        Ok(())
    }
}

#[test]
fn parse_stored_call_accepts_order_by_in_stored_defaults_views_and_triggers_while_keeping_validation()
-> TestResult {
    for &deferred_ok in ["CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT DEFAULT (group_concat('a' ORDER BY 1)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (my_udf(1 ORDER BY 1)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (my_udf(1, 2 ORDER BY 1 DESC, 2 ASC NULLS LAST)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (my_udf(1 ORDER BY 1 COLLATE NOCASE DESC NULLS FIRST)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (count(ORDER BY 1)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (count(DISTINCT 1 ORDER BY 1)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (count(ALL 1 ORDER BY 1)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (count(DISTINCT ORDER BY 1)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (count(ALL ORDER BY 1)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (my_udf(1 ORDER BY count(1))))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (1 + my_udf(ORDER BY 1)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (\"ORDER\"(1 ORDER BY 1)))", "CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT (\"cast\"(1 ORDER BY 1)))"].iter() {
assert!(matches!(write_table(deferred_ok), Err(Error::Sql(..) | Error::Unsupported)));
let d = write_table_with_key_mode(deferred_ok, default_hash_key(), DefaultExprMode::DeferUnsupported)?;
let mut retained_defer: u64 = 0;
let deferred = ss_default_exprs(&d.table, DefaultExprMode::DeferUnsupported, &mut retained_defer)?;
assert!(deferred.len() == 1 && deferred[0].col == 1 && matches!(deferred[0].state, CompiledDefault::Unsupported));
assert!(retained_defer > 0);
}
    // Malformed ORDER BY, * with ORDER BY, FILTER/OVER, and non-constant terms remain rejected.
    for &rejected in [
        "CREATE TABLE t(x INT DEFAULT (count(* ORDER BY 1)))",
        "CREATE TABLE t(x INT DEFAULT (count(1, ORDER BY 1)))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(ORDER BY)))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY 1,)))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(ORDER)))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1) ORDER BY 1))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY 1 ORDER BY 2)))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY 1) ORDER BY 2))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY 1) FILTER (WHERE 1)))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY 1) OVER ()))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY sum(1) OVER ())))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY x)))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY rowid)))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY ?)))",
        "CREATE TABLE t(x INT DEFAULT (my_udf(1 ORDER BY (SELECT 1))))",
        "CREATE TABLE t(x INT DEFAULT (cast(1 AS INT ORDER BY 1)))",
    ]
    .iter()
    {
        assert!(matches!(
            write_table(rejected),
            Err(Error::Sql(..) | Error::Unsupported)
        ));
        assert!(matches!(
            write_table_with_key_mode(
                rejected,
                default_hash_key(),
                DefaultExprMode::DeferUnsupported
            ),
            Err(Error::Sql(..))
        ));
    }
    // Stored view and trigger validation (.StoredRead) shares parse_stored_call.
    for &view_sql in [
        "CREATE VIEW v AS SELECT count(ORDER BY 1)",
        "CREATE VIEW v AS SELECT group_concat('a' ORDER BY 1)",
        "CREATE VIEW v AS SELECT my_udf(1, 2 ORDER BY 1 DESC)",
        "CREATE VIEW v AS SELECT my_udf(1 ORDER BY x) FROM (SELECT 1 AS x)",
        "CREATE VIEW v AS SELECT my_udf(1 ORDER BY sum(1) OVER ())",
        "CREATE VIEW v AS SELECT count(ORDER BY 1) OVER ()",
        "CREATE VIEW v AS SELECT count(ALL ORDER BY 1) OVER ()",
        "CREATE VIEW v AS SELECT count(1 ORDER BY 1) OVER FROM t",
        "CREATE VIEW v AS SELECT count(1 ORDER BY 1) FILTER (WHERE 1)",
        "CREATE VIEW v AS SELECT my_udf(DISTINCT 1)",
        "CREATE VIEW v AS SELECT my_udf(1 ORDER BY count(DISTINCT 1))",
    ]
    .iter()
    {
        let _ = bind_view(view_sql)?;
    }
    for &bad_view in [
        "CREATE VIEW v AS SELECT my_udf(1 ORDER BY)",
        "CREATE VIEW v AS SELECT count(* ORDER BY 1)",
        "CREATE VIEW v AS SELECT sum(1 ORDER BY 1) OVER ()",
        "CREATE VIEW v AS SELECT count(1 ORDER BY 1) OVER w FROM t WINDOW w AS ()",
        "CREATE VIEW v AS SELECT count(1 ORDER BY 1) FILTER (WHERE 1) OVER ()",
        "CREATE VIEW v AS SELECT my_udf(1, 2 ORDER BY 1) OVER ()",
        "CREATE VIEW v AS SELECT my_udf(1 ORDER BY sum(1 ORDER BY 2) OVER ())",
        "CREATE VIEW v AS SELECT count(DISTINCT ORDER BY 1) OVER ()",
        "CREATE VIEW v AS SELECT count(DISTINCT ORDER BY 1) OVER w FROM t WINDOW w AS ()",
        "CREATE VIEW v AS SELECT count(DISTINCT 1) OVER ()",
        "CREATE VIEW v AS SELECT count(DISTINCT) OVER ()",
        "CREATE VIEW v AS SELECT my_udf(DISTINCT 1 ORDER BY 1) OVER ()",
        "CREATE VIEW v AS SELECT my_udf(1 ORDER BY count(DISTINCT 1) OVER ())",
    ]
    .iter()
    {
        assert!(matches!(bind_view(bad_view), Err(Error::Sql(..))));
    }
    let tid = ObjectRef { rowid: 1 };
    let _ = trigger_header(
        "CREATE TRIGGER tr_ok AFTER INSERT ON t BEGIN SELECT count(ORDER BY 1) OVER (); END",
        tid,
        tid,
    )?;
    for &bad_trig in ["CREATE TRIGGER tr_w1 AFTER INSERT ON t WHEN count(1 ORDER BY 1) OVER () BEGIN SELECT 1; END", "CREATE TRIGGER tr_w2 AFTER INSERT ON t WHEN count(DISTINCT ORDER BY 1) OVER () BEGIN SELECT 1; END", "CREATE TRIGGER tr_b1 AFTER INSERT ON t BEGIN SELECT count(1 ORDER BY 1) OVER (); END"].iter() {
assert!(matches!(trigger_header(bad_trig, tid, tid), Err(Error::Sql(..))));
}
    // Direct ss_default_exprs(.DeferUnsupported) also rejects a non-constant stored ORDER BY term.
    let bad_t = &mut write_table("CREATE TABLE t(id INTEGER PRIMARY KEY, x INT DEFAULT 1)")?.table;
    bad_t.cols[1].dflt = Dflt::Expr(Str::lit("my_udf(1 ORDER BY x)"));
    let mut retained_bad: u64 = 0;
    assert!(matches!(
        ss_default_exprs(bad_t, DefaultExprMode::DeferUnsupported, &mut retained_bad),
        Err(Error::Sql(..))
    ));
    Ok(())
}

pub fn default_test_repeat(item: &str, n: u64) -> Str {
    let mut out = Str::with_capacity((n * (item.len() as u64 + 1)) as usize);
    for i in 0u64..n {
        if i > 0 {
            out.push_str(",");
        }
        out.push_str(item);
    }
    out
}

#[test]
fn parse_stored_call_parse_call_and_parse_aggregate_enforce_call_arg_and_order_by_ceilings()
-> TestResult {
    let a127 = default_test_repeat("1", MAX_CALL_ARGS);
    let a128 = default_test_repeat("1", MAX_CALL_ARGS + 1);
    let c127 = default_test_repeat("65", MAX_CALL_ARGS);
    let c128 = default_test_repeat("65", MAX_CALL_ARGS + 1);
    let o2000 = default_test_repeat("1", MAX_CALL_ORDER_TERMS);
    let o2001 = default_test_repeat("1", MAX_CALL_ORDER_TERMS + 1);
    let tid = ObjectRef { rowid: 1 };
    // Views (.StoredRead): 127 args and 2,000 non-zero-arg ORDER BY terms pass; zero-arg ORDER BY stays uncapped.
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT my_udf({a127})"
        ))),
        Ok(_)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT my_udf({a127} ORDER BY 1)"
        ))),
        Ok(_)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT my_udf({a127} ORDER BY {o2000})"
        ))),
        Ok(_)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT count(1 ORDER BY {o2000})"
        ))),
        Ok(_)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT count(ORDER BY {o2001})"
        ))),
        Ok(_)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT count(DISTINCT ORDER BY {o2001})"
        ))),
        Ok(_)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT count(ALL ORDER BY {o2001})"
        ))),
        Ok(_)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT my_udf({a128})"
        ))),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT my_udf({a128} ORDER BY 1)"
        ))),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT count(1 ORDER BY {o2001})"
        ))),
        Err(Error::Sql(..))
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v AS SELECT my_udf({a127} ORDER BY {o2001})"
        ))),
        Err(Error::Sql(..))
    ));
    // Triggers (.StoredRead): 127/128 arg boundary hits MAX_CALL_ARGS in both body and WHEN
    // (2,000+ ORDER BY terms are already blocked earlier by trigger_tokens' 960-token cap).
    assert!(matches!(
        trigger_header(
            &Str::from(format!(
                "CREATE TRIGGER tr_ok AFTER INSERT ON t BEGIN SELECT my_udf({a127} ORDER BY 1); END"
            )),
            tid,
            tid
        ),
        Ok(_)
    ));
    assert!(matches!(
        trigger_header(
            &Str::from(format!(
                "CREATE TRIGGER tr_w_ok AFTER INSERT ON t WHEN my_udf({a127} ORDER BY 1) BEGIN SELECT 1; END"
            )),
            tid,
            tid
        ),
        Ok(_)
    ));
    assert!(matches!(
        trigger_header(
            &Str::from(format!(
                "CREATE TRIGGER tr_a AFTER INSERT ON t BEGIN SELECT my_udf({a128} ORDER BY 1); END"
            )),
            tid,
            tid
        ),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        trigger_header(
            &Str::from(format!(
                "CREATE TRIGGER tr_w_a AFTER INSERT ON t WHEN my_udf({a128} ORDER BY 1) BEGIN SELECT 1; END"
            )),
            tid,
            tid
        ),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        trigger_header(
            &Str::from(format!(
                "CREATE TRIGGER tr_o AFTER INSERT ON t BEGIN SELECT count(1 ORDER BY {o2001}); END"
            )),
            tid,
            tid
        ),
        Err(Error::ResourceLimit)
    ));
    // Deferred stored defaults (.StoredDefault) and catalog_error admission.
    assert!(matches!(
        write_table_with_key_mode(
            &Str::from(format!("CREATE TABLE t(x INT DEFAULT (my_udf({a127})))")),
            default_hash_key(),
            DefaultExprMode::DeferUnsupported
        ),
        Ok(_)
    ));
    assert!(matches!(
        write_table_with_key_mode(
            &Str::from(format!(
                "CREATE TABLE t(x INT DEFAULT (my_udf({a127} ORDER BY {o2000})))"
            )),
            default_hash_key(),
            DefaultExprMode::DeferUnsupported
        ),
        Ok(_)
    ));
    assert!(matches!(
        write_table_with_key_mode(
            &Str::from(format!(
                "CREATE TABLE t(x INT DEFAULT (count(ORDER BY {o2001})))"
            )),
            default_hash_key(),
            DefaultExprMode::DeferUnsupported
        ),
        Ok(_)
    ));
    assert!(matches!(
        write_table_with_key_mode(
            &Str::from(format!("CREATE TABLE t(x INT DEFAULT (my_udf({a128})))")),
            default_hash_key(),
            DefaultExprMode::DeferUnsupported
        ),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        write_table_with_key_mode(
            &Str::from(format!(
                "CREATE TABLE t(x INT DEFAULT (my_udf({a128} ORDER BY 1)))"
            )),
            default_hash_key(),
            DefaultExprMode::DeferUnsupported
        ),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        write_table_with_key_mode(
            &Str::from(format!("CREATE TABLE t(x TEXT DEFAULT (char({c128})))")),
            default_hash_key(),
            DefaultExprMode::DeferUnsupported
        ),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        write_table_with_key_mode(
            &Str::from(format!(
                "CREATE TABLE t(x INT DEFAULT (count(1 ORDER BY {o2001})))"
            )),
            default_hash_key(),
            DefaultExprMode::DeferUnsupported
        ),
        Err(Error::Sql(..))
    ));
    assert!(matches!(
        catalog_error(Error::ResourceLimit),
        Error::ResourceLimit
    ));
    // Non-call expression lists (IN, VALUES, row tuples) remain unaffected by MAX_CALL_ARGS.
    assert!(matches!(
        parse_read(
            Str::from(format!("SELECT 1 WHERE 1 IN ({a128})")).as_bytes(),
            &[],
            None
        ),
        Ok(_)
    ));
    assert!(matches!(
        bind_view(&Str::from(format!(
            "CREATE VIEW v_in AS SELECT 1 WHERE 1 IN ({a128})"
        ))),
        Ok(_)
    ));
    assert!(matches!(
        parse_read(Str::from(format!("VALUES ({a128})")).as_bytes(), &[], None),
        Ok(_)
    ));
    assert!(matches!(
        parse_read(
            Str::from(format!("SELECT ({a128}) = ({a128})")).as_bytes(),
            &[],
            None
        ),
        Ok(_)
    ));
    // Strict CREATE TABLE + catalog reload via Database.open_writer (scalar char and variadic min/max)
    // and direct ss_default_exprs: user DDL rejects 128 args as .ResourceLimit, never .Corrupt.
    let char_t =
        &mut write_table("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT DEFAULT 'a')")?.table;
    char_t.cols[1].dflt = Dflt::Expr(Str::from(format!("char({c128})")));
    let mut retained_c: u64 = 0;
    assert!(matches!(
        ss_default_exprs(char_t, DefaultExprMode::DeferUnsupported, &mut retained_c),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        parse_read(
            Str::from(format!("SELECT char({c128})")).as_bytes(),
            &[],
            None
        ),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        parse_read(
            Str::from(format!("SELECT min({a128})")).as_bytes(),
            &[],
            None
        ),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        parse_read(
            Str::from(format!("SELECT max({a128})")).as_bytes(),
            &[],
            None
        ),
        Err(Error::ResourceLimit)
    ));
    {
        let _fs = MemRoot::new();

        {
            let db = Database::open_writer("/dt_arg_cap.db", "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec(&Str::from(format!(
                "CREATE TABLE t_ok(x TEXT DEFAULT (char({c127})))"
            )))?;
            let _ = db.exec("INSERT INTO t_ok DEFAULT VALUES")?;
            let rs = db.query("SELECT length(x) FROM t_ok")?;
            assert!(rs.rows.len() == 1 && matches!(rs.rows[0].vals[0], OwnedVal::Int(127)));
            let _ = db.exec(&Str::from(format!(
                "CREATE TABLE t_mm(a INT DEFAULT (min({a127})), b INT DEFAULT (max({a127})))"
            )))?;
            let _ = db.exec("INSERT INTO t_mm DEFAULT VALUES")?;
            assert!(matches!(
                db.exec(&Str::from(format!(
                    "CREATE TABLE t_bad_udf127(x INT DEFAULT (my_udf({a127})))"
                ))),
                Err(Error::Sql(..))
            ));
            assert!(matches!(
                db.exec(&Str::from(format!(
                    "CREATE TABLE t_bad_c(x TEXT DEFAULT (char({c128})))"
                ))),
                Err(Error::ResourceLimit)
            ));
            assert!(matches!(
                db.exec(&Str::from(format!(
                    "CREATE TABLE t_bad_min(x INT DEFAULT (min({a128})))"
                ))),
                Err(Error::ResourceLimit)
            ));
            assert!(matches!(
                db.exec(&Str::from(format!(
                    "CREATE TABLE t_bad_max(x INT DEFAULT (max({a128})))"
                ))),
                Err(Error::ResourceLimit)
            ));
            assert!(matches!(
                db.exec(&Str::from(format!(
                    "CREATE TABLE t_bad_udf(x INT DEFAULT (my_udf({a128})))"
                ))),
                Err(Error::ResourceLimit)
            ));
            assert!(matches!(
                db.exec(&Str::from(format!(
                    "ALTER TABLE t_ok ADD COLUMN y TEXT DEFAULT (char({c128}))"
                ))),
                Err(Error::ResourceLimit)
            ));
            let chk = db.query("SELECT count(*) FROM sqlite_schema WHERE name LIKE 't_bad_%'")?;
            assert!(chk.rows.len() == 1 && matches!(chk.rows[0].vals[0], OwnedVal::Int(0)));
        }
        {
            let db2 = Database::open_writer("/dt_arg_cap.db", "")?;
            let mut db2_scope = Scoped::new(db2, Database::close);
            let db2 = &mut *db2_scope;
            let rs2 = db2.query("SELECT length(x) FROM t_ok")?;
            assert!(rs2.rows.len() == 1 && matches!(rs2.rows[0].vals[0], OwnedVal::Int(127)));
            let rm2 = db2.query("SELECT a, b FROM t_mm")?;
            assert!(
                rm2.rows.len() == 1
                    && matches!(rm2.rows[0].vals[0], OwnedVal::Int(1))
                    && matches!(rm2.rows[0].vals[1], OwnedVal::Int(1))
            );
        }
    }
    // Strict defaults and live aggregate parsing (parse_aggregate -> parse_agg_order_by):
    // valid ordered aggregates parse and then fail .Unsupported via q.has_ordered_agg,
    // whereas > MAX_CALL_ORDER_TERMS on a non-zero-arg call fails .Sql during parsing.
    assert!(matches!(
        parse_read(
            Str::from(format!("SELECT count(1 ORDER BY {o2000})")).as_bytes(),
            &[],
            None
        ),
        Err(Error::Unsupported)
    ));
    assert!(matches!(
        parse_read(
            Str::from(format!("SELECT count(ORDER BY {o2001})")).as_bytes(),
            &[],
            None
        ),
        Err(Error::Unsupported)
    ));
    assert!(matches!(
        parse_read(
            Str::from(format!("SELECT count(1 ORDER BY {o2001})")).as_bytes(),
            &[],
            None
        ),
        Err(Error::Sql(..))
    ));
    assert!(matches!(
        write_table(&Str::from(format!(
            "CREATE TABLE t(x INT DEFAULT (count(1 ORDER BY {o2000})))"
        ))),
        Err(Error::Unsupported)
    ));
    assert!(matches!(
        write_table(&Str::from(format!(
            "CREATE TABLE t(x INT DEFAULT (count(1 ORDER BY {o2001})))"
        ))),
        Err(Error::Sql(..))
    ));
    Ok(())
}
