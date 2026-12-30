use super::*;

pub fn b7_sql(sql: &str) -> Result<Str, Error> {
    write_test_script(sql)
}

pub fn b7_pager_run(path: &str, frames: u64, sql: &str) -> Result<(Outcome, Str), Error> {
    let p = Pager::open(path)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    if frames > 0 {
        limit_frames(p, frames)?;
    }
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(256);
    let res = execute(p, &mut q, &s, &mut out)?;
    Ok((
        res,
        bytes_to_str(&out).unwrap_or_else(|_| Str::lit("<bad>")),
    ))
}

pub fn b7_pager_sql(path: &str, frames: u64, sql: &str) -> Result<Str, Error> {
    let (_, text) = b7_pager_run(path, frames, sql)?;
    Ok(text)
}

pub fn b7_row(id: i64, key: OwnedVal, ord: u64) -> OutRow {
    let vals: Vec<OwnedVal> = vec![OwnedVal::Int(id)];
    let keys: Vec<OwnedVal> = vec![key];
    OutRow {
        vals,
        keys,
        ord,
        bytes: 112,
        col0_json: false,
    }
}

pub fn b7_row2(id: i64, k0: OwnedVal, k1: OwnedVal, ord: u64) -> OutRow {
    let vals: Vec<OwnedVal> = vec![OwnedVal::Int(id)];
    let keys: Vec<OwnedVal> = vec![k0, k1];
    OutRow {
        vals,
        keys,
        ord,
        bytes: 144,
        col0_json: false,
    }
}

pub fn b7_clone_val(v: &OwnedVal) -> OwnedVal {
    match v {
        OwnedVal::Null => OwnedVal::Null,
        OwnedVal::Int(i) => OwnedVal::Int(*i),
        OwnedVal::Real(f) => OwnedVal::Real(*f),
        OwnedVal::Text(s) => OwnedVal::Text(own_bytes(s)),
        OwnedVal::Blob(b) => OwnedVal::Blob(own_bytes(b)),
    }
}

pub fn b7_clone_rows(rows: &[OutRow]) -> Vec<OutRow> {
    let mut out: Vec<OutRow> = Vec::new();
    for r in rows.iter() {
        let mut vals: Vec<OwnedVal> = Vec::new();
        for v in r.vals.iter() {
            vals.push(b7_clone_val(v));
        }
        let mut keys: Vec<OwnedVal> = Vec::new();
        for k in r.keys.iter() {
            keys.push(b7_clone_val(k));
        }
        out.push(OutRow {
            vals,
            keys,
            ord: r.ord,
            bytes: r.bytes,
            col0_json: false,
        });
    }
    out
}

pub fn b7_ids(rows: &[OutRow]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    for r in rows.iter() {
        if let OwnedVal::Int(id) = &r.vals[0] {
            out.push(*id);
        } else {
            out.push(-999999);
        }
    }
    out
}

pub fn b7_order_query(desc: bool, nulls: NullPlacement, coll: Collation, key_count: u64) -> Query {
    let mut q = empty_query();
    q.exprs.push(ExprNode {
        kind: ExprKind::Lit(Val::Int(0)),
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
        affinity: Affinity::None,
        register_coll: None,
        collate: None,
    });
    q.facts.push(ExprFacts {
        declared: Some(coll),
        aff: Affinity::None,
        explicit: None,
        ep_collate: false,
        depth: 1,
        aggregate: false,
        window: false,
        need: 0,
    });
    q.order.push(OrderKey {
        expr: expr_id(0),
        desc,
        nulls,
        is_ord: false,
        ord: 0,
        ord_at: 0,
    });
    if key_count >= 2 {
        q.exprs.push(ExprNode {
            kind: ExprKind::Lit(Val::Int(0)),
            qualifier: None,
            outer_col: NO_TRIGGER_OUTER_COL,
            in_main: false,
            no_alias: false,
            from_outer: false,
            hint: 0,
            json_lit: JsonLit::None,
            affinity: Affinity::None,
            register_coll: None,
            collate: None,
        });
        q.facts.push(ExprFacts {
            declared: Some(Collation::Binary),
            aff: Affinity::None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        q.order.push(OrderKey {
            expr: expr_id(1),
            desc: !desc,
            nulls: NullPlacement::Native,
            is_ord: false,
            ord: 0,
            ord_at: 0,
        });
    }
    q
}

pub fn b7_check_sort(q: &Query, input: &[OutRow]) {
    let mut fast = b7_clone_rows(input);
    let mut ref_rows = b7_clone_rows(input);
    assert!(matches!(sort_results(q, &mut fast), Ok(_)));
    ref_rows.sort_by(|a: &OutRow, b: &OutRow| order_cmp(q, a, b));
    let a = b7_ids(&fast);
    let b = b7_ids(&ref_rows);
    assert_eq!(a.len() as u64, b.len() as u64);
    for i in 0..a.len() as u64 {
        assert_eq!(a[i as usize], b[i as usize]);
    }
}

#[test]
fn b7_join_flat_int_hash_preserves_duplicate_order_nulls_residuals_and_cross_left() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit(
            "CREATE TABLE l(id INTEGER PRIMARY KEY, k INTEGER, c1 TEXT, c2 TEXT, c3 TEXT, c4 TEXT, c5 TEXT, keep INTEGER);",
        );
        ddl.push_str("INSERT INTO l VALUES (1,10,'a','b','c','d','e',1),(2,NULL,'a','b','c','d','e',1),(3,20,'a','b','c','d','e',1),(4,30,'a','b','c','d','e',0),(5,-9223372036854775808,'a','b','c','d','e',1),(6,9223372036854775807,'a','b','c','d','e',1);");
        ddl.push_str("CREATE TABLE r(rid INTEGER PRIMARY KEY, k INTEGER, tag TEXT);");
        ddl.push_str("INSERT INTO r VALUES (1,10,'first'),(2,NULL,'nil'),(3,10,'second'),(4,10,'third'),(5,20,'only'),(6,30,'skip'),(7,-9223372036854775808,'min'),(8,9223372036854775807,'max');");
        ddl.push_str("CREATE TABLE empty_r(k INTEGER, tag TEXT);");
        ddl.push_str("CREATE TABLE null_r(k INTEGER, tag TEXT); INSERT INTO null_r VALUES (NULL,'x'),(NULL,'y');");
        let _ = b7_sql(&ddl)?;
        // Duplicate build-row order preserved without ORDER BY.
        assert_eq!(
            &*b7_sql("SELECT l.id, r.tag FROM l JOIN r ON l.k = r.k")?,
            "1\tfirst\n1\tsecond\n1\tthird\n3\tonly\n4\tskip\n5\tmin\n6\tmax\n"
        );
        // LEFT JOIN: NULL != NULL, unmatched rows padded with NULL.
        assert_eq!(
            &*b7_sql("SELECT l.id, r.tag FROM l LEFT JOIN r ON l.k = r.k")?,
            "1\tfirst\n1\tsecond\n1\tthird\n2\t\n3\tonly\n4\tskip\n5\tmin\n6\tmax\n"
        );
        // Nested ON residuals: partial and total filtering of duplicates.
        assert_eq!(
            &*b7_sql(
                "SELECT l.id, r.tag FROM l LEFT JOIN r ON l.k = r.k AND r.tag <> 'second' AND r.tag <> 'skip'"
            )?,
            "1\tfirst\n1\tthird\n2\t\n3\tonly\n4\t\n5\tmin\n6\tmax\n"
        );
        // Nested ON residual + WHERE filter.
        assert_eq!(
            &*b7_sql(
                "SELECT l.id, r.tag FROM l JOIN r ON l.k = r.k AND r.tag <> 'first' AND l.keep = 1 WHERE r.rid <= 5"
            )?,
            "1\tsecond\n1\tthird\n3\tonly\n"
        );
        // Reversed operand order in ON.
        assert_eq!(
            &*b7_sql("SELECT l.id, r.tag FROM l JOIN r ON r.k = l.k AND l.id = 1")?,
            "1\tfirst\n1\tsecond\n1\tthird\n"
        );
        // Empty and all-NULL right tables.
        assert_eq!(
            &*b7_sql("SELECT l.id FROM l JOIN empty_r ON l.k = empty_r.k")?,
            ""
        );
        assert_eq!(
            &*b7_sql("SELECT count(*) FROM l LEFT JOIN empty_r ON l.k = empty_r.k")?,
            "6\n"
        );
        assert_eq!(
            &*b7_sql("SELECT l.id FROM l JOIN null_r ON l.k = null_r.k")?,
            ""
        );
        assert_eq!(
            &*b7_sql("SELECT count(*) FROM l LEFT JOIN null_r ON l.k = null_r.k")?,
            "6\n"
        );
        // IS in ON matches NULL = NULL (not stripped, not hashed as =).
        assert_eq!(
            &*b7_sql(
                "SELECT l.id, r.tag FROM l JOIN r ON l.k IS r.k WHERE l.id <= 2 ORDER BY l.id, r.rid"
            )?,
            "1\tfirst\n1\tsecond\n1\tthird\n2\tnil\n"
        );
        // CROSS JOIN still works.
        assert_eq!(
            &*b7_sql(
                "SELECT count(*) FROM (SELECT id FROM l WHERE id <= 2) CROSS JOIN (SELECT rid FROM r WHERE rid <= 3)"
            )?,
            "6\n"
        );
        Ok(())
    }
}

#[test]
fn b7_join_affinity_real_text_nocase_and_multi_key_fallbacks() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE a(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str("INSERT INTO a VALUES (1,1),(2,1.0),(3,1.5),(4,'1'),(5,'01'),(6,'abc'),(7,9223372036854775808.0),(8,9223372036854775807),(9,-0.0),(10,NULL);");
        // Strictly integer right side (exercises ProbeInt with real/text probes).
        ddl.push_str("CREATE TABLE b_int(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str("INSERT INTO b_int VALUES (1,1),(2,0),(3,9223372036854775807),(4,NULL);");
        // Mixed right side with 1.0, '1', '01' (exercises generic Probe fallback).
        ddl.push_str("CREATE TABLE b_mix(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str(
            "INSERT INTO b_mix VALUES (1,1.0),(2,1.5),(3,'01'),(4,9223372036854775808.0),(5,NULL);",
        );
        // TEXT right side with BINARY vs NOCASE.
        ddl.push_str("CREATE TABLE t1(id INTEGER PRIMARY KEY, k TEXT); INSERT INTO t1 VALUES (1,'Aa'),(2,'1'),(3,'bb'),(4,NULL);");
        ddl.push_str("CREATE TABLE t2(id INTEGER PRIMARY KEY, k TEXT); INSERT INTO t2 VALUES (1,'aa'),(2,'1'),(3,'AA'),(4,NULL);");
        // Compare against un-indexed forced nested loop using `+0` / `||''`.
        let _ = b7_sql(&ddl)?;
        let got_int = b7_sql(
            "SELECT a.id, b_int.id FROM a JOIN b_int ON a.k = b_int.k ORDER BY a.id, b_int.id",
        )?;
        let ref_int = b7_sql(
            "SELECT a.id, b_int.id FROM a JOIN b_int ON (a.k = b_int.k OR 1 = 0) ORDER BY a.id, b_int.id",
        )?;
        assert_eq!(&*got_int, &*ref_int);
        let got_mix = b7_sql(
            "SELECT a.id, b_mix.id FROM a JOIN b_mix ON a.k = b_mix.k ORDER BY a.id, b_mix.id",
        )?;
        let ref_mix = b7_sql(
            "SELECT a.id, b_mix.id FROM a JOIN b_mix ON (a.k = b_mix.k OR 1 = 0) ORDER BY a.id, b_mix.id",
        )?;
        assert_eq!(&*got_mix, &*ref_mix);
        // Dynamic TEXT values inside a BLOB/NONE affinity table must not match integer.
        let _ = b7_sql(
            "CREATE TABLE u1(id INTEGER PRIMARY KEY, k); INSERT INTO u1 VALUES (1,1),(2,'1'),(3,1.0);",
        )?;
        let _ = b7_sql("CREATE TABLE u2(id INTEGER PRIMARY KEY, k); INSERT INTO u2 VALUES (1,1);")?;
        assert_eq!(
            &*b7_sql("SELECT u1.id FROM u1 JOIN u2 ON u1.k = u2.k ORDER BY u1.id")?,
            "1\n3\n"
        );
        // NOCASE collation must fall back cleanly.
        assert_eq!(
            &*b7_sql(
                "SELECT t1.id, t2.id FROM t1 JOIN t2 ON t1.k = t2.k COLLATE NOCASE ORDER BY t1.id, t2.id"
            )?,
            "1\t1\n1\t3\n2\t2\n"
        );
        assert_eq!(
            &*b7_sql("SELECT t1.id, t2.id FROM t1 JOIN t2 ON t1.k = t2.k ORDER BY t1.id, t2.id")?,
            "2\t2\n"
        );
        // REAL-stored keys vs INTEGER-stored keys (both directions: ProbeInt and generic Probe fallback).
        let _ = b7_sql(
            "CREATE TABLE a_real(id INTEGER PRIMARY KEY, k REAL); INSERT INTO a_real VALUES (1,1.0),(2,1.5),(3,-0.0),(4,9223372036854775808.0),(5,9007199254740992.0),(6,NULL);",
        )?;
        let _ = b7_sql(
            "CREATE TABLE b_big(id INTEGER PRIMARY KEY, k INTEGER); INSERT INTO b_big VALUES (1,1),(2,0),(3,9223372036854775807),(4,9007199254740993),(5,9007199254740992);",
        )?;
        assert_eq!(
            &*b7_sql(
                "SELECT a_real.id, b_big.id FROM a_real JOIN b_big ON a_real.k = b_big.k ORDER BY a_real.id"
            )?,
            "1\t1\n3\t2\n5\t5\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT b_big.id, a_real.id FROM b_big JOIN a_real ON b_big.k = a_real.k ORDER BY b_big.id"
            )?,
            "1\t1\n2\t3\n5\t5\n"
        );
        // Multi-key join.
        let _ = b7_sql(
            "CREATE TABLE m1(k1 INT, k2 INT, v TEXT); INSERT INTO m1 VALUES (1,1,'a'),(1,2,'b'),(2,1,'c');",
        )?;
        let _ = b7_sql(
            "CREATE TABLE m2(k1 INT, k2 INT, w TEXT); INSERT INTO m2 VALUES (1,2,'B1'),(1,2,'B2'),(1,3,'X');",
        )?;
        assert_eq!(
            &*b7_sql("SELECT m1.v, m2.w FROM m1 JOIN m2 ON m1.k1 = m2.k1 AND m1.k2 = m2.k2")?,
            "b\tB1\nb\tB2\n"
        );
        Ok(())
    }
}

#[test]
fn b7_join_a_stripped_equality_keeps_three_valued_residual_evaluation() -> TestResult {
    {
        let _fs = MemRoot::new();

        // `a.f` is NULL, so ON must still evaluate `abs(b.v)` and overflow.
        let mut cte = Str::lit(
            "WITH a(k,f) AS (VALUES(1,NULL)), b(k,v) AS (VALUES(1,-9223372036854775808)) ",
        );
        cte.push_str("SELECT a.k FROM a LEFT JOIN b ON a.k=b.k AND a.f AND abs(b.v)");
        assert!(matches!(b7_sql(&cte), Err(Error::IntegerOverflow)));
        let _ = b7_sql(
            "CREATE TABLE ja(k INTEGER, f INTEGER); INSERT INTO ja VALUES (1,NULL); CREATE TABLE jb(k INTEGER, v INTEGER); INSERT INTO jb VALUES (1,-9223372036854775808);",
        )?;
        let nested = "SELECT ja.k FROM ja LEFT JOIN jb ON ja.k=jb.k AND ja.f AND abs(jb.v)";
        let grouped = "SELECT ja.k FROM ja LEFT JOIN jb ON ja.k=jb.k AND (ja.f AND abs(jb.v))";
        assert!(matches!(b7_sql(nested), Err(Error::IntegerOverflow)));
        assert!(matches!(b7_sql(grouped), Err(Error::IntegerOverflow)));
        let _ = b7_sql("CREATE INDEX jb_k ON jb(k);")?;
        assert!(matches!(b7_sql(nested), Err(Error::IntegerOverflow)));
        assert!(matches!(b7_sql(grouped), Err(Error::IntegerOverflow)));
        Ok(())
    }
}

#[test]
fn b7_budget_sparse_join_and_duplicate_in_keys_fall_back_to_generic_lookups() -> TestResult {
    // One non-NULL key among many NULLs: the flat table's per-row arrays exceed
    // the remaining budget while the generic lookup still fits.
    let mut rel = Relation {
        rowids_presence: RowidsPresence::Required,
        cols: Vec::new(),
        set_coll: Vec::new(),
        in_coll: Vec::new(),
        rows: Vec::new(),
        pull: None,
        rowids: Vec::new(),
        storage: Vec::new(),
        outer: None,
        in_explicit: Vec::new(),
        in_agg_ep: Vec::new(),
        in_aff: Vec::new(),
        col_kind: Vec::new(),
        values_shape: ValuesShape::None,
        values_merged_rows: Vec::new(),
        values_later_coll: false,
        is_multi_values: false,
        is_compound: false,
        row_errs: Vec::new(),
        poison_errs: Vec::new(),
        ordered: OrderRows {
            vals: Vec::new(),
            arena: Vec::new(),
            slots: Vec::new(),
            width: 0,
            pos: 0,
            end: 0,
            retained: 0,
        },
        order_keys: Vec::new(),
        order_wrapped_values: false,
        fts_missing: Vec::new(),
        retained: 0,
        skipped: 0,
    };
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Int(5)],
        keys: Vec::new(),
        ord: 0,
        bytes: 0,
        col0_json: false,
    });
    for _ in 0..10u64 {
        rel.rows.push(OutRow {
            vals: vec![OwnedVal::Null],
            keys: Vec::new(),
            ord: 0,
            bytes: 0,
            col0_json: false,
        });
    }
    let k = JoinKey {
        left: 0,
        right: 0,
        coll: Collation::Binary,
        mode: KeyCoercion::Number,
        matched: expr_id(0),
        can_strip: true,
    };
    let mut retained: u64 = MAX_RETAINED - 150;
    assert!(matches!(
        build_int_lookup_rows_with_key(k, &rel, &[], false, default_hash_key(), &mut retained),
        None
    ));
    assert_eq!(retained, MAX_RETAINED - 150);
    let lookup = build_lookup_with_key(k, &rel, default_hash_key(), &mut retained)?;
    assert!(lookup.runs.len() == 1 && retained == MAX_RETAINED - 29);
    // Two distinct values repeated: the open-addressed set sizes by entries, the
    // generic index by distinct keys.
    let mut keys: Vec<Val> = Vec::new();
    for i in 0..40u64 {
        keys.push(if i % 2 == 0 {
            Val::Int(1)
        } else {
            Val::Int(65537)
        });
    }
    let mut has_null = false;
    let mut budget: u64 = MAX_RETAINED - 1000;
    assert!(matches!(
        try_build_int_set_with_key(&keys, default_hash_key(), &mut has_null, &mut budget),
        None
    ));
    assert_eq!(budget, MAX_RETAINED - 1000);
    Ok(())
}

#[test]
fn b7_subquery_int_set_3vl_nulls_empty_set_mixed_types_and_scratch_reuse() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit(
            "CREATE TABLE s_null(x INTEGER); INSERT INTO s_null VALUES (1),(NULL),(3),(1);",
        );
        ddl.push_str("CREATE TABLE s_int(x INTEGER); INSERT INTO s_int VALUES (1),(0),(-9223372036854775808),(9223372036854775807);");
        ddl.push_str("CREATE TABLE s_empty(x INTEGER);");
        ddl.push_str("CREATE TABLE s_only_null(x INTEGER); INSERT INTO s_only_null VALUES (NULL);");
        ddl.push_str("CREATE TABLE s_mix(x); INSERT INTO s_mix VALUES (1),(1.5),('Hello '),('world'),(X'CAFE');");
        ddl.push_str("CREATE TABLE probes(id INTEGER PRIMARY KEY, p); INSERT INTO probes VALUES (1,1),(2,2),(3,NULL),(4,1.0),(5,1.5),(6,-0.0),(7,-9223372036854775808),(8,9223372036854775807),(9,9223372036854775808.0);");
        let _ = b7_sql(&ddl)?;
        // Exact 3VL for IN / NOT IN with NULL.
        assert_eq!(
            &*b7_sql(
                "SELECT 1 IN (SELECT x FROM s_null), 2 IN (SELECT x FROM s_null), NULL IN (SELECT x FROM s_null)"
            )?,
            "1\t\t\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT 1 NOT IN (SELECT x FROM s_null), 2 NOT IN (SELECT x FROM s_null), NULL NOT IN (SELECT x FROM s_null)"
            )?,
            "0\t\t\n"
        );
        // Empty set: NULL IN () is FALSE, NULL NOT IN () is TRUE.
        assert_eq!(
            &*b7_sql(
                "SELECT NULL IN (SELECT x FROM s_empty), NULL NOT IN (SELECT x FROM s_empty), 1 IN (SELECT x FROM s_empty), 1 NOT IN (SELECT x FROM s_empty)"
            )?,
            "0\t1\t0\t1\n"
        );
        // Non-empty without NULL.
        assert_eq!(
            &*b7_sql(
                "SELECT NULL IN (SELECT x FROM s_int), NULL NOT IN (SELECT x FROM s_int), 1 IN (SELECT x FROM s_int), 2 IN (SELECT x FROM s_int)"
            )?,
            "\t\t1\t0\n"
        );
        // Only NULL.
        assert_eq!(
            &*b7_sql(
                "SELECT NULL IN (SELECT x FROM s_only_null), 1 IN (SELECT x FROM s_only_null), 1 NOT IN (SELECT x FROM s_only_null)"
            )?,
            "\t\t\n"
        );
        // Boundary ints, 1.0, 1.5, -0.0, 2^63.
        assert_eq!(
            &*b7_sql("SELECT id, p IN (SELECT x FROM s_int) FROM probes ORDER BY id")?,
            "1\t1\n2\t0\n3\t\n4\t1\n5\t0\n6\t1\n7\t1\n8\t1\n9\t0\n"
        );
        // Text probe under integer affinity vs none affinity.
        assert_eq!(
            &*b7_sql(
                "SELECT '1' IN (SELECT x FROM s_int), '1.0' IN (SELECT x FROM s_int), '2' IN (SELECT x FROM s_int)"
            )?,
            "1\t1\t0\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT '1' IN (SELECT x FROM s_mix), 1 IN (SELECT x FROM s_mix), 1.5 IN (SELECT x FROM s_mix)"
            )?,
            "0\t1\t1\n"
        );
        // Scratch tmp preservation across computed AggText / AggBlob probes and earlier concatenations.
        let _ = b7_sql(
            "CREATE TABLE words(id INTEGER PRIMARY KEY, a TEXT, b TEXT, raw BLOB); INSERT INTO words VALUES (1,'Hel','lo ',X'CAFE'),(2,'wor','ld',X'BEEF'),(3,'no','pe',NULL);",
        )?;
        assert_eq!(
            &*b7_sql(
                "SELECT a || '-' || b, (a || b) IN (SELECT x FROM s_mix), raw IN (SELECT x FROM s_mix), (a || b) COLLATE NOCASE IN (SELECT 'hello ' UNION ALL SELECT 'x'), (a || b) COLLATE RTRIM IN (SELECT 'Hello') FROM words ORDER BY id"
            )?,
            "Hel-lo \t1\t1\t1\t1\nwor-ld\t1\t0\t0\t0\nno-pe\t0\t\t0\t0\n"
        );
        // Multiple IN probes across 100 rows reusing scratch Bytes.
        let mut seed = Str::lit(
            "CREATE TABLE big(id INTEGER PRIMARY KEY, k INTEGER); INSERT INTO big VALUES (1,1)",
        );
        for i in 2..101u64 {
            seed.push_str(&Str::from(format!(",({i},{})", i % 5)));
        }
        let _ = b7_sql(&seed)?;
        assert_eq!(
            &*b7_sql("SELECT count(*) FROM big WHERE k IN (SELECT x FROM s_int)")?,
            "40\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT count(*) FROM big WHERE EXISTS (SELECT 1 FROM s_int WHERE s_int.x = big.k)"
            )?,
            "40\n"
        );
        // DML subquery Membership path (`write/subquery.blood`).
        assert_eq!(
            &*b7_sql("DELETE FROM big WHERE k IN (SELECT x FROM s_int); SELECT count(*) FROM big")?,
            "60\n"
        );
        Ok(())
    }
}

#[test]
fn b7_topk_and_predicates_nulls_offset_limit_0_overflow_and_defaults() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit(
            "PRAGMA page_size=512; CREATE TABLE items(id INTEGER PRIMARY KEY, grp INTEGER, active INTEGER, score INTEGER, tag TEXT, bio TEXT);",
        );
        ddl.push_str("INSERT INTO items VALUES (1,1,1,NULL,'Hi','short')");
        for i in 2..160u64 {
            let grp: u64 = i % 3;
            let act: u64 = if i % 4 == 0 { 0 } else { 1 };
            let score: u64 = (i * 37) % 23;
            let tag = if i % 2 == 0 {
                Str::lit("Hi")
            } else {
                Str::lit("lo")
            };
            ddl.push_str(&Str::from(format!(
                ",({i},{grp},{act},{score},'{tag}','row-{i}-payload')"
            )));
        }
        ddl.push_str("; INSERT INTO items VALUES (200,1,1,-500,'Hi',printf('%2000s','OVER'));");
        let _ = b7_sql(&ddl)?;
        // Compare fast_topk with AND filter against boxed `score+0` path.
        let q1 = "SELECT id, score, length(bio) FROM items WHERE grp = 1 AND active = 1 ORDER BY score ASC, id ASC LIMIT 5";
        let r1 = "SELECT id, score, length(bio) FROM items WHERE grp = 1 AND active = 1 ORDER BY score+0 ASC, id+0 ASC LIMIT 5";
        assert_eq!(&*b7_sql(q1)?, &*b7_sql(r1)?);
        let q2 = "SELECT id, score, length(bio) FROM items WHERE grp = 1 AND active = 1 AND score IS NOT NULL ORDER BY score ASC LIMIT 5 OFFSET 2";
        let r2 = "SELECT id, score, length(bio) FROM items WHERE grp = 1 AND active = 1 AND score IS NOT NULL ORDER BY score+0 ASC LIMIT 5 OFFSET 2";
        assert_eq!(&*b7_sql(q2)?, &*b7_sql(r2)?);
        let q3 = "SELECT id, score FROM items WHERE grp = 1 AND tag = 'hi' COLLATE NOCASE ORDER BY score DESC NULLS FIRST LIMIT 6 OFFSET 1";
        let r3 = "SELECT id, score FROM items WHERE grp = 1 AND tag = 'hi' COLLATE NOCASE ORDER BY score+0 DESC NULLS FIRST LIMIT 6 OFFSET 1";
        assert_eq!(&*b7_sql(q3)?, &*b7_sql(r3)?);
        let q4 = "SELECT id, score FROM items WHERE grp = 1 ORDER BY score ASC NULLS LAST LIMIT 6 OFFSET 1";
        let r4 = "SELECT id, score FROM items WHERE grp = 1 ORDER BY score+0 ASC NULLS LAST LIMIT 6 OFFSET 1";
        assert_eq!(&*b7_sql(q4)?, &*b7_sql(r4)?);
        // Tie stability on DESC.
        let q5 =
            "SELECT id, score FROM items WHERE grp = 1 AND active = 1 ORDER BY score DESC LIMIT 10";
        let r5 = "SELECT id, score FROM items WHERE grp = 1 AND active = 1 ORDER BY score+0 DESC LIMIT 10";
        assert_eq!(&*b7_sql(q5)?, &*b7_sql(r5)?);
        // LIMIT 0 and huge OFFSET.
        assert_eq!(
            &*b7_sql("SELECT id FROM items WHERE grp = 1 ORDER BY score LIMIT 0")?,
            ""
        );
        assert_eq!(
            &*b7_sql("SELECT id FROM items WHERE grp = 1 ORDER BY score LIMIT 5 OFFSET 999")?,
            ""
        );
        // Unsupported OR predicate falls back cleanly.
        assert_eq!(
            &*b7_sql(
                "SELECT id FROM items WHERE grp = 1 OR grp = 2 ORDER BY score ASC, id ASC LIMIT 4"
            )?,
            &*b7_sql(
                "SELECT id FROM items WHERE grp = 1 OR grp = 2 ORDER BY score+0 ASC, id+0 ASC LIMIT 4"
            )?
        );
        // Verify overflow row's full payload is materialized when selected via seek_local_rowid -> .Overflow.
        let ov = b7_sql(
            "SELECT id, substr(bio, 1997, 4) FROM items WHERE grp = 1 AND score IS NOT NULL ORDER BY score ASC LIMIT 1",
        )?;
        assert_eq!(&*ov, "200\tOVER\n");
        // Overflowing filter column falls back cleanly.
        let _ = b7_sql(
            "CREATE TABLE ovf(id INTEGER PRIMARY KEY, pad TEXT, k INTEGER, sc INTEGER); INSERT INTO ovf VALUES (1, printf('%1500s','a'), 1, 20), (2, printf('%1500s','b'), 1, 10), (3, 'c', 2, 1);",
        )?;
        assert_eq!(
            &*b7_sql("SELECT id FROM ovf WHERE k = 1 ORDER BY sc LIMIT 1")?,
            "2\n"
        );
        // Short record with ALTER TABLE ADD COLUMN DEFAULT falls back cleanly.
        let _ = b7_sql(
            "CREATE TABLE alt(id INTEGER PRIMARY KEY, sc INTEGER); INSERT INTO alt VALUES (1, 10), (2, 5); ALTER TABLE alt ADD COLUMN flag INTEGER DEFAULT 7; INSERT INTO alt VALUES (3, 1, 9);",
        )?;
        assert_eq!(
            &*b7_sql("SELECT id, flag FROM alt WHERE flag = 7 ORDER BY sc LIMIT 2")?,
            "2\t7\n1\t7\n"
        );
        // Verify peak_rows matches LIMIT + OFFSET under filtered fast_topk, and
        // plain-column projection exercises `.Overflow` inside `fast_materialize`.
        {
            let db = Database::open("/db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let rs = db.query("SELECT id FROM items WHERE grp = 1 AND active = 1 ORDER BY score ASC LIMIT 3 OFFSET 2")?;
            assert!(rs.rows.len() == 3 && rs.outcome.peak_rows == 5);
            let ov_rs = db.query("SELECT id, bio FROM items WHERE grp = 1 AND score IS NOT NULL ORDER BY score ASC LIMIT 1")?;
            assert!(ov_rs.rows.len() == 1 && ov_rs.outcome.peak_rows == 1);
            assert!(matches!(ov_rs.rows[0].vals[0], OwnedVal::Int(200)));
            assert!(
                matches!(&ov_rs.rows[0].vals[1], OwnedVal::Text(txt) if txt.len() == 2000 && &txt[1996..2000] == b"OVER")
            );
        }
        // Fallible projection on an evicted row must still raise IntegerOverflow, matching the generic path.
        let _ = b7_sql(
            "CREATE TABLE ov_err(k INTEGER, v INTEGER); INSERT INTO ov_err VALUES (2, -9223372036854775808), (1, 7);",
        )?;
        assert!(matches!(
            b7_sql("SELECT abs(v) FROM ov_err WHERE k > 0 ORDER BY k LIMIT 1"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            b7_sql("SELECT abs(v) FROM ov_err WHERE k > 0 ORDER BY k+0 LIMIT 1"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            b7_sql("SELECT abs(v) FROM ov_err ORDER BY k LIMIT 1"),
            Err(Error::IntegerOverflow)
        ));
        Ok(())
    }
}

#[test]
fn b7_topk_an_overflowing_row_hands_the_scan_back_to_the_generic_loader() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = b7_sql(
            "PRAGMA page_size=512; CREATE TABLE t(k INTEGER, payload BLOB); INSERT INTO t VALUES (2, X'02'), (1, X'01'), (3, NULL);",
        )?;
        // Each shape reads `payload` (projected or filtered) on a row it may evict.
        let shapes = [
            (
                Str::lit("SELECT payload FROM t WHERE k > 0 ORDER BY k LIMIT 1"),
                Str::lit("SELECT payload FROM t WHERE k > 0 ORDER BY k+0 LIMIT 1"),
            ),
            (
                Str::lit("SELECT rowid FROM t WHERE payload IS NULL ORDER BY k LIMIT 1"),
                Str::lit("SELECT rowid FROM t WHERE payload IS NULL ORDER BY k+0 LIMIT 1"),
            ),
            (
                Str::lit("SELECT k, payload FROM t ORDER BY k"),
                Str::lit("SELECT k, payload FROM t ORDER BY k+0"),
            ),
        ];
        for (fast, generic) in shapes.iter() {
            assert_eq!(&*b7_route(fast)?, "topk");
        }
        assert_eq!(&*b7_sql(&shapes[1].0)?, "3\n");
        let _ = b7_sql("UPDATE t SET payload = zeroblob(2000) WHERE k = 2;")?;
        for (fast, generic) in shapes.iter() {
            assert_eq!(&*b7_route(fast)?, "generic");
            assert_eq!(&*b7_sql(fast)?, &*b7_sql(generic)?);
        }
        assert_eq!(&*b7_sql(&shapes[1].0)?, "3\n");
        Ok(())
    }
}

/// Which fast path answers `sql` over "/db": "topk", "agg", or "generic" when
/// each declines the shape or hands a row back.
pub fn b7_route(sql: &str) -> Result<Str, Error> {
    let p = Pager::open("/db")?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let Some(ti) = s.table_index(&q.sources[0].name) else {
        return Err(Error::NotFound);
    };
    let table = &s.tables[ti as usize];
    let t = TableRef {
        cols: &table.cols,
        without_rowid: table.without_rowid,
        rowid_alias: table.rowid_alias,
        root: table.root,
        generated: None,
    };
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        hash_key: default_hash_key(),
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        pass: ReadPass::Direct,
        describe_only: false,
        no_values_merge: false,
        no_cte_cache: false,
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
        outer: None,
        outer_extra: Vec::new(),
        used_outer: false,
        used_nondet: false,
        spec_work: 0,
        total_spec_work: 0,
        push_work: 0,
        correlated_execs: 0,
        min_non_trig_depth: u32::MAX,
        min_outer_depth: u32::MAX,
        outer_refs: Vec::new(),
        fragments: Vec::new(),
        tracking: false,
        resolved: Vec::new(),
        fts_plans: Vec::new(),
        schema_trust: SchemaTrust::Trusted,
        trust_check: TrustCheck::Enforce,
        saw_untrusted: false,
        trust_rejected: false,
    };
    q.sql = live_sql(p);
    prepare_nested_mode(p, &mut q, &s, &mut env, 1, false)?;
    bind_query(&mut q, t)?;
    let mut rel = relation();
    let mut out = Output::memory();
    let mode = Run {
        destination: Destination::Typed,
        header: false,
        pull: false,
        exists_only: false,
        trusted_indexes: false,
        depth: 0,
        key_proj: KeyProj::None,
        pushed: PushedRef::Absent,
    };
    if matches!(fast_topk(p, &q, t, mode, &mut rel, &mut out)?, Some(_)) {
        return Ok(Str::lit("topk"));
    }
    if q.has_agg
        && matches!(
            fast_agg(p, &q, t, mode, &mut rel, &mut out)?,
            FastAggRun::Done(_)
        )
    {
        return Ok(Str::lit("agg"));
    }
    Ok(Str::lit("generic"))
}

#[test]
fn b7_results_flat_int_sort_matches_order_cmp_on_nulls_extremes_ties_and_fallbacks() -> TestResult {
    let base: Vec<OutRow> = vec![
        b7_row(1, OwnedVal::Int(10), 50),
        b7_row(2, OwnedVal::Null, 40),
        b7_row(3, OwnedVal::Int(i64::MIN), 30),
        b7_row(4, OwnedVal::Int(10), 10),
        b7_row(5, OwnedVal::Int(i64::MAX), 20),
        b7_row(6, OwnedVal::Null, 5),
        b7_row(7, OwnedVal::Int(-1), 60),
        b7_row(8, OwnedVal::Int(0), 70),
        b7_row(9, OwnedVal::Int(10), 25),
    ];
    b7_check_sort(
        &b7_order_query(false, NullPlacement::Native, Collation::Binary, 1),
        &base,
    );
    b7_check_sort(
        &b7_order_query(true, NullPlacement::Native, Collation::Binary, 1),
        &base,
    );
    b7_check_sort(
        &b7_order_query(false, NullPlacement::First, Collation::Binary, 1),
        &base,
    );
    b7_check_sort(
        &b7_order_query(true, NullPlacement::First, Collation::Binary, 1),
        &base,
    );
    b7_check_sort(
        &b7_order_query(false, NullPlacement::Last, Collation::Binary, 1),
        &base,
    );
    b7_check_sort(
        &b7_order_query(true, NullPlacement::Last, Collation::Binary, 1),
        &base,
    );
    // Already-sorted input.
    let asc: Vec<OutRow> = vec![
        b7_row(1, OwnedVal::Int(-5), 1),
        b7_row(2, OwnedVal::Int(0), 2),
        b7_row(3, OwnedVal::Int(0), 3),
        b7_row(4, OwnedVal::Int(9), 4),
    ];
    b7_check_sort(
        &b7_order_query(false, NullPlacement::Native, Collation::Binary, 1),
        &asc,
    );
    // Mixed INT + REAL + TEXT fallback.
    let mixed: Vec<OutRow> = vec![
        b7_row(1, OwnedVal::Int(1), 4),
        b7_row(2, OwnedVal::Real(1.0), 2),
        b7_row(3, OwnedVal::Real(1.5), 1),
        b7_row(4, OwnedVal::Int(i64::MAX), 3),
        b7_row(5, OwnedVal::Real(9223372036854775808.0), 5),
        b7_row(6, OwnedVal::Text(own_bytes(b"a")), 6),
        b7_row(7, OwnedVal::Null, 7),
    ];
    b7_check_sort(
        &b7_order_query(false, NullPlacement::Native, Collation::Binary, 1),
        &mixed,
    );
    b7_check_sort(
        &b7_order_query(true, NullPlacement::First, Collation::Binary, 1),
        &mixed,
    );
    // Non-BINARY collation fallback.
    b7_check_sort(
        &b7_order_query(false, NullPlacement::Native, Collation::NoCase, 1),
        &base,
    );
    // Duplicate key AND duplicate ord must preserve original slice index order.
    let mut dup_ord: Vec<OutRow> = vec![
        b7_row(101, OwnedVal::Int(5), 7),
        b7_row(102, OwnedVal::Int(1), 7),
        b7_row(103, OwnedVal::Int(5), 7),
        b7_row(104, OwnedVal::Int(5), 7),
        b7_row(105, OwnedVal::Int(1), 7),
    ];
    assert!(matches!(
        sort_results(
            &b7_order_query(false, NullPlacement::Native, Collation::Binary, 1),
            &mut dup_ord
        ),
        Ok(_)
    ));
    let dup_ids = b7_ids(&dup_ord);
    assert!(
        dup_ids.len() == 5
            && dup_ids[0] == 102
            && dup_ids[1] == 105
            && dup_ids[2] == 101
            && dup_ids[3] == 103
            && dup_ids[4] == 104
    );
    // Multi-key fallback.
    let two: Vec<OutRow> = vec![
        b7_row2(1, OwnedVal::Int(2), OwnedVal::Int(1), 1),
        b7_row2(2, OwnedVal::Int(1), OwnedVal::Int(5), 2),
        b7_row2(3, OwnedVal::Int(1), OwnedVal::Int(9), 3),
        b7_row2(4, OwnedVal::Int(1), OwnedVal::Int(5), 4),
    ];
    b7_check_sort(
        &b7_order_query(false, NullPlacement::Native, Collation::Binary, 2),
        &two,
    );
    // End-to-end DISTINCT key buffer reuse across duplicate and unique rows.
    {
        let _fs = MemRoot::new();

        let mut seed = Str::lit(
            "CREATE TABLE d(id INTEGER PRIMARY KEY, a TEXT, b INTEGER); INSERT INTO d VALUES (1,'dup-0',0)",
        );
        for i in 2..120u64 {
            let m: u64 = i % 7;
            seed.push_str(&Str::from(format!(",({i},'dup-{m}',{m})")));
        }
        let _ = b7_sql(&seed)?;
        assert_eq!(
            &*b7_sql("SELECT count(*) FROM (SELECT DISTINCT a, b FROM d)")?,
            "7\n"
        );
        assert_eq!(
            &*b7_sql("SELECT DISTINCT b FROM d ORDER BY b DESC LIMIT 3")?,
            "6\n5\n4\n"
        );
        Ok(())
    }
}

#[test]
fn b7_index_prefix_search_wide_trailing_cols_overflow_ties_without_rowid_and_tiny_pool()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit(
            "PRAGMA page_size=512; CREATE TABLE wide(id INTEGER PRIMARY KEY, k INTEGER, p1 TEXT, p2 TEXT, p3 TEXT);",
        );
        ddl.push_str("CREATE INDEX ix_wide_asc ON wide(k, p1, p2, p3);");
        ddl.push_str("CREATE INDEX ix_wide_desc ON wide(k DESC, p1, p2, p3);");
        ddl.push_str("INSERT INTO wide VALUES (1,0,'aaaaaaaaaa','bbbbbbbbbb','cccccccccc')");
        for i in 2..180u64 {
            let k: u64 = i / 5;
            ddl.push_str(&Str::from(format!(
                ",({i},{k},'pad1-{i}-xxxxxxxxxxxx','pad2-{i}-yyyyyyyyyyyy','pad3-{i}-zzzzzzzzzzzz')"
            )));
        }
        // Trailing column overflow while leading key `k` stays local.
        ddl.push_str("; INSERT INTO wide VALUES (200, 17, printf('%1000s','T1'), 'y', 'z');");
        // Leading text key overflow (index cell col 0 overflows).
        ddl.push_str("CREATE TABLE ovk(id INTEGER PRIMARY KEY, k TEXT, v INTEGER); CREATE INDEX ix_ovk ON ovk(k);");
        ddl.push_str("INSERT INTO ovk VALUES (1, printf('%1200s','A'), 10), (2, printf('%1200s','B'), 20), (3, printf('%1200s','C'), 30), (4, 'short', 40);");
        // WITHOUT ROWID with secondary index + wide trailing columns.
        ddl.push_str("CREATE TABLE wr(pk1 INTEGER, pk2 TEXT, sk INTEGER, pad TEXT, PRIMARY KEY(pk1, pk2)) WITHOUT ROWID;");
        ddl.push_str("CREATE INDEX ix_wr_sk ON wr(sk, pad);");
        ddl.push_str("INSERT INTO wr VALUES (1,'a',10,'w1'),(2,'b',10,'w2'),(3,'c',20,printf('%900s','W3')),(4,'d',10,'w4');");
        for i in 5..80u64 {
            let sk: u64 = i % 15;
            ddl.push_str(&Str::from(format!(
                "; INSERT INTO wr VALUES ({i},'k{i}',{sk},'padding-value-{i}-long-text')"
            )));
        }
        let _ = b7_sql(&ddl)?;
        // Range and equality on composite wide index vs NOT INDEXED, including tiny 4-frame pool!
        for &frames in [0u64, 4u64].iter() {
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT id FROM wide INDEXED BY ix_wide_asc WHERE k = 17 ORDER BY id"
                )?,
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT id FROM wide NOT INDEXED WHERE k = 17 ORDER BY id"
                )?
            );
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT id FROM wide INDEXED BY ix_wide_asc WHERE k >= 10 AND k < 20 ORDER BY id"
                )?,
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT id FROM wide NOT INDEXED WHERE k >= 10 AND k < 20 ORDER BY id"
                )?
            );
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT id FROM wide INDEXED BY ix_wide_desc WHERE k BETWEEN 5 AND 18 ORDER BY id"
                )?,
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT id FROM wide NOT INDEXED WHERE k BETWEEN 5 AND 18 ORDER BY id"
                )?
            );
            // Overflowing leading index key via literal bound so narrow_index picks bounded IndexEq binary search.
            let mut ov_q = Str::lit("SELECT v FROM ovk INDEXED BY ix_ovk WHERE k = '");
            for _ in 0..1199u64 {
                ov_q.push_str(" ");
            }
            ov_q.push_str("B'");
            let (ov_out, ov_txt) = b7_pager_run("/db", frames, &ov_q)?;
            assert!(matches!(ov_out.plan, Plan::IndexEq) && ov_txt == "20\n");
            // WITHOUT ROWID secondary index scan + primary_hit.
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT pk1, pk2 FROM wr INDEXED BY ix_wr_sk WHERE sk = 10 ORDER BY pk1"
                )?,
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT pk1, pk2 FROM wr NOT INDEXED WHERE sk = 10 ORDER BY pk1"
                )?
            );
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT pk1, length(pad) FROM wr INDEXED BY ix_wr_sk WHERE sk = 20"
                )?,
                "3\t900\n"
            );
        }
        Ok(())
    }
}

#[test]
fn b7b_order_an_unbounded_integer_order_owns_each_row_once_and_matches_the_boxed_order()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit(
            "CREATE TABLE o(id INTEGER PRIMARY KEY, k INTEGER, v INTEGER, s TEXT, raw BLOB, r REAL);",
        );
        ddl.push_str("INSERT INTO o VALUES (1,10,10,'a',X'0102',1.5),(2,NULL,20,'b',X'',NULL),(3,-9223372036854775808,30,'min',NULL,0.5),");
        ddl.push_str("(4,10,40,NULL,X'6869',2.0),(5,9223372036854775807,50,'max',X'41',-0.5),(6,NULL,60,'n',NULL,3.0),");
        ddl.push_str("(7,-8796093022209,70,'lo',NULL,4.0),(8,8796093022208,80,'hi',NULL,5.0),(9,10,90,'tie',NULL,6.0),(10,0,100,'z',NULL,7.0);");
        ddl.push_str("CREATE TABLE p(id INTEGER PRIMARY KEY, k INTEGER, v INTEGER);");
        ddl.push_str("INSERT INTO p(id, k, v) SELECT id, (id * 37) % 23 - 11, id FROM o;");
        for i in 0..8u64 {
            ddl.push_str(&Str::from(format!(
                "INSERT INTO p(k, v) SELECT (v * 37 + {i}) % 23 - 11, v + 1000 FROM p;"
            )));
        }
        let _ = b7_sql(&ddl)?;
        for &clause in [
            "ORDER BY k",
            "ORDER BY k DESC",
            "ORDER BY k NULLS FIRST",
            "ORDER BY k NULLS LAST",
            "ORDER BY k DESC NULLS FIRST",
            "ORDER BY k DESC NULLS LAST",
            "WHERE id <= 6 ORDER BY k",
            "WHERE v >= 20 AND s IS NOT NULL ORDER BY k DESC",
            "WHERE id > 100 ORDER BY k",
            "WHERE id > 10 AND id < 5 ORDER BY k",
        ]
        .iter()
        {
            let sql = Str::from(format!("SELECT id, v, s, r FROM o {clause}"));
            assert_eq!(&*b7_route(&sql)?, "topk");
            assert_eq!(
                &*b7_sql(&sql)?,
                &*b7_sql(&sql.replace("ORDER BY k", "ORDER BY k+0"))?
            );
        }
        // Singleton rowid ranges delegate to generic scan_point -> seek_cell for sibling/leaf validation.
        let single_sql = "SELECT id, v, s, r FROM o WHERE id = 5 ORDER BY k";
        assert_eq!(&*b7_route(single_sql)?, "generic");
        assert_eq!(
            &*b7_sql(single_sql)?,
            &*b7_sql(&single_sql.replace("ORDER BY k", "ORDER BY k+0"))?
        );
        // Packed slots (a narrow key range) and full slots (i64 extremes) both keep ties in scan order.
        assert_eq!(&*b7_route("SELECT id, v FROM p ORDER BY k")?, "topk");
        assert_eq!(
            &*b7_sql("SELECT id, v FROM p ORDER BY k")?,
            &*b7_sql("SELECT id, v FROM p ORDER BY k, id")?
        );
        assert_eq!(
            &*b7_sql("SELECT id, v FROM p ORDER BY k DESC")?,
            &*b7_sql("SELECT id, v FROM p ORDER BY k DESC, id")?
        );
        // An ascending column that is not the rowid is already in order: no sort, same bytes.
        assert_eq!(&*b7_route("SELECT id, s FROM o ORDER BY v")?, "topk");
        assert_eq!(
            &*b7_sql("SELECT id, s FROM o ORDER BY v")?,
            &*b7_sql("SELECT id, s FROM o ORDER BY v+0")?
        );
        assert_eq!(
            &*b7_sql("SELECT id FROM o ORDER BY v DESC")?,
            "10\n9\n8\n7\n6\n5\n4\n3\n2\n1\n"
        );
        // A typed BLOB column moves to the caller as the stored bytes.
        let db = Database::open("/db")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let rs = db.query("SELECT id, raw FROM o WHERE id <= 6 ORDER BY k")?;
        assert!(
            rs.rows.len() == 6
                && rs.outcome.peak_rows == 6
                && matches!(rs.outcome.plan, Plan::RowidRange(_))
        );
        assert!(
            matches!(rs.rows[0].vals[0], OwnedVal::Int(2))
                && matches!(&rs.rows[0].vals[1], OwnedVal::Blob(b0) if b0.is_empty())
        );
        assert!(
            matches!(rs.rows[2].vals[0], OwnedVal::Int(3))
                && matches!(rs.rows[2].vals[1], OwnedVal::Null)
        );
        assert!(
            matches!(rs.rows[3].vals[0], OwnedVal::Int(1))
                && matches!(&rs.rows[3].vals[1], OwnedVal::Blob(b1) if b1 == &[1, 2])
        );
        assert!(
            matches!(rs.rows[4].vals[0], OwnedVal::Int(4))
                && matches!(&rs.rows[4].vals[1], OwnedVal::Blob(b4) if b4 == b"hi")
        );
        assert!(
            matches!(rs.rows[5].vals[0], OwnedVal::Int(5))
                && matches!(&rs.rows[5].vals[1], OwnedVal::Blob(b5) if b5 == b"A")
        );
        // Declined shapes: a REAL or TEXT key, two keys, an expression column, DISTINCT, OR.
        for &sql in [
            "SELECT id FROM o ORDER BY r",
            "SELECT id FROM o ORDER BY s",
            "SELECT id FROM o ORDER BY k, v",
            "SELECT id, v + 1 FROM o ORDER BY k",
            "SELECT DISTINCT k FROM o ORDER BY k",
            "SELECT id FROM o WHERE v = 10 OR v = 20 ORDER BY k",
        ]
        .iter()
        {
            assert_eq!(&*b7_route(sql)?, "generic");
        }
        Ok(())
    }
}

#[test]
fn b7b_order_a_late_row_the_registers_cannot_order_hands_back_and_large_limits_stay_generic()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit(
            "CREATE TABLE m(id INTEGER PRIMARY KEY, k INTEGER, v INTEGER); INSERT INTO m(id, k, v) VALUES (1, 5, 1);",
        );
        for _ in 0..9u64 {
            ddl.push_str("INSERT INTO m(k, v) SELECT (k * 7 + v) % 13, v + 1 FROM m;");
        }
        let _ = b7_sql(&ddl)?;
        assert_eq!(&*b7_route("SELECT id FROM m ORDER BY k")?, "topk");
        assert_eq!(
            &*b7_route("SELECT id FROM m ORDER BY k LIMIT 4096")?,
            "topk"
        );
        // LIMIT + OFFSET past the fixed heap belongs to the generic bounded sort.
        for &sql in [
            "SELECT id FROM m ORDER BY k LIMIT 4097",
            "SELECT id FROM m ORDER BY k LIMIT 4000 OFFSET 97",
        ]
        .iter()
        {
            assert_eq!(&*b7_route(sql)?, "generic");
            assert_eq!(
                &*b7_sql(sql)?,
                &*b7_sql(&sql.replace("ORDER BY k", "ORDER BY k, id"))?
            );
        }
        // The last row's TEXT key sorts after every integer; the scan hands it back whole.
        let _ = b7_sql("INSERT INTO m(k, v) VALUES ('zz', 0);")?;
        for (sql, tied) in [
            (
                Str::lit("SELECT id, k FROM m ORDER BY k"),
                Str::lit("SELECT id, k FROM m ORDER BY k, id"),
            ),
            (
                Str::lit("SELECT id, k FROM m ORDER BY k LIMIT 5"),
                Str::lit("SELECT id, k FROM m ORDER BY k, id LIMIT 5"),
            ),
            (
                Str::lit("SELECT id FROM m ORDER BY k DESC LIMIT 3"),
                Str::lit("SELECT id FROM m ORDER BY k DESC, id LIMIT 3"),
            ),
        ]
        .iter()
        {
            assert_eq!(&*b7_route(sql)?, "generic");
            assert_eq!(&*b7_sql(sql)?, &*b7_sql(tied)?);
        }
        assert_eq!(
            &*b7_sql("SELECT id FROM m ORDER BY k DESC LIMIT 1")?,
            "513\n"
        );
        Ok(())
    }
}

#[test]
fn b7b_in_count_over_integer_membership_answers_in_and_not_in_exactly() -> TestResult {
    {
        let _fs = MemRoot::new();

        // 1,000 integer keys 0..99 ten times each, then ten NULL keys.
        let mut ddl = Str::lit(
            "CREATE TABLE src(id INTEGER PRIMARY KEY, k INTEGER, r REAL); INSERT INTO src(id, k) VALUES (1, 1);",
        );
        ddl.push_str("INSERT INTO src(k) SELECT k FROM src; INSERT INTO src(k) SELECT k FROM src; INSERT INTO src(k) SELECT k FROM src;");
        for _ in 0..7u64 {
            ddl.push_str("INSERT INTO src(k) SELECT k FROM src;");
        }
        ddl.push_str("DELETE FROM src WHERE id > 1000; UPDATE src SET k = id % 100, r = id % 100;");
        ddl.push_str("INSERT INTO src(k) SELECT NULL FROM src WHERE id <= 10;");
        ddl.push_str(
            "CREATE TABLE s30(x INTEGER); INSERT INTO s30 SELECT k FROM src WHERE id <= 30;",
        );
        ddl.push_str("CREATE TABLE dup(x INTEGER); INSERT INTO dup SELECT 3 + id % 2 FROM src;");
        ddl.push_str("CREATE TABLE sparse(x INTEGER); INSERT INTO sparse VALUES (-9223372036854775808), (7), (9223372036854775807);");
        ddl.push_str("CREATE TABLE snull(x INTEGER); INSERT INTO snull VALUES (5), (NULL);");
        ddl.push_str("CREATE TABLE empty(x INTEGER); CREATE TABLE words(x TEXT); INSERT INTO words VALUES ('5');");
        ddl.push_str("CREATE TABLE ext(id INTEGER PRIMARY KEY, k INTEGER); INSERT INTO ext(k) VALUES (-9223372036854775808), (-9223372036854775807), (-9223372036854775806), (9223372036854775807), (NULL);");
        ddl.push_str("CREATE TABLE lo2(x INTEGER); INSERT INTO lo2 VALUES (-9223372036854775808), (-9223372036854775806);");
        ddl.push_str("CREATE TABLE hi2(x INTEGER); INSERT INTO hi2 VALUES (9223372036854775806), (9223372036854775807);");
        let _ = b7_sql(&ddl)?;
        for (sql, want) in [
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k IN (SELECT x FROM s30)"),
                Str::lit("300\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k NOT IN (SELECT x FROM s30)"),
                Str::lit("700\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE id <= 500 AND k IN (SELECT x FROM s30)"),
                Str::lit("150\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k IN (SELECT x FROM dup)"),
                Str::lit("20\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k IN (SELECT x FROM sparse)"),
                Str::lit("10\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k NOT IN (SELECT x FROM sparse)"),
                Str::lit("990\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k IN (SELECT x FROM snull)"),
                Str::lit("10\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k NOT IN (SELECT x FROM snull)"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k IN (SELECT x FROM empty)"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k NOT IN (SELECT x FROM empty)"),
                Str::lit("1010\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE r IN (SELECT x FROM s30)"),
                Str::lit("300\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE id IN (SELECT x FROM s30)"),
                Str::lit("30\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM ext WHERE k IN (SELECT x FROM lo2)"),
                Str::lit("2\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM ext WHERE k NOT IN (SELECT x FROM lo2)"),
                Str::lit("2\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM ext WHERE k IN (SELECT x FROM hi2)"),
                Str::lit("1\n"),
            ),
        ]
        .iter()
        {
            assert_eq!(&*b7_route(sql)?, "agg");
            assert_eq!(&*b7_sql(sql)?, &*want);
        }
        // Declined shapes: a TEXT set, NOT EXISTS, a disjunction, and LIMIT/OFFSET on the count still answer exactly.
        for (sql, want) in [
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k IN (SELECT x FROM words)"),
                Str::lit("10\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE NOT EXISTS (SELECT 1 FROM s30 WHERE s30.x = src.k)"),
                Str::lit("710\n"),
            ),
            (
                Str::lit("SELECT COUNT(*) FROM src WHERE k IN (SELECT x FROM s30) OR id = 1000"),
                Str::lit("301\n"),
            ),
        ]
        .iter()
        {
            assert_eq!(&*b7_route(sql)?, "generic");
            assert_eq!(&*b7_sql(sql)?, &*want);
        }
        assert_eq!(
            &*b7_sql("SELECT COUNT(*) FROM src WHERE k IN (SELECT x FROM s30) LIMIT 1 OFFSET 1")?,
            ""
        );
        // A late TEXT key is compared exactly, not handed back.
        let _ = b7_sql("INSERT INTO src(k) VALUES ('zz');")?;
        assert_eq!(
            &*b7_route("SELECT COUNT(*) FROM src WHERE k NOT IN (SELECT x FROM s30)")?,
            "agg"
        );
        assert_eq!(
            &*b7_sql("SELECT COUNT(*) FROM src WHERE k NOT IN (SELECT x FROM s30)")?,
            "701\n"
        );
        assert_eq!(
            &*b7_sql("SELECT COUNT(*) FROM src WHERE k IN (SELECT x FROM s30)")?,
            "300\n"
        );
        Ok(())
    }
}

#[test]
fn b7b_in_a_dense_integer_set_is_an_8_kib_bitset_that_wraps_exactly_at_the_extremes() -> TestResult
{
    let mut dense: Vec<Val> = vec![Val::Int(65535), Val::Null];
    for i in 0..1024u64 {
        dense.push(Val::Int((i * 64) as i64));
    }
    let mut has_null = false;
    let mut retained = 0u64;
    let Some(bits) =
        try_build_int_set_with_key(&dense, default_hash_key(), &mut has_null, &mut retained)
    else {
        return Err(Error::Corrupt.into());
    };
    assert!(has_null && bits.bits.len() == 1024 && bits.len == 1025 && retained == 8192);
    assert!(
        int_set_has(&bits, 0)
            && int_set_has(&bits, 65535)
            && !int_set_has(&bits, 65536)
            && !int_set_has(&bits, -1)
    );
    dense.push(Val::Int(65536));
    let Some(hash) =
        try_build_int_set_with_key(&dense, default_hash_key(), &mut has_null, &mut retained)
    else {
        return Err(Error::Corrupt.into());
    };
    assert!(
        hash.bits.is_empty()
            && hash.len == 1026
            && int_set_has(&hash, 65536)
            && !int_set_has(&hash, 65537)
    );
    let top: Vec<Val> = vec![Val::Int(i64::MAX - 1), Val::Int(i64::MAX)];
    let Some(wrap) =
        try_build_int_set_with_key(&top, default_hash_key(), &mut has_null, &mut retained)
    else {
        return Err(Error::Corrupt.into());
    };
    assert!(
        wrap.bits.len() == 1
            && int_set_has(&wrap, i64::MAX)
            && !int_set_has(&wrap, i64::MIN)
            && !int_set_has(&wrap, i64::MIN + 1)
    );
    // A charge past the budget yields to the generic lookup instead of failing.
    let pair: Vec<Val> = vec![Val::Int(0), Val::Int(100)];
    let mut full = MAX_RETAINED - 8;
    assert!(matches!(
        try_build_int_set_with_key(&pair, default_hash_key(), &mut has_null, &mut full),
        None
    ));
    let mut room = 0u64;
    let Some(small) =
        try_build_int_set_with_key(&pair, default_hash_key(), &mut has_null, &mut room)
    else {
        return Err(Error::Corrupt.into());
    };
    assert!(small.bits.len() == 2 && room == 16);
    Ok(())
}

#[test]
fn b7_join_indexed_4_way_left_affinity_collation_without_rowid_partial_desc_and_defaults()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Populate >= 80 rows per indexed table so direct index probes are exercised.
        let mut ddl = Str::lit("CREATE TABLE t1(a INTEGER PRIMARY KEY, b INTEGER, c TEXT);");
        ddl.push_str("CREATE TABLE t2(a INTEGER PRIMARY KEY, b INTEGER, c TEXT);");
        ddl.push_str("CREATE TABLE t3(a INTEGER PRIMARY KEY, b INTEGER, c TEXT);");
        ddl.push_str("CREATE TABLE t4(a INTEGER PRIMARY KEY, b INTEGER, c TEXT);");
        ddl.push_str("CREATE INDEX t1b ON t1(b); CREATE INDEX t1c ON t1(c);");
        ddl.push_str("CREATE INDEX t2b ON t2(b); CREATE INDEX t2c ON t2(c DESC);");
        ddl.push_str("CREATE INDEX t3bc ON t3(b, c); CREATE INDEX t4b ON t4(b);");
        ddl.push_str("CREATE TABLE u1(a INTEGER UNIQUE, b INTEGER, c TEXT);");
        ddl.push_str("CREATE TABLE u2(a INTEGER UNIQUE, b INTEGER, c TEXT);");
        ddl.push_str("CREATE INDEX u1c ON u1(c); CREATE INDEX u2c ON u2(c DESC);");
        ddl.push_str("INSERT INTO t1 VALUES (1,10,'alpha'),(2,20,'beta'),(3,30,'alpha'),(4,40,'gamma'),(5,50,'delta')");
        for i in 6..101u64 {
            ddl.push_str(&Str::from(format!(",({i},{},'pad{i}')", i * 10)));
        }
        ddl.push_str("; INSERT INTO t2 VALUES (1,2,'alpha'),(2,3,'beta'),(3,4,'gamma'),(4,5,'missing'),(5,1,'delta')");
        for i in 6..101u64 {
            ddl.push_str(&Str::from(format!(",({i},{},'pad{i}')", i + 1)));
        }
        ddl.push_str("; INSERT INTO t3 VALUES (1,1,'x'),(2,2,'y'),(3,3,'z'),(4,4,'w'),(5,999,'n')");
        for i in 6..101u64 {
            ddl.push_str(&Str::from(format!(",({i},{i},'p')")));
        }
        ddl.push_str(
            "; INSERT INTO t4 VALUES (1,1,'a'),(2,2,'b'),(3,3,'c'),(4,4,'d'),(5,5,'e'),(6,999,'f')",
        );
        for i in 7..101u64 {
            ddl.push_str(&Str::from(format!(",({i},{i},'q')")));
        }
        ddl.push_str("; INSERT INTO u1 SELECT a * 10, b, c FROM t1 WHERE a <= 80; INSERT INTO u1 VALUES (NULL, 4, 'alpha');");
        ddl.push_str("INSERT INTO u2 SELECT a, b, c FROM t2 WHERE a <= 80; INSERT INTO u2 VALUES (NULL, 99, 'missing');");
        let _ = b7_sql(&ddl)?;
        // 4-way IPK + secondary index join (range on rightmost table).
        assert_eq!(
            &*b7_sql(
                "SELECT t1.a, t1.c FROM t1, t2, t3, t4 WHERE t4.a BETWEEN 2 AND 4 AND t3.a = t4.b AND t2.a = t3.b AND t1.c = t2.c ORDER BY t1.a"
            )?,
            "2\tbeta\n4\tgamma\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT count(*) FROM t1, t2, t3, t4 WHERE t4.a BETWEEN 500 AND 600 AND t3.a = t4.b AND t2.a = t3.b AND t1.c = t2.c"
            )?,
            "0\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT count(*) FROM t1, t2, t3, t4 WHERE t4.a BETWEEN 4 AND 2 AND t3.a = t4.b AND t2.a = t3.b AND t1.c = t2.c"
            )?,
            "0\n"
        );
        // DESC secondary index probe and duplicate matches.
        assert_eq!(
            &*b7_sql(
                "SELECT t2.a, t1.a FROM t1 JOIN t2 ON t2.c = t1.c WHERE t1.a IN (1, 3, 4) ORDER BY t1.a, t2.a"
            )?,
            "1\t1\n1\t3\n3\t4\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT t1.a, t2.a FROM t2 JOIN t1 ON t1.c = t2.c WHERE t2.a = 1 ORDER BY t1.a"
            )?,
            "1\t1\n3\t1\n"
        );
        // NOT INDEXED stays exact.
        assert_eq!(
            &*b7_sql(
                "SELECT t1.a, t2.a FROM t1 NOT INDEXED JOIN t2 NOT INDEXED ON t1.c = t2.c WHERE t1.a <= 3 ORDER BY t1.a, t2.a"
            )?,
            "1\t1\n2\t2\n3\t1\n"
        );
        // UNIQUE (non-IPK) index range + text probe + NULL key handling.
        assert_eq!(
            &*b7_sql(
                "SELECT u1.a, u2.a FROM u1, u2 WHERE u2.a BETWEEN 1 AND 2 AND u1.c = u2.c ORDER BY u2.a, COALESCE(u1.a, -1)"
            )?,
            "\t1\n10\t1\n30\t1\n20\t2\n"
        );
        assert_eq!(
            &*b7_sql("SELECT count(*) FROM u1 JOIN u2 ON u1.a = u2.a")?,
            "8\n"
        );
        // Point lookup miss short-circuits an unindexed join.
        assert_eq!(
            &*b7_sql("SELECT count(*) FROM t1 JOIN t2 ON t1.b = t2.b WHERE t2.a = 9999")?,
            "0\n"
        );
        Ok(())
    }
}

#[test]
fn b7_join_left_join_filter_placement_partial_index_wide_columns_and_defaults() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE lj_l(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str(
            "CREATE TABLE lj_r(id INTEGER PRIMARY KEY, k INTEGER, flag INTEGER, pad TEXT);",
        );
        ddl.push_str("CREATE INDEX lj_rk ON lj_r(k);");
        ddl.push_str("INSERT INTO lj_l VALUES (1,10),(2,20),(3,30),(4,NULL),(5,40);");
        ddl.push_str("INSERT INTO lj_r VALUES (1,10,1,'p1'),(2,10,0,'p2'),(3,20,0,'p3'),(4,30,NULL,'p4'),(5,NULL,1,'p5')");
        for i in 6..90u64 {
            ddl.push_str(&Str::from(format!(",({i},{},1,'pad{i}')", 100 + i)));
        }
        ddl.push_str("; CREATE TABLE pi_l(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str("CREATE TABLE pi_r(id INTEGER PRIMARY KEY, k INTEGER, active INTEGER);");
        ddl.push_str("CREATE INDEX pi_rk ON pi_r(k) WHERE active = 1;");
        ddl.push_str("INSERT INTO pi_l VALUES (1,10),(2,20);");
        ddl.push_str("INSERT INTO pi_r VALUES (1,10,1),(2,10,0),(3,20,0)");
        for i in 4..90u64 {
            ddl.push_str(&Str::from(format!(",({i},{},1)", 100 + i)));
        }
        ddl.push_str("; CREATE TABLE sr_l(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str("CREATE TABLE sr_r(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str("INSERT INTO sr_l VALUES (1,10),(2,20);");
        ddl.push_str("INSERT INTO sr_r VALUES (1,10)");
        for i in 3..80u64 {
            ddl.push_str(&Str::from(format!(",({i},{})", 100 + i)));
        }
        ddl.push_str("; ALTER TABLE sr_r ADD COLUMN label TEXT DEFAULT 'def_lbl';");
        ddl.push_str("ALTER TABLE sr_r ADD COLUMN num INTEGER DEFAULT 42;");
        ddl.push_str("INSERT INTO sr_r VALUES (2,20,'custom',99);");
        ddl.push_str("CREATE INDEX sr_rk ON sr_r(k);");
        let _ = b7_sql(&ddl)?;
        assert_eq!(
            &*b7_sql(
                "SELECT lj_l.id, COALESCE(lj_r.id, -1) FROM lj_l LEFT JOIN lj_r ON lj_l.k = lj_r.k AND lj_r.flag = 1 ORDER BY lj_l.id, lj_r.id"
            )?,
            "1\t1\n2\t-1\n3\t-1\n4\t-1\n5\t-1\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT lj_l.id, COALESCE(lj_r.id, -1) FROM lj_l LEFT JOIN lj_r ON lj_l.k = lj_r.k WHERE lj_r.flag = 1 ORDER BY lj_l.id, lj_r.id"
            )?,
            "1\t1\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT lj_l.id FROM lj_l LEFT JOIN lj_r ON lj_l.k = lj_r.k WHERE lj_r.id IS NULL ORDER BY lj_l.id"
            )?,
            "4\n5\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT lj_l.id FROM lj_l LEFT JOIN lj_r ON lj_l.k = lj_r.k AND lj_r.flag = 1 WHERE lj_r.id IS NULL ORDER BY lj_l.id"
            )?,
            "2\n3\n4\n5\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT lj_l.id, COALESCE(lj_r.id, -1) FROM lj_l LEFT JOIN lj_r ON lj_l.k = lj_r.k WHERE lj_r.flag IS NULL ORDER BY lj_l.id, lj_r.id"
            )?,
            "3\t4\n4\t-1\n5\t-1\n"
        );
        // Also verify materialized LEFT JOIN (unindexed via NOT INDEXED).
        assert_eq!(
            &*b7_sql(
                "SELECT lj_l.id, COALESCE(lj_r.id, -1) FROM lj_l LEFT JOIN lj_r NOT INDEXED ON lj_l.k = lj_r.k AND lj_r.flag = 1 ORDER BY lj_l.id, lj_r.id"
            )?,
            "1\t1\n2\t-1\n3\t-1\n4\t-1\n5\t-1\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT lj_l.id FROM lj_l LEFT JOIN lj_r NOT INDEXED ON lj_l.k = lj_r.k WHERE lj_r.id IS NULL ORDER BY lj_l.id"
            )?,
            "4\n5\n"
        );
        // Partial index must never drop rows outside its predicate.
        assert_eq!(
            &*b7_sql(
                "SELECT pi_l.id, pi_r.id FROM pi_l JOIN pi_r ON pi_l.k = pi_r.k ORDER BY pi_l.id, pi_r.id"
            )?,
            "1\t1\n1\t2\n2\t3\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT pi_r.id FROM pi_l JOIN pi_r ON pi_l.k = pi_r.k WHERE pi_r.k = 20 ORDER BY pi_r.id"
            )?,
            "3\n"
        );
        // Short records with ALTER TABLE DEFAULT values on indexed probe and hash path.
        assert_eq!(
            &*b7_sql(
                "SELECT sr_l.id, sr_r.label, sr_r.num FROM sr_l JOIN sr_r ON sr_l.k = sr_r.k ORDER BY sr_l.id"
            )?,
            "1\tdef_lbl\t42\n2\tcustom\t99\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT sr_l.id, sr_r.label, sr_r.num FROM sr_l JOIN sr_r NOT INDEXED ON sr_l.k = sr_r.k ORDER BY sr_l.id"
            )?,
            "1\tdef_lbl\t42\n2\tcustom\t99\n"
        );
        // Wide unused TEXT and BLOB columns with SELECT COUNT(*) and SELECT t.*.
        let mut wide =
            Str::lit("CREATE TABLE w1(id INTEGER PRIMARY KEY, k INTEGER, big TEXT, raw BLOB);");
        wide.push_str("CREATE TABLE w2(id INTEGER PRIMARY KEY, k INTEGER, big TEXT, raw BLOB);");
        wide.push_str("CREATE TABLE w3(id INTEGER PRIMARY KEY, k INTEGER, v INTEGER, big TEXT);");
        let _ = b7_sql(&wide)?;
        let mut ins = Str::lit("INSERT INTO w1 VALUES (1,10,zeroblob(0),''),");
        ins.push_str("(2,20,'long_text_payload_unused',x'deadbeef');");
        ins.push_str(
            "INSERT INTO w2 VALUES (1,10,'unused_w2',x'01020304'),(2,20,'unused_w2_b',x'0506');",
        );
        ins.push_str("INSERT INTO w3 VALUES (1,10,7,'u1'),(2,20,13,'u2');");
        let _ = b7_sql(&ins)?;
        assert_eq!(
            &*b7_sql(
                "SELECT count(*), sum(w3.v) FROM w1 JOIN w2 ON w1.k = w2.k JOIN w3 ON w2.k = w3.k"
            )?,
            "2\t20\n"
        );
        assert_eq!(
            &*b7_sql("SELECT w3.* FROM w1 JOIN w3 ON w1.k = w3.k WHERE w1.id = 2")?,
            "2\t20\t13\tu2\n"
        );
        Ok(())
    }
}

#[test]
fn b7_join_indexed_affinity_boundaries_collations_without_rowid_self_join_and_eviction()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = b7_sql(
            "CREATE TABLE af_int(id INTEGER PRIMARY KEY, k INTEGER); CREATE INDEX af_int_k ON af_int(k); CREATE TABLE af_txt(id INTEGER PRIMARY KEY, k TEXT); CREATE INDEX af_txt_k ON af_txt(k); CREATE TABLE af_real(id INTEGER PRIMARY KEY, k REAL); CREATE INDEX af_real_k ON af_real(k); CREATE TABLE af_none(id INTEGER PRIMARY KEY, k); CREATE INDEX af_none_k ON af_none(k);",
        )?;
        let mut s1 = Str::lit(
            "INSERT INTO af_int VALUES (1,1),(2,0),(3,9007199254740992),(4,9007199254740993),(5,9223372036854775807),(6,NULL)",
        );
        for i in 7..90u64 {
            s1.push_str(&Str::from(format!(",({i},{})", 1000 + i)));
        }
        let _ = b7_sql(&s1)?;
        let mut s2 =
            Str::lit("INSERT INTO af_txt VALUES (1,'1'),(2,'01'),(3,'0'),(4,'abc'),(5,NULL)");
        for i in 6..90u64 {
            s2.push_str(&Str::from(format!(",({i},'z{i}')")));
        }
        let _ = b7_sql(&s2)?;
        let mut s3 = Str::lit(
            "INSERT INTO af_real VALUES (1,1.0),(2,-0.0),(3,1.5),(4,9007199254740992.0),(5,9223372036854775808.0),(6,NULL)",
        );
        for i in 7..90u64 {
            s3.push_str(&Str::from(format!(",({i},{}.5)", 2000 + i)));
        }
        let _ = b7_sql(&s3)?;
        let mut s4 = Str::lit("INSERT INTO af_none VALUES (1,1),(2,'1'),(3,1.0),(4,NULL)");
        for i in 5..90u64 {
            s4.push_str(&Str::from(format!(",({i},{})", 3000 + i)));
        }
        let _ = b7_sql(&s4)?;
        let _ = b7_sql(
            "CREATE TABLE col_b(id INTEGER PRIMARY KEY, k TEXT); CREATE INDEX col_b_k ON col_b(k); CREATE TABLE col_nc(id INTEGER PRIMARY KEY, k TEXT COLLATE NOCASE); CREATE INDEX col_nc_k ON col_nc(k); CREATE TABLE col_rt(id INTEGER PRIMARY KEY, k TEXT COLLATE RTRIM); CREATE INDEX col_rt_k ON col_rt(k);",
        )?;
        let mut s5 = Str::lit("INSERT INTO col_b VALUES (1,'Abc'),(2,'abc'),(3,'abc  '),(4,NULL)");
        for i in 5..90u64 {
            s5.push_str(&Str::from(format!(",({i},'xb{i}')")));
        }
        let _ = b7_sql(&s5)?;
        let mut s6 = Str::lit("INSERT INTO col_nc VALUES (1,'abc'),(2,'ABC'),(3,'abc  '),(4,NULL)");
        for i in 5..90u64 {
            s6.push_str(&Str::from(format!(",({i},'xn{i}')")));
        }
        let _ = b7_sql(&s6)?;
        let mut s7 =
            Str::lit("INSERT INTO col_rt VALUES (1,'abc'),(2,'abc   '),(3,'ABC'),(4,NULL)");
        for i in 5..90u64 {
            s7.push_str(&Str::from(format!(",({i},'xr{i}')")));
        }
        let _ = b7_sql(&s7)?;
        let _ = b7_sql(
            "CREATE TABLE wr1(k INTEGER PRIMARY KEY, v TEXT) WITHOUT ROWID; CREATE TABLE wr2(k INTEGER, s INTEGER, tag TEXT, PRIMARY KEY(k, s)) WITHOUT ROWID; CREATE INDEX wr2_tag ON wr2(tag);",
        )?;
        let mut s8 = Str::lit("INSERT INTO wr1 VALUES (1,'a'),(2,'b'),(3,'c')");
        for i in 4..90u64 {
            s8.push_str(&Str::from(format!(",({i},'w{i}')")));
        }
        let _ = b7_sql(&s8)?;
        let mut s9 =
            Str::lit("INSERT INTO wr2 VALUES (1,10,'x'),(1,20,'y'),(2,10,'x'),(999,10,'z')");
        for i in 4..90u64 {
            s9.push_str(&Str::from(format!(",({},1,'t{i}')", 100 + i)));
        }
        let _ = b7_sql(&s9)?;
        assert_eq!(
            &*b7_sql(
                "SELECT af_int.id, af_real.id FROM af_int JOIN af_real ON af_int.k = af_real.k ORDER BY af_int.id, af_real.id"
            )?,
            "1\t1\n2\t2\n3\t4\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT af_real.id, af_int.id FROM af_real JOIN af_int ON af_real.k = af_int.k ORDER BY af_real.id, af_int.id"
            )?,
            "1\t1\n2\t2\n4\t3\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT af_int.id, af_txt.id FROM af_int JOIN af_txt ON af_int.k = af_txt.k ORDER BY af_int.id, af_txt.id"
            )?,
            "1\t1\n1\t2\n2\t3\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT af_txt.id, af_int.id FROM af_txt JOIN af_int ON af_txt.k = af_int.k ORDER BY af_txt.id, af_int.id"
            )?,
            "1\t1\n2\t1\n3\t2\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT af_txt.id, af_none.id FROM af_txt JOIN af_none ON af_txt.k = af_none.k ORDER BY af_txt.id, af_none.id"
            )?,
            "1\t2\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT af_none.id, af_txt.id FROM af_none JOIN af_txt ON af_none.k = af_txt.k ORDER BY af_none.id, af_txt.id"
            )?,
            "2\t1\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT col_b.id, col_nc.id FROM col_b JOIN col_nc ON col_b.k = col_nc.k ORDER BY col_b.id, col_nc.id"
            )?,
            "2\t1\n3\t3\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT col_nc.id, col_b.id FROM col_nc JOIN col_b ON col_nc.k = col_b.k ORDER BY col_nc.id, col_b.id"
            )?,
            "1\t1\n1\t2\n2\t1\n2\t2\n3\t3\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT col_b.id, col_nc.id FROM col_b JOIN col_nc ON col_b.k = col_nc.k COLLATE NOCASE ORDER BY col_b.id, col_nc.id"
            )?,
            "1\t1\n1\t2\n2\t1\n2\t2\n3\t3\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT col_rt.id, col_b.id FROM col_rt JOIN col_b ON col_rt.k = col_b.k ORDER BY col_rt.id, col_b.id"
            )?,
            "1\t2\n1\t3\n2\t2\n2\t3\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT col_b.id, col_rt.id FROM col_b JOIN col_rt ON col_b.k = col_rt.k ORDER BY col_b.id, col_rt.id"
            )?,
            "2\t1\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT wr1.k, wr2.s, wr2.tag FROM wr1 JOIN wr2 ON wr1.k = wr2.k WHERE wr1.k <= 3 ORDER BY wr1.k, wr2.s"
            )?,
            "1\t10\tx\n1\t20\ty\n2\t10\tx\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT wr2.k, wr2.s, wr1.v FROM wr2 JOIN wr1 ON wr1.k = wr2.k WHERE wr2.k <= 3 ORDER BY wr2.k, wr2.s"
            )?,
            "1\t10\ta\n1\t20\ta\n2\t10\tb\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT wr1.k, COALESCE(wr2.s, -1) FROM wr1 LEFT JOIN wr2 ON wr1.k = wr2.k WHERE wr1.k <= 3 ORDER BY wr1.k, wr2.s"
            )?,
            "1\t10\n1\t20\n2\t10\n3\t-1\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT a.k, a.s, b.k, b.s FROM wr2 a JOIN wr2 b ON a.tag = b.tag WHERE a.k = 1 AND a.s = 10 ORDER BY b.k, b.s"
            )?,
            "1\t10\t1\t10\n1\t10\t2\t10\n"
        );
        // Many-to-many indexed self-join, rowid, CROSS JOIN, and USING.
        let _ = b7_sql(
            "CREATE TABLE mm(k INTEGER, v INTEGER); CREATE INDEX mm_k ON mm(k); INSERT INTO mm VALUES (1,10),(1,20),(1,30),(2,40);",
        )?;
        let mut mm_pad = Str::lit("INSERT INTO mm VALUES (100,100)");
        for i in 101..180u64 {
            mm_pad.push_str(&Str::from(format!(",({i},{i})")));
        }
        let _ = b7_sql(&mm_pad)?;
        assert_eq!(
            &*b7_sql(
                "SELECT count(*), sum(a.v * 100 + b.v) FROM mm a JOIN mm b ON a.k = b.k WHERE a.k <= 2"
            )?,
            "10\t22220\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT a.rowid, b.rowid FROM mm a JOIN mm b ON a.rowid = b.rowid WHERE a.rowid = 2"
            )?,
            "2\t2\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT k, a.v, b.v FROM mm a JOIN mm b USING(k) WHERE a.v = 10 ORDER BY b.v"
            )?,
            "1\t10\t10\n1\t10\t20\n1\t10\t30\n"
        );
        let _ = b7_sql(
            "CREATE TABLE cj1(x INTEGER); CREATE TABLE cj2(y INTEGER); INSERT INTO cj1 VALUES (1),(2),(3); INSERT INTO cj2 VALUES (10),(20);",
        )?;
        assert_eq!(&*b7_sql("SELECT count(*) FROM cj1 CROSS JOIN cj2")?, "6\n");
        // Minimum frame pool (eviction during nested indexed join probes).
        assert_eq!(
            &*b7_pager_sql(
                "/db",
                4,
                "SELECT wr1.k, wr2.s FROM wr1 JOIN wr2 ON wr1.k = wr2.k WHERE wr1.k <= 3 ORDER BY wr1.k, wr2.s"
            )?,
            "1\t10\n1\t20\n2\t10\n"
        );
        assert_eq!(
            &*b7_pager_sql(
                "/db",
                4,
                "SELECT col_nc.id, col_b.id FROM col_nc JOIN col_b ON col_nc.k = col_b.k WHERE col_nc.id <= 2 ORDER BY col_nc.id, col_b.id"
            )?,
            "1\t1\n1\t2\n2\t1\n2\t2\n"
        );
        Ok(())
    }
}

pub fn b7_schema_sql(path: &str, s: &Schema, sql: &str) -> Result<Str, Error> {
    let p = Pager::open(path)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(128);
    let _ = execute(p, &mut q, s, &mut out)?;
    Ok(bytes_to_str(&out).unwrap_or_else(|_| Str::lit("<bad>")))
}

#[test]
fn b7_join_expression_index_virtual_generated_column_indexed_by_and_text_bound_narrowing()
-> TestResult {
    // Direct unit check for TEXT-affinity bound tightening with two numeric literals.
    let mut lo_b = SrcColBound {
        lo: None,
        hi: None,
        equal: false,
    };
    update_src_bound(
        CMP_GT,
        Val::Int(2),
        Affinity::Text,
        Collation::Binary,
        b"",
        &mut lo_b,
    );
    update_src_bound(
        CMP_GT,
        Val::Int(10),
        Affinity::Text,
        Collation::Binary,
        b"",
        &mut lo_b,
    );
    assert!(matches!(
        lo_b.lo,
        Some(Edge {
            value: Val::Int(2),
            inclusive: false
        })
    ));
    let mut lo_b2 = SrcColBound {
        lo: None,
        hi: None,
        equal: false,
    };
    update_src_bound(
        CMP_GT,
        Val::Int(10),
        Affinity::Text,
        Collation::Binary,
        b"",
        &mut lo_b2,
    );
    update_src_bound(
        CMP_GT,
        Val::Int(2),
        Affinity::Text,
        Collation::Binary,
        b"",
        &mut lo_b2,
    );
    assert!(matches!(
        lo_b2.lo,
        Some(Edge {
            value: Val::Int(2),
            inclusive: false
        })
    ));
    let mut hi_b = SrcColBound {
        lo: None,
        hi: None,
        equal: false,
    };
    update_src_bound(
        CMP_LT,
        Val::Int(2),
        Affinity::Text,
        Collation::Binary,
        b"",
        &mut hi_b,
    );
    update_src_bound(
        CMP_LT,
        Val::Int(10),
        Affinity::Text,
        Collation::Binary,
        b"",
        &mut hi_b,
    );
    assert!(matches!(
        hi_b.hi,
        Some(Edge {
            value: Val::Int(10),
            inclusive: false
        })
    ));
    {
        let _fs = MemRoot::new();

        // (a) Expression indexes (lower(c), a + 1) on >= 64 rows must be skipped.
        let mut ddl = Str::lit("CREATE TABLE ei_l(id INTEGER PRIMARY KEY, a INTEGER, c TEXT);");
        ddl.push_str("CREATE TABLE ei_r(id INTEGER PRIMARY KEY, a INTEGER, c TEXT);");
        ddl.push_str("CREATE INDEX ix_c ON ei_r(c); CREATE INDEX ix_a ON ei_r(a);");
        ddl.push_str("INSERT INTO ei_l VALUES (1,10,'alpha'),(2,20,'BETA'),(3,30,'Gamma');");
        ddl.push_str(
            "INSERT INTO ei_r VALUES (1,10,'alpha'),(2,20,'beta'),(3,30,'BETA'),(4,10,'other')",
        );
        for i in 5..86u64 {
            ddl.push_str(&Str::from(format!(",({i},{},'p{i}')", 1000 + i)));
        }
        // (b) Virtual generated columns in >= 64-row join (SELECT, ON, WHERE).
        ddl.push_str("; CREATE TABLE vg_l(id INTEGER PRIMARY KEY, a INTEGER);");
        ddl.push_str("CREATE TABLE vg_r(id INTEGER PRIMARY KEY, k INTEGER, a INTEGER, v INTEGER GENERATED ALWAYS AS (a * 2 + 1) VIRTUAL, t TEXT AS ('g_' || a) VIRTUAL);");
        ddl.push_str("CREATE INDEX vg_rk ON vg_r(k);");
        ddl.push_str("INSERT INTO vg_l VALUES (1,10),(2,20),(3,30),(4,5);");
        ddl.push_str("INSERT INTO vg_r(id, k, a) VALUES (1,10,1),(2,20,2),(3,30,3)");
        for i in 4..81u64 {
            ddl.push_str(&Str::from(format!(",({i},{},{i})", 100 + i)));
        }
        let _ = b7_sql(&ddl)?;
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        let empty_lay = IndexLayout {
            arity: 0,
            keys: Vec::new(),
        };
        let mut defs: Vec<CachedDef> = Vec::new();
        let ix_low = DbIndex {
            name: Str::lit("ix_low"),
            table: Str::lit("ei_r"),
            root: 99,
            unique: false,
            layout: empty_lay.clone(),
            sql: Str::lit("CREATE INDEX ix_low ON ei_r(lower(c))"),
            predicate: Str::new(),
        };
        let ix_add = DbIndex {
            name: Str::lit("ix_add"),
            table: Str::lit("ei_r"),
            root: 99,
            unique: false,
            layout: empty_lay,
            sql: Str::lit("CREATE INDEX ix_add ON ei_r(a + 1)"),
            predicate: Str::new(),
        };
        let lay_low = &index_layout(&s, &ix_low, 4, &mut defs).0;
        let lay_add = &index_layout(&s, &ix_add, 4, &mut defs).0;
        assert_eq!(lay_low.arity, 1);
        assert_eq!(lay_low.keys.len() as u64, 0);
        assert_eq!(lay_add.arity, 1);
        assert_eq!(lay_add.keys.len() as u64, 0);
        let mut expr_s = s.clone();
        for i in 0..expr_s.indexes.len() as u64 {
            if name_eq(&expr_s.indexes[i as usize].name, "ix_c")
                || name_eq(&expr_s.indexes[i as usize].name, "ix_a")
            {
                expr_s.indexes[i as usize].layout = IndexLayout {
                    arity: 1,
                    keys: Vec::new(),
                };
                expr_s.indexes[i as usize].root = 999_999;
            }
        }
        let Some(ei_ti) = expr_s.table_index("ei_r") else {
            return Err(Error::Corrupt.into());
        };
        let ei_k1: Vec<JoinKey> = vec![JoinKey {
            left: 0,
            right: 2,
            coll: Collation::Binary,
            mode: KeyCoercion::Number,
            matched: expr_id(0),
            can_strip: true,
        }];
        let ei_k2: Vec<JoinKey> = vec![JoinKey {
            left: 0,
            right: 3,
            coll: Collation::Binary,
            mode: KeyCoercion::Direct,
            matched: expr_id(0),
            can_strip: true,
        }];
        assert!(matches!(
            find_best_join_probe(
                &expr_s,
                &expr_s.tables[ei_ti as usize],
                &IndexHint::Auto,
                &ei_k1
            ),
            None
        ));
        assert!(matches!(
            find_best_join_probe(
                &expr_s,
                &expr_s.tables[ei_ti as usize],
                &IndexHint::Auto,
                &ei_k2
            ),
            None
        ));
        assert_eq!(
            &*b7_schema_sql(
                "/db",
                &expr_s,
                "SELECT ei_l.id, ei_r.id FROM ei_l JOIN ei_r ON ei_l.c = ei_r.c ORDER BY ei_l.id, ei_r.id"
            )?,
            "1\t1\n2\t3\n"
        );
        assert_eq!(
            &*b7_schema_sql(
                "/db",
                &expr_s,
                "SELECT ei_l.id, ei_r.id FROM ei_l JOIN ei_r ON ei_l.a = ei_r.a WHERE ei_r.a BETWEEN 10 AND 30 ORDER BY ei_l.id, ei_r.id"
            )?,
            "1\t1\n1\t4\n2\t2\n3\t3\n"
        );
        // Virtual generated columns in SELECT, ON, WHERE, NOT INDEXED, LEFT JOIN, and join key.
        assert_eq!(
            &*b7_sql(
                "SELECT vg_l.id, vg_r.v, vg_r.t FROM vg_l JOIN vg_r ON vg_l.a = vg_r.k ORDER BY vg_l.id"
            )?,
            "1\t3\tg_1\n2\t5\tg_2\n3\t7\tg_3\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT vg_l.id, vg_r.v FROM vg_l JOIN vg_r ON vg_l.a = vg_r.k AND vg_r.v = 5 ORDER BY vg_l.id"
            )?,
            "2\t5\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT vg_l.id, vg_r.v FROM vg_l JOIN vg_r ON vg_l.a = vg_r.k WHERE vg_r.v > 3 ORDER BY vg_l.id"
            )?,
            "2\t5\n3\t7\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT vg_l.id, vg_r.v FROM vg_l JOIN vg_r NOT INDEXED ON vg_l.a = vg_r.k WHERE vg_r.v >= 5 ORDER BY vg_l.id"
            )?,
            "2\t5\n3\t7\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT vg_l.id, COALESCE(vg_r.v, -1) FROM vg_l LEFT JOIN vg_r ON vg_l.a = vg_r.k AND vg_r.v = 5 ORDER BY vg_l.id"
            )?,
            "1\t-1\n2\t5\n3\t-1\n4\t-1\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT vg_l.id, vg_r.id, vg_r.v FROM vg_l JOIN vg_r ON vg_l.a = vg_r.v ORDER BY vg_l.id, vg_r.id"
            )?,
            "4\t2\t5\n"
        );
        // (c) INDEXED BY returns Error.Unsupported on a multi-table join.
        assert!(matches!(
            b7_sql("SELECT vg_l.id FROM vg_l JOIN vg_r INDEXED BY vg_rk ON vg_l.a = vg_r.k"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            b7_sql("SELECT vg_l.id FROM vg_r INDEXED BY vg_rk JOIN vg_l ON vg_l.a = vg_r.k"),
            Err(Error::Unsupported)
        ));
        Ok(())
    }
}

#[test]
fn b7_join_multi_page_overflow_across_probe_paths_and_real_blob_text_affinity_boundaries()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // (d) Genuine multi-page (> 5,000 B on 4 KiB pages) overflowing rows.
        let mut ddl = Str::lit("CREATE TABLE ov_drv(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str("CREATE TABLE ov_ipk(id INTEGER PRIMARY KEY, k INTEGER, big TEXT, raw BLOB);");
        ddl.push_str("INSERT INTO ov_drv VALUES (1,1),(2,2),(3,3),(4,50),(5,999);");
        ddl.push_str("INSERT INTO ov_ipk VALUES (1,1,printf('%6000s','A'),zeroblob(6000)),(2,2,printf('%6000s','B'),zeroblob(5500)),(3,3,'small',x'01')");
        for i in 4..85u64 {
            if i == 50 {
                ddl.push_str(",(50,50,printf('%5200s','M'),x'00')");
            } else {
                ddl.push_str(&Str::from(format!(",({i},{},'p{i}',x'00')", 1000 + i)));
            }
        }
        ddl.push_str("; CREATE INDEX ov_ipk_k ON ov_ipk(k);");
        ddl.push_str(
            "CREATE TABLE ov_wr(pk INTEGER PRIMARY KEY, sk INTEGER, big TEXT) WITHOUT ROWID;",
        );
        ddl.push_str("INSERT INTO ov_wr VALUES (1,1,printf('%6000s','W1')),(2,2,'sm'),(3,3,printf('%5500s','W3'))");
        for i in 4..85u64 {
            ddl.push_str(&Str::from(format!(",({i},{},'wp{i}')", 1000 + i)));
        }
        ddl.push_str("; CREATE INDEX ov_wr_sk ON ov_wr(sk);");
        let _ = b7_sql(&ddl)?;
        for &frames in [0u64, 4u64].iter() {
            // ProbeRowid: unused and projected overflow.
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT count(*), sum(ov_ipk.k) FROM ov_drv JOIN ov_ipk ON ov_drv.k = ov_ipk.id"
                )?,
                "4\t56\n"
            );
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT ov_ipk.id, length(ov_ipk.big), length(ov_ipk.raw), substr(ov_ipk.big, 6000, 1) FROM ov_drv JOIN ov_ipk ON ov_drv.k = ov_ipk.id ORDER BY ov_ipk.id"
                )?,
                "1\t6000\t6000\tA\n2\t6000\t5500\tB\n3\t5\t1\t\n50\t5200\t1\t\n"
            );
            // ProbeIndex (.Rowid).
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT ov_ipk.id, length(ov_ipk.big), length(ov_ipk.raw) FROM ov_drv JOIN ov_ipk ON ov_drv.k = ov_ipk.k ORDER BY ov_ipk.id"
                )?,
                "1\t6000\t6000\n2\t6000\t5500\n3\t5\t1\n50\t5200\t1\n"
            );
            // scan_rowid_materialize spill fallback (NOT INDEXED).
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT ov_ipk.id, length(ov_ipk.big) FROM ov_drv JOIN ov_ipk NOT INDEXED ON ov_drv.k = ov_ipk.k WHERE ov_ipk.k >= 1 ORDER BY ov_ipk.id"
                )?,
                "1\t6000\n2\t6000\n3\t5\n50\t5200\n"
            );
            // ProbeIndex (.Clustered) and ProbeIndex (.Primary).
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT ov_wr.pk, length(ov_wr.big) FROM ov_drv JOIN ov_wr ON ov_drv.k = ov_wr.pk ORDER BY ov_wr.pk"
                )?,
                "1\t6000\n2\t2\n3\t5500\n50\t4\n"
            );
            assert_eq!(
                &*b7_pager_sql(
                    "/db",
                    frames,
                    "SELECT ov_wr.pk, length(ov_wr.big) FROM ov_drv JOIN ov_wr ON ov_drv.k = ov_wr.sk ORDER BY ov_wr.pk"
                )?,
                "1\t6000\n2\t2\n3\t5500\n"
            );
        }
        // (e) ProbeRowid REAL = IPK, same-affinity BLOB = BLOB, TEXT = TEXT boundaries.
        let _ = b7_sql(
            "CREATE TABLE ipk(id INTEGER PRIMARY KEY, v TEXT); CREATE TABLE rl(id INTEGER PRIMARY KEY, r REAL);",
        )?;
        let mut si = Str::lit(
            "INSERT INTO ipk VALUES (1,'one'),(2,'two'),(0,'zero'),(-5,'neg'),(9007199254740992,'p53'),(9007199254740993,'p53p1'),(9223372036854774784,'near_max'),(9223372036854775807,'max'),(-9223372036854775808,'min')",
        );
        for i in 10..90u64 {
            si.push_str(&Str::from(format!(",({i},'p{i}')")));
        }
        let _ = b7_sql(&si)?;
        let _ = b7_sql(
            "INSERT INTO rl VALUES (1,1.0),(2,-0.0),(3,1.5),(4,-5.0),(5,9007199254740992.0),(6,9007199254740993.0),(7,9223372036854774784.0),(8,9223372036854775808.0),(9,-9223372036854775808.0),(10,NULL),(11,1e30);",
        )?;
        assert_eq!(
            &*b7_sql("SELECT rl.id, ipk.id FROM rl JOIN ipk ON rl.r = ipk.id ORDER BY rl.id")?,
            "1\t1\n2\t0\n4\t-5\n5\t9007199254740992\n6\t9007199254740992\n7\t9223372036854774784\n9\t-9223372036854775808\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT ipk.id, rl.id FROM ipk JOIN rl ON ipk.id = rl.r WHERE rl.id <= 11 ORDER BY rl.id"
            )?,
            "1\t1\n0\t2\n-5\t4\n9007199254740992\t5\n9007199254740992\t6\n9223372036854774784\t7\n-9223372036854775808\t9\n"
        );
        let _ = b7_sql(
            "CREATE TABLE bb1(id INTEGER PRIMARY KEY, k BLOB); CREATE TABLE bb2(id INTEGER PRIMARY KEY, k BLOB); CREATE INDEX bb2_k ON bb2(k);",
        )?;
        let _ =
            b7_sql("INSERT INTO bb1 VALUES (1,x'0102'),(2,x''),(3,x'00'),(4,'1'),(5,1),(6,NULL);")?;
        let mut sb = Str::lit(
            "INSERT INTO bb2 VALUES (1,x'0102'),(2,x''),(3,x'00'),(4,'1'),(5,1),(6,1.0),(7,'01'),(8,NULL)",
        );
        for i in 10..90u64 {
            sb.push_str(&Str::from(format!(",({i},zeroblob({i}))")));
        }
        let _ = b7_sql(&sb)?;
        assert_eq!(
            &*b7_sql(
                "SELECT bb1.id, bb2.id FROM bb1 JOIN bb2 ON bb1.k = bb2.k ORDER BY bb1.id, bb2.id"
            )?,
            "1\t1\n2\t2\n3\t3\n4\t4\n5\t5\n5\t6\n"
        );
        let _ = b7_sql(
            "CREATE TABLE tt1(id INTEGER PRIMARY KEY, k TEXT); CREATE TABLE tt2(id INTEGER PRIMARY KEY, k TEXT); CREATE INDEX tt2_k ON tt2(k);",
        )?;
        let _ = b7_sql(
            "INSERT INTO tt1 VALUES (1,'1'),(2,'01'),(3,'1.0'),(4,1),(5,'2'),(6,'10'),(7,'15'),(8,'3'),(9,NULL);",
        )?;
        let mut st = Str::lit(
            "INSERT INTO tt2 VALUES (1,'1'),(2,'01'),(3,'1.0'),(4,1),(5,'2'),(6,'10'),(7,'15'),(8,'3'),(9,NULL)",
        );
        for i in 10..90u64 {
            st.push_str(&Str::from(format!(",({i},'z{i}')")));
        }
        let _ = b7_sql(&st)?;
        assert_eq!(
            &*b7_sql(
                "SELECT tt1.id, tt2.id FROM tt1 JOIN tt2 ON tt1.k = tt2.k ORDER BY tt1.id, tt2.id"
            )?,
            "1\t1\n1\t4\n2\t2\n3\t3\n4\t1\n4\t4\n5\t5\n6\t6\n7\t7\n8\t8\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT tt1.id, tt2.k FROM tt1 JOIN tt2 ON tt1.id = tt2.id WHERE tt2.k > 2 AND tt2.k > 10 AND tt2.k < 'a' ORDER BY tt1.id"
            )?,
            "8\t3\n"
        );
        assert_eq!(
            &*b7_sql(
                "SELECT tt1.id, tt2.k FROM tt1 JOIN tt2 ON tt1.id = tt2.id WHERE tt2.k < 2 AND tt2.k < 10 ORDER BY tt1.id"
            )?,
            "1\t1\n2\t01\n3\t1.0\n4\t1\n"
        );
        Ok(())
    }
}

#[test]
fn b7_join_max_retained_rollback_cleanup_during_lazy_ensure_materialized() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE mr_s(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str("CREATE TABLE mr_m(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str("CREATE TABLE mr_b(id INTEGER PRIMARY KEY, k INTEGER);");
        ddl.push_str("INSERT INTO mr_s VALUES (1,1),(2,2);");
        ddl.push_str("INSERT INTO mr_m VALUES (1,1),(2,2);");
        ddl.push_str("INSERT INTO mr_b VALUES (1,1)");
        for i in 2..120u64 {
            ddl.push_str(&Str::from(format!(",({i},{i})")));
        }
        let _ = b7_sql(&ddl)?;
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        // (f1) First inner materialization exceeds MAX_RETAINED.
        let mut env1 = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - 128,
            statements: 0,
            params: &[],
            hash_key: default_hash_key(),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut q1 =
            parse_select("SELECT mr_s.id FROM mr_s JOIN mr_b NOT INDEXED ON mr_s.k = mr_b.k")?;
        let mut r1 = relation();
        let mut o1 = Output::memory();
        assert!(matches!(
            run_query(
                p,
                &mut q1,
                &s,
                &mut env1,
                Run {
                    destination: Destination::Tsv,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    depth: 0,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent
                },
                &mut r1,
                &mut o1
            ),
            Err(Error::ResourceLimit)
        ));
        assert!(env1.retained == MAX_RETAINED - 128 && env1.tables.is_empty());
        // (f2) First inner table succeeds and charges env.retained; second exceeds MAX_RETAINED.
        let mut env2 = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - 1024,
            statements: 0,
            params: &[],
            hash_key: default_hash_key(),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut q2 = parse_select(
            "SELECT mr_s.id FROM mr_s JOIN mr_m NOT INDEXED ON mr_s.k = mr_m.k JOIN mr_b NOT INDEXED ON mr_m.k = mr_b.k",
        )?;
        let mut r2 = relation();
        let mut o2 = Output::memory();
        assert!(matches!(
            run_query(
                p,
                &mut q2,
                &s,
                &mut env2,
                Run {
                    destination: Destination::Tsv,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    depth: 0,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent
                },
                &mut r2,
                &mut o2
            ),
            Err(Error::ResourceLimit)
        ));
        assert!(env2.retained == MAX_RETAINED - 1024 && env2.tables.is_empty());
        // (f3) Successful lazy materialization restores env.retained on defer cleanup.
        let mut env3 = Scope {
            tables: Vec::new(),
            retained: 12_345,
            statements: 0,
            params: &[],
            hash_key: default_hash_key(),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut q3 = parse_select(
            "SELECT count(*) FROM mr_s JOIN mr_m NOT INDEXED ON mr_s.k = mr_m.k JOIN mr_b NOT INDEXED ON mr_m.k = mr_b.k",
        )?;
        let mut r3 = relation();
        let mut o3 = Output::memory();
        let _ = run_query(
            p,
            &mut q3,
            &s,
            &mut env3,
            Run {
                destination: Destination::Tsv,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                depth: 0,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut r3,
            &mut o3,
        )?;
        assert!(
            env3.retained == 12_345
                && env3.tables.is_empty()
                && bytes_to_str(&o3.buf).unwrap_or_default() == "2\n"
        );
        Ok(())
    }
}

pub fn b7_inner_order(
    p: &mut Pager,
    s: &Schema,
    sql: &str,
) -> Result<(Option<u64>, Vec<u64>), Error> {
    let (first, order, _, _) = b7_inner_plan_probe(p, s, sql)?;
    Ok((first, order))
}

pub fn b7_inner_plan_probe(
    p: &mut Pager,
    s: &Schema,
    sql: &str,
) -> Result<(Option<u64>, Vec<u64>, bool, bool), Error> {
    let mut q = parse_select(sql)?;
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        hash_key: default_hash_key(),
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        pass: ReadPass::Direct,
        describe_only: false,
        no_values_merge: false,
        no_cte_cache: false,
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
        outer: None,
        outer_extra: Vec::new(),
        used_outer: false,
        used_nondet: false,
        spec_work: 0,
        total_spec_work: 0,
        push_work: 0,
        correlated_execs: 0,
        min_non_trig_depth: u32::MAX,
        min_outer_depth: u32::MAX,
        outer_refs: Vec::new(),
        fragments: Vec::new(),
        tracking: false,
        resolved: Vec::new(),
        fts_plans: Vec::new(),
        schema_trust: SchemaTrust::Trusted,
        trust_check: TrustCheck::Enforce,
        saw_untrusted: false,
        trust_rejected: false,
    };
    let mut cols: Vec<ColSpec> = Vec::new();
    let mut ids: Vec<u64> = Vec::new();
    prepare_sources(
        p,
        &mut q,
        s,
        &mut env,
        0,
        false,
        PushedRef::Absent,
        &mut cols,
        &mut ids,
    )?;
    let t = TableRef {
        cols: &cols,
        rowid_alias: None,
        root: 0,
        without_rowid: false,
        generated: None,
    };
    bind_query(&mut q, t)?;
    let n = ids.len() as u64;
    let mut starts = Vec::with_capacity(n as usize);
    let mut widths = Vec::with_capacity(n as usize);
    let mut scans = Vec::with_capacity(n as usize);
    let mut total_cols: u64 = 0;
    for i in 0..n {
        let w = env.tables[ids[i as usize] as usize].cols.len() as u64;
        starts.push(total_cols);
        widths.push(w);
        if let Some(tidx) = env.tables[ids[i as usize] as usize].outer {
            scans.push(build_source_scan(
                &q,
                &s.tables[tidx as usize],
                total_cols,
                w,
            )?);
        } else {
            scans.push(empty_source_scan());
        }
        total_cols += w;
    }
    let mut conjuncts: Vec<Conjunct> = Vec::new();
    for i in 1..n {
        if let Some(e) = q.sources[i as usize].on {
            let mut raw: Vec<ExprId> = Vec::new();
            flatten_and(&q, e, &mut raw);
            for &ce in raw.iter() {
                if !push_conjunct(&q, t, n, ce, false, &mut conjuncts) {
                    return Err(Error::Corrupt);
                }
            }
        }
    }
    if let Some(fe) = q.filter {
        let mut raw: Vec<ExprId> = Vec::new();
        flatten_and(&q, fe, &mut raw);
        for &ce in raw.iter() {
            if !push_conjunct(&q, t, n, ce, true, &mut conjuncts) {
                return Err(Error::Corrupt);
            }
        }
    }
    let mut ests = Vec::with_capacity(n as usize);
    collect_estimates_in(
        p,
        &q,
        TableRef {
            cols: &[],
            rowid_alias: None,
            root: 0,
            without_rowid: false,
            generated: None,
        },
        s,
        &env,
        &ids,
        &starts,
        &widths,
        &conjuncts,
        EstScope::All,
        &mut ests,
    )?;
    let first = choose_first_inner(&q, t, s, &env, &ids, &starts, &ests, &conjuncts);
    let mut retained = env.retained;
    let mut tuple = Tuple {
        values: vec![Val::Null; total_cols as usize],
        bytes: Bytes::new(),
        key: Bytes::new(),
        sql: q.sql,
        key_peak: 0,
        steps: 0,
        fast: false,
        skip_filter: false,
        tvf_guard_end: 0,
        guard_skipped: false,
        pending_inner_res: Residual::None,
        memo_gen: 0,
        usable: 0,
        max_pg: 0,
        reachable: 0,
        direct_cols: Vec::new(),
    };
    let mut tmp = Bytes::new();
    let ip = plan_inner(
        p,
        &q,
        t,
        s,
        &mut env,
        &ids,
        &starts,
        &widths,
        &scans,
        &mut ests,
        Plan::Join,
        &mut conjuncts,
        &mut retained,
        &mut tuple,
        &mut tmp,
    )?;
    let mut order = Vec::with_capacity(ip.steps.len());
    let mut zero_probed = false;
    for sp in ip.steps.iter() {
        order.push(sp.source);
        if sp.source == 0 && matches!(sp.step, JoinStep::ProbeRowid(..) | JoinStep::ProbeIndex(..))
        {
            zero_probed = true;
        }
    }
    let zero_unmat = matches!(env.tables[ids[0] as usize].outer, Some(_));
    Ok((first, order, zero_unmat, zero_probed))
}

#[test]
fn b7_join_fallible_on_predicates_preserve_left_to_right_order() -> TestResult {
    {
        let _fs = MemRoot::new();

        let l_left_ovf = "WITH l(t,k) AS (SELECT 'x',CAST(0 AS INTEGER)), r(t,k) AS (SELECT 'x',CAST(-9223372036854775808 AS INTEGER)) SELECT l.t,r.t FROM l LEFT JOIN r ON l.t=r.t AND abs(r.k+l.k) AND l.k=r.k";
        assert!(matches!(b7_sql(l_left_ovf), Err(Error::IntegerOverflow)));
        let l_left_ok = "WITH l(t,k) AS (SELECT 'x',CAST(0 AS INTEGER)), r(t,k) AS (SELECT 'x',CAST(-9223372036854775808 AS INTEGER)) SELECT l.t,r.t FROM l LEFT JOIN r ON l.t=r.t AND l.k=r.k AND abs(r.k+l.k)";
        assert_eq!(&*b7_sql(l_left_ok)?, "x\t\n");
        let l_left_first = "WITH l(t,k) AS (SELECT 'x',CAST(0 AS INTEGER)), r(t,k) AS (SELECT 'x',CAST(-9223372036854775808 AS INTEGER)) SELECT l.t,r.t FROM l LEFT JOIN r ON abs(r.k+l.k) AND l.k=r.k";
        assert!(matches!(b7_sql(l_left_first), Err(Error::IntegerOverflow)));
        let l_inner_ovf = "WITH l(t,k) AS (SELECT 'x',CAST(0 AS INTEGER)), r(t,k) AS (SELECT 'x',CAST(-9223372036854775808 AS INTEGER)) SELECT l.t,r.t FROM l JOIN r ON l.t=r.t AND abs(r.k+l.k) AND l.k=r.k";
        assert!(matches!(b7_sql(l_inner_ovf), Err(Error::IntegerOverflow)));
        let l_inner_ok = "WITH l(t,k) AS (SELECT 'x',CAST(0 AS INTEGER)), r(t,k) AS (SELECT 'x',CAST(-9223372036854775808 AS INTEGER)) SELECT l.t,r.t FROM l JOIN r ON l.t=r.t AND l.k=r.k AND abs(r.k+l.k)";
        assert_eq!(&*b7_sql(l_inner_ok)?, "");
        let l_inner_first = "WITH l(t,k) AS (SELECT 'x',CAST(0 AS INTEGER)), r(t,k) AS (SELECT 'x',CAST(-9223372036854775808 AS INTEGER)) SELECT l.t,r.t FROM l JOIN r ON abs(r.k+l.k) AND l.k=r.k";
        assert!(matches!(b7_sql(l_inner_first), Err(Error::IntegerOverflow)));
        let l_inner_where = "WITH l(t,k) AS (SELECT 'x',CAST(0 AS INTEGER)), r(t,k) AS (SELECT 'x',CAST(-9223372036854775808 AS INTEGER)) SELECT l.t,r.t FROM l JOIN r ON 1=1 WHERE l.t=r.t AND abs(r.k+l.k) AND l.k=r.k";
        assert!(matches!(b7_sql(l_inner_where), Err(Error::IntegerOverflow)));
        // Indexed base table must also not probe a later key past a fallible ON conjunct.
        let mut ddl =
            Str::lit("CREATE TABLE fo_l(t TEXT, k INTEGER); INSERT INTO fo_l VALUES ('x', 0);");
        ddl.push_str("CREATE TABLE fo_r(t TEXT, k INTEGER); INSERT INTO fo_r VALUES ('x', -9223372036854775808)");
        for i in 1..85u64 {
            ddl.push_str(&Str::from(format!(",('p{i}', {i})")));
        }
        ddl.push_str("; CREATE INDEX fo_rk ON fo_r(k);");
        let _ = b7_sql(&ddl)?;
        assert!(matches!(
            b7_sql(
                "SELECT fo_l.t, fo_r.t FROM fo_l LEFT JOIN fo_r ON fo_l.t=fo_r.t AND abs(fo_r.k+fo_l.k) AND fo_l.k=fo_r.k"
            ),
            Err(Error::IntegerOverflow)
        ));
        assert_eq!(
            &*b7_sql(
                "SELECT fo_l.t, fo_r.t FROM fo_l LEFT JOIN fo_r ON fo_l.t=fo_r.t AND fo_l.k=fo_r.k AND abs(fo_r.k+fo_l.k)"
            )?,
            "x\t\n"
        );
        assert!(matches!(
            b7_sql(
                "SELECT fo_l.t, fo_r.t FROM fo_l JOIN fo_r ON fo_l.t=fo_r.t AND abs(fo_r.k+fo_l.k) AND fo_l.k=fo_r.k"
            ),
            Err(Error::IntegerOverflow)
        ));
        Ok(())
    }
}

#[test]
fn b7_join_cross_join_ordering_fences_and_streaming_unindexed_outer() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit(
            "CREATE TABLE ca(k INTEGER); CREATE TABLE cai(k INTEGER); CREATE INDEX cai_k ON cai(k);",
        );
        ddl.push_str("CREATE TABLE cb(k INTEGER); CREATE INDEX cb_k ON cb(k);");
        ddl.push_str("CREATE TABLE cc(k INTEGER);");
        ddl.push_str("INSERT INTO ca VALUES (1)");
        for _ in 2..121u64 {
            ddl.push_str(",(1)");
        }
        ddl.push_str("; INSERT INTO cai VALUES (1)");
        for _ in 2..121u64 {
            ddl.push_str(",(1)");
        }
        ddl.push_str("; INSERT INTO cb VALUES (1)");
        for i in 2..85u64 {
            ddl.push_str(&Str::from(format!(",({i})")));
        }
        ddl.push_str("; INSERT INTO cc VALUES (1)");
        for i in 2..85u64 {
            ddl.push_str(&Str::from(format!(",({i})")));
        }
        ddl.push_str(";");
        let _ = b7_sql(&ddl)?;
        // Parser flags CROSS modifiers and clears cross after a comma separator.
        let qp = parse_select("SELECT 1 FROM ca CROSS JOIN cb, cc")?;
        assert!(!qp.sources[0].cross && qp.sources[1].cross && !qp.sources[2].cross);
        let qp2 = parse_select("SELECT 1 FROM ca INNER CROSS INNER JOIN cb CROSS CROSS JOIN cc")?;
        assert!(!qp2.sources[0].cross && qp2.sources[1].cross && qp2.sources[2].cross);
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        // CROSS JOIN blocks moving b or c before a even when a is indexed.
        let (f_cc, o_cc) = b7_inner_order(
            p,
            &s,
            "SELECT 1 FROM ca CROSS JOIN cb CROSS JOIN cc WHERE cb.rowid=1 AND ca.k=cb.k AND cb.k=cc.rowid LIMIT 1",
        )?;
        assert!(
            matches!(f_cc, Some(0))
                && o_cc.len() == 3
                && o_cc[0] == 0
                && o_cc[1] == 1
                && o_cc[2] == 2
        );
        let (f_cci, o_cci) = b7_inner_order(
            p,
            &s,
            "SELECT 1 FROM cai CROSS JOIN cb CROSS JOIN cc WHERE cb.rowid=1 AND cai.k=cb.k AND cb.k=cc.rowid LIMIT 1",
        )?;
        assert!(
            matches!(f_cci, Some(0))
                && o_cci.len() == 3
                && o_cci[0] == 0
                && o_cci[1] == 1
                && o_cci[2] == 2
        );
        // INNER JOIN picks selective b or c when source 0 is probeable, and keeps source 0 when unindexed.
        let (f_in, _) = b7_inner_order(
            p,
            &s,
            "SELECT 1 FROM cai INNER JOIN cb INNER JOIN cc WHERE cb.rowid=1 AND cai.k=cb.k AND cb.k=cc.rowid LIMIT 1",
        )?;
        assert!(matches!(f_in, Some(1)));
        let (f_in_c, _) = b7_inner_order(
            p,
            &s,
            "SELECT 1 FROM cai INNER JOIN cb INNER JOIN cc WHERE cc.rowid=1 AND cai.k=cb.k AND cb.k=cc.k LIMIT 1",
        )?;
        assert!(matches!(f_in_c, Some(2)));
        let (f_in_u, o_in_u) = b7_inner_order(
            p,
            &s,
            "SELECT 1 FROM ca INNER JOIN cb INNER JOIN cc WHERE cb.rowid=1 AND ca.k=cb.k AND cb.k=cc.rowid LIMIT 1",
        )?;
        assert!(matches!(f_in_u, Some(0)) && o_in_u.len() == 3 && o_in_u[0] == 0);
        // a CROSS JOIN b INNER JOIN c keeps a before c while allowing c before b.
        let (f_ci, o_ci) = b7_inner_order(
            p,
            &s,
            "SELECT 1 FROM cai CROSS JOIN cb NOT INDEXED INNER JOIN cc WHERE cc.rowid=1 AND cb.k=cc.k AND cai.k=cb.k",
        )?;
        assert!(
            matches!(f_ci, Some(0))
                && o_ci.len() == 3
                && o_ci[0] == 0
                && o_ci[1] == 2
                && o_ci[2] == 1
        );
        // a INNER JOIN b CROSS JOIN c allows b before a while keeping c last.
        let (f_ic, o_ic) = b7_inner_order(
            p,
            &s,
            "SELECT 1 FROM cai INNER JOIN cb CROSS JOIN cc WHERE cb.rowid=1 AND cai.k=cb.k AND cb.k=cc.rowid",
        )?;
        assert!(
            matches!(f_ic, Some(1))
                && o_ic.len() == 3
                && o_ic[0] == 1
                && o_ic[1] == 0
                && o_ic[2] == 2
        );
        // a INNER JOIN b CROSS JOIN c does not reorder b first when a is only probeable via c past the fence.
        let (f_ic2, o_ic2) = b7_inner_order(
            p,
            &s,
            "SELECT 1 FROM cai INNER JOIN cb CROSS JOIN cc WHERE cb.rowid=1 AND cai.k=cc.k AND cb.k=cc.rowid",
        )?;
        assert!(matches!(f_ic2, Some(0)) && o_ic2.len() == 3 && o_ic2[0] == 0 && o_ic2[2] == 2);
        // Tight MAX_RETAINED headroom (smaller than 120-row ca or 84-row cc) stays streaming for both CROSS and unindexed INNER.
        for &sql in ["SELECT 1 FROM ca CROSS JOIN cb CROSS JOIN cc WHERE cb.rowid=1 AND ca.k=cb.k AND cb.k=cc.rowid LIMIT 1", "SELECT 1 FROM ca INNER JOIN cb INNER JOIN cc WHERE cb.rowid=1 AND ca.k=cb.k AND cb.k=cc.rowid LIMIT 1", "SELECT 1 FROM cai INNER JOIN cb INNER JOIN cc WHERE cb.rowid=1 AND cai.k=cb.k AND cb.k=cc.rowid LIMIT 1"].iter() {
let mut env = Scope { tables: Vec::new(), retained: MAX_RETAINED - 2048, statements: 0, params: &[], hash_key: default_hash_key(), bindings: Vec::new(), visible: None, view_stack: Vec::new(), pass: ReadPass::Direct, describe_only: false, no_values_merge: false, no_cte_cache: false, cte_cache_floor: 0, temp_desc: Vec::new(), outer: None, outer_extra: Vec::new(), used_outer: false, used_nondet: false, spec_work: 0, total_spec_work: 0, push_work: 0, correlated_execs: 0, min_non_trig_depth: u32::MAX, min_outer_depth: u32::MAX, outer_refs: Vec::new(), fragments: Vec::new(), tracking: false, resolved: Vec::new(), fts_plans: Vec::new(), schema_trust: SchemaTrust::Trusted, trust_check: TrustCheck::Enforce, saw_untrusted: false, trust_rejected: false };
let mut q = parse_select(sql)?;
let mut rel = relation();
let mut out = Output::memory();
let _ = run_query(p, &mut q, &s, &mut env, Run { destination: Destination::Tsv, header: false, pull: false, exists_only: false, trusted_indexes: false, depth: 0, key_proj: KeyProj::None, pushed: PushedRef::Absent }, &mut rel, &mut out)?;
assert!(str_from_utf8(&out.buf).unwrap_or_default() == "1\n" && env.retained == MAX_RETAINED - 2048 && env.tables.is_empty());
}
        Ok(())
    }
}

#[test]
fn b7_join_four_way_reordering_streams_source_0_unless_actually_probed() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit(
            "CREATE TABLE fa(k INTEGER); CREATE TABLE fb(k INTEGER); CREATE TABLE fc(k INTEGER); CREATE TABLE fd(k INTEGER);",
        );
        ddl.push_str("INSERT INTO fa VALUES (1)");
        for _ in 2..121u64 {
            ddl.push_str(",(1)");
        }
        ddl.push_str("; INSERT INTO fb VALUES (1); INSERT INTO fc VALUES (1)");
        for _ in 2..81u64 {
            ddl.push_str(",(1)");
        }
        ddl.push_str("; INSERT INTO fd VALUES (1),(1);");
        ddl.push_str("CREATE TABLE pa(k INTEGER); CREATE TABLE pai(k INTEGER); CREATE INDEX pai_k ON pai(k);");
        ddl.push_str(
            "CREATE TABLE pb(k INTEGER); CREATE TABLE pc(k INTEGER); CREATE TABLE pd(k INTEGER);",
        );
        ddl.push_str("INSERT INTO pa VALUES (1)");
        for _ in 2..81u64 {
            ddl.push_str(",(1)");
        }
        ddl.push_str("; INSERT INTO pai VALUES (1)");
        for _ in 2..81u64 {
            ddl.push_str(",(1)");
        }
        ddl.push_str("; INSERT INTO pb VALUES (1)");
        for _ in 2..81u64 {
            ddl.push_str(",(1)");
        }
        ddl.push_str("; INSERT INTO pc VALUES (1)");
        for _ in 2..81u64 {
            ddl.push_str(",(1)");
        }
        ddl.push_str("; INSERT INTO pd VALUES (1)");
        for _ in 2..81u64 {
            ddl.push_str(",(1)");
        }
        ddl.push_str(";");
        ddl.push_str("CREATE TABLE rd(k INTEGER, x INTEGER);");
        ddl.push_str("INSERT INTO rd VALUES (1,1)");
        for _ in 2..501u64 {
            ddl.push_str(",(1,1)");
        }
        ddl.push_str("; CREATE INDEX rd_x ON rd(x);");
        let _ = b7_sql(&ddl)?;
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        // 1. Four-way unindexed source 0 with LIMIT 1: choose_first_inner picks fb
        // because fd can probe fa, but greedy ordering would place fa before fd.
        // The planner must replan with fa streamed first instead of materializing it.
        let sql_lim = "SELECT 1 FROM fa JOIN fb JOIN fc JOIN fd WHERE fb.rowid=1 AND fa.k=fb.k AND fb.k=fc.rowid AND fa.rowid=fd.k LIMIT 1";
        let (f_lim, o_lim, unmat_lim, probed_lim) = b7_inner_plan_probe(p, &s, sql_lim)?;
        assert!(
            matches!(f_lim, Some(1))
                && o_lim.len() == 4
                && o_lim[0] == 0
                && unmat_lim
                && !probed_lim
        );
        let mut env_lim = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - 2048,
            statements: 0,
            params: &[],
            hash_key: default_hash_key(),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut q_lim = parse_select(sql_lim)?;
        let mut rel_lim = relation();
        let mut out_lim = Output::memory();
        let _ = run_query(
            p,
            &mut q_lim,
            &s,
            &mut env_lim,
            Run {
                destination: Destination::Tsv,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                depth: 0,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut rel_lim,
            &mut out_lim,
        )?;
        assert!(
            bytes_to_str(&out_lim.buf).unwrap_or_default() == "1\n"
                && env_lim.retained == MAX_RETAINED - 2048
                && env_lim.tables.is_empty()
        );
        // 2. Four-way chain where source 0 IS probed by an already-placed neighbor
        // (both rowid and secondary index) keeps the selective driver first.
        let sql_pr = "SELECT 1 FROM pa JOIN pb JOIN pc JOIN pd WHERE pd.rowid=1 AND pc.rowid=pd.k AND pb.rowid=pc.k AND pa.rowid=pb.k";
        let (f_pr, o_pr, unmat_pr, probed_pr) = b7_inner_plan_probe(p, &s, sql_pr)?;
        assert!(
            matches!(f_pr, Some(3))
                && o_pr.len() == 4
                && o_pr[0] == 3
                && o_pr[1] == 2
                && o_pr[2] == 1
                && o_pr[3] == 0
                && unmat_pr
                && probed_pr
        );
        let mut env_pr = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - 2048,
            statements: 0,
            params: &[],
            hash_key: default_hash_key(),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut q_pr = parse_select(sql_pr)?;
        let mut rel_pr = relation();
        let mut out_pr = Output::memory();
        let _ = run_query(
            p,
            &mut q_pr,
            &s,
            &mut env_pr,
            Run {
                destination: Destination::Tsv,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                depth: 0,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut rel_pr,
            &mut out_pr,
        )?;
        assert!(
            bytes_to_str(&out_pr.buf).unwrap_or_default() == "1\n"
                && env_pr.retained == MAX_RETAINED - 2048
                && env_pr.tables.is_empty()
        );
        let sql_pi = "SELECT 1 FROM pai JOIN pb JOIN pc JOIN pd WHERE pd.rowid=1 AND pc.rowid=pd.k AND pb.rowid=pc.k AND pai.k=pb.k LIMIT 1";
        let (f_pi, o_pi, unmat_pi, probed_pi) = b7_inner_plan_probe(p, &s, sql_pi)?;
        assert!(
            matches!(f_pi, Some(3))
                && o_pi.len() == 4
                && o_pi[0] == 3
                && o_pi[3] == 0
                && unmat_pi
                && probed_pi
        );
        // 3. Same unprobed four-way shape without LIMIT and inside EXISTS also
        // keeps source 0 streamed without materializing it.
        let sql_nolim = "SELECT 1 FROM fa JOIN fb JOIN fc JOIN fd WHERE fb.rowid=1 AND fa.k=fb.k AND fb.k=fc.rowid AND fa.rowid=fd.k";
        let (f_nl, o_nl, unmat_nl, probed_nl) = b7_inner_plan_probe(p, &s, sql_nolim)?;
        assert!(
            matches!(f_nl, Some(1)) && o_nl.len() == 4 && o_nl[0] == 0 && unmat_nl && !probed_nl
        );
        let mut env_nl = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - 2048,
            statements: 0,
            params: &[],
            hash_key: default_hash_key(),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut q_nl = parse_select(sql_nolim)?;
        let mut rel_nl = relation();
        let mut out_nl = Output::memory();
        let _ = run_query(
            p,
            &mut q_nl,
            &s,
            &mut env_nl,
            Run {
                destination: Destination::Tsv,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                depth: 0,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut rel_nl,
            &mut out_nl,
        )?;
        assert!(
            bytes_to_str(&out_nl.buf).unwrap_or_default() == "1\n1\n"
                && env_nl.retained == MAX_RETAINED - 2048
                && env_nl.tables.is_empty()
        );
        let sql_ex = "SELECT EXISTS (SELECT 1 FROM fa JOIN fb JOIN fc JOIN fd WHERE fb.rowid=1 AND fa.k=fb.k AND fb.k=fc.rowid AND fa.rowid=fd.k)";
        let mut env_ex = Scope {
            tables: Vec::new(),
            retained: MAX_RETAINED - 2048,
            statements: 0,
            params: &[],
            hash_key: default_hash_key(),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut q_ex = parse_select(sql_ex)?;
        let mut rel_ex = relation();
        let mut out_ex = Output::memory();
        let _ = run_query(
            p,
            &mut q_ex,
            &s,
            &mut env_ex,
            Run {
                destination: Destination::Tsv,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                depth: 0,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut rel_ex,
            &mut out_ex,
        )?;
        assert!(
            bytes_to_str(&out_ex.buf).unwrap_or_default() == "1\n"
                && env_ex.retained == MAX_RETAINED - 2048
                && env_ex.tables.is_empty()
        );
        // 4. Runtime rollback: dry run expects pa to be probed after rd (est 8),
        // but rd materializes 500 rows, pushing outer_est past the probe threshold.
        // The planner must roll back rd, keep retained intact, and stream pa first.
        let sql_rt = "SELECT count(*) FROM pa JOIN pb JOIN pc JOIN rd WHERE pb.rowid=1 AND pb.k=pc.rowid AND pb.k<=rd.k AND rd.x=1 AND pa.rowid=rd.k";
        let (f_rt, o_rt, unmat_rt, probed_rt) = b7_inner_plan_probe(p, &s, sql_rt)?;
        assert!(
            matches!(f_rt, Some(1)) && o_rt.len() == 4 && o_rt[0] == 0 && unmat_rt && !probed_rt
        );
        let mut env_rt = Scope {
            tables: Vec::new(),
            retained: 7_777,
            statements: 0,
            params: &[],
            hash_key: default_hash_key(),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut q_rt = parse_select(sql_rt)?;
        let mut rel_rt = relation();
        let mut out_rt = Output::memory();
        let _ = run_query(
            p,
            &mut q_rt,
            &s,
            &mut env_rt,
            Run {
                destination: Destination::Tsv,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                depth: 0,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut rel_rt,
            &mut out_rt,
        )?;
        assert!(
            bytes_to_str(&out_rt.buf).unwrap_or_default() == "500\n"
                && env_rt.retained == 7_777
                && env_rt.tables.is_empty()
        );
        // Filtered CTE row list (kept) is also preserved across the rollback.
        let sql_cte = "WITH ct(v) AS (SELECT 1 UNION ALL SELECT 2) SELECT count(*) FROM pa JOIN pb JOIN pc JOIN rd JOIN ct WHERE pb.rowid=1 AND pb.k=pc.rowid AND pb.k<=rd.k AND rd.x=1 AND ct.v=1 AND pa.rowid=rd.k";
        let mut env_cte = Scope {
            tables: Vec::new(),
            retained: 9_999,
            statements: 0,
            params: &[],
            hash_key: default_hash_key(),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut q_cte = parse_select(sql_cte)?;
        let mut rel_cte = relation();
        let mut out_cte = Output::memory();
        let _ = run_query(
            p,
            &mut q_cte,
            &s,
            &mut env_cte,
            Run {
                destination: Destination::Tsv,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                depth: 0,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut rel_cte,
            &mut out_cte,
        )?;
        assert!(
            bytes_to_str(&out_cte.buf).unwrap_or_default() == "500\n"
                && env_cte.retained == 9_999
                && env_cte.tables.is_empty()
        );
        Ok(())
    }
}

pub fn int_lookup_contains(lookup: &IntLookup, target: i64) -> bool {
    if lookup.head.is_empty() {
        return false;
    }
    let mut cur = lookup.head[(lookup.hash_key.hash13_le(target as u64, 8) & lookup.mask) as usize];
    while cur != EMPTY_SLOT {
        let pos = cur as u64;
        if lookup.keys[pos as usize] == target {
            return true;
        }
        cur = lookup.next[pos as usize];
    }
    false
}

#[test]
fn intlookup_intset_and_scope_plumb_and_hash_with_distinct_sipkeys() -> TestResult {
    let key_a = SipKey::from_bytes([
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        0x00,
    ]);
    let key_b = SipKey::from_bytes([
        0xa5, 0x5a, 0xc3, 0x3c, 0x96, 0x69, 0x0f, 0xf0, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde,
        0xf1,
    ]);
    let zero = default_hash_key();
    assert_eq!(
        exec_scratch().hash_key.hash13_le(0x42, 8),
        zero.hash13_le(0x42, 8)
    );
    // Collect 64 integers whose unkeyed mix64(x) falls into bucket 0 (mod 64).
    let mut colliding: Vec<i64> = Vec::new();
    let mut cand: u64 = 1;
    while colliding.len() < 64 {
        if (mix64(cand) & 63) == 0 {
            colliding.push(cand as i64);
        }
        cand += 1;
    }
    let mut rel = Relation {
        rowids_presence: RowidsPresence::Required,
        cols: Vec::new(),
        set_coll: Vec::new(),
        in_coll: Vec::new(),
        rows: Vec::new(),
        pull: None,
        rowids: Vec::new(),
        storage: Vec::new(),
        outer: None,
        in_explicit: Vec::new(),
        in_agg_ep: Vec::new(),
        in_aff: Vec::new(),
        col_kind: Vec::new(),
        values_shape: ValuesShape::None,
        values_merged_rows: Vec::new(),
        values_later_coll: false,
        is_multi_values: false,
        is_compound: false,
        row_errs: Vec::new(),
        poison_errs: Vec::new(),
        ordered: OrderRows {
            vals: Vec::new(),
            arena: Vec::new(),
            slots: Vec::new(),
            width: 0,
            pos: 0,
            end: 0,
            retained: 0,
        },
        order_keys: Vec::new(),
        order_wrapped_values: false,
        fts_missing: Vec::new(),
        retained: 0,
        skipped: 0,
    };
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Null],
        keys: Vec::new(),
        ord: 0,
        bytes: 0,
        col0_json: false,
    });
    let mut seen_a: u64 = 0;
    let mut seen_b: u64 = 0;
    let mut differ: u64 = 0;
    for i in 0u64..colliding.len() as u64 {
        let x = colliding[i as usize];
        rel.rows.push(OutRow {
            vals: vec![OwnedVal::Int(x)],
            keys: Vec::new(),
            ord: 0,
            bytes: 0,
            col0_json: false,
        });
        let ba: u64 = key_a.hash13_le(x as u64, 8) & 63;
        let bb: u64 = key_b.hash13_le(x as u64, 8) & 63;
        seen_a |= 1 << ba;
        seen_b |= 1 << bb;
        if ba != bb {
            differ += 1;
        }
    }
    assert!(seen_a.count_ones() as u64 >= 16);
    assert!(seen_b.count_ones() as u64 >= 16);
    assert!(differ >= 32);
    let jk = JoinKey {
        left: 0,
        right: 0,
        coll: Collation::Binary,
        mode: KeyCoercion::Number,
        matched: expr_id(0),
        can_strip: true,
    };
    let mut ret_a: u64 = 0;
    let mut ret_b: u64 = 0;
    let Some(la) = build_int_lookup_rows_with_key(jk, &rel, &[], false, key_a, &mut ret_a) else {
        return Err(Error::Corrupt.into());
    };
    let Some(lb) = build_int_lookup_rows_with_key(jk, &rel, &[], false, key_b, &mut ret_b) else {
        return Err(Error::Corrupt.into());
    };
    assert!(la.mask == 127 && lb.mask == 127);
    assert_eq!(la.hash_key.hash13_le(7, 8), key_a.hash13_le(7, 8));
    let mut head_diffs: u64 = 0;
    for i in 0u64..la.head.len() as u64 {
        if la.head[i as usize] != lb.head[i as usize] {
            head_diffs += 1;
        }
    }
    assert!(head_diffs > 0);
    for i in 0u64..colliding.len() as u64 {
        let x = colliding[i as usize];
        assert!(int_lookup_contains(&la, x) && int_lookup_contains(&lb, x));
    }
    assert!(!int_lookup_contains(&la, 0) && !int_lookup_contains(&la, -1));
    // Empty IntLookup preserves hash_key.
    let empty_rel = Relation {
        rowids_presence: RowidsPresence::Required,
        cols: Vec::new(),
        set_coll: Vec::new(),
        in_coll: Vec::new(),
        rows: Vec::new(),
        pull: None,
        rowids: Vec::new(),
        storage: Vec::new(),
        outer: None,
        in_explicit: Vec::new(),
        in_agg_ep: Vec::new(),
        in_aff: Vec::new(),
        col_kind: Vec::new(),
        values_shape: ValuesShape::None,
        values_merged_rows: Vec::new(),
        values_later_coll: false,
        is_multi_values: false,
        is_compound: false,
        row_errs: Vec::new(),
        poison_errs: Vec::new(),
        ordered: OrderRows {
            vals: Vec::new(),
            arena: Vec::new(),
            slots: Vec::new(),
            width: 0,
            pos: 0,
            end: 0,
            retained: 0,
        },
        order_keys: Vec::new(),
        order_wrapped_values: false,
        fts_missing: Vec::new(),
        retained: 0,
        skipped: 0,
    };
    let mut ret_e: u64 = 0;
    let Some(le) = build_int_lookup_rows_with_key(jk, &empty_rel, &[], false, key_a, &mut ret_e)
    else {
        return Err(Error::Corrupt.into());
    };
    assert!(le.head.is_empty() && le.hash_key.hash13_le(7, 8) == key_a.hash13_le(7, 8));
    // H4: IntSet with span > 65_535 forces the open-addressed hash table path.
    let mut vals: Vec<Val> = vec![Val::Int(i64::MIN), Val::Int(i64::MAX), Val::Int(0)];
    for i in 0u64..colliding.len() as u64 {
        vals.push(Val::Int(colliding[i as usize]));
    }
    let mut hn_a = false;
    let mut hn_b = false;
    let mut ret_sa: u64 = 0;
    let mut ret_sb: u64 = 0;
    let Some(sa) = try_build_int_set_with_key(&vals, key_a, &mut hn_a, &mut ret_sa) else {
        return Err(Error::Corrupt.into());
    };
    let Some(sb) = try_build_int_set_with_key(&vals, key_b, &mut hn_b, &mut ret_sb) else {
        return Err(Error::Corrupt.into());
    };
    assert!(sa.active && sb.active && sa.bits.is_empty() && sb.bits.is_empty());
    assert!(!hn_a && !hn_b);
    assert!(int_set_has(&sa, i64::MIN) && int_set_has(&sa, i64::MAX) && int_set_has(&sa, 0));
    assert!(int_set_has(&sb, i64::MIN) && int_set_has(&sb, i64::MAX) && int_set_has(&sb, 0));
    for i in 0u64..colliding.len() as u64 {
        assert!(int_set_has(&sa, colliding[i as usize]) && int_set_has(&sb, colliding[i as usize]));
    }
    assert!(
        !int_set_has(&sa, i64::MIN + 1)
            && !int_set_has(&sa, i64::MAX - 1)
            && !int_set_has(&sa, -42)
    );
    let mut occ_diffs: u64 = 0;
    for i in 0u64..sa.occ.len() as u64 {
        if sa.occ[i as usize] != sb.occ[i as usize] || sa.keys[i as usize] != sb.keys[i as usize] {
            occ_diffs += 1;
        }
    }
    assert!(occ_diffs > 0);
    // Bitset and empty IntSet variants preserve hash_key.
    let dense: Vec<Val> = vec![Val::Int(0), Val::Int(1)];
    let mut hn_d = false;
    let mut ret_d: u64 = 0;
    let Some(sd) = try_build_int_set_with_key(&dense, key_a, &mut hn_d, &mut ret_d) else {
        return Err(Error::Corrupt.into());
    };
    assert!(!sd.bits.is_empty() && sd.hash_key.hash13_le(7, 8) == key_a.hash13_le(7, 8));
    let empty_vals: Vec<Val> = Vec::new();
    let Some(se) = try_build_int_set_with_key(&empty_vals, key_a, &mut hn_d, &mut ret_d) else {
        return Err(Error::Corrupt.into());
    };
    assert!(se.active && se.hash_key.hash13_le(7, 8) == key_a.hash13_le(7, 8));
    // Plumbing: Scope.hash_key stamps q.sets before bind_query/index_set, and Session defaults to zero.
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert_eq!(db.session.hash_key.hash13_le(7, 8), zero.hash13_le(7, 8));
        let _ = db.exec("CREATE TABLE tk(x INTEGER); INSERT INTO tk VALUES (0), (100000);")?;
        let Some(cat) = &db.session.catalog else {
            return Err(Error::Corrupt.into());
        };
        let mut q = parse_select("SELECT 100000 IN (SELECT x FROM tk)")?;
        let mut env = Scope {
            tables: Vec::new(),
            retained: 0,
            statements: 0,
            params: &[],
            hash_key: key_a,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            pass: ReadPass::Direct,
            describe_only: false,
            no_values_merge: false,
            no_cte_cache: false,
            cte_cache_floor: 0,
            temp_desc: Vec::new(),
            outer: None,
            outer_extra: Vec::new(),
            used_outer: false,
            used_nondet: false,
            spec_work: 0,
            total_spec_work: 0,
            push_work: 0,
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
            schema_trust: SchemaTrust::Trusted,
            trust_check: TrustCheck::Enforce,
            saw_untrusted: false,
            trust_rejected: false,
        };
        let mut out_rel = relation();
        let mut out_buf = Output::memory();
        let _ = run_query(
            &mut db.session.pager,
            &mut q,
            &cat.schema,
            &mut env,
            Run {
                destination: Destination::Tsv,
                header: false,
                pull: false,
                exists_only: false,
                trusted_indexes: false,
                depth: 0,
                key_proj: KeyProj::None,
                pushed: PushedRef::Absent,
            },
            &mut out_rel,
            &mut out_buf,
        )?;
        assert_eq!(&*bytes_to_str(&out_buf.buf).unwrap_or_default(), "1\n");
        assert_eq!(q.sets.len() as u64, 1);
        assert_eq!(q.sets[0].hash_key.hash13_le(7, 8), key_a.hash13_le(7, 8));
        assert!(q.sets[0].int_set.active && q.sets[0].int_set.bits.is_empty());
        assert_eq!(
            q.sets[0].int_set.hash_key.hash13_le(7, 8),
            key_a.hash13_le(7, 8)
        );
        Ok(())
    }
}

pub fn b7_lookup_run_idx(lookup: &Lookup, k: JoinKey, v: &OwnedVal) -> Option<u64> {
    let mut bytes = Bytes::new();
    let data = match v {
        OwnedVal::Text(s) => s,
        OwnedVal::Blob(b) => b,
        _ => &b""[..],
    };
    set_key(
        owned_ref(v, 0, BytesIn::Row),
        k.mode,
        k.coll,
        Buf {
            row: data,
            lits: b"",
            agg: b"",
        },
        &mut bytes,
    );
    let Some(slot) = lookup
        .positions
        .index_of_slice_opt(&bytes)
        .ok_or(NotFound {})
        .ok()
    else {
        return None;
    };
    Some(lookup.positions.values[slot as usize])
}

#[test]
fn lookup_positions_keys_text_and_blob_rows_identically_across_distinct_sipkeys() -> TestResult {
    let key_a = SipKey::from_bytes([
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        0x00,
    ]);
    let key_b = SipKey::from_bytes([
        0xa5, 0x5a, 0xc3, 0x3c, 0x96, 0x69, 0x0f, 0xf0, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde,
        0xf1,
    ]);
    // Seven distinct non-NULL keys (> SecureMap small mode 4) so both maps hash-index via SipKey.
    let mut rel = Relation {
        rowids_presence: RowidsPresence::Required,
        cols: Vec::new(),
        set_coll: Vec::new(),
        in_coll: Vec::new(),
        rows: Vec::new(),
        pull: None,
        rowids: Vec::new(),
        storage: Vec::new(),
        outer: None,
        in_explicit: Vec::new(),
        in_agg_ep: Vec::new(),
        in_aff: Vec::new(),
        col_kind: Vec::new(),
        values_shape: ValuesShape::None,
        values_merged_rows: Vec::new(),
        values_later_coll: false,
        is_multi_values: false,
        is_compound: false,
        row_errs: Vec::new(),
        poison_errs: Vec::new(),
        ordered: OrderRows {
            vals: Vec::new(),
            arena: Vec::new(),
            slots: Vec::new(),
            width: 0,
            pos: 0,
            end: 0,
            retained: 0,
        },
        order_keys: Vec::new(),
        order_wrapped_values: false,
        fts_missing: Vec::new(),
        retained: 0,
        skipped: 0,
    };
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Text(own_bytes(b"alpha"))],
        keys: Vec::new(),
        ord: 0,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Null],
        keys: Vec::new(),
        ord: 1,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Blob(own_bytes(b"alpha"))],
        keys: Vec::new(),
        ord: 2,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Text(own_bytes(b"alpha"))],
        keys: Vec::new(),
        ord: 3,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Text(own_bytes(b"beta"))],
        keys: Vec::new(),
        ord: 4,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Text(own_bytes(b"gamma"))],
        keys: Vec::new(),
        ord: 5,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Blob(own_bytes(b"\x00\xff\x01"))],
        keys: Vec::new(),
        ord: 6,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Blob(own_bytes(b"alpha"))],
        keys: Vec::new(),
        ord: 7,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Text(own_bytes(b"delta"))],
        keys: Vec::new(),
        ord: 8,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Text(own_bytes(b"epsilon"))],
        keys: Vec::new(),
        ord: 9,
        bytes: 0,
        col0_json: false,
    });
    rel.rows.push(OutRow {
        vals: vec![OwnedVal::Blob(own_bytes(b"\x00\xff\x01"))],
        keys: Vec::new(),
        ord: 10,
        bytes: 0,
        col0_json: false,
    });
    let jk = JoinKey {
        left: 0,
        right: 0,
        coll: Collation::Binary,
        mode: KeyCoercion::Direct,
        matched: expr_id(0),
        can_strip: true,
    };
    let mut ret_a: u64 = 0;
    let mut ret_b: u64 = 0;
    let la = build_lookup_with_key(jk, &rel, key_a, &mut ret_a)?;
    let lb = build_lookup_with_key(jk, &rel, key_b, &mut ret_b)?;
    assert!(la.positions.len() == 7 && lb.positions.len() == 7);
    assert!(la.runs.len() == 7 && lb.runs.len() == 7);
    assert_eq!(ret_a, ret_b);
    for i in 0u64..rel.rows.len() as u64 {
        let vals = &rel.rows[i as usize].vals;
        if matches!(vals[0], OwnedVal::Null) {
            continue;
        }
        let Some(ra) = b7_lookup_run_idx(&la, jk, &vals[0]) else {
            return Err(Error::Corrupt.into());
        };
        let Some(rb) = b7_lookup_run_idx(&lb, jk, &vals[0]) else {
            return Err(Error::Corrupt.into());
        };
        let ha = &la.runs[ra as usize];
        let hb = &lb.runs[rb as usize];
        assert_eq!(ha.len() as u64, hb.len() as u64);
        for j in 0u64..ha.len() as u64 {
            assert_eq!(ha[j as usize], hb[j as usize]);
        }
    }
    let Some(rt) = b7_lookup_run_idx(&la, jk, &OwnedVal::Text(own_bytes(b"alpha"))) else {
        return Err(Error::Corrupt.into());
    };
    let Some(rb) = b7_lookup_run_idx(&la, jk, &OwnedVal::Blob(own_bytes(b"alpha"))) else {
        return Err(Error::Corrupt.into());
    };
    let Some(rr) = b7_lookup_run_idx(&la, jk, &OwnedVal::Blob(own_bytes(b"\x00\xff\x01"))) else {
        return Err(Error::Corrupt.into());
    };
    assert!(rt != rb);
    let ht = &la.runs[rt as usize];
    let hbl = &la.runs[rb as usize];
    let hr = &la.runs[rr as usize];
    assert!(ht.len() == 2 && ht[0] == 0 && ht[1] == 3);
    assert!(hbl.len() == 2 && hbl[0] == 2 && hbl[1] == 7);
    assert!(hr.len() == 2 && hr[0] == 6 && hr[1] == 10);
    assert!(matches!(
        b7_lookup_run_idx(&la, jk, &OwnedVal::Text(own_bytes(b"missing"))),
        None
    ));
    assert!(matches!(
        b7_lookup_run_idx(&lb, jk, &OwnedVal::Blob(own_bytes(b"\x00\xff\x02"))),
        None
    ));
    Ok(())
}
