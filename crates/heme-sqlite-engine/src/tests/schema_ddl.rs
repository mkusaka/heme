use super::*;

// ---- DDL metadata: strict CREATE TABLE / INDEX parsing -------------------
pub fn dt_unsupported(sql: &str) -> bool {
    match 'try_1: {
        let _ = match write_table(sql) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Error::Unsupported) => true,
        Err(e) => {
            error_text(e);
            false
        }
    }
}

pub fn dt_sql(sql: &str) -> bool {
    match 'try_2: {
        let _ = match write_table(sql) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Error::Sql(..)) => true,
        Err(e) => {
            error_text(e);
            false
        }
    }
}

pub fn dt_index_unsupported(table: &Table, sql: &str) -> bool {
    match 'try_3: {
        let _ = match write_index(sql, table) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Error::Unsupported) => true,
        Err(e) => {
            error_text(e);
            false
        }
    }
}

pub fn dt_index_sql(table: &Table, sql: &str) -> bool {
    match 'try_4: {
        let _ = match write_index(sql, table) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Error::Sql(..)) => true,
        Err(e) => {
            error_text(e);
            false
        }
    }
}

#[test]
fn write_table_canonicalizes_if_not_exists_and_main_and_keeps_the_column_text() -> TestResult {
    let d = write_table("CREATE TABLE IF NOT EXISTS main.\"Foo\" (\n  a INTEGER,\n  b TEXT\n)")?;
    assert_eq!(&*d.table.name, "Foo");
    assert_eq!(
        &*d.table.sql,
        "CREATE TABLE \"Foo\" (\n  a INTEGER,\n  b TEXT\n)"
    );
    assert_eq!(d.table.root, 0);
    assert_eq!(d.table.cols.len() as u64, 2);
    assert_eq!(&*d.table.cols[0].name, "a");
    Ok(())
}

#[test]
fn write_table_reports_not_null_defaults_and_check_text_in_declaration_order() -> TestResult {
    let d = write_table(
        "CREATE TABLE t(a INTEGER NOT NULL, b TEXT DEFAULT 'x' CHECK (length(b) > 1), c REAL DEFAULT -1.5, d INTEGER DEFAULT NULL, CHECK (a > 0))",
    )?;
    assert!(d.required[0]);
    assert!(!d.required[1]);
    assert!(!d.required[2]);
    assert!(!d.required[3]);
    assert_eq!(d.checks.len() as u64, 2);
    assert_eq!(&*d.checks[0], "length(b) > 1");
    assert_eq!(&*d.checks[1], "a > 0");
    assert!(matches!(&d.table.cols[1].dflt, Dflt::Text(s) if s == "x"));
    assert!(matches!(&d.table.cols[2].dflt, Dflt::Real(f) if *f == -1.5));
    assert!(matches!(d.table.cols[3].dflt, Dflt::Null));
    Ok(())
}

#[test]
fn an_integer_primary_key_is_the_rowid_alias_with_no_index_and_no_required_flag() -> TestResult {
    let d = write_table("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT)")?;
    assert!(matches!(d.table.rowid_alias, Some(0)));
    assert_eq!(d.primary.len() as u64, 0);
    assert_eq!(d.autos.len() as u64, 0);
    assert!(!d.required[0]);
    assert!(!d.required[1]);
    Ok(())
}

#[test]
fn integer_primary_key_desc_is_an_indexed_key_not_a_rowid_alias() -> TestResult {
    let d = write_table("CREATE TABLE t(id INTEGER PRIMARY KEY DESC)")?;
    assert!(matches!(d.table.rowid_alias, None));
    assert_eq!(d.primary.len() as u64, 1);
    assert!(d.primary[0].desc);
    assert_eq!(d.autos.len() as u64, 1);
    assert_eq!(&*d.autos[0].name, "sqlite_autoindex_t_1");
    assert!(d.autos[0].unique);
    assert_eq!(&*d.autos[0].sql, "");
    assert_eq!(d.autos[0].root, 0);
    Ok(())
}

#[test]
fn uniques_before_a_matching_primary_key_are_absorbed_and_keep_their_number() -> TestResult {
    let d = write_table("CREATE TABLE t(a INT, b INT, UNIQUE(a), UNIQUE(b), PRIMARY KEY(a))")?;
    assert_eq!(d.autos.len() as u64, 2);
    assert_eq!(&*d.autos[0].name, "sqlite_autoindex_t_1");
    assert_eq!(d.autos[0].layout.keys[0].column, 0);
    assert_eq!(&*d.autos[1].name, "sqlite_autoindex_t_2");
    assert_eq!(d.autos[1].layout.keys[0].column, 1);
    assert_eq!(d.primary.len() as u64, 1);
    Ok(())
}

#[test]
fn without_rowid_primary_key_occupies_a_number_but_stores_no_index_row() -> TestResult {
    let d = write_table(
        "CREATE TABLE t(a INT, b INT, UNIQUE(a), UNIQUE(b), PRIMARY KEY(a)) WITHOUT ROWID",
    )?;
    assert!(d.table.without_rowid);
    assert_eq!(d.autos.len() as u64, 1);
    assert_eq!(&*d.autos[0].name, "sqlite_autoindex_t_2");
    assert_eq!(d.autos[0].layout.keys[0].column, 1);
    assert_eq!(d.primary.len() as u64, 1);
    assert_eq!(d.primary[0].column, 0);
    Ok(())
}

#[test]
fn an_absorbed_unique_keeps_its_sort_direction_for_the_primary_key() -> TestResult {
    let d = write_table("CREATE TABLE t(a INT, UNIQUE(a DESC), PRIMARY KEY(a))")?;
    assert_eq!(d.autos.len() as u64, 1);
    assert!(d.primary[0].desc);
    assert!(d.autos[0].layout.keys[0].desc);
    Ok(())
}

#[test]
fn without_rowid_slots_put_the_primary_key_first_and_keep_collation_and_desc() -> TestResult {
    let d = write_table(
        "CREATE TABLE t(a TEXT COLLATE RTRIM, b INT, c TEXT, PRIMARY KEY(c ASC, b DESC)) WITHOUT ROWID",
    )?;
    assert_eq!(d.table.cols[0].slot, 2);
    assert_eq!(d.table.cols[1].slot, 1);
    assert_eq!(d.table.cols[2].slot, 0);
    assert_eq!(d.primary.len() as u64, 2);
    assert_eq!(d.primary[0].column, 2);
    assert_eq!(d.primary[1].column, 1);
    assert!(d.primary[1].desc);
    assert!(matches!(d.primary[0].coll, Collation::Binary));
    Ok(())
}

#[test]
fn a_duplicate_unique_index_is_dropped_without_consuming_a_number() -> TestResult {
    let d = write_table("CREATE TABLE t(a INT, b INT, UNIQUE(a), UNIQUE(b), UNIQUE(a DESC))")?;
    assert_eq!(d.autos.len() as u64, 2);
    assert_eq!(&*d.autos[0].name, "sqlite_autoindex_t_1");
    assert_eq!(&*d.autos[1].name, "sqlite_autoindex_t_2");
    Ok(())
}

#[test]
fn a_unique_on_an_integer_primary_key_column_survives_the_rowid_alias() -> TestResult {
    let d = write_table("CREATE TABLE t(a INTEGER PRIMARY KEY, UNIQUE(a))")?;
    assert!(matches!(d.table.rowid_alias, Some(0)));
    assert_eq!(d.primary.len() as u64, 0);
    assert_eq!(d.autos.len() as u64, 1);
    assert_eq!(&*d.autos[0].name, "sqlite_autoindex_t_1");
    Ok(())
}

#[test]
fn a_non_integer_primary_key_on_a_rowid_table_stays_nullable_and_indexed() -> TestResult {
    let d = write_table("CREATE TABLE t(a TEXT PRIMARY KEY)")?;
    assert!(matches!(d.table.rowid_alias, None));
    assert!(!d.required[0]);
    assert_eq!(d.autos.len() as u64, 1);
    assert_eq!(d.primary.len() as u64, 1);
    Ok(())
}

#[test]
fn strict_requires_a_known_type_marks_key_columns_required_and_maps_any_to_blob() -> TestResult {
    let d = write_table("CREATE TABLE t(a INT PRIMARY KEY, b ANY) STRICT")?;
    assert!(d.required[0]);
    assert!(matches!(d.table.cols[1].affinity, Affinity::Blob));
    assert!(dt_sql("CREATE TABLE t(a VARCHAR) STRICT"));
    assert!(dt_sql("CREATE TABLE t(a) STRICT"));
    Ok(())
}

#[test]
fn write_index_canonicalizes_and_keeps_key_direction_and_collation() -> TestResult {
    let d = write_table("CREATE TABLE \"T\"(a TEXT COLLATE NOCASE, b INT)")?;
    let ix = write_index(
        "CREATE UNIQUE INDEX IF NOT EXISTS main.\"Ix\" ON \"T\" (b DESC, a COLLATE BINARY ASC)",
        &d.table,
    )?;
    assert_eq!(&*ix.name, "Ix");
    assert_eq!(&*ix.table, "T");
    assert!(ix.unique);
    assert_eq!(ix.root, 0);
    assert_eq!(
        &*ix.sql,
        "CREATE UNIQUE INDEX \"Ix\" ON \"T\" (b DESC, a COLLATE BINARY ASC)"
    );
    assert_eq!(ix.layout.arity, 2);
    assert_eq!(ix.layout.keys[0].column, 1);
    assert!(ix.layout.keys[0].desc);
    assert_eq!(ix.layout.keys[1].column, 0);
    assert!(matches!(ix.layout.keys[1].coll, Collation::Binary));
    Ok(())
}

#[test]
fn write_index_accepts_partial_indexes_and_refuses_expression_indexes() -> TestResult {
    let d = write_table("CREATE TABLE t(a INT, b INT)")?;
    let partial = write_index("CREATE INDEX i ON t(a) WHERE a > 0", &d.table)?;
    assert_eq!(&*partial.predicate, "a > 0");
    assert_eq!(&*partial.sql, "CREATE INDEX i ON t(a) WHERE a > 0");
    assert!(dt_index_unsupported(&d.table, "CREATE INDEX i ON t(a + 1)"));
    assert!(dt_index_unsupported(
        &d.table,
        "CREATE INDEX i ON t(lower(a))"
    ));
    assert!(dt_index_unsupported(
        &d.table,
        "CREATE INDEX i ON t(a COLLATE FOO)"
    ));
    Ok(())
}

#[test]
fn write_index_rejects_empty_or_whitespace_only_where_predicates() -> TestResult {
    let d = write_table("CREATE TABLE t(a INT)")?;
    assert!(dt_index_sql(&d.table, "CREATE INDEX i ON t(a) WHERE"));
    assert!(dt_index_sql(&d.table, "CREATE INDEX i ON t(a) WHERE;"));
    assert!(dt_index_sql(&d.table, "CREATE INDEX i ON t(a) WHERE   "));
    assert!(dt_index_sql(&d.table, "CREATE INDEX i ON t(a) WHERE   ;"));
    assert!(dt_index_sql(
        &d.table,
        "CREATE INDEX i ON t(a) WHERE \t\n ;"
    ));
    let partial = write_index("CREATE INDEX i ON t(a) WHERE a > 1   ;", &d.table)?;
    assert_eq!(&*partial.predicate, "a > 1");
    assert_eq!(&*partial.sql, "CREATE INDEX i ON t(a) WHERE a > 1");
    Ok(())
}

#[test]
fn unsupported_index_expressions_are_not_missing_columns_in_a_valid_catalog() -> TestResult {
    let d = write_table("CREATE TABLE t(a TEXT)")?;
    for &term in [
        "lower(a)",
        "lower /* gap */ (a)",
        "true",
        "FALSE",
        "\"missing\" COLLATE NOCASE DESC",
    ]
    .iter()
    {
        assert!(dt_index_unsupported(
            &d.table,
            &Str::from(format!("CREATE INDEX i ON t({term})"))
        ));
    }
    for &term in ["lower", "missing", "[missing]", "`missing`"].iter() {
        assert!(dt_index_sql(
            &d.table,
            &Str::from(format!("CREATE INDEX i ON t({term})"))
        ));
    }
    let ix = write_index("CREATE INDEX i ON t(\"a\" DESC)", &d.table)?;
    assert_eq!(ix.layout.keys[0].column, 0);
    assert!(ix.layout.keys[0].desc);
    Ok(())
}

#[test]
fn a_plain_index_keeps_its_canonical_prefix_and_key_layout() -> TestResult {
    let d = write_table("CREATE TABLE t(a TEXT COLLATE NOCASE, b INT)")?;
    let ix = write_index(
        "CREATE INDEX IF NOT EXISTS main.i ON t(a DESC, b)",
        &d.table,
    )?;
    assert_eq!(&*ix.sql, "CREATE INDEX i ON t(a DESC, b)");
    assert!(!ix.unique);
    assert_eq!(ix.layout.keys[0].column, 0);
    assert!(matches!(ix.layout.keys[0].coll, Collation::NoCase));
    assert!(ix.layout.keys[0].desc);
    assert_eq!(ix.layout.keys[1].column, 1);
    Ok(())
}

#[test]
fn write_index_validates_the_table_and_column_names() -> TestResult {
    let d = write_table("CREATE TABLE t(a INT)")?;
    assert!(dt_index_sql(&d.table, "CREATE INDEX i ON other(a)"));
    assert!(dt_index_sql(&d.table, "CREATE INDEX i ON t(missing)"));
    assert!(dt_index_sql(&d.table, "CREATE INDEX i ON main.t(a)"));
    Ok(())
}

#[test]
fn write_table_refuses_unsupported_constraints_instead_of_approximating_them() -> TestResult {
    assert!(
        write_table("CREATE TABLE t(a INT, b INT GENERATED ALWAYS AS (1) VIRTUAL)")?
            .table
            .cols[1]
            .generated_virtual
    );
    assert!(
        write_table("CREATE TABLE t(a INT, b INT AS (1))")?
            .table
            .cols[1]
            .generated
    );
    assert!(write_table("CREATE TABLE t(a INT REFERENCES other(x))")?.has_references);
    assert!(
        write_table("CREATE TABLE t(a INT, FOREIGN KEY(a) REFERENCES other(x))")?.has_references
    );
    assert!(dt_sql("CREATE TABLE t(a INT REFERENCES other(x,y))"));
    assert!(dt_sql(
        "CREATE TABLE t(a INT, FOREIGN KEY(b) REFERENCES other(x))"
    ));
    assert!(matches!(
        write_table("CREATE TABLE t(a INTEGER PRIMARY KEY AUTOINCREMENT)")?
            .table
            .autoincrement,
        Some(0)
    ));
    assert!(dt_sql(
        "CREATE TABLE t(a INT, b INT, PRIMARY KEY(a) AUTOINCREMENT)"
    ));
    assert!(dt_unsupported("CREATE TABLE t(a INT COLLATE FOO)"));
    let clock = write_table("CREATE TABLE t(a INT DEFAULT CURRENT_TIMESTAMP)")?;
    assert!(matches!(clock.table.cols[0].dflt, Dflt::CurrentTimestamp));
    let expr_dflt = write_table("CREATE TABLE t(a INT DEFAULT (1 + 2))")?;
    assert!(matches!(&expr_dflt.table.cols[0].dflt, Dflt::Expr(e) if e == "1 + 2"));
    assert!(dt_unsupported("CREATE TEMP TABLE t(a INT)"));
    assert!(dt_unsupported("CREATE TABLE t AS SELECT 1"));
    Ok(())
}

#[test]
fn write_table_refuses_malformed_definitions() -> TestResult {
    assert!(dt_sql("CREATE TABLE t(a INT, a TEXT)"));
    assert!(dt_sql(
        "CREATE TABLE t(a INT PRIMARY KEY, b INT PRIMARY KEY)"
    ));
    assert!(dt_sql(
        "CREATE TABLE t(a INT, b INT, PRIMARY KEY(a), PRIMARY KEY(b))"
    ));
    assert!(dt_sql("CREATE TABLE t(a INT) WITHOUT ROWID"));
    assert!(dt_sql("CREATE TABLE t(a INT DEFAULT 1 + 2)"));
    assert!(dt_sql("CREATE TABLE t(a INT INT +)"));
    assert!(dt_sql("CREATE TABLE t(a INT,)"));
    assert!(dt_sql("CREATE TABLE t(a INT CHECK ())"));
    assert!(dt_sql("CREATE TABLE t(a INT) UNKNOWN"));
    assert!(dt_sql("CREATE TABLE t(a INT); CREATE TABLE u(b INT)"));
    assert!(dt_sql("CREATE TABLE sqlite_t(a INT)"));
    assert!(dt_sql("CREATE TABLE t(a INT 5)"));
    assert!(dt_sql("CREATE TABLE t(a VARCHAR())"));
    assert!(dt_sql("CREATE TABLE t(a INT) WITHOUT ROWID STRICT"));
    assert!(dt_sql("CREATE TABLE t(a INT, PRIMARY KEY(a) DESC)"));
    Ok(())
}

#[test]
fn write_table_accepts_real_ddl_forms_and_canonicalizes_a_trailing_semicolon() -> TestResult {
    let d = write_table(
        "CREATE TABLE t (a INTEGER NOT NULL DEFAULT 7, b VARCHAR(10, 2) UNIQUE, c BLOB DEFAULT x'00ff', PRIMARY KEY (b COLLATE NOCASE DESC, a))",
    )?;
    assert_eq!(
        &*d.table.sql,
        "CREATE TABLE t (a INTEGER NOT NULL DEFAULT 7, b VARCHAR(10, 2) UNIQUE, c BLOB DEFAULT x'00ff', PRIMARY KEY (b COLLATE NOCASE DESC, a))"
    );
    assert_eq!(d.autos.len() as u64, 2);
    assert_eq!(d.primary.len() as u64, 2);
    assert!(matches!(d.primary[0].coll, Collation::NoCase));
    assert!(d.primary[0].desc);
    assert!(matches!(&d.table.cols[2].dflt, Dflt::Blob(s) if s == "00ff"));
    Ok(())
}

#[test]
fn without_rowid_key_collations_keep_distinct_uniques() -> TestResult {
    let d = write_table(
        "CREATE TABLE t(x TEXT COLLATE NOCASE, PRIMARY KEY(x), UNIQUE(x COLLATE BINARY)) WITHOUT ROWID",
    )?;
    assert_eq!(d.autos.len() as u64, 1);
    assert_eq!(&*d.autos[0].name, "sqlite_autoindex_t_2");
    assert_eq!(d.primary.len() as u64, 1);
    assert!(matches!(d.primary[0].coll, Collation::NoCase));
    assert!(matches!(d.autos[0].layout.keys[0].coll, Collation::Binary));
    Ok(())
}

#[test]
fn a_without_rowid_unique_before_a_collated_key_is_absorbed_with_its_desc() -> TestResult {
    let d = write_table(
        "CREATE TABLE t(x TEXT COLLATE NOCASE, UNIQUE(x DESC), PRIMARY KEY(x COLLATE NOCASE)) WITHOUT ROWID",
    )?;
    assert_eq!(d.autos.len() as u64, 0);
    assert_eq!(d.primary.len() as u64, 1);
    assert!(d.primary[0].desc);
    Ok(())
}

#[test]
fn table_options_may_be_comma_separated_in_either_order() -> TestResult {
    let a = write_table("CREATE TABLE t(a INT PRIMARY KEY) WITHOUT ROWID, STRICT")?;
    assert!(a.table.without_rowid);
    let b = write_table("CREATE TABLE t(a INT PRIMARY KEY) STRICT, WITHOUT ROWID")?;
    assert!(b.table.without_rowid);
    assert!(dt_sql(
        "CREATE TABLE t(a INT PRIMARY KEY) WITHOUT ROWID STRICT"
    ));
    Ok(())
}

#[test]
fn a_unique_before_an_integer_primary_key_survives_the_alias() -> TestResult {
    let d = write_table("CREATE TABLE t(a INTEGER, UNIQUE(a), PRIMARY KEY(a))")?;
    assert!(matches!(d.table.rowid_alias, Some(0)));
    assert_eq!(d.primary.len() as u64, 0);
    assert_eq!(d.autos.len() as u64, 1);
    assert_eq!(&*d.autos[0].name, "sqlite_autoindex_t_1");
    Ok(())
}

#[test]
fn a_trailing_semicolon_is_dropped_from_canonical_sql() -> TestResult {
    let d = write_table("CREATE TABLE t (a INT, b TEXT);")?;
    assert_eq!(&*d.table.sql, "CREATE TABLE t (a INT, b TEXT)");
    Ok(())
}

#[test]
fn without_rowid_folds_duplicate_key_pairs_but_stores_both_collations_ahead_of_non_key_data()
-> TestResult {
    let d = write_table(
        "CREATE TABLE t(v INT, a TEXT, PRIMARY KEY(a DESC,a,a COLLATE NOCASE)) WITHOUT ROWID",
    )?;
    assert_eq!(d.primary.len() as u64, 2);
    assert!(d.primary[0].desc && matches!(d.primary[0].coll, Collation::Binary));
    assert!(matches!(d.primary[1].coll, Collation::NoCase));
    assert_eq!(d.table.cols[0].slot, 2);
    Ok(())
}

#[test]
fn the_declared_column_cap_refuses_a_2001_column_table() -> TestResult {
    let mut sql = Str::lit("CREATE TABLE t(");
    let mut i: u64 = 0;
    while i < 2_001 {
        if i > 0 {
            sql.push_str(", ");
        }
        sql.push_str("c");
        sql.push_str(&i.to_text());
        sql.push_str(" INT");
        i += 1;
    }
    sql.push_str(")");
    assert!(dt_unsupported(&sql));
    Ok(())
}

#[test]
fn unquoted_non_fallback_keywords_are_refused_as_names_and_types() -> TestResult {
    assert!(dt_sql("CREATE TABLE select(x INT)"));
    assert!(dt_sql("CREATE TABLE t(from TEXT)"));
    assert!(dt_sql("CREATE TABLE t(a TEXT WHERE x)"));
    assert!(dt_sql("CREATE TABLE t(a TEXT, b WHERE)"));
    assert!(dt_sql("CREATE TABLE SQLITE_t(a INT)"));
    assert!(dt_unsupported(
        "CREATE TABLE t(a INT, UNIQUE(a) ON CONFLICT REPLACE)"
    ));
    assert!(dt_unsupported(
        "CREATE TABLE t(a INT NOT NULL ON CONFLICT IGNORE)"
    ));
    let quoted = write_table("CREATE TABLE t(\"from\" TEXT, a INT, UNIQUE(a) ON CONFLICT ABORT)")?;
    assert_eq!(&*quoted.table.cols[0].name, "from");
    assert_eq!(quoted.autos.len() as u64, 1);
    Ok(())
}

#[test]
fn ddl_name_reads_create_and_drop_with_if_clauses_and_schema_qualifiers() -> TestResult {
    assert_eq!(&*ddl_name("CREATE TABLE IF NOT EXISTS main.t(a INT)")?, "t");
    assert_eq!(
        &*ddl_name("CREATE UNIQUE INDEX IF NOT EXISTS main.i ON t(a)")?,
        "i"
    );
    assert_eq!(&*ddl_name("CREATE TEMP TABLE tt(a INT)")?, "tt");
    assert_eq!(&*ddl_name("DROP TABLE IF EXISTS main.t")?, "t");
    assert_eq!(&*ddl_name("DROP INDEX IF EXISTS i")?, "i");
    assert!(matches!(ddl_name("DROP TABLE t extra").ok(), None));
    assert!(matches!(ddl_name("DROP VIEW v").ok(), None));
    assert!(matches!(ddl_name("CREATE VIEW v AS SELECT 1").ok(), None));
    Ok(())
}

#[test]
fn index_terms_distinguish_bare_null_and_reserved_expressions_from_shadowable_names() -> TestResult
{
    let d = write_table(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, [null] TEXT, [true] INT, [false] TEXT, [case], [current_date])",
    )?;
    for &term in ["NuLL", "NULL COLLATE NOCASE DESC", "CASE", "CURRENT_DATE"].iter() {
        assert!(dt_index_unsupported(
            &d.table,
            &Str::from(format!("CREATE INDEX ix ON t({term})"))
        ));
        assert!(matches!(
            index_key(&d.table, term.as_bytes(), (0, term.len() as u64), true),
            None
        ));
    }
    let ix = write_index(
        "CREATE INDEX ix ON t([null],TRUE,false,`case`,[current_date])",
        &d.table,
    )?;
    for i in 0u64..5 {
        assert_eq!(ix.layout.keys[i as usize].column as u64, i + 1);
    }
    for &word in [
        "case",
        "cast",
        "raise",
        "current_date",
        "current_time",
        "current_timestamp",
    ]
    .iter()
    {
        assert!(matches!(
            write_table(&Str::from(format!(
                "CREATE TABLE k([{word}] TEXT, UNIQUE({word}))"
            ))),
            Err(_)
        ));
        assert!(matches!(
            write_table(&Str::from(format!(
                "CREATE TABLE k([{word}] INTEGER,j, PRIMARY KEY(({word})))"
            ))),
            Err(_)
        ));
    }
    Ok(())
}

#[test]
fn write_table_allows_trailing_whitespace_and_comments_after_parameterized_types() -> TestResult {
    let a = write_table("CREATE TABLE t1( x INTEGER, y VARCHAR(8) )")?;
    assert!(a.table.cols.len() == 2 && a.table.cols[1].decl == "VARCHAR(8)");
    let b = write_table("CREATE TABLE t2(\n  x1 VARCHAR(30)\n)")?;
    assert!(b.table.cols.len() == 1 && b.table.cols[0].decl == "VARCHAR(30)");
    let c = write_table("CREATE TABLE t3( x NUMERIC(10, 2)  /* comment */ )")?;
    assert!(c.table.cols.len() == 1 && c.table.cols[0].decl == "NUMERIC(10, 2)");
    let d = write_table("CREATE TABLE t4( x VARCHAR(8) , y VARCHAR(8) NOT NULL )")?;
    assert!(d.table.cols.len() == 2 && !d.required[0] && d.required[1]);
    assert!(dt_sql("CREATE TABLE t5( x VARCHAR(8) BOGUS )"));
    assert!(dt_sql("CREATE TABLE t6( x VARCHAR(8) 'unclosed )"));
    Ok(())
}

#[test]
fn default_token_rejects_overflowing_0x8000000000000000_hex_literal() -> TestResult {
    assert!(dt_unsupported(
        "CREATE TABLE t_hex_min(a DEFAULT -0x8000000000000000, b)"
    ));
    assert!(dt_sql(
        "CREATE TABLE t_hex_min_p(a DEFAULT (-0x8000000000000000), b)"
    ));
    let ok = write_table("CREATE TABLE t_dec_min(a DEFAULT -9223372036854775808, b)")?;
    assert_eq!(ok.table.cols.len() as u64, 2);
    Ok(())
}

#[test]
fn table_columns_classifies_unary_minus_on_non_numeric_default_tokens_and_parens() -> TestResult {
    let mut p: Vec<IndexKey> = Vec::new();
    let cols = table_columns(
        "CREATE TABLE t(a DEFAULT -'5', b DEFAULT (-'5'), c DEFAULT (-'abc'), d DEFAULT (-TRUE), e DEFAULT (-('5')), f DEFAULT (-(CURRENT_DATE)), g DEFAULT (-NULL), h DEFAULT (-5), i DEFAULT (+'5'))",
        &mut p,
    );
    assert_eq!(cols.len() as u64, 9);
    assert!(matches!(cols[0].dflt, Dflt::Unsupported));
    for k in 1u64..6 {
        assert!(matches!(cols[k as usize].dflt, Dflt::Expr(_)));
    }
    assert!(matches!(cols[6].dflt, Dflt::Null));
    assert!(matches!(&cols[7].dflt, Dflt::Int(n) if *n == -5));
    assert!(matches!(&cols[8].dflt, Dflt::Text(t) if t == "5"));
    Ok(())
}

#[test]
fn ddl_indexed_fast_paths_preserve_duplicate_column_offset_and_16_unique_dedup() -> TestResult {
    let mut sb = Bytes::new();
    sb.extend_from_slice("CREATE TABLE t(a INT, b INT".as_bytes());
    for i in 2u64..18 {
        sb.extend_from_slice(Str::from(format!(", c{i} INT")).as_bytes());
    }
    sb.extend_from_slice(", B INT, ".as_bytes());
    let second_a_at = sb.len() as u64;
    sb.extend_from_slice("A INT)".as_bytes());
    let sql_dup = bytes_to_str(&sb).unwrap_or_default();
    let got_at: u64 = match write_table(&sql_dup) {
        Err(Error::Sql(at)) => at,
        _ => 0,
    };
    assert_eq!(got_at, second_a_at);
    let mut su = Bytes::new();
    su.extend_from_slice("CREATE TABLE u(c0 INT".as_bytes());
    for i in 1u64..20 {
        su.extend_from_slice(Str::from(format!(", c{i} INT")).as_bytes());
    }
    su.extend_from_slice(", UNIQUE(c0), UNIQUE(C0), UNIQUE(c0 COLLATE NOCASE)".as_bytes());
    for i in 1u64..20 {
        su.extend_from_slice(Str::from(format!(", UNIQUE(c{i}), UNIQUE(c0, c{i})")).as_bytes());
    }
    su.extend_from_slice(", PRIMARY KEY(c0))".as_bytes());
    let def = write_table(&bytes_to_str(&su).unwrap_or_default())?;
    assert!(def.autos.len() == 40 && def.table.cols[0].pk);
    Ok(())
}

#[test]
fn the_declared_column_cap_refuses_a_2001_column_table_before_its_primary_key() -> TestResult {
    let mut sql = Str::lit("CREATE TABLE t(");
    let mut i: u64 = 0;
    while i < 2_001 {
        if i > 0 {
            sql.push_str(", ");
        }
        sql.push_str("c");
        sql.push_str(&i.to_text());
        sql.push_str(" INT");
        i += 1;
    }
    sql.push_str(", PRIMARY KEY(missing))");
    let key_a = SipKey::from_bytes([1; 16]);
    let key_b = SipKey::from_bytes([2; 16]);
    let plain = match write_table(&sql) {
        Err(Error::Unsupported) => true,
        _ => false,
    };
    let keyed_a = match write_table_with_key(&sql, key_a) {
        Err(Error::Unsupported) => true,
        _ => false,
    };
    let keyed_b = match write_table_with_key(&sql, key_b) {
        Err(Error::Unsupported) => true,
        _ => false,
    };
    assert!(plain && keyed_a && keyed_b);
    Ok(())
}

#[test]
fn the_declared_column_cap_accepts_a_2000_column_table_with_its_primary_key() -> TestResult {
    let mut sql = Str::lit("CREATE TABLE t(");
    let mut i: u64 = 0;
    while i < 2_000 {
        if i > 0 {
            sql.push_str(", ");
        }
        sql.push_str("c");
        sql.push_str(&i.to_text());
        sql.push_str(" INT");
        i += 1;
    }
    sql.push_str(", PRIMARY KEY(c0))");
    let key_a = SipKey::from_bytes([1; 16]);
    let def = write_table_with_key(&sql, key_a)?;
    assert_eq!(def.table.cols.len() as u64, 2_000);
    assert_eq!(def.primary.len() as u64, 1);
    Ok(())
}

#[test]
fn write_table_with_key_parses_a_24_column_table_identically_under_distinct_sipkeys() -> TestResult
{
    let mut sb = Bytes::new();
    sb.extend_from_slice("CREATE TABLE t(c0 INT".as_bytes());
    for i in 1u64..24 {
        sb.extend_from_slice(Str::from(format!(", c{i} INT")).as_bytes());
    }
    sb.extend_from_slice(", UNIQUE(c1), UNIQUE(c1)".as_bytes());
    for i in 2u64..18 {
        sb.extend_from_slice(Str::from(format!(", UNIQUE(c{i})")).as_bytes());
    }
    sb.extend_from_slice(", PRIMARY KEY(c0, c23))".as_bytes());
    let sql = bytes_to_str(&sb).unwrap_or_default();
    let key_a = SipKey::from_bytes([1; 16]);
    let key_b = SipKey::from_bytes([2; 16]);
    let a = write_table_with_key(&sql, key_a)?;
    let b = write_table_with_key(&sql, key_b)?;
    assert!(a.table.cols.len() == 24 && b.table.cols.len() == 24);
    assert!(a.autos.len() == 18 && b.autos.len() == 18);
    assert!(a.primary.len() == 2 && b.primary.len() == 2);
    assert!(a.primary_index == b.primary_index);
    assert_eq!(&*a.table.sql, &*b.table.sql);
    for i in 0..a.autos.len() as u64 {
        assert_eq!(&*a.autos[i as usize].name, &*b.autos[i as usize].name);
        assert_eq!(
            a.autos[i as usize].layout.arity,
            b.autos[i as usize].layout.arity
        );
        for k in 0..a.autos[i as usize].layout.arity {
            assert_eq!(
                a.autos[i as usize].layout.keys[k as usize].column,
                b.autos[i as usize].layout.keys[k as usize].column
            );
        }
    }
    assert!(a.primary[0].column == 0 && a.primary[1].column == 23);
    Ok(())
}

#[test]
fn write_table_with_key_duplicate_columns_report_the_earliest_first_occurrence_under_distinct_sipkeys()
-> TestResult {
    let mut sb = Bytes::new();
    sb.extend_from_slice("CREATE TABLE t(".as_bytes());
    let mut c2_dup_at: u64 = 0;
    let mut i: u64 = 0;
    while i < 24 {
        if i > 0 {
            sb.extend_from_slice(", ".as_bytes());
        }
        if i == 18 {
            sb.extend_from_slice("c5 INT".as_bytes());
        } else if i == 20 {
            c2_dup_at = sb.len() as u64;
            sb.extend_from_slice("c2 INT".as_bytes());
        } else {
            sb.extend_from_slice(Str::from(format!("c{i} INT")).as_bytes());
        }
        i += 1;
    }
    sb.extend_from_slice(")".as_bytes());
    let sql = bytes_to_str(&sb).unwrap_or_default();
    let key_a = SipKey::from_bytes([1; 16]);
    let key_b = SipKey::from_bytes([2; 16]);
    let a_at: u64 = match write_table_with_key(&sql, key_a) {
        Err(Error::Sql(at)) => at,
        _ => 0,
    };
    let b_at: u64 = match write_table_with_key(&sql, key_b) {
        Err(Error::Sql(at)) => at,
        _ => 0,
    };
    assert!(c2_dup_at > 0 && a_at == c2_dup_at && b_at == c2_dup_at);
    Ok(())
}

#[test]
fn write_table_with_key_folds_primary_key_column_lookup_and_refuses_unknown_columns_under_distinct_sipkeys()
-> TestResult {
    let mut sb = Bytes::new();
    sb.extend_from_slice("CREATE TABLE t(c0 INT".as_bytes());
    for i in 1u64..24 {
        sb.extend_from_slice(Str::from(format!(", c{i} INT")).as_bytes());
    }
    sb.extend_from_slice(", PRIMARY KEY(C23))".as_bytes());
    let sql = bytes_to_str(&sb).unwrap_or_default();
    let key_a = SipKey::from_bytes([1; 16]);
    let key_b = SipKey::from_bytes([2; 16]);
    let a = write_table_with_key(&sql, key_a)?;
    let b = write_table_with_key(&sql, key_b)?;
    assert!(a.primary.len() == 1 && b.primary.len() == 1);
    assert!(a.primary[0].column == 23 && b.primary[0].column == 23);
    let mut sb2 = Bytes::new();
    sb2.extend_from_slice("CREATE TABLE t(c0 INT".as_bytes());
    for i in 1u64..24 {
        sb2.extend_from_slice(Str::from(format!(", c{i} INT")).as_bytes());
    }
    sb2.extend_from_slice(", PRIMARY KEY(".as_bytes());
    let missing_at = sb2.len() as u64;
    sb2.extend_from_slice("missing))".as_bytes());
    let bad_sql = bytes_to_str(&sb2).unwrap_or_default();
    let a_at: u64 = match write_table_with_key(&bad_sql, key_a) {
        Err(Error::Sql(at)) => at,
        _ => 0,
    };
    let b_at: u64 = match write_table_with_key(&bad_sql, key_b) {
        Err(Error::Sql(at)) => at,
        _ => 0,
    };
    assert!(missing_at > 0 && a_at == missing_at && b_at == missing_at);
    Ok(())
}

pub fn dt_pragma_rows(db: &mut Database, sql: &str) -> Result<u64, Error> {
    let mut st = db.prepare(sql)?;
    let mut n: u64 = 0;
    let result = 'try_5: {
        while (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        }) == StepResult::Row
        {
            n += 1;
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = result {
        return Err(e);
    }
    Ok(n)
}

#[test]
fn schema_propagates_per_connection_sipkey_through_ddl_catalog_alter_rename_fk_and_introspection_callers()
-> TestResult {
    let key_a = SipKey::from_bytes([3; 16]);
    let key_b = SipKey::from_bytes([4; 16]);
    let probe: &[u8] = b"probe";
    let zero = default_hash_key().hash13(probe);
    let want_a = key_a.hash13(probe);
    let want_b = key_b.hash13(probe);
    assert!(want_a != zero && want_b != zero && want_a != want_b);
    {
        let _fs = MemRoot::new();

        {
            let mem = Database::open_memory_with_key(&[], Access::Exclusive, key_a)?;
            let mut mem_scope = Scoped::new(mem, Database::close);
            let mem = &mut *mem_scope;
            let Some(cat) = &mem.session.catalog else {
                return Err(Error::Corrupt.into());
            };
            assert_eq!(cat.schema.hash_key.hash13(probe), want_a);
            assert!(cat.schema.hash_key.hash13(probe) != zero);
        }
        {
            let db = Database::open_writer_with_key("/b1696.db", "/", key_a)?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let run: Result<(), Error> = 'try_6: {
                let Some(cat) = &db.session.catalog else {
                    break 'try_6 Err(Error::Corrupt);
                };
                assert_eq!(cat.schema.hash_key.hash13(probe), want_a);
                let mut sb = Bytes::new();
                sb.extend_from_slice("CREATE TABLE t(c0 INTEGER PRIMARY KEY".as_bytes());
                for i in 1u64..24 {
                    sb.extend_from_slice(Str::from(format!(", c{i} INT")).as_bytes());
                }
                sb.extend_from_slice(", UNIQUE(c1))".as_bytes());
                let table_sql = bytes_to_str(&sb).unwrap_or_default();
                let _ = match db.exec(&table_sql) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                let _ = match db.exec("CREATE TABLE w(a TEXT, b INT, UNIQUE(b), PRIMARY KEY(a)) WITHOUT ROWID; INSERT INTO w VALUES('x', 1), ('y', 2)") { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
                let _ = match db.exec("CREATE TABLE child(id INTEGER PRIMARY KEY, tid INT REFERENCES t(c1)); INSERT INTO t(c0, c1) VALUES(1, 10); INSERT INTO child VALUES(1, 10)") { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
                let _ = match db.exec("ALTER TABLE t ADD COLUMN extra TEXT") {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                let _ = match db.exec("ALTER TABLE t ADD CHECK(c1 > 0)") {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                let _ = match db.exec("ALTER TABLE t RENAME COLUMN c2 TO c2r") {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                let Some(after) = &db.session.catalog else {
                    break 'try_6 Err(Error::Corrupt);
                };
                assert_eq!(after.schema.hash_key.hash13(probe), want_a);
                let w_rows = match db.query("SELECT a FROM w INDEXED BY sqlite_autoindex_w_1") {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                assert_eq!(w_rows.rows.len() as u64, 2);
                assert_eq!(
                    match dt_pragma_rows(db, "PRAGMA table_info(t)") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    },
                    25
                );
                assert_eq!(
                    match dt_pragma_rows(db, "PRAGMA index_list(t)") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    },
                    1
                );
                assert_eq!(
                    match dt_pragma_rows(db, "PRAGMA index_info(sqlite_autoindex_t_1)") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    },
                    1
                );
                assert_eq!(
                    match dt_pragma_rows(db, "PRAGMA foreign_key_check") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    },
                    0
                );
                let Some(last) = &db.session.catalog else {
                    break 'try_6 Err(Error::Corrupt);
                };
                assert_eq!(last.schema.hash_key.hash13(probe), want_a);
                Ok(())
            };
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        {
            let ro = Database::open_with_key("/b1696.db", key_b)?;
            let mut ro_scope = Scoped::new(ro, Database::close);
            let ro = &mut *ro_scope;
            let run: Result<(), Error> = 'try_7: {
                let Some(cat) = &ro.session.catalog else {
                    break 'try_7 Err(Error::Corrupt);
                };
                let got = cat.schema.hash_key.hash13(probe);
                assert!(got == want_b && got != zero && got != want_a);
                let w_rows = match ro.query("SELECT a FROM w INDEXED BY sqlite_autoindex_w_1") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                assert_eq!(w_rows.rows.len() as u64, 2);
                assert_eq!(
                    match dt_pragma_rows(ro, "PRAGMA table_info(t)") {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    25
                );
                assert_eq!(
                    match dt_pragma_rows(ro, "PRAGMA index_list(t)") {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    1
                );
                assert_eq!(
                    match dt_pragma_rows(ro, "PRAGMA index_info(sqlite_autoindex_t_1)") {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    1
                );
                assert_eq!(
                    match dt_pragma_rows(ro, "PRAGMA foreign_key_check") {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    },
                    0
                );
                Ok(())
            };
            if let Err(e) = run {
                return Err(e.into());
            }
        }
        let mut su = Bytes::new();
        su.extend_from_slice("CREATE TABLE u(x INT".as_bytes());
        for _ in 0..24u64 {
            su.extend_from_slice(" UNIQUE".as_bytes());
        }
        su.extend_from_slice(")".as_bytes());
        let usql = bytes_to_str(&su).unwrap_or_default();
        let ua = write_table_with_key(&usql, key_a)?;
        let ub = write_table_with_key(&usql, key_b)?;
        assert!(ua.autos.len() == 1 && ub.autos.len() == 1);
        Ok(())
    }
}

#[test]
fn schema_expressions_reject_structural_escapes_and_keep_nested_or_commented_parens() -> TestResult
{
    let d = write_table("CREATE TABLE t(a INT, b INT)")?;
    assert!(dt_index_sql(
        &d.table,
        "CREATE INDEX i ON t(a) WHERE a > 0) LIMIT 1"
    ));
    assert!(dt_index_sql(
        &d.table,
        "CREATE INDEX i ON t(a) WHERE (a > 0) LIMIT 1"
    ));
    assert!(dt_index_sql(
        &d.table,
        "CREATE INDEX i ON t(a) WHERE a > 0) OFFSET 1"
    ));
    assert!(dt_index_sql(
        &d.table,
        "CREATE INDEX i ON t(a) WHERE (a > 0"
    ));
    assert!(dt_index_sql(
        &d.table,
        "CREATE INDEX i ON t(a) WHERE a > 0)"
    ));
    assert!(dt_index_sql(
        &d.table,
        "CREATE INDEX i ON t(a) WHERE a > 0) --"
    ));
    assert!(dt_index_sql(
        &d.table,
        "CREATE INDEX i ON t(a) WHERE date('now') IS NOT NULL"
    ));
    assert!(dt_sql(
        "CREATE TABLE t(a INT, b INT GENERATED ALWAYS AS (a) LIMIT 1)"
    ));
    for &bad in ["a) LIMIT 1", "(a) LIMIT 1", "(a", "a)"].iter() {
        let rejected = match 'try_8: {
            let _ = match bind_schema_expr(&d.table, bad) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(rejected);
    }
    let mut retained: u64 = 0;
    let breakouts: &[Str] = &[
        Str::lit("a > 0) LIMIT (1"),
        Str::lit("a > 0) LIMIT (-1"),
        Str::lit("a > 0) LIMIT 0, (-1"),
        Str::lit("a > 0) LIMIT 1 OFFSET (2"),
        Str::lit("a > 0) LIMIT (0"),
        Str::lit("a > 0) LIMIT ('x'"),
        Str::lit("a > 0) UNION SELECT (1"),
        Str::lit("a > 0 LIMIT 1"),
        Str::lit("a > 0; SELECT 1"),
    ];
    for bad in breakouts.iter() {
        assert!(dt_index_sql(
            &d.table,
            &Str::from(format!("CREATE INDEX i ON t(a) WHERE {bad}"))
        ));
        let schema_rejected = match 'try_9: {
            let _ = match bind_schema_expr(&d.table, bad) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(schema_rejected);
        let generated_rejected = match 'try_10: {
            let _ = match bind_generated_text(writable_ref(&d.table), bad) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(generated_rejected);
        let check_rejected = match 'try_11: {
            let _ = match ss_check_exprs(&d.table, &[bad.to_text()], &mut retained) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(check_rejected);
    }
    for &empty in ["", "   ", "/* only comment */"].iter() {
        let schema_rejected = match 'try_12: {
            let _ = match bind_schema_expr(&d.table, empty) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(schema_rejected);
        let partial_rejected = match 'try_13: {
            let _ = match bind_partial_expr(&d.table, empty) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(partial_rejected);
        let generated_rejected = match 'try_14: {
            let _ = match bind_generated_text(writable_ref(&d.table), empty) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(generated_rejected);
        let check_rejected = match 'try_15: {
            let _ = match ss_check_exprs(&d.table, &[empty.to_text()], &mut retained) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(check_rejected);
    }
    for &sql in [
        "SELECT (a > 0) LIMIT -1",
        "SELECT (a > 0) LIMIT -1 OFFSET 0",
        "SELECT (a > 0) LIMIT 0, -1",
    ]
    .iter()
    {
        let direct_rejected = match 'try_16: {
            let mut q0 = match read_syntax(sql.as_bytes(), &[], None, SyntaxUse::Direct) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            match bind_schema_expr_ref(&mut q0, writable_ref(&d.table), &d.table.name, false) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Sql(_)),
        };
        assert!(direct_rejected);
    }
    let schema_limit_rejected = match 'try_17: {
        let _ = match read_syntax(b"SELECT (a > 0) LIMIT -1", &[], None, SyntaxUse::SchemaExpr) {
            Ok(v) => v,
            Err(e) => break 'try_17 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => matches!(e, Error::Sql(_)),
    };
    assert!(schema_limit_rejected);
    let checked_comment = ss_check_exprs(&d.table, &[Str::lit("a > 0 -- ok")], &mut retained)?;
    assert_eq!(checked_comment.len() as u64, 1);
    let nested = write_index(
        "CREATE INDEX i ON t(a) WHERE (a > 0 AND (b < 10))",
        &d.table,
    )?;
    assert_eq!(&*nested.predicate, "(a > 0 AND (b < 10))");
    let lit = write_index("CREATE INDEX i ON t(a) WHERE a = ')' AND b = '('", &d.table)?;
    assert_eq!(&*lit.predicate, "a = ')' AND b = '('");
    let dated = write_index(
        "CREATE INDEX i ON t(a) WHERE date('2025-01-01') IS NOT NULL",
        &d.table,
    )?;
    assert_eq!(&*dated.predicate, "date('2025-01-01') IS NOT NULL");
    let commented = write_index("CREATE INDEX i ON t(a) WHERE a = 1 -- )", &d.table)?;
    assert_eq!(&*commented.predicate, "a = 1 -- )");
    Ok(())
}

#[test]
fn default_expr_validation_accepts_scalar_expressions_and_rejects_disallowed_forms() -> TestResult {
    for &good in [
        "CREATE TABLE t(a INTEGER DEFAULT (unixepoch()))",
        "CREATE TABLE t(a INTEGER DEFAULT (1 + 2))",
        "CREATE TABLE t(a TEXT DEFAULT (datetime('now')))",
        "CREATE TABLE t(a TEXT DEFAULT (strftime('%s', 'now')))",
        "CREATE TABLE t(a TEXT DEFAULT (lower(hex(randomblob(16)))))",
        "CREATE TABLE t(a TEXT DEFAULT (lower('HI')))",
        "CREATE TABLE t(a INTEGER DEFAULT (-(1 + 2)))",
        "CREATE TABLE t(a INTEGER DEFAULT (+(1 + 2)))",
        "CREATE TABLE t(a INTEGER DEFAULT (-'5'))",
        "CREATE TABLE t(a TEXT DEFAULT (CASE WHEN 1 THEN 'yes' ELSE 'no' END))",
        "CREATE TABLE t(a INTEGER DEFAULT (CAST('42' AS INT)))",
    ]
    .iter()
    {
        let d = write_table(good)?;
        assert!(matches!(d.table.cols[0].dflt, Dflt::Expr(_)));
        let mut retained: u64 = 0;
        let defs = ss_default_exprs(&d.table, DefaultExprMode::Strict, &mut retained)?;
        assert!(defs.len() == 1 && matches!(defs[0].state, CompiledDefault::Ready(_)));
    }
    // Malformed, non-constant, or disallowed DEFAULT (expr) forms fail with Error.Sql.
    for &bad in [
        "CREATE TABLE t(a INT, b INT DEFAULT (a + 1))",
        "CREATE TABLE t(a INT DEFAULT (rowid))",
        "CREATE TABLE t(a INT DEFAULT (\"hi\"))",
        "CREATE TABLE t(a INT DEFAULT (word))",
        "CREATE TABLE t(a INT DEFAULT (foo.bar.baz))",
        "CREATE TABLE t(a INT DEFAULT ((SELECT 1)))",
        "CREATE TABLE t(a INT DEFAULT (EXISTS (SELECT 1)))",
        "CREATE TABLE t(a INT DEFAULT (?))",
        "CREATE TABLE t(a INT DEFAULT (?1))",
        "CREATE TABLE t(a INT DEFAULT (count(*)))",
        "CREATE TABLE t(a INT DEFAULT (row_number() OVER ()))",
        "CREATE TABLE t(a INT DEFAULT ())",
        "CREATE TABLE t(a INT DEFAULT (1 + ))",
        "CREATE TABLE t(a INT DEFAULT (1, 2))",
        "CREATE TABLE t(a INT DEFAULT (length(1, 2)))",
    ]
    .iter()
    {
        assert!(dt_sql(bad));
    }
    // Malformed or illegal DEFAULT (expr) forms — including shadowed earlier
    // occurrences — are rejected in BOTH .Strict and .DeferUnsupported modes so
    // corrupt schemas are never silently admitted.
    for &malformed in [
        "CREATE TABLE t(a INT, b TEXT DEFAULT (uuid() + ) DEFAULT 'ok')",
        "CREATE TABLE t(a INT, b TEXT DEFAULT (my_udf(a)) DEFAULT 'ok')",
        "CREATE TABLE t(a INT, b INT DEFAULT (a + 1) DEFAULT 1)",
        "CREATE TABLE t(a INT, b INT DEFAULT (1 + ))",
        "CREATE TABLE t(a INT, b INT DEFAULT ((SELECT 1)))",
        "CREATE TABLE t(a INT, b INT DEFAULT (?))",
        "CREATE TABLE t(a INT, b INT DEFAULT (row_number() OVER ()))",
        "CREATE TABLE t(a INT, b INT DEFAULT (count(*) OVER ()))",
        "CREATE TABLE t(a INT, b TEXT DEFAULT ('a' REGEXP ))",
        "CREATE TABLE t(a INT, b TEXT DEFAULT ('a' GLOB a))",
        "CREATE TABLE t(a INT, b TEXT DEFAULT ('a' MATCH a))",
        "CREATE TABLE t(a INT, b TEXT DEFAULT ('a' REGEXP 'b' ESCAPE a))",
        "CREATE TABLE t(a INT, b INT DEFAULT (count(*) FILTER (WHERE 1)))",
        "CREATE TABLE t(a INT, b INT DEFAULT (my_udf(1) FILTER (WHERE 1)))",
        "CREATE TABLE t(a INT, b TEXT DEFAULT (\"cast\"(a)))",
        "CREATE TABLE t(a INT, b TEXT DEFAULT (\"cast\"(1) OVER ()))",
        "CREATE TABLE t(a INT, b TEXT DEFAULT (\"cast\"(1) FILTER (WHERE 1)))",
    ]
    .iter()
    {
        assert!(matches!(write_table(malformed), Err(_)));
        assert!(matches!(
            write_table_with_key_mode(
                malformed,
                default_hash_key(),
                DefaultExprMode::DeferUnsupported
            ),
            Err(Error::Sql(..))
        ));
    }
    // Direct ss_default_exprs(.DeferUnsupported) also rejects malformed REGEXP/GLOB.
    for &direct_bad in [
        "CREATE TABLE t(a INT, b TEXT DEFAULT ('a' REGEXP ))",
        "CREATE TABLE t(a INT, b TEXT DEFAULT ('a' GLOB a))",
    ]
    .iter()
    {
        let cols = parse_create_table(direct_bad);
        let bad_t = Table {
            name: Str::lit("t"),
            root: 2,
            sql: direct_bad.to_text(),
            cols,
            rowid_alias: None,
            without_rowid: false,
            cluster: None,
            generated: Vec::new(),
            generated_order: Vec::new(),
            autoincrement: None,
        };
        let mut retained_bad: u64 = 0;
        assert!(matches!(
            ss_default_exprs(&bad_t, DefaultExprMode::DeferUnsupported, &mut retained_bad),
            Err(Error::Sql(..))
        ));
    }
    // Repeated COLLATE clauses clear dup_coll_exprs before boxing Query.
    let dup_coll = write_table(
        "CREATE TABLE t(a TEXT DEFAULT ('x' COLLATE BINARY COLLATE NOCASE COLLATE BINARY))",
    )?;
    let mut retained_coll: u64 = 0;
    let defs_coll = ss_default_exprs(&dup_coll.table, DefaultExprMode::Strict, &mut retained_coll)?;
    assert_eq!(defs_coll.len() as u64, 1);
    assert!(
        matches!(&defs_coll[0].state, CompiledDefault::Ready(qb) if (&**qb).dup_coll_exprs.is_empty())
    );
    // Unevaluable SQLite-accepted defaults (0/1/2-arg unknown UDFs/builtins, bare
    // aggregates, arity differences, REGEXP, MATCH) are rejected under .Strict
    // (CREATE TABLE) but deferred per-column under .DeferUnsupported (open_rw),
    // charging retained memory for every deferred slot.
    for &udf in [
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT (uuid()))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT (ulid()))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT (sqlite_source_id()))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT (jsonb_object('a', 1)))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT (my_udf(1)))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT (my_udf(1, 2)))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok INT DEFAULT (count(*)))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok INT DEFAULT (length(1, 2)))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT (strftime()))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT (json_extract('{}')))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('a' REGEXP 'b'))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('a' MATCH 'b'))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT ('a' REGEXP 'b' ESCAPE '!'))",
        "CREATE TABLE t(id INTEGER PRIMARY KEY, tok TEXT DEFAULT (\"cast\"(1)))",
    ]
    .iter()
    {
        assert!(matches!(write_table(udf), Err(_)));
        let d =
            write_table_with_key_mode(udf, default_hash_key(), DefaultExprMode::DeferUnsupported)?;
        let mut retained_strict: u64 = 0;
        assert!(matches!(
            ss_default_exprs(&d.table, DefaultExprMode::Strict, &mut retained_strict),
            Err(_)
        ));
        let mut retained_defer: u64 = 0;
        let deferred = ss_default_exprs(
            &d.table,
            DefaultExprMode::DeferUnsupported,
            &mut retained_defer,
        )?;
        assert!(
            deferred.len() == 1
                && deferred[0].col == 1
                && matches!(deferred[0].state, CompiledDefault::Unsupported)
        );
        assert!(retained_defer > 0);
    }
    let _ = bind_view("CREATE VIEW v_re AS SELECT ('a' REGEXP 'b' ESCAPE '!')")?;
    Ok(())
}

#[test]
fn single_pass_schema_paren_scan_preserves_quoting_comments_options_and_predicates() -> TestResult {
    let cases: &[Str] = &[
        Str::lit("()"),
        Str::lit(
            "(a, 'b,)', \"c,)\", [d,)], `e,)`, x'2c29', f -- ),\n, /* ), */ g(1, (2, 3)) /* ) */)",
        ),
        Str::lit("(a INT CHECK (a IN (1, 2)), b TEXT DEFAULT 'it''s, (ok)', PRIMARY KEY (a, b))"),
    ];
    for sql in cases.iter() {
        let b = sql.as_bytes();
        let want_close = find_close_paren(b, 0);
        let want_items = split_items(b, 1, want_close);
        let ParenScan::Items { close, items } = split_paren_items(b, 0, 32_767) else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(close, want_close);
        assert_eq!(items.len() as u64, want_items.len() as u64);
        for i in 0..want_items.len() as u64 {
            assert!(items[i as usize] == want_items[i as usize]);
        }
    }
    assert!(matches!(
        split_paren_items(b"(a, (b, c)", 0, 16),
        ParenScan::Unclosed
    ));
    assert!(matches!(
        split_paren_items(b"(a, 'unclosed)", 0, 16),
        ParenScan::Unclosed
    ));
    assert!(matches!(
        split_paren_items(b"(a /* unclosed)", 0, 16),
        ParenScan::Unclosed
    ));
    assert!(matches!(
        split_paren_items(b"(a, b)", 0, 2),
        ParenScan::Items { .. }
    ));
    assert!(matches!(
        split_paren_items(b"(a, b, c)", 0, 2),
        ParenScan::TooMany(8)
    ));
    assert!(matches!(
        split_paren_items(b"(a, b, c", 0, 2),
        ParenScan::Unclosed
    ));
    assert!(matches!(
        split_paren_items(b"()", 0, 0),
        ParenScan::TooMany(1)
    ));
    let mut pk1: Vec<IndexKey> = Vec::new();
    let (cols1, opts1) = table_columns_with_options(
        "CREATE TABLE t(id INT, v ANY, PRIMARY KEY(id)) STRICT, WITHOUT ROWID",
        &mut pk1,
    );
    assert_eq!(cols1.len() as u64, 2);
    assert!(opts1.strict);
    assert!(opts1.without_rowid);
    assert_eq!(pk1.len() as u64, 1);
    // Malformed column list still reports trailing options when the outer ')' is present.
    let mut pk2: Vec<IndexKey> = Vec::new();
    let (cols2, opts2) = table_columns_with_options("CREATE TABLE t(123) WITHOUT ROWID", &mut pk2);
    assert_eq!(cols2.len() as u64, 0);
    assert!(opts2.without_rowid);
    assert!(!opts2.strict);
    let mut pk3: Vec<IndexKey> = Vec::new();
    let (cols3, opts3) = table_columns_with_options("CREATE TABLE t(a INT", &mut pk3);
    assert_eq!(cols3.len() as u64, 0);
    assert!(!opts3.without_rowid);
    assert!(!opts3.strict);
    // Partial index predicate is extracted in the same pass as layout (including quoted ')').
    let tbl = write_table("CREATE TABLE t(a INT, b TEXT)")?.table;
    let s = Schema {
        tables: vec![tbl],
        indexes: Vec::new(),
        views: Vec::new(),
        hash_key: default_hash_key(),
        fts: Vec::new(),
    };
    let mut defs: Vec<CachedDef> = Vec::new();
    let ix = DbIndex {
        name: Str::lit("ix"),
        table: Str::lit("t"),
        root: 2,
        unique: false,
        layout: IndexLayout {
            arity: 0,
            keys: Vec::new(),
        },
        sql: Str::lit("CREATE INDEX ix ON t(a /* ) */, b) WHERE b != ')' AND a > 0;"),
        predicate: Str::new(),
    };
    let (lay, pred) = index_layout(&s, &ix, 4, &mut defs);
    assert_eq!(lay.keys.len() as u64, 2);
    assert_eq!(&*pred, "b != ')' AND a > 0");
    let ix_expr = DbIndex {
        name: Str::lit("ix_e"),
        table: Str::lit("t"),
        root: 3,
        unique: false,
        layout: IndexLayout {
            arity: 0,
            keys: Vec::new(),
        },
        sql: Str::lit("CREATE INDEX ix_e ON t(lower(b)) WHERE a > 0"),
        predicate: Str::new(),
    };
    let (lay_e, pred_e) = index_layout(&s, &ix_expr, 4, &mut defs);
    assert_eq!(lay_e.arity, 1);
    assert_eq!(lay_e.keys.len() as u64, 0);
    assert_eq!(&*pred_e, "a > 0");
    // Over-limit comma-dense lists stop retaining spans yet still locate ')' for options/WHERE.
    let mut commas = Str::new();
    for _ in 0u64..32_767 {
        commas.push_str(",");
    }
    let mut pk_big: Vec<IndexKey> = Vec::new();
    let (cols_big, opts_big) = table_columns_with_options(
        &format!("CREATE TABLE big({commas}) WITHOUT ROWID"),
        &mut pk_big,
    );
    assert_eq!(cols_big.len() as u64, 0);
    assert!(opts_big.without_rowid);
    let ix_big = DbIndex {
        name: Str::lit("ix_big"),
        table: Str::lit("t"),
        root: 4,
        unique: false,
        layout: IndexLayout {
            arity: 0,
            keys: Vec::new(),
        },
        sql: Str::from(format!("CREATE INDEX ix_big ON t({commas}) WHERE a = 1")),
        predicate: Str::new(),
    };
    let (lay_big, pred_big) = index_layout(&s, &ix_big, 4, &mut defs);
    assert_eq!(lay_big.arity, 0);
    assert_eq!(&*pred_big, "a = 1");
    Ok(())
}
