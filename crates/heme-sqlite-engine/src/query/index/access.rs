use crate::*;

pub fn pack_access(spec: CompositeSpec) -> IndexAccess {
    if spec.eq_count == 1
        && !spec.has_range
        && let BoundVal::Lit(v) = spec.eq_vals[0]
    {
        let edge = Edge {
            value: v,
            inclusive: true,
        };
        return IndexAccess::Bounded(
            spec.eq_keys[0],
            spec.eq_affs[0],
            Bounds {
                lo: Some(edge),
                hi: Some(edge),
                equal: true,
            },
        );
    }
    if spec.eq_count == 0 && spec.has_range && spec.like_byte == 0 {
        let lo_lit = match spec.range_lo {
            None => Some(None),
            Some(e) => {
                if let BoundVal::Lit(v) = e.value {
                    Some(Some(Edge {
                        value: v,
                        inclusive: e.inclusive,
                    }))
                } else {
                    None
                }
            }
        };
        let hi_lit = match spec.range_hi {
            None => Some(None),
            Some(e) => {
                if let BoundVal::Lit(v) = e.value {
                    Some(Some(Edge {
                        value: v,
                        inclusive: e.inclusive,
                    }))
                } else {
                    None
                }
            }
        };
        if let Some(lo) = lo_lit
            && let Some(hi) = hi_lit
        {
            return IndexAccess::Bounded(
                spec.range_key,
                spec.range_aff,
                Bounds {
                    lo,
                    hi,
                    equal: false,
                },
            );
        }
    }
    IndexAccess::Composite(spec)
}

pub fn access_score(
    access: &IndexAccess,
    is_clustered: bool,
    is_unique: bool,
    key_count: u64,
) -> u64 {
    let (eq, has_range, closed, like) = match access {
        IndexAccess::All => (0u64, false, false, false),
        IndexAccess::Bounded(_, _, b) => {
            if b.equal {
                (1, false, false, false)
            } else {
                (0, true, b.lo.is_some() && b.hi.is_some(), false)
            }
        }
        IndexAccess::Composite(s) => (
            s.eq_count as u64,
            s.has_range,
            s.has_range && s.range_lo.is_some() && s.range_hi.is_some(),
            s.like_byte != 0,
        ),
    };
    if eq == 0 && !has_range {
        return 0;
    }
    let full_unique = if is_unique && key_count > 0 && eq == key_count {
        1u64
    } else {
        0
    };
    let range_pts = if closed {
        40u64
    } else if has_range {
        15
    } else {
        0
    };
    let non_like = if like { 0u64 } else { 4 };
    let clustered = if is_clustered { 2u64 } else { 0 };
    eq * 100 + full_unique * 80 + range_pts + non_like + clustered
}

pub const PARTIAL_NODE_BUDGET: u32 = 512;

pub const PARTIAL_CONJ_BUDGET: u32 = 256;

pub const PARTIAL_FORBIDDEN_HINTS: u8 = EXPR_HINT_STRIP_DECL_COLL
    | EXPR_HINT_BET_TRUE
    | EXPR_HINT_BET_FALSE
    | EXPR_HINT_EMPTY_IN_SUB
    | EXPR_HINT_SCALAR_SUB
    | EXPR_HINT_LIFTED_IN;

pub fn expr_partial_args_safe(
    q: &Query,
    first: u32,
    count: u32,
    depth: u32,
    budget: &mut u32,
) -> bool {
    let base = first as u64;
    let n = count as u64;
    if n > q.args.len() as u64 || base > q.args.len() as u64 - n {
        return false;
    }
    for k in 0..n {
        if !expr_partial_safe(q, q.args[(base + k) as usize], depth, budget) {
            return false;
        }
    }
    true
}

/// Confirm an expression is within depth/node bounds, deterministic under both
/// write-time (`sql.schema = true`) and read-time evaluation (excluding `Date`
/// calls, whose schema mode rejects `'now'`/`'localtime'`/`'utc'`/`'subsec'`
/// values), and free of outer/subquery affinity, collation, or rewrite hints.
pub fn expr_partial_safe(q: &Query, e: ExprId, depth: u32, budget: &mut u32) -> bool {
    if depth >= MAX_EXPR_DEPTH
        || *budget == 0
        || e.raw as u64 >= q.exprs.len() as u64
        || e.raw as u64 >= q.facts.len() as u64
    {
        return false;
    }
    *budget -= 1;
    let node = q.exprs[e.raw as usize];
    if !matches!(node.affinity, Affinity::None)
        || !node.register_coll.is_none()
        || (node.hint & PARTIAL_FORBIDDEN_HINTS) != 0
        || q.facts[e.raw as usize].aggregate
    {
        return false;
    }
    let next = depth + 1;
    match node.kind {
        ExprKind::Lit(_)
        | ExprKind::Col(_)
        | ExprKind::Rowid
        | ExprKind::CmpCol(_)
        | ExprKind::Truth(_) => true,
        ExprKind::Neg(x) | ExprKind::Not(x) | ExprKind::Positive(x) => {
            expr_partial_safe(q, x, next, budget)
        }
        ExprKind::Bin(b) => {
            expr_partial_safe(q, b.lhs, next, budget) && expr_partial_safe(q, b.rhs, next, budget)
        }
        ExprKind::And(l, r) | ExprKind::Or(l, r) => {
            expr_partial_safe(q, l, next, budget) && expr_partial_safe(q, r, next, budget)
        }
        ExprKind::IsNull(x) => expr_partial_safe(q, x.operand, next, budget),
        ExprKind::Between(x) => {
            expr_partial_safe(q, x.operand, next, budget)
                && expr_partial_safe(q, x.lo, next, budget)
                && expr_partial_safe(q, x.hi, next, budget)
        }
        ExprKind::Like(x) => {
            if !expr_partial_safe(q, x.operand, next, budget)
                || !expr_partial_safe(q, x.pattern, next, budget)
            {
                return false;
            }
            match x.escape {
                Some(es) => expr_partial_safe(q, es, next, budget),
                None => true,
            }
        }
        ExprKind::InList(x) => {
            expr_partial_safe(q, x.operand, next, budget)
                && expr_partial_args_safe(q, x.first, x.count, next, budget)
        }
        ExprKind::Call(c) => {
            !matches!(c.func, Scalar::Date(_))
                && schema_call_allowed(q, c)
                && expr_partial_args_safe(q, c.first, c.count, next, budget)
        }
        _ => false,
    }
}

pub fn partial_args_same_facts(
    pq: &Query,
    pf: u32,
    q: &Query,
    qf: u32,
    count: u32,
    depth: u32,
    budget: &mut u32,
) -> bool {
    let n = count as u64;
    let pb = pf as u64;
    let qb = qf as u64;
    if n > pq.args.len() as u64
        || pb > pq.args.len() as u64 - n
        || n > q.args.len() as u64
        || qb > q.args.len() as u64 - n
    {
        return false;
    }
    for k in 0..n {
        if !partial_expr_same_facts(
            pq,
            pq.args[(pb + k) as usize],
            q,
            q.args[(qb + k) as usize],
            depth,
            budget,
        ) {
            return false;
        }
    }
    true
}

/// Confirm every matched node in `pe` and `qe` shares identical semantic
/// `ExprFacts` (affinity, declared/explicit collation, `EP_Collate`, and no
/// aggregate). `same_expr` compares folded `CmpCol` fields but not the
/// retained facts propagated from original operands (e.g. an explicit
/// `COLLATE` inside `((a COLLATE NOCASE = 'x') || 'a') = '1A'`).
pub fn partial_expr_same_facts(
    pq: &Query,
    pe: ExprId,
    q: &Query,
    qe: ExprId,
    depth: u32,
    budget: &mut u32,
) -> bool {
    if depth >= MAX_EXPR_DEPTH || *budget == 0 {
        return false;
    }
    if pe.raw as u64 >= pq.exprs.len() as u64
        || qe.raw as u64 >= q.exprs.len() as u64
        || pe.raw as u64 >= pq.facts.len() as u64
        || qe.raw as u64 >= q.facts.len() as u64
    {
        return false;
    }
    *budget -= 1;
    let pf = pq.facts[pe.raw as usize];
    let qf = q.facts[qe.raw as usize];
    if pf.aff != qf.aff
        || pf.declared != qf.declared
        || pf.explicit != qf.explicit
        || pf.ep_collate != qf.ep_collate
        || pf.aggregate
        || qf.aggregate
    {
        return false;
    }
    let next = depth + 1;
    match (
        pq.exprs[pe.raw as usize].kind,
        q.exprs[qe.raw as usize].kind,
    ) {
        (ExprKind::Lit(_), ExprKind::Lit(_))
        | (ExprKind::Col(_), ExprKind::Col(_))
        | (ExprKind::Rowid, ExprKind::Rowid)
        | (ExprKind::CmpCol(_), ExprKind::CmpCol(_))
        | (ExprKind::Truth(_), ExprKind::Truth(_)) => true,
        (ExprKind::Neg(a), ExprKind::Neg(b))
        | (ExprKind::Not(a), ExprKind::Not(b))
        | (ExprKind::Positive(a), ExprKind::Positive(b)) => {
            partial_expr_same_facts(pq, a, q, b, next, budget)
        }
        (ExprKind::Bin(a), ExprKind::Bin(b)) => {
            partial_expr_same_facts(pq, a.lhs, q, b.lhs, next, budget)
                && partial_expr_same_facts(pq, a.rhs, q, b.rhs, next, budget)
        }
        (ExprKind::And(al, ar), ExprKind::And(bl, br))
        | (ExprKind::Or(al, ar), ExprKind::Or(bl, br)) => {
            partial_expr_same_facts(pq, al, q, bl, next, budget)
                && partial_expr_same_facts(pq, ar, q, br, next, budget)
        }
        (ExprKind::IsNull(a), ExprKind::IsNull(b)) => {
            partial_expr_same_facts(pq, a.operand, q, b.operand, next, budget)
        }
        (ExprKind::Between(a), ExprKind::Between(b)) => {
            partial_expr_same_facts(pq, a.operand, q, b.operand, next, budget)
                && partial_expr_same_facts(pq, a.lo, q, b.lo, next, budget)
                && partial_expr_same_facts(pq, a.hi, q, b.hi, next, budget)
        }
        (ExprKind::Like(a), ExprKind::Like(b)) => {
            if !partial_expr_same_facts(pq, a.operand, q, b.operand, next, budget)
                || !partial_expr_same_facts(pq, a.pattern, q, b.pattern, next, budget)
            {
                return false;
            }
            match (a.escape, b.escape) {
                (None, None) => true,
                (Some(ae), Some(be)) => partial_expr_same_facts(pq, ae, q, be, next, budget),
                _ => false,
            }
        }
        (ExprKind::InList(a), ExprKind::InList(b)) => {
            a.count == b.count
                && partial_expr_same_facts(pq, a.operand, q, b.operand, next, budget)
                && partial_args_same_facts(pq, a.first, q, b.first, a.count, next, budget)
        }
        (ExprKind::Call(a), ExprKind::Call(b)) => {
            a.count == b.count
                && partial_args_same_facts(pq, a.first, q, b.first, a.count, next, budget)
        }
        _ => false,
    }
}

pub fn filter_has_conjunct(
    pq: &Query,
    pe: ExprId,
    q: &Query,
    qe: ExprId,
    depth: u32,
    budget: &mut u32,
) -> bool {
    if depth >= MAX_EXPR_DEPTH || *budget == 0 || qe.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    *budget -= 1;
    // `partial_pred_implied` only passes non-`And` predicate leaves, so split
    // query `And` nodes first and validate `q`'s bounds/facts before `same_expr`.
    if let ExprKind::And(l, r) = q.exprs[qe.raw as usize].kind {
        return filter_has_conjunct(pq, pe, q, l, depth + 1, budget)
            || filter_has_conjunct(pq, pe, q, r, depth + 1, budget);
    }
    let mut q_budget = PARTIAL_NODE_BUDGET;
    let mut f_budget = PARTIAL_NODE_BUDGET;
    expr_partial_safe(q, qe, 0, &mut q_budget)
        && same_expr(pq, pe, q, qe)
        && partial_expr_same_facts(pq, pe, q, qe, 0, &mut f_budget)
}

pub fn partial_pred_implied(
    pq: &Query,
    pe: ExprId,
    q: &Query,
    qe: ExprId,
    depth: u32,
    budget: &mut u32,
) -> bool {
    if depth >= MAX_EXPR_DEPTH || *budget == 0 || pe.raw as u64 >= pq.exprs.len() as u64 {
        return false;
    }
    if let ExprKind::And(l, r) = pq.exprs[pe.raw as usize].kind {
        return partial_pred_implied(pq, l, q, qe, depth + 1, budget)
            && partial_pred_implied(pq, r, q, qe, depth + 1, budget);
    }
    filter_has_conjunct(pq, pe, q, qe, 0, budget)
}

/// True when `q` is a direct single-table query whose top-level `WHERE`
/// conjuncts syntactically contain every conjunct of `ix`'s partial predicate.
/// Callers must only accept this for explicit `INDEXED BY` and keep residual
/// filtering intact (`all_stripped = false`, `unique_eq = false`).
pub fn partial_index_implied(s: &Schema, ix: &DbIndex, q: &Query, t: TableRef<'_>) -> bool {
    if q.sources.len() != 1 || q.sources[0].on.is_some() || !q.sources[0].sql.is_empty() {
        return false;
    }
    if !q.arms.is_empty() || q.outer.is_some() || q.defer_key_err || q.defer_filter.is_some() {
        return false;
    }
    let Some(fe) = q.filter else {
        return false;
    };
    let Some(ti) = s.table_index(&ix.table) else {
        return false;
    };
    let table = &s.tables[ti as usize];
    if table.root != t.root
        || table.without_rowid != t.without_rowid
        || table.rowid_alias != t.rowid_alias
        || table.cols.len() != t.cols.len()
    {
        return false;
    }
    let pq = match bind_partial_expr(table, &ix.predicate) {
        Ok(bound) => bound,
        Err(_) => return false,
    };
    if pq.cols.len() != 1 {
        return false;
    }
    let root = pq.cols[0].expr;
    let mut p_budget = PARTIAL_NODE_BUDGET;
    if !expr_partial_safe(&pq, root, 0, &mut p_budget) {
        return false;
    }
    let mut c_budget = PARTIAL_CONJ_BUDGET;
    partial_pred_implied(&pq, root, q, fe, 0, &mut c_budget)
}

/// A hint is binding. An unsupported ordering never becomes a partial proof:
/// either walk the specified index in full (accepting a partial index only for
/// explicit `INDEXED BY` when `WHERE` syntactically implies its predicate) or
/// reject it.
pub fn choose_index(s: &Schema, q: &Query, t: TableRef<'_>) -> Result<Option<IndexPlan>, Error> {
    choose_index_with(s, q, t, None, None, &mut None)
}

pub fn choose_index_with(
    s: &Schema,
    q: &Query,
    t: TableRef<'_>,
    lim: Option<DisjunctiveLimit>,
    existing: Option<IndexPlan>,
    best_disj: &mut Option<DisjunctiveIndex>,
) -> Result<Option<IndexPlan>, Error> {
    if t.root == 0 {
        for src in q.sources.iter() {
            if matches!(src.hint, IndexHint::Force(_)) {
                return Err(Error::Unsupported);
            }
        }
        return Ok(None);
    }
    let src = &q.sources[0];
    let forced = matches!(src.hint, IndexHint::Force(_));
    let max_only = !forced
        && q.filter.is_none()
        && matches!(single_max_target(q, t), Some(MaxTarget::Col(..)));
    let order_only = !forced
        && q.filter.is_none()
        && ((!q.order.is_empty() && q.limit.is_some()) || max_only)
        && !q.has_per_row_sub
        && !has_win_syntax(q);
    if matches!(src.hint, IndexHint::Table) || (!forced && q.filter.is_none() && !order_only) {
        return Ok(None);
    }
    let wr_ordered = !t.without_rowid
        || (match s.table_index(&src.name) {
            Some(ti) => matches!(&s.tables[ti as usize].cluster, Some(c) if c.ordered),
            None => false,
        });
    let mut best: Option<IndexPlan> = None;
    let mut best_score: u64 = 0;
    for i in 0..s.indexes.len() as u64 {
        let ix = &s.indexes[i as usize];
        if !name_eq(&ix.table, &src.name) {
            continue;
        }
        if let IndexHint::Force(name) = &src.hint
            && !name_eq(&ix.name, name)
        {
            continue;
        }
        let is_partial = !ix.predicate.is_empty();
        if is_partial && (!forced || !partial_index_implied(s, ix, q, t)) {
            if forced {
                return Err(Error::Unsupported);
            }
            continue;
        }
        if ix.layout.arity == 0 || ix.root < 2 {
            if forced {
                return Err(Error::Unsupported);
            }
            continue;
        }
        let tail = if t.without_rowid {
            IndexTail::Primary(i)
        } else {
            IndexTail::Rowid
        };
        let mut plan = IndexPlan {
            tail,
            root: ix.root,
            arity: ix.layout.arity,
            access: IndexAccess::All,
            all_stripped: !is_partial && q.filter.is_none() && !ix.layout.keys.is_empty(),
            unique_eq: false,
        };
        if let Some(lim) = lim {
            consider_disjunctive(
                q,
                t,
                plan,
                ix.unique,
                &ix.layout.keys,
                lim,
                existing,
                best_disj,
            );
            if forced {
                return Ok(None);
            }
            continue;
        }
        if let Some(fe) = q.filter
            && !ix.layout.keys.is_empty()
        {
            let mut strip = ExprStripSet {
                count: 0,
                ids: [0; 16],
            };
            if let Some(access) = narrow_keys(q, t, &ix.layout.keys, fe, false, &mut strip) {
                plan.access = access;
                if !is_partial {
                    plan.unique_eq =
                        ix.unique && is_full_eq_access(&access, ix.layout.keys.len() as u64);
                    plan.all_stripped = expr_all_stripped(q, fe, &strip);
                    let ord_bonus: u64 = if plan.all_stripped
                        && !has_second_phase(&plan)
                        && match_keys_order_limit(q, t, &ix.layout.keys, &access, u64::MAX)
                            .is_some()
                    {
                        8
                    } else {
                        0
                    };
                    let sc = access_score(&access, false, ix.unique, ix.layout.keys.len() as u64)
                        + ord_bonus;
                    if sc > best_score {
                        best_score = sc;
                        best = Some(plan);
                    }
                }
            }
        } else if order_only
            && !is_partial
            && wr_ordered
            && !ix.layout.keys.is_empty()
            && (!max_only || ix.layout.keys.len() as u64 == ix.layout.arity)
        {
            let cap_limit: u64 = if t.without_rowid {
                MAX_INDEX_IDS
            } else {
                u64::MAX
            };
            if match_keys_order_limit(q, t, &ix.layout.keys, &IndexAccess::All, cap_limit).is_some()
            {
                let sc: u64 = 8;
                let narrower = max_only
                    && sc == best_score
                    && best.is_some_and(|prev| ix.layout.arity < prev.arity);
                if sc > best_score || narrower {
                    best_score = sc;
                    best = Some(plan);
                }
            }
        }
        if forced {
            return Ok(Some(plan));
        }
    }
    // The primary tree of a WITHOUT ROWID table is a clustered index b-tree with
    // no index row in sqlite_schema. Reuse the same narrowing and cursor path.
    if t.without_rowid
        && let Some(ti) = s.table_index(&src.name)
    {
        let table = &s.tables[ti as usize];
        if let IndexHint::Force(name) = &src.hint {
            let number = if let Some(cluster) = &table.cluster {
                cluster.number
            } else {
                write_table_with_key_mode(
                    &table.sql,
                    s.hash_key,
                    DefaultExprMode::DeferUnsupported,
                )?
                .primary_index
            };
            if let Some(n) = number
                && name_eq(name, &ddl_auto_name(&src.name, n))
            {
                if let Some(cluster) = &table.cluster
                    && cluster.ordered
                    && !cluster.terms.is_empty()
                {
                    let mut plan = IndexPlan {
                        tail: IndexTail::Clustered(ti),
                        root: t.root,
                        arity: cluster.terms.len() as u64,
                        access: IndexAccess::All,
                        all_stripped: q.filter.is_none(),
                        unique_eq: false,
                    };
                    if let Some(lim) = lim {
                        consider_disjunctive(
                            q,
                            t,
                            plan,
                            true,
                            &cluster.terms,
                            lim,
                            existing,
                            best_disj,
                        );
                        return Ok(None);
                    }
                    if let Some(fe) = q.filter {
                        let mut strip = ExprStripSet {
                            count: 0,
                            ids: [0; 16],
                        };
                        if let Some(access) =
                            narrow_keys(q, t, &cluster.terms, fe, false, &mut strip)
                        {
                            plan.access = access;
                            plan.unique_eq = is_full_eq_access(&access, cluster.terms.len() as u64);
                            plan.all_stripped = expr_all_stripped(q, fe, &strip);
                        }
                    }
                    return Ok(Some(plan));
                }
                return Ok(None);
            }
        } else if let Some(fe) = q.filter
            && let Some(cluster) = &table.cluster
            && cluster.ordered
            && !cluster.terms.is_empty()
        {
            let mut strip = ExprStripSet {
                count: 0,
                ids: [0; 16],
            };
            if let Some(lim) = lim {
                let plan = IndexPlan {
                    tail: IndexTail::Clustered(ti),
                    root: t.root,
                    arity: cluster.terms.len() as u64,
                    access: IndexAccess::All,
                    unique_eq: false,
                    all_stripped: false,
                };
                consider_disjunctive(q, t, plan, true, &cluster.terms, lim, existing, best_disj);
                return Ok(None);
            }
            if let Some(access) = narrow_keys(q, t, &cluster.terms, fe, false, &mut strip) {
                let stripped = expr_all_stripped(q, fe, &strip);
                let cplan = IndexPlan {
                    tail: IndexTail::Clustered(ti),
                    root: t.root,
                    unique_eq: is_full_eq_access(&access, cluster.terms.len() as u64),
                    arity: cluster.terms.len() as u64,
                    access,
                    all_stripped: stripped,
                };
                let ord_bonus: u64 = if stripped
                    && !has_second_phase(&cplan)
                    && match_keys_order_limit(q, t, &cluster.terms, &access, u64::MAX).is_some()
                {
                    8
                } else {
                    0
                };
                let sc = access_score(&access, true, true, cluster.terms.len() as u64) + ord_bonus;
                if sc > best_score {
                    best = Some(cplan);
                }
            }
        } else if order_only
            && let Some(cluster) = &table.cluster
            && cluster.ordered
            && !cluster.terms.is_empty()
            && match_keys_order_limit(q, t, &cluster.terms, &IndexAccess::All, u64::MAX).is_some()
        {
            let sc: u64 = 10;
            if sc > best_score {
                best = Some(IndexPlan {
                    tail: IndexTail::Clustered(ti),
                    root: t.root,
                    arity: cluster.terms.len() as u64,
                    access: IndexAccess::All,
                    all_stripped: true,
                    unique_eq: false,
                });
            }
        }
    }
    if forced {
        return Err(Error::NotFound);
    }
    Ok(best)
}

/// Selects a parameterized index plan for `select_plan`, returning the plan and
/// the exact `WHERE` conjuncts enforced by it (so `select_plan` may strip them).
pub fn plan_param_index(
    s: &Schema,
    q: &Query,
    t: TableRef<'_>,
    fe: ExprId,
) -> Option<(IndexPlan, ExprStripSet)> {
    if t.root == 0 || q.sources.len() != 1 {
        return None;
    }
    let src = &q.sources[0];
    if matches!(src.hint, IndexHint::Table | IndexHint::Force(_)) {
        return None;
    }
    let mut best: Option<(IndexPlan, ExprStripSet)> = None;
    let mut best_score: u64 = 0;
    for i in 0..s.indexes.len() as u64 {
        let ix = &s.indexes[i as usize];
        if !name_eq(&ix.table, &src.name)
            || !ix.predicate.is_empty()
            || ix.layout.arity == 0
            || ix.root < 2
        {
            continue;
        }
        if ix.layout.keys.is_empty() {
            continue;
        }
        let mut strip = ExprStripSet {
            count: 0,
            ids: [0; 16],
        };
        if let Some(access) = narrow_keys(q, t, &ix.layout.keys, fe, true, &mut strip) {
            let sc = access_score(&access, false, ix.unique, ix.layout.keys.len() as u64);
            if sc > best_score {
                let tail = if t.without_rowid {
                    IndexTail::Primary(i)
                } else {
                    IndexTail::Rowid
                };
                best_score = sc;
                best = Some((
                    IndexPlan {
                        tail,
                        root: ix.root,
                        unique_eq: ix.unique
                            && is_full_eq_access(&access, ix.layout.keys.len() as u64),
                        arity: ix.layout.arity,
                        access,
                        all_stripped: false,
                    },
                    strip,
                ));
            }
        }
    }
    if t.without_rowid
        && let Some(ti) = s.table_index(&src.name)
    {
        let table = &s.tables[ti as usize];
        if let Some(cluster) = &table.cluster
            && cluster.ordered
            && !cluster.terms.is_empty()
        {
            let mut strip = ExprStripSet {
                count: 0,
                ids: [0; 16],
            };
            if let Some(access) = narrow_keys(q, t, &cluster.terms, fe, true, &mut strip) {
                let sc = access_score(&access, true, true, cluster.terms.len() as u64);
                if sc > best_score {
                    best = Some((
                        IndexPlan {
                            tail: IndexTail::Clustered(ti),
                            root: t.root,
                            unique_eq: is_full_eq_access(&access, cluster.terms.len() as u64),
                            arity: cluster.terms.len() as u64,
                            access,
                            all_stripped: false,
                        },
                        strip,
                    ));
                }
            }
        }
    }
    best
}

pub fn bv_has_param(bv: BoundVal) -> bool {
    matches!(bv, BoundVal::Param(_))
}

pub fn plan_has_params(plan: &IndexPlan) -> bool {
    let IndexAccess::Composite(s) = plan.access else {
        return false;
    };
    for i in 0..s.eq_count as u64 {
        if bv_has_param(s.eq_vals[i as usize]) {
            return true;
        }
    }
    if s.has_range {
        if let Some(e) = s.range_lo
            && bv_has_param(e.value)
        {
            return true;
        }
        if let Some(e) = s.range_hi
            && bv_has_param(e.value)
        {
            return true;
        }
    }
    false
}

pub fn bv_param_needs_bytes(bv: BoundVal, values: &[OwnedVal]) -> bool {
    let BoundVal::Param(slot) = bv else {
        return false;
    };
    let idx = slot as u64;
    if idx >= values.len() as u64 {
        return false;
    }
    matches!(values[idx as usize], OwnedVal::Text(_) | OwnedVal::Blob(_))
}

pub fn copy_span(src: &[u8], off: u32, len: u32, out: &mut Bytes) -> u32 {
    let at = out.len() as u64 as u32;
    out.push_bytes(&src[off as u64 as usize..(off as u64 + len as u64) as usize]);
    at
}

pub fn bind_bv(
    bv: BoundVal,
    q_lits: &[u8],
    values: &[OwnedVal],
    copy_lits: bool,
    seen_n: &mut u64,
    seen_slots: &mut [u32; 5],
    seen_vals: &mut [Val; 5],
    out: &mut Bytes,
) -> Option<BoundVal> {
    match bv {
        BoundVal::Param(slot) => {
            for k in 0..*seen_n {
                if seen_slots[k as usize] == slot {
                    return Some(BoundVal::Lit(seen_vals[k as usize]));
                }
            }
            let idx = slot as u64;
            if idx >= values.len() as u64 {
                return None;
            }
            let val = match &values[idx as usize] {
                OwnedVal::Null => return None,
                OwnedVal::Int(i) => Val::Int(*i),
                OwnedVal::Real(f) => {
                    if (*f).is_nan() {
                        return None;
                    } else {
                        Val::Real(*f)
                    }
                }
                OwnedVal::Text(bs) => {
                    let at = out.len() as u64 as u32;
                    out.push_bytes(bs);
                    Val::LitText {
                        off: at,
                        len: bs.len() as u64 as u32,
                    }
                }
                OwnedVal::Blob(bs) => {
                    let at = out.len() as u64 as u32;
                    out.push_bytes(bs);
                    Val::LitBlob {
                        off: at,
                        len: bs.len() as u64 as u32,
                    }
                }
            };
            if *seen_n < 5 {
                seen_slots[*seen_n as usize] = slot;
                seen_vals[*seen_n as usize] = val;
                *seen_n += 1;
            }
            Some(BoundVal::Lit(val))
        }
        BoundVal::Lit(Val::LitText { off, len }) => {
            if !copy_lits {
                return Some(bv);
            }
            Some(BoundVal::Lit(Val::LitText {
                off: copy_span(q_lits, off, len, out),
                len,
            }))
        }
        BoundVal::Lit(Val::LitBlob { off, len }) => {
            if !copy_lits {
                return Some(bv);
            }
            Some(BoundVal::Lit(Val::LitBlob {
                off: copy_span(q_lits, off, len, out),
                len,
            }))
        }
        BoundVal::PlusByte { off, len, last } => {
            if !copy_lits {
                return Some(bv);
            }
            Some(BoundVal::PlusByte {
                off: copy_span(q_lits, off, len, out),
                len,
                last,
            })
        }
        BoundVal::Concat {
            a_off,
            a_len,
            b_off,
            b_len,
        } => {
            if !copy_lits {
                return Some(bv);
            }
            let na = copy_span(q_lits, a_off, a_len, out);
            let nb = copy_span(q_lits, b_off, b_len, out);
            Some(BoundVal::Concat {
                a_off: na,
                a_len,
                b_off: nb,
                b_len,
            })
        }
        _ => Some(bv),
    }
}

/// Resolves all `.Param` entries in `plan` against `values`. Returns `.None` when
/// any bound is `NULL` (or `NaN`), proving the scan yields zero rows.
pub fn bind_index_plan(
    plan: &IndexPlan,
    q_lits: &[u8],
    values: &[OwnedVal],
    out: &mut Bytes,
    use_out: &mut bool,
) -> Option<IndexPlan> {
    let IndexAccess::Composite(s) = plan.access else {
        return Some(*plan);
    };
    if s.eq_count == 1
        && !s.has_range
        && s.like_byte == 0
        && let BoundVal::Param(slot) = s.eq_vals[0]
    {
        let idx = slot as u64;
        if idx >= values.len() as u64 {
            return None;
        }
        let mut wrote = false;
        let val = match &values[idx as usize] {
            OwnedVal::Null => return None,
            OwnedVal::Int(i) => Val::Int(*i),
            OwnedVal::Real(f) => {
                if (*f).is_nan() {
                    return None;
                } else {
                    Val::Real(*f)
                }
            }
            OwnedVal::Text(bs) => {
                let at = out.len() as u64 as u32;
                out.push_bytes(bs);
                wrote = true;
                Val::LitText {
                    off: at,
                    len: bs.len() as u64 as u32,
                }
            }
            OwnedVal::Blob(bs) => {
                let at = out.len() as u64 as u32;
                out.push_bytes(bs);
                wrote = true;
                Val::LitBlob {
                    off: at,
                    len: bs.len() as u64 as u32,
                }
            }
        };
        *use_out = wrote;
        let edge = Edge {
            value: val,
            inclusive: true,
        };
        return Some(IndexPlan {
            tail: plan.tail,
            root: plan.root,
            unique_eq: plan.unique_eq,
            arity: plan.arity,
            access: IndexAccess::Bounded(
                s.eq_keys[0],
                s.eq_affs[0],
                Bounds {
                    lo: Some(edge),
                    hi: Some(edge),
                    equal: true,
                },
            ),
            all_stripped: false,
        });
    }
    bind_index_plan_slow(plan, q_lits, values, out, use_out)
}

#[cold]
pub fn bind_index_plan_slow(
    plan: &IndexPlan,
    q_lits: &[u8],
    values: &[OwnedVal],
    out: &mut Bytes,
    use_out: &mut bool,
) -> Option<IndexPlan> {
    let IndexAccess::Composite(mut s) = plan.access else {
        return Some(*plan);
    };
    let mut copy_lits = false;
    for i in 0..s.eq_count as u64 {
        if bv_param_needs_bytes(s.eq_vals[i as usize], values) {
            copy_lits = true;
        }
    }
    if s.has_range {
        if let Some(e) = s.range_lo
            && bv_param_needs_bytes(e.value, values)
        {
            copy_lits = true;
        }
        if let Some(e) = s.range_hi
            && bv_param_needs_bytes(e.value, values)
        {
            copy_lits = true;
        }
    }
    let mut seen_n = 0u64;
    let mut seen_slots = [0; 5];
    let mut seen_vals = [Val::Null; 5];
    for i in 0..s.eq_count as u64 {
        let Some(v) = bind_bv(
            s.eq_vals[i as usize],
            q_lits,
            values,
            copy_lits,
            &mut seen_n,
            &mut seen_slots,
            &mut seen_vals,
            out,
        ) else {
            return None;
        };
        s.eq_vals[i as usize] = v;
    }
    if s.has_range {
        if let Some(e) = s.range_lo {
            let Some(v) = bind_bv(
                e.value,
                q_lits,
                values,
                copy_lits,
                &mut seen_n,
                &mut seen_slots,
                &mut seen_vals,
                out,
            ) else {
                return None;
            };
            s.range_lo = Some(KeyEdge {
                value: v,
                inclusive: e.inclusive,
            });
        }
        if let Some(e) = s.range_hi {
            let Some(v) = bind_bv(
                e.value,
                q_lits,
                values,
                copy_lits,
                &mut seen_n,
                &mut seen_slots,
                &mut seen_vals,
                out,
            ) else {
                return None;
            };
            s.range_hi = Some(KeyEdge {
                value: v,
                inclusive: e.inclusive,
            });
        }
    }
    *use_out = copy_lits;
    Some(IndexPlan {
        tail: plan.tail,
        root: plan.root,
        unique_eq: plan.unique_eq,
        arity: plan.arity,
        access: pack_access(s),
        all_stripped: false,
    })
}

#[inline]
pub fn has_second_phase(plan: &IndexPlan) -> bool {
    matches!(plan.access, IndexAccess::Composite(s) if s.like_byte != 0)
}

/// Returns the effective single-pass plan for `phase` (`0` or `1`) in strictly
/// increasing physical b-tree order (`TEXT` then `BLOB` for `ASC`; reversed for `DESC`).
pub fn plan_for_phase(plan: &IndexPlan, phase: u8) -> IndexPlan {
    if !has_second_phase(plan) {
        return *plan;
    }
    plan_for_phase_like(plan, phase)
}

#[cold]
pub fn plan_for_phase_like(plan: &IndexPlan, phase: u8) -> IndexPlan {
    let IndexAccess::Composite(mut s) = plan.access else {
        return *plan;
    };
    let use_blob = if s.range_key.desc {
        phase == 0
    } else {
        phase == 1
    };
    if use_blob {
        let lo_b = s.like_byte.to_ascii_uppercase();
        let hi_b = s.like_byte.to_ascii_lowercase() + 1;
        s.range_lo = Some(KeyEdge {
            value: BoundVal::BlobByte(lo_b),
            inclusive: true,
        });
        s.range_hi = Some(KeyEdge {
            value: BoundVal::BlobByte(hi_b),
            inclusive: false,
        });
        return IndexPlan {
            tail: plan.tail,
            root: plan.root,
            arity: plan.arity,
            access: IndexAccess::Composite(s),
            unique_eq: false,
            all_stripped: false,
        };
    }
    let below_blob = match s.range_hi {
        Some(edge) => bound_is_below_blob(edge.value),
        None => false,
    };
    if !below_blob {
        s.range_hi = Some(KeyEdge {
            value: BoundVal::BlobByte(0),
            inclusive: false,
        });
        return IndexPlan {
            tail: plan.tail,
            root: plan.root,
            arity: plan.arity,
            access: IndexAccess::Composite(s),
            unique_eq: false,
            all_stripped: false,
        };
    }
    *plan
}

#[inline]
pub fn is_full_clustered_eq(plan: &IndexPlan) -> bool {
    if !matches!(plan.tail, IndexTail::Clustered(_)) {
        return false;
    }
    match plan.access {
        IndexAccess::Bounded(_, _, b) => b.equal && plan.arity == 1,
        IndexAccess::Composite(s) => !s.has_range && s.eq_count as u64 == plan.arity,
        IndexAccess::All => false,
    }
}

/// Compare a key value against one [[BoundVal]] in logical order (never `NULL`).
pub fn cmp_val_bound(
    v: Val,
    aff: Affinity,
    bv: BoundVal,
    coll: Collation,
    buf: Buf<'_>,
    nan_ord: Ordering,
) -> Ordering {
    match bv {
        BoundVal::Lit(ev) => compare(v, aff, ev, Affinity::None, coll, buf).unwrap_or(nan_ord),
        BoundVal::BlobByte(bb) => {
            let r = class_rank(v);
            if r < 3 {
                return Ordering::Less;
            }
            let vb = val_bytes(v, buf);
            if vb.is_empty() {
                return Ordering::Less;
            }
            if vb[0] < bb {
                return Ordering::Less;
            }
            if vb[0] > bb {
                return Ordering::Greater;
            }
            if vb.len() == 1 {
                Ordering::Equal
            } else {
                Ordering::Greater
            }
        }
        BoundVal::PlusByte { off, len, last } => {
            let r = class_rank(v);
            if r < 2 {
                return Ordering::Less;
            }
            if r > 2 {
                return Ordering::Greater;
            }
            let one: [u8; 1] = [last];
            cmp_text_parts(
                val_bytes(v, buf),
                &buf.lits[off as u64 as usize..(off as u64 + len as u64) as usize],
                &one,
                coll_tag(coll),
            )
        }
        BoundVal::Concat {
            a_off,
            a_len,
            b_off,
            b_len,
        } => {
            let r = class_rank(v);
            if r < 2 {
                return Ordering::Less;
            }
            if r > 2 {
                return Ordering::Greater;
            }
            let a = &buf.lits[a_off as u64 as usize..(a_off as u64 + a_len as u64) as usize];
            let b = &buf.lits[b_off as u64 as usize..(b_off as u64 + b_len as u64) as usize];
            cmp_text_parts(val_bytes(v, buf), a, b, coll_tag(coll))
        }
        BoundVal::Param(_) => Ordering::Less,
    }
}

/// Compare a key with the entire permitted interval, in *logical* order.
/// A NULL key is below non-NULL search terms, including a one-sided upper bound.
pub fn interval_order(
    v: Val,
    aff: Affinity,
    coll: Collation,
    lo: Option<KeyEdge>,
    hi: Option<KeyEdge>,
    equal: bool,
    buf: Buf<'_>,
) -> Ordering {
    if matches!(v, Val::Null) {
        return Ordering::Less;
    }
    if let Some(edge) = lo {
        let ord = cmp_val_bound(v, aff, edge.value, coll, buf, Ordering::Less);
        if equal {
            return ord;
        }
        if matches!(ord, Ordering::Less) || (matches!(ord, Ordering::Equal) && !edge.inclusive) {
            return Ordering::Less;
        }
    }
    if let Some(edge) = hi {
        let ord = cmp_val_bound(v, aff, edge.value, coll, buf, Ordering::Greater);
        if matches!(ord, Ordering::Greater) || (matches!(ord, Ordering::Equal) && !edge.inclusive) {
            return Ordering::Greater;
        }
    }
    Ordering::Equal
}

#[cold]
pub fn index_cell_slow(page: &[u8], h: PageLayout, i: u64) -> Result<IndexCell, Error> {
    let off: u64 = h.cell(page, i)?;
    if h.kind == PAGE_INTERIOR_INDEX {
        index_interior_cell(page, off, page.len() as u64)
    } else {
        index_leaf_cell(page, off, page.len() as u64)
    }
}

#[inline(always)]
pub fn index_cell(page: &[u8], h: PageLayout, i: u64) -> Result<IndexCell, Error> {
    let u = page.len() as u64;
    if i < h.count
        && u >= MIN_USABLE_SIZE
        && u <= MAX_PAGE_SIZE
        && h.first <= u - 2
        && i < ((u - h.first) >> 1)
    {
        let off = load_u16_be(page, h.first + (i << 1)) as u64;
        let p_at = off + (if h.kind == PAGE_INTERIOR_INDEX { 4 } else { 0 });
        if off >= h.content && p_at < u {
            let b0 = page[p_at as usize];
            if b0 > 0 && b0 < 0x80 {
                let total = b0 as u64;
                let start = p_at + 1;
                if total <= u - start
                    && (total <= 94 || u >= 620 || total <= ((u - 12) * 64) / 255 - 23)
                {
                    return Ok(IndexCell {
                        payload_off: start,
                        total,
                        local: total,
                    });
                }
            }
        }
    }
    index_cell_slow(page, h, i)
}

/// Whether two literal values from the same literal pool are identical without allocation.
pub fn same_lit_exact(lits: &[u8], a: Val, b: Val) -> bool {
    match a {
        Val::Int(x) => match b {
            Val::Int(y) => x == y,
            _ => false,
        },
        Val::Real(x) => match b {
            Val::Real(y) => !x.is_nan() && x.to_bits() == y.to_bits(),
            _ => false,
        },
        Val::LitText { off: ao, len: al } => match b {
            Val::LitText { off: bo, len: bl } => {
                al == bl
                    && (ao == bo
                        || lits[ao as u64 as usize..(ao as u64 + al as u64) as usize]
                            == lits[bo as u64 as usize..(bo as u64 + bl as u64) as usize])
            }
            _ => false,
        },
        Val::LitBlob { off: ao, len: al } => match b {
            Val::LitBlob { off: bo, len: bl } => {
                al == bl
                    && (ao == bo
                        || lits[ao as u64 as usize..(ao as u64 + al as u64) as usize]
                            == lits[bo as u64 as usize..(bo as u64 + bl as u64) as usize])
            }
            _ => false,
        },
        _ => false,
    }
}
