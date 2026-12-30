use super::*;

// ---- filtered numeric GROUP BY: folded predicate and register group keys ----
// Pins are either real `sqlite3` output from `FIXTURE_BASIC` or a differential
// against the same query written to force the boxed path (`(expr+0)+0`), so a wrong
// group, a lost sample, or a bail that should not have fired shows up as bytes.
pub fn gsx_fixture(b: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    v.extend_from_slice(b);
    v
}

pub fn gsx_run(sql: &str) -> Result<Outcome, Error> {
    let p = Pager::open("/gs.db")?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(256);
    execute(p, &mut q, &s, &mut out)
}

pub fn gsx_sql(sql: &str) -> Result<Str, Error> {
    let p = Pager::open("/gs.db")?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let s = load_schema(p)?;
    let mut q = parse_select(sql)?;
    let mut out = Bytes::with_capacity(256);
    let _ = execute(p, &mut q, &s, &mut out)?;
    Ok(bytes_to_str(&out).unwrap_or_else(|_| Str::lit("<bad>")))
}

#[test]
fn filtered_numeric_count_and_sum_group_like_sqlite() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/gs.db", &gsx_fixture(&FIXTURE_BASIC))?;
        assert_eq!(
            &*gsx_sql(
                "SELECT kind, count(*), sum(val) FROM nums WHERE score > 0.5 GROUP BY kind ORDER BY kind"
            )?,
            "1\t1\t9223372036854775807\n3\t1\t10\n4\t1\t-4\n"
        );
        // no filter is the same scan with the predicate proven true
        assert_eq!(
            &*gsx_sql("SELECT kind, count(*), sum(val) FROM nums GROUP BY kind ORDER BY kind")?,
            "1\t1\t9223372036854775807\n3\t2\t10\n4\t1\t-4\n"
        );
        assert_eq!(
            &*gsx_sql(
                "SELECT kind, count(*) FROM nums WHERE score > 0.5 GROUP BY kind ORDER BY kind"
            )?,
            "1\t1\n3\t1\n4\t1\n"
        );
        // an empty result still emits the one implicit group row
        assert_eq!(
            &*gsx_sql("SELECT count(*), sum(val) FROM nums WHERE score > 1000")?,
            "0\t\n"
        );
        Ok(())
    }
}

#[test]
fn the_exact_scan_equals_the_boxed_aggregate_over_the_same_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/gs.db", &gsx_fixture(&FIXTURE_BASIC))?;
        let a = gsx_sql(
            "SELECT kind, count(*), sum(val) FROM nums WHERE score > 0.5 GROUP BY kind ORDER BY kind",
        )?;
        let b = gsx_sql(
            "SELECT kind, count(*), sum(val) FROM nums WHERE score+0 > 0.5 GROUP BY kind+0 ORDER BY kind",
        )?;
        assert_eq!(&*a, &*b);
        let c = gsx_sql(
            "SELECT kind, count(*), sum(val) FROM nums GROUP BY kind ORDER BY sum(val) DESC",
        )?;
        let d = gsx_sql(
            "SELECT kind, count(*), sum(val) FROM nums GROUP BY kind+0 ORDER BY sum(val) DESC",
        )?;
        assert_eq!(&*c, &*d);
        assert_eq!(
            &*a,
            &*gsx_sql(
                "SELECT kind, count(*), sum(val) FROM nums WHERE score+0 > 0.5 GROUP BY (kind+0)+0 ORDER BY kind"
            )?
        );
        assert_eq!(
            &*c,
            &*gsx_sql(
                "SELECT kind, count(*), sum(val) FROM nums GROUP BY (kind+0)+0 ORDER BY sum(val) DESC"
            )?
        );
        // HAVING and aliases ride the same finished bucket list
        assert_eq!(
            &*gsx_sql(
                "SELECT kind, count(*), sum(val) FROM nums WHERE score > 0.5 GROUP BY kind HAVING count(*) > 0 ORDER BY kind"
            )?,
            &*a
        );
        Ok(())
    }
}

#[test]
fn a_text_or_overflowed_group_key_falls_back_and_still_groups_exactly() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/gs.db", &gsx_fixture(&FIXTURE_BASIC))?;
        // `t.b` holds NULLs, accented text and a 2,000-byte overflow value: one row
        // past the leaf hands the query to the boxed path.
        let a = gsx_sql("SELECT b, count(*) FROM t GROUP BY b ORDER BY b")?;
        let b = gsx_sql("SELECT b, count(*) FROM t GROUP BY b||'' ORDER BY b")?;
        assert_eq!(&*a, &*b);
        assert!(a.contains("alpha\t2"));
        // REAL group keys (integral and fractional serials) and MIN/MAX stay exact.
        assert_eq!(
            &*gsx_sql("SELECT score, count(*) FROM nums GROUP BY score ORDER BY score")?,
            "0.0\t1\n1.0\t1\n50.5\t1\n99.0\t1\n"
        );
        assert_eq!(
            &*gsx_sql("SELECT kind, min(val), max(val) FROM nums GROUP BY kind ORDER BY kind")?,
            "1\t9223372036854775807\t9223372036854775807\n3\t10\t10\n4\t-4\t-4\n"
        );
        Ok(())
    }
}

#[test]
fn the_fast_group_scan_retains_only_its_buckets_and_rows() -> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/gs.db", &gsx_fixture(&FIXTURE_BASIC))?;
        let res = gsx_run(
            "SELECT kind, count(*), sum(val) FROM nums WHERE score > 0.5 GROUP BY kind ORDER BY kind",
        )?;
        let boxed = gsx_run(
            "SELECT kind, count(*), sum(val) FROM nums WHERE score+0 > 0.5 GROUP BY kind+0 ORDER BY kind",
        )?;
        assert_eq!(res.rows, 3);
        assert_eq!(res.peak_rows, boxed.peak_rows);
        let one = gsx_run(
            "SELECT kind, count(*), sum(val) FROM nums GROUP BY kind ORDER BY kind LIMIT 1",
        )?;
        let one_boxed = gsx_run(
            "SELECT kind, count(*), sum(val) FROM nums GROUP BY kind+0 ORDER BY kind LIMIT 1",
        )?;
        assert_eq!(one.rows, 1);
        assert_eq!(one.peak_rows, one_boxed.peak_rows);
        let general =
            gsx_run("SELECT kind, count(*) FROM nums GROUP BY (kind+0)+0 ORDER BY kind LIMIT 1")?;
        assert_eq!(one.peak_rows, general.peak_rows);
        Ok(())
    }
}

#[test]
fn numeric_grouping_respects_forced_index_order_samples_and_rowid_intervals() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE x(id INTEGER PRIMARY KEY,k INT,s TEXT); INSERT INTO x VALUES(1,1,'a'),(2,1,'b'),(3,2,'c'),(4,2,'d'); CREATE INDEX xk ON x(k,id DESC)",
        )?;
        fs::write("/gs.db", &fs::read("/db")?)?;
        let forced = "SELECT k,id,group_concat(s) FROM x INDEXED BY xk GROUP BY k ORDER BY k";
        let outcome = gsx_run(forced)?;
        assert!(matches!(outcome.plan, Plan::IndexScan));
        assert_eq!(&*gsx_sql(forced)?, "1\t2\tb,a\n2\t4\td,c\n");
        assert_eq!(
            &*gsx_sql("SELECT k,id,group_concat(s) FROM x NOT INDEXED GROUP BY k ORDER BY k")?,
            "1\t1\ta,b\n2\t3\tc,d\n"
        );
        assert_eq!(
            &*gsx_sql(
                "SELECT k,id,group_concat(s) FROM x INDEXED BY xk WHERE k=1 GROUP BY k ORDER BY k"
            )?,
            "1\t2\tb,a\n"
        );
        let range = gsx_run("SELECT k,id,group_concat(s) FROM x WHERE id>2 GROUP BY k ORDER BY k")?;
        assert!(matches!(range.plan, Plan::RowidRange(_)));
        assert_eq!(range.rows, 1);
        Ok(())
    }
}

#[test]
fn arithmetic_grouping_retains_the_sampled_key_through_aliases_ordinals_null_and_having()
-> TestResult {
    {
        let _fs = MemRoot::new();

        fs::write("/gs.db", &gsx_fixture(&FIXTURE_BASIC))?;
        assert_eq!(
            &*gsx_sql("SELECT kind%2 AS k, count(*), sum(kind) FROM nums GROUP BY k ORDER BY k")?,
            "0\t1\t4\n1\t3\t7\n"
        );
        assert_eq!(
            &*gsx_sql(
                "SELECT kind/2 AS k, count(*) FROM nums GROUP BY 1 HAVING count(*)>1 ORDER BY k"
            )?,
            "1\t2\n"
        );
        assert_eq!(
            &*gsx_sql("SELECT kind%0, count(*) FROM nums GROUP BY kind%0")?,
            "\t4\n"
        );
        let a = gsx_sql("SELECT score/2.0 AS k, count(*) FROM nums GROUP BY k ORDER BY k")?;
        let b =
            gsx_sql("SELECT score/2.0 AS k, count(*) FROM nums GROUP BY (score/2.0)+0 ORDER BY k")?;
        assert_eq!(&*a, &*b);
        Ok(())
    }
}

#[test]
fn numeric_grouping_keeps_equal_storage_classes_together_after_a_different_key_intervenes()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE x(v); INSERT INTO x VALUES(1),(0.0),(1.0),(NULL),(0),(-0.0),(NULL),(1.5)",
        )?;
        assert_eq!(
            &*write_test_script("SELECT typeof(v),count(*) FROM x GROUP BY v ORDER BY v")?,
            "null\t2\nreal\t3\ninteger\t2\nreal\t1\n"
        );
        Ok(())
    }
}

#[test]
fn direct_aggregate_steps_preserve_overflow_promotion_and_distinct_state() -> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE x(k,v); INSERT INTO x VALUES(0,NULL),(0,1),(0,1),(0,2),(1,9223372036854775807),(1,2),(2,NULL)",
        )?;
        let overflow = match 'try_1: {
            let _ = match write_test_script("SELECT k,SUM(v) FROM x GROUP BY k") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        assert!(overflow);
        let _ = write_test_script(
            "INSERT INTO x VALUES(1,-9223372036854775808),(1,0.5),(1,1),(3,'2'),(3,1.5),(3,1)",
        )?;
        assert_eq!(
            &*write_test_script(
                "SELECT k,count(*),count(v),count(DISTINCT v),sum(v),total(v),sum(DISTINCT v) FROM x GROUP BY k ORDER BY k"
            )?,
            "0\t4\t3\t2\t4\t4.0\t3\n1\t5\t5\t5\t2.5\t2.5\t2.5\n2\t1\t0\t0\t\t0.0\t\n3\t3\t3\t3\t4.5\t4.5\t4.5\n"
        );
        let direct =
            write_test_script("SELECT k,avg(v),group_concat(v) FROM x GROUP BY k ORDER BY k")?;
        assert_eq!(
            &*direct,
            &*write_test_script(
                "SELECT k,avg(v),group_concat(v) FROM x GROUP BY (k+0)+0 ORDER BY k"
            )?
        );
        Ok(())
    }
}

#[test]
fn flat_aggregate_pools_and_sample_arenas_preserve_minmax_tie_break_distinct_concat_filter_and_empty_tables()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE ga(g TEXT, v INTEGER, s TEXT, tag TEXT);");
        ddl.push_str("INSERT INTO ga VALUES('a',10,'x','a10'),('a',2,'y','a2'),('a',2,'x','a2b'),('a',20,'Z','a20'),('a',NULL,NULL,'anull');");
        ddl.push_str("INSERT INTO ga VALUES('b',NULL,'m','b1'),('b',NULL,'n','b2');");
        ddl.push_str("INSERT INTO ga VALUES('c',7,'p','c7'),('c',3,'q','c3'),('c',15,'p','c15');");
        ddl.push_str("INSERT INTO ga VALUES(NULL,1,'n1','nn1'),(NULL,9,'n2','nn9');");
        ddl.push_str("CREATE TABLE ga_empty(g TEXT, v INTEGER, s TEXT);");
        ddl.push_str("CREATE TABLE ga_mix(g TEXT, mix);");
        ddl.push_str("INSERT INTO ga_mix VALUES('m','zebra'),('m',100),('m',3.5),('m',x'0102'),('m','apple'),('m',NULL);");
        ddl.push_str("INSERT INTO ga_mix VALUES('n',x'ff'),('n','hi'),('n',-50),('n',-50.5);");
        ddl.push_str("CREATE TABLE ga_grow(g TEXT, v INTEGER, p TEXT);");
        ddl.push_str("INSERT INTO ga_grow VALUES('g1',1,'a'),('g1',2,'bb'),('g1',3,'cccc'),('g1',4,'dddddddd'),('g1',5,'f');");
        ddl.push_str("INSERT INTO ga_grow VALUES('g2',1,'xxxxxxxxxxxxxxxx'),('g2',2,'y'),('g2',3,'zzzzzzzzzzzzzzzzzzzz');");
        let _ = write_test_script(&ddl)?;
        assert_eq!(
            &*write_test_script(
                "SELECT g, COUNT(*), COUNT(v), SUM(v), TOTAL(v), AVG(v), MIN(v), MAX(v) FROM ga GROUP BY g ORDER BY g"
            )?,
            "\t2\t2\t10\t10.0\t5.0\t1\t9\na\t5\t4\t34\t34.0\t8.5\t2\t20\nb\t2\t0\t\t0.0\t\t\t\nc\t3\t3\t25\t25.0\t8.3333333333333339\t3\t15\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT g, COUNT(DISTINCT v), SUM(DISTINCT v), GROUP_CONCAT(s, '|'), GROUP_CONCAT(DISTINCT s) FROM ga GROUP BY g ORDER BY g"
            )?,
            "\t2\t10\tn1|n2\tn1,n2\na\t3\t32\tx|y|x|Z\tx,y,Z\nb\t0\t\tm|n\tm,n\nc\t3\t25\tp|q|p\tp,q\n"
        );
        // Bare column follows the last MIN/MAX aggregate in the SELECT list.
        assert_eq!(
            &*write_test_script("SELECT g, MIN(v), tag FROM ga GROUP BY g ORDER BY g")?,
            "\t1\tnn1\na\t2\ta2\nb\t\tb2\nc\t3\tc3\n"
        );
        assert_eq!(
            &*write_test_script("SELECT g, MAX(v), tag FROM ga GROUP BY g ORDER BY g")?,
            "\t9\tnn9\na\t20\ta20\nb\t\tb2\nc\t15\tc15\n"
        );
        assert_eq!(
            &*write_test_script("SELECT g, MIN(v), MAX(v), tag FROM ga GROUP BY g ORDER BY g")?,
            "\t1\t9\tnn9\na\t2\t20\ta20\nb\t\t\tb2\nc\t3\t15\tc15\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT g, COUNT(*) FILTER (WHERE v > 5), SUM(v) FILTER (WHERE v > 5) FROM ga GROUP BY g ORDER BY g"
            )?,
            "\t1\t9\na\t2\t30\nb\t0\t\nc\t2\t22\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT COUNT(*), COUNT(v), SUM(v), TOTAL(v), AVG(v), MIN(v), MAX(v), GROUP_CONCAT(s) FROM ga_empty"
            )?,
            "0\t0\t\t0.0\t\t\t\t\n"
        );
        assert_eq!(
            &*write_test_script("SELECT g, COUNT(*) FROM ga_empty GROUP BY g")?,
            ""
        );
        assert_eq!(
            &*write_test_script(
                "SELECT g, typeof(MIN(mix)), MIN(mix), typeof(MAX(mix)), hex(MAX(mix)) FROM ga_mix GROUP BY g ORDER BY g"
            )?,
            "m\treal\t3.5\tblob\t0102\nn\treal\t-50.5\tblob\tFF\n"
        );
        assert_eq!(
            &*write_test_script("SELECT g, MAX(v), p FROM ga_grow GROUP BY g ORDER BY g")?,
            "g1\t5\tf\ng2\t3\tzzzzzzzzzzzzzzzzzzzz\n"
        );
        // Inline VALUES populate RowView.values inside the flat sample_vals arena.
        assert_eq!(
            &*write_test_script(
                "WITH t(k,v) AS (VALUES('a',1),('b',2),('a',3),(NULL,4),('b',NULL)) SELECT k, COUNT(*), SUM(v) FROM t GROUP BY k ORDER BY k"
            )?,
            "\t1\t4\na\t2\t4\nb\t2\t2\n"
        );
        // Descending and NULLS FIRST/LAST ordering on radix-emitted text groups.
        assert_eq!(
            &*write_test_script("SELECT g, COUNT(*) FROM ga GROUP BY g ORDER BY g DESC")?,
            "c\t3\nb\t2\na\t5\n\t2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT g, COUNT(*) FROM ga GROUP BY g ORDER BY g NULLS LAST")?,
            "a\t5\nb\t2\nc\t3\n\t2\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT g, COUNT(*) FROM ga GROUP BY g ORDER BY g DESC NULLS FIRST"
            )?,
            "\t2\nc\t3\nb\t2\na\t5\n"
        );
        Ok(())
    }
}

pub fn gs_pack_keys(keys: &[Vec<u8>]) -> (Bytes, Vec<u32>) {
    let mut arena = Bytes::new();
    let mut offs: Vec<u32> = Vec::new();
    if keys.is_empty() {
        return (arena, offs);
    }
    offs.push(0);
    for i in 0..keys.len() as u64 {
        let k = &keys[i as usize];
        if !k.is_empty() {
            arena.extend_from_slice(k);
        }
        offs.push(arena.len() as u64 as u32);
    }
    (arena, offs)
}

pub fn gs_text_key(b: &[u8]) -> Vec<u8> {
    let mut out = Bytes::with_capacity(9 + b.len());
    out.push(3);
    out.extend_from_slice(&(b.len() as u64).to_le_bytes());
    out.extend_from_slice(b);
    out
}

pub fn gs_order_query(desc: bool, nulls: NullPlacement) -> Query {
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
        declared: Some(Collation::Binary),
        aff: Affinity::None,
        explicit: None,
        ep_collate: false,
        depth: 1,
        aggregate: false,
        window: false,
        need: 0,
    });
    q.group_by.push(expr_id(0));
    q.order.push(OrderKey {
        expr: expr_id(0),
        desc,
        nulls,
        is_ord: false,
        ord: 0,
        ord_at: 0,
    });
    q
}

#[test]
fn radix_text_group_order_handles_shared_prefixes_and_embedded_nul_keys() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE gp(k TEXT, v INTEGER);");
        ddl.push_str("INSERT INTO gp VALUES('shared_prefix_002',2),('shared_prefix_001',1),('shared_prefix_010',10),('a',1),('a' || char(0) || 'b',2),('ab',3),('shared_prefix_001',4);");
        let _ = write_test_script(&ddl)?;
        assert_eq!(
            &*write_test_script("SELECT hex(k), SUM(v) FROM gp GROUP BY k")?,
            "61\t1\n610062\t2\n6162\t3\n7368617265645F7072656669785F303031\t5\n7368617265645F7072656669785F303032\t2\n7368617265645F7072656669785F303130\t10\n"
        );
        // Cross-check against expression-wrapped GROUP BY that bypasses radix pre-sort.
        let r = write_test_script("SELECT k, SUM(v) FROM gp GROUP BY k ORDER BY k")?;
        let ref_r = write_test_script("SELECT k, SUM(v) FROM gp GROUP BY k || '' ORDER BY k")?;
        assert_eq!(&*r, &*ref_r);
        // Assert the intermediate radix permutation directly without downstream sort_results.
        let keys: Vec<Vec<u8>> = vec![
            gs_text_key(b"shared_prefix_002"),
            gs_text_key(b"shared_prefix_001"),
            gs_text_key(b"shared_prefix_010"),
            gs_text_key(b"a"),
            gs_text_key(b"a\x00b"),
            gs_text_key(b"ab"),
            vec![0],
        ];
        let (ka, ko) = gs_pack_keys(&keys);
        let asc = sorted_text_group_order(&gs_order_query(false, NullPlacement::Native), &ka, &ko);
        let want_asc: [u32; 7] = [6, 3, 4, 5, 1, 0, 2];
        assert_eq!(asc.len() as u64, 7);
        for i in 0..7u64 {
            assert_eq!(asc[i as usize], want_asc[i as usize]);
        }
        let desc = sorted_text_group_order(&gs_order_query(true, NullPlacement::Native), &ka, &ko);
        let want_desc: [u32; 7] = [2, 0, 1, 5, 4, 3, 6];
        assert_eq!(desc.len() as u64, 7);
        for i in 0..7u64 {
            assert_eq!(desc[i as usize], want_desc[i as usize]);
        }
        let nl = sorted_text_group_order(&gs_order_query(false, NullPlacement::Last), &ka, &ko);
        let want_nl: [u32; 7] = [3, 4, 5, 1, 0, 2, 6];
        assert_eq!(nl.len() as u64, 7);
        for i in 0..7u64 {
            assert_eq!(nl[i as usize], want_nl[i as usize]);
        }
        let dnf = sorted_text_group_order(&gs_order_query(true, NullPlacement::First), &ka, &ko);
        let want_dnf: [u32; 7] = [6, 2, 0, 1, 5, 4, 3];
        assert_eq!(dnf.len() as u64, 7);
        for i in 0..7u64 {
            assert_eq!(dnf[i as usize], want_dnf[i as usize]);
        }
        // Direct radix partition check with >32 nonzero keys, shared 5-byte prefixes,
        // diverse leading bytes, and ties (100 text keys + 1 NULL).
        let mut raw_keys: Vec<Vec<u8>> = Vec::new();
        for i in 0..48u64 {
            let v: u64 = (i * 29 + 7) % 48;
            let mut kb = Bytes::new();
            kb.extend_from_slice(b"alpha");
            kb.push(if v % 4 == 0 { 0 } else { b'a' + (v % 3) as u8 });
            kb.push(b'0' + (v / 10) as u8);
            kb.push(b'0' + (v % 10) as u8);
            if v % 6 == 0 {
                kb.extend_from_slice(b"_tail");
            }
            raw_keys.push(kb);
        }
        // Add ties inside the shared-prefix partition and across distinct leading bytes.
        for i in 0..4u64 {
            raw_keys.push(raw_keys[(i * 7) as usize].clone());
        }
        for i in 0..48u64 {
            let v: u64 = (i * 19 + 13) % 48;
            let lead: u8 = if v < 12 {
                1 + v as u8
            } else if v < 24 {
                b'A' + (v - 12) as u8
            } else if v < 36 {
                b'n' + (v - 24) as u8
            } else {
                0xf0 + (v - 36) as u8
            };
            let mut kb = Bytes::new();
            kb.push(lead);
            if v % 5 == 0 {
                kb.extend_from_slice(b"1234");
            } else if v % 5 == 1 {
                kb.extend_from_slice(b"123456789");
            } else {
                kb.push(b'x');
                kb.push(b'0' + (v % 10) as u8);
            }
            raw_keys.push(kb);
        }
        let mut rkeys: Vec<Vec<u8>> = Vec::new();
        let total_text = raw_keys.len() as u64;
        for i in 0..total_text {
            if i == 37 {
                rkeys.push(vec![0]);
            }
            rkeys.push(gs_text_key(&raw_keys[i as usize]));
        }
        let total = rkeys.len() as u64;
        assert_eq!(total, 101);
        let (rka, rko) = gs_pack_keys(&rkeys);
        let r_asc =
            sorted_text_group_order(&gs_order_query(false, NullPlacement::Native), &rka, &rko);
        assert!(r_asc.len() as u64 == total && r_asc[0] == 37);
        let mut seen = vec![false; total as usize];
        seen[37] = true;
        let mut ties: u64 = 0;
        for i in 1..total {
            let cur = r_asc[i as usize] as u64;
            assert!(cur < total && !seen[cur as usize]);
            seen[cur as usize] = true;
            if i > 1 {
                let prev = r_asc[(i - 1) as usize] as u64;
                let ord = bytes_cmp(
                    &(&rkeys[prev as usize])[9..rkeys[prev as usize].len()],
                    &(&rkeys[cur as usize])[9..rkeys[cur as usize].len()],
                );
                assert!(!matches!(ord, Ordering::Greater));
                if matches!(ord, Ordering::Equal) {
                    ties += 1;
                }
            }
        }
        assert_eq!(ties, 4);
        let r_desc =
            sorted_text_group_order(&gs_order_query(true, NullPlacement::Native), &rka, &rko);
        assert!(r_desc.len() as u64 == total && r_desc[(total - 1) as usize] == 37);
        for i in 1..total_text {
            let prev = r_desc[(i - 1) as usize] as u64;
            let cur = r_desc[i as usize] as u64;
            let ord = bytes_cmp(
                &(&rkeys[prev as usize])[9..rkeys[prev as usize].len()],
                &(&rkeys[cur as usize])[9..rkeys[cur as usize].len()],
            );
            assert!(!matches!(ord, Ordering::Less));
        }
        let r_nl = sorted_text_group_order(&gs_order_query(false, NullPlacement::Last), &rka, &rko);
        assert!(r_nl.len() as u64 == total && r_nl[(total - 1) as usize] == 37);
        let r_dnf =
            sorted_text_group_order(&gs_order_query(true, NullPlacement::First), &rka, &rko);
        assert!(r_dnf.len() as u64 == total && r_dnf[0] == 37);
        Ok(())
    }
}

#[test]
fn radix_text_group_order_handles_long_shared_prefixes_past_depth_cap_with_embedded_nuls()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let pfx = "'0123456789abcdef' || char(0) || '0123456789abcdef' || char(0) || '0123456789abcdef' || char(0) || '0123456789abcdef' || char(0)";
        let mut ddl = Str::lit("CREATE TABLE gpl(k TEXT, v INTEGER);");
        ddl.push_str(&Str::from(format!(
            "INSERT INTO gpl VALUES(NULL, 100),({pfx}, 200);"
        )));
        for i in 0..48u64 {
            let code = (i * 17 + 13) % 48;
            if code % 3 == 0 {
                ddl.push_str(&Str::from(format!("INSERT INTO gpl VALUES({pfx} || char(0) || '{code}', 1),({pfx} || char(0) || '{code}', 2);")));
            } else if code % 3 == 1 {
                ddl.push_str(&Str::from(format!(
                    "INSERT INTO gpl VALUES({pfx} || 'a' || char(0) || '{code}', 3);"
                )));
            } else {
                ddl.push_str(&Str::from(format!(
                    "INSERT INTO gpl VALUES({pfx} || 'b{code}', 4);"
                )));
            }
        }
        let _ = write_test_script(&ddl)?;
        assert_eq!(
            &*write_test_script("SELECT COUNT(*) FROM (SELECT k FROM gpl GROUP BY k)")?,
            "50\n"
        );
        assert_eq!(
            &*write_test_script("SELECT hex(k), SUM(v) FROM gpl GROUP BY k")?,
            &*write_test_script("SELECT hex(k), SUM(v) FROM gpl GROUP BY k || '' ORDER BY k")?
        );
        assert_eq!(
            &*write_test_script("SELECT hex(k), SUM(v) FROM gpl GROUP BY k ORDER BY k DESC")?,
            &*write_test_script("SELECT hex(k), SUM(v) FROM gpl GROUP BY k || '' ORDER BY k DESC")?
        );
        assert_eq!(
            &*write_test_script("SELECT hex(k), SUM(v) FROM gpl GROUP BY k ORDER BY k NULLS LAST")?,
            &*write_test_script(
                "SELECT hex(k), SUM(v) FROM gpl GROUP BY k || '' ORDER BY k NULLS LAST"
            )?
        );
        assert_eq!(
            &*write_test_script(
                "SELECT hex(k), SUM(v) FROM gpl GROUP BY k ORDER BY k DESC NULLS FIRST"
            )?,
            &*write_test_script(
                "SELECT hex(k), SUM(v) FROM gpl GROUP BY k || '' ORDER BY k DESC NULLS FIRST"
            )?
        );
        // Over 32 all-NUL keys of increasing 5-byte lengths keep one packed bucket past depth 64.
        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE gpn(k TEXT, v INTEGER);")?;
        let mut st = db.prepare("INSERT INTO gpn VALUES(?1, ?2)")?;
        let ins = 'try_2: {
            match st.bind(1, &OwnedVal::Null) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            for i in 0..72u64 {
                let n = ((i * 19 + 7) % 72) * 5;
                match st.bind(1, &OwnedVal::Text(vec![0; n as usize])) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                match st.bind(2, &OwnedVal::Int(n as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == StepResult::Done
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = ins {
            return Err(e.into());
        }
        let asc = db.query("SELECT k, v FROM gpn GROUP BY k ORDER BY k")?;
        assert!(asc.rows.len() == 73 && matches!(asc.rows[0].vals[0], OwnedVal::Null));
        for i in 0..72u64 {
            assert!(
                matches!(&asc.rows[(i + 1) as usize].vals[1], OwnedVal::Int(v) if *v == (i * 5) as i64)
            );
        }
        let desc = db.query("SELECT k, v FROM gpn GROUP BY k ORDER BY k DESC")?;
        assert!(desc.rows.len() == 73 && matches!(desc.rows[72].vals[0], OwnedVal::Null));
        for i in 0..72u64 {
            assert!(
                matches!(&desc.rows[i as usize].vals[1], OwnedVal::Int(v) if *v == ((71 - i) * 5) as i64)
            );
        }
        // Assert the depth-cap all-NUL radix permutation directly without sort_results.
        let mut nkeys: Vec<Vec<u8>> = vec![vec![0]];
        let mut lens: Vec<u64> = vec![0];
        for i in 0..72u64 {
            let n = ((i * 19 + 7) % 72) * 5;
            let z = vec![0; n as usize];
            nkeys.push(gs_text_key(&z));
            lens.push(n);
        }
        let (nka, nko) = gs_pack_keys(&nkeys);
        let d_asc =
            sorted_text_group_order(&gs_order_query(false, NullPlacement::Native), &nka, &nko);
        assert!(d_asc.len() == 73 && d_asc[0] == 0);
        for i in 0..72u64 {
            let gi = d_asc[(i + 1) as usize] as u64;
            assert!(gi >= 1 && lens[gi as usize] == i * 5);
        }
        let d_desc =
            sorted_text_group_order(&gs_order_query(true, NullPlacement::Native), &nka, &nko);
        assert!(d_desc.len() == 73 && d_desc[72] == 0);
        for i in 0..72u64 {
            let gi = d_desc[i as usize] as u64;
            assert!(gi >= 1 && lens[gi as usize] == (71 - i) * 5);
        }
        Ok(())
    }
}

#[test]
fn sample_arena_compaction_bounds_dead_space_and_enforces_max_retained() -> TestResult {
    let mut buckets = new_buckets();
    buckets.groups.push(Group {
        aggs: Vec::new(),
        rowid: 1,
        missing: false,
        sample_off: 0,
        sample_len: 0,
        sample_cap: 0,
        rec_off: 0,
        rec_len: 0,
        rec_cap: 0,
        val_off: 0,
        val_len: 0,
        val_cap: 0,
        sampled: false,
    });
    buckets.groups.push(Group {
        aggs: Vec::new(),
        rowid: 2,
        missing: false,
        sample_off: 0,
        sample_len: 0,
        sample_cap: 0,
        rec_off: 0,
        rec_len: 0,
        rec_cap: 0,
        val_off: 0,
        val_len: 0,
        val_cap: 0,
        sampled: false,
    });
    let t = TableRef {
        cols: &[],
        rowid_alias: None,
        root: 0,
        without_rowid: false,
        generated: None,
    };
    let keep_tys: [u64; 1] = [37];
    let keep_offs: [u64; 1] = [12];
    let keep_vals: [Val; 1] = [Val::Int(999)];
    // Seed group 0 first so the sentinel in group 1 begins at a nonzero offset.
    let seed_tys: [u64; 1] = [13];
    let seed_offs: [u64; 1] = [0];
    let seed_vals: [Val; 1] = [Val::Int(0)];
    let seed_row = RowView {
        table: t,
        payload: b"seed_0",
        types: &seed_tys,
        offsets: &seed_offs,
        rowid: 1,
        values: &seed_vals,
        aggs: &[],
        missing: false,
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
    };
    save_sample(&seed_row, 0, &mut buckets)?;
    let keep_row = RowView {
        table: t,
        payload: b"keep_group_1",
        types: &keep_tys,
        offsets: &keep_offs,
        rowid: 2,
        values: &keep_vals,
        aggs: &[],
        missing: false,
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
    };
    save_sample(&keep_row, 1, &mut buckets)?;
    let old_g1_off = buckets.groups[1].sample_off as u64;
    assert!(old_g1_off > 0);
    let mut big: Vec<u8> = Vec::new();
    for k in 0..400u64 {
        big.push(b'a' + (k % 26) as u8);
        let tys: [u64; 1] = [13];
        let offs: [u64; 1] = [k];
        let vals: [Val; 1] = [Val::Int(k as i64)];
        let row = RowView {
            table: t,
            payload: &big,
            types: &tys,
            offsets: &offs,
            rowid: k as i64,
            values: &vals,
            aggs: &[],
            missing: false,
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
        };
        save_sample(&row, 0, &mut buckets)?;
    }
    assert!(buckets.sample_bytes.len() < 32_768);
    assert_eq!(buckets.groups[0].sample_len, 400);
    let g0_off = buckets.groups[0].sample_off as u64;
    assert!(&buckets.sample_bytes[g0_off as usize..(g0_off + 400) as usize] == &big);
    let g1_off = buckets.groups[1].sample_off as u64;
    let g1_len = buckets.groups[1].sample_len as u64;
    assert!(g1_off < old_g1_off && g1_off == 0);
    assert!(
        g1_len == 12
            && &buckets.sample_bytes[g1_off as usize..(g1_off + g1_len) as usize]
                == b"keep_group_1"
    );
    compact_sample_recs(&mut buckets);
    compact_sample_vals(&mut buckets);
    assert_eq!(buckets.sample_types.len() as u64, 2);
    assert_eq!(buckets.sample_vals.len() as u64, 2);
    assert_eq!(
        buckets.sample_types[buckets.groups[1].rec_off as u64 as usize],
        37
    );
    assert_eq!(
        buckets.sample_offs[buckets.groups[1].rec_off as u64 as usize],
        12
    );
    assert!(
        matches!(buckets.sample_vals[buckets.groups[1].val_off as u64 as usize], Val::Int(v) if v == 999)
    );
    // Enforces retained budget when sample grows past MAX_RETAINED.
    buckets.retained = MAX_RETAINED - 8;
    let over_buf = vec![b'x'; 464];
    let over_row = RowView {
        table: t,
        payload: &over_buf,
        types: &[],
        offsets: &[],
        rowid: 1,
        values: &[],
        aggs: &[],
        missing: false,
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
    };
    assert!(matches!(
        save_sample(&over_row, 0, &mut buckets),
        Err(Error::ResourceLimit)
    ));
    assert_eq!(buckets.retained, MAX_RETAINED - 8);
    Ok(())
}

pub fn t5_bound_query(sql: &str, t: TableRef<'_>) -> Result<Query, Error> {
    let mut q = parse_select(sql)?;
    bind_query(&mut q, t)?;
    Ok(q)
}

pub fn t5_emit_mem(
    sql: &str,
    t: TableRef<'_>,
    rows_data: &[(Val, Val, Val)],
) -> Result<(Buckets, Results), Error> {
    let q = t5_bound_query(sql, t)?;
    let mut buckets = new_buckets();
    let results = Results {
        rows: Vec::new(),
        distinct: SecureMap::with_key(default_hash_key()),
        cap: topk_cap(&q),
        win: WinBuf {
            hash_key: default_hash_key(),
            rows: Vec::new(),
            bytes: Bytes::new(),
            types: Vec::new(),
            offs: Vec::new(),
            vals: Vec::new(),
            aggs: Vec::new(),
            retained: 0,
            peak: 0,
        },
        row_errs: Vec::new(),
        poison_errs: Vec::new(),
        retained: 0,
        skipped: 0,
        peak: 0,
        key_buf: Bytes::new(),
        alias_ready: 0,
        alias_all: false,
        order_aliases: Vec::new(),
        order_colls: Vec::new(),
        col_mult: Vec::new(),
    };
    let mut tmp = Bytes::new();
    let wide = vec![b'p'; 512];
    for i in 0..rows_data.len() as u64 {
        let (k, v, pad) = rows_data[i as usize];
        let vals: [Val; 3] = [k, v, pad];
        let row = RowView {
            table: t,
            payload: &wide,
            types: &[],
            offsets: &[],
            rowid: (i + 1) as i64,
            values: &vals,
            aggs: &[],
            missing: false,
            sql: q.sql,
            wins: None,
        };
        tmp.clear();
        emit_group(&q, &row, &mut tmp, &mut buckets)?;
    }
    Ok((buckets, results))
}

#[test]
fn group_by_skips_samples_only_for_exact_binary_text_null_keys_and_preserves_representatives()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE gbin(k TEXT, v INTEGER, pad TEXT);");
        ddl.push_str("CREATE TABLE gnc(k TEXT COLLATE NOCASE, v INTEGER);");
        ddl.push_str("CREATE TABLE grt(k TEXT COLLATE RTRIM, v INTEGER);");
        ddl.push_str("CREATE TABLE gany(k, v INTEGER, pad TEXT);");
        ddl.push_str("CREATE TABLE gempty(k TEXT, v INTEGER);");
        ddl.push_str("INSERT INTO gbin VALUES('alpha',1,'p1'),('beta',2,'p2'),('alpha',3,'p3'),(NULL,4,'p4'),('',5,'p5'),(NULL,6,'p6');");
        ddl.push_str("INSERT INTO gnc VALUES('Alpha',1),('alpha',2),('ALPHA',3),('beta',4),('BETA',5),(NULL,6);");
        ddl.push_str("INSERT INTO grt VALUES('a  ',1),('a',2),('a ',3),('b',4);");
        ddl.push_str("INSERT INTO gany VALUES(1.0,10,'w1'),(1,20,'w2'),(2,30,'w3'),(2.0,40,'w4'),('txt',50,'w5'),('txt',60,'w6'),(NULL,70,'w7'),(X'0102',80,'w8');");
        let _ = write_test_script(&ddl)?;
        // BINARY TEXT/NULL with empty string, HAVING, alias, duplicate key, and ORDER BY.
        assert_eq!(
            &*write_test_script("SELECT k, count(*), sum(v) FROM gbin GROUP BY k ORDER BY k")?,
            "\t2\t10\n\t1\t5\nalpha\t2\t4\nbeta\t1\t2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT k, typeof(k), count(*) FROM gbin GROUP BY k ORDER BY k")?,
            "\tnull\t2\n\ttext\t1\nalpha\ttext\t2\nbeta\ttext\t1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT k, k, count(*) FROM gbin GROUP BY k ORDER BY k, k")?,
            "\t\t2\n\t\t1\nalpha\talpha\t2\nbeta\tbeta\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k AS ak, count(*) AS cnt FROM gbin GROUP BY k HAVING count(*) > 1 AND k IS NOT NULL ORDER BY ak"
            )?,
            "alpha\t2\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, count(*) FROM gbin GROUP BY k HAVING k = 'alpha' OR count(*) = 1 ORDER BY k"
            )?,
            "\t1\nalpha\t2\nbeta\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, count(*) FROM gbin GROUP BY k HAVING count(*) > 99 ORDER BY k"
            )?,
            ""
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, upper(k), length(k), count(*) FROM gbin GROUP BY k ORDER BY k"
            )?,
            "\t\t\t2\n\t\t0\t1\nalpha\tALPHA\t5\t2\nbeta\tBETA\t4\t1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT DISTINCT count(*) FROM gbin GROUP BY k ORDER BY count(*)")?,
            "1\n2\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT DISTINCT k COLLATE NOCASE, count(*) FROM gbin GROUP BY k ORDER BY k"
            )?,
            "\t2\n\t1\nalpha\t2\nbeta\t1\n"
        );
        // Empty table: 0 groups for GROUP BY vs 1 global-aggregate row.
        assert_eq!(
            &*write_test_script("SELECT k, count(*) FROM gempty GROUP BY k ORDER BY k")?,
            ""
        );
        assert_eq!(
            &*write_test_script("SELECT count(*), sum(v), total(v) FROM gempty")?,
            "0\t\t0.0\n"
        );
        // NOCASE (column-level and query-level) preserves first-seen case.
        assert_eq!(
            &*write_test_script("SELECT k, sum(v) FROM gnc GROUP BY k ORDER BY k")?,
            "\t6\nAlpha\t6\nbeta\t9\n"
        );
        assert_eq!(
            &*write_test_script("INSERT INTO gbin VALUES('Alpha',7,'p7'),('ALPHA',8,'p8');")?,
            ""
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, sum(v) FROM gbin WHERE k IS NOT NULL GROUP BY k COLLATE NOCASE ORDER BY k COLLATE NOCASE"
            )?,
            "\t5\nalpha\t19\nbeta\t2\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, sum(v) FROM gnc GROUP BY k COLLATE BINARY ORDER BY k COLLATE BINARY"
            )?,
            "\t6\nALPHA\t3\nAlpha\t1\nBETA\t5\nalpha\t2\nbeta\t4\n"
        );
        // RTRIM preserves first-seen trailing spaces.
        assert_eq!(
            &*write_test_script("SELECT length(k), sum(v) FROM grt GROUP BY k ORDER BY k")?,
            "3\t6\n1\t4\n"
        );
        // Numeric 1 vs 1.0 preserves first-seen storage class; mixed TEXT/NULL/BLOB/num stays exact.
        assert_eq!(
            &*write_test_script(
                "SELECT typeof(k), CASE WHEN typeof(k)='blob' THEN hex(k) ELSE k END, sum(v) FROM gany GROUP BY k ORDER BY k"
            )?,
            "null\t\t70\nreal\t1.0\t30\ninteger\t2\t70\ntext\ttxt\t110\nblob\t0102\t80\n"
        );
        // Bare non-grouped column, rowid, HAVING/ORDER BY non-key, and MIN/MAX representative tracking.
        assert_eq!(
            &*write_test_script(
                "SELECT k, pad, sum(v) FROM gbin WHERE k = 'alpha' OR k = 'beta' GROUP BY k ORDER BY k"
            )?,
            "alpha\tp1\t4\nbeta\tp2\t2\n"
        );
        assert_eq!(
            &*write_test_script("SELECT k, max(v), pad FROM gbin WHERE k = 'alpha' GROUP BY k")?,
            "alpha\t3\tp3\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, rowid, count(*) FROM gbin WHERE k = 'alpha' GROUP BY k"
            )?,
            "alpha\t1\t2\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, count(*) FROM gbin GROUP BY k HAVING pad = 'p2' ORDER BY k"
            )?,
            "beta\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, count(*) FROM gbin WHERE k IS NOT NULL GROUP BY k ORDER BY pad DESC LIMIT 2"
            )?,
            "ALPHA\t1\nAlpha\t1\n"
        );
        Ok(())
    }
}

#[test]
fn group_by_direct_sample_skip_order_by_limit_ties_overflow_error_and_max_retained_parity()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE w(k TEXT, v INTEGER, pad TEXT);");
        ddl.push_str("CREATE TABLE wn(k TEXT COLLATE NOCASE, v INTEGER, pad TEXT);");
        ddl.push_str("CREATE TABLE wi(k INTEGER, v INTEGER, pad TEXT);");
        ddl.push_str("CREATE TABLE ov(k TEXT, v INTEGER);");
        ddl.push_str("INSERT INTO ov VALUES('a',1),('b',9223372036854775807),('b',1),('c',2);");
        let _ = write_test_script(&ddl)?;
        // Sum overflow in a group past LIMIT 1 is still surfaced.
        assert!(matches!(
            write_test_script("SELECT k, sum(v) FROM ov GROUP BY k ORDER BY k LIMIT 1"),
            Err(Error::IntegerOverflow)
        ));
        // GROUP BY ORDER BY LIMIT with ties and OFFSET.
        assert_eq!(
            &*write_test_script(
                "SELECT k, count(*) AS c FROM ov GROUP BY k ORDER BY c DESC, k ASC LIMIT 2"
            )?,
            "b\t2\na\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, count(*) AS c FROM ov GROUP BY k ORDER BY k DESC NULLS LAST LIMIT 2 OFFSET 1"
            )?,
            "b\t2\na\t1\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT k, count(*) AS c FROM ov GROUP BY k ORDER BY c ASC, k DESC LIMIT 2"
            )?,
            "c\t1\na\t1\n"
        );
        // Inspect Buckets directly to verify sample skipping and exact byte charges.
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        let Some(wi_bin) = s.table_index("w") else {
            return Err(Error::NotFound.into());
        };
        let Some(wi_nc) = s.table_index("wn") else {
            return Err(Error::NotFound.into());
        };
        let Some(wi_int) = s.table_index("wi") else {
            return Err(Error::NotFound.into());
        };
        let tb = TableRef {
            cols: &s.tables[wi_bin as usize].cols,
            rowid_alias: None,
            root: s.tables[wi_bin as usize].root,
            without_rowid: false,
            generated: None,
        };
        let tnc = TableRef {
            cols: &s.tables[wi_nc as usize].cols,
            rowid_alias: None,
            root: s.tables[wi_nc as usize].root,
            without_rowid: false,
            generated: None,
        };
        let ti = TableRef {
            cols: &s.tables[wi_int as usize].cols,
            rowid_alias: None,
            root: s.tables[wi_int as usize].root,
            without_rowid: false,
            generated: None,
        };
        let k1 = Val::Text { off: 0, len: 5 };
        let k2 = Val::Text { off: 5, len: 5 };
        let rows: Vec<(Val, Val, Val)> = vec![
            (k1, Val::Int(10), Val::Null),
            (Val::Null, Val::Int(20), Val::Null),
            (k2, Val::Int(30), Val::Null),
        ];
        // BINARY TEXT key-only query skips save_sample completely (0 sample bytes retained).
        let (mut bb, mut rb) =
            t5_emit_mem("SELECT k, sum(v) FROM w GROUP BY k ORDER BY k", tb, &rows)?;
        assert_eq!(bb.key_only, KEY_ONLY_YES);
        assert!(bb.sample_bytes.is_empty() && bb.sample_vals.is_empty());
        // Single group has only 1 distinct 5-byte text key ('ppppp') + NULL = 2 groups;
        // retained must not include the 512-byte payload samples.
        assert!(bb.retained < 1200);
        let qb = t5_bound_query("SELECT k, sum(v) FROM w GROUP BY k ORDER BY k", tb)?;
        finish_groups(&qb, tb, &mut bb, &mut rb)?;
        assert_eq!(rb.rows.len() as u64, 2);
        // Exact charge parity: NULL row = 80 + 2*(32+0) + 32 = 176; 'ppppp' row = 80 + 2*(32+5) + 32 = 186.
        assert_eq!(rb.rows[0].bytes + rb.rows[1].bytes, 362);
        // NOCASE, INTEGER affinity, and bare non-key column keep representative samples.
        let (bnc, _) = t5_emit_mem("SELECT k, sum(v) FROM wn GROUP BY k", tnc, &rows)?;
        assert!(bnc.key_only == KEY_ONLY_NO && bnc.sample_bytes.len() >= 1024);
        let (bi, _) = t5_emit_mem(
            "SELECT k, sum(v) FROM wi GROUP BY k",
            ti,
            &[(Val::Int(1), Val::Int(2), Val::Null)],
        )?;
        assert!(bi.key_only == KEY_ONLY_NO && bi.sample_bytes.len() >= 512);
        let (bbare, _) = t5_emit_mem("SELECT k, pad, sum(v) FROM w GROUP BY k", tb, &rows)?;
        assert!(bbare.key_only == KEY_ONLY_NO && bbare.sample_bytes.len() >= 1024);
        // MAX_RETAINED enforcement in finish_groups fast path.
        let (mut blim, mut rlim) =
            t5_emit_mem("SELECT k, sum(v) FROM w GROUP BY k ORDER BY k", tb, &rows)?;
        rlim.retained = MAX_RETAINED - 100;
        assert!(matches!(
            finish_groups(&qb, tb, &mut blim, &mut rlim),
            Err(Error::ResourceLimit)
        ));
        // MAX_RETAINED exhaustion in group_for_key fails closed without mutating
        // Buckets, while a hit on an existing key still succeeds with zero charge.
        let (mut bex, _) = t5_emit_mem(
            "SELECT k, count(*) FROM w GROUP BY k",
            tb,
            &[(k1, Val::Int(1), Val::Null)],
        )?;
        let qcnt = t5_bound_query("SELECT k, count(*) FROM w GROUP BY k", tb)?;
        let slots_before = bex.index.slots.len() as u64;
        bex.retained = MAX_RETAINED - 10;
        let (h_ok, g_ok) = group_index_probe(
            &bex.index.slots,
            &bex.index.key_arena,
            &bex.index.key_offs,
            &bex.key,
            group_key_hash(&bex.key),
        );
        assert!(h_ok && g_ok == 0);
        assert_eq!(group_for_key(&qcnt, &mut bex)?, 0);
        assert_eq!(bex.retained, MAX_RETAINED - 10);
        bex.key.clear();
        bex.key.push(KEY_TEXT);
        bex.key.extend_from_slice(&4u64.to_le_bytes());
        bex.key.extend_from_slice("zzzz".as_bytes());
        assert!(matches!(
            group_for_key(&qcnt, &mut bex),
            Err(Error::ResourceLimit)
        ));
        assert!(bex.retained == MAX_RETAINED - 10 && bex.groups.len() == 1);
        assert!(group_index_len(&bex.index) == 1 && bex.index.slots.len() as u64 == slots_before);
        // Ungrouped aggregate does not allocate GroupIndex slots.
        let (bglob, _) = t5_emit_mem("SELECT count(*), sum(v) FROM w", tb, &rows)?;
        assert!(
            bglob.groups.len() == 1
                && bglob.index.slots.is_empty()
                && group_index_len(&bglob.index) == 0
        );
        Ok(())
    }
}

#[test]
fn groupindex_handles_forced_hash_collisions_wrap_around_zero_tag_empty_keys_and_rehashes()
-> TestResult {
    let mut idx = GroupIndex {
        hash_key: default_hash_key(),
        slots: Vec::new(),
        key_arena: Bytes::new(),
        key_offs: Vec::new(),
    };
    // Same 64-bit hash landing on the last slot (15) forces wrap-around across 0..8.
    let h_wrap: u64 = 0xdead_beef_0000_000f;
    let mut keys: Vec<Vec<u8>> = Vec::new();
    for i in 0..10u64 {
        let mut b = Bytes::new();
        b.extend_from_slice("col_".as_bytes());
        push_u64_text(&mut b, i);
        let kv = b;
        let (found, slot) =
            group_index_probe(&idx.slots, &idx.key_arena, &idx.key_offs, &kv, h_wrap);
        assert!(!found);
        let gid = group_index_insert_hashed(&mut idx, &kv, h_wrap, slot);
        assert_eq!(gid, i);
        keys.push(kv);
    }
    assert_eq!(idx.slots.len() as u64, GROUP_INDEX_INIT_CAP);
    // 11th key with same bucket (15) but distinct high-32-bit tag and empty slice.
    let h_diff_tag: u64 = 0x1111_2222_0000_000f;
    let (f_empty, s_empty) =
        group_index_probe(&idx.slots, &idx.key_arena, &idx.key_offs, b"", h_diff_tag);
    assert!(!f_empty && s_empty == 9);
    assert_eq!(
        group_index_insert_hashed(&mut idx, b"", h_diff_tag, s_empty),
        10
    );
    assert!(group_index_len(&idx) == 11 && idx.slots.len() as u64 == GROUP_INDEX_INIT_CAP);
    for i in 0..10u64 {
        let (f, g) = group_index_probe(
            &idx.slots,
            &idx.key_arena,
            &idx.key_offs,
            &keys[i as usize],
            h_wrap,
        );
        assert!(f && g == i);
    }
    let (fe2, ge2) = group_index_probe(&idx.slots, &idx.key_arena, &idx.key_offs, b"", h_diff_tag);
    assert!(fe2 && ge2 == 10);
    // Zero hash (tag == 0) with gid == 0 produces a non-empty slot (value 1).
    let mut zidx = GroupIndex {
        hash_key: default_hash_key(),
        slots: Vec::new(),
        key_arena: Bytes::new(),
        key_offs: Vec::new(),
    };
    assert_eq!(group_index_insert_hashed(&mut zidx, b"", 0, 0), 0);
    assert_eq!(zidx.slots[0], 1);
    let (fz, gz) = group_index_probe(&zidx.slots, &zidx.key_arena, &zidx.key_offs, b"", 0);
    assert!(fz && gz == 0);
    let (fm, sm) = group_index_probe(&zidx.slots, &zidx.key_arena, &zidx.key_offs, b"x", 0);
    assert!(!fm && sm == 1);
    // Grow across 0 -> 16 -> 32 -> 64 -> 128 -> 256 -> 512 -> 1024 -> 2048 distinct keys.
    let mut gidx = GroupIndex {
        hash_key: default_hash_key(),
        slots: Vec::new(),
        key_arena: Bytes::new(),
        key_offs: Vec::new(),
    };
    let mut gkeys: Vec<Vec<u8>> = Vec::new();
    let mut grows: u64 = 0;
    let mut prev_cap: u64 = 0;
    for i in 0..1200u64 {
        let mut b = Bytes::new();
        b.extend_from_slice("user_".as_bytes());
        push_u64_text(&mut b, i);
        let kv = b;
        let h = group_key_hash(&kv);
        let (f, s) = group_index_probe(&gidx.slots, &gidx.key_arena, &gidx.key_offs, &kv, h);
        assert!(!f);
        assert_eq!(group_index_insert_hashed(&mut gidx, &kv, h, s), i);
        let cap = gidx.slots.len() as u64;
        assert!((cap & (cap - 1)) == 0 && (i + 1) * 10 <= cap * 7);
        if cap != prev_cap {
            if prev_cap == 0 {
                assert_eq!(cap, 16);
            } else {
                assert_eq!(cap, prev_cap * 2);
            }
            prev_cap = cap;
            grows += 1;
        }
        gkeys.push(kv);
    }
    assert!(gidx.slots.len() == 2048 && grows == 8 && group_index_len(&gidx) == 1200);
    for i in 0..1200u64 {
        let kv = &gkeys[i as usize];
        let h = group_key_hash(kv);
        let (f, g) = group_index_probe(&gidx.slots, &gidx.key_arena, &gidx.key_offs, kv, h);
        assert!(f && g == i);
    }
    let mh = group_key_hash(b"user_999999");
    let (fmiss, _) = group_index_probe(
        &gidx.slots,
        &gidx.key_arena,
        &gidx.key_offs,
        b"user_999999",
        mh,
    );
    assert!(!fmiss);
    Ok(())
}

#[test]
fn flat_groupindex_sql_covers_1200_rehashed_groups_single_empty_long_keys_multi_col_and_distinct_aggs()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE one(k TEXT, v INT); INSERT INTO one VALUES('', 7), ('', 5);")?;
        // Empty string as the sole (and final) key in key_arena (off == arena.len, len == 0).
        let r1 = db.query("SELECT k, length(k), count(*), sum(v) FROM one GROUP BY k")?;
        assert!(r1.rows.len() == 1 && matches!(&r1.rows[0].vals[1], OwnedVal::Int(l0) if *l0 == 0));
        assert!(
            (if let OwnedVal::Int(c0) = &r1.rows[0].vals[2]
                && *c0 == 2
                && let OwnedVal::Int(s0) = &r1.rows[0].vals[3]
                && *s0 == 12
            {
                true
            } else {
                false
            })
        );
        // 1200 distinct groups (3600 rows) crossing 8 slot-table doublings + duplicate hits.
        let _ = db.exec("CREATE TABLE big(k TEXT, k2 INT, v INT); BEGIN;")?;
        let mut st = db.prepare("INSERT INTO big VALUES(?1, ?2, ?3)")?;
        let ins = 'try_3: {
            for r in 0..3600u64 {
                let g: u64 = (r * 37) % 1200;
                let mut kb = Bytes::new();
                kb.extend_from_slice("k_".as_bytes());
                push_u64_text(&mut kb, g);
                match st.bind(1, &OwnedVal::Text(kb)) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                match st.bind(2, &OwnedVal::Int((g % 5) as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                match st.bind(3, &OwnedVal::Int((r / 1200) as i64 % 2 + 1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }) == StepResult::Done
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = ins {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        let rb = db.query("SELECT count(*), sum(c), sum(dc), sum(ds) FROM (SELECT k, count(*) AS c, count(DISTINCT v) AS dc, sum(DISTINCT v) AS ds FROM big GROUP BY k)")?;
        assert_eq!(rb.rows.len() as u64, 1);
        assert!(matches!(&rb.rows[0].vals[0], OwnedVal::Int(ng) if *ng == 1200));
        assert!(matches!(&rb.rows[0].vals[1], OwnedVal::Int(tc) if *tc == 3600));
        assert!(matches!(&rb.rows[0].vals[2], OwnedVal::Int(tdc) if *tdc == 2400));
        assert!(matches!(&rb.rows[0].vals[3], OwnedVal::Int(tds) if *tds == 3600));
        // Multi-column GROUP BY with HAVING and ORDER BY LIMIT.
        let rmc = db.query("SELECT k, k2, count(*) AS c FROM big GROUP BY k, k2 HAVING count(*) = 3 ORDER BY k LIMIT 3")?;
        assert_eq!(rmc.rows.len() as u64, 3);
        let rmc_cnt = db.query("SELECT count(*) FROM (SELECT k, k2 FROM big GROUP BY k, k2)")?;
        assert!(
            rmc_cnt.rows.len() == 1
                && matches!(&rmc_cnt.rows[0].vals[0], OwnedVal::Int(nmc) if *nmc == 1200)
        );
        // Heavy duplicate low-cardinality hits (2000 rows, 8 groups).
        let _ = db.exec("CREATE TABLE low(k TEXT, v INT); BEGIN;")?;
        let mut stl = db.prepare("INSERT INTO low VALUES(?1, ?2)")?;
        let insl = 'try_4: {
            for r in 0..2000u64 {
                let mut kb = Bytes::new();
                kb.extend_from_slice("bucket_".as_bytes());
                push_u64_text(&mut kb, r & 7);
                match stl.bind(1, &OwnedVal::Text(kb)) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                match stl.bind(2, &OwnedVal::Int(1)) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                assert!(
                    (match stl.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) == StepResult::Done
                );
                match stl.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
            }
            Ok(())
        };
        checked_finish(stl, db)?;
        if let Err(e) = insl {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        let rlow = db.query(
            "SELECT count(*), min(c), max(c) FROM (SELECT k, count(*) AS c FROM low GROUP BY k)",
        )?;
        assert!(
            rlow.rows.len() == 1 && matches!(&rlow.rows[0].vals[0], OwnedVal::Int(nl) if *nl == 8)
        );
        assert!(
            (if let OwnedVal::Int(mn) = &rlow.rows[0].vals[1]
                && *mn == 250
                && let OwnedVal::Int(mx) = &rlow.rows[0].vals[2]
                && *mx == 250
            {
                true
            } else {
                false
            })
        );
        // Long keys (> 4096 B) differing only in the final byte plus embedded NUL.
        let _ = db.exec("CREATE TABLE lng(k TEXT, v INT);")?;
        let lk1 = vec![b'a'; 5000];
        let mut lk2 = vec![b'a'; 5000];
        lk2[4999] = b'b';
        let mut lk3 = vec![b'a'; 5000];
        lk3[2500] = 0;
        let mut stn = db.prepare("INSERT INTO lng VALUES(?1, ?2)")?;
        let insn = 'try_5: {
            match stn.bind(1, &OwnedVal::Text(lk1.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match stn.bind(2, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match stn.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match stn.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match stn.bind(1, &OwnedVal::Text(lk2.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match stn.bind(2, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match stn.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match stn.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match stn.bind(1, &OwnedVal::Text(lk1.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match stn.bind(2, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match stn.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match stn.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match stn.bind(1, &OwnedVal::Text(lk3.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            match stn.bind(2, &OwnedVal::Int(30)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match stn.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            match stn.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }
            Ok(())
        };
        checked_finish(stn, db)?;
        if let Err(e) = insn {
            return Err(e.into());
        }
        let rlng = db.query("SELECT length(k), sum(v) FROM lng GROUP BY k ORDER BY k")?;
        assert_eq!(rlng.rows.len() as u64, 3);
        assert!(matches!(&rlng.rows[0].vals[1], OwnedVal::Int(lv0) if *lv0 == 30));
        assert!(matches!(&rlng.rows[1].vals[1], OwnedVal::Int(lv1) if *lv1 == 15));
        assert!(matches!(&rlng.rows[2].vals[1], OwnedVal::Int(lv2) if *lv2 == 20));
        assert!(matches!(&rlng.rows[1].vals[0], OwnedVal::Int(ll1) if *ll1 == 5000));
        Ok(())
    }
}

pub fn gsx_owned_eq(a: &OwnedVal, b: &OwnedVal) -> bool {
    match a {
        OwnedVal::Null => matches!(b, OwnedVal::Null),
        OwnedVal::Int(x) => matches!(b, OwnedVal::Int(y) if *x == *y),
        OwnedVal::Real(x) => matches!(b, OwnedVal::Real(y) if (*x).to_bits() == (*y).to_bits()),
        OwnedVal::Text(x) => matches!(b, OwnedVal::Text(y) if x == y),
        OwnedVal::Blob(x) => matches!(b, OwnedVal::Blob(y) if x == y),
    }
}

pub fn gsx_rel_eq(a: &RowSet, b: &RowSet) -> bool {
    if a.rows.len() != b.rows.len() {
        return false;
    }
    for i in 0..a.rows.len() as u64 {
        let ra = &a.rows[i as usize].vals;
        let rb = &b.rows[i as usize].vals;
        if ra.len() != rb.len() {
            return false;
        }
        for j in 0..ra.len() as u64 {
            if !gsx_owned_eq(&ra[j as usize], &rb[j as usize]) {
                return false;
            }
        }
    }
    true
}

pub fn gsx_check_parity(db: &mut Database, sql: &str) -> Result<RowSet, Error> {
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 0;")?;
    let r0 = db.query(sql)?;
    let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
    let r1 = db.query(sql)?;
    assert!(gsx_rel_eq(&r0, &r1));
    Ok(r1)
}

#[test]
fn multi_col_and_text_group_scan_match_fast_paths_0_across_types_numeric_edge_cases_collations_and_schema()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Core composite types: TEXT+INT, INT+TEXT, TEXT+TEXT, INT+INT, BLOB+NULL.
        let _ = db.exec("CREATE TABLE mc(a INT PRIMARY KEY, k1 TEXT, k2 INT, k3 BLOB, v INT);")?;
        let _ = db.exec("INSERT INTO mc VALUES(1,'a',1,X'01',10),(2,'a',1,X'01',20),(3,'a',2,X'01',30),(4,'b',1,NULL,40),(5,'b',1,NULL,5),(6,NULL,NULL,NULL,7),(7,NULL,NULL,X'',9),(8,'',0,X'',11),(9,'',-9223372036854775808,X'ff',13),(10,'z',9223372036854775807,X'00',17);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, typeof(k1), typeof(k2), count(*), count(v), sum(v), avg(v), total(v) FROM mc GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k2, k1, typeof(k2), typeof(k1), count(*), sum(v) FROM mc GROUP BY k2, k1 ORDER BY k2, k1",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k1 AS k1b, count(*), sum(v) FROM mc GROUP BY k1, k1 ORDER BY k1",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k2, k2 + 0, count(*) FROM mc GROUP BY k2 ORDER BY k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k3, k1, typeof(k3), count(*), sum(v) FROM mc GROUP BY k3, k1 ORDER BY k3, k1",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, k3, count(*), sum(v) FROM mc GROUP BY k1, k2, k3 ORDER BY k1, k2, k3",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, count(*) FROM mc GROUP BY k1, k2 HAVING count(*) >= 2 ORDER BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, sum(v) FROM mc GROUP BY k1, k2 HAVING k1 IS NOT NULL AND k2 > 0 ORDER BY k1 DESC, k2 DESC LIMIT 3",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT DISTINCT k1, k2 FROM mc GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT DISTINCT count(*) FROM mc GROUP BY k1, k2 ORDER BY count(*)",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, count(DISTINCT v), group_concat(v) FROM mc GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, count(*) FILTER (WHERE v > 10), sum(v) FROM mc GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, count(*) FROM mc WHERE k2 = 1 AND v > 5 GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, count(*) FROM mc WHERE k1 = 'a' OR k2 = 0 GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT rowid, k1, count(*) FROM mc GROUP BY rowid, k1 ORDER BY rowid, k1",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT a, k2, count(*) FROM mc GROUP BY a, k2 ORDER BY a, k2",
        )?;
        // Single-col TEXT with HAVING (hits group_scan directly when fast_agg declines).
        let _ = gsx_check_parity(
            db,
            "SELECT k1, count(*), sum(v) FROM mc GROUP BY k1 HAVING count(*) > 1 ORDER BY k1",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, count(*) FROM mc GROUP BY k1 HAVING k1 IS NULL OR k1 = 'z' ORDER BY k1",
        )?;
        // Single-col INTEGER PRIMARY KEY, empty table, NULL-only groups.
        let _ = db.exec("CREATE TABLE pk(id INTEGER PRIMARY KEY, k TEXT, v INT); INSERT INTO pk VALUES(1,'x',10),(2,'y',20);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT id, k, count(*), sum(id) FROM pk GROUP BY id, k ORDER BY id, k",
        )?;
        let _ = db.exec("CREATE TABLE emp(k1 TEXT, k2 INT, v INT);")?;
        let remp = gsx_check_parity(db, "SELECT k1, k2, count(*) FROM emp GROUP BY k1, k2")?;
        assert_eq!(remp.rows.len() as u64, 0);
        let _ = db.exec("CREATE TABLE nonly(k1 TEXT, k2 INT, v INT); INSERT INTO nonly VALUES(NULL,NULL,1),(NULL,NULL,2);")?;
        let rno = gsx_check_parity(
            db,
            "SELECT k1, k2, count(*), sum(v) FROM nonly GROUP BY k1, k2",
        )?;
        assert!(
            rno.rows.len() == 1
                && matches!(rno.rows[0].vals[0], OwnedVal::Null)
                && matches!(rno.rows[0].vals[1], OwnedVal::Null)
        );
        // Lossless numeric edge cases: 1 vs 1.0, 1.0 vs 1, -0.0 vs 0, 0 vs -0.0, 1.5, '-0.0', '1', MIN/MAX.
        let _ = db.exec("CREATE TABLE num1(k1, k2 TEXT, v INT); INSERT INTO num1 VALUES(1,'a',1),(1.0,'a',2),(1.0,'b',3),(1,'b',4),(-0.0,'c',5),(0,'c',6),(0,'d',7),(-0.0,'d',8),(1.5,'e',9),('-0.0','f',10),('1','g',11),(1,'g',12),(-9223372036854775808,'h',13),(9223372036854775807,'i',14);")?;
        let rnum = gsx_check_parity(
            db,
            "SELECT k2, typeof(k1), k1, count(*), sum(v) FROM num1 GROUP BY k2, k1 ORDER BY k2, k1",
        )?;
        assert_eq!(rnum.rows.len() as u64, 10);
        let _ = gsx_check_parity(
            db,
            "SELECT typeof(k1), k2, count(*) FROM num1 GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        // MIN/MAX excluded from multi-key key_only so later winning 1.0 swaps typeof(k1) to 'real'.
        let _ = db.exec("CREATE TABLE num_mm(k1, k2 TEXT, v INT); INSERT INTO num_mm VALUES(1,'a',1),(1.0,'a',9);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, typeof(k1), k2, max(v) FROM num_mm GROUP BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, typeof(k1), k2, min(v) FROM num_mm GROUP BY k1, k2",
        )?;
        // REAL-affinity column must always emit 'real' for stored integers.
        let _ = db.exec("CREATE TABLE rcol(k1 REAL, k2 TEXT, v INT, vr REAL); INSERT INTO rcol VALUES(1,'a',2,3),(1,'a',4,5),(2,'b',6,7),('txt','c',8,9),(NULL,'d',10,NULL);")?;
        let rrc = gsx_check_parity(
            db,
            "SELECT k1, typeof(k1), k2, sum(v), sum(vr), typeof(sum(vr)) FROM rcol GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        assert_eq!(rrc.rows.len() as u64, 4);
        assert!(
            matches!(rrc.rows[1].vals[0], OwnedVal::Real(_))
                && matches!(rrc.rows[1].vals[4], OwnedVal::Real(_))
        );
        // TEXT stored inside INT-affinity column stays TEXT and does not merge with int.
        let _ = db.exec("CREATE TABLE iaff(k1 INT, k2 INT, v INT); INSERT INTO iaff VALUES('abc',1,10),('abc',1,20),(1,1,30),('1',2,40);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, typeof(k1), k2, typeof(k2), sum(v) FROM iaff GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        // Collation edge cases: NOCASE, RTRIM, mixed.
        let _ = db.exec("CREATE TABLE col_nc(k1 TEXT COLLATE NOCASE, k2 TEXT COLLATE BINARY, k3 TEXT COLLATE RTRIM, v INT);")?;
        let _ = db.exec("INSERT INTO col_nc VALUES('Ab','x','a  ',1),('ab','x','a',2),('AB','X','a ',3),('cd','y','b',4),('CD','y','b  ',5);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, sum(v) FROM col_nc GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k3, length(k3), k2, sum(v) FROM col_nc GROUP BY k3, k2 ORDER BY k3, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, sum(v) FROM col_nc GROUP BY k1 HAVING count(*) > 0 ORDER BY k1",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k3, length(k3), sum(v) FROM col_nc GROUP BY k3 HAVING count(*) > 0 ORDER BY k3",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k2, k1, sum(v) FROM col_nc GROUP BY k2 COLLATE NOCASE, k1 ORDER BY k2 COLLATE NOCASE, k1",
        )?;
        // 8-column (eligible) and 9-column (bails to generic / KEY_ONLY_NO).
        let _ = db.exec("CREATE TABLE c9(a INT, b INT, c INT, d INT, e INT, f INT, g INT, h INT, i INT, v INT);")?;
        let _ = db.exec("INSERT INTO c9 VALUES(1,2,3,4,5,6,7,8,9,10),(1,2,3,4,5,6,7,8,9,20),(1,2,3,4,5,6,7,8,0,30);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT a,b,c,d,e,f,g,h, sum(v) FROM c9 GROUP BY a,b,c,d,e,f,g,h ORDER BY a,b,c,d,e,f,g,h",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT a,b,c,d,e,f,g,h,i, sum(v) FROM c9 GROUP BY a,b,c,d,e,f,g,h,i ORDER BY a,b,c,d,e,f,g,h,i",
        )?;
        // SUM overflow error parity & mixed int+real precision parity.
        let _ = db.exec("CREATE TABLE ov2(k1 TEXT, k2 INT, v); INSERT INTO ov2 VALUES('a',1,9223372036854775807),('a',1,1),('b',2,10);")?;
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 0;")?;
        assert!(matches!(
            db.query("SELECT k1, k2, sum(v) FROM ov2 GROUP BY k1, k2"),
            Err(Error::IntegerOverflow)
        ));
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
        assert!(matches!(
            db.query("SELECT k1, k2, sum(v) FROM ov2 GROUP BY k1, k2"),
            Err(Error::IntegerOverflow)
        ));
        let _ = db.exec("CREATE TABLE mix(k1 TEXT, k2 INT, v); INSERT INTO mix VALUES('a',1,10000000000000000),('a',1,0.5),('a',1,-10000000000000000),('b',2,'3'),('b',2,1.25);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, sum(v), avg(v), total(v) FROM mix GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        // ALTER TABLE ADD COLUMN ... DEFAULT (short records must bail cleanly to generic).
        let _ = db.exec("CREATE TABLE alt(k1 TEXT, v INT); INSERT INTO alt VALUES('a',1),('b',2); ALTER TABLE alt ADD COLUMN k2 INT DEFAULT 77; INSERT INTO alt VALUES('a',3,77),('a',4,88);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, count(*), sum(v) FROM alt GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        // Medium (100B) and large local (300B) keys exercise both stack-buffer and
        // `buckets.key` fallback paths in `emit_single_text_key` and `gs_build_key_fast`.
        let _ = db.exec("CREATE TABLE medrow(k1 TEXT, k2 INT, v INT);")?;
        let m100 = vec![b'm'; 100];
        let mut m100b = vec![b'm'; 100];
        m100b[99] = b'n';
        let m300 = vec![b'l'; 300];
        let mut m300b = vec![b'l'; 300];
        m300b[299] = b'z';
        let mut stm = db.prepare("INSERT INTO medrow VALUES(?1, ?2, ?3)")?;
        let insm = 'try_6: {
            match stm.bind(1, &OwnedVal::Text(m100.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(3, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match stm.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            match stm.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(1, &OwnedVal::Text(m100.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(3, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match stm.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            match stm.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(1, &OwnedVal::Text(m100b.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(3, &OwnedVal::Int(30)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match stm.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            match stm.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(1, &OwnedVal::Text(m300.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(3, &OwnedVal::Int(40)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match stm.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            match stm.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(1, &OwnedVal::Text(m300.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(3, &OwnedVal::Int(50)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match stm.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            match stm.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(1, &OwnedVal::Text(m300b.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            match stm.bind(3, &OwnedVal::Int(60)) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            assert!(
                (match stm.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                }) == StepResult::Done
            );
            match stm.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            }
            Ok(())
        };
        checked_finish(stm, db)?;
        if let Err(e) = insm {
            return Err(e.into());
        }
        let _ = gsx_check_parity(
            db,
            "SELECT k1, count(*), sum(v) FROM medrow GROUP BY k1 ORDER BY k1",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, count(*), sum(v) FROM medrow GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, count(*), sum(v) FROM medrow GROUP BY k1 HAVING count(*) >= 1 ORDER BY k1",
        )?;
        // Overflowed rows (bails cleanly to generic).
        let _ = db.exec("CREATE TABLE bigrow(k1 TEXT, k2 INT, v INT);")?;
        let big_s = vec![b'q'; 6000];
        let mut stb = db.prepare("INSERT INTO bigrow VALUES(?1, ?2, ?3)")?;
        let insb = 'try_7: {
            match stb.bind(1, &OwnedVal::Text(big_s.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match stb.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match stb.bind(3, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(
                (match stb.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            match stb.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match stb.bind(1, &OwnedVal::Text(big_s.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match stb.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match stb.bind(3, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(
                (match stb.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            match stb.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match stb.bind(1, &OwnedVal::Text(big_s.clone())) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match stb.bind(2, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            match stb.bind(3, &OwnedVal::Int(5)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            assert!(
                (match stb.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }) == StepResult::Done
            );
            match stb.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            }
            Ok(())
        };
        checked_finish(stb, db)?;
        if let Err(e) = insb {
            return Err(e.into());
        }
        let _ = gsx_check_parity(
            db,
            "SELECT length(k1), k2, count(*), sum(v) FROM bigrow GROUP BY k1, k2 ORDER BY k2",
        )?;
        // WITHOUT ROWID & generated stored/virtual columns.
        let _ = db.exec("CREATE TABLE wr(k1 TEXT, k2 INT, v INT, PRIMARY KEY(k1, k2)) WITHOUT ROWID; INSERT INTO wr VALUES('a',1,5),('b',2,6);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, k2, sum(v) FROM wr GROUP BY k1, k2 ORDER BY k1, k2",
        )?;
        let _ = db.exec("CREATE TABLE gen(k1 TEXT, k2 INT, gs INT GENERATED ALWAYS AS (k2 * 2) STORED, gv INT GENERATED ALWAYS AS (k2 + 1) VIRTUAL, v INT); INSERT INTO gen(k1,k2,v) VALUES('a',1,10),('a',1,20),('b',2,30);")?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, gs, sum(v) FROM gen GROUP BY k1, gs ORDER BY k1, gs",
        )?;
        let _ = gsx_check_parity(
            db,
            "SELECT k1, gv, sum(v) FROM gen GROUP BY k1, gv ORDER BY k1, gv",
        )?;
        Ok(())
    }
}

#[test]
fn multi_col_key_only_multi_executes_via_group_collect_and_emit_group_skips_samples_and_validates_corruption()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE t(k1 TEXT, k2 INT, v INT); INSERT INTO t VALUES('alpha',1,10),('alpha',1,20),('beta',2,30),(NULL,-5,40);",
        )?;
        let _ = write_test_script(
            "CREATE TABLE tm(k1 TEXT, k2, v INT); INSERT INTO tm VALUES('alpha',1,10),('beta',1.0,20),('beta',1,30);",
        )?;
        let _ = write_test_script(
            "CREATE TABLE tnc(k1 TEXT COLLATE NOCASE, k2 INT, v INT); INSERT INTO tnc VALUES('Ab',1,10),('ab',1,20);",
        )?;
        let p = Pager::open("/db")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let s = load_schema(p)?;
        let Some(ti) = s.table_index("t") else {
            return Err(Error::NotFound.into());
        };
        let Some(tmi) = s.table_index("tm") else {
            return Err(Error::NotFound.into());
        };
        let Some(tnci) = s.table_index("tnc") else {
            return Err(Error::NotFound.into());
        };
        let tt = TableRef {
            cols: &s.tables[ti as usize].cols,
            rowid_alias: None,
            root: s.tables[ti as usize].root,
            without_rowid: false,
            generated: None,
        };
        let ttm = TableRef {
            cols: &s.tables[tmi as usize].cols,
            rowid_alias: None,
            root: s.tables[tmi as usize].root,
            without_rowid: false,
            generated: None,
        };
        let ttnc = TableRef {
            cols: &s.tables[tnci as usize].cols,
            rowid_alias: None,
            root: s.tables[tnci as usize].root,
            without_rowid: false,
            generated: None,
        };
        // Direct group_collect executes KEY_ONLY_MULTI with zero samples retained.
        let q = t5_bound_query("SELECT k1, k2, count(*), sum(v) FROM t GROUP BY k1, k2", tt)?;
        let Some(plan) = gs_plan(&q, tt) else {
            return Err(Error::Corrupt.into());
        };
        assert!(plan.n_groups == 2 && !plan.use_hits);
        let Some(bc) = group_collect(p, &q, tt, &plan)? else {
            return Err(Error::Corrupt.into());
        };
        assert_eq!(bc.key_only, KEY_ONLY_MULTI);
        assert_eq!(bc.groups.len() as u64, 3);
        assert!(
            bc.sample_bytes.is_empty() && bc.sample_types.is_empty() && bc.sample_offs.is_empty()
        );
        for g in bc.groups.iter() {
            assert!(!g.sampled && !g.missing);
        }
        // Mixed group: exact group skips sample; Val.Real(1.0) group saves sample.
        let qm = t5_bound_query(
            "SELECT k1, k2, count(*), sum(v) FROM tm GROUP BY k1, k2",
            ttm,
        )?;
        let Some(pm) = gs_plan(&qm, ttm) else {
            return Err(Error::Corrupt.into());
        };
        let Some(mut bm) = group_collect(p, &qm, ttm, &pm)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(bm.key_only == KEY_ONLY_MULTI && bm.groups.len() == 2);
        assert!(!bm.groups[0].sampled && bm.groups[1].sampled && !bm.sample_bytes.is_empty());
        let mut rm = Results {
            rows: Vec::new(),
            distinct: SecureMap::with_key(default_hash_key()),
            cap: topk_cap(&qm),
            win: WinBuf {
                hash_key: default_hash_key(),
                rows: Vec::new(),
                bytes: Bytes::new(),
                types: Vec::new(),
                offs: Vec::new(),
                vals: Vec::new(),
                aggs: Vec::new(),
                retained: 0,
                peak: 0,
            },
            row_errs: Vec::new(),
            poison_errs: Vec::new(),
            retained: 0,
            skipped: 0,
            peak: 0,
            key_buf: Bytes::new(),
            alias_ready: 0,
            alias_all: false,
            order_aliases: Vec::new(),
            order_colls: Vec::new(),
            col_mult: Vec::new(),
        };
        finish_groups(&qm, ttm, &mut bm, &mut rm)?;
        assert_eq!(rm.rows.len() as u64, 2);
        assert!(matches!(&rm.rows[0].vals[1], OwnedVal::Int(i0) if *i0 == 1));
        assert!(matches!(&rm.rows[1].vals[1], OwnedVal::Real(r1) if *r1 == 1.0));
        // NOCASE composite rejects KEY_ONLY_MULTI and saves samples for first-seen case.
        let qnc = t5_bound_query("SELECT k1, k2, sum(v) FROM tnc GROUP BY k1, k2", ttnc)?;
        let Some(pnc) = gs_plan(&qnc, ttnc) else {
            return Err(Error::Corrupt.into());
        };
        let Some(bnc) = group_collect(p, &qnc, ttnc, &pnc)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(
            bnc.key_only == KEY_ONLY_NO
                && bnc.groups.len() == 1
                && bnc.groups[0].sampled
                && !bnc.sample_bytes.is_empty()
        );
        // Single-col TEXT via group_scan keeps KEY_ONLY_YES with zero samples.
        let qs = t5_bound_query(
            "SELECT k1, count(*) FROM t GROUP BY k1 HAVING count(*) > 0",
            tt,
        )?;
        let Some(ps) = gs_plan(&qs, tt) else {
            return Err(Error::Corrupt.into());
        };
        let Some(bs) = group_collect(p, &qs, tt, &ps)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(bs.key_only == KEY_ONLY_YES && bs.sample_bytes.is_empty());
        for g in bs.groups.iter() {
            assert!(!g.sampled);
        }
        // Single-col INT via emit_group keeps KEY_ONLY_NO (unchanged retained semantics).
        let qi = t5_bound_query("SELECT k2, count(*) FROM t GROUP BY k2", tt)?;
        let mut bi = new_buckets();
        init_key_only(&qi, tt, &mut bi);
        assert_eq!(bi.key_only, KEY_ONLY_NO);
        // MIN/MAX excludes KEY_ONLY_MULTI.
        let qmm = t5_bound_query("SELECT k1, k2, max(v) FROM t GROUP BY k1, k2", tt)?;
        let mut bmm = new_buckets();
        init_key_only(&qmm, tt, &mut bmm);
        assert_eq!(bmm.key_only, KEY_ONLY_NO);
        assert!(matches!(gs_plan(&qmm, tt), None));
        // Unary call in GROUP BY or agg arg is declined by gs_plan.
        let qu1 = t5_bound_query("SELECT abs(k2), count(*) FROM t GROUP BY abs(k2)", tt)?;
        assert!(matches!(gs_plan(&qu1, tt), None));
        let qu2 = t5_bound_query("SELECT k1, sum(abs(v)) FROM t GROUP BY k1", tt)?;
        assert!(matches!(gs_plan(&qu2, tt), None));
        let qu3 = t5_bound_query("SELECT length(k1), count(*) FROM t GROUP BY length(k1)", tt)?;
        assert!(matches!(gs_plan(&qu3, tt), None));
        // Corrupt multi-key entry fails closed in finish_groups.
        let mut bbad = new_buckets();
        let mut rbad = Results {
            rows: Vec::new(),
            distinct: SecureMap::with_key(default_hash_key()),
            cap: topk_cap(&q),
            win: WinBuf {
                hash_key: default_hash_key(),
                rows: Vec::new(),
                bytes: Bytes::new(),
                types: Vec::new(),
                offs: Vec::new(),
                vals: Vec::new(),
                aggs: Vec::new(),
                retained: 0,
                peak: 0,
            },
            row_errs: Vec::new(),
            poison_errs: Vec::new(),
            retained: 0,
            skipped: 0,
            peak: 0,
            key_buf: Bytes::new(),
            alias_ready: 0,
            alias_all: false,
            order_aliases: Vec::new(),
            order_colls: Vec::new(),
            col_mult: Vec::new(),
        };
        bbad.key_only = KEY_ONLY_MULTI;
        bbad.key_cols = [0, 1, 0, 0, 0, 0, 0, 0];
        bbad.key_col_count = 2;
        bbad.key.push(KEY_INT);
        bbad.key.push(0); // truncated
        let _ = group_for_key(&q, &mut bbad)?;
        bbad.groups[0].missing = false;
        assert!(matches!(
            finish_groups(&q, tt, &mut bbad, &mut rbad),
            Err(Error::Corrupt)
        ));
        // Unknown tag and length overflow also rejected by valid_multi_key.
        assert!(!valid_multi_key(b"\x09", 0, 1, 1));
        assert!(!valid_multi_key(
            b"\x03\xff\x00\x00\x00\x00\x00\x00\x00abc",
            0,
            12,
            1
        ));
        assert!(!valid_multi_key(b"\x00", 0, 1, 2));
        assert!(!valid_multi_key(b"\x00\x00\x00", 0, 3, 2));
        assert!(valid_multi_key(b"\x00\x00", 0, 2, 2));
        // MAX_RETAINED exhaustion on buckets.key fails closed in group_index_exact.
        let mut bret = new_buckets();
        // Direct emit_group exercises KEY_ONLY_MULTI with zero samples on exact rows
        // and falls back to save_sample only on the group containing Val.Real.
        let rret_rows: &[(Val, Val, Val)] = &[
            (Val::Text { off: 0, len: 2 }, Val::Int(1), Val::Int(2)),
            (Val::Text { off: 0, len: 2 }, Val::Real(1.0), Val::Int(3)),
            (Val::Text { off: 0, len: 5 }, Val::Real(2.0), Val::Int(4)),
            (Val::Text { off: 0, len: 5 }, Val::Int(2), Val::Int(5)),
        ];
        let (mut b_emit, mut r_emit) = t5_emit_mem(
            "SELECT k1, k2, sum(v) FROM tm GROUP BY k1, k2",
            ttm,
            rret_rows,
        )?;
        assert!(b_emit.key_only == KEY_ONLY_MULTI && b_emit.groups.len() == 2);
        assert!(
            !b_emit.groups[0].sampled
                && b_emit.groups[1].sampled
                && b_emit.sample_bytes.len() == 512
        );
        let qme = t5_bound_query("SELECT k1, k2, sum(v) FROM tm GROUP BY k1, k2", ttm)?;
        finish_groups(&qme, ttm, &mut b_emit, &mut r_emit)?;
        assert_eq!(r_emit.rows.len() as u64, 2);
        assert!(matches!(&r_emit.rows[0].vals[1], OwnedVal::Int(ei0) if *ei0 == 1));
        assert!(matches!(&r_emit.rows[1].vals[1], OwnedVal::Real(er1) if *er1 == 2.0));
        bret.retained = MAX_RETAINED - 1;
        bret.key.push(KEY_NULL);
        assert!(matches!(
            group_for_key(&q, &mut bret),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(bret.groups.len() as u64, 0);
        Ok(())
    }
}

#[test]
fn key_only_multi_charges_key_arena_backing_capacity_and_enforces_max_retained() -> TestResult {
    // Slab class rounding matches std.bytes.Bytes.with_capacity across boundaries.
    let probes: [u64; 23] = [
        0, 1, 24, 25, 56, 57, 64, 65, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048, 3072,
        4096, 4097, 5120, 8192,
    ];
    for &n in probes.iter() {
        let c = arena_slab_cap(n);
        assert!(c >= n);
        let b = Bytes::with_capacity(c as usize);
        assert_eq!(b.capacity() as u64, c);
    }
    assert!(
        arena_slab_cap(64) == 64 && arena_slab_cap(4096) == 4096 && arena_slab_cap(4097) == 4097
    );
    {
        let cols: [ColSpec; 2] = [
            ColSpec {
                name: "a".into(),
                decl: "BLOB".into(),
                affinity: Affinity::Blob,
                coll: Collation::Binary,
                pk: false,
                integer_pk: false,
                slot: 0,
                dflt: Dflt::None,
                generated_virtual: false,
                has_coll: true,
                source: 0,
                visibility: Visibility::Visible,
                not_null: false,
                dflt_text: None,
                generated: false,
                generated_expr: Str::new(),
                autoincrement: false,
                is_json_tvf_val: false,
            },
            ColSpec {
                name: "b".into(),
                decl: "INTEGER".into(),
                affinity: Affinity::Integer,
                coll: Collation::Binary,
                pk: false,
                integer_pk: false,
                slot: 1,
                dflt: Dflt::None,
                generated_virtual: false,
                has_coll: true,
                source: 0,
                visibility: Visibility::Visible,
                not_null: false,
                dflt_text: None,
                generated: false,
                generated_expr: Str::new(),
                autoincrement: false,
                is_json_tvf_val: false,
            },
        ];
        let tt = TableRef {
            cols: &cols,
            rowid_alias: None,
            root: 0,
            without_rowid: false,
            generated: None,
        };
        let q = t5_bound_query("SELECT b, count(*) FROM t GROUP BY a, b ORDER BY b", tt)?;
        let fixed: u64 = 448;
        // Corrupt state (retained < key_arena.cap()) fails closed without mutation.
        let k10a: [u8; 10] = [KEY_NULL, KEY_INT, 0, 0, 0, 0, 0, 0, 0, 1];
        let k10b: [u8; 10] = [KEY_NULL, KEY_INT, 0, 0, 0, 0, 0, 0, 0, 2];
        let mut bc = new_buckets();
        init_key_only(&q, tt, &mut bc);
        assert_eq!(bc.key_only, KEY_ONLY_MULTI);
        assert_eq!(group_for_key_slice(&q, &k10a, &mut bc)?, 0);
        assert!(bc.index.key_arena.capacity() == 64 && bc.retained == fixed + 64);
        bc.retained = 63;
        assert!(matches!(
            group_for_key_slice(&q, &k10b, &mut bc),
            Err(Error::Corrupt)
        ));
        assert!(bc.groups.len() == 1 && bc.retained == 63 && bc.index.key_arena.capacity() == 64);
        // Exact smallest slab boundary (23 fails, 24 succeeds with retained == MAX_RETAINED).
        let mut bs = new_buckets();
        init_key_only(&q, tt, &mut bs);
        bs.retained = MAX_RETAINED - (fixed + 23);
        assert!(matches!(
            group_for_key_slice(&q, &k10a, &mut bs),
            Err(Error::ResourceLimit)
        ));
        assert!(
            bs.groups.is_empty()
                && bs.index.key_arena.capacity() == 0
                && bs.retained == MAX_RETAINED - (fixed + 23)
        );
        bs.retained = MAX_RETAINED - (fixed + 24);
        assert_eq!(group_for_key_slice(&q, &k10a, &mut bs)?, 0);
        assert!(bs.index.key_arena.capacity() == 24 && bs.retained == MAX_RETAINED);
        assert_eq!(group_for_key_slice(&q, &k10a, &mut bs)?, 0);
        assert_eq!(bs.retained, MAX_RETAINED);
        assert!(matches!(
            group_for_key_slice(&q, &k10b, &mut bs),
            Err(Error::ResourceLimit)
        ));
        assert!(bs.groups.len() == 1 && bs.retained == MAX_RETAINED);
        // Exact cached-to-uncached boundary (4096 -> 4097).
        let mut bu = new_buckets();
        init_key_only(&q, tt, &mut bu);
        bu.retained = MAX_RETAINED - (fixed * 2 + 4097);
        let k4096 = vec![0x5a; 4096];
        assert_eq!(group_for_key_slice(&q, &k4096, &mut bu)?, 0);
        assert!(bu.index.key_arena.capacity() == 4096 && bu.index.key_arena.len() == 4096);
        let k2: [u8; 2] = [KEY_NULL, KEY_NULL];
        assert!(matches!(
            group_for_key_slice(&q, &k2, &mut bu),
            Err(Error::ResourceLimit)
        ));
        assert!(bu.groups.len() == 1 && bu.index.key_arena.capacity() == 4096);
        let k1: [u8; 1] = [KEY_NULL];
        assert_eq!(group_for_key_slice(&q, &k1, &mut bu)?, 1);
        assert!(bu.index.key_arena.capacity() == 4097 && bu.retained == MAX_RETAINED);
        // Non-multi paths preserve exact logical-length charging.
        let q1 = t5_bound_query("SELECT b, count(*) FROM t GROUP BY b", tt)?;
        let mut bn = new_buckets();
        init_key_only(&q1, tt, &mut bn);
        assert_eq!(bn.key_only, KEY_ONLY_NO);
        let k9: [u8; 9] = [KEY_INT, 0, 0, 0, 0, 0, 0, 0, 1];
        assert_eq!(group_for_key_slice(&q1, &k9, &mut bn)?, 0);
        assert_eq!(bn.retained, fixed + 9);
        // Direct 5,120-byte keys up to MAX_RETAINED stay bounded across 64 MiB and 80 MiB.
        let mut bm = new_buckets();
        init_key_only(&q, tt, &mut bm);
        let z5102 = vec![0; 5102];
        let mut saw_over_64m = false;
        let mut saw_over_80m = false;
        let mut hit_limit = false;
        let mut i: u64 = 0;
        while i < 30000 {
            bm.key.clear();
            push_key_bytes(KEY_BLOB, &z5102, &mut bm.key);
            push_key_int(i as i64, &mut bm.key);
            let prev_g = bm.groups.len() as u64;
            let prev_len = bm.index.key_arena.len() as u64;
            let prev_cap = bm.index.key_arena.capacity() as u64;
            let prev_ret = bm.retained;
            let ins_res = group_for_key(&q, &mut bm);
            match ins_res {
                Ok(gid) => {
                    assert_eq!(gid, i);
                    let cap = bm.index.key_arena.capacity() as u64;
                    let len = bm.index.key_arena.len() as u64;
                    assert_eq!(len, (i + 1) * 5120);
                    assert!(len <= cap && cap <= bm.retained && bm.retained <= MAX_RETAINED);
                    if cap > 67_108_864 {
                        saw_over_64m = true;
                    }
                    if cap > 83_886_080 {
                        saw_over_80m = true;
                    }
                    if i == 16384 {
                        assert_eq!(cap, 105_381_664);
                        assert_eq!(bm.retained, 16385 * fixed + 105_381_664);
                    }
                }
                Err(Error::ResourceLimit) => {
                    assert!(
                        bm.groups.len() as u64 == prev_g
                            && bm.index.key_arena.len() as u64 == prev_len
                    );
                    assert!(
                        bm.index.key_arena.capacity() as u64 == prev_cap && bm.retained == prev_ret
                    );
                    assert_eq!(group_index_len(&bm.index), prev_g);
                    hit_limit = true;
                    break;
                }
                Err(e) => return Err(e.into()),
            }
            i += 1;
        }
        assert!(hit_limit && saw_over_64m && saw_over_80m && bm.groups.len() > 24000);
        // Existing keys still resolve without altering retained; both insert paths fail closed.
        let lim_ret = bm.retained;
        let lim_g = bm.groups.len() as u64;
        bm.key.clear();
        push_key_bytes(KEY_BLOB, &z5102, &mut bm.key);
        push_key_int(16384, &mut bm.key);
        assert!(group_for_key(&q, &mut bm)? == 16384 && bm.retained == lim_ret);
        let mut miss = Bytes::new();
        push_key_bytes(KEY_BLOB, &z5102, &mut miss);
        push_key_int(99999, &mut miss);
        assert!(matches!(
            group_for_key_slice(&q, &miss, &mut bm),
            Err(Error::ResourceLimit)
        ));
        assert!(bm.groups.len() as u64 == lim_g && bm.retained == lim_ret);
        bm.key.clear();
        bm.key.extend_from_slice(&miss);
        assert!(matches!(
            group_for_key(&q, &mut bm),
            Err(Error::ResourceLimit)
        ));
        assert!(bm.groups.len() as u64 == lim_g && bm.retained == lim_ret);
        Ok(())
    }
}

#[test]
fn key_only_multi_8_kib_counterexample_and_add_agg_near_max_retained_match_fast_paths_0()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Exact R1b counterexample: 16,385 distinct (zeroblob(5102), integer) groups on 8 KiB pages.
        {
            let db = Database::open_rw("/r2_8k.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ =
                db.exec("PRAGMA page_size = 8192; CREATE TABLE t(a BLOB, b INTEGER); BEGIN;")?;
            let mut st = db.prepare("INSERT INTO t VALUES(zeroblob(5102), ?1)")?;
            let ins = 'try_8: {
                for r in 0..16385u64 {
                    match st.bind(1, &OwnedVal::Int(r as i64)) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    assert!(
                        (match st.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        }) == StepResult::Done
                    );
                    match st.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(st, db)?;
            if let Err(e) = ins {
                return Err(e.into());
            }
            let _ = db.exec("COMMIT;")?;
        }
        {
            let p = Pager::open("/r2_8k.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("t") else {
                return Err(Error::NotFound.into());
            };
            let tt = TableRef {
                cols: &s.tables[ti as usize].cols,
                rowid_alias: None,
                root: s.tables[ti as usize].root,
                without_rowid: false,
                generated: None,
            };
            let q = t5_bound_query("SELECT b, count(*) FROM t GROUP BY a, b ORDER BY b", tt)?;
            let Some(plan) = gs_plan(&q, tt) else {
                return Err(Error::Corrupt.into());
            };
            let Some(bc) = group_collect(p, &q, tt, &plan)? else {
                return Err(Error::Corrupt.into());
            };
            assert!(
                bc.key_only == KEY_ONLY_MULTI
                    && bc.groups.len() == 16385
                    && bc.sample_bytes.is_empty()
            );
            assert_eq!(bc.index.key_arena.len() as u64, 16385 * 5120);
            assert!(
                bc.index.key_arena.capacity() == 105_381_664
                    && (bc.index.key_arena.capacity() as u64) <= MAX_RETAINED
            );
            assert!(bc.retained == 16385 * 448 + 105_381_664 && bc.retained <= MAX_RETAINED);
        }
        {
            let db = Database::open("/r2_8k.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let rs = gsx_check_parity(db, "SELECT b, count(*) FROM t GROUP BY a, b ORDER BY b")?;
            assert_eq!(rs.rows.len() as u64, 16385);
            assert!(matches!(&rs.rows[0].vals[0], OwnedVal::Int(b0) if *b0 == 0));
            assert!(matches!(&rs.rows[16384].vals[0], OwnedVal::Int(b1) if *b1 == 16384));
        }
    }
    {
        let _fs = MemRoot::new();

        // KEY_ONLY_MULTI + add_agg (GROUP_CONCAT and COUNT DISTINCT) near MAX_RETAINED with
        // abs(-9223372036854775808): 1,025 x 61,440B local keys double key_arena.cap() from
        // 62,914,560 to 125,829,120 B, leaving ~7.56 MiB headroom (vs ~70.8 MiB logical).
        {
            let db = Database::open_rw("/r2_64k.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            let _ = db.exec("PRAGMA page_size = 65536; CREATE TABLE ta(id INT, a BLOB, b INTEGER, s TEXT); BEGIN;")?;
            let mut st1 = db.prepare("INSERT INTO ta VALUES(?1, zeroblob(61422), ?2, NULL)")?;
            let ins1 = 'try_9: {
                for r in 0..1025u64 {
                    let bv: i64 = if r == 0 {
                        -9223372036854775808
                    } else {
                        r as i64
                    };
                    match st1.bind(1, &OwnedVal::Int((r + 1) as i64)) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    match st1.bind(2, &OwnedVal::Int(bv)) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    assert!(
                        (match st1.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_9 Err(e),
                        }) == StepResult::Done
                    );
                    match st1.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(st1, db)?;
            if let Err(e) = ins1 {
                return Err(e.into());
            }
            let mut st2 = db.prepare("INSERT INTO ta VALUES(?1, X'', 1025, ?2)")?;
            let ins2 = 'try_10: {
                for r in 0..200u64 {
                    let mut sv = vec![b'x'; 60000];
                    sv[0] = (65 + (r / 26)) as u8;
                    sv[1] = (65 + (r % 26)) as u8;
                    match st2.bind(1, &OwnedVal::Int((1026 + r) as i64)) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    match st2.bind(2, &OwnedVal::Text(sv)) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    assert!(
                        (match st2.step(db) {
                            Ok(v) => v,
                            Err(e) => break 'try_10 Err(e),
                        }) == StepResult::Done
                    );
                    match st2.reset(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                }
                Ok(())
            };
            checked_finish(st2, db)?;
            if let Err(e) = ins2 {
                return Err(e.into());
            }
            let _ = db.exec("COMMIT;")?;
        }
        {
            let p = Pager::open("/r2_64k.db")?;
            let mut p_scope = Scoped::new(p, Pager::close);
            let p = &mut *p_scope;
            let s = load_schema(p)?;
            let Some(ti) = s.table_index("ta") else {
                return Err(Error::NotFound.into());
            };
            let tt = TableRef {
                cols: &s.tables[ti as usize].cols,
                rowid_alias: None,
                root: s.tables[ti as usize].root,
                without_rowid: false,
                generated: None,
            };
            let q = t5_bound_query(
                "SELECT b, count(DISTINCT s) FROM ta WHERE id <= 1125 GROUP BY a, b ORDER BY b",
                tt,
            )?;
            let Some(plan) = gs_plan(&q, tt) else {
                return Err(Error::Corrupt.into());
            };
            let Some(bc) = group_collect(p, &q, tt, &plan)? else {
                return Err(Error::Corrupt.into());
            };
            assert!(bc.key_only == KEY_ONLY_MULTI && bc.index.key_arena.capacity() == 125_829_120);
            assert!(
                (bc.index.key_arena.capacity() as u64) <= bc.retained
                    && bc.retained <= MAX_RETAINED
            );
        }
        {
            let db = Database::open("/r2_64k.db")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            // Under budget (100 x 60 KB = 6.0 MB < 7.56 MB): succeeds, and abs(INT64_MIN) overflows identically.
            let _ = gsx_check_parity(
                db,
                "SELECT b, length(group_concat(s)) FROM ta WHERE id <= 1125 GROUP BY a, b ORDER BY b",
            )?;
            let _ = gsx_check_parity(
                db,
                "SELECT b, count(DISTINCT s) FROM ta WHERE id <= 1125 GROUP BY a, b ORDER BY b",
            )?;
            let modes: [Str; 2] = [
                Str::lit("PRAGMA bsqlite_fast_paths = 0;"),
                Str::lit("PRAGMA bsqlite_fast_paths = 1;"),
            ];
            for m in modes.iter() {
                let _ = db.exec(m)?;
                assert!(matches!(db.query("SELECT abs(b), length(group_concat(s)) FROM ta WHERE id <= 1125 GROUP BY a, b"), Err(Error::IntegerOverflow)));
                assert!(matches!(
                    db.query(
                        "SELECT abs(b), count(DISTINCT s) FROM ta WHERE id <= 1125 GROUP BY a, b"
                    ),
                    Err(Error::IntegerOverflow)
                ));
                // Over cap-adjusted budget (200 x 60 KB = 12.0 MB > 7.56 MB, still << 70.8 MB logical):
                // ResourceLimit fires before finish_groups' abs(INT64_MIN) overflow in both modes.
                assert!(matches!(
                    db.query("SELECT b, length(group_concat(s)) FROM ta GROUP BY a, b"),
                    Err(Error::ResourceLimit)
                ));
                assert!(matches!(
                    db.query("SELECT abs(b), length(group_concat(s)) FROM ta GROUP BY a, b"),
                    Err(Error::ResourceLimit)
                ));
                assert!(matches!(
                    db.query("SELECT b, count(DISTINCT s) FROM ta GROUP BY a, b"),
                    Err(Error::ResourceLimit)
                ));
                assert!(matches!(
                    db.query("SELECT abs(b), count(DISTINCT s) FROM ta GROUP BY a, b"),
                    Err(Error::ResourceLimit)
                ));
            }
            Ok(())
        }
    }
}

pub fn gs_set_byte(b: &mut Bytes, i: u64, v: u8) {
    let s = &mut b[..];
    s[i as usize] = v;
}

#[test]
fn bytes_cmp_matches_byte_wise_ordering_across_lengths_and_unsigned_bytes() -> TestResult {
    assert!(matches!(bytes_cmp(b"", b""), Ordering::Equal));
    assert!(matches!(bytes_cmp(b"", b"a"), Ordering::Less));
    assert!(matches!(bytes_cmp(b"a", b""), Ordering::Greater));
    // Unsigned byte order (0x80 > 0x7f, 0xff > 0x00).
    assert!(matches!(bytes_cmp(&[0x7f], &[0x80]), Ordering::Less));
    assert!(matches!(bytes_cmp(&[0xff], &[0x00]), Ordering::Greater));
    let lens: [u64; 9] = [1, 7, 8, 9, 16, 31, 32, 33, 128];
    for &n in lens.iter() {
        let mut a = Bytes::with_capacity(n as usize);
        let mut b = Bytes::with_capacity(n as usize);
        for k in 0u64..n {
            let v = (66 + (k % 24)) as u8;
            a.push(v);
            b.push(v);
        }
        assert!(matches!(bytes_cmp(&a, &b), Ordering::Equal));
        let last_v = (&a)[(n - 1) as usize];
        gs_set_byte(&mut b, n - 1, last_v + 1);
        assert!(matches!(bytes_cmp(&a, &b), Ordering::Less));
        assert!(matches!(bytes_cmp(&b, &a), Ordering::Greater));
        gs_set_byte(&mut b, n - 1, last_v);
        let first_v = (&a)[0];
        gs_set_byte(&mut b, 0, first_v - 1);
        assert!(matches!(bytes_cmp(&a, &b), Ordering::Greater));
        assert!(matches!(
            bytes_cmp(&(&a)[..(n - 1) as usize], &a),
            Ordering::Less
        ));
    }
    // End-to-end UPSERT / ON CONFLICT equality on TEXT & BLOB of equal and differing lengths.
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE u81t(k TEXT PRIMARY KEY, v INT); CREATE TABLE u81b(k BLOB PRIMARY KEY, v INT)",
        )?;
        let _ = write_test_script(
            "INSERT INTO u81t VALUES('0123456789012345678901234567890123456789', 1),('0123456789012345678901234567890123456789x', 2)",
        )?;
        let _ = write_test_script(
            "INSERT INTO u81t VALUES('0123456789012345678901234567890123456789', 9) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
        )?;
        assert_eq!(
            &*write_test_script("SELECT v FROM u81t ORDER BY length(k)")?,
            "9\n2\n"
        );
        let _ = write_test_script(
            "INSERT INTO u81t VALUES('0123456789012345678901234567890123456788', 5) ON CONFLICT(k) DO UPDATE SET v = 99",
        )?;
        assert_eq!(
            &*write_test_script(
                "SELECT v FROM u81t WHERE k = '0123456789012345678901234567890123456788'"
            )?,
            "5\n"
        );
        let _ = write_test_script(
            "INSERT INTO u81b VALUES(x'0102030405060708090A0B0C0D0E0F1011', 3),(x'0102', 4)",
        )?;
        let _ = write_test_script(
            "INSERT INTO u81b VALUES(x'0102030405060708090A0B0C0D0E0F1011', 7) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
        )?;
        assert_eq!(
            &*write_test_script("SELECT v FROM u81b ORDER BY length(k)")?,
            "4\n7\n"
        );
        Ok(())
    }
}

#[test]
fn groupindex_keys_hashes_with_sipkey_across_distinct_keys_and_rehashes() -> TestResult {
    let key_a = SipKey::from_bytes([
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
        0x10,
    ]);
    let key_b = SipKey::from_bytes([
        0xf0, 0xe1, 0xd2, 0xc3, 0xb4, 0xa5, 0x96, 0x87, 0x78, 0x69, 0x5a, 0x4b, 0x3c, 0x2d, 0x1e,
        0x0f,
    ]);
    let zero = default_hash_key();
    // Collect 32 distinct 24-byte keys whose unkeyed wyhash(k, 0) lands in bucket 0 (mod 64).
    let mut colliding: Vec<Vec<u8>> = Vec::new();
    let mut scratch = Bytes::with_capacity(24);
    let mut cand: u64 = 0;
    while colliding.len() < 32 {
        scratch.clear();
        scratch.extend_from_slice(&cand.to_le_bytes());
        scratch.extend_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
        scratch.extend_from_slice(&0x99aa_bbcc_ddee_ff00u64.to_le_bytes());
        if (wyhash(&scratch, 0) & 63) == 0 {
            let mut owned = Bytes::with_capacity(24);
            owned.extend_from_slice(&scratch);
            colliding.push(owned);
        }
        cand += 1;
    }
    let mut seen_a: u64 = 0;
    let mut seen_b: u64 = 0;
    let mut differ_ab: u64 = 0;
    let mut differ_az: u64 = 0;
    for i in 0u64..colliding.len() as u64 {
        let kv = &colliding[i as usize];
        assert!(kv.len() == 24 && (wyhash(kv, 0) & 63) == 0);
        let ha = group_key_hash_with(key_a, kv);
        let hb = group_key_hash_with(key_b, kv);
        let hz = group_key_hash_with(zero, kv);
        assert!(ha == group_key_hash_with(key_a, kv) && hz == group_key_hash(kv));
        seen_a |= 1 << (ha & 63);
        seen_b |= 1 << (hb & 63);
        if ha != hb {
            differ_ab += 1;
        }
        if ha != hz {
            differ_az += 1;
        }
    }
    assert!(seen_a.count_ones() as u64 >= 8);
    assert!(seen_b.count_ones() as u64 >= 8);
    assert!(differ_ab >= 30 && differ_az >= 30);
    // Insert 200 distinct 24-byte keys into a keyed GroupIndex, forcing multiple rehashes.
    let mut buckets_a = new_buckets_with_key(key_a);
    let mut buckets_b = new_buckets_with_key(key_b);
    let mut keys: Vec<Vec<u8>> = Vec::new();
    for i in 0u64..200 {
        let mut b = Bytes::with_capacity(24);
        b.extend_from_slice(&i.to_le_bytes());
        b.extend_from_slice(&0xdead_beef_cafe_babeu64.to_le_bytes());
        b.extend_from_slice(&0x0123_4567_89ab_cdefu64.to_le_bytes());
        let kv = b;
        let ha = group_key_hash_with(buckets_a.index.hash_key, &kv);
        let (fa, sa) = group_index_probe(
            &buckets_a.index.slots,
            &buckets_a.index.key_arena,
            &buckets_a.index.key_offs,
            &kv,
            ha,
        );
        assert!(!fa);
        assert_eq!(
            group_index_insert_hashed(&mut buckets_a.index, &kv, ha, sa),
            i
        );
        let hb = group_key_hash_with(buckets_b.index.hash_key, &kv);
        let (fb, sb) = group_index_probe(
            &buckets_b.index.slots,
            &buckets_b.index.key_arena,
            &buckets_b.index.key_offs,
            &kv,
            hb,
        );
        assert!(!fb);
        assert_eq!(
            group_index_insert_hashed(&mut buckets_b.index, &kv, hb, sb),
            i
        );
        keys.push(kv);
    }
    assert!(buckets_a.index.slots.len() == 512 && group_index_len(&buckets_a.index) == 200);
    let mut slot_diffs: u64 = 0;
    for s in 0u64..buckets_a.index.slots.len() as u64 {
        if buckets_a.index.slots[s as usize] != buckets_b.index.slots[s as usize] {
            slot_diffs += 1;
        }
    }
    assert!(slot_diffs > 0);
    for i in 0u64..200 {
        let kv = &keys[i as usize];
        let ha = group_key_hash_with(key_a, kv);
        let (fa, ga) = group_index_probe(
            &buckets_a.index.slots,
            &buckets_a.index.key_arena,
            &buckets_a.index.key_offs,
            kv,
            ha,
        );
        assert!(fa && ga == i);
    }
    let miss_h = group_key_hash_with(key_a, b"absent-24-byte-group-key");
    let (fm, _) = group_index_probe(
        &buckets_a.index.slots,
        &buckets_a.index.key_arena,
        &buckets_a.index.key_offs,
        b"absent-24-byte-group-key",
        miss_h,
    );
    assert!(!fm);
    Ok(())
}

#[test]
fn results_distinct_and_aggaux_seen_accept_distinct_non_zero_sipkeys() -> TestResult {
    let key_a = SipKey::from_bytes([
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        0x01,
    ]);
    let key_b = SipKey::from_bytes([
        0x02, 0x13, 0x24, 0x35, 0x46, 0x57, 0x68, 0x79, 0x8a, 0x9b, 0xac, 0xbd, 0xce, 0xdf, 0xe0,
        0xf1,
    ]);
    let q = parse_select("SELECT DISTINCT 1")?;
    let mut acc_a = accumulator_with_key(&q, false, key_a);
    let mut acc_b = accumulator_with_key(&q, false, key_b);
    let probe: &[u8] = b"p4a-distinct-seen-check";
    assert_eq!(
        acc_a.buckets.aux.hash_key.hash13(probe),
        key_a.hash13(probe)
    );
    assert_eq!(
        acc_a.results.win.hash_key.hash13(probe),
        key_a.hash13(probe)
    );
    assert_eq!(
        acc_b.buckets.aux.hash_key.hash13(probe),
        key_b.hash13(probe)
    );
    assert_eq!(
        acc_b.results.win.hash_key.hash13(probe),
        key_b.hash13(probe)
    );
    assert!(acc_a.buckets.aux.hash_key.hash13(probe) != acc_b.buckets.aux.hash_key.hash13(probe));
    let empty_buf = Buf {
        row: b"",
        lits: b"",
        agg: b"",
    };
    let mut st_a = AggState {
        count: 0,
        isum: 0,
        sum: 0.0,
        correction: 0.0,
        text_id: 0,
        seen_id: 0,
        best_id: 0,
        best_tag: 0,
        real: false,
        overflow: false,
    };
    let mut st_b = AggState {
        count: 0,
        isum: 0,
        sum: 0.0,
        correction: 0.0,
        text_id: 0,
        seen_id: 0,
        best_id: 0,
        best_tag: 0,
        real: false,
        overflow: false,
    };
    let mut ret_a: u64 = 0;
    let mut ret_b: u64 = 0;
    for i in 0u64..12 {
        let mut kb = Bytes::with_capacity(8);
        kb.extend_from_slice(&i.to_le_bytes());
        assert!(
            acc_a
                .results
                .distinct
                .index_of_slice_opt(&kb)
                .ok_or(NotFound {})
                .is_err()
        );
        acc_a.results.distinct.insert(own_bytes(&kb), 1);
        assert!(matches!(
            acc_a
                .results
                .distinct
                .index_of_slice_opt(&kb)
                .ok_or(NotFound {})
                .ok(),
            Some(_)
        ));
        assert!(matches!(
            acc_b.results.distinct.index_of_slice_opt(&kb),
            None
        ));
        acc_b.results.distinct.insert(own_bytes(&kb), 1);
        assert!(matches!(
            acc_b.results.distinct.index_of_slice_opt(&kb),
            Some(_)
        ));
        let v = Val::Int(i as i64);
        assert!(add_distinct(
            v,
            empty_buf,
            Collation::Binary,
            &mut st_a,
            &mut acc_a.buckets.aux,
            &mut ret_a
        )?);
        assert!(!add_distinct(
            v,
            empty_buf,
            Collation::Binary,
            &mut st_a,
            &mut acc_a.buckets.aux,
            &mut ret_a
        )?);
        assert!(add_distinct(
            v,
            empty_buf,
            Collation::Binary,
            &mut st_b,
            &mut acc_b.buckets.aux,
            &mut ret_b
        )?);
        assert!(!add_distinct(
            v,
            empty_buf,
            Collation::Binary,
            &mut st_b,
            &mut acc_b.buckets.aux,
            &mut ret_b
        )?);
    }
    assert!(acc_a.results.distinct.len() == 12 && acc_b.results.distinct.len() == 12);
    assert!(st_a.seen_id == 1 && st_b.seen_id == 1);
    assert!(acc_a.buckets.aux.seen[0].len() == 12 && acc_b.buckets.aux.seen[0].len() == 12);
    assert!(ret_a > 0 && ret_a == ret_b);
    {
        let _fs = MemRoot::new();

        let db_a = Database::open_memory_rw_with_key(key_a)?;
        let mut db_a_scope = Scoped::new(db_a, Database::close);
        let db_a = &mut *db_a_scope;
        let db_b = Database::open_memory_rw_with_key(key_b)?;
        let mut db_b_scope = Scoped::new(db_b, Database::close);
        let db_b = &mut *db_b_scope;
        let ddl = Str::lit(
            "CREATE TABLE d(g TEXT, v INT); INSERT INTO d VALUES ('x',1),('x',1),('x',2),('x',3),('x',4),('x',5),('x',6),('y',2),('y',2),('y',7);",
        );
        let _ = db_a.exec(&ddl)?;
        let _ = db_b.exec(&ddl)?;
        let qa = db_a.query("SELECT DISTINCT v FROM d ORDER BY v")?;
        let qb = db_b.query("SELECT DISTINCT v FROM d ORDER BY v")?;
        assert!(qa.rows.len() == 7 && qb.rows.len() == 7);
        assert!(
            (if let OwnedVal::Int(a0) = &qa.rows[0].vals[0]
                && *a0 == 1
                && let OwnedVal::Int(b6) = &qb.rows[6].vals[0]
                && *b6 == 7
            {
                true
            } else {
                false
            })
        );
        let ca = db_a.query("SELECT g, count(DISTINCT v) FROM d GROUP BY g ORDER BY g")?;
        let cb = db_b.query("SELECT g, count(DISTINCT v) FROM d GROUP BY g ORDER BY g")?;
        assert!(ca.rows.len() == 2 && cb.rows.len() == 2);
        assert!(
            (if let OwnedVal::Int(x0) = &ca.rows[0].vals[1]
                && *x0 == 6
                && let OwnedVal::Int(x1) = &cb.rows[0].vals[1]
                && *x1 == 6
            {
                true
            } else {
                false
            })
        );
        assert!(
            (if let OwnedVal::Int(y0) = &ca.rows[1].vals[1]
                && *y0 == 2
                && let OwnedVal::Int(y1) = &cb.rows[1].vals[1]
                && *y1 == 2
            {
                true
            } else {
                false
            })
        );
        Ok(())
    }
}

pub fn gsx_route(db: &mut Database, sql: &str) -> Result<Str, Error> {
    let s = load_schema(&mut db.session.pager)?;
    let mut q = parse_select(sql)?;
    let Some(ti) = s.table_index(&q.sources[0].name) else {
        return Err(Error::NotFound);
    };
    let tbl = &s.tables[ti as usize];
    let t = TableRef {
        cols: &tbl.cols,
        rowid_alias: tbl.rowid_alias,
        root: tbl.root,
        without_rowid: tbl.without_rowid,
        generated: None,
    };
    bind_query(&mut q, t)?;
    let mut rel = relation();
    let mut out = Output::memory();
    match fast_agg(
        &mut db.session.pager,
        &q,
        t,
        Run {
            destination: Destination::Typed,
            header: false,
            pull: false,
            exists_only: false,
            trusted_indexes: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut rel,
        &mut out,
    )? {
        FastAggRun::Done(_) => Ok(Str::lit("done")),
        FastAggRun::Ineligible => Ok(Str::lit("ineligible")),
        FastAggRun::BailToGeneric => Ok(Str::lit("bail")),
    }
}

pub fn gsx_inline_packed(db: &mut Database, sql: &str) -> Result<bool, Error> {
    let s = load_schema(&mut db.session.pager)?;
    let mut q = parse_select(sql)?;
    let Some(ti) = s.table_index(&q.sources[0].name) else {
        return Err(Error::NotFound);
    };
    let tbl = &s.tables[ti as usize];
    let t = TableRef {
        cols: &tbl.cols,
        rowid_alias: tbl.rowid_alias,
        root: tbl.root,
        without_rowid: tbl.without_rowid,
        generated: None,
    };
    bind_query(&mut q, t)?;
    match fast_agg_plan(&q, t) {
        Some(plan) => {
            let (ok, _, _) = pack_fast_agg_int(&plan);
            Ok(ok)
        }
        None => Ok(false),
    }
}

pub fn gsx_check_parity_inline(db: &mut Database, sql: &str) -> Result<RowSet, Error> {
    assert!(gsx_inline_packed(db, sql)?);
    assert_eq!(&*gsx_route(db, sql)?, "done");
    gsx_check_parity(db, sql)
}

pub fn gsx_check_parity_done(db: &mut Database, sql: &str) -> Result<RowSet, Error> {
    assert_eq!(&*gsx_route(db, sql)?, "done");
    gsx_check_parity(db, sql)
}

pub fn gsx_check_parity_bail(db: &mut Database, sql: &str) -> Result<RowSet, Error> {
    assert_eq!(&*gsx_route(db, sql)?, "bail");
    gsx_check_parity(db, sql)
}

#[test]
fn fast_agg_inline_integer_leaf_scan_matches_fast_paths_1_0() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory(&[], Access::Exclusive)?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("PRAGMA page_size=512;")?;
        let _ = db.exec(
            "CREATE TABLE t_main(id INTEGER PRIMARY KEY, kind INT, score INT, val INT, pad TEXT);",
        )?;
        let _ = db.exec("BEGIN;")?;
        let mut st = db.prepare("INSERT INTO t_main VALUES(?1, ?2, ?3, ?4, ?5)")?;
        let ins = 'try_11: {
            for i in 1u64..=300 {
                match st.bind(1, &OwnedVal::Int(i as i64)) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                if i == 50 {
                    match st.bind(2, &OwnedVal::Int(3)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Int(60)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Int(500)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(5, &OwnedVal::Text(vec![b'p'; 150])) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                } else if i >= 120 && i <= 125 {
                    match st.bind(2, &OwnedVal::Int(6)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(5, &OwnedVal::Text(vec![b'p'; 12])) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                } else if i == 140 {
                    match st.bind(2, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(5, &OwnedVal::Text(vec![b'p'; 12])) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                } else if i == 141 {
                    match st.bind(2, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Int(50)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Int(7)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(5, &OwnedVal::Text(vec![b'p'; 12])) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                } else if i == 150 {
                    match st.bind(2, &OwnedVal::Int(2)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Int(55)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(5, &OwnedVal::Text(vec![b'p'; 12])) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                } else if i == 152 {
                    match st.bind(2, &OwnedVal::Int(2)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Int(80)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(5, &OwnedVal::Text(vec![b'p'; 12])) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                } else if i == 153 {
                    match st.bind(2, &OwnedVal::Int(3)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Int(12)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(5, &OwnedVal::Text(vec![b'p'; 12])) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                } else if i == 154 {
                    match st.bind(2, &OwnedVal::Int(3)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Int(70)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(5, &OwnedVal::Text(vec![b'p'; 12])) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                } else {
                    let kind = (i % 4) as i64;
                    let score: i64 = (i % 120) as i64 - 10;
                    let m: u64 = i % 7;
                    let val: i64 = if m == 0 {
                        0
                    } else if m == 1 {
                        1
                    } else if m == 2 {
                        -1
                    } else if m == 3 {
                        100
                    } else if m == 4 {
                        -10000
                    } else if m == 5 {
                        1_000_000_000
                    } else {
                        i as i64 * 2
                    };
                    match st.bind(2, &OwnedVal::Int(kind)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(3, &OwnedVal::Int(score)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(4, &OwnedVal::Int(val)) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    match st.bind(5, &OwnedVal::Text(vec![b'p'; (8 + (i % 24)) as usize])) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                }
                assert!(
                    (match st.step(db) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    }) == StepResult::Done
                );
                match st.reset(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
            }
            match st.bind(1, &OwnedVal::Int(-500)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(60)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(4, &OwnedVal::Int(-77)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(5, &OwnedVal::Text(own_bytes(b"neg"))) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(100_000)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(80)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(4, &OwnedVal::Int(250)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(5, &OwnedVal::Text(own_bytes(b"w3"))) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(1, &OwnedVal::Int(5_000_000)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(2, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(3, &OwnedVal::Int(80)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(4, &OwnedVal::Int(250)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            match st.bind(5, &OwnedVal::Text(own_bytes(b"w4"))) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) == StepResult::Done
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            }
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = ins {
            return Err(e.into());
        }
        let _ = db.exec("COMMIT;")?;
        let rc = db.query("SELECT COUNT(*) FROM t_main")?;
        assert!(
            rc.rows.len() == 1 && matches!(&rc.rows[0].vals[0], OwnedVal::Int(nt) if *nt == 303)
        );
        let rp = db.query("SELECT length(pad) FROM t_main WHERE id = 50")?;
        assert!(
            rp.rows.len() == 1 && matches!(&rp.rows[0].vals[0], OwnedVal::Int(pl) if *pl == 150)
        );
        // Inline integer leaf scans across leaves, rowid widths, NULLs, an
        // in-page long payload and 3/4/9-byte rowids stay on fast_agg and match.
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), SUM(val) FROM t_main WHERE kind = 3 AND score > 50",
        )?;
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), SUM(val), MIN(val), MAX(val) FROM t_main WHERE kind = 3 AND score > 50",
        )?;
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(val), TOTAL(val), AVG(val) FROM t_main WHERE kind != 9 AND score <= 100 AND kind >= 0",
        )?;
        let k6 = gsx_check_parity_inline(db, "SELECT SUM(val) FROM t_main WHERE kind = 6")?;
        assert!(k6.rows.len() == 1 && matches!(k6.rows[0].vals[0], OwnedVal::Null));
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), COUNT(val), SUM(val) FROM t_main WHERE kind = 6",
        )?;
        let _ = gsx_check_parity_inline(db, "SELECT SUM(val) FROM t_main WHERE kind IS NULL")?;
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), SUM(val) FROM t_main WHERE val IS NOT NULL AND kind = 2",
        )?;
        let _ =
            gsx_check_parity_inline(db, "SELECT COUNT(*), SUM(val) FROM t_main WHERE kind < 3")?;
        let _ = gsx_check_parity_inline(
            db,
            "SELECT SUM(val) FROM t_main WHERE id BETWEEN 10 AND 180",
        )?;
        let _ = gsx_check_parity_inline(db, "SELECT SUM(val) FROM t_main")?;
        let _ = gsx_check_parity_inline(db, "SELECT SUM(id) FROM t_main WHERE kind = 1")?;
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), SUM(val) FROM t_main WHERE id != 5 AND kind = 3",
        )?;
        let _ =
            gsx_check_parity_inline(db, "SELECT COUNT(*), SUM(val) FROM t_main WHERE id IS NULL")?;
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), SUM(val) FROM t_main WHERE id IS NOT NULL AND kind = 1",
        )?;
        let _ = gsx_check_parity_inline(db, "SELECT SUM(val) FROM t_main WHERE kind = 999")?;
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), SUM(val) FROM t_main WHERE kind = 1 AND score >= -10000",
        )?;
        // Spill-free overflow table: TOTAL/AVG/COUNT still observe the third row
        // after a positive or negative i64 overflow pair; SUM errors on both paths.
        let _ = db.exec("CREATE TABLE t_ov(id INTEGER PRIMARY KEY, kind INT, score INT, val INT); INSERT INTO t_ov VALUES(1, 9, 100, 9223372036854775800), (2, 9, 100, 100), (3, 9, 100, 7), (10, 8, 100, -9223372036854775807), (11, 8, 100, -100), (12, 8, 100, -5), (20, 7, 100, 10), (21, 7, 100, 'oops'), (22, 7, 100, 5);")?;
        let ov9 = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), TOTAL(val), AVG(val) FROM t_ov WHERE kind = 9 AND score > 50",
        )?;
        assert!(
            ov9.rows.len() == 1 && matches!(&ov9.rows[0].vals[0], OwnedVal::Int(c9) if *c9 == 3)
        );
        let ov8 = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), TOTAL(val), AVG(val) FROM t_ov WHERE kind = 8 AND score > 50",
        )?;
        assert!(
            ov8.rows.len() == 1 && matches!(&ov8.rows[0].vals[0], OwnedVal::Int(c8) if *c8 == 3)
        );
        let ov7 = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), SUM(val), MIN(val), MAX(val) FROM t_ov WHERE kind = 7",
        )?;
        assert!(
            ov7.rows.len() == 1 && matches!(&ov7.rows[0].vals[0], OwnedVal::Int(c7) if *c7 == 3)
        );
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 0;")?;
        let ov_sum9_0 = match 'try_12: {
            let _ = match db.query("SELECT SUM(val) FROM t_ov WHERE kind = 9 AND score > 50") {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
        let ov_sum9_1 = match 'try_13: {
            let _ = match db.query("SELECT SUM(val) FROM t_ov WHERE kind = 9 AND score > 50") {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        assert!(ov_sum9_0 && ov_sum9_1);
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 0;")?;
        let ov_cs9_0 = match 'try_14: {
            let _ = match db
                .query("SELECT COUNT(*), SUM(val) FROM t_ov WHERE kind = 9 AND score > 50")
            {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
        let ov_cs9_1 = match 'try_15: {
            let _ = match db
                .query("SELECT COUNT(*), SUM(val) FROM t_ov WHERE kind = 9 AND score > 50")
            {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        assert!(ov_cs9_0 && ov_cs9_1);
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 0;")?;
        let ov_cs8_0 = match 'try_16: {
            let _ = match db
                .query("SELECT COUNT(*), SUM(val) FROM t_ov WHERE kind = 8 AND score > 50")
            {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        let _ = db.exec("PRAGMA bsqlite_fast_paths = 1;")?;
        let ov_cs8_1 = match 'try_17: {
            let _ = match db
                .query("SELECT COUNT(*), SUM(val) FROM t_ov WHERE kind = 8 AND score > 50")
            {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::IntegerOverflow),
        };
        assert!(ov_cs8_0 && ov_cs8_1);
        // Predicate short-circuit order: a non-integer score behind a false kind
        // predicate never bails, while reaching it does.
        let _ = db.exec("CREATE TABLE t_short(id INTEGER PRIMARY KEY, kind INT, score INT, val INT); INSERT INTO t_short VALUES(1, 3, 100, 10), (2, 1, 'xyz', 20), (3, 3, 200, 30);")?;
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), SUM(val) FROM t_short WHERE kind = 3 AND score > 50",
        )?;
        let _ = db.exec("CREATE TABLE t_short_bail(id INTEGER PRIMARY KEY, kind INT, score INT, val INT); INSERT INTO t_short_bail VALUES(1, 3, 100, 10), (2, 3, 'xyz', 20), (3, 3, 200, 30);")?;
        let _ = gsx_check_parity_bail(
            db,
            "SELECT COUNT(*), SUM(val) FROM t_short_bail WHERE kind = 3 AND score > 50",
        )?;
        // An overflowing row bails the whole scan to the general executor.
        let _ =
            db.exec("CREATE TABLE t_spill(id INTEGER PRIMARY KEY, kind INT, val INT, pad TEXT);")?;
        let mut tsp = db.prepare("INSERT INTO t_spill VALUES(?1, ?2, ?3, ?4)")?;
        let sp_ins = 'try_18: {
            match tsp.bind(1, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(3, &OwnedVal::Int(10)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(4, &OwnedVal::Text(own_bytes(b"a"))) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(
                (match tsp.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Done
            );
            match tsp.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(3, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(4, &OwnedVal::Text(vec![b'Z'; 1200])) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(
                (match tsp.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Done
            );
            match tsp.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(2, &OwnedVal::Int(1)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(3, &OwnedVal::Int(30)) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            match tsp.bind(4, &OwnedVal::Text(own_bytes(b"b"))) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            assert!(
                (match tsp.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                }) == StepResult::Done
            );
            match tsp.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            }
            Ok(())
        };
        checked_finish(tsp, db)?;
        if let Err(e) = sp_ins {
            return Err(e.into());
        }
        let sp =
            gsx_check_parity_bail(db, "SELECT COUNT(*), SUM(val) FROM t_spill WHERE kind = 1")?;
        assert!(
            (if sp.rows.len() == 1
                && let OwnedVal::Int(spc) = &sp.rows[0].vals[0]
                && *spc == 3
                && let OwnedVal::Int(sps) = &sp.rows[0].vals[1]
                && *sps == 60
            {
                true
            } else {
                false
            })
        );
        // Short records created by ALTER TABLE ADD COLUMN.
        let _ = db.exec("CREATE TABLE ta(id INTEGER PRIMARY KEY, k INT); INSERT INTO ta VALUES(1, 10); ALTER TABLE ta ADD COLUMN c INT; INSERT INTO ta VALUES(2, 10, 5), (3, 10, 7);")?;
        let _ = gsx_check_parity_inline(db, "SELECT COUNT(*), SUM(c) FROM ta WHERE c IS NULL")?;
        let _ = gsx_check_parity_inline(db, "SELECT COUNT(*), SUM(c) FROM ta WHERE c > 0")?;
        // Empty table, REAL-affinity column, >8 terms, >4 predicates, and 9 columns.
        let _ = db.exec("CREATE TABLE te(id INTEGER PRIMARY KEY, kind INT, val INT);")?;
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), SUM(val), MIN(val), MAX(val) FROM te WHERE kind = 1",
        )?;
        let _ = db.exec("CREATE TABLE tr(id INTEGER PRIMARY KEY, r REAL); INSERT INTO tr VALUES(1, 1), (2, 2.5), (3, NULL), (4, '3.5'), (5, 4);")?;
        assert!(!gsx_inline_packed(db, "SELECT SUM(r) FROM tr")?);
        let tr_sum = gsx_check_parity_done(db, "SELECT SUM(r) FROM tr")?;
        assert!(tr_sum.rows.len() == 1 && matches!(tr_sum.rows[0].vals[0], OwnedVal::Real(_)));
        assert!(gsx_inline_packed(
            db,
            "SELECT COUNT(*), COUNT(val), SUM(val), MIN(val), MAX(val) FROM t_main WHERE id = 300"
        )?);
        let _ = gsx_check_parity_done(
            db,
            "SELECT COUNT(*), COUNT(val), SUM(val), MIN(val), MAX(val) FROM t_main WHERE id = 300",
        )?;
        // 5-term and 8-term multi-row scans stay inline and match fast_paths 0;
        // 9 terms exceed FAST_AGG_MAX_TERMS=8 and fall back to the general executor.
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), COUNT(val), SUM(val), MIN(val), MAX(val) FROM t_main WHERE kind = 1",
        )?;
        assert!(gsx_inline_packed(
            db,
            "SELECT COUNT(*), COUNT(val), SUM(val), MIN(val), MAX(val), COUNT(score), SUM(score), MIN(score) FROM t_main WHERE kind = 1"
        )?);
        let _ = gsx_check_parity_inline(
            db,
            "SELECT COUNT(*), COUNT(val), SUM(val), MIN(val), MAX(val), COUNT(score), SUM(score), MIN(score) FROM t_main WHERE kind = 1",
        )?;
        assert!(!gsx_inline_packed(
            db,
            "SELECT COUNT(*), COUNT(val), SUM(val), MIN(val), MAX(val), COUNT(score), SUM(score), MIN(score), MAX(score) FROM t_main WHERE kind = 1"
        )?);
        let _ = gsx_check_parity_done(
            db,
            "SELECT COUNT(*), COUNT(val), SUM(val), MIN(val), MAX(val), COUNT(score), SUM(score), MIN(score), MAX(score) FROM t_main WHERE kind = 1",
        )?;
        assert!(!gsx_inline_packed(
            db,
            "SELECT COUNT(*), SUM(val) FROM t_main WHERE kind = 1 AND score > 0 AND score < 1000 AND val != 0 AND val > -999999"
        )?);
        let _ = gsx_check_parity_done(
            db,
            "SELECT COUNT(*), SUM(val) FROM t_main WHERE kind = 1 AND score > 0 AND score < 1000 AND val != 0 AND val > -999999",
        )?;
        let _ = db.exec("CREATE TABLE w9(c1 INT, c2 INT, c3 INT, c4 INT, c5 INT, c6 INT, c7 INT, c8 INT, c9 INT); INSERT INTO w9 VALUES(1,2,3,4,5,6,7,8,10),(1,2,3,4,5,6,7,8,20);")?;
        assert!(!gsx_inline_packed(db, "SELECT SUM(c9) FROM w9")?);
        let _ = gsx_check_parity_done(db, "SELECT SUM(c9) FROM w9")?;
        // A stored IEEE NaN reads as NULL and agrees with fast_paths = 0.
        fs_nan_fixture()?;
        let ndb = Database::open("/db")?;
        let mut ndb_scope = Scoped::new(ndb, Database::close);
        let ndb = &mut *ndb_scope;
        assert!(gsx_inline_packed(
            ndb,
            "SELECT COUNT(*) FROM r WHERE x IS NOT NULL"
        )?);
        let nan_nn = gsx_check_parity(ndb, "SELECT COUNT(*) FROM r WHERE x IS NOT NULL")?;
        assert!(
            nan_nn.rows.len() == 1
                && matches!(&nan_nn.rows[0].vals[0], OwnedVal::Int(nnc) if *nnc == 1)
        );
        assert!(gsx_inline_packed(
            ndb,
            "SELECT COUNT(*) FROM r WHERE x IS NULL"
        )?);
        let nan_n = gsx_check_parity(ndb, "SELECT COUNT(*) FROM r WHERE x IS NULL")?;
        assert!(
            nan_n.rows.len() == 1
                && matches!(&nan_n.rows[0].vals[0], OwnedVal::Int(nnz) if *nnz == 2)
        );
        Ok(())
    }
}

pub fn gsx_put_int2_cell(
    page: &mut Vec<u8>,
    ptr_idx: u64,
    cell_off: u64,
    rowid: u64,
    a: u8,
    b: u8,
) {
    let ptr = 8 + (ptr_idx << 1);
    page[ptr as usize] = ((cell_off >> 8) & 0xff) as u8;
    page[(ptr + 1) as usize] = (cell_off & 0xff) as u8;
    page[cell_off as usize] = 5;
    page[(cell_off + 1) as usize] = rowid as u8;
    page[(cell_off + 2) as usize] = 3;
    page[(cell_off + 3) as usize] = 1;
    page[(cell_off + 4) as usize] = 1;
    page[(cell_off + 5) as usize] = a;
    page[(cell_off + 6) as usize] = b;
}

pub fn gsx_int_acc(r: IntAcc, count: u64, isum: i64, best: i64, has_best: bool) -> bool {
    let ok_best = match r.best {
        Some(v) => has_best && v == best,
        None => !has_best,
    };
    r.count == count && r.isum == isum && ok_best
}

#[test]
fn fast_agg_leaf_int_consumed_rows_bounded_skips_and_corrupt_bailout_preserve_state() -> TestResult
{
    let mut page = vec![0; 512];
    gsx_put_int2_cell(&mut page, 0, 128, 5, 10, 1);
    gsx_put_int2_cell(&mut page, 1, 144, 10, (-2i64) as u8, 2);
    gsx_put_int2_cell(&mut page, 2, 160, 20, 7, 3);
    gsx_put_int2_cell(&mut page, 3, 176, 30, 15, 4);
    gsx_put_int2_cell(&mut page, 4, 192, 40, 3, 5);
    let p = &page;
    let fp = FastAggPreds {
        rhs: [0; 4],
        slot: [0; 4],
        op: [0; 4],
        len: 0,
    };
    let mut ft = FastAggTerms {
        slot: [0; 8],
        op: [0; 8],
        len: 0,
        need: 0,
    };
    ft.slot[0] = RANGE_ROWID;
    ft.op[0] = 0;
    ft.slot[1] = 0;
    ft.op[1] = 2;
    ft.slot[2] = 0;
    ft.op[2] = 5;
    ft.slot[3] = 0;
    ft.op[3] = 6;
    ft.len = 4;
    ft.need = 2;
    // Unbounded consumption: all five rows fold into COUNT(*), SUM(a), MIN(a), MAX(a).
    let mut has_last_a = false;
    let mut last_id_a = 0i64;
    let mut regs_a = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    let mut hc_a = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let ni_a = fast_agg_leaf_int(
        p,
        8,
        128,
        0,
        5,
        false,
        i64::MIN,
        i64::MAX,
        true,
        fp,
        ft,
        &mut hc_a,
        &mut has_last_a,
        &mut last_id_a,
        &mut regs_a,
    );
    assert!(ni_a == 5 && has_last_a && last_id_a == 40);
    assert!(gsx_int_acc(regs_a[0], 5, 0, 0, false));
    assert!(gsx_int_acc(regs_a[1], 5, 33, 0, false));
    assert!(gsx_int_acc(regs_a[2], 5, 0, -2, true));
    assert!(gsx_int_acc(regs_a[3], 5, 0, 15, true));
    // Bounded skip: out-of-range rows still advance last_id but do not fold.
    let mut has_last_b = false;
    let mut last_id_b = 0i64;
    let mut regs_b = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    let ni_b = fast_agg_leaf_int(
        p,
        8,
        128,
        0,
        5,
        true,
        10,
        30,
        true,
        fp,
        ft,
        &mut hc_a,
        &mut has_last_b,
        &mut last_id_b,
        &mut regs_b,
    );
    assert!(ni_b == 5 && has_last_b && last_id_b == 40);
    assert!(gsx_int_acc(regs_b[0], 3, 0, 0, false));
    assert!(gsx_int_acc(regs_b[1], 3, 20, 0, false));
    assert!(gsx_int_acc(regs_b[2], 3, 0, -2, true));
    assert!(gsx_int_acc(regs_b[3], 3, 0, 15, true));
    // Corrupt-cell bailout stops before row 1 and leaves row 0's state untouched.
    // Non-monotonic rowid (row 1 rowid 5 <= last_id 10).
    let mut cp1 = vec![0; 512];
    gsx_put_int2_cell(&mut cp1, 0, 128, 10, 7, 1);
    gsx_put_int2_cell(&mut cp1, 1, 144, 5, 9, 2);
    let p1 = &cp1;
    let mut has_last_1 = false;
    let mut last_id_1 = 0i64;
    let mut regs_1 = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    let mut hc_1 = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let ni_1 = fast_agg_leaf_int(
        p1,
        8,
        128,
        0,
        2,
        false,
        i64::MIN,
        i64::MAX,
        true,
        fp,
        ft,
        &mut hc_1,
        &mut has_last_1,
        &mut last_id_1,
        &mut regs_1,
    );
    assert!(ni_1 == 1 && has_last_1 && last_id_1 == 10);
    assert!(gsx_int_acc(regs_1[0], 1, 0, 0, false));
    assert!(gsx_int_acc(regs_1[1], 1, 7, 0, false));
    assert!(gsx_int_acc(regs_1[2], 1, 0, 7, true));
    assert!(gsx_int_acc(regs_1[3], 1, 0, 7, true));
    // Header length exceeds total payload (hdr_len 9 > total 5).
    let mut cp2 = vec![0; 512];
    gsx_put_int2_cell(&mut cp2, 0, 128, 10, 7, 1);
    gsx_put_int2_cell(&mut cp2, 1, 144, 20, 9, 2);
    cp2[146] = 9;
    let p2 = &cp2;
    let mut has_last_2 = false;
    let mut last_id_2 = 0i64;
    let mut regs_2 = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    let mut hc_2 = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let ni_2 = fast_agg_leaf_int(
        p2,
        8,
        128,
        0,
        2,
        false,
        i64::MIN,
        i64::MAX,
        true,
        fp,
        ft,
        &mut hc_2,
        &mut has_last_2,
        &mut last_id_2,
        &mut regs_2,
    );
    assert!(ni_2 == 1 && has_last_2 && last_id_2 == 10);
    assert!(gsx_int_acc(regs_2[0], 1, 0, 0, false));
    assert!(gsx_int_acc(regs_2[1], 1, 7, 0, false));
    assert!(gsx_int_acc(regs_2[2], 1, 0, 7, true));
    assert!(gsx_int_acc(regs_2[3], 1, 0, 7, true));
    // Reserved serial type 10 in row 1's first field.
    let mut cp3 = vec![0; 512];
    gsx_put_int2_cell(&mut cp3, 0, 128, 10, 7, 1);
    gsx_put_int2_cell(&mut cp3, 1, 144, 20, 9, 2);
    cp3[147] = 10;
    let p3 = &cp3;
    let mut has_last_3 = false;
    let mut last_id_3 = 0i64;
    let mut regs_3 = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    let mut hc_3 = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let ni_3 = fast_agg_leaf_int(
        p3,
        8,
        128,
        0,
        2,
        false,
        i64::MIN,
        i64::MAX,
        true,
        fp,
        ft,
        &mut hc_3,
        &mut has_last_3,
        &mut last_id_3,
        &mut regs_3,
    );
    assert!(ni_3 == 1 && has_last_3 && last_id_3 == 10);
    assert!(gsx_int_acc(regs_3[0], 1, 0, 0, false));
    assert!(gsx_int_acc(regs_3[1], 1, 7, 0, false));
    assert!(gsx_int_acc(regs_3[2], 1, 0, 7, true));
    assert!(gsx_int_acc(regs_3[3], 1, 0, 7, true));
    // Exact-field length mismatch (lim == need == 2, boff 5 != total 6).
    let mut cp4 = vec![0; 512];
    gsx_put_int2_cell(&mut cp4, 0, 128, 10, 7, 1);
    gsx_put_int2_cell(&mut cp4, 1, 144, 20, 9, 2);
    cp4[144] = 6;
    let p4 = &cp4;
    let mut has_last_4 = false;
    let mut last_id_4 = 0i64;
    let mut regs_4 = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    let mut hc_4 = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let ni_4 = fast_agg_leaf_int(
        p4,
        8,
        128,
        0,
        2,
        false,
        i64::MIN,
        i64::MAX,
        true,
        fp,
        ft,
        &mut hc_4,
        &mut has_last_4,
        &mut last_id_4,
        &mut regs_4,
    );
    assert!(ni_4 == 1 && has_last_4 && last_id_4 == 10);
    assert!(gsx_int_acc(regs_4[0], 1, 0, 0, false));
    assert!(gsx_int_acc(regs_4[1], 1, 7, 0, false));
    assert!(gsx_int_acc(regs_4[2], 1, 0, 7, true));
    assert!(gsx_int_acc(regs_4[3], 1, 0, 7, true));
    Ok(())
}

#[test]
fn fast_agg_leaf_int_cross_leaf_header_cache_hit_page_end_tail_load_null_count_col_and_overflow_bailout()
-> TestResult {
    let fp = FastAggPreds {
        rhs: [0; 4],
        slot: [0; 4],
        op: [0; 4],
        len: 0,
    };
    let mut ft = FastAggTerms {
        slot: [0; 8],
        op: [0; 8],
        len: 0,
        need: 0,
    };
    ft.slot[0] = RANGE_ROWID;
    ft.op[0] = 1;
    ft.slot[1] = 0;
    ft.op[1] = 1;
    ft.slot[2] = 0;
    ft.op[2] = 2;
    ft.slot[3] = 1;
    ft.op[3] = 2;
    ft.len = 4;
    ft.need = 2;
    let mut hc = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    // Leaf 1: row 0 at 128 populates hc for [3, 1, 1] / total 5; row 1 at 505..512
    // exercises fast_page_int_short's tail-aligned load (u - body = 5 < 8).
    let mut l1 = vec![0; 512];
    gsx_put_int2_cell(&mut l1, 0, 128, 1, 2, 3);
    gsx_put_int2_cell(&mut l1, 1, 505, 2, (-5i64) as u8, 9);
    // Leaf 2: row 0 hits the [3, 1, 1] entry cached from leaf 1; row 1 has NULL
    // col 0 and col 1 = 4; row 2 overflows SUM(col 1).
    let mut l2 = vec![0; 512];
    gsx_put_int2_cell(&mut l2, 0, 128, 3, 4, 1);
    l2[10] = 0;
    l2[11] = 144;
    l2[144] = 4;
    l2[145] = 4;
    l2[146] = 3;
    l2[147] = 0;
    l2[148] = 1;
    l2[149] = 4;
    gsx_put_int2_cell(&mut l2, 2, 160, 5, 11, 1);
    let mut hl = false;
    let mut li = 0i64;
    let mut regs = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    regs[3].isum = i64::MAX - 17;
    assert_eq!(
        fast_agg_leaf_int(
            &l1,
            8,
            128,
            0,
            2,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft,
            &mut hc,
            &mut hl,
            &mut li,
            &mut regs
        ),
        2
    );
    let k1 = hdr_cache_key(load_u64_le(&l1, 130));
    let s1 = hdr_cache_slot(k1);
    assert!(k1 != 0 && hc.keys[s1 as usize] == k1 && hc.total[s1 as usize] == 5);
    assert!(hl && li == 2);
    assert!(gsx_int_acc(regs[0], 2, 0, 0, false));
    assert!(gsx_int_acc(regs[1], 2, 0, 0, false));
    assert!(gsx_int_acc(regs[2], 2, -3, 0, false));
    assert!(gsx_int_acc(regs[3], 2, i64::MAX - 5, 0, false));
    assert_eq!(
        fast_agg_leaf_int(
            &l2,
            8,
            128,
            0,
            3,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft,
            &mut hc,
            &mut hl,
            &mut li,
            &mut regs
        ),
        2
    );
    assert!(hl && li == 4);
    assert!(gsx_int_acc(regs[0], 4, 0, 0, false));
    assert!(gsx_int_acc(regs[1], 3, 0, 0, false));
    assert!(gsx_int_acc(regs[2], 3, 1, 0, false));
    assert!(gsx_int_acc(regs[3], 4, i64::MAX, 0, false));
    Ok(())
}

#[test]
fn fast_agg_hdr_miss_hdr_tail_matches_gates_aggregate_header_cache_insertion() -> TestResult {
    let mut hc = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    // Valid short header with 2-field unread tail: caches cleanly.
    let mut ok = vec![0; 24];
    ok[0] = 5;
    ok[1] = 1;
    ok[2] = 1;
    ok[3] = 0;
    ok[4] = 0;
    let ok_key = hdr_cache_key(load_u64_le(&ok, 0));
    assert!(ok_key != 0);
    let Some((types, offs)) = fast_agg_hdr_miss(&ok, 0, 7, 2, &mut hc) else {
        assert!(false);
        return Ok(());
    };
    let ok_slot = hdr_cache_slot(ok_key);
    assert!(hc.keys[ok_slot as usize] == ok_key && hc.total[ok_slot as usize] == 7);
    assert!(
        hc.types[ok_slot as usize] == types
            && hc.offs[ok_slot as usize] == offs
            && types == 0x0101
            && offs == 0x0605
    );
    // Canonical 2-byte serial type 141 (0x81 0x0d = 64-byte TEXT) and 140 (0x81 0x0c = 64-byte BLOB) cache.
    for &lo in [0x0du8, 0x0c].iter() {
        let mut buf = vec![0; 80];
        buf[0] = 5;
        buf[1] = 1;
        buf[2] = 1;
        buf[3] = 0x81;
        buf[4] = lo;
        let k = hdr_cache_key(load_u64_le(&buf, 0));
        let mut ch = FastAggHdrCache {
            keys: [0; 8],
            types: [0; 8],
            offs: [0; 8],
            total: [0; 8],
        };
        let Some((t, o)) = fast_agg_hdr_miss(&buf, 0, 71, 2, &mut ch) else {
            assert!(false);
            return Ok(());
        };
        let slot = hdr_cache_slot(k);
        assert!(
            k != 0
                && ch.keys[slot as usize] == k
                && ch.total[slot as usize] == 71
                && t == 0x0101
                && o == 0x0605
        );
    }
    // Tail mismatch, reserved serial 10, overlong 0x80, 3+ byte 0x81 0x80,
    // truncated 2-byte 0x81 at header end, and 2-byte width mismatch decode without caching.
    let bad_cases: [(u64, u8, u8); 6] = [
        (10, 0, 0),
        (7, 10, 0),
        (7, 0x80, 0),
        (71, 0x81, 0x80),
        (7, 0, 0x81),
        (70, 0x81, 0x0d),
    ];
    for &(tot, b3, b4) in bad_cases.iter() {
        let mut buf = vec![0; 80];
        buf[0] = 5;
        buf[1] = 1;
        buf[2] = 1;
        buf[3] = b3;
        buf[4] = b4;
        let mut bh = FastAggHdrCache {
            keys: [0; 8],
            types: [0; 8],
            offs: [0; 8],
            total: [0; 8],
        };
        let Some((t, o)) = fast_agg_hdr_miss(&buf, 0, tot, 2, &mut bh) else {
            assert!(false);
            return Ok(());
        };
        assert!(t == 0x0101 && o == 0x0605);
        for s in 0u64..8 {
            assert!(bh.keys[s as usize] == 0 && bh.total[s as usize] == 0);
        }
    }
    Ok(())
}

#[test]
fn fast_agg_leaf_sums_single_pass_rollback_on_overflow_underflow_real_text_and_ung_ready_false()
-> TestResult {
    let fp = FastAggPreds {
        rhs: [0; 4],
        slot: [0; 4],
        op: [0; 4],
        len: 0,
    };
    let mut ft = FastAggTerms {
        slot: [0; 8],
        op: [0; 8],
        len: 0,
        need: 0,
    };
    // COUNT(*), COUNT(rowid), SUM(rowid), COUNT(col0), SUM(col0), TOTAL(col1), AVG(col1)
    ft.slot[0] = RANGE_ROWID;
    ft.op[0] = 0;
    ft.slot[1] = RANGE_ROWID;
    ft.op[1] = 1;
    ft.slot[2] = RANGE_ROWID;
    ft.op[2] = 2;
    ft.slot[3] = 0;
    ft.op[3] = 1;
    ft.slot[4] = 0;
    ft.op[4] = 2;
    ft.slot[5] = 1;
    ft.op[5] = 3;
    ft.slot[6] = 1;
    ft.op[6] = 4;
    ft.len = 7;
    ft.need = 2;
    // Row 0: (rowid=3, col0=10, col1=5); row 1: (rowid=4, col0=NULL, col1=-2);
    // row 2: (rowid=5, col0=7, col1=10) at 505..512 (tail load).
    let mut leaf = vec![0; 512];
    gsx_put_int2_cell(&mut leaf, 0, 128, 3, 10, 5);
    leaf[10] = 0;
    leaf[11] = 144;
    leaf[144] = 4;
    leaf[145] = 4;
    leaf[146] = 3;
    leaf[147] = 0;
    leaf[148] = 1;
    leaf[149] = (-2i64) as u8;
    gsx_put_int2_cell(&mut leaf, 2, 505, 5, 7, 10);
    // ung_ready=false stops immediately at start without updating state.
    let mut hc = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let mut hl = false;
    let mut li = 0i64;
    let mut regs = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    assert_eq!(
        fast_agg_leaf_int(
            &leaf,
            8,
            128,
            0,
            3,
            false,
            i64::MIN,
            i64::MAX,
            false,
            fp,
            ft,
            &mut hc,
            &mut hl,
            &mut li,
            &mut regs
        ),
        0
    );
    assert!(!hl);
    assert_eq!(li, 0);
    assert_eq!(regs[0].count, 0);
    for s in 0u64..8 {
        assert_eq!(hc.keys[s as usize], 0);
        assert_eq!(hc.total[s as usize], 0);
    }
    // Overflow on the final term (AVG(col1)) on row 2 (tail cell) must revert terms 0..6.
    regs[6].isum = i64::MAX - 5;
    assert_eq!(
        fast_agg_leaf_int(
            &leaf,
            8,
            128,
            0,
            3,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft,
            &mut hc,
            &mut hl,
            &mut li,
            &mut regs
        ),
        2
    );
    assert!(hl);
    assert_eq!(li, 4);
    assert!(gsx_int_acc(regs[0], 2, 0, 0, false));
    assert!(gsx_int_acc(regs[1], 2, 0, 0, false));
    assert!(gsx_int_acc(regs[2], 2, 7, 0, false));
    assert!(gsx_int_acc(regs[3], 1, 0, 0, false));
    assert!(gsx_int_acc(regs[4], 1, 10, 0, false));
    assert!(gsx_int_acc(regs[5], 2, 3, 0, false));
    assert!(gsx_int_acc(regs[6], 2, i64::MAX - 2, 0, false));
    // Reseed row 1 to (col0=NULL, col1=-10): after row 0 (+5), regs_u[5] is MIN + 5,
    // so row 1 underflows and must leave col0 and trailing term 6 untouched.
    leaf[149] = (-10i64) as u8;
    let mut hl_u = false;
    let mut li_u = 0i64;
    let mut regs_u = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    regs_u[5].isum = i64::MIN;
    assert_eq!(
        fast_agg_leaf_int(
            &leaf,
            8,
            128,
            0,
            2,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft,
            &mut hc,
            &mut hl_u,
            &mut li_u,
            &mut regs_u
        ),
        1
    );
    assert!(hl_u);
    assert_eq!(li_u, 3);
    assert!(gsx_int_acc(regs_u[0], 1, 0, 0, false));
    assert!(gsx_int_acc(regs_u[2], 1, 3, 0, false));
    assert!(gsx_int_acc(regs_u[3], 1, 0, 0, false));
    assert!(gsx_int_acc(regs_u[4], 1, 10, 0, false));
    assert!(gsx_int_acc(regs_u[5], 1, i64::MIN + 5, 0, false));
    assert!(gsx_int_acc(regs_u[6], 1, 5, 0, false));
    // Non-integer col1 (REAL serial 7, then 1-byte TEXT serial 15) on row 1 reverts terms 0..5.
    let bad_types: [(u8, u8); 2] = [(7, 12), (15, 5)];
    for &(serial, total) in bad_types.iter() {
        let mut bpage = vec![0; 512];
        gsx_put_int2_cell(&mut bpage, 0, 128, 1, 4, 6);
        bpage[10] = 0;
        bpage[11] = 160;
        bpage[160] = total;
        bpage[161] = 2;
        bpage[162] = 3;
        bpage[163] = 1;
        bpage[164] = serial;
        bpage[165] = 9;
        let mut hl_b = false;
        let mut li_b = 0i64;
        let mut regs_b = [IntAcc {
            count: 0,
            isum: 0,
            best: None,
        }; 8];
        let mut hc_b = FastAggHdrCache {
            keys: [0; 8],
            types: [0; 8],
            offs: [0; 8],
            total: [0; 8],
        };
        assert_eq!(
            fast_agg_leaf_int(
                &bpage,
                8,
                128,
                0,
                2,
                false,
                i64::MIN,
                i64::MAX,
                true,
                fp,
                ft,
                &mut hc_b,
                &mut hl_b,
                &mut li_b,
                &mut regs_b
            ),
            1
        );
        assert!(hl_b);
        assert_eq!(li_b, 1);
        assert!(gsx_int_acc(regs_b[0], 1, 0, 0, false));
        assert!(gsx_int_acc(regs_b[2], 1, 1, 0, false));
        assert!(gsx_int_acc(regs_b[3], 1, 0, 0, false));
        assert!(gsx_int_acc(regs_b[4], 1, 4, 0, false));
        assert!(gsx_int_acc(regs_b[5], 1, 6, 0, false));
        assert!(gsx_int_acc(regs_b[6], 1, 6, 0, false));
    }
    Ok(())
}

pub fn put_raw_leaf_cell(
    page: &mut Vec<u8>,
    ptr_idx: u64,
    cell_off: u64,
    rowid: i64,
    payload: &[u8],
) {
    let ptr = 8 + (ptr_idx << 1);
    page[ptr as usize] = ((cell_off >> 8) & 0xff) as u8;
    page[(ptr + 1) as usize] = (cell_off & 0xff) as u8;
    let n = page.len() as u64;
    let dst = &mut page[..n as usize];
    let p1 = slice_put_varint(dst, cell_off, payload.len() as u64);
    let p2 = slice_put_varint(dst, p1, rowid as u64);
    for j in 0..payload.len() as u64 {
        dst[(p2 + j) as usize] = payload[j as usize];
    }
}

#[test]
fn fast_agg_leaf_sums_8_byte_safe_sum_transition_6_byte_bounds_rowid_delta_wrap_and_short_cell()
-> TestResult {
    let fp = FastAggPreds {
        rhs: [0; 4],
        slot: [0; 4],
        op: [0; 4],
        len: 0,
    };
    // COUNT(*), SUM(rowid), COUNT(col0), SUM(col0), SUM(col1)
    let mut ft = FastAggTerms {
        slot: [0; 8],
        op: [0; 8],
        len: 0,
        need: 0,
    };
    ft.slot[0] = RANGE_ROWID;
    ft.op[0] = 0;
    ft.slot[1] = RANGE_ROWID;
    ft.op[1] = 2;
    ft.slot[2] = 0;
    ft.op[2] = 1;
    ft.slot[3] = 0;
    ft.op[3] = 2;
    ft.slot[4] = 1;
    ft.op[4] = 2;
    ft.len = 5;
    ft.need = 2;
    // 1. Serial 6 (8-byte int) drops col_safe: row 0 sets col1 = i64.MAX, row 1
    //    adds serial 8 (0, succeeds), row 2 has col0 = NULL and col1 = serial 9
    //    (+1, must bail and revert col0's NULL count plus rowid/COUNT(*)).
    let mut p1 = vec![0; 512];
    put_raw_leaf_cell(
        &mut p1,
        0,
        128,
        1,
        b"\x03\x01\x06\x05\x7f\xff\xff\xff\xff\xff\xff\xff",
    );
    put_raw_leaf_cell(&mut p1, 1, 160, 2, b"\x03\x00\x08");
    put_raw_leaf_cell(&mut p1, 2, 192, 3, b"\x03\x00\x09");
    let mut hc1 = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let mut hl1 = false;
    let mut li1 = 0i64;
    let mut r1 = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    // COUNT(col0) holding an extreme isum must stay untouched.
    r1[2].isum = i64::MAX;
    assert_eq!(
        fast_agg_leaf_int(
            &p1,
            8,
            128,
            0,
            3,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft,
            &mut hc1,
            &mut hl1,
            &mut li1,
            &mut r1
        ),
        2
    );
    assert!(hl1 && li1 == 2);
    assert!(gsx_int_acc(r1[0], 2, 0, 0, false));
    assert!(gsx_int_acc(r1[1], 2, 3, 0, false));
    assert!(gsx_int_acc(r1[2], 1, i64::MAX, 0, false));
    assert!(gsx_int_acc(r1[3], 1, 5, 0, false));
    assert!(gsx_int_acc(r1[4], 2, i64::MAX, 0, false));
    // Same transition with serial 1 (+1) after serial 6, and serial 1 (-1) after i64.MIN.
    put_raw_leaf_cell(&mut p1, 2, 192, 3, b"\x03\x01\x01\x07\x01");
    let mut hc1b = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let mut hl1b = false;
    let mut li1b = 0i64;
    let mut r1b = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    assert_eq!(
        fast_agg_leaf_int(
            &p1,
            8,
            128,
            0,
            3,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft,
            &mut hc1b,
            &mut hl1b,
            &mut li1b,
            &mut r1b
        ),
        2
    );
    assert!(gsx_int_acc(r1b[3], 1, 5, 0, false));
    assert!(gsx_int_acc(r1b[4], 2, i64::MAX, 0, false));
    let mut p2 = vec![0; 512];
    put_raw_leaf_cell(
        &mut p2,
        0,
        128,
        1,
        b"\x03\x01\x06\x02\x80\x00\x00\x00\x00\x00\x00\x00",
    );
    put_raw_leaf_cell(&mut p2, 1, 160, 2, b"\x03\x00\x01\xff");
    let mut hc2 = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let mut hl2 = false;
    let mut li2 = 0i64;
    let mut r2 = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    assert_eq!(
        fast_agg_leaf_int(
            &p2,
            8,
            128,
            0,
            2,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft,
            &mut hc2,
            &mut hl2,
            &mut li2,
            &mut r2
        ),
        1
    );
    assert!(gsx_int_acc(r2[2], 1, 0, 0, false));
    assert!(gsx_int_acc(r2[4], 1, i64::MIN, 0, false));
    // 2. Serial 5 (6-byte int: 2^47 - 1 and -2^47) at exact +/-FAST_AGG_SAFE_SUM_LIM and +1.
    let mut p3 = vec![0; 512];
    put_raw_leaf_cell(
        &mut p3,
        0,
        128,
        1,
        b"\x03\x05\x05\x7f\xff\xff\xff\xff\xff\x80\x00\x00\x00\x00\x00",
    );
    put_raw_leaf_cell(&mut p3, 1, 160, 2, b"\x03\x09\x08");
    let max48 = (1i64 << 47) - 1;
    let min48 = -(1i64 << 47);
    for &delta in [0i64, 1i64].iter() {
        let mut hc3 = FastAggHdrCache {
            keys: [0; 8],
            types: [0; 8],
            offs: [0; 8],
            total: [0; 8],
        };
        let mut hl3 = false;
        let mut li3 = 0i64;
        let mut r3 = [IntAcc {
            count: 0,
            isum: 0,
            best: None,
        }; 8];
        r3[3].isum = FAST_AGG_SAFE_SUM_LIM + delta;
        r3[4].isum = -FAST_AGG_SAFE_SUM_LIM - delta;
        assert_eq!(
            fast_agg_leaf_int(
                &p3,
                8,
                128,
                0,
                2,
                false,
                i64::MIN,
                i64::MAX,
                true,
                fp,
                ft,
                &mut hc3,
                &mut hl3,
                &mut li3,
                &mut r3
            ),
            2
        );
        assert!(gsx_int_acc(
            r3[3],
            2,
            FAST_AGG_SAFE_SUM_LIM + delta + max48 + 1,
            0,
            false
        ));
        assert!(gsx_int_acc(
            r3[4],
            2,
            -FAST_AGG_SAFE_SUM_LIM - delta + min48,
            0,
            false
        ));
    }
    // 3. COUNT(col1) on REAL (serial 7) bails and reverts col0's NULL increment.
    let mut ft_cnt = FastAggTerms {
        slot: [0; 8],
        op: [0; 8],
        len: 0,
        need: 0,
    };
    ft_cnt.slot[0] = 0;
    ft_cnt.op[0] = 1;
    ft_cnt.slot[1] = 1;
    ft_cnt.op[1] = 1;
    ft_cnt.len = 2;
    ft_cnt.need = 2;
    let mut p4 = vec![0; 512];
    put_raw_leaf_cell(&mut p4, 0, 128, 1, b"\x03\x01\x01\x01\x02");
    put_raw_leaf_cell(
        &mut p4,
        1,
        160,
        2,
        b"\x03\x00\x07\x00\x00\x00\x00\x00\x00\x00\x00",
    );
    let mut hc4 = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let mut hl4 = false;
    let mut li4 = 0i64;
    let mut r4 = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    assert_eq!(
        fast_agg_leaf_int(
            &p4,
            8,
            128,
            0,
            2,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft_cnt,
            &mut hc4,
            &mut hl4,
            &mut li4,
            &mut r4
        ),
        1
    );
    assert!(gsx_int_acc(r4[0], 1, 0, 0, false));
    assert!(gsx_int_acc(r4[1], 1, 0, 0, false));
    // 4. Rowid-only terms: distinct initial isum endpoints, wrapping rid_delta,
    //    safe-entry overflow on i64.MAX (nonzero start) and i64.MIN, negative
    //    9-byte rowid, and rowid 2^47 accepted on the checked path before overflow.
    let mut ft_rid = FastAggTerms {
        slot: [0; 8],
        op: [0; 8],
        len: 0,
        need: 0,
    };
    ft_rid.slot[0] = RANGE_ROWID;
    ft_rid.op[0] = 0;
    ft_rid.slot[1] = RANGE_ROWID;
    ft_rid.op[1] = 1;
    ft_rid.slot[2] = RANGE_ROWID;
    ft_rid.op[2] = 2;
    ft_rid.slot[3] = RANGE_ROWID;
    ft_rid.op[3] = 4;
    ft_rid.len = 4;
    ft_rid.need = 0;
    let mut p5 = vec![0; 512];
    put_raw_leaf_cell(&mut p5, 0, 128, 10, b"\x02\x08");
    put_raw_leaf_cell(&mut p5, 1, 160, i64::MAX, b"\x02\x08");
    let mut hc5 = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    let mut hl5 = false;
    let mut li5 = 0i64;
    let mut r5 = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    r5[2].isum = i64::MIN;
    r5[3].isum = i64::MIN + 5;
    assert_eq!(
        fast_agg_leaf_int(
            &p5,
            8,
            128,
            0,
            2,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft_rid,
            &mut hc5,
            &mut hl5,
            &mut li5,
            &mut r5
        ),
        2
    );
    assert!(gsx_int_acc(r5[0], 2, 0, 0, false));
    assert!(gsx_int_acc(r5[1], 2, 0, 0, false));
    assert!(gsx_int_acc(r5[2], 2, 9, 0, false));
    assert!(gsx_int_acc(r5[3], 2, 14, 0, false));
    // Upper endpoint overflows while lower endpoint fits: neither updates.
    let mut hl5b = false;
    let mut li5b = 0i64;
    let mut r5b = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    r5b[2].isum = i64::MIN;
    r5b[3].isum = i64::MAX - 2;
    assert_eq!(
        fast_agg_leaf_int(
            &p5,
            8,
            128,
            0,
            2,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft_rid,
            &mut hc5,
            &mut hl5b,
            &mut li5b,
            &mut r5b
        ),
        0
    );
    assert!(gsx_int_acc(r5b[2], 0, i64::MIN, 0, false));
    assert!(gsx_int_acc(r5b[3], 0, i64::MAX - 2, 0, false));
    // Initially safe endpoints (rid_safe = true) at nonzero start = 1: adding
    // i64.MAX must still take the checked path and leave regs and last_id untouched.
    let mut hl5c = true;
    let mut li5c = 10i64;
    let mut r5c = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    r5c[2].isum = 0;
    r5c[3].isum = 1;
    assert_eq!(
        fast_agg_leaf_int(
            &p5,
            8,
            128,
            1,
            2,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft_rid,
            &mut hc5,
            &mut hl5c,
            &mut li5c,
            &mut r5c
        ),
        1
    );
    assert!(hl5c && li5c == 10);
    assert!(gsx_int_acc(r5c[0], 0, 0, 0, false));
    assert!(gsx_int_acc(r5c[1], 0, 0, 0, false));
    assert!(gsx_int_acc(r5c[2], 0, 0, 0, false));
    assert!(gsx_int_acc(r5c[3], 0, 1, 0, false));
    // Negative rowid (-5) followed by 2^47 and i64.MAX (overflows after 2^47).
    let mut p6 = vec![0; 512];
    put_raw_leaf_cell(&mut p6, 0, 128, -5, b"\x02\x08");
    put_raw_leaf_cell(&mut p6, 1, 160, 1 << 47, b"\x02\x08");
    put_raw_leaf_cell(&mut p6, 2, 192, i64::MAX, b"\x02\x08");
    let mut hl6 = false;
    let mut li6 = 0i64;
    let mut r6 = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    r6[2].isum = i64::MIN + 2;
    r6[3].isum = 0;
    assert_eq!(
        fast_agg_leaf_int(
            &p6,
            8,
            128,
            0,
            3,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft_rid,
            &mut hc5,
            &mut hl6,
            &mut li6,
            &mut r6
        ),
        0
    );
    assert!(gsx_int_acc(r6[2], 0, i64::MIN + 2, 0, false));
    r6[2].isum = i64::MIN + 5;
    r6[3].isum = 0;
    assert_eq!(
        fast_agg_leaf_int(
            &p6,
            8,
            128,
            0,
            3,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft_rid,
            &mut hc5,
            &mut hl6,
            &mut li6,
            &mut r6
        ),
        2
    );
    assert!(gsx_int_acc(r6[2], 2, i64::MIN + (1 << 47), 0, false));
    assert!(gsx_int_acc(r6[3], 2, (1 << 47) - 5, 0, false));
    // Initially safe endpoints with negative rowid i64.MIN (raw_id bit 63 set):
    // must take the checked path and bail without modifying regs or last-row state.
    put_raw_leaf_cell(&mut p6, 0, 128, i64::MIN, b"\x02\x08");
    let mut hl6b = false;
    let mut li6b = 0i64;
    let mut r6b = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    r6b[2].isum = -1;
    r6b[3].isum = 0;
    assert_eq!(
        fast_agg_leaf_int(
            &p6,
            8,
            128,
            0,
            1,
            false,
            i64::MIN,
            i64::MAX,
            true,
            fp,
            ft_rid,
            &mut hc5,
            &mut hl6b,
            &mut li6b,
            &mut r6b
        ),
        0
    );
    assert!(!hl6b && li6b == 0);
    assert!(gsx_int_acc(r6b[0], 0, 0, 0, false));
    assert!(gsx_int_acc(r6b[1], 0, 0, 0, false));
    assert!(gsx_int_acc(r6b[2], 0, -1, 0, false));
    assert!(gsx_int_acc(r6b[3], 0, 0, 0, false));
    // 5. fast_short_leaf_cell 1/2/3/4/9-byte rowids and rejected boundaries.
    let mut sc = vec![0; 64];
    for &(rid, want_body) in [
        (0i64, 18u64),
        (127i64, 18u64),
        (128i64, 19u64),
        (16383i64, 19u64),
        (16384i64, 20u64),
        (0x1f_ffffi64, 20u64),
        (0x20_0000i64, 21u64),
        (-1i64, 26u64),
    ]
    .iter()
    {
        put_raw_leaf_cell(&mut sc, 0, 16, rid, b"\x02\x08");
        let (mut tot, mut raw, mut body) = (99u64, 99u64, 99u64);
        assert!(fast_short_leaf_cell(
            &sc, 64, 16, &mut tot, &mut raw, &mut body
        ));
        assert!(tot == 2 && raw == rid as u64 && body == want_body);
    }
    // Exact 4-byte tail (u - off == 4): total=2, 1-byte rowid=7, 2-byte payload fits.
    put_raw_leaf_cell(&mut sc, 0, 60, 7, b"\x02\x08");
    let (mut tot, mut raw, mut body) = (77u64, 77u64, 77u64);
    assert!(fast_short_leaf_cell(
        &sc, 64, 60, &mut tot, &mut raw, &mut body
    ));
    assert!(tot == 2 && raw == 7 && body == 62);
    // u - off == 3, tot > u - b, tb == 0, tb == 0x80 all return false leaving outputs untouched.
    let (mut rt, mut rr, mut rb) = (77u64, 78u64, 79u64);
    assert!(!fast_short_leaf_cell(
        &sc, 63, 60, &mut rt, &mut rr, &mut rb
    ));
    sc[60] = 3;
    assert!(!fast_short_leaf_cell(
        &sc, 64, 60, &mut rt, &mut rr, &mut rb
    ));
    sc[60] = 0;
    assert!(!fast_short_leaf_cell(
        &sc, 64, 60, &mut rt, &mut rr, &mut rb
    ));
    sc[60] = 0x80;
    assert!(!fast_short_leaf_cell(
        &sc, 64, 60, &mut rt, &mut rr, &mut rb
    ));
    assert!(rt == 77 && rr == 78 && rb == 79);
    Ok(())
}
