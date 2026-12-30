//! Bounded literal probes. The original predicate remains a residual filter.
use crate::*;

#[derive(Clone, Copy)]
pub enum KeyDedup {
    RowidPost,
    UniqueLiteralClass,
}
#[derive(Clone, Copy)]
pub struct DisjunctiveLimit {
    pub max_keys: u64,
    pub dedup: KeyDedup,
}
pub struct DisjunctiveIndex {
    plan: IndexPlan,
    spec: CompositeSpec,
    in_slot: usize,
    pub values: Vec<Val>,
    score: u64,
}
#[derive(Clone, Copy)]
pub enum DisjTarget {
    Rowid(RowRange),
    Column(IndexKey, Affinity),
}

pub fn disjunctive_subplan(d: &DisjunctiveIndex, i: usize) -> IndexPlan {
    let mut spec = d.spec;
    spec.eq_vals[d.in_slot] = BoundVal::Lit(d.values[i]);
    IndexPlan {
        access: pack_access(spec),
        all_stripped: false,
        unique_eq: false,
        ..d.plan
    }
}
pub fn has_disjunctive_conjunct(q: &Query, e: ExprId, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH {
        return false;
    }
    match q.exprs.get(e.raw as usize).map(|x| &x.kind) {
        Some(ExprKind::And(a, b)) => {
            has_disjunctive_conjunct(q, *a, depth + 1) || has_disjunctive_conjunct(q, *b, depth + 1)
        }
        Some(ExprKind::InList(il)) => !il.negated,
        Some(ExprKind::Or(..)) => true,
        _ => false,
    }
}
fn matches_target(
    q: &Query,
    t: TableRef<'_>,
    target: DisjTarget,
    e: ExprId,
    in_list: bool,
) -> bool {
    let i = e.raw as usize;
    if i >= q.exprs.len() || i >= q.facts.len() {
        return false;
    }
    match target {
        DisjTarget::Rowid(_) => is_rowid_expr(q, t, e),
        DisjTarget::Column(key, aff) => {
            q.facts[i].aff == aff
                && (!in_list || expr_coll(q, e) == key.coll)
                && match q.exprs[i].kind {
                    ExprKind::Col(c) => c == key.column,
                    ExprKind::Rowid => is_rowid_col(t, key.column),
                    _ => false,
                }
        }
    }
}
fn same_lit_handle(a: Val, b: Val) -> bool {
    match (a, b) {
        (Val::Int(x), Val::Int(y)) => x == y,
        (Val::Real(x), Val::Real(y)) => !x.is_nan() && x.to_bits() == y.to_bits(),
        (Val::LitText { .. }, Val::LitText { .. }) | (Val::LitBlob { .. }, Val::LitBlob { .. }) => {
            lit_span(a) == lit_span(b)
        }
        _ => false,
    }
}
pub fn lit_span(v: Val) -> (u32, u32) {
    match v {
        Val::LitText { off, len } | Val::LitBlob { off, len } => (off, len),
        _ => (0, 0),
    }
}
pub fn push_disj_val(
    lits: &[u8],
    target: DisjTarget,
    v: Val,
    max: u64,
    out: &mut Vec<Val>,
) -> bool {
    let kept = match target {
        DisjTarget::Rowid(r) => {
            let Some(b) = lit_bound(v, lits) else {
                return false;
            };
            let Some(id) = bound_seek(b) else { return true };
            if id < r.lo || id > r.hi {
                return true;
            }
            Val::Int(id)
        }
        DisjTarget::Column(..) => {
            match v {
                Val::Null => return true,
                Val::Real(f) if f.is_nan() => return true,
                Val::Real(_) | Val::Int(_) => (),
                Val::LitText { off, len } | Val::LitBlob { off, len } => {
                    if off as u64 + len as u64 > lits.len() as u64 {
                        return false;
                    }
                }
                _ => return false,
            }
            v
        }
    };
    if out.len() <= 64 {
        if out.iter().any(|&p| same_lit_handle(p, kept)) {
            return true;
        }
        if matches!(kept,Val::LitText{len,..}|Val::LitBlob{len,..} if len<=256)
            && out.iter().any(|&p| same_lit_exact(lits, p, kept))
        {
            return true;
        }
    }
    if out.len() as u64 >= max {
        return false;
    }
    out.push(kept);
    true
}
fn push_disj_lit(q: &Query, target: DisjTarget, e: ExprId, max: u64, out: &mut Vec<Val>) -> bool {
    let i = e.raw as usize;
    i < q.exprs.len()
        && i < q.facts.len()
        && q.facts[i].aff == Affinity::None
        && matches!(q.exprs[i].kind,ExprKind::Lit(v) if push_disj_val(&q.lits,target,v,max,out))
}
fn collect_disj_or(
    q: &Query,
    t: TableRef<'_>,
    target: DisjTarget,
    e: ExprId,
    depth: u32,
    max: u64,
    out: &mut Vec<Val>,
) -> bool {
    let i = e.raw as usize;
    if depth >= MAX_EXPR_DEPTH || i >= q.exprs.len() || i >= q.facts.len() {
        return false;
    }
    match q.exprs[i].kind {
        ExprKind::Or(a, b) => {
            collect_disj_or(q, t, target, a, depth + 1, max, out)
                && collect_disj_or(q, t, target, b, depth + 1, max, out)
        }
        ExprKind::InList(il) => {
            if il.negated
                || !matches_target(q, t, target, il.operand, true)
                || il.count as u64 > max
            {
                return false;
            }
            let base = il.first as usize;
            il.count == 0
                || q.args
                    .get(base..base + il.count as usize)
                    .is_some_and(|args| args.iter().all(|&a| push_disj_lit(q, target, a, max, out)))
        }
        ExprKind::CmpCol(x) if x.op == CMP_EQ => {
            let ok = match target {
                DisjTarget::Rowid(_) => is_rowid_col(t, x.col) && x.aff == Affinity::Integer,
                DisjTarget::Column(k, a) => x.col == k.column && x.aff == a && x.coll == k.coll,
            };
            ok && push_disj_val(&q.lits, target, x.lit, max, out)
        }
        ExprKind::Bin(b) if b.op == CMP_EQ => {
            if let DisjTarget::Column(k, _) = target
                && (b.lhs.raw as usize >= q.facts.len()
                    || b.rhs.raw as usize >= q.facts.len()
                    || comparison_coll(q, b.lhs, b.rhs) != k.coll)
            {
                return false;
            }
            for (a, c) in [(b.lhs, b.rhs), (b.rhs, b.lhs)] {
                if matches_target(q, t, target, a, false) {
                    return push_disj_lit(q, target, c, max, out);
                }
            }
            false
        }
        _ => false,
    }
}
fn walk_disj(
    q: &Query,
    t: TableRef<'_>,
    target: DisjTarget,
    e: ExprId,
    depth: u32,
    max: u64,
    visit: &mut impl FnMut(Vec<Val>) -> bool,
) -> bool {
    let i = e.raw as usize;
    if depth >= MAX_EXPR_DEPTH || i >= q.exprs.len() {
        return true;
    }
    match q.exprs[i].kind {
        ExprKind::And(a, b) => {
            walk_disj(q, t, target, a, depth + 1, max, visit)
                && walk_disj(q, t, target, b, depth + 1, max, visit)
        }
        ExprKind::InList(_) | ExprKind::Or(..) => {
            let mut vals = Vec::new();
            !collect_disj_or(q, t, target, e, 0, max, &mut vals) || visit(vals)
        }
        _ => true,
    }
}
pub fn extract_rowid_in_or(
    q: &Query,
    t: TableRef<'_>,
    e: ExprId,
    r: RowRange,
    max: u64,
) -> Option<Vec<i64>> {
    if t.without_rowid || max == 0 {
        return None;
    }
    let mut best: Option<Vec<i64>> = None;
    walk_disj(q, t, DisjTarget::Rowid(r), e, 0, max, &mut |vals| {
        let mut ids: Vec<_> = vals
            .into_iter()
            .filter_map(|v| if let Val::Int(id) = v { Some(id) } else { None })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        if let Some(prev) = &best {
            ids.retain(|id| prev.binary_search(id).is_ok())
        }
        let more = !ids.is_empty();
        best = Some(ids);
        more
    });
    best
}
fn rowid_list_limit(cap: u64, index: Option<&IndexPlan>) -> u64 {
    if index.is_some_and(|ix| !matches!(ix.access, IndexAccess::All)) {
        cap.min(16)
    } else {
        cap
    }
}
pub fn has_rowid_disjunction(
    q: &Query,
    t: TableRef<'_>,
    e: ExprId,
    r: RowRange,
    index: &IndexPlan,
) -> bool {
    !t.without_rowid
        && has_disjunctive_conjunct(q, e, 0)
        && extract_rowid_in_or(q, t, e, r, rowid_list_limit(MAX_INDEX_IDS, Some(index))).is_some()
}
pub fn select_rowid_in_or(
    q: &Query,
    t: TableRef<'_>,
    e: ExprId,
    r: RowRange,
    cap: u64,
    index: Option<&IndexPlan>,
) -> Option<Vec<i64>> {
    if !has_disjunctive_conjunct(q, e, 0) {
        return None;
    }
    let mut ids = extract_rowid_in_or(q, t, e, r, rowid_list_limit(cap, index))?;
    if ids.len() > 1 && (index.is_some_and(|ix| ix.unique_eq) || ids.len() as u64 >= cap) {
        return None;
    }
    if q.row_order.unwrap_or(false) {
        ids.reverse()
    }
    Some(ids)
}
/// WITHOUT ROWID probes cannot deduplicate by rowid. Require one safe storage class.
pub fn sort_dedup_unique_class(
    lits: &[u8],
    aff: Affinity,
    key: IndexKey,
    vals: &mut Vec<Val>,
) -> bool {
    if vals.len() <= 1 {
        return true;
    }
    let first = vals[0];
    let text = matches!(first, Val::LitText { .. });
    if !matches!(
        first,
        Val::Int(_) | Val::Real(_) | Val::LitText { .. } | Val::LitBlob { .. }
    ) || aff == Affinity::Text && !text
        || numeric_affinity(aff) && text
        || vals
            .iter()
            .any(|v| std::mem::discriminant(v) != std::mem::discriminant(&first))
    {
        return false;
    }
    let trim = text && key.coll == Collation::RTrim;
    if text || matches!(first, Val::LitBlob { .. }) {
        vals.sort_by_key(|&v| lit_span(v));
        vals.dedup_by(|a, b| same_lit_handle(*a, *b));
        if vals.len() <= 1 {
            return true;
        }
        let mut total = 0u64;
        for &v in vals.iter() {
            total += lit_span(v).1 as u64;
            if total > MAX_SQL_BYTES {
                return false;
            }
        }
        if trim {
            for v in vals.iter_mut() {
                let (off, len) = lit_span(*v);
                let Some(s) = lits.get(off as usize..off as usize + len as usize) else {
                    return false;
                };
                *v = Val::LitText {
                    off,
                    len: rtrim_len(s) as u32,
                }
            }
        }
    }
    let coll = if trim { Collation::Binary } else { key.coll };
    let buf = Buf {
        row: b"",
        agg: b"",
        lits,
    };
    let cmp = |a, b| compare(a, Affinity::None, b, Affinity::None, coll, buf);
    vals.sort_by(|&a, &b| apply_desc(cmp(a, b).unwrap_or(Ordering::Equal), key.desc));
    vals.dedup_by(|a, b| cmp(*a, *b) == Some(Ordering::Equal));
    true
}
pub fn extract_col_in_or(
    q: &Query,
    t: TableRef<'_>,
    key: IndexKey,
    aff: Affinity,
    e: ExprId,
    lim: DisjunctiveLimit,
) -> Option<Vec<Val>> {
    if lim.max_keys == 0
        || (!t.without_rowid
            && is_rowid_col(t, key.column)
            && !q
                .sources
                .first()
                .is_some_and(|s| matches!(s.hint, IndexHint::Force(_))))
    {
        return None;
    }
    let mut best: Option<Vec<Val>> = None;
    walk_disj(
        q,
        t,
        DisjTarget::Column(key, aff),
        e,
        0,
        lim.max_keys,
        &mut |mut vals| {
            if matches!(lim.dedup, KeyDedup::UniqueLiteralClass)
                && !sort_dedup_unique_class(&q.lits, aff, key, &mut vals)
            {
                return true;
            }
            if best.as_ref().is_none_or(|p| vals.len() < p.len()) {
                best = Some(vals)
            }
            best.as_ref().is_none_or(|v| !v.is_empty())
        },
    );
    best
}
pub fn consider_disjunctive(
    q: &Query,
    t: TableRef<'_>,
    plan: IndexPlan,
    unique: bool,
    keys: &[IndexKey],
    lim: DisjunctiveLimit,
    existing: Option<IndexPlan>,
    best: &mut Option<DisjunctiveIndex>,
) {
    let Some(fe) = q.filter else { return };
    let mut strip = ExprStripSet {
        count: 0,
        ids: [0; 16],
    };
    let Some(NarrowedKeys {
        spec,
        in_slot: Some((in_slot, values)),
    }) = narrow_keys_with(q, t, keys, fe, false, Some(lim), &mut strip)
    else {
        return;
    };
    if let Some(ix) = existing
        && !matches!(ix.access, IndexAccess::All)
        && (ix.root != plan.root || spec.eq_count as u64 <= plan_ord_start(&ix.access))
    {
        return;
    }
    let score = if values.is_empty() {
        u64::MAX
    } else {
        access_score(
            &pack_access(spec),
            matches!(plan.tail, IndexTail::Clustered(_)),
            unique,
            keys.len() as u64,
        )
    };
    if best
        .as_ref()
        .is_none_or(|p| score > p.score || score == p.score && values.len() < p.values.len())
    {
        *best = Some(DisjunctiveIndex {
            plan,
            spec,
            in_slot,
            values,
            score,
        })
    }
}
pub fn select_secondary_disjunction(
    s: &Schema,
    q: &Query,
    t: TableRef<'_>,
    existing: Option<IndexPlan>,
    max_keys: u64,
) -> Result<Option<DisjunctiveIndex>, Error> {
    if t.without_rowid
        || existing.is_some_and(|ix| ix.unique_eq && !matches!(ix.access, IndexAccess::All))
        || !q.filter.is_some_and(|e| has_disjunctive_conjunct(q, e, 0))
    {
        return Ok(None);
    }
    let mut best = None;
    choose_index_with(
        s,
        q,
        t,
        Some(DisjunctiveLimit {
            max_keys,
            dedup: KeyDedup::RowidPost,
        }),
        existing,
        &mut best,
    )?;
    Ok(best)
}
pub fn param_index_has_disjunction(
    s: &Schema,
    q: &Query,
    t: TableRef<'_>,
    ix: &IndexPlan,
    fe: ExprId,
) -> bool {
    if t.without_rowid || ix.unique_eq || !has_disjunctive_conjunct(q, fe, 0) {
        return false;
    }
    let Some(keys) = plan_index_keys(s, q, ix) else {
        return false;
    };
    let mut strip = ExprStripSet {
        count: 0,
        ids: [0; 16],
    };
    narrow_keys_with(
        q,
        t,
        keys,
        fe,
        true,
        Some(DisjunctiveLimit {
            max_keys: MAX_INDEX_IDS,
            dedup: KeyDedup::RowidPost,
        }),
        &mut strip,
    )
    .is_some_and(|nk| nk.in_slot.is_some())
}
