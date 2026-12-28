use crate::*;

/// Extract top-level `AND` `MATCH` constraints for any FTS5 sources in `q`.
pub fn fts_prepare_query(
    p: &mut Pager,
    q: &mut Query,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
) -> Result<Vec<FtsSourcePlan>, Error> {
    if s.fts.is_empty() || !q.arms.is_empty() || q.sources.is_empty() {
        return Ok(Vec::new());
    }
    let mut fts_srcs: Vec<(u64, u64)> = Vec::new();
    let mut plans: Vec<FtsSourcePlan> = Vec::new();
    let mut si: u64 = 0;
    while si < q.sources.len() as u64 {
        let src = &q.sources[si as usize];
        if src.sql.is_empty()
            && matches!(src.tvf_kind, TvfKind::None)
            && (src.in_main || lookup_cte(env, &src.name).is_none())
            && s.table_index(&src.name).is_none()
            && let Some(_fi) = s.fts_index(&src.name)
            && let Some(fi) = s.fts_index(&src.name)
        {
            fts_srcs.push((si, fi));
            plans.push(FtsSourcePlan {
                source_idx: si,
                constraints: Vec::new(),
                need_cols: vec![false; s.fts[fi as usize].cols.len()],
                queries: Vec::new(),
                query_retained: 0,
                rowid_preds: Vec::new(),
                rowid_slice: None,
                bm25_args: Vec::new(),
                bm25_collated_args: Vec::new(),
            });
        }
        si += 1;
    }
    if fts_srcs.is_empty() {
        return Ok(Vec::new());
    }
    let describe = matches!(env.pass, ReadPass::Describe(_)) || env.describe_only;
    let mut plan_retained: u64 = 0;
    let mut used_nondet = false;
    let has_match = fts_query_has_match(q);
    let has_bm25 = fts_query_has_bm25(q);
    if has_match || has_bm25 {
        let mut src_cols = Vec::with_capacity(q.sources.len());
        let mut ci: u64 = 0;
        while ci < q.sources.len() as u64 {
            src_cols.push(fts_visible_col_names(
                p,
                s,
                env,
                &q.sources[ci as usize],
                depth,
            ));
            ci += 1;
        }
        if has_match {
            let mut queries: Vec<Vec<u8>> = Vec::new();
            let mut lit_cache: Vec<(u32, u32, u64)> = Vec::new();
            let budget_limit: u64 = if env.retained >= MAX_RETAINED {
                0
            } else {
                MAX_RETAINED - env.retained
            };
            if let Some(fe) = q.filter {
                fts_collect_and_matches(
                    q,
                    s,
                    &fts_srcs,
                    &src_cols,
                    None,
                    describe,
                    fe,
                    0,
                    &mut plans,
                    &mut queries,
                    &mut lit_cache,
                    &mut plan_retained,
                    budget_limit,
                    &mut used_nondet,
                )?;
            }
            let mut fi_i: u64 = 0;
            while fi_i < fts_srcs.len() as u64 {
                let pair = fts_srcs[fi_i as usize];
                if let Some(oe) = q.sources[pair.0 as usize].on {
                    fts_collect_and_matches(
                        q,
                        s,
                        &fts_srcs,
                        &src_cols,
                        Some(pair.0),
                        describe,
                        oe,
                        0,
                        &mut plans,
                        &mut queries,
                        &mut lit_cache,
                        &mut plan_retained,
                        budget_limit,
                        &mut used_nondet,
                    )?;
                }
                fi_i += 1;
            }
            if !plans.is_empty() {
                plans[0].queries = queries;
            }
        }
        if has_bm25 {
            fts_lower_bm25(q, s, &fts_srcs, &src_cols, &mut plans)?;
        }
    }
    if describe {
        return Ok(plans);
    }
    if used_nondet {
        env.used_nondet = true;
    }
    // Determine which declared FTS5 columns are actually referenced so JOIN queries
    // that only read `f.rowid` skip reading the external content table.
    let mut pi: u64 = 0;
    while pi < fts_srcs.len() as u64 {
        let (src_i, fi) = fts_srcs[pi as usize];
        let src = &q.sources[src_i as usize];
        let ft = &s.fts[fi as usize];
        let mut all_needed = !q.subqueries.is_empty();
        for col in q.cols.iter() {
            if !col.is_star {
                continue;
            }
            match q.exprs[col.expr.raw as usize].qualifier {
                None => {
                    all_needed = true;
                }
                Some(qs) => {
                    if qualifier_matches(src, &span_str(&q.lits, qs)) {
                        all_needed = true;
                    }
                }
            }
        }
        if all_needed {
            let mut ci: u64 = 0;
            while ci < ft.cols.len() as u64 {
                plans[pi as usize].need_cols[ci as usize] = true;
                ci += 1;
            }
        } else {
            for &node in q.exprs.iter() {
                let ExprKind::Name(span) = node.kind else {
                    continue;
                };
                if let Some(qs) = node.qualifier
                    && !qualifier_matches(src, &span_str(&q.lits, qs))
                {
                    continue;
                }
                let name = span_str(&q.lits, span);
                let mut ci: u64 = 0;
                while ci < ft.cols.len() as u64 {
                    if name_eq(&name, &ft.cols[ci as usize]) {
                        plans[pi as usize].need_cols[ci as usize] = true;
                    }
                    ci += 1;
                }
            }
            for s_any in q.sources.iter() {
                for uc in s_any.using_cols.iter() {
                    let mut ci: u64 = 0;
                    while ci < ft.cols.len() as u64 {
                        if name_eq(uc, &ft.cols[ci as usize]) {
                            plans[pi as usize].need_cols[ci as usize] = true;
                        }
                        ci += 1;
                    }
                }
            }
        }
        let has_con = !plans[pi as usize].constraints.is_empty();
        if has_con || !matches!(ft.content, FtsContent::External(_)) {
            let mut preds: Vec<FtsRowidPred> = Vec::new();
            let mut key_budget: u64 = 0;
            let mut all_pushed = true;
            // Keep WHERE predicates out of a LEFT JOIN RHS so dropping a match
            // cannot fabricate a NULL-extended row before WHERE runs (matching
            // plan_fixed in query/join/scan.blood).
            if let Some(fe) = q.filter
                && (matches!(src.join, JoinKind::Left)
                    || !fts_collect_rowid_preds(q, src_i, ft, fe, 0, &mut key_budget, &mut preds))
            {
                all_pushed = false;
            }
            if let Some(oe) = src.on {
                let _ = fts_collect_rowid_preds(q, src_i, ft, oe, 0, &mut key_budget, &mut preds);
            }
            plans[pi as usize].rowid_preds = preds;
            if has_con
                && all_pushed
                && q.sources.len() == 1
                && src.on.is_none()
                && q.agg_args.is_empty()
                && !has_win(q)
                && !q.distinct
                && q.group_by.is_empty()
                && q.group_ord.is_empty()
                && q.having.is_none()
                && q.bad_limit.is_none()
                && !q.bad_limit_zero
                && q.skip_proj == 0
                && (q.limit.is_some() || q.offset > 0)
            {
                let slice_desc = if q.order.is_empty() {
                    Some(false)
                } else {
                    let ok = q.order[0];
                    if (ok.expr.raw as u64) < q.exprs.len() as u64
                        && q.exprs[ok.expr.raw as usize].collate.is_none()
                    {
                        let onode = q.exprs[ok.expr.raw as usize];
                        let ord_expr = if ok.is_ord {
                            let mut found: Option<ExprId> = None;
                            if ok.ord >= 1 {
                                let want = ok.ord as u64;
                                let mut pos: u64 = 1;
                                for c in q.cols.iter() {
                                    if c.is_star {
                                        if c.expr.raw as u64 >= q.exprs.len() as u64 {
                                            break;
                                        }
                                        if let Some(qs) = q.exprs[c.expr.raw as usize].qualifier
                                            && !qualifier_matches(src, &span_str(&q.lits, qs))
                                        {
                                            break;
                                        }
                                        let w = ft.cols.len() as u64;
                                        if want < pos + w {
                                            break;
                                        }
                                        pos += w;
                                    } else if pos == want {
                                        found = Some(c.expr);
                                        break;
                                    } else {
                                        pos += 1;
                                    }
                                }
                            }
                            found
                        } else if let ExprKind::Name(span) = onode.kind
                            && onode.qualifier.is_none()
                            && (onode.hint & EXPR_HINT_SCALAR_SUB) == 0
                            && find_sub_by_target(q, ok.expr).is_none()
                        {
                            match find_select_alias(&q.cols, &span_str(&q.lits, span)) {
                                Some(target) => Some(target),
                                None => Some(ok.expr),
                            }
                        } else {
                            Some(ok.expr)
                        };
                        if let Some(target) = ord_expr
                            && (target.raw as u64) < q.exprs.len() as u64
                            && q.exprs[target.raw as usize].collate.is_none()
                            && fts_is_rowid_ref(q, src_i, ft, target)
                        {
                            Some(ok.desc)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some(desc) = slice_desc {
                    plans[pi as usize].rowid_slice = Some((q.offset, q.limit, desc));
                    q.offset = 0;
                }
            }
        }
        pi += 1;
    }
    // Charge once right before returning so any earlier error unwinds without leaking env.retained.
    if !plans.is_empty() && plan_retained > 0 {
        charge(&mut env.retained, plan_retained)?;
        plans[0].query_retained = plan_retained;
    }
    Ok(plans)
}

/// Before `bind_query`, reject unlowered `MATCH` whose LHS targets an FTS5 table
/// (e.g. inside `NOT` or `OR`) or when the query has no FTS5 source at all, while
/// letting unresolved aliases like `WHERE alias MATCH ?` reach `NotFound`.
pub fn fts_reject_unlowered_pre(q: &Query, s: &Schema, env: &Scope<'_>) -> Result<(), Error> {
    let has_fts = 'find_1: {
        for src in q.sources.iter() {
            if src.sql.is_empty()
                && matches!(src.tvf_kind, TvfKind::None)
                && (src.in_main || lookup_cte(env, &src.name).is_none())
                && s.table_index(&src.name).is_none()
                && s.fts_index(&src.name).is_some()
            {
                break 'find_1 true;
            }
        }
        false
    };
    for &node in q.exprs.iter() {
        let ExprKind::Call(c) = node.kind else {
            continue;
        };
        if !matches!(c.func, Scalar::Core(CoreFn::FtsMatch)) || c.count != 2 {
            continue;
        }
        if !has_fts {
            return Err(Error::Unsupported);
        }
        let lhs = q.args[c.first as u64 as usize];
        let lnode = q.exprs[lhs.raw as usize];
        let ExprKind::Name(span) = lnode.kind else {
            return Err(Error::Unsupported);
        };
        let name = span_str(&q.lits, span);
        let qual = match lnode.qualifier {
            Some(qs) => Some(span_str(&q.lits, qs)),
            None => None,
        };
        for src in q.sources.iter() {
            if !src.sql.is_empty()
                || !matches!(src.tvf_kind, TvfKind::None)
                || (!src.in_main && lookup_cte(env, &src.name).is_some())
                || s.table_index(&src.name).is_some()
            {
                continue;
            }
            let Some(fi) = s.fts_index(&src.name) else {
                continue;
            };
            if let Some(qs) = &qual
                && !qualifier_matches(src, qs)
            {
                continue;
            }
            let ft = &s.fts[fi as usize];
            if name_eq(&name, &ft.name) {
                return Err(Error::Unsupported);
            }
            for cname in ft.cols.iter() {
                if name_eq(&name, cname) {
                    return Err(Error::Unsupported);
                }
            }
        }
    }
    Ok(())
}

/// Fail closed if any `MATCH` node was not lowered to an FTS5 source constraint.
pub fn fts_reject_unlowered(q: &Query) -> Result<(), Error> {
    for &node in q.exprs.iter() {
        if let ExprKind::Call(c) = node.kind
            && matches!(c.func, Scalar::Core(CoreFn::FtsMatch))
        {
            return Err(Error::Unsupported);
        }
    }
    Ok(())
}

pub fn fts_describe_rel(ft: &FtsTable) -> Relation {
    let mut rel = relation();
    let mut id = result_column("rowid".into(), Affinity::Integer, Collation::Binary, 0);
    id.decl = "INTEGER".into();
    id.visibility = Visibility::Rowid;
    id.has_coll = false;
    rel.cols.push(id);
    rel.set_coll.push(None);
    rel.in_coll.push(Collation::Binary);
    let mut i: u64 = 0;
    while i < ft.cols.len() as u64 {
        let col = result_column(
            Str::from(&*ft.cols[i as usize]),
            Affinity::None,
            Collation::Binary,
            i + 1,
        );
        rel.cols.push(col);
        rel.set_coll.push(Some(Collation::Binary));
        rel.in_coll.push(Collation::Binary);
        i += 1;
    }
    rel
}

pub fn fts_content_map(ct: &Table, ft: &FtsTable) -> Result<Vec<u64>, Error> {
    let mut map = Vec::with_capacity(ft.cols.len());
    for cname in ft.cols.iter() {
        let Some(ci) = ct.col_index(cname) else {
            return Err(Error::Sql(0));
        };
        map.push(ci);
    }
    Ok(map)
}

pub fn fts_content_is_rowid(ct: &Table, name: &str) -> bool {
    if ct.without_rowid {
        return false;
    }
    if let Some(ci) = ct.col_index(name) {
        return ct.rowid_alias == Some(ci as u32);
    }
    fts_is_magic_rowid(name)
}

pub fn fts_owned_bytes(v: &OwnedVal) -> &[u8] {
    match v {
        OwnedVal::Text(b) | OwnedVal::Blob(b) => b,
        _ => &b""[..],
    }
}

/// Matches SQLite FTS5's full-scan filter `WHERE <content_rowid> BETWEEN i64::MIN AND i64::MAX`
/// and `CAST(<content_rowid> AS INTEGER)`.
pub fn fts_content_rowid_scan(v: &OwnedVal, aff: Affinity, coll: Collation) -> Option<i64> {
    if matches!(v, OwnedVal::Null) {
        return None;
    }
    let buf = Buf {
        row: fts_owned_bytes(v),
        lits: b"",
        agg: b"",
    };
    let lv = owned_ref(v, 0, BytesIn::Row);
    let Some(lo) = compare(lv, aff, Val::Int(i64::MIN), Affinity::None, coll, buf) else {
        return None;
    };
    let Some(hi) = compare(lv, aff, Val::Int(i64::MAX), Affinity::None, coll, buf) else {
        return None;
    };
    if matches!(lo, Ordering::Less) || matches!(hi, Ordering::Greater) {
        return None;
    }
    Some(integer_value(lv, buf))
}

/// Matches SQLite FTS5's `MATCH` content lookup `WHERE <content_rowid> = ?` for a bound `i64`.
pub fn fts_content_rowid_match(v: &OwnedVal, aff: Affinity, coll: Collation) -> Option<i64> {
    let cand: i64 = match v {
        OwnedVal::Int(n) => *n,
        OwnedVal::Real(f) => real_as_exact_int(*f)?,
        OwnedVal::Text(b) => {
            let slice = b;
            if numeric_affinity(aff) {
                match parse_numeric(slice, true) {
                    Some(Val::Int(n)) => n,
                    Some(Val::Real(f)) => real_as_exact_int(f)?,
                    _ => return None,
                }
            } else if matches!(aff, Affinity::Text) {
                let trimmed = if matches!(coll, Collation::RTrim) {
                    &slice[..rtrim_len(slice) as usize]
                } else {
                    slice
                };
                let s = bytes_to_str(trimmed).unwrap_or_default();
                if s.len() != trimmed.len() {
                    return None;
                }
                parse_i64_opt(&s)?
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let buf = Buf {
        row: fts_owned_bytes(v),
        lits: b"",
        agg: b"",
    };
    let lv = owned_ref(v, 0, BytesIn::Row);
    if matches!(
        compare(lv, aff, Val::Int(cand), Affinity::None, coll, buf),
        Some(Ordering::Equal)
    ) {
        Some(cand)
    } else {
        None
    }
}

pub fn fts_is_rowid_ref(q: &Query, src_i: u64, ft: &FtsTable, e: ExprId) -> bool {
    if e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    let node = q.exprs[e.raw as usize];
    if (node.hint & EXPR_HINT_SCALAR_SUB) != 0 || find_sub_by_target(q, e).is_some() {
        return false;
    }
    let ExprKind::Name(span) = node.kind else {
        return false;
    };
    let name = span_str(&q.lits, span);
    if !fts_is_magic_rowid(&name) {
        return false;
    }
    if is_trigger_qual(q, node.qualifier, node.in_main) {
        return false;
    }
    for cname in ft.cols.iter() {
        if name_eq(cname, &name) {
            return false;
        }
    }
    match node.qualifier {
        None => q.sources.len() == 1,
        Some(qs) => {
            let qname = span_str(&q.lits, qs);
            if !qualifier_matches(&q.sources[src_i as usize], &qname) {
                return false;
            }
            let mut i: u64 = 0;
            while i < q.sources.len() as u64 {
                if i != src_i && qualifier_matches(&q.sources[i as usize], &qname) {
                    return false;
                }
                i += 1;
            }
            true
        }
    }
}

pub const FTS_MAX_ROWID_PRED_KEYS: u64 = 4096;

pub const FTS_MAX_ROWID_TEXT_BYTES: u64 = 4096;

pub fn fts_val_to_rowid_key(v: Val, buf: Buf<'_>) -> Option<FtsRowidKey> {
    match v {
        Val::Null => Some(FtsRowidKey::Null),
        Val::Int(n) => Some(FtsRowidKey::Int(n)),
        Val::Real(f) => Some(if f.is_nan() {
            FtsRowidKey::Null
        } else {
            FtsRowidKey::Real(f)
        }),
        Val::Text { .. } | Val::LitText { .. } | Val::AggText { .. } | Val::JsonText { .. } => {
            let bytes = val_bytes(v, buf);
            if bytes.len() as u64 > FTS_MAX_ROWID_TEXT_BYTES {
                return None;
            }
            match parse_numeric(bytes, true) {
                Some(Val::Int(n)) => Some(FtsRowidKey::Int(n)),
                Some(Val::Real(f)) => Some(if f.is_nan() {
                    FtsRowidKey::Null
                } else {
                    FtsRowidKey::Real(f)
                }),
                _ => Some(FtsRowidKey::AboveInt),
            }
        }
        Val::Blob { .. } | Val::LitBlob { .. } | Val::AggBlob { .. } => Some(FtsRowidKey::AboveInt),
    }
}

pub fn fts_extract_rowid_key(q: &Query, e: ExprId) -> Option<FtsRowidKey> {
    if e.raw as u64 >= q.exprs.len() as u64 {
        return None;
    }
    let node = q.exprs[e.raw as usize];
    if node.collate.is_some() {
        return None;
    }
    if (node.hint & EXPR_HINT_SCALAR_SUB) != 0 || find_sub_by_target(q, e).is_some() {
        return None;
    }
    let buf = Buf {
        row: b"",
        lits: &q.lits,
        agg: b"",
    };
    match node.kind {
        ExprKind::Lit(lv) => fts_val_to_rowid_key(lv, buf),
        ExprKind::Truth(b) => Some(FtsRowidKey::Int(if b { 1 } else { 0 })),
        ExprKind::Neg(inner) => {
            if inner.raw as u64 >= q.exprs.len() as u64 {
                return None;
            }
            let inode = q.exprs[inner.raw as usize];
            if inode.collate.is_some() {
                return None;
            }
            if (inode.hint & EXPR_HINT_SCALAR_SUB) != 0 || find_sub_by_target(q, inner).is_some() {
                return None;
            }
            match inode.kind {
                ExprKind::Lit(Val::Int(n)) => {
                    if n != i64::MIN {
                        Some(FtsRowidKey::Int(0 - n))
                    } else {
                        None
                    }
                }
                ExprKind::Lit(Val::Real(f)) => Some(if f.is_nan() {
                    FtsRowidKey::Null
                } else {
                    FtsRowidKey::Real(-f)
                }),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn fts_const_truth(q: &Query, e: ExprId, depth: u32) -> Option<Tri> {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return None;
    }
    let node = q.exprs[e.raw as usize];
    match node.kind {
        ExprKind::Truth(b) => Some(if b { Tri::True } else { Tri::False }),
        ExprKind::Lit(lv) => {
            // prepare_nested_mode folds uncorrelated EXISTS/scalar subqueries into .Lit;
            // keep unresolved/correlated/deferred-error (.SetTest) and lifted-IN guards rejected.
            if (node.hint & (EXPR_HINT_LIFTED_IN | EXPR_HINT_EMPTY_IN_SUB)) != 0 {
                return None;
            }
            let buf = Buf {
                row: b"",
                lits: &q.lits,
                agg: b"",
            };
            if (is_text(lv) || class_rank(lv) == 3)
                && val_bytes(lv, buf).len() as u64 > FTS_MAX_ROWID_TEXT_BYTES
            {
                return None;
            }
            Some(truth(lv, buf))
        }
        ExprKind::Not(inner) => match fts_const_truth(q, inner, depth + 1) {
            Some(Tri::True) => Some(Tri::False),
            Some(Tri::False) => Some(Tri::True),
            Some(Tri::Unknown) => Some(Tri::Unknown),
            None => None,
        },
        _ => None,
    }
}

pub fn fts_collect_rowid_preds(
    q: &Query,
    src_i: u64,
    ft: &FtsTable,
    e: ExprId,
    depth: u32,
    key_budget: &mut u64,
    out: &mut Vec<FtsRowidPred>,
) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    if let Some(tv) = fts_const_truth(q, e, depth) {
        if !matches!(tv, Tri::True) {
            out.push(FtsRowidPred::AlwaysFalse);
        }
        return true;
    }
    let node = q.exprs[e.raw as usize];
    if (node.hint & EXPR_HINT_SCALAR_SUB) != 0 || find_sub_by_target(q, e).is_some() {
        return false;
    }
    match node.kind {
        ExprKind::And(a, b) => {
            let la = fts_collect_rowid_preds(q, src_i, ft, a, depth + 1, key_budget, out);
            let lb = fts_collect_rowid_preds(q, src_i, ft, b, depth + 1, key_budget, out);
            la && lb
        }
        ExprKind::IsNull(ba) => {
            if !fts_is_rowid_ref(q, src_i, ft, ba.operand) {
                return false;
            }
            if !ba.negated {
                out.push(FtsRowidPred::AlwaysFalse);
            }
            true
        }
        ExprKind::Bin(bn) => {
            let is_cmp =
                (bn.op >= CMP_EQ && bn.op <= CMP_GE) || bn.op == CMP_IS || bn.op == CMP_IS_NOT;
            if !is_cmp || *key_budget >= FTS_MAX_ROWID_PRED_KEYS {
                return false;
            }
            if fts_is_rowid_ref(q, src_i, ft, bn.lhs)
                && q.exprs[bn.lhs.raw as usize].collate.is_none()
            {
                if let Some(v) = fts_extract_rowid_key(q, bn.rhs) {
                    *key_budget += 1;
                    out.push(FtsRowidPred::Cmp(bn.op, v));
                    return true;
                }
            } else if fts_is_rowid_ref(q, src_i, ft, bn.rhs)
                && q.exprs[bn.rhs.raw as usize].collate.is_none()
                && let Some(_v) = fts_extract_rowid_key(q, bn.lhs)
                && let Some(v) = fts_extract_rowid_key(q, bn.lhs)
            {
                *key_budget += 1;
                out.push(FtsRowidPred::Cmp(flip_cmp(bn.op), v));
                return true;
            }
            false
        }
        ExprKind::Between(bt) => {
            if !fts_is_rowid_ref(q, src_i, ft, bt.operand)
                || q.exprs[bt.operand.raw as usize].collate.is_some()
            {
                return false;
            }
            if *key_budget + 2 > FTS_MAX_ROWID_PRED_KEYS {
                return false;
            }
            if let Some(lo) = fts_extract_rowid_key(q, bt.lo)
                && let Some(hi) = fts_extract_rowid_key(q, bt.hi)
            {
                *key_budget += 2;
                out.push(FtsRowidPred::Between(lo, hi, bt.negated));
                return true;
            }
            false
        }
        ExprKind::InList(il) => {
            if !fts_is_rowid_ref(q, src_i, ft, il.operand)
                || q.exprs[il.operand.raw as usize].collate.is_some()
            {
                return false;
            }
            let cnt = il.count as u64;
            if cnt > FTS_MAX_ROWID_PRED_KEYS - *key_budget {
                return false;
            }
            let mut vals = Vec::with_capacity(cnt as usize);
            let mut k: u64 = 0;
            while k < cnt {
                let Some(v) = fts_extract_rowid_key(q, q.args[(il.first as u64 + k) as usize])
                else {
                    return false;
                };
                vals.push(v);
                k += 1;
            }
            *key_budget += cnt;
            out.push(FtsRowidPred::InVals(vals, il.negated));
            true
        }
        _ => false,
    }
}

pub fn fts_cmp_rowid_key(rid: i64, key: FtsRowidKey) -> Option<Ordering> {
    match key {
        FtsRowidKey::Null => None,
        FtsRowidKey::Int(n) => Some(rid.cmp(&n)),
        FtsRowidKey::Real(f) => cmp_int_real(rid, f),
        FtsRowidKey::AboveInt => Some(Ordering::Less),
    }
}

pub fn fts_rowid_cmp_key(rid: i64, op: u8, key: FtsRowidKey) -> bool {
    if op == CMP_IS || op == CMP_IS_NOT {
        let eq = !matches!(key, FtsRowidKey::Null)
            && matches!(fts_cmp_rowid_key(rid, key), Some(Ordering::Equal));
        return if op == CMP_IS { eq } else { !eq };
    }
    match fts_cmp_rowid_key(rid, key) {
        None => false,
        Some(o) => {
            if op == CMP_EQ {
                matches!(o, Ordering::Equal)
            } else if op == CMP_NE {
                !matches!(o, Ordering::Equal)
            } else if op == CMP_LT {
                matches!(o, Ordering::Less)
            } else if op == CMP_LE {
                !matches!(o, Ordering::Greater)
            } else if op == CMP_GT {
                matches!(o, Ordering::Greater)
            } else if op == CMP_GE {
                !matches!(o, Ordering::Less)
            } else {
                false
            }
        }
    }
}

pub fn fts_rowid_matches_preds(rid: i64, preds: &[FtsRowidPred]) -> bool {
    for pr in preds.iter() {
        let ok = match pr {
            FtsRowidPred::AlwaysFalse => false,
            FtsRowidPred::Cmp(op, key) => fts_rowid_cmp_key(rid, *op, *key),
            FtsRowidPred::Between(lo, hi, negated) => {
                let lt = match fts_cmp_rowid_key(rid, *lo) {
                    None => Tri::Unknown,
                    Some(Ordering::Less) => Tri::False,
                    Some(_) => Tri::True,
                };
                let ht = match fts_cmp_rowid_key(rid, *hi) {
                    None => Tri::Unknown,
                    Some(Ordering::Greater) => Tri::False,
                    Some(_) => Tri::True,
                };
                let both = and_tri(lt, ht);
                if *negated {
                    matches!(both, Tri::False)
                } else {
                    matches!(both, Tri::True)
                }
            }
            FtsRowidPred::InVals(items, negated) => {
                let mut saw_null = false;
                let matched = 'find_2: {
                    for &item in items.iter() {
                        match fts_cmp_rowid_key(rid, item) {
                            Some(Ordering::Equal) => break 'find_2 true,
                            None => {
                                saw_null = true;
                            }
                            Some(_) => {}
                        }
                    }
                    false
                };
                if *negated {
                    !matched && !saw_null
                } else {
                    matched
                }
            }
        };
        if !ok {
            return false;
        }
    }
    true
}

/// Filter sorted ascending `ids` by `preds` and slice the exact `(skip, limit, desc)`
/// window in place while keeping `ids` sorted ascending.
pub fn fts_filter_ids(
    ids: &mut Vec<i64>,
    preds: &[FtsRowidPred],
    slice: Option<(u64, Option<u64>, bool)>,
) {
    if !preds.is_empty() {
        let mut w: u64 = 0;
        for i in 0..ids.len() as u64 {
            let rid = ids[i as usize];
            if fts_rowid_matches_preds(rid, preds) {
                ids[w as usize] = rid;
                w += 1;
            }
        }
        ids.truncate(w as usize);
    }
    if let Some((skip, lim, desc)) = slice {
        let n = ids.len() as u64;
        if skip >= n {
            ids.clear();
            return;
        }
        let (start, end) = if !desc {
            let rem = n - skip;
            let take = match lim {
                Some(k) => {
                    if k < rem {
                        k
                    } else {
                        rem
                    }
                }
                None => rem,
            };
            (skip, skip + take)
        } else {
            let e = n - skip;
            let s = match lim {
                Some(k) => {
                    if k >= e {
                        0
                    } else {
                        e - k
                    }
                }
                None => 0,
            };
            (s, e)
        };
        if start > 0 {
            let count = end - start;
            for i in 0..count {
                ids[i as usize] = ids[(start + i) as usize];
            }
            ids.truncate(count as usize);
        } else if end < n {
            ids.truncate(end as usize);
        }
    }
}

pub fn fts_push_guarded_expr(q: &mut Query, orig_idx: u64, rid_ci: u32, blob_lit: Val) {
    let orig = q.exprs[orig_idx as usize];
    let orig_fact = q.facts[orig_idx as usize];
    let rid_id = push_node(q, ExprKind::Col(rid_ci));
    q.facts.push(ExprFacts {
        aff: Affinity::Integer,
        need: rid_ci as u64 + 1,
        declared: None,
        explicit: None,
        ep_collate: false,
        depth: 1,
        aggregate: false,
        window: false,
    });
    let val_id = expr_id(q.exprs.len() as u64);
    q.exprs.push(orig);
    q.facts.push(orig_fact);
    let blob_id = push_node(q, ExprKind::Lit(blob_lit));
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
    let first = q.args.len() as u64 as u32;
    q.args.push(rid_id);
    q.args.push(val_id);
    q.args.push(blob_id);
    q.exprs[orig_idx as usize] = ExprNode {
        kind: ExprKind::Call(Call {
            func: Scalar::Core(CoreFn::FtsCheck),
            first,
            count: 3,
        }),
        collate: orig.collate,
        register_coll: orig.register_coll,
        affinity: orig.affinity,
        qualifier: None,
        outer_col: NO_TRIGGER_OUTER_COL,
        in_main: false,
        no_alias: false,
        from_outer: false,
        hint: 0,
        json_lit: JsonLit::None,
    };
}

/// Lazily guard declared-column reads for any FTS5 source that encountered missing
/// external-content rows so filtered-out rows and skipped `CASE` branches do not fail,
/// while reading a column of a drifted row fails `Error.Corrupt` (matching SQLite `xColumn`).
pub fn fts_guard_missing(q: &mut Query, tables: &[Relation], ids: &[u64]) -> Result<(), Error> {
    let any = 'find_3: {
        for &id in ids.iter() {
            if id < tables.len() as u64 && !tables[id as usize].fts_missing.is_empty() {
                break 'find_3 true;
            }
        }
        false
    };
    if !any {
        return Ok(());
    }
    let mut ranges: Vec<(u64, u64, u32, Val)> = Vec::new();
    let mut start: u64 = 0;
    for &id in ids.iter() {
        if id >= tables.len() as u64 {
            continue;
        }
        let rel = &tables[id as usize];
        let w = rel.cols.len() as u64;
        let decl_end =
            if w > 1 && matches!(rel.cols[(w - 1) as usize].visibility, Visibility::Internal) {
                w - 1
            } else {
                w
            };
        if !rel.fts_missing.is_empty() && decl_end > 1 {
            let nbytes = rel.fts_missing.len() as u64 * 8;
            if q.lits.len() as u64 > u32::MAX as u64
                || nbytes > u32::MAX as u64 - q.lits.len() as u64
            {
                return Err(Error::ResourceLimit);
            }
            let off = q.lits.len() as u64 as u32;
            let mut packed = Bytes::with_capacity(nbytes as usize);
            for &rid in rel.fts_missing.iter() {
                packed.push_bytes(&(rid as u64).to_le_bytes());
            }
            q.lits.extend_from_slice(&packed);
            ranges.push((
                start + 1,
                start + decl_end,
                start as u32,
                Val::LitBlob {
                    off,
                    len: nbytes as u32,
                },
            ));
        }
        start += w;
    }
    if ranges.is_empty() {
        return Ok(());
    }
    let orig_n = q.exprs.len() as u64;
    let mut i: u64 = 0;
    while i < orig_n {
        let col_opt = match q.exprs[i as usize].kind {
            ExprKind::Col(ci) => Some(ci),
            ExprKind::CmpCol(x) => Some(x.col),
            _ => None,
        };
        if let Some(ci) = col_opt
            && ci != ROWID_COL
        {
            let cu = ci as u64;
            for &r in ranges.iter() {
                if cu >= r.0 && cu < r.1 {
                    fts_push_guarded_expr(q, i, r.2, r.3);
                    break;
                }
            }
        }
        i += 1;
    }
    Ok(())
}

/// Evaluate an internal `CoreFn.FtsCheck(rowid, expr, sorted_missing_le64_blob)` node.
pub fn fts_check_missing(
    q: &Query,
    row: &RowView<'_>,
    args: &[ExprId],
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    if args.len() != 3 {
        return Err(Error::Corrupt);
    }
    let rid_v = eval_expr(q, row, args[0], tmp)?;
    if let Val::Int(rid) = rid_v {
        let ExprKind::Lit(Val::LitBlob { off, len }) = q.exprs[args[2].raw as usize].kind else {
            return Err(Error::Corrupt);
        };
        let start = off as u64;
        let nbytes = len as u64;
        let lits = &q.lits;
        if start > lits.len() as u64 || nbytes > lits.len() as u64 - start || (nbytes & 7) != 0 {
            return Err(Error::Corrupt);
        }
        let mut lo: u64 = 0;
        let mut hi: u64 = nbytes / 8;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let cur = load_u64_le(lits, start + mid * 8) as i64;
            if cur < rid {
                lo = mid + 1;
            } else if cur > rid {
                hi = mid;
            } else {
                return Err(Error::Corrupt);
            }
        }
    }
    eval_expr(q, row, args[1], tmp)
}

pub fn fts_cmp_by_id(a: &(i64, Vec<OwnedVal>), b: &(i64, Vec<OwnedVal>)) -> Ordering {
    a.0.cmp(&b.0)
}

pub fn fts_preds_bounds(preds: &[FtsRowidPred]) -> Option<(i64, i64)> {
    let mut lo = i64::MIN;
    let mut hi = i64::MAX;
    for pr in preds.iter() {
        match pr {
            FtsRowidPred::AlwaysFalse => return None,
            FtsRowidPred::Cmp(op, key) => {
                if *op == CMP_EQ || *op == CMP_IS {
                    let iv = match *key {
                        FtsRowidKey::Int(v) => Some(v),
                        FtsRowidKey::Real(f) => real_as_exact_int(f),
                        _ => None,
                    };
                    let Some(v) = iv else {
                        return None;
                    };
                    if v > lo {
                        lo = v;
                    }
                    if v < hi {
                        hi = v;
                    }
                } else if *op == CMP_GE {
                    if let FtsRowidKey::Int(v) = *key
                        && v > lo
                    {
                        lo = v;
                    } else if matches!(*key, FtsRowidKey::Null | FtsRowidKey::AboveInt) {
                        return None;
                    }
                } else if *op == CMP_GT {
                    if let FtsRowidKey::Int(v) = *key {
                        if v == i64::MAX {
                            return None;
                        }
                        if v + 1 > lo {
                            lo = v + 1;
                        }
                    } else if matches!(*key, FtsRowidKey::Null | FtsRowidKey::AboveInt) {
                        return None;
                    }
                } else if *op == CMP_LE {
                    if let FtsRowidKey::Int(v) = *key
                        && v < hi
                    {
                        hi = v;
                    } else if matches!(*key, FtsRowidKey::Null) {
                        return None;
                    }
                } else if *op == CMP_LT {
                    if let FtsRowidKey::Int(v) = *key {
                        if v == i64::MIN {
                            return None;
                        }
                        if v - 1 < hi {
                            hi = v - 1;
                        }
                    } else if matches!(*key, FtsRowidKey::Null) {
                        return None;
                    }
                }
            }
            _ => {}
        }
    }
    if lo > hi { None } else { Some((lo, hi)) }
}

/// Materialize one FTS5 virtual table source for `source_data`.
pub fn fts_source_relation(
    p: &mut Pager,
    s: &Schema,
    env: &Scope<'_>,
    fi: u64,
    src_idx: u64,
) -> Result<Relation, Error> {
    let ft = &s.fts[fi as usize];
    let mut plan_idx: Option<u64> = None;
    let mut pi: u64 = 0;
    while pi < env.fts_plans.len() as u64 {
        if env.fts_plans[pi as usize].source_idx == src_idx {
            plan_idx = Some(pi);
            break;
        }
        pi += 1;
    }
    let need_bm25 =
        matches!(plan_idx, Some(idx) if !env.fts_plans[idx as usize].bm25_args.is_empty());
    let mut rel = fts_describe_rel(ft);
    if need_bm25 {
        fts_append_bm25_col(&mut rel, ft.cols.len() as u64);
    }
    if matches!(env.pass, ReadPass::Describe(_)) || env.describe_only {
        return Ok(rel);
    }
    let has_match =
        matches!(plan_idx, Some(idx) if !env.fts_plans[idx as usize].constraints.is_empty());
    let any_col = if let Some(idx) = plan_idx {
        'find_4: {
            for &need in env.fts_plans[idx as usize].need_cols.iter() {
                if need {
                    break 'find_4 true;
                }
            }
            false
        }
    } else {
        true
    };
    let ncols = ft.cols.len() as u64;
    let extra_cols: u64 = if need_bm25 { 1 } else { 0 };
    if !has_match {
        let ext_name = match &ft.content {
            FtsContent::External(name) => name.to_text(),
            FtsContent::Contentless | FtsContent::ContentlessDelete | FtsContent::Normal => {
                let sh = fts_open_shadows_read(p, s, ft)?;
                let mut d = decode_new();
                let _ = fts_read_config(p, &sh, &mut d)?;
                let (lo, hi) = if let Some(pidx) = plan_idx
                    && !env.fts_plans[pidx as usize].rowid_preds.is_empty()
                {
                    let Some(b) = fts_preds_bounds(&env.fts_plans[pidx as usize].rowid_preds)
                    else {
                        return Ok(rel);
                    };
                    b
                } else {
                    (i64::MIN, i64::MAX)
                };
                let scan_spec = match &sh.content {
                    Some(cs) => cs,
                    None => &sh.docsize,
                };
                let is_normal = matches!(ft.content, FtsContent::Normal);
                let mut decoded: Vec<OwnedVal> = Vec::new();
                let mut c = open_cursor(p, scan_spec, VisibilityAt::Current, Direction::Asc);
                let mut at = if lo == i64::MIN {
                    first(p, scan_spec, &mut c)?
                } else {
                    seek(
                        p,
                        scan_spec,
                        &mut c,
                        Key::Rowid(lo),
                        BoundKind::Lower,
                        &mut d,
                    )?
                };
                while let Some(pos) = at {
                    let rid = place_rowid(p, scan_spec, &c, pos)?;
                    if rid > hi {
                        break;
                    }
                    let ok = if let Some(pidx) = plan_idx
                        && !env.fts_plans[pidx as usize].rowid_preds.is_empty()
                    {
                        fts_rowid_matches_preds(rid, &env.fts_plans[pidx as usize].rowid_preds)
                    } else {
                        true
                    };
                    if ok {
                        let mut vals = Vec::with_capacity((ncols + 1 + extra_cols) as usize);
                        vals.push(OwnedVal::Int(rid));
                        if is_normal && any_col {
                            let data = payload_at(p, scan_spec, &c, pos)?;
                            fts_decode_content_payload(p, data, ncols, &mut d, &mut decoded)?;
                            let mut ci: u64 = 0;
                            while ci < ncols {
                                vals.push(decoded[(ci + 1) as usize].clone());
                                ci += 1;
                            }
                        } else {
                            let mut ci: u64 = 0;
                            while ci < ncols {
                                vals.push(OwnedVal::Null);
                                ci += 1;
                            }
                        }
                        fts_push_rel_row_bounded(&mut rel, vals, env.retained)?;
                    }
                    if rid == hi {
                        break;
                    }
                    at = advance(p, scan_spec, &mut c, &mut d)?;
                }
                if need_bm25 {
                    fts_attach_empty_bm25(&mut rel, env.retained)?;
                }
                return Ok(rel);
            }
        };
        // Full scan without MATCH reads the external content table directly.
        let Some(cti) = s.table_index(&ext_name) else {
            return Err(Error::Sql(0));
        };
        let ct = &s.tables[cti as usize];
        if ct.root < 2 || ct.root as u64 > page_count(p) {
            return Err(Error::Corrupt);
        }
        let cmap = if any_col {
            fts_content_map(ct, ft)?
        } else {
            Vec::new()
        };
        let is_rid = fts_content_is_rowid(ct, &ft.content_rowid);
        let rid_col = if is_rid {
            None
        } else {
            let Some(rc) = ct.col_index(&ft.content_rowid) else {
                return Err(Error::Sql(0));
            };
            Some(rc)
        };
        let spec = reader_primary(
            ct,
            TableId { raw: cti as u32 },
            TreeId { raw: 5 },
            catalog_root(p, ct.root)?,
        )?;
        let defaults = ss_defaults_at(ct, p.sql.now_ns)?;
        let mut c = open_cursor(p, &spec, VisibilityAt::Current, Direction::Asc);
        let mut d = decode_new();
        let mut at = first(p, &spec, &mut c)?;
        while let Some(pos) = at {
            let phys_id = if ct.without_rowid {
                0i64
            } else {
                place_rowid(p, &spec, &c, pos)?
            };
            let mut vals = Vec::with_capacity((ncols + 1 + extra_cols) as usize);
            if any_col || !is_rid {
                let data = payload_at(p, &spec, &c, pos)?;
                load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
                let decoded = mu_decode(&spec, ct, &defaults, phys_id, &mut d)?;
                let out_id = match rid_col {
                    None => phys_id,
                    Some(rc) => {
                        let rcol = &ct.cols[rc as usize];
                        let Some(id) = fts_content_rowid_scan(
                            &decoded.vals[rc as usize],
                            rcol.affinity,
                            rcol.coll,
                        ) else {
                            at = advance(p, &spec, &mut c, &mut d)?;
                            continue;
                        };
                        id
                    }
                };
                vals.push(OwnedVal::Int(out_id));
                let mut ci: u64 = 0;
                while ci < ncols {
                    vals.push(if any_col {
                        decoded.vals[cmap[ci as usize] as usize].clone()
                    } else {
                        OwnedVal::Null
                    });
                    ci += 1;
                }
            } else {
                vals.push(OwnedVal::Int(phys_id));
                let mut ci: u64 = 0;
                while ci < ncols {
                    vals.push(OwnedVal::Null);
                    ci += 1;
                }
            }
            fts_push_rel_row_bounded(&mut rel, vals, env.retained)?;
            at = advance(p, &spec, &mut c, &mut d)?;
        }
        if need_bm25 {
            fts_attach_empty_bm25(&mut rel, env.retained)?;
        }
        return Ok(rel);
    }
    let Some(pidx) = plan_idx else {
        return Err(Error::Corrupt);
    };
    let fp = &env.fts_plans[pidx as usize];
    // env.retained already includes env.fts_plans[0].query_retained for this query's lifetime.
    let qpool = &env.fts_plans[0].queries;
    let mut eval_preds: &[FtsRowidPred] = &[];
    let mut asc_cap: Option<u64> = None;
    if let Some((skip, Some(lim), false)) = fp.rowid_slice {
        // Keep external-content schema validation intact when rowid predicates
        // could turn a non-empty MATCH into an empty result, and request at
        // least one rowid for LIMIT 0 for the same reason.
        if lim <= u64::MAX - skip
            && !(any_col
                && matches!(ft.content, FtsContent::External(_))
                && !fp.rowid_preds.is_empty())
        {
            eval_preds = &fp.rowid_preds;
            asc_cap = Some(if lim == 0 { 1 } else { skip + lim });
        }
    }
    let mode = if need_bm25 {
        FtsPhraseMode::Positions
    } else {
        FtsPhraseMode::Rowids
    };
    let matched = fts_eval_constraints(
        p,
        s,
        ft,
        &fp.constraints,
        qpool,
        env.retained,
        eval_preds,
        asc_cap,
        mode,
    )?;
    let FtsMatchResult {
        ids,
        bm25,
        bm25_retained,
    } = matched;
    if ids.is_empty() {
        return Ok(rel);
    }
    let mut attach_base = env.retained;
    charge(&mut attach_base, bm25_retained)?;
    let mut fill_base = attach_base;
    charge(
        &mut fill_base,
        checked_mul_retained(ids.capacity() as u64, 8)?,
    )?;
    if !any_col
        || matches!(
            ft.content,
            FtsContent::Contentless | FtsContent::ContentlessDelete
        )
    {
        let mut kept = ids;
        if !fp.rowid_preds.is_empty() || fp.rowid_slice.is_some() {
            fts_filter_ids(&mut kept, &fp.rowid_preds, fp.rowid_slice);
        }
        fts_push_null_rows(&mut rel, &kept, ncols, extra_cols, fill_base)?;
    } else {
        fts_fill_content_rows(p, s, ft, fp, ids, extra_cols, fill_base, &mut rel)?;
    }
    if let Some(bm) = &bm25 {
        fts_attach_bm25_col(p, s, ft, bm, attach_base, &mut rel)?;
    }
    Ok(rel)
}

pub fn fts_push_rel_row_bounded(
    rel: &mut Relation,
    vals: Vec<OwnedVal>,
    base_retained: u64,
) -> Result<(), Error> {
    let mut bytes: u64 = 64;
    for v in vals.iter() {
        charge(&mut bytes, 32 + binding_bytes(v))?;
    }
    let mut live = base_retained;
    charge(&mut live, rel.retained)?;
    charge(&mut live, bytes)?;
    charge(&mut rel.retained, bytes)?;
    let mut r = bare_row();
    r.vals = vals;
    r.bytes = bytes;
    rel.rows.push(r);
    Ok(())
}

pub fn fts_record_missing(rel: &mut Relation, rid: i64, base_retained: u64) -> Result<(), Error> {
    let mut live = base_retained;
    charge(&mut live, rel.retained)?;
    charge(&mut live, 8)?;
    charge(&mut rel.retained, 8)?;
    rel.fts_missing.push(rid);
    Ok(())
}

pub fn fts_push_null_rows(
    rel: &mut Relation,
    ids: &[i64],
    ncols: u64,
    extra_cols: u64,
    base_retained: u64,
) -> Result<(), Error> {
    for &rid in ids.iter() {
        let mut vals = Vec::with_capacity((ncols + 1 + extra_cols) as usize);
        vals.push(OwnedVal::Int(rid));
        for _ in 0..ncols {
            vals.push(OwnedVal::Null);
        }
        fts_push_rel_row_bounded(rel, vals, base_retained)?;
    }
    Ok(())
}

pub fn fts_fill_content_rows(
    p: &mut Pager,
    s: &Schema,
    ft: &FtsTable,
    fp: &FtsSourcePlan,
    mut ids: Vec<i64>,
    extra_cols: u64,
    base_retained: u64,
    rel: &mut Relation,
) -> Result<(), Error> {
    let ncols = ft.cols.len() as u64;
    if matches!(ft.content, FtsContent::Normal) {
        if !fp.rowid_preds.is_empty() || fp.rowid_slice.is_some() {
            fts_filter_ids(&mut ids, &fp.rowid_preds, fp.rowid_slice);
            if ids.is_empty() {
                return Ok(());
            }
        }
        let sh = fts_open_shadows_read(p, s, ft)?;
        let Some(cs) = &sh.content else {
            return Err(Error::Corrupt);
        };
        let mut d = decode_new();
        let mut decoded: Vec<OwnedVal> = Vec::new();
        let mut path: Vec<Step> = Vec::new();
        for &rid in ids.iter() {
            let mut vals = Vec::with_capacity((ncols + 1 + extra_cols) as usize);
            vals.push(OwnedVal::Int(rid));
            if let Some(data) = tr_rowid_path(p, cs, rid, &mut path)? {
                fts_decode_content_payload(p, data, ncols, &mut d, &mut decoded)?;
                let mut ci: u64 = 0;
                while ci < ncols {
                    vals.push(if fp.need_cols[ci as usize] {
                        decoded[(ci + 1) as usize].clone()
                    } else {
                        OwnedVal::Null
                    });
                    ci += 1;
                }
            } else {
                return Err(Error::Corrupt);
            }
            fts_push_rel_row_bounded(rel, vals, base_retained)?;
        }
        return Ok(());
    }
    let FtsContent::External(ext_name) = &ft.content else {
        return Err(Error::Corrupt);
    };
    let Some(cti) = s.table_index(ext_name) else {
        return Err(Error::Sql(0));
    };
    let ct = &s.tables[cti as usize];
    if ct.root < 2 || ct.root as u64 > page_count(p) {
        return Err(Error::Corrupt);
    }
    let cmap = fts_content_map(ct, ft)?;
    let is_rid = fts_content_is_rowid(ct, &ft.content_rowid);
    if !is_rid && ct.col_index(&ft.content_rowid).is_none() {
        return Err(Error::Sql(0));
    }
    if !fp.rowid_preds.is_empty() || fp.rowid_slice.is_some() {
        fts_filter_ids(&mut ids, &fp.rowid_preds, fp.rowid_slice);
        if ids.is_empty() {
            return Ok(());
        }
    }
    let spec = reader_primary(
        ct,
        TableId { raw: cti as u32 },
        TreeId { raw: 5 },
        catalog_root(p, ct.root)?,
    )?;
    let defaults = ss_defaults_at(ct, p.sql.now_ns)?;
    let mut d = decode_new();
    if is_rid {
        let mut path: Vec<Step> = Vec::new();
        for &rid in ids.iter() {
            let mut vals = Vec::with_capacity((ncols + 1 + extra_cols) as usize);
            vals.push(OwnedVal::Int(rid));
            if let Some(data) = tr_rowid_path(p, &spec, rid, &mut path)? {
                load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
                let decoded = mu_decode(&spec, ct, &defaults, rid, &mut d)?;
                let mut ci: u64 = 0;
                while ci < ncols {
                    vals.push(if fp.need_cols[ci as usize] {
                        decoded.vals[cmap[ci as usize] as usize].clone()
                    } else {
                        OwnedVal::Null
                    });
                    ci += 1;
                }
            } else {
                fts_record_missing(rel, rid, base_retained)?;
                for _ in 0..ncols {
                    vals.push(OwnedVal::Null);
                }
            }
            fts_push_rel_row_bounded(rel, vals, base_retained)?;
        }
        Ok(())
    } else {
        let Some(rc) = ct.col_index(&ft.content_rowid) else {
            return Err(Error::Sql(0));
        };
        let rcol = &ct.cols[rc as usize];
        let mut by_id: Vec<(i64, Vec<OwnedVal>)> = Vec::new();
        let mut retained = base_retained;
        let mut c = open_cursor(p, &spec, VisibilityAt::Current, Direction::Asc);
        let mut at = first(p, &spec, &mut c)?;
        while let Some(pos) = at {
            let phys_id = if ct.without_rowid {
                0i64
            } else {
                place_rowid(p, &spec, &c, pos)?
            };
            let data = payload_at(p, &spec, &c, pos)?;
            load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
            let decoded = mu_decode(&spec, ct, &defaults, phys_id, &mut d)?;
            if let Some(k) =
                fts_content_rowid_match(&decoded.vals[rc as usize], rcol.affinity, rcol.coll)
                && ids.binary_search(&k).is_ok()
            {
                charge(&mut retained, 64)?;
                let mut projected = Vec::with_capacity(ncols as usize);
                for ci in 0..ncols {
                    if fp.need_cols[ci as usize] {
                        charge(
                            &mut retained,
                            32 + binding_bytes(&decoded.vals[cmap[ci as usize] as usize]),
                        )?;
                        projected.push(decoded.vals[cmap[ci as usize] as usize].clone());
                    } else {
                        charge(&mut retained, 32)?;
                        projected.push(OwnedVal::Null);
                    }
                }
                by_id.push((k, projected));
            }
            at = advance(p, &spec, &mut c, &mut d)?;
        }
        by_id.sort_by(|a, b| fts_cmp_by_id(a, b));
        for &rid in ids.iter() {
            let mut vals = Vec::with_capacity((ncols + 1 + extra_cols) as usize);
            vals.push(OwnedVal::Int(rid));
            let lo = by_id.partition_point(|e| e.0 < rid) as u64;
            if lo < by_id.len() as u64 && by_id[lo as usize].0 == rid {
                let mut row_live = retained;
                charge(&mut row_live, rel.retained)?;
                charge(&mut row_live, 64 + 32)?;
                for ci in 0..ncols {
                    charge(
                        &mut row_live,
                        32 + binding_bytes(&by_id[lo as usize].1[ci as usize]),
                    )?;
                }
                for ci in 0..ncols {
                    vals.push(by_id[lo as usize].1[ci as usize].clone());
                }
            } else {
                fts_record_missing(rel, rid, retained)?;
                for _ in 0..ncols {
                    vals.push(OwnedVal::Null);
                }
            }
            fts_push_rel_row_bounded(rel, vals, retained)?;
        }
        Ok(())
    }
}
