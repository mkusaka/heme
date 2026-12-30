use crate::*;

pub fn bind_row_set(
    q: &mut Query,
    sub_i: u64,
    target: ExprId,
    probe: ExprId,
    kind: TestKind,
    inner_first: bool,
    rel: &Relation,
) -> Result<(), Error> {
    let sub = &q.subqueries[sub_i as usize];
    let at = sub.row_at as u64;
    let id = q.sets.len() as u64 as u32;
    if matches!(kind, TestKind::RowScalar(..)) {
        let k = sub.row_count as u64;
        if rel.cols.len() as u64 != k + 1 {
            return Err(Error::Sql(at));
        }
        let mut keys: Vec<Val> = Vec::new();
        let mut payload: Vec<Val> = Vec::new();
        for row in rel.rows.iter() {
            keys.push(subquery_value(&row.vals[k as usize], &mut q.lits)?);
            for j in 0..k {
                payload.push(subquery_value(&row.vals[j as usize], &mut q.lits)?);
            }
        }
        let mut cols_aff: Vec<Affinity> = Vec::new();
        for j in 0..k {
            cols_aff.push(rel.cols[j as usize].affinity);
        }
        let mut row_errs: Vec<SetRowErr> = Vec::new();
        let mut poison_keys: Vec<Val> = Vec::new();
        let mut poison_errs: Vec<Error> = Vec::new();
        let probe_first = sub.row_first;
        collect_deferred_errs(q, rel, &mut row_errs, &mut poison_keys, &mut poison_errs)?;
        q.sets.push(Membership {
            keys,
            payload,
            row_errs,
            poison_keys,
            poison_errs,
            index: SecureMap::with_key(default_hash_key()),
            aff: rel.cols[k as usize].affinity,
            coll: rel.cols[k as usize].coll,
            inner_first,
            width: k as u32,
            probe_first,
            cols_aff,
            payload_json: Vec::new(),
            errs: Vec::new(),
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
            has_null: false,
            coll_explicit: false,
            probe_mode: KeyCoercion::Direct,
            deferred_args: 0,
            cols_coll: Vec::new(),
            cols_explicit: Vec::new(),
            compound_rhs: false,
            between_mode: BetweenMode::Value,
            null_rows: Vec::new(),
            hash_key: default_hash_key(),
        });
        q.exprs[target.raw as usize].kind = ExprKind::SetTest(SetTest { probe, id, kind });
        return Ok(());
    }
    if sub.row_pair == 1 {
        let k = rel.cols.len() as u64;
        let mut keys: Vec<Val> = Vec::new();
        if !rel.rows.is_empty() {
            for j in 0..k {
                keys.push(subquery_value(&rel.rows[0].vals[j as usize], &mut q.lits)?);
            }
        }
        let mut cols_aff: Vec<Affinity> = Vec::new();
        for j in 0..k {
            cols_aff.push(rel_in_aff(rel, j));
        }
        q.sets.push(Membership {
            keys,
            payload: Vec::new(),
            index: SecureMap::with_key(default_hash_key()),
            aff: Affinity::None,
            coll: Collation::Binary,
            inner_first: false,
            width: k as u32,
            probe_first: 0,
            cols_aff,
            compound_rhs: rel.is_compound,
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
            has_null: false,
            coll_explicit: false,
            probe_mode: KeyCoercion::Direct,
            deferred_args: 0,
            cols_coll: Vec::new(),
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
        let lhs_target = sub.row_first as u64;
        let ExprKind::SetTest(lhs_st) = q.exprs[lhs_target as usize].kind else {
            return Err(Error::Corrupt);
        };
        let lhs_err = match lhs_st.kind {
            TestKind::RowHold => None,
            TestKind::DeferredErr(e) => Some(e),
            _ => return Err(Error::Corrupt),
        };
        let k = q.sets[lhs_st.id as usize].width as u64;
        if rel.cols.len() as u64 != k {
            return Err(Error::Sql(at));
        }
        if let Some(le) = lhs_err {
            bind_deferred_err(q, target, probe, sub.kind, Affinity::None, le);
            return Ok(());
        }
        let mut keys: Vec<Val> = Vec::new();
        let mut cols_aff: Vec<Affinity> = Vec::new();
        let mut cols_coll: Vec<Collation> = Vec::new();
        for j in 0..k {
            cols_aff.push(rel_in_aff(rel, j));
        }
        if sub.row_op != 0 {
            if !rel.rows.is_empty() {
                for j in 0..k {
                    keys.push(subquery_value(&rel.rows[0].vals[j as usize], &mut q.lits)?);
                }
            }
        } else {
            for row in rel.rows.iter() {
                for j in 0..k {
                    keys.push(subquery_value(&row.vals[j as usize], &mut q.lits)?);
                }
            }
            for j in 0..k {
                if rel_in_has_agg_ep(rel, j) {
                    return Err(Error::Unsupported);
                }
                cols_coll.push(rel_in_coll(rel, j));
            }
        }
        // Both sides are uncorrelated, so fold the comparison/membership once to a
        // constant Val for O(1) per-outer-row evaluation (avoiding per-row scans).
        let lhs_set = &q.sets[lhs_st.id as usize];
        let aff_mode = if lhs_set.compound_rhs || rel.is_compound {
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
                &cols_aff,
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
                &cols_aff,
                &cols_coll,
                lits,
                aff_mode,
            )
        };
        q.exprs[target.raw as usize].kind = ExprKind::Lit(res);
        return Ok(());
    }
    let k = sub.row_count as u64;
    if rel.cols.len() as u64 != k {
        return Err(Error::Sql(at));
    }
    let mut keys: Vec<Val> = Vec::new();
    let mut cols_aff: Vec<Affinity> = Vec::new();
    let mut cols_coll: Vec<Collation> = Vec::new();
    let mut cols_explicit: Vec<bool> = Vec::new();
    for j in 0..k {
        cols_aff.push(rel_in_aff(rel, j));
    }
    let out_kind = if sub.row_op == 0 {
        for row in rel.rows.iter() {
            for j in 0..k {
                keys.push(subquery_value(&row.vals[j as usize], &mut q.lits)?);
            }
        }
        for j in 0..k {
            if rel_in_has_agg_ep(rel, j) {
                return Err(Error::Unsupported);
            }
            cols_coll.push(rel_in_coll(rel, j));
            cols_explicit.push(rel_in_explicit(rel, j));
        }
        let neg = match kind {
            TestKind::In(n) => n,
            _ => false,
        };
        TestKind::RowSubIn(neg)
    } else {
        if !rel.rows.is_empty() {
            for j in 0..k {
                keys.push(subquery_value(&rel.rows[0].vals[j as usize], &mut q.lits)?);
            }
        }
        if sub.row_op == ROW_OP_BETWEEN {
            TestKind::RowSubBetween(sub.row_swapped)
        } else if sub.row_op == ROW_OP_CASE {
            TestKind::RowSubCase(sub.row_arms)
        } else if sub.row_op == ROW_OP_ASSIGN {
            return Err(Error::Corrupt);
        } else {
            TestKind::RowSubCmp(sub.row_op, sub.row_swapped)
        }
    };
    q.sets.push(Membership {
        keys,
        payload: Vec::new(),
        index: SecureMap::with_key(default_hash_key()),
        aff: Affinity::None,
        coll: Collation::Binary,
        inner_first: false,
        width: k as u32,
        probe_first: sub.row_first,
        cols_aff,
        cols_coll,
        cols_explicit,
        compound_rhs: rel.is_compound,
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
        has_null: false,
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

pub fn bind_set(
    q: &mut Query,
    target: ExprId,
    probe: ExprId,
    kind: TestKind,
    inner_first: bool,
    rel: &Relation,
) -> Result<(), Error> {
    if let Some(sub_i) = find_sub_by_target(q, target) {
        let sub = &q.subqueries[sub_i as usize];
        if matches!(kind, TestKind::RowScalar(..)) || sub.row_count >= 2 || sub.row_pair != 0 {
            bind_row_set(q, sub_i, target, probe, kind, inner_first, rel)?;
            return Ok(());
        }
    }
    let k: u64 = if matches!(kind, TestKind::Scalar(..)) {
        1
    } else {
        0
    };
    if rel.cols.len() as u64 != k + 1 {
        return Err(Error::Unsupported);
    }
    let mut keys: Vec<Val> = Vec::new();
    let mut payload: Vec<Val> = Vec::new();
    let mut payload_json: Vec<bool> = Vec::new();
    for row in rel.rows.iter() {
        keys.push(subquery_value(&row.vals[k as usize], &mut q.lits)?);
        if matches!(kind, TestKind::Scalar(..)) {
            let pv = subquery_value(&row.vals[0], &mut q.lits)?;
            payload_json.push(row.col0_json && matches!(pv, Val::LitText { .. }));
            payload.push(pv);
        }
    }
    let id = q.sets.len() as u64 as u32;
    if matches!(kind, TestKind::In(_)) && rel_in_has_agg_ep(rel, k) {
        return Err(Error::Unsupported);
    }
    let coll = if matches!(kind, TestKind::In(_)) && k < rel.in_coll.len() as u64 {
        rel.in_coll[k as usize]
    } else {
        rel.cols[k as usize].coll
    };
    let coll_explicit = if matches!(kind, TestKind::In(_)) {
        rel_in_explicit(rel, k)
    } else {
        false
    };
    let aff = if matches!(kind, TestKind::In(_)) {
        rel_in_aff(rel, k)
    } else {
        rel.cols[k as usize].affinity
    };
    let mut row_errs: Vec<SetRowErr> = Vec::new();
    let mut poison_keys: Vec<Val> = Vec::new();
    let mut poison_errs: Vec<Error> = Vec::new();
    if matches!(kind, TestKind::Scalar(..) | TestKind::SelfIn(_)) {
        collect_deferred_errs(q, rel, &mut row_errs, &mut poison_keys, &mut poison_errs)?;
    }
    q.sets.push(Membership {
        keys,
        payload,
        payload_json,
        row_errs,
        poison_keys,
        poison_errs,
        index: SecureMap::with_key(default_hash_key()),
        aff,
        coll,
        coll_explicit,
        inner_first,
        errs: Vec::new(),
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
        has_null: false,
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
    if matches!(kind, TestKind::Scalar(..)) {
        q.exprs[target.raw as usize].affinity = rel.cols[0].affinity;
    }
    q.exprs[target.raw as usize].kind = ExprKind::SetTest(SetTest { probe, id, kind });
    Ok(())
}

pub fn collect_deferred_errs(
    q: &mut Query,
    rel: &Relation,
    row_errs: &mut Vec<SetRowErr>,
    poison_keys: &mut Vec<Val>,
    poison_errs: &mut Vec<Error>,
) -> Result<(), Error> {
    if rel.row_errs.is_empty() && rel.poison_errs.is_empty() {
        return Ok(());
    }
    let mut ei: u64 = 0;
    for ri in 0..rel.rows.len() as u64 {
        if ei < rel.row_errs.len() as u64
            && rel.row_errs[ei as usize].ord == rel.rows[ri as usize].ord
        {
            let re = rel.row_errs[ei as usize];
            row_errs.push(SetRowErr {
                row: ri,
                err: re.err,
                skippable: re.skippable,
            });
            ei += 1;
        }
    }
    for pe in rel.poison_errs.iter() {
        poison_keys.push(subquery_value(&pe.key, &mut q.lits)?);
        poison_errs.push(pe.err);
    }
    Ok(())
}

pub fn is_deferrable_sub_err(err: Error) -> bool {
    matches!(
        err,
        Error::IntegerOverflow | Error::Sql(_) | Error::ResourceLimit
    )
}

pub fn bind_deferred_err(
    q: &mut Query,
    target: ExprId,
    probe: ExprId,
    kind: SubqueryKind,
    aff: Affinity,
    err: Error,
) {
    let p = match kind {
        SubqueryKind::Membership(e, _) => e,
        _ => probe,
    };
    q.exprs[target.raw as usize].kind = ExprKind::SetTest(SetTest {
        probe: p,
        id: u32::MAX,
        kind: TestKind::DeferredErr(err),
    });
    q.exprs[target.raw as usize].json_lit = JsonLit::None;
    if matches!(kind, SubqueryKind::ScalarValue) {
        q.exprs[target.raw as usize].affinity = aff;
    }
}

pub fn enclosing_sub_step(q: &Query, cur: ExprId) -> Option<(ExprId, bool)> {
    for sub in q.subqueries.iter() {
        if sub.target == cur {
            continue;
        }
        let mut hit = match sub.kind {
            SubqueryKind::Membership(operand, _) => expr_reaches(q, operand, cur, 0),
            _ => false,
        };
        if !hit && sub.row_pair == 2 && sub.row_first == cur.raw {
            hit = true;
        }
        if !hit && sub.row_count >= 2 && sub.row_pair == 0 {
            let n = sub_arg_count(sub);
            let base = sub.row_first as u64;
            for k in 0..n {
                if expr_reaches(q, q.args[(base + k) as usize], cur, 0) {
                    hit = true;
                    break;
                }
            }
        }
        if hit {
            return Some((sub.target, sub.row_op != 0));
        }
    }
    None
}

pub fn enclosing_sub_target(q: &Query, target: ExprId) -> ExprId {
    let mut cur = target;
    let mut steps: u64 = 0;
    while steps < q.subqueries.len() as u64 {
        let Some((nt, _)) = enclosing_sub_step(q, cur) else {
            break;
        };
        cur = nt;
        steps += 1;
    }
    cur
}

pub fn sub_only_in_empty_row_in(q: &Query, target: ExprId) -> bool {
    let root = enclosing_sub_target(q, target);
    for &node in q.exprs.iter() {
        if let ExprKind::InList(x) = node.kind
            && x.count == 0
            && expr_reaches(q, x.operand, root, 0)
        {
            return true;
        }
        if let ExprKind::SetTest(st) = node.kind
            && (st.id as u64) < q.sets.len() as u64
            && let TestKind::RowListIn(_, rows) = st.kind
            && rows == 0
        {
            let set = &q.sets[st.id as usize];
            let base = set.probe_first as u64;
            for k in 0..set.width as u64 {
                if expr_reaches(q, q.args[(base + k) as usize], root, 0) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn sub_reachable_in_value_rows(q: &Query, target: ExprId, limit_rows: u64) -> bool {
    let root = enclosing_sub_target(q, target);
    let end: u64 = if limit_rows < q.value_rows.len() as u64 {
        limit_rows
    } else {
        q.value_rows.len() as u64
    };
    for r in 0..end {
        for &e in q.value_rows[r as usize].iter() {
            if expr_reaches(q, e, root, 0) {
                return true;
            }
        }
    }
    false
}

pub fn sub_in_non_order(q: &Query, target: ExprId) -> bool {
    let root = enclosing_sub_target(q, target);
    if let Some(fe) = q.filter
        && expr_reaches(q, fe, root, 0)
    {
        return true;
    }
    for src in q.sources.iter() {
        if let Some(oe) = src.on
            && expr_reaches(q, oe, root, 0)
        {
            return true;
        }
        for &ae in src.tvf_args.iter() {
            if expr_reaches(q, ae, root, 0) {
                return true;
            }
        }
    }
    false
}

pub fn sub_in_tvf_arg(q: &Query, target: ExprId) -> bool {
    let root = enclosing_sub_target(q, target);
    for src in q.sources.iter() {
        if !matches!(src.tvf_kind, TvfKind::None) {
            for &ae in src.tvf_args.iter() {
                if expr_reaches(q, ae, root, 0) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn clone_outer_null(o: &OuterScope) -> OuterScope {
    OuterScope {
        name: o.name.clone(),
        cols: o.cols.clone(),
        vals: vec![OwnedVal::Null; o.cols.len()],
        rowid: 0,
        without_rowid: o.without_rowid,
        rowid_null: o.rowid_null,
        depth: o.depth,
        rowid_alias: o.rowid_alias,
        require_qualifier: o.require_qualifier,
        from_main: o.from_main,
        parent_cols: o.parent_cols.clone(),
        track_table: None,
        track_aliased: false,
        track_cols: Vec::new(),
    }
}

pub fn sub_refs_enclosing_alias(
    p: &mut Pager,
    q: &Query,
    other: &Subquery,
    alias: &str,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
) -> bool {
    if !sql_contains_ident_ci(other.sql.as_bytes(), alias) {
        return false;
    }
    if depth >= 16 || spec_work_exhausted(env) {
        return true;
    }
    let mut src_depth: u32 = match &env.outer {
        Some(po) => {
            if po.depth >= u32::MAX - 64 {
                return true;
            } else {
                po.depth + 1
            }
        }
        None => 0,
    };
    for pe in env.outer_extra.iter() {
        if pe.depth >= u32::MAX - 64 {
            return true;
        }
        if pe.depth + 1 > src_depth {
            src_depth = pe.depth + 1;
        }
    }
    let synth_depth: u32 = src_depth + 1;
    charge_spec_work(env, 1);
    let snap = save_spec_scope(env);
    let saved_orefs = snap.outer_refs_len;
    let saved_outer = env.outer.take();
    let saved_extra = std::mem::take(&mut env.outer_extra);
    let probe_res = 'try_1: {
        let mut probe_extra: Vec<OuterScope> = Vec::new();
        if let Some(o) = &saved_outer {
            probe_extra.push(clone_outer_null(o));
        }
        for o in saved_extra.iter() {
            probe_extra.push(clone_outer_null(o));
        }
        // Expose q's own FROM sources at src_depth (below synth_depth) with NULL values
        // so outer-column references alongside a local alias do not fail with NotFound.
        for si in 0..q.sources.len() as u64 {
            let psrc = &q.sources[si as usize];
            let sname = source_qualifier(psrc);
            let mut scols: Vec<ColSpec> = Vec::new();
            let mut without_rid = true;
            let mut rid_alias: Option<u32> = None;
            let mut from_main = false;
            if !matches!(psrc.tvf_kind, TvfKind::None) {
                let trel = j_tvf_describe_rel();
                for c in trel.cols {
                    if matches!(c.visibility, Visibility::Rowid) {
                        without_rid = false;
                    } else {
                        scols.push(c);
                    }
                }
            } else if psrc.sql.is_empty()
                && (psrc.in_main || lookup_cte(env, &psrc.name).is_none())
                && let Some(ti) = s.table_index(&psrc.name)
            {
                let tbl = &s.tables[ti as usize];
                scols = tbl.cols.clone();
                without_rid = tbl.without_rowid;
                rid_alias = tbl.rowid_alias;
                from_main = true;
            } else {
                env.outer = if let Some(o) = &saved_outer {
                    Some(clone_outer_null(o))
                } else {
                    None
                };
                let mut tmp_ex: Vec<OuterScope> = Vec::new();
                for o in saved_extra.iter() {
                    tmp_ex.push(clone_outer_null(o));
                }
                env.outer_extra = tmp_ex;
                let desc = describe_source_cols(p, s, env, &q.sources[si as usize], depth);
                env.outer = None;
                env.outer_extra = Vec::new();
                let Some((dcols, is_main)) = desc else {
                    break 'try_1 Err(Error::NotFound);
                };
                from_main = is_main;
                for dc in dcols {
                    if matches!(dc.visibility, Visibility::Rowid) {
                        without_rid = false;
                    } else {
                        scols.push(dc);
                    }
                }
            }
            for uc in psrc.using_cols.iter() {
                for ci in 0..scols.len() as u64 {
                    if name_eq(&scols[ci as usize].name, uc) {
                        scols[ci as usize].visibility = if matches!(
                            scols[ci as usize].visibility,
                            Visibility::Hidden | Visibility::MergedHidden
                        ) {
                            Visibility::MergedHidden
                        } else {
                            Visibility::Merged
                        };
                    }
                }
            }
            let nc = scols.len() as u64;
            probe_extra.push(OuterScope {
                name: sname,
                cols: scols,
                vals: vec![OwnedVal::Null; nc as usize],
                rowid: 0,
                without_rowid: without_rid,
                depth: src_depth,
                rowid_alias: rid_alias,
                require_qualifier: false,
                from_main,
                rowid_null: false,
                parent_cols: Vec::new(),
                track_table: None,
                track_aliased: false,
                track_cols: Vec::new(),
            });
        }
        // Expose non-clashing sibling projection aliases at src_depth so referencing a
        // sibling alias inside a subquery does not fail with NotFound and trigger a false hit.
        let mut sib_cols: Vec<ColSpec> = Vec::new();
        for sci in 0..q.cols.len() as u64 {
            if let Some(sal) = &q.cols[sci as usize].alias
                && !name_eq(sal, alias)
            {
                let mut clash = false;
                for po in probe_extra.iter() {
                    if po.depth == src_depth {
                        if !po.without_rowid && is_rowid_alias(sal) {
                            clash = true;
                            break;
                        }
                        for pc in po.cols.iter() {
                            if !matches!(
                                pc.visibility,
                                Visibility::Merged | Visibility::MergedHidden
                            ) && name_eq(&pc.name, sal)
                            {
                                clash = true;
                                break;
                            }
                        }
                    }
                    if clash {
                        break;
                    }
                }
                if !clash {
                    for sc in sib_cols.iter() {
                        if name_eq(&sc.name, sal) {
                            clash = true;
                            break;
                        }
                    }
                }
                if !clash {
                    sib_cols.push(result_column(
                        Str::from(sal),
                        Affinity::None,
                        Collation::Binary,
                        sib_cols.len() as u64,
                    ));
                }
            }
        }
        if !sib_cols.is_empty() {
            let nc = sib_cols.len() as u64;
            probe_extra.push(OuterScope {
                name: None,
                cols: sib_cols,
                vals: vec![OwnedVal::Null; nc as usize],
                rowid: 0,
                without_rowid: true,
                depth: src_depth,
                require_qualifier: false,
                from_main: false,
                rowid_null: false,
                rowid_alias: None,
                parent_cols: Vec::new(),
                track_table: None,
                track_aliased: false,
                track_cols: Vec::new(),
            });
        }
        let synth = OuterScope {
            name: None,
            cols: vec![result_column(
                Str::from(alias),
                Affinity::None,
                Collation::Binary,
                0,
            )],
            vals: vec![OwnedVal::Null],
            rowid: 0,
            without_rowid: true,
            depth: synth_depth,
            require_qualifier: false,
            parent_cols: vec![0],
            rowid_null: false,
            rowid_alias: None,
            from_main: true,
            track_table: None,
            track_aliased: false,
            track_cols: Vec::new(),
        };
        let mut oq_extra: Vec<OuterScope> = Vec::new();
        for o in probe_extra.iter() {
            oq_extra.push(clone_outer_null(o));
        }
        let oq_synth = clone_outer_null(&synth);
        env.outer = Some(synth);
        env.outer_extra = probe_extra;
        env.describe_only = true;
        env.no_values_merge = other.after_with;
        let saved_temp_desc = enter_temp_desc(env);
        let result: Result<_, Error> = (|| {
            env.cte_cache_floor = snap.cte_cache_floor.max(env.bindings.len() as u64);
            env.tracking = false;
            let mut oq = parse_subquery(other, env)?;
            oq.outer = Some(oq_synth);
            oq.outer_extra = oq_extra;
            let mut rel = relation();
            let mut sink = Output::memory();
            let _ = run_query(
                p,
                &mut oq,
                s,
                env,
                Run {
                    destination: Destination::Typed,
                    depth: depth + 1,
                    header: false,
                    pull: false,
                    exists_only: false,
                    trusted_indexes: false,
                    key_proj: KeyProj::None,
                    pushed: PushedRef::Absent,
                },
                &mut rel,
                &mut sink,
            )?;
            Ok(())
        })();
        restore_temp_desc(env, saved_temp_desc);
        result
    };
    let hit = match probe_res {
        Ok(_) => 'find_2: {
            for ri in saved_orefs..env.outer_refs.len() as u64 {
                if env.outer_refs[ri as usize].0 == synth_depth {
                    break 'find_2 true;
                }
            }
            false
        }
        Err(_) => true,
    };
    env.outer = saved_outer;
    env.outer_extra = saved_extra;
    restore_spec_scope(env, &snap);
    hit
}

pub fn parent_has_input_col(
    p: &mut Pager,
    q: &Query,
    name: &str,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
) -> bool {
    if parent_has_column(q, name, s, env) {
        return true;
    }
    for si in 0..q.sources.len() as u64 {
        let psrc = &q.sources[si as usize];
        if !matches!(psrc.tvf_kind, TvfKind::None) {
            if j_tvf_has_col(name) {
                return true;
            }
            continue;
        }
        let need_desc = !psrc.sql.is_empty()
            || (!psrc.in_main && lookup_cte(env, &psrc.name).is_some())
            || s.table_index(&psrc.name).is_none();
        if need_desc {
            let desc = describe_source_cols(p, s, env, &q.sources[si as usize], depth);
            if let Some(pair) = &desc {
                let hit = 'find_3: {
                    for ci in 0..pair.0.len() as u64 {
                        if name_eq(&pair.0[ci as usize].name, name)
                            || (matches!(pair.0[ci as usize].visibility, Visibility::Rowid)
                                && is_rowid_alias(name))
                        {
                            break 'find_3 true;
                        }
                    }
                    false
                };
                if hit {
                    return true;
                }
            }
        }
    }
    false
}

pub fn sub_only_in_projection(
    p: &mut Pager,
    q: &Query,
    target: ExprId,
    ignore_order: bool,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
) -> bool {
    if sub_in_non_order(q, target) {
        return false;
    }
    let root = enclosing_sub_target(q, target);
    if !ignore_order {
        for &ok in q.order.iter() {
            if expr_reaches(q, ok.expr, root, 0) {
                return false;
            }
        }
    }
    for ci in 0..q.cols.len() as u64 {
        let c = &q.cols[ci as usize];
        if let Some(alias) = &c.alias
            && expr_reaches(q, c.expr, root, 0)
        {
            let earlier_same = 'find_4: {
                for prev in 0..ci {
                    if let Some(pal) = &q.cols[prev as usize].alias
                        && name_eq(pal, alias)
                    {
                        break 'find_4 true;
                    }
                }
                false
            };
            if earlier_same {
                continue;
            }
            let mut referenced = matches!(q.filter, Some(fe) if expr_matches_mode(q, fe, 0, ExprScanMode::UnqualAlias(ci)))
                || matches!(q.having, Some(he) if expr_matches_mode(q, he, 0, ExprScanMode::UnqualAlias(ci)));
            if !referenced {
                for src in q.sources.iter() {
                    if let Some(oe) = src.on
                        && expr_matches_mode(q, oe, 0, ExprScanMode::UnqualAlias(ci))
                    {
                        referenced = true;
                        break;
                    }
                    for &ae in src.tvf_args.iter() {
                        if expr_matches_mode(q, ae, 0, ExprScanMode::UnqualAlias(ci)) {
                            referenced = true;
                            break;
                        }
                    }
                    if referenced {
                        break;
                    }
                }
            }
            if !referenced {
                for &ge in q.group_by.iter() {
                    if expr_matches_mode(q, ge, 0, ExprScanMode::UnqualAlias(ci)) {
                        referenced = true;
                        break;
                    }
                }
            }
            if !referenced {
                for oi in 0..q.subqueries.len() as u64 {
                    let osub = &q.subqueries[oi as usize];
                    if (osub.probe.raw as u64) < q.projected || !sub_in_non_order(q, osub.target) {
                        continue;
                    }
                    if let SubqueryKind::Membership(operand, _) = osub.kind
                        && expr_matches_mode(q, operand, 0, ExprScanMode::UnqualAlias(ci))
                    {
                        referenced = true;
                        break;
                    }
                    if osub.row_count >= 2 && osub.row_pair == 0 {
                        let rbase = osub.row_first as u64;
                        let rcnt = sub_arg_count(osub);
                        for rk in 0..rcnt {
                            if expr_matches_mode(
                                q,
                                q.args[(rbase + rk) as usize],
                                0,
                                ExprScanMode::UnqualAlias(ci),
                            ) {
                                referenced = true;
                                break;
                            }
                        }
                        if referenced {
                            break;
                        }
                    }
                }
            }
            if referenced {
                if !parent_has_input_col(p, q, alias, s, env, depth) {
                    return false;
                }
                continue;
            }
            let mut shadowed: Option<bool> = None;
            for oi in 0..q.subqueries.len() as u64 {
                if q.subqueries[oi as usize].probe.raw as u64 >= q.projected
                    && (!ignore_order || sub_in_non_order(q, q.subqueries[oi as usize].target))
                    && sql_contains_ident_ci(q.subqueries[oi as usize].sql.as_bytes(), alias)
                {
                    let is_shad = match shadowed {
                        Some(b) => b,
                        None => {
                            let b = parent_has_input_col(p, q, alias, s, env, depth);
                            shadowed = Some(b);
                            b
                        }
                    };
                    if is_shad {
                        break;
                    }
                    if sub_refs_enclosing_alias(
                        p,
                        q,
                        &q.subqueries[oi as usize],
                        alias,
                        s,
                        env,
                        depth,
                    ) {
                        return false;
                    }
                }
            }
        }
    }
    true
}

pub fn sub_in_row_test(q: &Query, target: ExprId) -> bool {
    let mut root = target;
    let mut steps: u64 = 0;
    while steps < q.subqueries.len() as u64 {
        let Some((nt, is_row_op)) = enclosing_sub_step(q, root) else {
            break;
        };
        if is_row_op {
            return true;
        }
        root = nt;
        steps += 1;
    }
    for &node in q.exprs.iter() {
        if let ExprKind::SetTest(st) = node.kind
            && (st.id as u64) < q.sets.len() as u64
        {
            if matches!(
                st.kind,
                TestKind::RowListIn(..)
                    | TestKind::RowSubIn(_)
                    | TestKind::In(_)
                    | TestKind::RowHold
                    | TestKind::DeferredErr(_)
            ) {
                continue;
            }
            let set = &q.sets[st.id as usize];
            let n = row_test_args(set, st.kind);
            let base = set.probe_first as u64;
            for k in 0..n {
                if expr_reaches(q, q.args[(base + k) as usize], root, 0) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn clone_between_membership(m: &Membership, mode: BetweenMode) -> Membership {
    Membership {
        keys: m.keys.clone(),
        payload: m.payload.clone(),
        index: SecureMap::with_key(m.hash_key),
        has_null: m.has_null,
        aff: m.aff,
        coll: m.coll,
        inner_first: m.inner_first,
        probe_mode: m.probe_mode,
        width: m.width,
        probe_first: m.probe_first,
        cols_aff: m.cols_aff.clone(),
        cols_coll: m.cols_coll.clone(),
        cols_explicit: m.cols_explicit.clone(),
        compound_rhs: m.compound_rhs,
        between_mode: mode,
        null_rows: m.null_rows.clone(),
        hash_key: m.hash_key,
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
        deferred_args: 0,
    }
}

pub fn push_cloned_expr(q: &mut Query, orig: ExprId, kind: ExprKind) -> ExprId {
    let id = expr_id(q.exprs.len() as u64);
    let mut node = q.exprs[orig.raw as usize];
    node.kind = kind;
    q.exprs.push(node);
    if (orig.raw as u64) < q.facts.len() as u64 {
        q.facts.push(q.facts[orig.raw as usize]);
    }
    id
}

pub fn build_operand_mask(q: &Query) -> Vec<bool> {
    let mut mask = vec![false; q.exprs.len()];
    for &op in q.operands.iter() {
        if (op.node.raw as u64) < mask.len() as u64 {
            mask[op.node.raw as usize] = true;
        }
    }
    mask
}

/// True when `e` depends on a row column, subquery/aggregate, or parameter site.
/// `was_operand` preserves operand sites after `resolve_operands` rewrites
/// `.Extension` nodes to `.Lit`.
pub fn expr_uses_row(q: &Query, e: ExprId, depth: u32, was_operand: &[bool]) -> bool {
    if depth >= MAX_EXPR_DEPTH {
        return true;
    }
    if e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    if (e.raw as u64) < was_operand.len() as u64 && was_operand[e.raw as usize] {
        return true;
    }
    let node = q.exprs[e.raw as usize];
    if node.register_coll.is_some() {
        return true;
    }
    match node.kind {
        ExprKind::Col(_)
        | ExprKind::Rowid
        | ExprKind::CmpCol(_)
        | ExprKind::Name(_)
        | ExprKind::Extension(_)
        | ExprKind::SetTest(_)
        | ExprKind::Agg(_)
        | ExprKind::Win(_) => true,
        ExprKind::Lit(_) | ExprKind::Truth(_) | ExprKind::Star => false,
        _ => expr_any_std_child(q, node.kind, ExprWalk::UsesRow, depth + 1, &[], was_operand),
    }
}

#[derive(Clone, Copy, Debug)]
pub enum TmpScope {
    Bound,
    Clause,
}

pub fn col_index_is_virtual(cols: &[ColSpec], ci: u32) -> bool {
    ci != ROWID_COL && (ci as u64 >= cols.len() as u64 || cols[ci as usize].generated_virtual)
}

pub fn literal_text_len(v: Val) -> u64 {
    match v {
        Val::Null => 0,
        Val::Int(_) => 20,
        Val::Real(_) => 32,
        Val::Text { len, .. }
        | Val::LitText { len, .. }
        | Val::Blob { len, .. }
        | Val::LitBlob { len, .. }
        | Val::AggText { len, .. }
        | Val::AggBlob { len, .. }
        | Val::JsonText { len, .. } => len as u64,
    }
}

/// Upper bound in bytes on the text produced by an `||` operand, charging every
/// intermediate concatenation appended to the per-row scratch buffer `tmp`
/// against the single shared `budget`.
pub fn safe_concat_len(
    q: &Query,
    e: ExprId,
    cols: &[ColSpec],
    depth: u32,
    param_fails: bool,
    budget: &mut u64,
) -> Option<u64> {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return None;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(v) => Some(literal_text_len(v)),
        ExprKind::Truth(_) => Some(1),
        ExprKind::Alias(x) | ExprKind::Positive(x) => {
            safe_concat_len(q, x, cols, depth + 1, param_fails, budget)
        }
        ExprKind::Neg(x) => {
            if expr_tmp_ok(q, x, cols, depth + 1, param_fails, TmpScope::Bound, budget) {
                Some(32)
            } else {
                None
            }
        }
        ExprKind::Not(x) => {
            if expr_tmp_ok(q, x, cols, depth + 1, param_fails, TmpScope::Bound, budget) {
                Some(1)
            } else {
                None
            }
        }
        ExprKind::IsNull(x) => {
            if expr_tmp_ok(
                q,
                x.operand,
                cols,
                depth + 1,
                param_fails,
                TmpScope::Bound,
                budget,
            ) {
                Some(1)
            } else {
                None
            }
        }
        ExprKind::Bin(x) if x.op == OP_CONCAT => {
            let Some(a) = safe_concat_len(q, x.lhs, cols, depth + 1, param_fails, budget) else {
                return None;
            };
            let Some(b) = safe_concat_len(q, x.rhs, cols, depth + 1, param_fails, budget) else {
                return None;
            };
            if a > *budget || b > *budget - a {
                return None;
            }
            let total: u64 = a + b;
            *budget -= total;
            Some(total)
        }
        ExprKind::Bin(x) if x.op != OP_ARROW && x.op != OP_ARROW2 => {
            if expr_tmp_ok(
                q,
                x.lhs,
                cols,
                depth + 1,
                param_fails,
                TmpScope::Bound,
                budget,
            ) && expr_tmp_ok(
                q,
                x.rhs,
                cols,
                depth + 1,
                param_fails,
                TmpScope::Bound,
                budget,
            ) {
                Some(32)
            } else {
                None
            }
        }
        // Unbound parameters stay allowed during prepare when `param_fails` is false;
        // SELECT, non-deferred DML, views, triggers, and deferred DML on non-empty
        // tables re-check concrete lengths after `resolve_operands`. Prepared deferred
        // UPDATE/DELETE on an empty table checks in `validate_deferred_query` with
        // `.Extension` and never evaluates rows at execution, so it cannot write `tmp`.
        ExprKind::Extension(_) => {
            if param_fails {
                None
            } else {
                Some(0)
            }
        }
        _ => None,
    }
}

/// True only when `e` cannot fail or append unbounded bytes to `tmp` and its
/// cumulative `||` writes fit inside the single shared `budget`.
pub fn expr_tmp_ok(
    q: &Query,
    e: ExprId,
    cols: &[ColSpec],
    depth: u32,
    param_fails: bool,
    scope: TmpScope,
    budget: &mut u64,
) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    let kind = q.exprs[e.raw as usize].kind;
    if let Some(v) = expr_col_is_virtual(q, kind, cols) {
        return !v;
    }
    match kind {
        ExprKind::Lit(_) | ExprKind::Truth(_) | ExprKind::Rowid => true,
        ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            expr_tmp_ok(q, x, cols, depth + 1, param_fails, scope, budget)
        }
        ExprKind::IsNull(x) => {
            expr_tmp_ok(q, x.operand, cols, depth + 1, param_fails, scope, budget)
        }
        ExprKind::And(x, y) | ExprKind::Or(x, y) => {
            expr_tmp_ok(q, x, cols, depth + 1, param_fails, scope, budget)
                && expr_tmp_ok(q, y, cols, depth + 1, param_fails, scope, budget)
        }
        ExprKind::Bin(x) if x.op == OP_CONCAT => {
            safe_concat_len(q, e, cols, depth, param_fails, budget).is_some()
        }
        ExprKind::Bin(x) => {
            x.op != OP_ARROW
                && x.op != OP_ARROW2
                && expr_tmp_ok(q, x.lhs, cols, depth + 1, param_fails, scope, budget)
                && expr_tmp_ok(q, x.rhs, cols, depth + 1, param_fails, scope, budget)
        }
        ExprKind::Between(x) => {
            expr_tmp_ok(q, x.operand, cols, depth + 1, param_fails, scope, budget)
                && expr_tmp_ok(q, x.lo, cols, depth + 1, param_fails, scope, budget)
                && expr_tmp_ok(q, x.hi, cols, depth + 1, param_fails, scope, budget)
        }
        ExprKind::InList(x) => {
            let base = x.first as u64;
            let count = x.count as u64;
            if count > q.args.len() as u64 || base > q.args.len() as u64 - count {
                return false;
            }
            if !expr_tmp_ok(q, x.operand, cols, depth + 1, param_fails, scope, budget) {
                return false;
            }
            for k in 0..count {
                if !expr_tmp_ok(
                    q,
                    q.args[(base + k) as usize],
                    cols,
                    depth + 1,
                    param_fails,
                    scope,
                    budget,
                ) {
                    return false;
                }
            }
            true
        }
        ExprKind::Call(x)
            if matches!(scope, TmpScope::Clause)
                && matches!(
                    x.func,
                    Scalar::SearchedCase | Scalar::SimpleCase | Scalar::If
                ) =>
        {
            let base = x.first as u64;
            let count = x.count as u64;
            if count > q.args.len() as u64 || base > q.args.len() as u64 - count {
                return false;
            }
            for k in 0..count {
                if !expr_tmp_ok(
                    q,
                    q.args[(base + k) as usize],
                    cols,
                    depth + 1,
                    param_fails,
                    scope,
                    budget,
                ) {
                    return false;
                }
            }
            true
        }
        ExprKind::SetTest(st)
            if matches!(scope, TmpScope::Clause)
                && (st.id as u64) < q.sets.len() as u64
                && matches!(
                    st.kind,
                    TestKind::RowListBetween(_) | TestKind::RowSubBetween(_)
                ) =>
        {
            let set = &q.sets[st.id as usize];
            let base = set.probe_first as u64;
            let count = row_test_args(set, st.kind);
            if count > q.args.len() as u64 || base > q.args.len() as u64 - count {
                return false;
            }
            for k in 0..count {
                if !expr_tmp_ok(
                    q,
                    q.args[(base + k) as usize],
                    cols,
                    depth + 1,
                    param_fails,
                    scope,
                    budget,
                ) {
                    return false;
                }
            }
            true
        }
        ExprKind::Extension(_) => !param_fails,
        _ => false,
    }
}

pub fn clause_tmp_budget_ok(
    q: &Query,
    roots: &[ExprId],
    cols: &[ColSpec],
    param_fails: bool,
) -> bool {
    let mut budget: u64 = MAX_BUFFERED_RECORD / 4;
    for &r in roots.iter() {
        if !expr_tmp_ok(q, r, cols, 0, param_fails, TmpScope::Clause, &mut budget) {
            return false;
        }
    }
    true
}

pub fn mark_expr_reach(q: &Query, e: ExprId, depth: u32, seen: &mut Vec<bool>) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    let idx = e.raw as u64;
    if seen[idx as usize] {
        return true;
    }
    seen[idx as usize] = true;
    match q.exprs[idx as usize].kind {
        ExprKind::Lit(_)
        | ExprKind::Truth(_)
        | ExprKind::Rowid
        | ExprKind::CmpCol(_)
        | ExprKind::Col(_)
        | ExprKind::Name(_)
        | ExprKind::Star
        | ExprKind::Extension(_)
        | ExprKind::Agg(_)
        | ExprKind::Win(_) => true,
        ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            mark_expr_reach(q, x, depth + 1, seen)
        }
        ExprKind::IsNull(x) => mark_expr_reach(q, x.operand, depth + 1, seen),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            mark_expr_reach(q, a, depth + 1, seen) && mark_expr_reach(q, b, depth + 1, seen)
        }
        ExprKind::Bin(x) => {
            mark_expr_reach(q, x.lhs, depth + 1, seen) && mark_expr_reach(q, x.rhs, depth + 1, seen)
        }
        ExprKind::Between(x) => {
            mark_expr_reach(q, x.operand, depth + 1, seen)
                && mark_expr_reach(q, x.lo, depth + 1, seen)
                && mark_expr_reach(q, x.hi, depth + 1, seen)
        }
        ExprKind::Like(x) => {
            mark_expr_reach(q, x.operand, depth + 1, seen)
                && mark_expr_reach(q, x.pattern, depth + 1, seen)
                && (match x.escape {
                    Some(es) => mark_expr_reach(q, es, depth + 1, seen),
                    None => true,
                })
        }
        ExprKind::InList(x) => {
            let base = x.first as u64;
            let count = x.count as u64;
            if count > q.args.len() as u64 || base > q.args.len() as u64 - count {
                return false;
            }
            if !mark_expr_reach(q, x.operand, depth + 1, seen) {
                return false;
            }
            for k in 0..count {
                if !mark_expr_reach(q, q.args[(base + k) as usize], depth + 1, seen) {
                    return false;
                }
            }
            true
        }
        ExprKind::Call(x) => {
            let base = x.first as u64;
            let count = x.count as u64;
            if count > q.args.len() as u64 || base > q.args.len() as u64 - count {
                return false;
            }
            for k in 0..count {
                if !mark_expr_reach(q, q.args[(base + k) as usize], depth + 1, seen) {
                    return false;
                }
            }
            true
        }
        ExprKind::SetTest(st) => {
            if st.id as u64 >= q.sets.len() as u64 {
                return false;
            }
            let set = &q.sets[st.id as usize];
            if matches!(
                st.kind,
                TestKind::In(_)
                    | TestKind::SelfIn(_)
                    | TestKind::Exists(_)
                    | TestKind::Scalar(..)
                    | TestKind::RowScalar(..)
            ) && !mark_expr_reach(q, st.probe, depth + 1, seen)
            {
                return false;
            }
            let base = set.probe_first as u64;
            let count = row_test_args(set, st.kind);
            if count > q.args.len() as u64 || base > q.args.len() as u64 - count {
                return false;
            }
            for k in 0..count {
                if !mark_expr_reach(q, q.args[(base + k) as usize], depth + 1, seen) {
                    return false;
                }
            }
            true
        }
    }
}

pub fn mark_opt_reach(q: &Query, opt: Option<ExprId>, seen: &mut Vec<bool>) -> bool {
    match opt {
        Some(e) => mark_expr_reach(q, e, 0, seen),
        None => true,
    }
}

pub fn between_expr_fails(
    q: &Query,
    e: ExprId,
    cols: &[ColSpec],
    allow_concat: bool,
    budget: &mut u64,
) -> bool {
    if !allow_concat {
        return between_bound_may_fail(q, e, cols, 0);
    }
    !expr_tmp_ok(q, e, cols, 0, false, TmpScope::Bound, budget)
}

/// True when `e` contains an unbound parameter or a subquery target (which may
/// be lowered to `.Lit(Null)` while describing a statement). Fails closed on
/// depth overflow, out-of-range indices, and unknown expression kinds.
pub fn is_pure_row_list_kind(k: TestKind) -> bool {
    matches!(
        k,
        TestKind::RowListCmp(_)
            | TestKind::RowListBetween(_)
            | TestKind::RowCase(_)
            | TestKind::RowListIn(_, 0)
    )
}

pub fn expr_has_param_or_sub_mode(q: &Query, e: ExprId, allow_row_list: bool, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return true;
    }
    let node = q.exprs[e.raw as usize];
    if (node.hint & (EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN)) != 0
        || find_sub_by_target(q, e).is_some()
    {
        return true;
    }
    match node.kind {
        ExprKind::Lit(_)
        | ExprKind::Truth(_)
        | ExprKind::Col(_)
        | ExprKind::Rowid
        | ExprKind::CmpCol(_)
        | ExprKind::Star => false,
        ExprKind::Name(_) | ExprKind::Extension(_) | ExprKind::Agg(_) | ExprKind::Win(_) => true,
        ExprKind::InList(x) if x.count == 0 => false,
        ExprKind::SetTest(x) => {
            if matches!(x.kind, TestKind::RowListIn(_, 0)) {
                return !allow_row_list;
            }
            if !allow_row_list || !is_pure_row_list_kind(x.kind) {
                return true;
            }
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                return true;
            };
            if visit_probe && expr_has_param_or_sub_mode(q, x.probe, true, depth + 1) {
                return true;
            }
            for k in 0..n {
                if expr_has_param_or_sub_mode(q, q.args[(base + k) as usize], true, depth + 1) {
                    return true;
                }
            }
            false
        }
        _ => {
            let wm = if allow_row_list {
                ExprWalk::ParamOrSubRow
            } else {
                ExprWalk::ParamOrSub
            };
            expr_any_std_child(q, node.kind, wm, depth + 1, &[], &[])
        }
    }
}

pub fn expr_has_param_or_sub(q: &Query, e: ExprId, depth: u32) -> bool {
    expr_has_param_or_sub_mode(q, e, false, depth)
}

/// True when `e` is already bound and safe to evaluate against a materialized join prefix
/// (all `.Col` sources checked separately; excludes unlowered per-row subqueries, `.Rowid`,
/// `.Name`, `.Extension`, `.Agg`, `.Win`, `.RowHold`, and set-backed `.DeferredErr`;
/// sentinel `.DeferredErr` with `id == std.u32.MAX` unconditionally returns its stored error).
pub fn expr_eval_safe_prefix(q: &Query, e: ExprId, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    if let Some(si) = find_sub_by_target(q, e)
        && q.subqueries[si as usize].per_row
    {
        return false;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(_)
        | ExprKind::Truth(_)
        | ExprKind::Col(_)
        | ExprKind::CmpCol(_)
        | ExprKind::Star => true,
        ExprKind::Rowid
        | ExprKind::Name(_)
        | ExprKind::Extension(_)
        | ExprKind::Agg(_)
        | ExprKind::Win(_) => false,
        ExprKind::InList(x) if x.count == 0 => true,
        ExprKind::SetTest(x) => {
            if matches!(x.kind, TestKind::RowListIn(_, 0)) {
                return true;
            }
            if matches!(x.kind, TestKind::RowHold) {
                return false;
            }
            if matches!(x.kind, TestKind::DeferredErr(_)) {
                return x.id == u32::MAX;
            }
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                return false;
            };
            if visit_probe && !expr_eval_safe_prefix(q, x.probe, depth + 1) {
                return false;
            }
            for k in 0..n {
                if !expr_eval_safe_prefix(q, q.args[(base + k) as usize], depth + 1) {
                    return false;
                }
            }
            true
        }
        _ => !expr_any_std_child(
            q,
            q.exprs[e.raw as usize].kind,
            ExprWalk::SafePrefix,
            depth + 1,
            &[],
            &[],
        ),
    }
}

pub fn between_has_indexed_risk(
    t: TableRef<'_>,
    q: &Query,
    node: ExprNode,
    allow_concat: bool,
    was_operand: &[bool],
    budget: &mut u64,
) -> bool {
    match node.kind {
        ExprKind::Between(x) => {
            let row_in_bound =
                expr_uses_row(q, x.lo, 0, was_operand) || expr_uses_row(q, x.hi, 0, was_operand);
            let has_row = expr_uses_row(q, x.operand, 0, was_operand) || row_in_bound;
            let lo_ep =
                (x.lo.raw as u64) < q.facts.len() as u64 && q.facts[x.lo.raw as usize].ep_collate;
            let lo_fail = between_expr_fails(q, x.lo, t.cols, allow_concat, budget);
            let hi_fail = between_expr_fails(q, x.hi, t.cols, allow_concat, budget);
            let op_fail =
                row_in_bound && between_expr_fails(q, x.operand, t.cols, allow_concat, budget);
            let hi_param = if !lo_ep || lo_fail || hi_fail {
                false
            } else if allow_concat {
                expr_has_param_or_sub(q, x.hi, 0)
            } else {
                expr_may_fail(q, x.hi, t.cols, 0)
            };
            (has_row && (lo_fail || hi_fail || op_fail))
                || (lo_ep && (lo_fail || hi_fail || hi_param))
        }
        ExprKind::SetTest(st) if (st.id as u64) < q.sets.len() as u64 => {
            if matches!(
                st.kind,
                TestKind::RowListBetween(_) | TestKind::RowSubBetween(_)
            ) {
                let set = &q.sets[st.id as usize];
                let w = set.width as u64;
                let base = set.probe_first as u64;
                let is_list = matches!(st.kind, TestKind::RowListBetween(_));
                let lo_off: u64 = if is_list { w } else { 0 };
                let mut row_in_lhs = false;
                let mut row_in_bound = false;
                let mut fail_in_lhs = false;
                let mut fail_in_bound = false;
                let mut has_lo_ep = false;
                let mut has_lo_ep_fail = false;
                for j in 0..w {
                    if is_list {
                        let lhs = q.args[(base + j) as usize];
                        if expr_uses_row(q, lhs, 0, was_operand) {
                            row_in_lhs = true;
                        }
                        if between_expr_fails(q, lhs, t.cols, allow_concat, budget) {
                            fail_in_lhs = true;
                        }
                    }
                    let lo = q.args[(base + lo_off + j) as usize];
                    let hi = q.args[(base + lo_off + w + j) as usize];
                    if expr_uses_row(q, lo, 0, was_operand) || expr_uses_row(q, hi, 0, was_operand)
                    {
                        row_in_bound = true;
                    }
                    let lo_fail = between_expr_fails(q, lo, t.cols, allow_concat, budget);
                    let hi_fail = between_expr_fails(q, hi, t.cols, allow_concat, budget);
                    if lo_fail || hi_fail {
                        fail_in_bound = true;
                    }
                    if (lo.raw as u64) < q.facts.len() as u64 && q.facts[lo.raw as usize].ep_collate
                    {
                        has_lo_ep = true;
                    }
                    let hi_param = if lo_fail || hi_fail {
                        false
                    } else if allow_concat {
                        expr_has_param_or_sub(q, hi, 0)
                    } else {
                        expr_may_fail(q, hi, t.cols, 0)
                    };
                    if lo_fail || hi_fail || hi_param {
                        has_lo_ep_fail = true;
                    }
                }
                ((row_in_lhs || row_in_bound) && (fail_in_bound || (row_in_bound && fail_in_lhs)))
                    || (has_lo_ep && has_lo_ep_fail)
            } else {
                false
            }
        }
        _ => false,
    }
}

/// Reject non-aggregate row-dependent BETWEEN predicates reached conditionally
/// in HAVING even when wrapped in COLLATE, since SQLite can push GROUP BY
/// column predicates into WHERE while leaving short-circuiting disabled.
pub fn reject_having_collate_between(
    t: TableRef<'_>,
    q: &Query,
    e: ExprId,
    depth: u32,
    was_operand: &[bool],
) -> Result<(), Error> {
    if depth >= MAX_EXPR_DEPTH {
        return Err(Error::Unsupported);
    }
    if e.raw as u64 >= q.exprs.len() as u64 {
        return Ok(());
    }
    let node = q.exprs[e.raw as usize];
    match node.kind {
        ExprKind::Between(_) | ExprKind::SetTest(_) => {
            let is_agg = (e.raw as u64) < q.facts.len() as u64 && q.facts[e.raw as usize].aggregate;
            let mut strict_budget: u64 = 0;
            if !is_agg
                && between_has_indexed_risk(t, q, node, false, was_operand, &mut strict_budget)
            {
                return Err(Error::Unsupported);
            };
            Ok(())
        }
        ExprKind::Not(x) => reject_having_collate_between(t, q, x, depth + 1, was_operand),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            reject_having_collate_between(t, q, a, depth + 1, was_operand)?;
            reject_having_collate_between(t, q, b, depth + 1, was_operand)
        }
        ExprKind::Bin(x) if (x.op == CMP_IS || x.op == CMP_IS_NOT) => {
            if expr_truth_literal(q, x.rhs).is_some() {
                reject_having_collate_between(t, q, x.lhs, depth + 1, was_operand)?;
            };
            Ok(())
        }
        ExprKind::Alias(inner) => {
            if (node.hint & EXPR_HINT_STRIP_DECL_COLL) == 0 {
                reject_having_collate_between(t, q, inner, depth + 1, was_operand)?;
            };
            Ok(())
        }
        ExprKind::Call(x) if matches!(x.func, Scalar::SearchedCase | Scalar::If) => {
            let base = x.first as u64;
            let n = x.count as u64;
            let mut k: u64 = 0;
            while k + 1 < n {
                reject_having_collate_between(
                    t,
                    q,
                    q.args[(base + k) as usize],
                    depth + 1,
                    was_operand,
                )?;
                k += 2;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Fail closed when any conditional BETWEEN with a row-dependent operand or
/// bound, or an explicit-COLLATE lower bound, has a potentially failing seek
/// bound in a query with sources, because
/// SQLite's planner may evaluate range constraints ahead of the opposite bound
/// or sibling terms across indexes, integer primary keys, WITHOUT ROWID, OR
/// plans, pushed HAVING predicates, and views.
///
/// `OP_CONCAT` is relaxed solely for conditional `BETWEEN` nodes reachable only
/// from `WHERE`/`ON` (where `tmp` is cleared before evaluation) and only when all
/// `WHERE`/`ON` roots together fit within a single shared `MAX_BUFFERED_RECORD / 4`
/// scratch budget without unbounded `tmp`-writing expressions. `HAVING`, `SELECT`,
/// `ORDER BY`, `GROUP BY`, and aggregate filters stay fail-closed.
pub fn reject_indexed_between(t: TableRef<'_>, q: &Query) -> Result<(), Error> {
    if q.sources.is_empty() {
        return Ok(());
    }
    let mut strict_budget: u64 = 0;
    let mut check_budget: u64 = MAX_BUFFERED_RECORD / 4;
    let mut checked_ops = false;
    let mut was_operand: Vec<bool> = Vec::new();
    let mut checked_clean = false;
    let mut clean_ok = false;
    let mut in_clean: Vec<bool> = Vec::new();
    let mut in_other: Vec<bool> = Vec::new();
    for i in 0..q.exprs.len() as u64 {
        let node = q.exprs[i as usize];
        let is_cond = match node.kind {
            ExprKind::Between(_) => (node.hint & (EXPR_HINT_BET_TRUE | EXPR_HINT_BET_FALSE)) != 0,
            ExprKind::SetTest(st) if (st.id as u64) < q.sets.len() as u64 => {
                matches!(
                    st.kind,
                    TestKind::RowListBetween(_) | TestKind::RowSubBetween(_)
                ) && matches!(
                    q.sets[st.id as usize].between_mode,
                    BetweenMode::CondTrue | BetweenMode::CondFalse
                )
            }
            _ => false,
        };
        if !is_cond {
            continue;
        }
        if !checked_ops && !q.operands.is_empty() {
            checked_ops = true;
            was_operand = build_operand_mask(q);
        }
        if !between_has_indexed_risk(t, q, node, false, &was_operand, &mut strict_budget) {
            continue;
        }
        if !checked_clean {
            checked_clean = true;
            let n = q.exprs.len() as u64;
            in_clean = vec![false; n as usize];
            in_other = vec![false; n as usize];
            let mut roots: Vec<ExprId> = Vec::new();
            if let Some(fe) = q.filter {
                roots.push(fe);
            }
            for s in q.sources.iter() {
                if let Some(oe) = s.on {
                    roots.push(oe);
                }
            }
            let mut ok = !roots.is_empty() && clause_tmp_budget_ok(q, &roots, t.cols, false);
            for &r in roots.iter() {
                if ok && !mark_expr_reach(q, r, 0, &mut in_clean) {
                    ok = false;
                }
            }
            if ok && !mark_opt_reach(q, q.having, &mut in_other) {
                ok = false;
            }
            for c in q.cols.iter() {
                if ok && !c.is_star && !mark_expr_reach(q, c.expr, 0, &mut in_other) {
                    ok = false;
                }
            }
            for &o in q.order.iter() {
                if ok && !mark_expr_reach(q, o.expr, 0, &mut in_other) {
                    ok = false;
                }
            }
            for &g in q.group_by.iter() {
                if ok && !mark_expr_reach(q, g, 0, &mut in_other) {
                    ok = false;
                }
            }
            for &a in q.agg_args.iter() {
                if ok
                    && (!mark_opt_reach(q, a.arg, &mut in_other)
                        || !mark_opt_reach(q, a.separator, &mut in_other)
                        || !mark_opt_reach(q, a.filter, &mut in_other))
                {
                    ok = false;
                }
            }
            for w in q.windows.iter() {
                if ok
                    && (!mark_opt_reach(q, w.agg.arg, &mut in_other)
                        || !mark_opt_reach(q, w.agg.separator, &mut in_other)
                        || !mark_opt_reach(q, w.agg.filter, &mut in_other)
                        || !mark_opt_reach(q, w.arg0, &mut in_other)
                        || !mark_opt_reach(q, w.arg1, &mut in_other)
                        || !mark_opt_reach(q, w.arg2, &mut in_other))
                {
                    ok = false;
                }
                for k in 0..w.spec.part_count as u64 {
                    if ok
                        && !mark_expr_reach(
                            q,
                            q.win_parts[(w.spec.part_first as u64 + k) as usize],
                            0,
                            &mut in_other,
                        )
                    {
                        ok = false;
                    }
                }
                for k in 0..w.spec.ord_count as u64 {
                    if ok
                        && !mark_expr_reach(
                            q,
                            q.win_orders[(w.spec.ord_first as u64 + k) as usize].expr,
                            0,
                            &mut in_other,
                        )
                    {
                        ok = false;
                    }
                }
                if let Some(fr) = w.spec.frame
                    && ok
                    && (!mark_opt_reach(q, fr.start.expr, &mut in_other)
                        || !mark_opt_reach(q, fr.end.expr, &mut in_other))
                {
                    ok = false;
                }
            }
            for vr in q.value_rows.iter() {
                for &ve in vr.iter() {
                    if ok && !mark_expr_reach(q, ve, 0, &mut in_other) {
                        ok = false;
                    }
                }
            }
            clean_ok = ok;
        }
        if !clean_ok
            || !in_clean[i as usize]
            || in_other[i as usize]
            || between_has_indexed_risk(t, q, node, true, &was_operand, &mut check_budget)
        {
            return Err(Error::Unsupported);
        }
    }
    if let Some(e) = q.having {
        if !checked_ops && !q.operands.is_empty() {
            was_operand = build_operand_mask(q);
        }
        reject_having_collate_between(t, q, e, 0, &was_operand)?;
    };
    Ok(())
}

pub fn set_between_hint(q: &mut Query, e: ExprId, mode: BetweenMode) {
    let mut h = q.exprs[e.raw as usize].hint;
    if (h & EXPR_HINT_BET_TRUE) != 0 {
        h -= EXPR_HINT_BET_TRUE;
    }
    if (h & EXPR_HINT_BET_FALSE) != 0 {
        h -= EXPR_HINT_BET_FALSE;
    }
    let bit: u8 = if matches!(mode, BetweenMode::CondTrue) {
        EXPR_HINT_BET_TRUE
    } else if matches!(mode, BetweenMode::CondFalse) {
        EXPR_HINT_BET_FALSE
    } else {
        0
    };
    q.exprs[e.raw as usize].hint = h | bit;
}

pub fn clone_cond_alias(
    q: &mut Query,
    e: ExprId,
    mode: BetweenMode,
    allow_collate: bool,
    depth: u32,
) -> Option<ExprId> {
    if depth >= MAX_EXPR_DEPTH {
        return None;
    }
    if !allow_collate && q.exprs[e.raw as usize].collate.is_some() {
        return None;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Between(x) => {
            let nid = push_cloned_expr(q, e, ExprKind::Between(x));
            set_between_hint(q, nid, mode);
            Some(nid)
        }
        ExprKind::SetTest(st) if (st.id as u64) < q.sets.len() as u64 => {
            if matches!(
                st.kind,
                TestKind::RowListBetween(_) | TestKind::RowSubBetween(_)
            ) {
                let nid = q.sets.len() as u64 as u32;
                let cloned = clone_between_membership(&q.sets[st.id as usize], mode);
                q.sets.push(cloned);
                return Some(push_cloned_expr(
                    q,
                    e,
                    ExprKind::SetTest(SetTest {
                        probe: st.probe,
                        id: nid,
                        kind: st.kind,
                    }),
                ));
            }
            None
        }
        ExprKind::Not(x) => {
            let flipped = if matches!(mode, BetweenMode::CondTrue) {
                BetweenMode::CondFalse
            } else {
                BetweenMode::CondTrue
            };
            let Some(nx) = clone_cond_alias(q, x, flipped, false, depth + 1) else {
                return None;
            };
            Some(push_cloned_expr(q, e, ExprKind::Not(nx)))
        }
        ExprKind::And(a, b) => {
            let na = clone_cond_alias(q, a, mode, allow_collate, depth + 1);
            let nb = clone_cond_alias(q, b, mode, allow_collate, depth + 1);
            if na.is_none() && nb.is_none() {
                return None;
            }
            Some(push_cloned_expr(
                q,
                e,
                ExprKind::And(na.unwrap_or(a), nb.unwrap_or(b)),
            ))
        }
        ExprKind::Or(a, b) => {
            let na = clone_cond_alias(q, a, mode, false, depth + 1);
            let nb = clone_cond_alias(q, b, mode, false, depth + 1);
            if na.is_none() && nb.is_none() {
                return None;
            }
            Some(push_cloned_expr(
                q,
                e,
                ExprKind::Or(na.unwrap_or(a), nb.unwrap_or(b)),
            ))
        }
        ExprKind::Bin(x) if (x.op == CMP_IS || x.op == CMP_IS_NOT) => {
            if let Some(want) = expr_truth_literal(q, x.rhs) {
                let target = if want {
                    BetweenMode::CondTrue
                } else {
                    BetweenMode::CondFalse
                };
                let Some(nl) = clone_cond_alias(q, x.lhs, target, false, depth + 1) else {
                    return None;
                };
                return Some(push_cloned_expr(
                    q,
                    e,
                    ExprKind::Bin(ExprBin {
                        op: x.op,
                        lhs: nl,
                        rhs: x.rhs,
                    }),
                ));
            }
            None
        }
        ExprKind::Alias(inner) => {
            if (q.exprs[e.raw as usize].hint & EXPR_HINT_STRIP_DECL_COLL) != 0 {
                return None;
            }
            clone_cond_alias(q, inner, mode, allow_collate, depth + 1)
        }
        _ => None,
    }
}

pub fn mark_cond_expr(
    q: &mut Query,
    e: ExprId,
    mode: BetweenMode,
    allow_collate: bool,
    depth: u32,
) {
    if depth >= MAX_EXPR_DEPTH {
        return;
    }
    if !allow_collate && q.exprs[e.raw as usize].collate.is_some() {
        return;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Between(_) => set_between_hint(q, e, mode),
        ExprKind::Not(x) => {
            let flipped = if matches!(mode, BetweenMode::CondTrue) {
                BetweenMode::CondFalse
            } else {
                BetweenMode::CondTrue
            };
            mark_cond_expr(q, x, flipped, false, depth + 1);
        }
        ExprKind::And(a, b) => {
            mark_cond_expr(q, a, mode, allow_collate, depth + 1);
            mark_cond_expr(q, b, mode, allow_collate, depth + 1);
        }
        ExprKind::Or(a, b) => {
            mark_cond_expr(q, a, mode, false, depth + 1);
            mark_cond_expr(q, b, mode, false, depth + 1);
        }
        ExprKind::Bin(x) if (x.op == CMP_IS || x.op == CMP_IS_NOT) => {
            if let Some(want) = expr_truth_literal(q, x.rhs) {
                let target = if want {
                    BetweenMode::CondTrue
                } else {
                    BetweenMode::CondFalse
                };
                mark_cond_expr(q, x.lhs, target, false, depth + 1);
            }
        }
        ExprKind::SetTest(st) if (st.id as u64) < q.sets.len() as u64 => {
            if matches!(
                st.kind,
                TestKind::RowListBetween(_) | TestKind::RowSubBetween(_)
            ) {
                q.sets[st.id as usize].between_mode = mode;
            }
        }
        ExprKind::Alias(inner) => {
            if (q.exprs[e.raw as usize].hint & EXPR_HINT_STRIP_DECL_COLL) != 0 {
                return;
            }
            if let Some(repl) = clone_cond_alias(q, inner, mode, allow_collate, depth + 1) {
                q.exprs[e.raw as usize].kind = ExprKind::Alias(repl);
            }
        }
        _ => {}
    }
}

pub fn mark_between_cond(q: &mut Query) {
    let filter_collate = !q.cols.is_empty() || !q.sources.is_empty();
    if let Some(e) = q.filter {
        mark_cond_expr(q, e, BetweenMode::CondTrue, filter_collate, 0);
    }
    if let Some(e) = q.having {
        mark_cond_expr(q, e, BetweenMode::CondTrue, false, 0);
    }
    for i in 0..q.sources.len() as u64 {
        if let Some(e) = q.sources[i as usize].on {
            mark_cond_expr(q, e, BetweenMode::CondTrue, true, 0);
        }
    }
    for i in 0..q.agg_args.len() as u64 {
        if let Some(e) = q.agg_args[i as usize].filter {
            mark_cond_expr(q, e, BetweenMode::CondTrue, false, 0);
        }
    }
    for i in 0..q.windows.len() as u64 {
        if let Some(e) = q.windows[i as usize].agg.filter {
            mark_cond_expr(q, e, BetweenMode::CondTrue, false, 0);
        }
    }
    for i in 0..q.exprs.len() as u64 {
        if let ExprKind::Call(x) = q.exprs[i as usize].kind
            && matches!(x.func, Scalar::SearchedCase | Scalar::If)
        {
            let base = x.first as u64;
            let n = x.count as u64;
            let mut k: u64 = 0;
            while k + 1 < n {
                {
                    let e = q.args[(base + k) as usize];
                    mark_cond_expr(q, e, BetweenMode::CondTrue, false, 0)
                };
                k += 2;
            }
        }
    }
}

pub fn col_aff_kind_of(q: &Query, e: ExprId, depth: u32) -> ColAffKind {
    if depth >= MAX_EXPR_DEPTH {
        return ColAffKind::Unknown;
    }
    let aff = q.facts[e.raw as usize].aff;
    if matches!(aff, Affinity::Text) {
        return ColAffKind::Text;
    }
    if numeric_affinity(aff) {
        let node = q.exprs[e.raw as usize];
        if node.collate.is_none()
            && let ExprKind::Call(c) = node.kind
            && matches!(c.func, Scalar::Cast(_))
        {
            return ColAffKind::CastNum;
        }
        return ColAffKind::Num;
    }
    if matches!(aff, Affinity::Blob) {
        return ColAffKind::Blob;
    }
    if (q.exprs[e.raw as usize].hint & EXPR_HINT_SCALAR_SUB) != 0 {
        return ColAffKind::Unknown;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(v) => {
            if is_num(v) {
                ColAffKind::Num
            } else if is_text(v) {
                ColAffKind::Text
            } else {
                ColAffKind::AnyNull
            }
        }
        ExprKind::Truth(_)
        | ExprKind::Rowid
        | ExprKind::Not(_)
        | ExprKind::Neg(_)
        | ExprKind::And(_, _)
        | ExprKind::Or(_, _)
        | ExprKind::IsNull(_)
        | ExprKind::InList(_)
        | ExprKind::Between(_)
        | ExprKind::CmpCol(_) => ColAffKind::Num,
        ExprKind::Like(x) => {
            if x.negated {
                ColAffKind::Num
            } else {
                ColAffKind::Unknown
            }
        }
        ExprKind::Alias(x) | ExprKind::Positive(x) => col_aff_kind_of(q, x, depth + 1),
        ExprKind::Bin(x) => {
            if x.op == OP_CONCAT {
                ColAffKind::Text
            } else if x.op == OP_ARROW || x.op == OP_ARROW2 {
                ColAffKind::Unknown
            } else {
                ColAffKind::Num
            }
        }
        ExprKind::Call(c) => match c.func {
            Scalar::BitNot => ColAffKind::Num,
            Scalar::SearchedCase | Scalar::SimpleCase => {
                let base = c.first as u64;
                let n = c.count as u64;
                let start: u64 = if matches!(c.func, Scalar::SimpleCase) {
                    1
                } else {
                    0
                };
                let mut acc: ColAffKind = ColAffKind::AnyNull;
                let mut k: u64 = start + 1;
                while k < n {
                    acc = merge_aff_kind(
                        acc,
                        col_aff_kind_of(q, q.args[(base + k) as usize], depth + 1),
                    );
                    k += 2;
                }
                if (n - start) % 2 == 1 {
                    acc = merge_aff_kind(
                        acc,
                        col_aff_kind_of(q, q.args[(base + n - 1) as usize], depth + 1),
                    );
                }
                acc
            }
            _ => ColAffKind::Unknown,
        },
        ExprKind::SetTest(st) => match st.kind {
            TestKind::RowListCmp(_)
            | TestKind::RowListBetween(_)
            | TestKind::RowListIn(..)
            | TestKind::RowSubCmp(..)
            | TestKind::RowSubIn(_)
            | TestKind::RowSubBetween(_)
            | TestKind::RowScalar(..)
            | TestKind::In(_)
            | TestKind::SelfIn(_)
            | TestKind::Exists(_) => ColAffKind::Num,
            TestKind::RowCase(arms) | TestKind::RowSubCase(arms) => {
                if st.id as u64 >= q.sets.len() as u64 {
                    return ColAffKind::Unknown;
                }
                let set = &q.sets[st.id as usize];
                let w = set.width as u64;
                let base: u64 = set.probe_first as u64
                    + (if matches!(st.kind, TestKind::RowCase(_)) {
                        w
                    } else {
                        0
                    });
                let mut acc: ColAffKind = ColAffKind::AnyNull;
                for r in 0..arms as u64 {
                    acc = merge_aff_kind(
                        acc,
                        col_aff_kind_of(q, q.args[(base + r * (w + 1) + w) as usize], depth + 1),
                    );
                }
                merge_aff_kind(
                    acc,
                    col_aff_kind_of(
                        q,
                        q.args[(base + arms as u64 * (w + 1)) as usize],
                        depth + 1,
                    ),
                )
            }
            TestKind::Scalar(..) | TestKind::RowHold | TestKind::DeferredErr(_) => {
                ColAffKind::Unknown
            }
        },
        _ => ColAffKind::Unknown,
    }
}

pub fn merge_aff_kind(a: ColAffKind, b: ColAffKind) -> ColAffKind {
    match a {
        ColAffKind::AnyNull => {
            if matches!(b, ColAffKind::CastNum) {
                ColAffKind::Num
            } else {
                b
            }
        }
        ColAffKind::Text => {
            if matches!(b, ColAffKind::Text | ColAffKind::AnyNull) {
                ColAffKind::Text
            } else {
                ColAffKind::Blob
            }
        }
        ColAffKind::Num | ColAffKind::CastNum => {
            if matches!(
                b,
                ColAffKind::Num | ColAffKind::CastNum | ColAffKind::AnyNull
            ) {
                ColAffKind::Num
            } else {
                ColAffKind::Blob
            }
        }
        ColAffKind::Blob | ColAffKind::Unknown => ColAffKind::Blob,
    }
}

pub fn merge_col_affinity(
    a_decl: Affinity,
    a_kind: ColAffKind,
    b_decl: Affinity,
    b_kind: ColAffKind,
) -> (Affinity, ColAffKind) {
    let kind = merge_aff_kind(a_kind, b_kind);
    if matches!(a_decl, Affinity::None) && matches!(b_decl, Affinity::None) {
        return (Affinity::None, kind);
    }
    if matches!(a_decl, Affinity::Blob)
        || matches!(b_decl, Affinity::Blob)
        || matches!(kind, ColAffKind::Blob | ColAffKind::Unknown)
    {
        return (Affinity::Blob, ColAffKind::Blob);
    }
    let decl = if !matches!(a_decl, Affinity::None) {
        if matches!(a_kind, ColAffKind::CastNum) {
            Affinity::Numeric
        } else {
            a_decl
        }
    } else {
        b_decl
    };
    if matches!(decl, Affinity::Text) {
        if matches!(kind, ColAffKind::Text | ColAffKind::AnyNull) {
            (Affinity::Text, ColAffKind::Text)
        } else {
            (Affinity::Blob, ColAffKind::Blob)
        }
    } else if numeric_affinity(decl) {
        if matches!(kind, ColAffKind::Num | ColAffKind::AnyNull) {
            (decl, ColAffKind::Num)
        } else {
            (Affinity::Blob, ColAffKind::Blob)
        }
    } else {
        (Affinity::Blob, ColAffKind::Blob)
    }
}

pub fn expr_has_col_ref(q: &Query, e: ExprId, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH {
        return true;
    }
    let node = q.exprs[e.raw as usize];
    if node.register_coll.is_some() {
        return true;
    }
    match node.kind {
        ExprKind::Col(_) | ExprKind::Rowid | ExprKind::Agg(_) | ExprKind::Win(_) => true,
        ExprKind::Lit(_)
        | ExprKind::Truth(_)
        | ExprKind::Star
        | ExprKind::CmpCol(_)
        | ExprKind::Name(_)
        | ExprKind::Extension(_) => false,
        ExprKind::Bin(x) if (x.op == CMP_IS || x.op == CMP_IS_NOT) => true,
        ExprKind::InList(x) if x.count == 0 => false,
        ExprKind::SetTest(x) => {
            if matches!(x.kind, TestKind::RowListIn(_, 0)) {
                return false;
            }
            if matches!(x.kind, TestKind::RowListIn(..)) {
                return true;
            }
            if let TestKind::RowListCmp(op) = x.kind
                && (op == CMP_IS || op == CMP_IS_NOT)
            {
                return true;
            }
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                return if x.id == u32::MAX {
                    expr_has_col_ref(q, x.probe, depth + 1)
                } else {
                    true
                };
            };
            if visit_probe && expr_has_col_ref(q, x.probe, depth + 1) {
                return true;
            }
            for k in 0..n {
                if expr_has_col_ref(q, q.args[(base + k) as usize], depth + 1) {
                    return true;
                }
            }
            false
        }
        _ => expr_any_std_child(q, node.kind, ExprWalk::ColRef, depth + 1, &[], &[]),
    }
}

pub fn values_row_plain(q: &Query, row: &[ExprId], require_no_aff: bool) -> bool {
    for &e in row.iter() {
        let f = q.facts[e.raw as usize];
        if f.ep_collate || f.declared.is_some() {
            return false;
        }
        if require_no_aff && !matches!(f.aff, Affinity::None) {
            return false;
        }
        if expr_has_col_ref(q, e, 0) {
            return false;
        }
        for sub in q.subqueries.iter() {
            if !sub_only_in_empty_row_in(q, sub.target) && expr_reaches(q, e, sub.target, 0) {
                return false;
            }
        }
    }
    true
}

/// Return the exclusive end index of SQLite's greedy `VALUES` run starting at `i`
/// (`> i + 1` when merged into a `SCAN k-ROW VALUES CLAUSE`, else `i + 1`).
pub fn values_next_run(q: &Query, i: u64) -> u64 {
    let m = q.value_rows.len() as u64;
    if values_row_plain(q, &q.value_rows[i as usize], true)
        && i + 1 < m
        && values_row_plain(q, &q.value_rows[(i + 1) as usize], false)
    {
        let mut j: u64 = i + 2;
        while j < m && values_row_plain(q, &q.value_rows[j as usize], false) {
            j += 1;
        }
        return j;
    }
    i + 1
}

/// SQLite wraps a compound with `UNION`, `INTERSECT`, or `EXCEPT` in an outer
/// subquery when any `ORDER BY` term carries an explicit `COLLATE`, dropping
/// the final arm's comparison metadata in favor of the derived subquery's columns.
pub fn compound_wraps_order(q: &Query) -> bool {
    if q.order.is_empty() {
        return false;
    }
    let has_set = 'find_5: {
        for arm in q.arms.iter() {
            if matches!(arm.op, SetOp::Union | SetOp::Intersect | SetOp::Except) {
                break 'find_5 true;
            }
        }
        false
    };
    if !has_set {
        return false;
    }
    for &o in q.order.iter() {
        if q.exprs[o.expr.raw as usize].collate.is_some() {
            return true;
        }
    }
    false
}
