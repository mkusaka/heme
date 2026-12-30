use crate::*;

// UPDATE/DELETE subqueries: WHERE eligibility is snapshotted before any row
// mutates. Uncorrelated children are evaluated once on first use; correlated
// children bind outer columns with their declared affinity and collation.
#[derive(Debug)]
pub struct SubCacheEntry {
    pub cached: bool,
    pub correlated: bool,
    pub exists: bool,
    pub has_scalar: bool,
    pub scalar_json: bool,
    pub affine: Affinity,
    pub coll: Collation,
    pub coll_explicit: bool,
    pub scalar: OwnedVal,
    pub values: Vec<OwnedVal>,
    pub width: u32,
    pub cols_aff: Vec<Affinity>,
    pub cols_coll: Vec<Collation>,
    pub cols_explicit: Vec<bool>,
    pub compound_rhs: bool,
    pub deferred_err: Option<Error>,
    pub template: Option<Query>,
    pub resolved_write: Option<Query>,
    pub meta_ready: bool,
    pub is_empty_in: bool,
    pub can_defer: bool,
}

pub fn empty_sub_entry() -> SubCacheEntry {
    SubCacheEntry {
        cached: false,
        correlated: false,
        exists: false,
        has_scalar: false,
        affine: Affinity::None,
        coll: Collation::Binary,
        scalar: OwnedVal::Null,
        values: Vec::new(),
        scalar_json: false,
        coll_explicit: false,
        width: 0,
        cols_aff: Vec::new(),
        cols_coll: Vec::new(),
        cols_explicit: Vec::new(),
        compound_rhs: false,
        deferred_err: None,
        template: None,
        resolved_write: None,
        meta_ready: false,
        is_empty_in: false,
        can_defer: false,
    }
}

pub fn parse_deferred_parts(
    sql: &str,
    base: Option<u64>,
    uses: &[SlotUse],
) -> Result<Query, Error> {
    if let Some(b) = base {
        let parsed = parse_read(
            sql.as_bytes(),
            &[],
            Some(SlotSource {
                uses,
                base: Some(b),
            }),
        )?;
        return Ok(parsed);
    }
    parse_select(sql)
}

pub fn parse_deferred_child(sub: &Subquery) -> Result<Query, Error> {
    parse_deferred_parts(&sub.sql, sub.base, &sub.uses)
}

pub fn copy_owned_values(values: &[OwnedVal]) -> Vec<OwnedVal> {
    let mut out: Vec<OwnedVal> = Vec::new();
    for v in values.iter() {
        out.push(v.clone());
    }
    out
}

/// After binding has resolved GROUP BY ordinals, HAVING and result aliases,
/// make EXISTS projections constant so they are never evaluated at execution.
pub fn suppress_exists_projection(q: &mut Query) {
    if (q.distinct && q.has_offset && q.limit != Some(0)) || has_win(q) {
        return;
    }
    q.order.clear();
    let n = q.cols.len() as u64;
    for i in 0..n {
        let lit = push_node(q, ExprKind::Lit(Val::Int(1)));
        q.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        q.cols[i as usize].expr = lit;
        q.cols[i as usize].is_star = false;
    }
    q.projected = q.exprs.len() as u64;
}

pub fn propagate_deferred_values(q: &mut Query, values: &[OwnedVal]) {
    for subquery in q.subqueries.iter_mut() {
        subquery.values = copy_owned_values(values);
    }
    for source in q.sources.iter_mut() {
        if !source.sql.is_empty() {
            source.values = copy_owned_values(values);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ChildRun {
    pub describe_only: bool,
    pub no_values_merge: bool,
}

pub fn prepare_child_template(
    sql: &str,
    base: Option<u64>,
    uses: &[SlotUse],
    values: &[OwnedVal],
    kind: SubqueryKind,
) -> Result<Query, Error> {
    let mut parsed = parse_deferred_parts(sql, base, uses)?;
    if base.is_some() {
        resolve_operands(&mut parsed, values)?;
    }
    if !values.is_empty() {
        propagate_deferred_values(&mut parsed, values);
    }
    if matches!(kind, SubqueryKind::Exists) || matches!(kind, SubqueryKind::ScalarValue) {
        clamp_single_row(&mut parsed);
    }
    Ok(parsed)
}

pub fn exec_child_query(
    p: &mut Pager,
    cat: &Catalog,
    mut parsed: Query,
    outer: &Option<OuterScope>,
    kind: SubqueryKind,
    opts: ChildRun,
    hash_key: SipKey,
    rel: &mut Relation,
) -> Result<(), Error> {
    parsed.outer = outer.clone();
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        describe_only: opts.describe_only,
        no_values_merge: opts.no_values_merge,
        outer: outer.clone(),
        hash_key,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        pass: ReadPass::Direct,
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
    let mut sink = Output::memory();
    let exists_only = matches!(kind, SubqueryKind::Exists);
    let _ = run_query(
        p,
        &mut parsed,
        &cat.schema,
        &mut env,
        Run {
            destination: Destination::Typed,
            depth: 1,
            exists_only,
            header: false,
            pull: false,
            trusted_indexes: false,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        rel,
        &mut sink,
    )?;
    Ok(())
}

pub fn ensure_child_template(
    sub: &Subquery,
    fetch_kind: SubqueryKind,
    tmpl: &mut Option<Query>,
) -> Result<(), Error> {
    if tmpl.is_none() {
        *tmpl = Some(prepare_child_template(
            &sub.sql,
            sub.base,
            &sub.uses,
            &sub.values,
            fetch_kind,
        )?);
    };
    Ok(())
}

pub fn run_cached_child(
    p: &mut Pager,
    cat: &Catalog,
    sub: &Subquery,
    outer: &Option<OuterScope>,
    fetch_kind: SubqueryKind,
    opts: ChildRun,
    hash_key: SipKey,
    tmpl: &mut Option<Query>,
    rel: &mut Relation,
) -> Result<(), Error> {
    ensure_child_template(sub, fetch_kind, tmpl)?;
    let Some(tq) = tmpl else {
        return Err(Error::Corrupt);
    };
    exec_child_query(p, cat, tq.clone(), outer, fetch_kind, opts, hash_key, rel)
}

pub fn deferred_plain_entry_cached(
    p: &mut Pager,
    cat: &Catalog,
    sub: &Subquery,
    outer: &Option<OuterScope>,
    fetch_kind: SubqueryKind,
    can_defer: bool,
    hash_key: SipKey,
    tmpl: &mut Option<Query>,
) -> Result<SubCacheEntry, Error> {
    let mut rel = relation();
    let res = run_cached_child(
        p,
        cat,
        sub,
        outer,
        fetch_kind,
        ChildRun {
            no_values_merge: sub.after_with,
            describe_only: false,
        },
        hash_key,
        tmpl,
        &mut rel,
    );
    match res {
        Ok(_) => entry_from_relation(sub.kind, &mut rel),
        Err(err) => {
            if can_defer && is_deferrable_sub_err(err) {
                if rel.cols.is_empty() {
                    let mut drel = relation();
                    run_cached_child(
                        p,
                        cat,
                        sub,
                        outer,
                        fetch_kind,
                        ChildRun {
                            describe_only: true,
                            no_values_merge: sub.after_with,
                        },
                        hash_key,
                        tmpl,
                        &mut drel,
                    )?;
                    rel = drel;
                }
                if !rel.cols.is_empty() {
                    if !matches!(sub.kind, SubqueryKind::Exists) && rel.cols.len() != 1 {
                        return Err(Error::Unsupported);
                    }
                    let mut e = empty_sub_entry();
                    e.cached = true;
                    e.affine = rel_in_aff(&rel, 0);
                    e.deferred_err = Some(err);
                    return Ok(e);
                }
            }
            Err(err)
        }
    }
}

pub fn entry_from_relation(kind: SubqueryKind, rel: &mut Relation) -> Result<SubCacheEntry, Error> {
    let mut e = empty_sub_entry();
    e.cached = true;
    if !rel.cols.is_empty() {
        if matches!(kind, SubqueryKind::Membership(..)) && rel_in_has_agg_ep(rel, 0) {
            return Err(Error::Unsupported);
        }
        e.coll = if matches!(kind, SubqueryKind::Membership(..)) {
            rel_in_coll(rel, 0)
        } else {
            rel.cols[0].coll
        };
        e.coll_explicit = if matches!(kind, SubqueryKind::Membership(..)) {
            rel_in_explicit(rel, 0)
        } else {
            false
        };
    }
    match kind {
        SubqueryKind::Exists => {
            e.exists = !rel.rows.is_empty();
        }
        SubqueryKind::ScalarValue => {
            if rel.cols.len() != 1 {
                return Err(Error::Unsupported);
            }
            e.affine = rel_in_aff(rel, 0);
            if !rel.rows.is_empty() {
                e.has_scalar = true;
                e.scalar_json = rel.rows[0].col0_json;
                e.scalar = std::mem::replace(&mut rel.rows[0].vals[0], OwnedVal::Null);
            }
        }
        SubqueryKind::Membership(_, _) => {
            if rel.cols.len() != 1 {
                return Err(Error::Unsupported);
            }
            e.affine = rel_in_aff(rel, 0);
            let nrows = rel.rows.len() as u64;
            e.values = Vec::with_capacity(nrows as usize);
            for r in 0..nrows {
                e.values.push(std::mem::replace(
                    &mut rel.rows[r as usize].vals[0],
                    OwnedVal::Null,
                ));
            }
        }
    }
    Ok(e)
}

pub fn init_sub_cache(correlated: &[bool]) -> Vec<SubCacheEntry> {
    let mut out: Vec<SubCacheEntry> = Vec::new();
    for &flag in correlated.iter() {
        let mut entry = empty_sub_entry();
        entry.correlated = flag;
        out.push(entry);
    }
    out
}

pub fn set_membership(
    q: &mut Query,
    target: ExprId,
    operand: ExprId,
    negated: bool,
    aff: Affinity,
    coll: Collation,
    keys: Vec<Val>,
) {
    let id = q.sets.len() as u64 as u32;
    q.sets.push(Membership {
        keys,
        payload: Vec::new(),
        index: SecureMap::with_key(default_hash_key()),
        has_null: false,
        aff,
        coll,
        inner_first: false,
        payload_json: Vec::new(),
        errs: Vec::new(),
        row_errs: Vec::new(),
        poison_keys: Vec::new(),
        poison_errs: Vec::new(),
        int_set: IntSet {
            bits: Vec::new(),
            min: 0,
            span: 0,
            keys: Vec::new(),
            occ: Vec::new(),
            mask: 0,
            len: 0,
            active: false,
            hash_key: default_hash_key(),
        },
        coll_explicit: false,
        probe_mode: KeyCoercion::Direct,
        width: 1,
        probe_first: 0,
        deferred_args: 0,
        cols_aff: Vec::new(),
        cols_coll: Vec::new(),
        cols_explicit: Vec::new(),
        compound_rhs: false,
        between_mode: BetweenMode::Value,
        null_rows: Vec::new(),
        hash_key: default_hash_key(),
    });
    q.exprs[target.raw as usize].kind = ExprKind::SetTest(SetTest {
        probe: operand,
        id,
        kind: TestKind::In(negated),
    });
}

pub fn row_entry_from_relation(sub: &Subquery, rel: &mut Relation) -> Result<SubCacheEntry, Error> {
    let k: u64 = if sub.row_pair != 0 {
        rel.cols.len() as u64
    } else {
        sub.row_count as u64
    };
    if sub.row_pair == 0 && rel.cols.len() as u64 != k {
        return Err(Error::Sql(sub.row_at as u64));
    }
    let mut e = empty_sub_entry();
    e.cached = true;
    e.width = k as u32;
    e.compound_rhs = rel.is_compound;
    let is_row_in = sub.row_pair != 1 && sub.row_op == 0;
    for j in 0..k {
        if is_row_in && rel_in_has_agg_ep(rel, j) {
            return Err(Error::Unsupported);
        }
        e.cols_aff.push(rel_in_aff(rel, j));
        e.cols_coll.push(rel_in_coll(rel, j));
        e.cols_explicit.push(rel_in_explicit(rel, j));
    }
    let nrows = rel.rows.len() as u64;
    if is_row_in {
        e.values = Vec::with_capacity((nrows * k) as usize);
        for r in 0..nrows {
            for j in 0..k {
                e.values.push(std::mem::replace(
                    &mut rel.rows[r as usize].vals[j as usize],
                    OwnedVal::Null,
                ));
            }
        }
    } else if nrows > 0 {
        e.values = Vec::with_capacity(k as usize);
        for j in 0..k {
            e.values.push(std::mem::replace(
                &mut rel.rows[0].vals[j as usize],
                OwnedVal::Null,
            ));
        }
    }
    Ok(e)
}

pub fn apply_row_entry(
    q: &mut Query,
    sub: &Subquery,
    target: ExprId,
    entry: &SubCacheEntry,
) -> Result<(), Error> {
    let mut keys: Vec<Val> = Vec::new();
    for item in entry.values.iter() {
        keys.push(subquery_value(item, &mut q.lits)?);
    }
    if sub.row_op == ROW_OP_ASSIGN {
        let base = sub.row_first as u64;
        let count = sub.row_count as u64;
        if !expr_args_in_bounds(q.args.len() as u64, base, count) {
            return Err(Error::Corrupt);
        }
        for j in 0..count as usize {
            let dst = q.args[base as usize + j];
            let node = q.exprs.get_mut(dst.raw as usize).ok_or(Error::Corrupt)?;
            node.kind = ExprKind::Lit(keys.get(j).copied().unwrap_or(Val::Null));
        }
        return Ok(());
    }
    let probe = match sub.kind {
        SubqueryKind::Membership(op, _) => op,
        _ => sub.probe,
    };
    if sub.row_pair == 1 {
        let id = q.sets.len() as u64 as u32;
        q.sets.push(Membership {
            keys,
            payload: Vec::new(),
            index: SecureMap::with_key(default_hash_key()),
            has_null: false,
            aff: Affinity::None,
            coll: Collation::Binary,
            inner_first: false,
            width: entry.width,
            probe_first: 0,
            cols_aff: entry.cols_aff.clone(),
            cols_coll: Vec::new(),
            compound_rhs: entry.compound_rhs,
            payload_json: Vec::new(),
            errs: Vec::new(),
            row_errs: Vec::new(),
            poison_keys: Vec::new(),
            poison_errs: Vec::new(),
            int_set: IntSet {
                bits: Vec::new(),
                min: 0,
                span: 0,
                keys: Vec::new(),
                occ: Vec::new(),
                mask: 0,
                len: 0,
                active: false,
                hash_key: default_hash_key(),
            },
            coll_explicit: false,
            probe_mode: KeyCoercion::Direct,
            deferred_args: 0,
            cols_explicit: Vec::new(),
            between_mode: BetweenMode::Value,
            null_rows: Vec::new(),
            hash_key: default_hash_key(),
        });
        q.exprs[target.raw as usize].kind = ExprKind::SetTest(SetTest {
            probe,
            id,
            kind: TestKind::RowHold,
        });
        return Ok(());
    }
    if sub.row_pair == 2 {
        let ExprKind::SetTest(lhs_st) = q.exprs[sub.row_first as u64 as usize].kind else {
            return Err(Error::Corrupt);
        };
        if !matches!(lhs_st.kind, TestKind::RowHold) {
            return Err(Error::Corrupt);
        }
        let k = q.sets[lhs_st.id as usize].width as u64;
        if entry.width as u64 != k {
            return Err(Error::Sql(sub.row_at as u64));
        }
        let lhs_set = &q.sets[lhs_st.id as usize];
        let aff_mode = if lhs_set.compound_rhs || entry.compound_rhs {
            RowAffMode::Combined
        } else {
            RowAffMode::Side
        };
        let lits = &q.lits;
        let res = if sub.row_op != 0 {
            eval_row_pair_cmp(
                sub.row_op,
                k,
                &lhs_set.keys,
                &lhs_set.cols_aff,
                &keys,
                &entry.cols_aff,
                lits,
                RowAffMode::Side,
            )
        } else {
            eval_row_pair_in(
                sub.row_swapped,
                k,
                &lhs_set.keys,
                &lhs_set.cols_aff,
                &keys,
                &entry.cols_aff,
                &entry.cols_coll,
                lits,
                aff_mode,
            )
        };
        q.exprs[target.raw as usize].kind = ExprKind::Lit(res);
        return Ok(());
    }
    let id = q.sets.len() as u64 as u32;
    let out_kind = if sub.row_op == 0 {
        let neg = match sub.kind {
            SubqueryKind::Membership(_, n) => n,
            _ => false,
        };
        TestKind::RowSubIn(neg)
    } else if sub.row_op == ROW_OP_BETWEEN {
        TestKind::RowSubBetween(sub.row_swapped)
    } else if sub.row_op == ROW_OP_CASE {
        TestKind::RowSubCase(sub.row_arms)
    } else {
        TestKind::RowSubCmp(sub.row_op, sub.row_swapped)
    };
    q.sets.push(Membership {
        keys,
        payload: Vec::new(),
        index: SecureMap::with_key(default_hash_key()),
        has_null: false,
        aff: Affinity::None,
        coll: Collation::Binary,
        inner_first: false,
        width: sub.row_count,
        probe_first: sub.row_first,
        cols_aff: entry.cols_aff.clone(),
        cols_coll: entry.cols_coll.clone(),
        cols_explicit: entry.cols_explicit.clone(),
        compound_rhs: entry.compound_rhs,
        payload_json: Vec::new(),
        errs: Vec::new(),
        row_errs: Vec::new(),
        poison_keys: Vec::new(),
        poison_errs: Vec::new(),
        int_set: IntSet {
            bits: Vec::new(),
            min: 0,
            span: 0,
            keys: Vec::new(),
            occ: Vec::new(),
            mask: 0,
            len: 0,
            active: false,
            hash_key: default_hash_key(),
        },
        coll_explicit: false,
        probe_mode: KeyCoercion::Direct,
        deferred_args: 0,
        between_mode: BetweenMode::Value,
        null_rows: Vec::new(),
        hash_key: default_hash_key(),
    });
    q.exprs[target.raw as usize].kind = ExprKind::SetTest(SetTest {
        probe,
        id,
        kind: out_kind,
    });
    Ok(())
}

pub fn apply_entry(
    q: &mut Query,
    target: ExprId,
    probe: ExprId,
    kind: SubqueryKind,
    entry: &SubCacheEntry,
) -> Result<(), Error> {
    if let Some(err) = entry.deferred_err {
        bind_deferred_err(q, target, probe, kind, entry.affine, err);
        return Ok(());
    }
    match kind {
        SubqueryKind::Exists => {
            q.exprs[target.raw as usize].kind = ExprKind::Lit(truth_int(entry.exists));
            q.exprs[target.raw as usize].json_lit = JsonLit::None;
            Ok(())
        }
        SubqueryKind::ScalarValue => {
            let v = if entry.has_scalar {
                subquery_value(&entry.scalar, &mut q.lits)?
            } else {
                Val::Null
            };
            q.exprs[target.raw as usize].kind = ExprKind::Lit(v);
            q.exprs[target.raw as usize].json_lit =
                if entry.has_scalar && entry.scalar_json && matches!(v, Val::LitText { .. }) {
                    JsonLit::Tvf
                } else {
                    JsonLit::None
                };
            q.exprs[target.raw as usize].affinity = entry.affine;
            q.exprs[target.raw as usize].hint |= EXPR_HINT_SCALAR_SUB;
            Ok(())
        }
        SubqueryKind::Membership(operand, negated) => {
            let mut keys: Vec<Val> = Vec::new();
            for item in entry.values.iter() {
                keys.push(subquery_value(item, &mut q.lits)?);
            }
            set_membership(q, target, operand, negated, entry.affine, entry.coll, keys);
            let last = q.sets.len() - 1;
            q.sets[last].coll_explicit = entry.coll_explicit;
            Ok(())
        }
    }
}

pub fn expr_reaches(q: &Query, e: ExprId, target: ExprId, depth: u32) -> bool {
    expr_matches_mode(q, e, depth, ExprScanMode::Reaches(target))
}

pub fn filter_mask(q: &Query) -> Vec<bool> {
    let mut mask: Vec<bool> = Vec::new();
    for sub in q.subqueries.iter() {
        let hit = match q.filter {
            Some(e) => expr_reaches(q, e, sub.target, 0),
            None => false,
        };
        mask.push(hit);
    }
    let mut progress = true;
    while progress {
        progress = false;
        for i in 0..q.subqueries.len() as u64 {
            if !mask[i as usize] {
                continue;
            }
            if q.subqueries[i as usize].row_pair == 2
                && let Some(j) = find_sub_by_target(
                    q,
                    ExprId {
                        raw: q.subqueries[i as usize].row_first,
                    },
                )
                && !mask[j as usize]
            {
                mask[j as usize] = true;
                progress = true;
            }
            let SubqueryKind::Membership(operand, _) = q.subqueries[i as usize].kind else {
                continue;
            };
            let rn = sub_arg_count(&q.subqueries[i as usize]);
            let rbase = q.subqueries[i as usize].row_first as u64;
            for j in 0..q.subqueries.len() as u64 {
                if mask[j as usize] {
                    continue;
                }
                let mut hit = expr_reaches(q, operand, q.subqueries[j as usize].target, 0);
                if !hit {
                    for k in 0..rn {
                        if expr_reaches(
                            q,
                            q.args[(rbase + k) as usize],
                            q.subqueries[j as usize].target,
                            0,
                        ) {
                            hit = true;
                            break;
                        }
                    }
                }
                if hit {
                    mask[j as usize] = true;
                    progress = true;
                }
            }
        }
    }
    mask
}

pub fn outer_target_name(t: &Table, alias: &Option<Str>) -> Str {
    match alias {
        Some(a) => a.to_text(),
        None => t.name.to_text(),
    }
}

pub fn make_outer(t: &Table, alias: &Option<Str>, row: &WriteRow) -> OuterScope {
    OuterScope {
        name: Some(outer_target_name(t, alias)),
        cols: t.cols.clone(),
        vals: row.vals.clone(),
        rowid: row.id,
        without_rowid: t.without_rowid,
        rowid_null: false,
        depth: 0,
        rowid_alias: None,
        require_qualifier: false,
        from_main: true,
        parent_cols: Vec::new(),
        track_table: None,
        track_aliased: false,
        track_cols: Vec::new(),
    }
}

pub fn validation_outer(t: &Table, alias: &Option<Str>) -> OuterScope {
    OuterScope {
        name: Some(outer_target_name(t, alias)),
        cols: t.cols.clone(),
        vals: vec![OwnedVal::Null; t.cols.len()],
        rowid: 0,
        without_rowid: t.without_rowid,
        rowid_null: false,
        depth: 0,
        rowid_alias: None,
        require_qualifier: false,
        from_main: true,
        parent_cols: Vec::new(),
        track_table: None,
        track_aliased: false,
        track_cols: Vec::new(),
    }
}

pub fn pair_partner_is_cmp(q: &Query, lhs_target: ExprId) -> bool {
    for s in q.subqueries.iter() {
        if s.row_pair == 2 && s.row_first == lhs_target.raw {
            return s.row_op != 0;
        }
    }
    false
}

/// Return the unexpanded `sqlite3ExprVectorSize` of `child`'s rightmost arm and
/// whether a standalone multi-row `VALUES` without an earlier or enclosing `WITH` must collapse to 1 when
/// its final run merges into `SCAN k-ROW VALUES CLAUSE`. Compound multi-row
/// `VALUES` tails always report 1 (even with `WITH`); standalone `WITH ... VALUES`
/// reports its column count; `SELECT` lists report their unexpanded `cols.len()`.
pub fn child_dml_raw_width(child: &Query, uses: &[SlotUse]) -> Result<(u64, bool), Error> {
    if !child.arms.is_empty() {
        let arm = &child.arms[child.arms.len() - 1];
        let last = parse_deferred_parts(&arm.sql, arm.base, uses)?;
        if last.value_rows.len() > 1 {
            return Ok((1, false));
        }
        return Ok((last.cols.len() as u64, false));
    }
    if child.value_rows.len() > 1 && child.ctes.is_empty() {
        return Ok((child.cols.len() as u64, true));
    }
    Ok((child.cols.len() as u64, false))
}

/// Validate every table and column name in a deferred change before any row
/// runs, including empty tables and outer target references inside children.
/// The returned flags mark children that bind an outer column.
pub fn validate_deferred_query(
    p: &mut Pager,
    cat: &Catalog,
    t: &Table,
    alias: &Option<Str>,
    q: &Query,
) -> Result<Vec<bool>, Error> {
    let mut check = q.clone();
    bind_write_resolved(&mut check, t, alias)?;
    let mut flags: Vec<bool> = Vec::new();
    let mut widths: Vec<u64> = Vec::new();
    let mut raw_widths: Vec<u64> = Vec::new();
    let mut has_empty_in_sub = false;
    for sub in q.subqueries.iter() {
        if sub.row_count < 2 && sub.row_pair == 0 && sub_only_in_empty_row_in(q, sub.target) {
            has_empty_in_sub = true;
        }
        let mut child = parse_deferred_child(sub)?;
        let is_row_cmp = (sub.row_count >= 2
            && sub.row_op != 0
            && sub.row_op != ROW_OP_CASE
            && sub.row_op != ROW_OP_ASSIGN)
            || (sub.row_pair == 2 && sub.row_op != 0)
            || (sub.row_pair == 1 && pair_partner_is_cmp(q, sub.target));
        let (raw_cols, check_val_tail) = if is_row_cmp {
            child_dml_raw_width(&child, &sub.uses)?
        } else {
            (0, false)
        };
        child.outer = Some(validation_outer(t, alias));
        let uses = &sub.uses;
        let mut env = Scope {
            tables: Vec::new(),
            retained: 0,
            statements: 0,
            params: &[],
            pass: ReadPass::Describe(uses),
            no_values_merge: sub.after_with,
            outer: Some(validation_outer(t, alias)),
            hash_key: cat.schema.hash_key,
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
            describe_only: false,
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
        let mut sink = Output::memory();
        let out = run_query(
            p,
            &mut child,
            &cat.schema,
            &mut env,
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
            &mut sink,
        )?;
        let raw_w: u64 = if check_val_tail
            && matches!(
                rel.values_shape,
                ValuesShape::SingleRun | ValuesShape::MultiArmTailRun
            ) {
            1
        } else {
            raw_cols
        };
        if sub.row_pair == 2 {
            let Some(j) = find_sub_by_target(q, ExprId { raw: sub.row_first }) else {
                return Err(Error::Corrupt);
            };
            if j >= widths.len() as u64 {
                return Err(Error::Corrupt);
            }
            if (is_row_cmp && raw_w != raw_widths[j as usize])
                || rel.cols.len() as u64 != widths[j as usize]
            {
                return Err(Error::Sql(sub.row_at as u64));
            }
        } else if sub.row_pair == 0 {
            if sub.row_count >= 2 {
                if (is_row_cmp && raw_w != sub.row_count as u64)
                    || rel.cols.len() as u64 != sub.row_count as u64
                {
                    return Err(Error::Sql(sub.row_at as u64));
                }
            } else if !matches!(sub.kind, SubqueryKind::Exists) && rel.cols.len() != 1 {
                return Err(Error::Unsupported);
            }
        }
        widths.push(rel.cols.len() as u64);
        raw_widths.push(raw_w);
        flags.push(out.used_outer || env.used_outer);
    }
    if has_empty_in_sub {
        return Err(Error::Unsupported);
    }
    reject_indexed_between(writable_ref(t), &check)?;
    Ok(flags)
}

pub fn subset_has_correlated(
    sub_len: u64,
    cache: &[SubCacheEntry],
    want_filter: bool,
    in_filter: &[bool],
) -> bool {
    for i in 0..sub_len {
        let selected = if want_filter {
            in_filter[i as usize]
        } else {
            !in_filter[i as usize]
        };
        if selected && cache[i as usize].correlated {
            return true;
        }
    }
    false
}

pub fn store_cached_entry(dst: &mut SubCacheEntry, src: SubCacheEntry) {
    let saved_write = dst.resolved_write.take();
    let saved_corr = dst.correlated;
    let saved_meta = dst.meta_ready;
    let saved_empty = dst.is_empty_in;
    let saved_defer = dst.can_defer;
    *dst = src;
    dst.resolved_write = saved_write;
    dst.correlated = saved_corr;
    dst.meta_ready = saved_meta;
    dst.is_empty_in = saved_empty;
    dst.can_defer = saved_defer;
}

pub fn resolve_dml_subset_with_key(
    p: &mut Pager,
    cat: &Catalog,
    t: &Table,
    alias: &Option<Str>,
    base_q: &Query,
    row: &WriteRow,
    cache: &mut Vec<SubCacheEntry>,
    want_filter: bool,
    in_filter: &[bool],
    hash_key: SipKey,
) -> Result<Query, Error> {
    let has_corr = subset_has_correlated(
        base_q.subqueries.len() as u64,
        cache,
        want_filter,
        in_filter,
    );
    if !want_filter
        && !has_corr
        && !cache.is_empty()
        && let Some(rq) = &cache[0].resolved_write
    {
        return Ok(rq.clone());
    }
    let mut q = base_q.clone();
    for i in 0..q.subqueries.len() as u64 {
        let selected = if want_filter {
            in_filter[i as usize]
        } else {
            !in_filter[i as usize]
        };
        if !selected {
            continue;
        }
        let target = q.subqueries[i as usize].target;
        let kind = q.subqueries[i as usize].kind;
        let sub = &base_q.subqueries[i as usize];
        let is_row = sub.row_count >= 2 || sub.row_pair != 0;
        if !is_row && !cache[i as usize].meta_ready {
            cache[i as usize].is_empty_in = sub_only_in_empty_row_in(base_q, target);
            if !cache[i as usize].is_empty_in {
                cache[i as usize].can_defer = sub_in_row_test(base_q, target);
            }
            cache[i as usize].meta_ready = true;
        }
        if !is_row && cache[i as usize].is_empty_in {
            q.exprs[target.raw as usize].kind = ExprKind::Lit(Val::Null);
            q.exprs[target.raw as usize].hint |= EXPR_HINT_EMPTY_IN_SUB;
            continue;
        }
        let can_defer = !is_row && cache[i as usize].can_defer;
        // Clamp single-row deferred children (pair LHS, comparisons, BETWEEN, CASE) to
        // LIMIT 1 (preserving LIMIT 0 and OFFSET); leave actual IN RHS relations uncapped.
        let fetch_kind = if is_row && (sub.row_pair == 1 || sub.row_op != 0) {
            SubqueryKind::ScalarValue
        } else {
            kind
        };
        if cache[i as usize].correlated {
            if is_row {
                let mut rel = relation();
                run_cached_child(
                    p,
                    cat,
                    sub,
                    &Some(make_outer(t, alias, row)),
                    fetch_kind,
                    ChildRun {
                        no_values_merge: sub.after_with,
                        describe_only: false,
                    },
                    hash_key,
                    &mut cache[i as usize].template,
                    &mut rel,
                )?;
                let entry = row_entry_from_relation(sub, &mut rel)?;
                apply_row_entry(&mut q, sub, target, &entry)?;
            } else {
                let entry = deferred_plain_entry_cached(
                    p,
                    cat,
                    sub,
                    &Some(make_outer(t, alias, row)),
                    fetch_kind,
                    can_defer,
                    hash_key,
                    &mut cache[i as usize].template,
                )?;
                apply_entry(&mut q, target, sub.probe, kind, &entry)?;
            }
        } else {
            if !cache[i as usize].cached {
                let entry = if is_row {
                    let mut rel = relation();
                    let parsed = prepare_child_template(
                        &sub.sql,
                        sub.base,
                        &sub.uses,
                        &sub.values,
                        fetch_kind,
                    )?;
                    exec_child_query(
                        p,
                        cat,
                        parsed,
                        &None,
                        fetch_kind,
                        ChildRun {
                            no_values_merge: sub.after_with,
                            describe_only: false,
                        },
                        hash_key,
                        &mut rel,
                    )?;
                    row_entry_from_relation(sub, &mut rel)?
                } else {
                    let mut tmpl: Option<Query> = None;
                    deferred_plain_entry_cached(
                        p, cat, sub, &None, fetch_kind, can_defer, hash_key, &mut tmpl,
                    )?
                };
                store_cached_entry(&mut cache[i as usize], entry);
            }
            if is_row {
                apply_row_entry(&mut q, sub, target, &cache[i as usize])?;
            } else {
                apply_entry(&mut q, target, sub.probe, kind, &cache[i as usize])?;
            }
        }
    }
    for set in q.sets.iter_mut() {
        set.hash_key = hash_key;
    }
    bind_write_resolved(&mut q, t, alias)?;
    reject_indexed_between(writable_ref(t), &q)?;
    if !want_filter && !has_corr && !cache.is_empty() {
        cache[0].resolved_write = Some(q.clone());
    }
    Ok(q)
}

pub fn attach_deferred_mutation(
    p: &mut Pager,
    cat: &Catalog,
    views: &[ViewSource],
    matched: &Mutation,
) -> Result<Mutation, Error> {
    let mut m = matched.clone();
    let t = target_meta(cat, views, m.target)?;
    let flags = validate_deferred_query(p, cat, t, &m.alias, &m.query)?;
    m.correlated = flags;
    m.validated = true;
    Ok(m)
}

pub fn attach_deferred_flags(
    p: &mut Pager,
    cat: &Catalog,
    views: &[ViewSource],
    prog: &mut Program,
) -> Result<(), Error> {
    match &prog.body {
        ProgramBody::Update(matched) => {
            if matched.deferred {
                let m = attach_deferred_mutation(p, cat, views, matched)?;
                prog.body = ProgramBody::Update(m);
            };
            Ok(())
        }
        ProgramBody::Delete(matched) => {
            if matched.deferred {
                let m = attach_deferred_mutation(p, cat, views, matched)?;
                prog.body = ProgramBody::Delete(m);
            };
            Ok(())
        }
        ProgramBody::Select(_) | ProgramBody::Insert(_) => Ok(()),
    }
}

pub fn match_deferred_filter(
    p: &mut Pager,
    cat: &Catalog,
    t: &Table,
    alias: &Option<Str>,
    base_q: &Query,
    row: &WriteRow,
    has_corr_filter: bool,
    resolved_filter: &mut Option<Query>,
    cache: &mut Vec<SubCacheEntry>,
    in_filter: &[bool],
    hash_key: SipKey,
    result: &mut Bytes,
) -> Result<bool, Error> {
    if !has_corr_filter {
        if resolved_filter.is_none() {
            *resolved_filter = Some(resolve_dml_subset_with_key(
                p, cat, t, alias, base_q, row, cache, true, in_filter, hash_key,
            )?);
        }
        match resolved_filter {
            Some(f) => mu_matches(f, t, row, result, live_sql(p)),
            None => Err(Error::Corrupt),
        }
    } else {
        let f = resolve_dml_subset_with_key(
            p, cat, t, alias, base_q, row, cache, true, in_filter, hash_key,
        )?;
        mu_matches(&f, t, row, result, live_sql(p))
    }
}

/// Freeze WHERE eligibility before any mutation: seek an authoritative
/// `WITHOUT ROWID` primary-key prefix or a trusted/certified secondary-index
/// equality prefix when available, else scan the primary table, resolving only
/// filter subqueries against the pre-mutation state and spooling qualifying
/// locators for the mutation pass.
pub fn collect_deferred_targets(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    alias: &Option<Str>,
    base_q: &Query,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
    cache: &mut Vec<SubCacheEntry>,
    in_filter: &[bool],
    e: &mut ExecScratch,
    work: &mut StatementWork,
) -> Result<(), Error> {
    let hash_key = e.hash_key;
    let t = &cat.schema.tables[table.raw as usize];
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let has_corr_filter = base_q.filter.is_some()
        && subset_has_correlated(base_q.subqueries.len() as u64, cache, true, in_filter);
    let mut resolved_filter: Option<Query> = None;
    if base_q.filter.is_some() {
        let mut probe_q = base_q.clone();
        if probe_q.sources.is_empty() {
            bind_write_resolved(&mut probe_q, t, alias)?;
        }
        if let Some(fexpr) = probe_q.filter {
            if t.without_rowid
                && let Some(pk_found) = mu_pk_prefix(primary, &probe_q, fexpr)?
            {
                let (pk_vals, _) = pk_found;
                if !mu_tree_prefix_has_mixed_affinity(p, primary, &pk_vals, &mut e.decode)? {
                    let nterms = pk_vals.len() as u64 as u32;
                    let mut prefix = Bytes::new();
                    put_record(&pk_vals, 0, &[], &mut prefix)?;
                    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
                    let mut pc = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
                    let mut pat = seek(
                        p,
                        primary,
                        &mut pc,
                        Key::Record(&prefix, nterms),
                        BoundKind::Lower,
                        &mut e.decode,
                    )?;
                    while let Some(pos) = pat {
                        let data = payload_at(p, primary, &pc, pos)?;
                        load_payload(p, VisibilityAt::Current, data, &mut e.decode.bytes)?;
                        let ord = compare_split(
                            primary,
                            &e.decode.bytes,
                            &prefix,
                            nterms,
                            &mut e.decode.left,
                            &mut e.decode.right,
                        )?;
                        if matches!(ord, Ordering::Greater) {
                            break;
                        }
                        if matches!(ord, Ordering::Less) {
                            return Err(Error::Corrupt);
                        }
                        let row = mu_decode(primary, t, &defaults, 0, &mut e.decode)?;
                        if match_deferred_filter(
                            p,
                            cat,
                            t,
                            alias,
                            base_q,
                            &row,
                            has_corr_filter,
                            &mut resolved_filter,
                            cache,
                            in_filter,
                            hash_key,
                            &mut e.result,
                        )? {
                            mu_locator(primary, &row, &mut e.row)?;
                            spool_row(&mut p.work, &mut work.targets, &e.row)?;
                        }
                        pat = advance(p, primary, &mut pc, &mut e.decode)?;
                    }
                    return Ok(());
                }
            }
            if let Some(found) = mu_find_index_prefix(cat, table, &probe_q, fexpr) {
                let (tree, vals) = found;
                let ix = &cat.trees[tree.raw as usize];
                if !mu_tree_prefix_has_mixed_affinity(p, ix, &vals, &mut e.decode)? {
                    if !facts.trusted && !mu_coverage_exact(cat, p, facts, ix) {
                        mu_certify_index(p, cat, table, ix, facts, tmp)?;
                    }
                    let nterms = vals.len() as u64 as u32;
                    let mut prefix = Bytes::new();
                    put_record(&vals, 0, &[], &mut prefix)?;
                    let mut c = open_cursor(p, ix, VisibilityAt::Current, Direction::Asc);
                    let mut at = seek(
                        p,
                        ix,
                        &mut c,
                        Key::Record(&prefix, nterms),
                        BoundKind::Lower,
                        &mut e.decode,
                    )?;
                    let mut count = 0u64;
                    let ordered = vals.len() == 1 && mu_index_rowid_ordered(primary, ix);
                    let check_order = !facts.trusted;
                    let mut prior = Bytes::new();
                    let mut has_prior = false;
                    let mut ebuf = Bytes::new();
                    while let Some(pos) = at {
                        let data = payload_at(p, ix, &c, pos)?;
                        load_payload(p, VisibilityAt::Current, data, &mut ebuf)?;
                        let ord = compare_record(ix, &ebuf, &prefix, nterms, &mut e.decode)?;
                        if matches!(ord, Ordering::Greater) {
                            break;
                        }
                        if matches!(ord, Ordering::Less) {
                            return Err(Error::Corrupt);
                        }
                        if check_order
                            && has_prior
                            && !matches!(
                                compare_record(
                                    ix,
                                    &prior,
                                    &ebuf,
                                    ix.order.len() as u64 as u32,
                                    &mut e.decode
                                )?,
                                Ordering::Less
                            )
                        {
                            return Err(Error::Corrupt);
                        }
                        let row = mu_resolve(p, primary, t, ix, &ebuf, &mut e.decode)?;
                        if check_order {
                            prior.clear();
                            prior.push_bytes(&ebuf);
                            has_prior = true;
                        }
                        if match_deferred_filter(
                            p,
                            cat,
                            t,
                            alias,
                            base_q,
                            &row,
                            has_corr_filter,
                            &mut resolved_filter,
                            cache,
                            in_filter,
                            hash_key,
                            &mut e.result,
                        )? {
                            mu_locator(primary, &row, &mut work.key_buf.bytes)?;
                            if ordered {
                                spool_row(&mut p.work, &mut work.targets, &work.key_buf.bytes)?;
                            } else {
                                sort_add(
                                    &mut p.work,
                                    &mut work.changes,
                                    cat,
                                    primary.id,
                                    ChangeKind::Add,
                                    count,
                                    &work.key_buf.bytes,
                                )?;
                            }
                            count += 1;
                        }
                        at = advance(p, ix, &mut c, &mut e.decode)?;
                    }
                    if !ordered && count > 0 {
                        mu_drain_sorted(p, cat, e, work, count)?;
                    }
                    return Ok(());
                }
            }
        }
    }
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut at = first(p, primary, &mut c)?;
    while let Some(pos) = at {
        let row = mu_at(p, primary, t, &defaults, &c, pos, &mut e.decode)?;
        let keep = if base_q.filter.is_some() {
            match_deferred_filter(
                p,
                cat,
                t,
                alias,
                base_q,
                &row,
                has_corr_filter,
                &mut resolved_filter,
                cache,
                in_filter,
                hash_key,
                &mut e.result,
            )?
        } else {
            true
        };
        if keep {
            mu_locator(primary, &row, &mut e.row)?;
            spool_row(&mut p.work, &mut work.targets, &e.row)?;
        }
        at = advance(p, primary, &mut c, &mut e.decode)?;
    }
    Ok(())
}
