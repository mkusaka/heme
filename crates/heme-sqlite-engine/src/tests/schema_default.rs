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
            let r = db.query(&format!("SELECT {int_expr}"))?;
            assert!(matches!(&r.rows[0].vals[0], OwnedVal::Int(v) if *v == i64::MIN));
        }
        let neg_real: f64 = -9223372036854775808.0;
        let pos_real: f64 = 9223372036854775808.0;
        for (real_expr, want) in [
            ("+(9223372036854775808)".to_string(), pos_real),
            ("-(+9223372036854775808.0)".to_string(), neg_real),
            ("-(+9223372036854775808e0)".to_string(), neg_real),
            ("- -9223372036854775808".to_string(), pos_real),
            ("-(-9223372036854775808)".to_string(), pos_real),
            ("-(-(-9223372036854775808))".to_string(), neg_real),
            (
                "-(9223372036854775808 COLLATE BINARY)".to_string(),
                neg_real,
            ),
            (
                "-(+9223372036854775808 COLLATE BINARY)".to_string(),
                neg_real,
            ),
            ("-(0x8000000000000000 COLLATE BINARY)".to_string(), pos_real),
            (
                "-(+0x8000000000000000 COLLATE BINARY)".to_string(),
                pos_real,
            ),
        ]
        .iter()
        {
            let r = db.query(&format!("SELECT {real_expr}"))?;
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
                db.query(&format!("SELECT {bad_expr}")),
                Err(Error::Sql(..))
            ));
        }
        Ok(())
    }
}

pub fn default_test_repeat(item: &str, n: u64) -> String {
    let mut out = String::with_capacity((n * (item.len() as u64 + 1)) as usize);
    for i in 0u64..n {
        if i > 0 {
            out.push_str(",");
        }
        out.push_str(item);
    }
    out
}
