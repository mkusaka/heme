use super::*;

impl Membership {
    pub fn insert_key(&mut self, v: Val, lits: &[u8], slot: u64) {
        let mut bytes = Bytes::new();
        set_key(
            v,
            KeyCoercion::Direct,
            self.coll,
            Buf {
                row: b"",
                lits,
                agg: b"",
            },
            &mut bytes,
        );
        self.index.insert(own_bytes(&bytes), slot);
    }
}

impl Query {
    pub fn push_expr(&mut self, kind: ExprKind) -> ExprId {
        let id = push_node(self, kind);
        self.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        id
    }
}

impl Query {
    pub fn push_concat(&mut self, a: &[u8], b: &[u8]) -> Result<ExprId, Error> {
        let va = push_lit_bytes(&mut self.lits, a)?;
        let vb = push_lit_bytes(&mut self.lits, b)?;
        let la = self.push_expr(ExprKind::Lit(va));
        let lb = self.push_expr(ExprKind::Lit(vb));
        Ok(self.push_expr(ExprKind::Bin(ExprBin {
            op: OP_CONCAT,
            lhs: la,
            rhs: lb,
        })))
    }
}

#[test]
fn lookup_set_index_handles_scratch_backed_probes_numeric_coercion_null_and_restores_tmp()
-> TestResult {
    let mut lits: Vec<u8> = Vec::new();
    let alpha = push_lit_bytes(&mut lits, b"alpha")?;
    let json = push_lit_bytes(&mut lits, b"{\"a\":1}")?;
    let blob_off = lits.len() as u64 as u32;
    lits.extend_from_slice(b"\x00\xff");
    let blob = Val::LitBlob {
        off: blob_off,
        len: 2,
    };
    let mut set = empty_row_membership(0, 1);
    set.insert_key(alpha, &lits, 0);
    set.insert_key(json, &lits, 1);
    set.insert_key(blob, &lits, 2);
    set.insert_key(Val::Int(42), &lits, 3);
    let mut tmp = Bytes::new();
    tmp.extend_from_slice(b"keep");
    let a_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"alpha");
    let j_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"{\"a\":1}");
    let b_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"\x00\xff");
    let n_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"42");
    let m_off = tmp.len() as u64 as u32;
    tmp.extend_from_slice(b"nope");
    let before = tmp.len() as u64;
    let row_bytes = *b"xxalpha";
    let cases: [(Val, Option<u64>); 8] = [
        (Val::AggText { off: a_off, len: 5 }, Some(0)),
        (Val::JsonText { off: j_off, len: 7 }, Some(1)),
        (Val::AggBlob { off: b_off, len: 2 }, Some(2)),
        (alpha, Some(0)),
        (Val::Text { off: 2, len: 5 }, Some(0)),
        (Val::Int(42), Some(3)),
        (Val::Null, None),
        (Val::AggText { off: m_off, len: 4 }, None),
    ];
    for &(probe, want) in cases.iter() {
        let pos = lookup_set_index(&set, probe, &row_bytes, &lits, &mut tmp);
        assert_eq!(tmp.len() as u64, before);
        let got = match pos {
            Some(i) => Some(set_index_entry(&set, i)?),
            None => None,
        };
        assert!(got == want);
    }
    let mut num_set = empty_row_membership(0, 1);
    num_set.probe_mode = KeyCoercion::Number;
    num_set.insert_key(Val::Int(42), b"", 7);
    let hit = lookup_set_index(
        &num_set,
        Val::AggText { off: n_off, len: 2 },
        b"",
        b"",
        &mut tmp,
    );
    assert_eq!(tmp.len() as u64, before);
    let Some(hi) = hit else {
        return Err(Error::Corrupt.into());
    };
    assert_eq!(set_index_entry(&num_set, hi)?, 7);
    assert!(matches!(
        lookup_set_index(
            &num_set,
            Val::AggText { off: m_off, len: 4 },
            b"",
            b"",
            &mut tmp
        ),
        None
    ));
    assert_eq!(tmp.len() as u64, before);
    Ok(())
}

#[test]
fn set_index_entry_and_lookup_row_scalar_bounds_check_set_err_bit_across_eval_set_and_eval_row_set()
-> TestResult {
    let mut q = empty_query();
    let k_ok = push_lit_bytes(&mut q.lits, b"ok")?;
    let k_err = push_lit_bytes(&mut q.lits, b"err")?;
    let k_oob = push_lit_bytes(&mut q.lits, b"oob")?;
    let mut set = empty_row_membership(0, 2);
    set.cols_aff = vec![Affinity::None, Affinity::None];
    set.payload = vec![Val::Int(10), Val::Int(20), Val::Int(30), Val::Int(40)];
    set.errs = vec![Error::IntegerOverflow];
    let offset_miss = set.payload.len() as u64;
    set.insert_key(Val::Int(1), &q.lits, 0);
    set.insert_key(Val::Int(2), &q.lits, 1);
    // First invalid row index (`payload.len() / width == 2`) and `index_set`'s `OFFSET`-miss sentinel (`payload.len() == 4`).
    set.insert_key(Val::Int(3), &q.lits, 2);
    set.insert_key(Val::Int(7), &q.lits, offset_miss);
    set.insert_key(Val::Int(4), &q.lits, SET_ERR_BIT | 0);
    set.insert_key(Val::Int(5), &q.lits, SET_ERR_BIT | 1);
    set.insert_key(Val::Int(6), &q.lits, u64::MAX);
    set.insert_key(k_ok, &q.lits, 1);
    set.insert_key(k_err, &q.lits, SET_ERR_BIT | 0);
    set.insert_key(k_oob, &q.lits, SET_ERR_BIT | 1);
    let mut tmp = Bytes::new();
    assert!(matches!(
        lookup_row_scalar(&set, Val::Null, b"", &q.lits, &mut tmp)?,
        None
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(99), b"", &q.lits, &mut tmp)?,
        None
    ));
    assert!(lookup_row_scalar(&set, Val::Int(1), b"", &q.lits, &mut tmp)? == Some(0));
    assert!(lookup_row_scalar(&set, Val::Int(2), b"", &q.lits, &mut tmp)? == Some(1));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(3), b"", &q.lits, &mut tmp)?,
        None
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(7), b"", &q.lits, &mut tmp)?,
        None
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(4), b"", &q.lits, &mut tmp),
        Err(Error::IntegerOverflow)
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(5), b"", &q.lits, &mut tmp),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        lookup_row_scalar(&set, Val::Int(6), b"", &q.lits, &mut tmp),
        Err(Error::Corrupt)
    ));
    assert_eq!(tmp.len() as u64, 0);
    // Zero-width membership returns `.None` instead of dividing by zero.
    let mut zero_width = empty_row_membership(0, 0);
    zero_width.payload = vec![Val::Int(10)];
    zero_width.insert_key(Val::Int(1), b"", 0);
    assert!(matches!(
        lookup_row_scalar(&zero_width, Val::Int(1), b"", b"", &mut tmp)?,
        None
    ));
    // Empty `errs` with `SET_ERR_BIT | 0` also reports `.Corrupt` instead of indexing OOB.
    let mut empty_errs = empty_row_membership(0, 1);
    empty_errs.insert_key(Val::Int(1), b"", SET_ERR_BIT);
    let Some(ep) = lookup_set_index(&empty_errs, Val::Int(1), b"", b"", &mut tmp) else {
        return Err(Error::Corrupt.into());
    };
    assert!(matches!(
        set_index_entry(&empty_errs, ep),
        Err(Error::Corrupt)
    ));
    // `eval_set` (`.Scalar` and `.SelfIn`) surfaces recorded errors and `.Corrupt` on OOB.
    let p1 = q.push_expr(ExprKind::Lit(Val::Int(1)));
    let p4 = q.push_expr(ExprKind::Lit(Val::Int(4)));
    let p5 = q.push_expr(ExprKind::Lit(Val::Int(5)));
    let p_ok = q.push_concat(b"o", b"k")?;
    let p_err = q.push_concat(b"e", b"rr")?;
    let p_oob = q.push_concat(b"o", b"ob")?;
    let rhs0 = q.push_expr(ExprKind::Lit(Val::Int(30)));
    let rhs1 = q.push_expr(ExprKind::Lit(Val::Int(40)));
    set.probe_first = q.args.len() as u64 as u32;
    q.args.push(rhs0);
    q.args.push(rhs1);
    q.sets.push(set);
    let row = RowView {
        table: TableRef {
            cols: &[],
            rowid_alias: None,
            root: 0,
            without_rowid: false,
            generated: None,
        },
        payload: b"",
        types: &[],
        offsets: &[],
        rowid: 0,
        values: &[],
        aggs: &[],
        wins: None,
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
    };
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p1,
                id: 0,
                kind: TestKind::Scalar(Val::Null, 0)
            },
            &mut tmp
        )?,
        Val::Int(10)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p1,
                id: 0,
                kind: TestKind::SelfIn(false)
            },
            &mut tmp
        )?,
        Val::Int(1)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p4,
                id: 0,
                kind: TestKind::Scalar(Val::Null, 0)
            },
            &mut tmp
        ),
        Err(Error::IntegerOverflow)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p5,
                id: 0,
                kind: TestKind::Scalar(Val::Null, 0)
            },
            &mut tmp
        ),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p4,
                id: 0,
                kind: TestKind::SelfIn(false)
            },
            &mut tmp
        ),
        Err(Error::IntegerOverflow)
    ));
    assert!(matches!(
        eval_set(
            &q,
            &row,
            SetTest {
                probe: p5,
                id: 0,
                kind: TestKind::SelfIn(false)
            },
            &mut tmp
        ),
        Err(Error::Corrupt)
    ));
    // `eval_row_set` truncates scratch bytes appended by the probe expression back to `mark` on hit and lookup errors.
    tmp.clear();
    tmp.extend_from_slice(b"pfx");
    assert!(matches!(
        eval_row_set(
            &q,
            &row,
            &q.sets[0],
            SetTest {
                probe: p_ok,
                id: 0,
                kind: TestKind::RowScalar(CMP_EQ, false, 0)
            },
            &mut tmp
        )?,
        Val::Int(1)
    ));
    assert_eq!(tmp.len() as u64, 3);
    assert!(matches!(
        eval_row_set(
            &q,
            &row,
            &q.sets[0],
            SetTest {
                probe: p_err,
                id: 0,
                kind: TestKind::RowScalar(CMP_EQ, false, 0)
            },
            &mut tmp
        ),
        Err(Error::IntegerOverflow)
    ));
    assert_eq!(tmp.len() as u64, 3);
    assert!(matches!(
        eval_row_set(
            &q,
            &row,
            &q.sets[0],
            SetTest {
                probe: p_oob,
                id: 0,
                kind: TestKind::RowScalar(CMP_EQ, false, 0)
            },
            &mut tmp
        ),
        Err(Error::Corrupt)
    ));
    assert_eq!(tmp.len() as u64, 3);
    Ok(())
}

/// Run `sql` with one synthetic `o.k` outer binding and return its chosen `Plan`.
pub fn inner_plan_with_outer(
    db: &mut Database,
    sql: &str,
    aff: Affinity,
    val: OwnedVal,
) -> Result<Plan, Error> {
    fresh_catalog(&mut db.session)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let mut q = statement_with_key(sql, &[], db.session.hash_key)?;
    let col = result_column(Str::lit("k"), aff, Collation::Binary, 0);
    q.outer = Some(OuterScope {
        name: Some(Str::lit("o")),
        cols: vec![col],
        vals: vec![val],
        rowid: 1,
        without_rowid: true,
        rowid_null: false,
        depth: 0,
        rowid_alias: None,
        require_qualifier: false,
        from_main: true,
        parent_cols: Vec::new(),
        track_table: None,
        track_aliased: false,
        track_cols: Vec::new(),
    });
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        hash_key: db.session.hash_key,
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
    let mut rel = relation();
    let mut out = Output::memory();
    let mode = Run {
        destination: Destination::Typed,
        depth: 1,
        trusted_indexes: db.session.trusted,
        header: false,
        pull: false,
        exists_only: false,
        key_proj: KeyProj::None,
        pushed: PushedRef::Absent,
    };
    let res = run_query(
        &mut db.session.pager,
        &mut q,
        &cat.schema,
        &mut env,
        mode,
        &mut rel,
        &mut out,
    )?;
    Ok(res.plan)
}

pub fn sq_plan_tag(p: Plan) -> Str {
    match p {
        Plan::IndexEq => Str::lit("IndexEq"),
        Plan::IndexRange => Str::lit("IndexRange"),
        Plan::IndexScan => Str::lit("IndexScan"),
        Plan::TableScan => Str::lit("TableScan"),
        Plan::RowidSeek(k) => Str::from(format!("RowidSeek({k})")),
        Plan::RowidRange(_) => Str::lit("RowidRange"),
        _ => Str::lit("Other"),
    }
}

/// Run `sql` directly through `run_query` (no `.Describe` pass) with `o.k = 1`
/// bound in both `env.outer` and `q.outer`, returning the outcome and `q`.
pub fn run_direct_with_outer(
    db: &mut Database,
    sql: &str,
) -> Result<(Result<Outcome, Error>, Query), Error> {
    fresh_catalog(&mut db.session)?;
    let Some(cat) = &db.session.catalog else {
        return Err(Error::Corrupt);
    };
    let mut q = statement_with_key(sql, &[], db.session.hash_key)?;
    let outer = OuterScope {
        name: Some(Str::lit("o")),
        cols: vec![result_column(
            Str::lit("k"),
            Affinity::Integer,
            Collation::Binary,
            0,
        )],
        vals: vec![OwnedVal::Int(1)],
        rowid: 1,
        without_rowid: true,
        rowid_null: false,
        depth: 0,
        rowid_alias: None,
        require_qualifier: false,
        from_main: true,
        parent_cols: Vec::new(),
        track_table: None,
        track_aliased: false,
        track_cols: Vec::new(),
    };
    q.outer = Some(outer.clone());
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        outer: Some(outer),
        hash_key: db.session.hash_key,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        pass: ReadPass::Direct,
        describe_only: false,
        no_values_merge: false,
        no_cte_cache: false,
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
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
    let mut rel = relation();
    let mut out = Output::memory();
    let mode = Run {
        destination: Destination::Typed,
        depth: 1,
        trusted_indexes: db.session.trusted,
        header: false,
        pull: false,
        exists_only: false,
        key_proj: KeyProj::None,
        pushed: PushedRef::Absent,
    };
    let res = run_query(
        &mut db.session.pager,
        &mut q,
        &cat.schema,
        &mut env,
        mode,
        &mut rel,
        &mut out,
    );
    Ok((res, q))
}

/// Assert `inner_plan_with_outer` picks the expected access plan shape.
pub fn assert_plan(
    db: &mut Database,
    sql: &str,
    aff: Affinity,
    val: OwnedVal,
    want: Plan,
) -> Result<(), Error> {
    let got = inner_plan_with_outer(db, sql, aff, val)?;
    assert_eq!(&*sq_plan_tag(got), &*sq_plan_tag(want));
    Ok(())
}

#[test]
fn outer_only_aggregate_in_correlated_subquery_returns_unsupported() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/sq_outer_agg", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE u(id INTEGER PRIMARY KEY, k INT);")?;
        let _ = db.exec("CREATE TABLE p(id INTEGER PRIMARY KEY, uid INT);")?;
        let _ = db.exec("CREATE TABLE wr(a INT PRIMARY KEY) WITHOUT ROWID;")?;
        let _ = db.exec("CREATE TABLE e(z INT);")?;
        let _ = db.exec("INSERT INTO p VALUES(1,1),(2,1),(3,2);")?;
        let _ = db.exec("INSERT INTO wr VALUES(10),(20);")?;
        // Non-liftable nested subqueries without rowid shadowing (hits scope_ref = .Outer).
        // Row-value subquery pairs (row_pair == 2) with outer refs on LHS and RHS.
        // Lifted IN and deferred runtime-error row-test subqueries.
        let rejected_inner: &[Str] = &[
            Str::lit("(SELECT max(u.id) FROM p WHERE p.uid = u.id)"),
            Str::lit("(SELECT count(*) FILTER (WHERE u.k > 5) FROM p WHERE p.uid = u.id)"),
            Str::lit("(SELECT group_concat(u.id, ',') FROM p WHERE p.uid = u.id)"),
            Str::lit("(SELECT group_concat('x', u.id) FROM p WHERE p.uid = u.id)"),
            Str::lit("(SELECT count(DISTINCT u.id) FROM p WHERE p.uid = u.id)"),
            Str::lit("(SELECT max(u.id))"),
            Str::lit("(SELECT count(*) FILTER (WHERE u.k > 5))"),
            Str::lit("EXISTS (SELECT max(u.id) FROM p)"),
            Str::lit("(SELECT max((SELECT u.id)) FROM p)"),
            Str::lit("(SELECT max((SELECT u.id FROM p WHERE 0)) FROM p)"),
            Str::lit("(SELECT max(EXISTS (SELECT u.id)) FROM p)"),
            Str::lit("(SELECT max((1, u.id) IN (SELECT 1, 2 WHERE 0)) FROM p)"),
            Str::lit("(SELECT max(u.id + ((SELECT p.id) IN ())) FROM p)"),
            Str::lit("(SELECT 1 FROM p GROUP BY p.uid HAVING max(u.id) > 1 LIMIT 1)"),
            Str::lit("(SELECT max((SELECT u.id + 0)))"),
            Str::lit("(SELECT max((SELECT u.id + 0)) FROM wr)"),
            Str::lit("(SELECT max((SELECT u.id + 0)) FROM (SELECT 1 AS z))"),
            Str::lit("(SELECT max((SELECT u.id, 1) = (SELECT 1, 1)))"),
            Str::lit("(SELECT max((SELECT u.id, 1) IN (SELECT 1, 1)))"),
            Str::lit("(SELECT max((SELECT u.id, 1) NOT IN (SELECT 1, 1)))"),
            Str::lit("(SELECT max((SELECT 1, 1) = (SELECT u.id, 1)))"),
            Str::lit("(SELECT max((SELECT 1, 1) IN (SELECT u.id, 1)))"),
            Str::lit("(SELECT max((SELECT u.id, 1) = (SELECT 1, 1)) FROM wr)"),
            Str::lit("(SELECT max((SELECT u.id, 1) IN (SELECT 1, 1)) FROM wr)"),
            Str::lit(
                "(SELECT 1 AS c FROM wr GROUP BY 1 HAVING max(1 IN (SELECT c WHERE u.k > 0)) = 1)",
            ),
            Str::lit("(SELECT max((1, (SELECT abs(-9223372036854775808) + u.id)) = (2, 0)))"),
            Str::lit(
                "(SELECT max((1, (SELECT u.id + (SELECT abs(-9223372036854775808)))) = (2, 0)))",
            ),
        ];
        // Rejected even on an empty outer table and during prepare.
        for inner in rejected_inner.iter() {
            let sql = format!("SELECT id, {inner} FROM u ORDER BY id");
            let got = tp_rows(db, &sql);
            assert_eq!(
                &*format!("{inner} => {got}"),
                &*format!("{inner} => ERR:Unsupported")
            );
            let pgot = tp_prep_err(db, &sql);
            assert_eq!(
                &*format!("prep {inner} => {pgot}"),
                &*format!("prep {inner} => ERR:Unsupported")
            );
        }
        let _ = db.exec("INSERT INTO u VALUES(1,5),(2,6);")?;
        for inner in rejected_inner.iter() {
            let sql = format!("SELECT id, {inner} FROM u ORDER BY id");
            assert_eq!(&*tp_rows(db, &sql), "ERR:Unsupported");
        }
        // Inner-only, constant, mixed inner/outer, and window forms match SQLite.
        let allowed: &[(Str, Str)] = &[
            (
                Str::lit("(SELECT count(*) FROM p WHERE p.uid = u.id)"),
                Str::lit("1,2;2,1"),
            ),
            (
                Str::lit("(SELECT max(42) FROM p WHERE p.uid = u.id)"),
                Str::lit("1,42;2,42"),
            ),
            (
                Str::lit("(SELECT count(u.id) FILTER (WHERE p.uid = 1) FROM p)"),
                Str::lit("1,2;2,2"),
            ),
            (
                Str::lit("(SELECT count(p.id) FILTER (WHERE u.k > 5) FROM p WHERE p.uid = u.id)"),
                Str::lit("1,0;2,1"),
            ),
            (
                Str::lit("(SELECT max(p.id + u.id) FROM p WHERE p.uid = u.id)"),
                Str::lit("1,3;2,5"),
            ),
            (
                Str::lit("(SELECT count(*) FILTER (WHERE p.uid = 1 AND u.k > 5) FROM p)"),
                Str::lit("1,0;2,2"),
            ),
            (
                Str::lit("(SELECT group_concat(p.id, u.id) FROM p WHERE p.uid = u.id)"),
                Str::lit("1,112;2,3"),
            ),
            (
                Str::lit("(SELECT group_concat(u.id, p.id) FROM p WHERE p.uid = u.id)"),
                Str::lit("1,121;2,2"),
            ),
            (
                Str::lit("(SELECT max((SELECT p.id)) FROM p)"),
                Str::lit("1,3;2,3"),
            ),
            (
                Str::lit("(SELECT max((SELECT p.id) + u.id) FROM p WHERE p.uid = u.id)"),
                Str::lit("1,3;2,5"),
            ),
            (
                Str::lit("(SELECT max((u.id, p.id) IN (SELECT 1, 2 WHERE 0)) FROM p)"),
                Str::lit("1,0;2,0"),
            ),
            (
                Str::lit("(SELECT max(u.id + (1 IN (SELECT p.id))) FROM p)"),
                Str::lit("1,2;2,3"),
            ),
            (
                Str::lit("(SELECT max(u.id + (1 IN (SELECT p.id FROM e))) FROM p)"),
                Str::lit("1,1;2,2"),
            ),
            (
                Str::lit("(SELECT max(u.id IN ()) FROM p)"),
                Str::lit("1,0;2,0"),
            ),
            (
                Str::lit("(SELECT max(u.id) OVER () FROM p WHERE p.uid = u.id LIMIT 1)"),
                Str::lit("1,1;2,2"),
            ),
        ];
        // Pre-existing bsqlite baseline: lifted IN against an empty table stays local.
        for (inner, want) in allowed.iter() {
            let got = tp_rows(db, &format!("SELECT id, {inner} FROM u ORDER BY id"));
            assert_eq!(
                &*format!("{inner} => {got}"),
                &*format!("{inner} => {want}")
            );
        }
        // Trigger NEW/OLD references stay inner rather than counting as outer columns.
        let _ = db.exec("CREATE TABLE log(v INT);")?;
        let trig = "CREATE TRIGGER tr AFTER INSERT ON u BEGIN ";
        let trig_body = "INSERT INTO log SELECT max(NEW.id) FROM p; END;";
        assert_eq!(&*tp_exec_err(db, &format!("{trig}{trig_body}")), "OK");
        assert_eq!(&*tp_exec_err(db, "INSERT INTO u VALUES(3, 7);"), "OK");
        assert_eq!(&*tp_rows(db, "SELECT v FROM log"), "3");
        // Direct non-describe `run_query` calls must still stamp `scope_ref = .Outer`
        // and reject outer-only aggregates, including when a nested subquery defers
        // a runtime error or rewrites a lifted `IN` target to `.Bin`.
        let direct_cases: &[Str] = &[
            Str::lit("SELECT max((SELECT o.k + 0))"),
            Str::lit("SELECT max((SELECT o.k + 0)) FROM wr"),
            Str::lit("SELECT max((SELECT o.k + 0)) FROM (SELECT 1 AS z)"),
            Str::lit("SELECT max((SELECT o.k, 1) = (SELECT 1, 1))"),
            Str::lit("SELECT max((SELECT o.k, 1) IN (SELECT 1, 1))"),
            Str::lit(
                "SELECT 1 AS c FROM wr GROUP BY 1 HAVING max(1 IN (SELECT c WHERE o.k > 0)) = 1",
            ),
        ];
        for sql in direct_cases.iter() {
            let (res, dq) = run_direct_with_outer(db, sql)?;
            assert!(matches!(res, Err(Error::Unsupported)));
            assert!(dq.uses_outer);
            assert!(dq.subqueries.len() >= 1);
            assert!(dq.subqueries[0].scope_ref == ScopeRef::Outer);
        }
        let ovf = "abs(-9223372036854775808)";
        let deferred_cases: &[Str] = &[
            Str::from(format!("SELECT max((1, (SELECT {ovf} + o.k)) = (2, 0))")),
            Str::from(format!(
                "SELECT max((1, (SELECT o.k + (SELECT {ovf}))) = (2, 0))"
            )),
            Str::from(format!(
                "SELECT max((1, (SELECT x + {ovf} FROM (SELECT o.k AS x))) = (2, 0))"
            )),
        ];
        for sql in deferred_cases.iter() {
            let (res, dq) = run_direct_with_outer(db, sql)?;
            assert!(matches!(res, Err(Error::Unsupported)));
            assert!(dq.uses_outer);
            assert!(dq.subqueries.len() >= 1);
            assert!(dq.subqueries[0].scope_ref == ScopeRef::Outer);
            let tk = dq.exprs[dq.subqueries[0].target.raw as usize].kind;
            assert!(
                matches!(tk, ExprKind::SetTest(st) if matches!(st.kind, TestKind::DeferredErr(Error::IntegerOverflow)))
            );
        }
        // `expr_scope_ref` follows `EXPR_HINT_LIFTED_IN` when `outer_result` rewrites
        // a lifted `.Membership` target to `.Bin` with otherwise constant operands.
        let mut lq = empty_query();
        let lhs = push_node(&mut lq, ExprKind::Lit(Val::Int(1)));
        let rhs = push_node(&mut lq, ExprKind::Lit(Val::Int(1)));
        let target = push_subquery(
            &mut lq,
            Str::lit("SELECT 1"),
            None,
            SubqueryKind::Membership(lhs, false),
            Vec::new(),
            false,
        );
        lq.subqueries[0].scope_ref = ScopeRef::Outer;
        lq.exprs[target.raw as usize].kind = ExprKind::Bin(ExprBin {
            lhs,
            rhs,
            op: CMP_EQ,
        });
        lq.exprs[target.raw as usize].hint |= EXPR_HINT_LIFTED_IN;
        assert!(expr_scope_ref(&lq, target, 0)? == ScopeRef::Outer);
        assert!(expr_scope_ref(&lq, lhs, MAX_EXPR_DEPTH - 1)? == ScopeRef::Empty);
        assert!(matches!(
            expr_scope_ref(&lq, lhs, MAX_EXPR_DEPTH),
            Err(Error::Unsupported)
        ));
        // Nested row-subquery targets visit the shared first probe once (avoiding 2^N walks)
        // on both unresolved `.Lit` and sentinel `.SetTest` nodes, while still visiting a distinct probe.
        for &sentinel in [false, true].iter() {
            let mut rq = empty_query();
            let mut cur = push_node(&mut rq, ExprKind::Lit(Val::Int(1)));
            rq.exprs[cur.raw as usize].from_outer = true;
            let zero = push_node(&mut rq, ExprKind::Lit(Val::Int(0)));
            for _ in 0u64..40 {
                let first = rq.args.len() as u64 as u32;
                rq.args.push(cur);
                rq.args.push(zero);
                let raw = RawSub {
                    sql: Str::lit("SELECT 1, 0"),
                    base: None,
                    uses: Vec::new(),
                    at: 0,
                    after_with: false,
                };
                let nxt = push_row_sub(
                    &mut rq,
                    raw,
                    cur,
                    RowSubSpec {
                        first,
                        count: 2,
                        op: 0,
                        negated: false,
                        swapped: false,
                        pair: 0,
                        arms: 0,
                    },
                );
                if sentinel {
                    rq.exprs[nxt.raw as usize].kind = ExprKind::SetTest(SetTest {
                        probe: cur,
                        id: u32::MAX,
                        kind: TestKind::In(false),
                    });
                }
                cur = nxt;
            }
            assert!(expr_scope_ref(&rq, cur, 0)? == ScopeRef::Outer);
            let first = rq.args.len() as u64 as u32;
            rq.args.push(zero);
            rq.args.push(zero);
            let raw = RawSub {
                sql: Str::lit("SELECT 1, 0"),
                base: None,
                uses: Vec::new(),
                at: 0,
                after_with: false,
            };
            let distinct = push_row_sub(
                &mut rq,
                raw,
                cur,
                RowSubSpec {
                    first,
                    count: 2,
                    op: 0,
                    negated: false,
                    swapped: false,
                    pair: 0,
                    arms: 0,
                },
            );
            if sentinel {
                rq.exprs[distinct.raw as usize].kind = ExprKind::SetTest(SetTest {
                    probe: cur,
                    id: u32::MAX,
                    kind: TestKind::In(false),
                });
            }
            assert!(expr_scope_ref(&rq, distinct, 0)? == ScopeRef::Outer);
        }
        Ok(())
    }
}

#[test]
fn derived_cte_and_view_real_columns_promote_compound_integers() -> TestResult {
    {
        let _fs = MemRoot::new();

        for &fp in ["1", "0"].iter() {
            let db = Database::open_writer(&format!("/sq_union_real_{fp}"), "")?;
            let mut db_scope = Scoped::new(db, Database::close);
            let db = &mut *db_scope;
            db.session.pager.fast_paths = fp == "1";
            let _ = db.exec("CREATE TABLE rf(x REAL); INSERT INTO rf VALUES(1.5);")?;
            let _ = db.exec("CREATE TABLE rf2(x REAL); INSERT INTO rf2 VALUES(2);")?;
            let _ = db.exec("CREATE TABLE ri(y INT); INSERT INTO ri VALUES(2);")?;
            let _ = db.exec("CREATE TABLE rn(n); INSERT INTO rn VALUES(4);")?;
            let _ = db.exec("CREATE VIEW vw AS SELECT x AS r FROM rf UNION ALL SELECT 2;")?;
            let cte_sql = "WITH w(r) AS (SELECT x FROM rf UNION SELECT 2) ";
            let cte = db.query(&format!("{cte_sql}SELECT r, typeof(r) FROM w ORDER BY r"))?;
            assert_eq!(cte.rows.len() as u64, 2);
            assert!(matches!(&cte.rows[1].vals[0], OwnedVal::Real(v0) if *v0 == 2.0));
            assert_eq!(
                &*tp_rows(db, &format!("{cte_sql}SELECT typeof(r) FROM w ORDER BY r")),
                "real;real"
            );
            let der_src = "(SELECT x AS r FROM rf UNION ALL SELECT y FROM ri)";
            let der = db.query(&format!("SELECT r, typeof(r) FROM {der_src} ORDER BY r"))?;
            assert_eq!(der.rows.len() as u64, 2);
            assert!(matches!(&der.rows[1].vals[0], OwnedVal::Real(v1) if *v1 == 2.0));
            assert_eq!(
                &*tp_rows(db, &format!("SELECT typeof(r) FROM {der_src} ORDER BY r")),
                "real;real"
            );
            let div = db.query(&format!("SELECT r / 4 FROM {der_src} ORDER BY r"))?;
            assert!(matches!(&div.rows[1].vals[0], OwnedVal::Real(dv) if *dv == 0.5));
            let rev_src = "(SELECT y AS r FROM ri UNION ALL SELECT x FROM rf)";
            let none_src = "(SELECT x AS r FROM rf UNION ALL SELECT n FROM rn)";
            let sub_src = "(SELECT x AS r FROM rf UNION ALL SELECT (SELECT 2))";
            let lit_first = "(SELECT 2 AS r UNION ALL SELECT x FROM rf)";
            let cases: &[(Str, Str)] = &[
                (
                    Str::lit("SELECT typeof(r) FROM vw ORDER BY r"),
                    Str::lit("real;real"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {lit_first} ORDER BY r")),
                    Str::lit("real;real"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT x AS r FROM rf2 UNION SELECT y FROM ri)",
                    ),
                    Str::lit("real"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT x AS r FROM rf2 INTERSECT SELECT y FROM ri)",
                    ),
                    Str::lit("real"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {rev_src} ORDER BY r")),
                    Str::lit("real;integer"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {none_src} ORDER BY r")),
                    Str::lit("real;integer"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT x AS r FROM rf UNION ALL SELECT '2') ORDER BY r",
                    ),
                    Str::lit("real;text"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {sub_src} ORDER BY r")),
                    Str::lit("real;integer"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT x + 0 AS r FROM rf UNION ALL SELECT 2) ORDER BY r",
                    ),
                    Str::lit("real;integer"),
                ),
                (
                    Str::lit(
                        "SELECT typeof((SELECT x FROM rf UNION ALL SELECT 2 LIMIT 1 OFFSET 1))",
                    ),
                    Str::lit("integer"),
                ),
            ];
            for (sql, want) in cases.iter() {
                assert_eq!(&*tp_rows(db, sql), &*want);
            }
            let mat_cte = "WITH w(r) AS MATERIALIZED (SELECT x FROM rf UNION ALL SELECT 2) ";
            assert_eq!(
                &*tp_rows(db, &format!("{mat_cte}SELECT typeof(r) FROM w ORDER BY r")),
                "real;real"
            );
            let null_first = "SELECT NULL AS r UNION ALL SELECT x FROM rf UNION ALL SELECT 2";
            assert_eq!(
                &*tp_rows(
                    db,
                    &format!("SELECT typeof(r) FROM ({null_first}) ORDER BY r")
                ),
                "null;real;real"
            );
            let mix_txt = "SELECT x AS r FROM rf UNION ALL SELECT 2 UNION ALL SELECT '3'";
            assert_eq!(
                &*tp_rows(db, &format!("SELECT typeof(r) FROM ({mix_txt}) ORDER BY r")),
                "real;integer;text"
            );
            let lit_src = "(SELECT x AS r FROM rf UNION ALL SELECT 2)";
            let sub_der = format!("SELECT typeof((SELECT r FROM {lit_src} LIMIT 1 OFFSET 1))");
            assert_eq!(&*tp_rows(db, &sub_der), "real");
            let j_sql = format!("SELECT typeof(w.r) FROM {lit_src} w JOIN ri ON w.r = ri.y");
            assert_eq!(&*tp_rows(db, &j_sql), "real");
            let g_sql =
                format!("SELECT typeof(w.r), count(*) FROM {lit_src} w GROUP BY w.r ORDER BY w.r");
            assert_eq!(&*tp_rows(db, &g_sql), "real,1;real,1");
            let c_sql = format!("SELECT (SELECT typeof(w.r)) FROM {lit_src} w ORDER BY w.r");
            assert_eq!(&*tp_rows(db, &c_sql), "real;real");
            // Top-level compound rows keep their integer storage class.
            let _ = db.exec("CREATE TABLE out_u(a);")?;
            let _ = db.exec("INSERT INTO out_u SELECT x FROM rf UNION ALL SELECT y FROM ri;")?;
            assert_eq!(
                &*tp_rows(db, "SELECT typeof(a) FROM out_u ORDER BY a"),
                "real;integer"
            );
            let raw = db.query("SELECT x FROM rf UNION ALL SELECT y FROM ri ORDER BY 1")?;
            assert!(matches!(&raw.rows[1].vals[0], OwnedVal::Int(ri_v) if *ri_v == 2));
            // Large integers round to REAL consistently on materialized CTE reads.
            let big_src = "SELECT x FROM rf UNION ALL SELECT 9007199254740993";
            let big_cte = format!("WITH w(r) AS MATERIALIZED ({big_src}) ");
            let big_q = format!("{big_cte}SELECT typeof(r) FROM w WHERE r = 9007199254740992");
            assert_eq!(&*tp_rows(db, &big_q), "real");
            // First-arm bare numeric CAST lowers to NUMERIC in compounds (not REAL),
            // while later-arm and COLLATE-wrapped CASTs retain REAL affinity.
            let cast_q = "SELECT typeof(r), r / 4 FROM ";
            let cast_first = "(SELECT CAST(1 AS REAL) AS r UNION ALL SELECT 2)";
            let cf = db.query(&format!("{cast_q}{cast_first} ORDER BY r"))?;
            assert_eq!(cf.rows.len() as u64, 2);
            assert!(matches!(&cf.rows[0].vals[1], OwnedVal::Real(cf0) if *cf0 == 0.25));
            assert!(matches!(&cf.rows[1].vals[1], OwnedVal::Int(cf1) if *cf1 == 0));
            assert_eq!(
                &*tp_rows(
                    db,
                    &format!("SELECT typeof(r) FROM {cast_first} ORDER BY r")
                ),
                "real;integer"
            );
            assert_eq!(
                &*tp_rows(db, &format!("SELECT r = '2' FROM {cast_first} WHERE r = 2")),
                "1"
            );
            let cast_second = "(SELECT 2 AS r UNION ALL SELECT CAST(1 AS REAL))";
            let cs = db.query(&format!("{cast_q}{cast_second} ORDER BY r"))?;
            assert_eq!(cs.rows.len() as u64, 2);
            assert!(matches!(&cs.rows[0].vals[1], OwnedVal::Real(cs0) if *cs0 == 0.25));
            assert!(matches!(&cs.rows[1].vals[1], OwnedVal::Real(cs1) if *cs1 == 0.5));
            assert_eq!(
                &*tp_rows(
                    db,
                    &format!("SELECT typeof(r) FROM {cast_second} ORDER BY r")
                ),
                "real;real"
            );
            let _ = db.exec("CREATE TABLE rnum(z NUMERIC); INSERT INTO rnum VALUES(2);")?;
            let _ = db.exec("CREATE TABLE rt(t TEXT); INSERT INTO rt VALUES('2');")?;
            let _ = db.exec("CREATE TABLE rb(b BLOB); INSERT INTO rb VALUES(2);")?;
            let _ =
                db.exec("CREATE VIEW vw_cast AS SELECT CAST(1 AS REAL) AS r UNION ALL SELECT 2;")?;
            let _ = db.exec("CREATE VIEW vw_v1 AS SELECT x AS r FROM rf UNION ALL VALUES (2);")?;
            let _ =
                db.exec("CREATE VIEW vw_v2 AS SELECT x AS r FROM rf UNION ALL VALUES (2), (3);")?;
            let _ =
                db.exec("CREATE VIEW vw_v2_first AS VALUES (2), (3) UNION ALL SELECT x FROM rf;")?;
            let c_union = "(SELECT CAST(1 AS REAL) AS r UNION SELECT 2)";
            let c_inter = "(SELECT CAST(2 AS REAL) AS r INTERSECT SELECT 2)";
            let c_except = "(SELECT CAST(1 AS REAL) AS r UNION ALL SELECT 2 EXCEPT SELECT 1)";
            let c_except2 = "(SELECT 2 AS r EXCEPT SELECT CAST(1 AS REAL))";
            let c_rf =
                "(SELECT CAST(1 AS REAL) AS r UNION ALL SELECT x FROM rf UNION ALL SELECT 2)";
            let c_coll = "(SELECT CAST(1 AS REAL) COLLATE BINARY AS r UNION ALL SELECT 2)";
            let c_sub = "(SELECT r FROM (SELECT CAST(1 AS REAL) AS r) UNION ALL SELECT 2)";
            let c_cte = "WITH w(r) AS (SELECT CAST(1 AS REAL) UNION ALL SELECT 2) ";
            let c_mcte = "WITH w(r) AS MATERIALIZED (SELECT CAST(1 AS REAL) UNION ALL SELECT 2) ";
            let v_cte1 = "WITH w(r) AS (SELECT x FROM rf UNION ALL VALUES (2)) ";
            let v_cte2 = "WITH w(r) AS (SELECT x FROM rf UNION ALL VALUES (2), (3)) ";
            let v_mcte2 = "WITH w(r) AS MATERIALIZED (SELECT x FROM rf UNION ALL VALUES (2), (3)) ";
            let v_cteu = "WITH w(r) AS (SELECT x FROM rf UNION VALUES (2), (3)) ";
            let v_ctei = "WITH w(r) AS (SELECT x FROM rf2 INTERSECT VALUES (2), (3)) ";
            let v_ctee = "WITH w(r) AS (VALUES (2), (3) EXCEPT SELECT x FROM rf) ";
            let v_first = "WITH w(r) AS (VALUES (2), (3) UNION ALL SELECT x FROM rf) ";
            let v_casti = "WITH w(r) AS (SELECT x FROM rf UNION ALL VALUES (CAST(2 AS INT)), (3)) ";
            let v_vc1 = "WITH w(r) AS (VALUES (CAST(1 AS REAL)), (2)) ";
            let v_vc2 = "WITH w(r) AS (VALUES (2), (CAST(1 AS REAL))) ";
            let v_2vc1 = "WITH w(r) AS (SELECT 2 UNION ALL VALUES (CAST(1 AS REAL)), (3)) ";
            let v_2vc2 = "WITH w(r) AS (SELECT 2 UNION ALL VALUES (3), (CAST(1 AS REAL))) ";
            let v_cr_b = "SELECT CAST(2 AS REAL) UNION ALL VALUES (3), (CAST(1 AS REAL))";
            let v_cr = format!("WITH w(r) AS ({v_cr_b}) ");
            let v_crm = format!("WITH w(r) AS MATERIALIZED ({v_cr_b}) ");
            let v_cr_f = "(SELECT CAST(2 AS REAL) AS r UNION ALL VALUES (3), (CAST(1 AS REAL)))";
            let v_cr_cf = "SELECT CAST(2 AS REAL) UNION ALL VALUES (CAST(1 AS REAL)), (3)";
            let v_cr_nc = "SELECT CAST(2 AS REAL) UNION ALL VALUES (NULL), (CAST(1 AS REAL)), (3)";
            let v_cr_col = "VALUES (CAST(1 AS REAL) COLLATE BINARY), (3)";
            let v_cr_col_w = format!("WITH w(r) AS (SELECT CAST(2 AS REAL) UNION ALL {v_cr_col}) ");
            let v_cr_u =
                "WITH w(r) AS (SELECT CAST(3 AS INT) UNION VALUES (3), (CAST(1 AS REAL))) ";
            let v_cr_i = "SELECT CAST(3 AS INT) INTERSECT VALUES (3), (CAST(1 AS REAL))";
            let v_cr_e = "SELECT CAST(2 AS INT) EXCEPT VALUES (3), (CAST(1 AS REAL))";
            let v_cr_3 = format!("WITH w(r) AS ({v_cr_b} UNION ALL SELECT 4) ");
            let v_cr_2v =
                format!("WITH w(r) AS ({v_cr_b} UNION ALL VALUES (5), (CAST(4 AS REAL))) ");
            let v_cr_t = "WITH w(r) AS (SELECT '2' UNION ALL VALUES (3), (CAST(1 AS REAL))) ";
            let v_cr_1 = "WITH w(r) AS (VALUES (3), (CAST(1 AS REAL)) UNION ALL SELECT '2') ";
            let v_cr_ri =
                "WITH w(r) AS (SELECT y FROM ri UNION ALL VALUES (3), (CAST(1 AS REAL))) ";
            let v_cr_s = "WITH w(r) AS (SELECT CAST(2 AS REAL) UNION ALL VALUES (3)) ";
            let v_cr_mc_b = "SELECT CAST(2 AS REAL), CAST(20 AS REAL) UNION ALL ";
            let v_cr_mc =
                format!("WITH w(a, b) AS ({v_cr_mc_b}VALUES (3, 10), (CAST(1 AS REAL), 30)) ");
            let v_rt = "WITH w(r) AS (SELECT 2 UNION ALL VALUES (3), (4)) ";
            let vw_cr_sql = "SELECT CAST(2 AS REAL) AS r UNION ALL VALUES (3), (CAST(1 AS REAL))";
            let _ = db.exec(&format!("CREATE VIEW vw_cr AS {vw_cr_sql};"))?;
            let v_tail_b = "SELECT 2 UNION ALL VALUES (3), (4) UNION ALL SELECT x FROM rf";
            let v_tail = format!("WITH w(r) AS ({v_tail_b}) ");
            let c_null = "(SELECT NULL AS r UNION ALL SELECT CAST(1 AS REAL) UNION ALL SELECT 2)";
            let rf_num = "(SELECT x AS r FROM rf UNION ALL SELECT z FROM rnum)";
            let num_rf = "(SELECT z AS r FROM rnum UNION ALL SELECT x FROM rf)";
            assert!(
                merge_col_affinity(
                    Affinity::None,
                    ColAffKind::AnyNull,
                    Affinity::Real,
                    ColAffKind::CastNum
                ) == (Affinity::Real, ColAffKind::Num)
            );
            assert!(
                merge_col_affinity(
                    Affinity::Integer,
                    ColAffKind::CastNum,
                    Affinity::None,
                    ColAffKind::Num
                ) == (Affinity::Numeric, ColAffKind::Num)
            );
            // Non-first multi-row VALUES is wrapped as a derived subquery in SQLite.
            // Outside WITH/VIEW, SQLite merges plain VALUES rows into one untyped run.
            // REAL combined with NUMERIC, TEXT, BLOB, and untyped columns.
            let r2_cases: &[(Str, Str)] = &[
                (
                    Str::from(format!("SELECT typeof(r) FROM {c_null} ORDER BY r")),
                    Str::lit("null;real;real"),
                ),
                (
                    Str::from(format!("{v_tail}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer;integer;integer"),
                ),
                (
                    Str::lit("SELECT typeof(r) FROM vw_cast ORDER BY r"),
                    Str::lit("real;integer"),
                ),
                (
                    Str::from(format!("{c_cte}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer"),
                ),
                (
                    Str::from(format!("{c_mcte}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {c_union} ORDER BY r")),
                    Str::lit("real;integer"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {c_inter} ORDER BY r")),
                    Str::lit("real"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {c_except} ORDER BY r")),
                    Str::lit("integer"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {c_except2} ORDER BY r")),
                    Str::lit("real"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {c_rf} ORDER BY r")),
                    Str::lit("real;real;integer"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {c_coll} ORDER BY r")),
                    Str::lit("real;real"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {c_sub} ORDER BY r")),
                    Str::lit("real;real"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT x AS r FROM rf UNION ALL VALUES (2)) ORDER BY r",
                    ),
                    Str::lit("real;real"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT x r FROM rf UNION ALL VALUES (2), (3)) ORDER BY r",
                    ),
                    Str::lit("real;integer;integer"),
                ),
                (
                    Str::from(format!("{v_cte1}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real"),
                ),
                (
                    Str::from(format!("{v_cte2}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer;integer"),
                ),
                (
                    Str::from(format!("{v_cte2}SELECT r = '2' FROM w WHERE r = 2")),
                    Str::lit("0"),
                ),
                (
                    Str::from(format!("{v_mcte2}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer;integer"),
                ),
                (
                    Str::from(format!("{v_cteu}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer;integer"),
                ),
                (
                    Str::from(format!("{v_ctei}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real"),
                ),
                (
                    Str::from(format!("{v_ctee}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real"),
                ),
                (
                    Str::from(format!("{v_first}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real;real"),
                ),
                (
                    Str::from(format!("{v_casti}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real;real"),
                ),
                (
                    Str::from(format!("{v_vc1}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer"),
                ),
                (
                    Str::from(format!("{v_vc2}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real"),
                ),
                (
                    Str::from(format!("{v_2vc1}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer;integer"),
                ),
                (
                    Str::from(format!("{v_2vc2}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real;real"),
                ),
                (
                    Str::from(format!("{v_cr}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real;real"),
                ),
                (
                    Str::from(format!("{v_crm}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real;real"),
                ),
                (
                    Str::lit("SELECT typeof(r) FROM vw_cr ORDER BY r"),
                    Str::lit("real;real;real"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {v_cr_f} ORDER BY r")),
                    Str::lit("real;real;integer"),
                ),
                (
                    Str::from(format!(
                        "WITH w(r) AS ({v_cr_cf}) SELECT typeof(r) FROM w ORDER BY r"
                    )),
                    Str::lit("real;real;integer"),
                ),
                (
                    Str::from(format!(
                        "WITH w(r) AS ({v_cr_nc}) SELECT typeof(r) FROM w ORDER BY r"
                    )),
                    Str::lit("null;real;real;real"),
                ),
                (
                    Str::from(format!("{v_cr_col_w}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real;real"),
                ),
                (
                    Str::from(format!("{v_cr_u}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real"),
                ),
                (
                    Str::from(format!(
                        "WITH w(r) AS ({v_cr_i}) SELECT typeof(r) FROM w ORDER BY r"
                    )),
                    Str::lit("integer"),
                ),
                (
                    Str::from(format!(
                        "WITH w(r) AS ({v_cr_e}) SELECT typeof(r) FROM w ORDER BY r"
                    )),
                    Str::lit("integer"),
                ),
                (
                    Str::from(format!("{v_cr_3}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real;real;integer"),
                ),
                (
                    Str::from(format!("{v_cr_2v}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real;real;real;real"),
                ),
                (
                    Str::from(format!("{v_cr_t}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;real;text"),
                ),
                (
                    Str::from(format!("{v_cr_1}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer;text"),
                ),
                (
                    Str::from(format!("{v_cr_ri}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer;real"),
                ),
                (
                    Str::from(format!("{v_cr_s}SELECT typeof(r) FROM w ORDER BY r")),
                    Str::lit("real;integer"),
                ),
                (
                    Str::from(format!(
                        "{v_cr_mc}SELECT typeof(a), typeof(b) FROM w ORDER BY a"
                    )),
                    Str::lit("real,integer;real,real;real,integer"),
                ),
                (
                    Str::from(format!("{v_rt}SELECT w.r = rt.t FROM w, rt WHERE w.r = 2")),
                    Str::lit("1"),
                ),
                (
                    Str::lit("SELECT typeof(r) FROM vw_v1 ORDER BY r"),
                    Str::lit("real;real"),
                ),
                (
                    Str::lit("SELECT typeof(r) FROM vw_v2 ORDER BY r"),
                    Str::lit("real;integer;integer"),
                ),
                (
                    Str::lit("SELECT r = '2' FROM vw_v2 WHERE r = 2"),
                    Str::lit("0"),
                ),
                (
                    Str::lit("SELECT typeof(column1) FROM vw_v2_first ORDER BY column1"),
                    Str::lit("real;real;real"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {rf_num} ORDER BY r")),
                    Str::lit("real;real"),
                ),
                (
                    Str::from(format!("SELECT typeof(r) FROM {num_rf} ORDER BY r")),
                    Str::lit("real;integer"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT x r FROM rf UNION ALL SELECT t FROM rt) ORDER BY r",
                    ),
                    Str::lit("real;text"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT x r FROM rf UNION ALL SELECT b FROM rb) ORDER BY r",
                    ),
                    Str::lit("real;integer"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT b r FROM rb UNION ALL SELECT x FROM rf) ORDER BY r",
                    ),
                    Str::lit("real;integer"),
                ),
                (
                    Str::lit(
                        "SELECT typeof(r) FROM (SELECT 2 AS r EXCEPT SELECT x FROM rf) ORDER BY r",
                    ),
                    Str::lit("real"),
                ),
            ];
            for (sql, want) in r2_cases.iter() {
                let got = tp_rows(db, sql);
                assert_eq!(&*format!("{sql} => {got}"), &*format!("{sql} => {want}"));
            }
            // Wrapped non-first multi-row VALUES promotes integers before combining rows,
            // including division, top-level WITH compounds, and 2^53+1 set comparisons.
            let cr = db.query(&format!("{v_cr}SELECT typeof(r), r / 4 FROM w ORDER BY r"))?;
            assert_eq!(cr.rows.len() as u64, 3);
            assert!(matches!(&cr.rows[0].vals[1], OwnedVal::Real(cr0) if *cr0 == 0.25));
            assert!(matches!(&cr.rows[1].vals[1], OwnedVal::Real(cr1) if *cr1 == 0.5));
            assert!(matches!(&cr.rows[2].vals[1], OwnedVal::Real(cr2) if *cr2 == 0.75));
            let cr_top_w = db.query(&format!("WITH d AS (SELECT 1) {v_cr_b}"))?;
            assert_eq!(cr_top_w.rows.len() as u64, 3);
            assert!(matches!(&cr_top_w.rows[1].vals[0], OwnedVal::Real(ctw) if *ctw == 3.0));
            let cr_top = db.query(v_cr_b)?;
            assert_eq!(cr_top.rows.len() as u64, 3);
            assert!(matches!(&cr_top.rows[1].vals[0], OwnedVal::Int(ct) if *ct == 3));
            let cr_top_col = db.query(&format!("SELECT CAST(2 AS REAL) UNION ALL {v_cr_col}"))?;
            assert_eq!(cr_top_col.rows.len() as u64, 3);
            assert!(matches!(&cr_top_col.rows[2].vals[0], OwnedVal::Real(ctc) if *ctc == 3.0));
            let big_v = "VALUES (9007199254740993), (CAST(1 AS REAL))";
            let big_i1 = format!("WITH d AS (SELECT 1) SELECT 9007199254740993 INTERSECT {big_v}");
            let big_i2 = format!("WITH d AS (SELECT 1) SELECT 9007199254740992 INTERSECT {big_v}");
            let big_e = format!("WITH d AS (SELECT 1) SELECT 9007199254740993 EXCEPT {big_v}");
            let big_u = "WITH d AS (SELECT 1) SELECT 3 UNION VALUES (3), (CAST(1 AS REAL))";
            assert_eq!(&*tp_rows(db, &big_i1), "");
            assert_eq!(&*tp_rows(db, &big_i2), "9007199254740992");
            assert_eq!(&*tp_rows(db, &big_e), "9007199254740993");
            let bu = db.query(big_u)?;
            assert_eq!(bu.rows.len() as u64, 2);
            assert!(matches!(&bu.rows[1].vals[0], OwnedVal::Real(bu1) if *bu1 == 3.0));
            let sc_w = "WITH d AS (SELECT 1) SELECT typeof((SELECT 2 WHERE 0 UNION ALL ";
            assert_eq!(
                &*tp_rows(db, &format!("{sc_w}VALUES (3), (CAST(1 AS REAL))))")),
                "real"
            );
        }
        Ok(())
    }
}

#[test]
fn correlated_subquery_folds_safe_affinity_bearing_outer_comparisons_for_index_seeks() -> TestResult
{
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/sq_corr_idx", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE xi(k INT, v INT); CREATE INDEX xik ON xi(k);")?;
        let _ = db.exec("CREATE TABLE xr(k REAL, v INT); CREATE INDEX xrk ON xr(k);")?;
        let _ = db.exec("CREATE TABLE xt(k TEXT, v INT); CREATE INDEX xtk ON xt(k);")?;
        let _ = db.exec("CREATE TABLE xb(k BLOB, v INT); CREATE INDEX xbk ON xb(k);")?;
        let _ = db.exec("CREATE TABLE xn(k, v INT); CREATE INDEX xnk ON xn(k);")?;
        let _ = db.exec("CREATE TABLE xp(id INTEGER PRIMARY KEY, v INT);")?;
        let _ = db.exec("CREATE TABLE xnc(k TEXT COLLATE NOCASE, v INT);")?;
        let _ = db.exec("CREATE INDEX xnck ON xnc(k);")?;
        let _ = db.exec("INSERT INTO xi VALUES(1,1),(1,10),(2,20);")?;
        let _ = db.exec("INSERT INTO xr VALUES(1.0,10),(1.5,15),(2.0,20);")?;
        let _ = db.exec("INSERT INTO xt VALUES('01',10),('1',20),('abc',30);")?;
        let _ = db.exec("INSERT INTO xb VALUES(1,10),('1',20),('01',30);")?;
        let _ = db.exec("INSERT INTO xn VALUES(1,10),('1',20),('01',30);")?;
        let _ = db.exec("INSERT INTO xp VALUES(1,1),(2,20);")?;
        let _ = db.exec("INSERT INTO xnc VALUES('Abc',99);")?;
        let s_i = "SELECT xi.v FROM xi WHERE xi.k = o.k AND xi.v = o.k";
        assert_plan(db, s_i, Affinity::Integer, OwnedVal::Int(1), Plan::IndexEq)?;
        assert_plan(db, s_i, Affinity::Real, OwnedVal::Real(1.0), Plan::IndexEq)?;
        assert_plan(
            db,
            s_i,
            Affinity::Text,
            OwnedVal::Text(own_bytes(b"01")),
            Plan::IndexEq,
        )?;
        let s_r = "SELECT xr.v FROM xr WHERE xr.k = o.k AND xr.v > 0";
        assert_plan(db, s_r, Affinity::Integer, OwnedVal::Int(1), Plan::IndexEq)?;
        let s_b = "SELECT xb.v FROM xb WHERE xb.k = o.k AND xb.v > 0";
        assert_plan(db, s_b, Affinity::Blob, OwnedVal::Int(1), Plan::IndexEq)?;
        assert_plan(
            db,
            s_b,
            Affinity::Text,
            OwnedVal::Text(own_bytes(b"1")),
            Plan::IndexEq,
        )?;
        assert_plan(
            db,
            s_b,
            Affinity::Integer,
            OwnedVal::Int(1),
            Plan::TableScan,
        )?;
        // Untyped column `xn.k` carries BLOB affinity in SQLite, so TEXT outer is safe.
        let s_n = "SELECT xn.v FROM xn WHERE xn.k = o.k AND xn.v > 0";
        assert_plan(db, s_n, Affinity::Blob, OwnedVal::Int(1), Plan::IndexEq)?;
        assert_plan(
            db,
            s_n,
            Affinity::Text,
            OwnedVal::Text(own_bytes(b"1")),
            Plan::IndexEq,
        )?;
        assert_plan(
            db,
            s_n,
            Affinity::Integer,
            OwnedVal::Int(1),
            Plan::TableScan,
        )?;
        assert!(folded_comparison_affinity(Affinity::None, Affinity::None) == Some(Affinity::None));
        assert!(folded_comparison_affinity(Affinity::None, Affinity::Blob) == Some(Affinity::None));
        assert!(folded_comparison_affinity(Affinity::None, Affinity::Text).is_none());
        assert!(folded_comparison_affinity(Affinity::None, Affinity::Integer).is_none());
        assert!(folded_comparison_affinity(Affinity::Text, Affinity::Integer).is_none());
        assert!(folded_comparison_affinity(Affinity::Text, Affinity::Text) == Some(Affinity::Blob));
        let s_t = "SELECT xt.v FROM xt WHERE xt.k = o.k AND xt.v > 0";
        assert_plan(
            db,
            s_t,
            Affinity::Text,
            OwnedVal::Text(own_bytes(b"abc")),
            Plan::IndexEq,
        )?;
        assert_plan(db, s_t, Affinity::Blob, OwnedVal::Int(1), Plan::IndexEq)?;
        assert_plan(
            db,
            s_t,
            Affinity::Integer,
            OwnedVal::Int(1),
            Plan::TableScan,
        )?;
        let s_p = "SELECT xp.v FROM xp WHERE xp.id = o.k AND xp.v = o.k";
        assert_plan(
            db,
            s_p,
            Affinity::Integer,
            OwnedVal::Int(2),
            Plan::RowidSeek(2),
        )?;
        let s_rng = "SELECT xi.v FROM xi WHERE xi.k BETWEEN o.k AND o.k";
        assert_plan(
            db,
            s_rng,
            Affinity::Integer,
            OwnedVal::Int(1),
            Plan::IndexRange,
        )?;
        let s_nc1 = "SELECT xnc.v FROM xnc WHERE xnc.k = o.k AND xnc.v > 0";
        assert_plan(
            db,
            s_nc1,
            Affinity::Text,
            OwnedVal::Text(own_bytes(b"abc")),
            Plan::IndexEq,
        )?;
        let s_nc2 = "SELECT xnc.v FROM xnc WHERE o.k = xnc.k AND xnc.v > 0";
        assert_plan(
            db,
            s_nc2,
            Affinity::Text,
            OwnedVal::Text(own_bytes(b"abc")),
            Plan::TableScan,
        )?;
        let s_eq_ord1 = "SELECT xt.v FROM xt WHERE xt.k > o.k AND xt.k = '1'";
        assert_plan(
            db,
            s_eq_ord1,
            Affinity::Text,
            OwnedVal::Text(own_bytes(b"0")),
            Plan::IndexEq,
        )?;
        let s_eq_ord2 = "SELECT xt.v FROM xt WHERE xt.k > '0' AND xt.k = o.k";
        assert_plan(
            db,
            s_eq_ord2,
            Affinity::Text,
            OwnedVal::Text(own_bytes(b"1")),
            Plan::IndexEq,
        )?;
        // End-to-end correlated affinity and collation parity with SQLite (two outer refs).
        let _ = db.exec("CREATE TABLE oi(k INT); INSERT INTO oi VALUES(1),(2);")?;
        let _ = db.exec("CREATE TABLE ot(k TEXT); INSERT INTO ot VALUES('01'),('1'),('abc');")?;
        let _ = db.exec("CREATE TABLE ob(k BLOB); INSERT INTO ob VALUES(1),('1'),('01');")?;
        let _ = db.exec("CREATE TABLE or1(k REAL); INSERT INTO or1 VALUES(1.0),(1.5),(2.0);")?;
        let _ = db.exec("CREATE TABLE xibig(k INT, v INT); CREATE INDEX xibigk ON xibig(k);")?;
        let _ = db.exec("INSERT INTO xibig VALUES(9007199254740992,1),(9007199254740993,2);")?;
        let _ = db.exec("CREATE TABLE orbig(k REAL);")?;
        let _ = db.exec("INSERT INTO orbig VALUES(9007199254740992.0);")?;
        let q0 = "SELECT oi.k, (SELECT xi.v FROM xi WHERE xi.k = oi.k AND xi.v = oi.k) ";
        assert_eq!(
            &*tp_rows(db, &format!("{q0}FROM oi ORDER BY oi.k")),
            "1,1;2,NULL"
        );
        let q1 = "SELECT ot.k, (SELECT xt.v FROM xt WHERE xt.k = ot.k AND ot.k IS NOT NULL) ";
        assert_eq!(
            &*tp_rows(db, &format!("{q1}FROM ot ORDER BY ot.k")),
            "01,10;1,20;abc,30"
        );
        let q2a = "SELECT xi.v FROM xi WHERE xi.k = ot.k AND ot.k IS NOT NULL ORDER BY xi.v";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT ot.k, ({q2a}) FROM ot ORDER BY ot.k")),
            "01,1;1,1;abc,NULL"
        );
        let q3a = "SELECT xt.v FROM xt WHERE xt.k = oi.k AND oi.k IS NOT NULL ORDER BY xt.v";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT oi.k, ({q3a}) FROM oi ORDER BY oi.k")),
            "1,10;2,NULL"
        );
        let q4a = "SELECT count(*) FROM xb WHERE xb.k = oi.k AND oi.k IS NOT NULL";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT oi.k, ({q4a}) FROM oi ORDER BY oi.k")),
            "1,3;2,0"
        );
        let q5a = "SELECT count(*) FROM xb WHERE xb.k = ot.k AND ot.k IS NOT NULL";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT ot.k, ({q5a}) FROM ot ORDER BY ot.k")),
            "01,1;1,1;abc,0"
        );
        let q6a = "SELECT count(*) FROM xb WHERE xb.k = ob.k AND ob.k IS NOT NULL";
        let q6b = format!("SELECT ob.k, typeof(ob.k), ({q6a}) FROM ob ORDER BY typeof(ob.k), ob.k");
        assert_eq!(&*tp_rows(db, &q6b), "1,integer,1;01,text,1;1,text,1");
        let q7a = "SELECT count(*) FROM xn WHERE xn.k = oi.k AND oi.k IS NOT NULL";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT oi.k, ({q7a}) FROM oi ORDER BY oi.k")),
            "1,3;2,0"
        );
        let q7b = "SELECT count(*) FROM xn WHERE xn.k = ot.k AND ot.k IS NOT NULL";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT ot.k, ({q7b}) FROM ot ORDER BY ot.k")),
            "01,1;1,1;abc,0"
        );
        let q8a = "SELECT xr.v FROM xr WHERE xr.k = oi.k AND oi.k IS NOT NULL";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT oi.k, ({q8a}) FROM oi ORDER BY oi.k")),
            "1,10;2,20"
        );
        let q9a = "SELECT xr.v FROM xr WHERE xr.k = ot.k AND ot.k IS NOT NULL";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT ot.k, ({q9a}) FROM ot ORDER BY ot.k")),
            "01,10;1,10;abc,NULL"
        );
        let q10a = "SELECT xi.v FROM xi WHERE xi.k = or1.k AND or1.k IS NOT NULL ORDER BY xi.v";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT ({q10a}) FROM or1 ORDER BY or1.k")),
            "1;NULL;20"
        );
        let q11a = "SELECT xnc.v FROM xnc WHERE xnc.k = ot.k AND ot.k IS NOT NULL";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT ot.k, ({q11a}) FROM ot ORDER BY ot.k")),
            "01,NULL;1,NULL;abc,99"
        );
        let q12a = "SELECT xnc.v FROM xnc WHERE ot.k = xnc.k AND ot.k IS NOT NULL";
        assert_eq!(
            &*tp_rows(db, &format!("SELECT ot.k, ({q12a}) FROM ot ORDER BY ot.k")),
            "01,NULL;1,NULL;abc,NULL"
        );
        let q13a = "SELECT count(*) FROM xt WHERE xt.k = w.k AND w.k IS NOT NULL";
        let q13b = format!("SELECT ({q13a}) FROM (SELECT k FROM ot UNION ALL SELECT 1) w");
        assert_eq!(&*tp_rows(db, &q13b), "1;1;1;0");
        let q14a = "SELECT count(*) FROM xt WHERE xt.k = w.k AND xt.k = '1' AND w.k IS NOT NULL";
        let q14b = format!("SELECT ({q14a}) FROM (SELECT k FROM ot UNION ALL SELECT 1) w");
        assert_eq!(&*tp_rows(db, &q14b), "0;1;0;0");
        let q15a = "SELECT count(*) FROM xibig WHERE xibig.k = orbig.k AND orbig.k IS NOT NULL";
        assert_eq!(&*tp_rows(db, &format!("SELECT ({q15a}) FROM orbig")), "1");
        Ok(())
    }
}

#[test]
fn find_sub_by_target_finds_sorted_targets_and_misses_gaps_and_bounds() -> TestResult {
    let mut q = empty_query();
    assert!(find_sub_by_target(&q, ExprId { raw: 0 }).is_none());
    let before = push_node(&mut q, ExprKind::Lit(Val::Int(1)));
    let mut targets: Vec<ExprId> = Vec::new();
    let mut gaps: Vec<ExprId> = Vec::new();
    for _ in 0u64..4000 {
        targets.push(push_subquery(
            &mut q,
            Str::lit("SELECT 1"),
            None,
            SubqueryKind::ScalarValue,
            Vec::new(),
            false,
        ));
        gaps.push(push_node(&mut q, ExprKind::Lit(Val::Int(2))));
    }
    assert!(find_sub_by_target(&q, before).is_none());
    assert!(find_sub_by_target(&q, ExprId { raw: u32::MAX }).is_none());
    for i in 0..targets.len() as u64 {
        assert!(find_sub_by_target(&q, targets[i as usize]) == Some(i));
        assert!(find_sub_by_target(&q, gaps[i as usize]).is_none());
    }
    Ok(())
}

#[test]
fn memoized_expr_eval_class_preserves_ep_hasfunc_and_alias_depth_bounds() -> TestResult {
    let mut q = empty_query();
    let one = push_node(&mut q, ExprKind::Lit(Val::Int(1)));
    let zero = push_node(&mut q, ExprKind::Lit(Val::Int(0)));
    q.syntax_ints.push(zero.raw);
    let fn_call = push_node(
        &mut q,
        ExprKind::Call(Call {
            func: Scalar::Core(CoreFn::Random),
            first: 0,
            count: 0,
        }),
    );
    let ca = q.args.len() as u64 as u32;
    for &id in [one, one, fn_call, one].iter() {
        q.args.push(id);
    }
    let bitnot = push_node(
        &mut q,
        ExprKind::Call(Call {
            func: Scalar::BitNot,
            first: ca,
            count: 1,
        }),
    );
    let alias_fn = push_node(&mut q, ExprKind::Alias(fn_call));
    let coll_fn = push_node(&mut q, ExprKind::Not(fn_call));
    q.exprs[coll_fn.raw as usize].collate = Some(Collation::Binary);
    let agg_n = push_node(&mut q, ExprKind::Agg(0));
    let arrow_n = push_node(
        &mut q,
        ExprKind::Bin(ExprBin {
            op: OP_ARROW,
            lhs: one,
            rhs: one,
        }),
    );
    let row_in = push_row_test(&mut q, one, ca, 2, TestKind::RowListIn(false, 1));
    let row_cmp = push_row_test(&mut q, one, ca, 2, TestKind::RowListCmp(CMP_EQ));
    let sub_mem = push_subquery(
        &mut q,
        Str::lit("SELECT 1"),
        None,
        SubqueryKind::Membership(fn_call, false),
        Vec::new(),
        false,
    );
    let mut sum94 = one;
    for _ in 0u64..93 {
        sum94 = push_node(
            &mut q,
            ExprKind::Bin(ExprBin {
                op: OP_ADD,
                lhs: sum94,
                rhs: one,
            }),
        );
    }
    let deep_mem = push_subquery(
        &mut q,
        Str::lit("SELECT 1"),
        None,
        SubqueryKind::Membership(sum94, false),
        Vec::new(),
        false,
    );
    q.exprs[deep_mem.raw as usize].kind = ExprKind::Lit(Val::Int(0));
    // Literal EP_HasFunc expectations plus deep-to-shallow AtLeast -> Exact parity.
    for &node in [one, bitnot, alias_fn, coll_fn, row_in, deep_mem].iter() {
        assert!(!expr_has_ep_func(&q, node, 0));
    }
    for &node in [fn_call, agg_n, arrow_n, row_cmp, sub_mem].iter() {
        assert!(expr_has_ep_func(&q, node, 0));
    }
    assert!(!expr_has_ep_func(&q, deep_mem, 1));
    assert!(expr_has_ep_func(&q, deep_mem, 2));
    let mut epm = std::collections::BTreeMap::new();
    for &d in [
        MAX_EXPR_DEPTH,
        MAX_EXPR_DEPTH - 1,
        MAX_EXPR_DEPTH - 2,
        2u32,
        1u32,
        0u32,
    ]
    .iter()
    {
        for &node in [
            one, fn_call, bitnot, alias_fn, coll_fn, agg_n, arrow_n, row_in, row_cmp, sub_mem,
            deep_mem,
        ]
        .iter()
        {
            assert!(
                ep_has_func_in(&q, node, d, EpCache::On, &mut epm) == expr_has_ep_func(&q, node, d)
            );
        }
    }
    let deep_not = {
        let kind = ExprKind::Not(push_node(&mut q, ExprKind::And(zero, deep_mem)));
        push_node(&mut q, kind)
    };
    assert!(matches!(
        expr_eval_class(&q, deep_not, false, false, 0),
        ExprEvalClass::Pure
    ));
    // Alias memo respects MAX_EXPR_DEPTH headroom without evicting the exact entry.
    let al_deep = push_node(&mut q, ExprKind::Alias(sum94));
    let mut am = eval_memo_new();
    assert!(matches!(
        expr_eval_class_in(&q, al_deep, false, false, 1, &mut am),
        ExprEvalClass::Pure
    ));
    assert!(matches!(
        expr_eval_class_in(&q, al_deep, false, false, 2, &mut am),
        ExprEvalClass::HasSub
    ));
    assert!(
        am.alias.get(&EvalKey::Expr(sum94.raw)).copied()
            == (Some(AliasMemo {
                cls: ExprEvalClass::Pure,
                rel_depth: 93
            }))
    );
    assert!(
        am.alias_cap
            .get(&EvalCapKey {
                key: EvalKey::Expr(sum94.raw),
                depth: 3
            })
            .copied()
            == Some(ExprEvalClass::HasSub)
    );
    assert!(matches!(
        expr_eval_class_in(&q, al_deep, false, false, 1, &mut am),
        ExprEvalClass::Pure
    ));
    let made = push_node(&mut q, ExprKind::And(alias_fn, zero));
    assert!(matches!(
        expr_eval_class(&q, made, false, false, 0),
        ExprEvalClass::LitZero
    ));
    let made = push_node(&mut q, ExprKind::And(row_in, zero));
    assert!(matches!(
        expr_eval_class(&q, made, false, false, 0),
        ExprEvalClass::LitZero
    ));
    let made = push_node(&mut q, ExprKind::And(fn_call, zero));
    assert!(matches!(
        expr_eval_class(&q, made, false, false, 0),
        ExprEvalClass::ConstFalse
    ));
    // coll_drops_sub skips dead child and empty RowListIn walks while keeping invalid SetTest .HasSub.
    let coll_sub = push_node(&mut q, ExprKind::Not(sub_mem));
    q.exprs[coll_sub.raw as usize].collate = Some(Collation::Binary);
    assert!(matches!(
        expr_eval_class(&q, coll_sub, false, true, 0),
        ExprEvalClass::Pure
    ));
    assert!(matches!(
        expr_eval_class(&q, coll_sub, false, false, 0),
        ExprEvalClass::HasSub
    ));
    let row_in0 = push_row_test(&mut q, one, ca, 2, TestKind::RowListIn(false, 0));
    q.exprs[row_in0.raw as usize].collate = Some(Collation::Binary);
    let mut rm = eval_memo_new();
    assert!(matches!(
        expr_eval_class_in(&q, row_in0, false, true, 0, &mut rm),
        ExprEvalClass::Pure
    ));
    assert_eq!(rm.ep_calls, 0);
    assert!(matches!(
        expr_eval_class(&q, row_in0, true, true, 0),
        ExprEvalClass::LitZero
    ));
    let bad_st = push_node(
        &mut q,
        ExprKind::SetTest(SetTest {
            probe: one,
            id: 999,
            kind: TestKind::RowListCmp(CMP_EQ),
        }),
    );
    q.exprs[bad_st.raw as usize].collate = Some(Collation::Binary);
    assert!(matches!(
        expr_eval_class(&q, bad_st, false, true, 0),
        ExprEvalClass::HasSub
    ));
    // Nested NOT (... AND 0) and repeated .Alias DAGs (incl. COLLATE and empty IN ()).
    let mut bq = empty_query();
    let b1 = push_node(&mut bq, ExprKind::Lit(Val::Int(1)));
    let b0 = push_node(&mut bq, ExprKind::Lit(Val::Int(0)));
    bq.syntax_ints.push(b0.raw);
    let af = bq.args.len() as u64 as u32;
    for _ in 0u64..8000 {
        let made = push_node(&mut bq, ExprKind::Lit(Val::Int(1)));
        bq.args.push(made);
    }
    let big_in = push_node(
        &mut bq,
        ExprKind::InList(InList {
            operand: b1,
            first: af,
            count: 8000,
            negated: false,
        }),
    );
    let mut cur = big_in;
    for _ in 0u64..45 {
        cur = {
            let kind = ExprKind::Not(push_node(&mut bq, ExprKind::And(cur, b0)));
            push_node(&mut bq, kind)
        };
    }
    let s_big = push_subquery(
        &mut bq,
        Str::lit("SELECT 1"),
        None,
        SubqueryKind::Membership(big_in, false),
        Vec::new(),
        false,
    );
    let and1 = push_node(&mut bq, ExprKind::And(s_big, b1));
    bq.exprs[and1.raw as usize].collate = Some(Collation::Binary);
    let al_c = {
        let kind = ExprKind::Alias(push_node(&mut bq, ExprKind::And(and1, b0)));
        push_node(&mut bq, kind)
    };
    let al_e = {
        let kind = ExprKind::Alias(push_node(&mut bq, ExprKind::And(s_big, b0)));
        push_node(&mut bq, kind)
    };
    let rfc = bq.args.len() as u64 as u32;
    for _ in 0u64..4000 {
        bq.args.push(al_c);
    }
    for _ in 0u64..4000 {
        bq.args.push(al_e);
    }
    let rep_c = push_node(
        &mut bq,
        ExprKind::InList(InList {
            operand: b1,
            first: rfc,
            count: 4000,
            negated: false,
        }),
    );
    let rep_e = push_node(
        &mut bq,
        ExprKind::InList(InList {
            operand: b1,
            first: rfc + 4000,
            count: 4000,
            negated: false,
        }),
    );
    let rep_e0 = push_node(
        &mut bq,
        ExprKind::InList(InList {
            operand: rep_e,
            first: 0,
            count: 0,
            negated: false,
        }),
    );
    assert!(matches!(
        expr_eval_class(&bq, cur, false, false, 0),
        ExprEvalClass::Pure
    ));
    assert!(matches!(
        expr_eval_class(&bq, rep_c, false, false, 0),
        ExprEvalClass::Pure
    ));
    assert!(matches!(
        expr_eval_class(&bq, rep_e, false, false, 0),
        ExprEvalClass::Pure
    ));
    assert!(matches!(
        expr_eval_class(&bq, rep_e0, false, false, 0),
        ExprEvalClass::LitZero
    ));
    // Shallow-cloned BETWEEN and RowListBetween alias spines from mark_between_cond share subtrees/args.
    let bet = push_node(
        &mut bq,
        ExprKind::Between(BetweenArg {
            operand: b1,
            lo: b0,
            hi: b1,
            negated: false,
        }),
    );
    let bet_and = push_node(&mut bq, ExprKind::And(bet, big_in));
    let rbf = bq.args.len() as u64 as u32;
    for _ in 0u64..1500 {
        bq.args.push(b1);
    }
    let rbet = push_row_test(&mut bq, b1, rbf, 500, TestKind::RowListBetween(false));
    let rbet_and = push_node(&mut bq, ExprKind::And(rbet, b0));
    let cf = bq.args.len() as u64 as u32;
    for _ in 0u64..4000 {
        let made = push_node(&mut bq, ExprKind::Alias(bet_and));
        bq.args.push(made);
        bq.args.push(b1);
    }
    let rcf = bq.args.len() as u64 as u32;
    for _ in 0u64..1000 {
        let made = push_node(&mut bq, ExprKind::Alias(rbet_and));
        bq.args.push(made);
        bq.args.push(b1);
    }
    let case_bet = push_node(
        &mut bq,
        ExprKind::Call(Call {
            func: Scalar::SearchedCase,
            first: cf,
            count: 8000,
        }),
    );
    let case_rbet = push_node(
        &mut bq,
        ExprKind::Call(Call {
            func: Scalar::SearchedCase,
            first: rcf,
            count: 2000,
        }),
    );
    mark_between_cond(&mut bq);
    let ExprKind::Alias(t0) = bq.exprs[bq.args[cf as usize].raw as usize].kind else {
        return Err(Error::Corrupt.into());
    };
    let ExprKind::Alias(t1) = bq.exprs[bq.args[(cf + 2) as usize].raw as usize].kind else {
        return Err(Error::Corrupt.into());
    };
    assert!(t0.raw != t1.raw);
    let mut cm = eval_memo_new();
    assert!(matches!(
        expr_eval_class_in(&bq, case_bet, false, false, 0, &mut cm),
        ExprEvalClass::Pure
    ));
    assert!(
        cm.alias.get(&EvalKey::Expr(big_in.raw)).copied()
            == (Some(AliasMemo {
                cls: ExprEvalClass::Pure,
                rel_depth: 1
            }))
    );
    assert!(matches!(
        cm.alias.get(&EvalKey::Expr(b1.raw)).copied(),
        None
    ));
    assert!(matches!(
        expr_eval_class_in(&bq, case_rbet, false, false, 0, &mut cm),
        ExprEvalClass::Pure
    ));
    let rkey = EvalKey::RowArgs(b1.raw, rbf, 1500);
    assert!(
        cm.alias.get(&rkey).copied()
            == (Some(AliasMemo {
                cls: ExprEvalClass::Pure,
                rel_depth: 1
            }))
    );
    assert!(cm.ep.get(&rkey).copied() == Some(EpMemo::Exact(1)));
    // Collated RowListBetween with coll_drops_sub must not poison an uncollated clone sharing args.
    let cbf = bq.args.len() as u64 as u32;
    for &id in [s_big, b1, b1, b1, b1, b1].iter() {
        bq.args.push(id);
    }
    let rb_c = push_row_test(&mut bq, s_big, cbf, 2, TestKind::RowListBetween(false));
    bq.exprs[rb_c.raw as usize].collate = Some(Collation::Binary);
    let rb_u = push_row_test(&mut bq, s_big, cbf, 2, TestKind::RowListBetween(false));
    let mut dm = eval_memo_new();
    let made = push_node(&mut bq, ExprKind::Alias(rb_c));
    assert!(matches!(
        expr_eval_class_in(&bq, made, false, true, 0, &mut dm),
        ExprEvalClass::Pure
    ));
    let made = push_node(&mut bq, ExprKind::Alias(rb_u));
    assert!(matches!(
        expr_eval_class_in(&bq, made, false, true, 0, &mut dm),
        ExprEvalClass::HasSub
    ));
    Ok(())
}
