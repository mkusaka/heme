use crate::*;

#[derive(Clone, Copy, Debug)]
pub enum SetOp {
    Start,
    UnionAll,
    Union,
    Intersect,
    Except,
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub op: SetOp,
    pub sql: Str,
    pub base: Option<u64>,
    pub after_with: bool,
}

/// Split only at depth zero. Each arm is parsed in its own scope; the final
/// ORDER BY and LIMIT apply to the combined typed rows, never to the last arm.
pub fn compound_tail(p: &mut Parser<'_>, q: &mut Query) -> Result<bool, Error> {
    let saved = p.pos;
    let saved_with = p.seen_with;
    let mut op: SetOp = SetOp::Start;
    loop {
        let start = p.peek().off;
        let arm_after_with = p.seen_with;
        let values = p.word("VALUES");
        let mut depth: u64 = 0;
        let mut scan = WithScan {
            after_open: false,
            can_open: false,
        };
        while p.pos < p.toks.len() as u64 {
            if depth == 0
                && (p.word("UNION")
                    || p.word("INTERSECT")
                    || p.word("EXCEPT")
                    || p.word("ORDER")
                    || p.word("LIMIT")
                    || p.punct(b';'))
            {
                break;
            }
            with_scan_step(&mut scan, p);
            if p.punct(b'(') {
                depth += 1;
            }
            if p.punct(b')') && depth > 0 {
                depth -= 1;
            }
            p.pos += 1;
        }
        let next = if p.word("UNION") {
            if p.word_at(1, "ALL") {
                SetOp::UnionAll
            } else {
                SetOp::Union
            }
        } else if p.word("EXCEPT") {
            SetOp::Except
        } else if p.word("INTERSECT") {
            SetOp::Intersect
        } else {
            SetOp::Start
        };
        if matches!(op, SetOp::Start) && matches!(next, SetOp::Start) {
            p.pos = saved;
            p.seen_with = saved_with;
            return Ok(false);
        }
        if q.arms.len() >= 64 {
            return Err(Error::ResourceLimit);
        }
        let sql = p.fragment(start);
        if sql.is_empty() {
            return Err(Error::Sql(start));
        }
        q.arms.push(Arm {
            op,
            sql,
            base: fragment_base(p, start),
            after_with: arm_after_with,
        });
        if matches!(next, SetOp::Start) {
            if values && (p.word("ORDER") || p.word("LIMIT")) {
                return Err(Error::Sql(p.peek().off));
            }
            break;
        }
        p.pos += if matches!(next, SetOp::UnionAll) {
            2
        } else {
            1
        };
        if !p.word("SELECT") && !p.word("VALUES") {
            return Err(Error::Sql(p.peek().off));
        }
        op = next;
    }
    let star = push_node(q, ExprKind::Star);
    q.cols.push(ProjCol {
        expr: star,
        alias: None,
        is_star: true,
        label: Str::new(),
    });
    q.projected = q.exprs.len() as u64;
    q.sources.push(Source {
        name: Str::new(),
        alias: None,
        sql: Str::new(),
        join: JoinKind::First,
        on: None,
        using_cols: Vec::new(),
        tvf_kind: TvfKind::None,
        tvf_args: Vec::new(),
        tvf_lateral: false,
        tvf_need_json: false,
        tvf_need_root: false,
        base: None,
        uses: Vec::new(),
        values: Vec::new(),
        hint: IndexHint::Auto,
        in_main: false,
        is_main_table: false,
        is_base_table: false,
        after_with: false,
        cross: false,
    });
    Ok(true)
}

pub fn set_compare(set_coll: &[Option<Collation>], a: &OutRow, b: &OutRow) -> Ordering {
    for i in 0..set_coll.len() as u64 {
        let ord = compare_owned(
            &a.vals[i as usize],
            &b.vals[i as usize],
            set_coll[i as usize].unwrap_or(Collation::Binary),
        );
        if !matches!(ord, Ordering::Equal) {
            return ord;
        }
    }
    Ordering::Equal
}

/// A stable sort that moves only indices and then swaps each row into place, as Blood's
/// `sort_by` does. The one of the standard library needs room for half of the rows.
pub fn sort_rows_by(rows: &mut [OutRow], cmp: impl Fn(&OutRow, &OutRow) -> Ordering) {
    if rows.len() > u32::MAX as usize {
        rows.sort_by(cmp);
        return;
    }
    let mut perm: Vec<u32> = (0..rows.len() as u32).collect();
    perm.sort_by(|&a, &b| cmp(&rows[a as usize], &rows[b as usize]));
    for i in 0..perm.len() {
        let mut cur = i;
        loop {
            let next = perm[cur] as usize;
            perm[cur] = cur as u32;
            if next == i {
                break;
            }
            rows.swap(cur, next);
            cur = next;
        }
    }
}

/// SQLite's set operations compare NULLs equal, without applying affinity.
/// Within each arm the first representative wins. A matching subsequent
/// UNION arm replaces it (e.g. 1 UNION 1.0). Keep this stable across sorts.
pub fn unique_rows(set_coll: &[Option<Collation>], rows: &mut Vec<OutRow>, boundary: u64) {
    for i in 0..rows.len() as u64 {
        rows[i as usize].ord = i;
    }
    sort_rows_by(rows, |a: &OutRow, b: &OutRow| {
        let cmp = set_compare(set_coll, a, b);
        if !matches!(cmp, Ordering::Equal) {
            return cmp;
        }
        if (a.ord < boundary) != (b.ord < boundary) {
            return b.ord.cmp(&a.ord);
        }
        a.ord.cmp(&b.ord)
    });
    let mut kept: u64 = 0;
    for i in 0..rows.len() as u64 {
        if kept != 0
            && matches!(
                set_compare(set_coll, &rows[(kept - 1) as usize], &rows[i as usize]),
                Ordering::Equal
            )
        {
            continue;
        }
        if i != kept {
            rows.swap(i as usize, kept as usize);
        }
        kept += 1;
    }
    rows.truncate(kept as usize);
}

pub fn combine_rows(
    left: &mut Relation,
    mut right: Relation,
    op: SetOp,
    merge_sorted: bool,
) -> Result<(), Error> {
    if right.cols.len() != left.cols.len() {
        return Err(Error::Unsupported);
    }
    for k in 0..left.cols.len() as u64 {
        if left.set_coll[k as usize].is_none()
            && k < right.set_coll.len() as u64
            && let Some(c) = right.set_coll[k as usize]
        {
            if matches!(c, Collation::Unknown) {
                return Err(Error::Unsupported);
            }
            left.set_coll[k as usize] = Some(c);
        }
        if k < left.col_kind.len() as u64 && k < right.col_kind.len() as u64 {
            // SQLite wraps a non-first multi-row VALUES arm as a derived subquery,
            // so an untyped column loses its literal category while a typed one
            // keeps its merged affinity.
            let right_aff = right.cols[k as usize].affinity;
            let right_kind = if !matches!(right.values_shape, ValuesShape::None)
                && matches!(right_aff, Affinity::None)
            {
                ColAffKind::Blob
            } else {
                right.col_kind[k as usize]
            };
            let (aff, kind) = merge_col_affinity(
                left.cols[k as usize].affinity,
                left.col_kind[k as usize],
                right_aff,
                right_kind,
            );
            left.cols[k as usize].affinity = aff;
            left.col_kind[k as usize] = kind;
        }
        // SQLite wraps a multi-row VALUES compound tail as a derived subquery:
        // a single plain VALUES run yields NONE affinity and BINARY collation;
        // an unmerged multi-row VALUES yields its first row's collation (not explicit)
        // and its merged column affinity.
        match right.values_shape {
            ValuesShape::SingleRun => {
                if k < left.in_coll.len() as u64 {
                    left.in_coll[k as usize] = Collation::Binary;
                }
                if k < left.in_explicit.len() as u64 {
                    left.in_explicit[k as usize] = false;
                }
                if k < left.in_aff.len() as u64 {
                    left.in_aff[k as usize] = Affinity::None;
                }
            }
            ValuesShape::MultiArm | ValuesShape::MultiArmTailRun => {
                if k < left.in_coll.len() as u64 {
                    left.in_coll[k as usize] = right.cols[k as usize].coll;
                }
                if k < left.in_explicit.len() as u64 {
                    left.in_explicit[k as usize] = false;
                }
                if k < left.in_aff.len() as u64 {
                    left.in_aff[k as usize] = right.cols[k as usize].affinity;
                }
            }
            ValuesShape::None => {
                if k < right.in_coll.len() as u64 {
                    left.in_coll[k as usize] = right.in_coll[k as usize];
                }
                if k < right.in_explicit.len() as u64 && k < left.in_explicit.len() as u64 {
                    left.in_explicit[k as usize] = right.in_explicit[k as usize];
                }
                if k < right.in_aff.len() as u64 && k < left.in_aff.len() as u64 {
                    left.in_aff[k as usize] = right.in_aff[k as usize];
                }
            }
        }
        if k < left.in_agg_ep.len() as u64 && k < right.in_agg_ep.len() as u64 {
            left.in_agg_ep[k as usize] = left.in_agg_ep[k as usize] || right.in_agg_ep[k as usize];
        }
    }
    charge(&mut left.retained, right.retained)?;
    // A wrapped non-first multi-row VALUES arm applies its own REAL affinity
    // before combining rows, even when the enclosing compound is not REAL.
    if !matches!(right.values_shape, ValuesShape::None) {
        apply_relation_real_affinity(&mut right);
    }
    let set_coll = &left.set_coll;
    if matches!(op, SetOp::UnionAll | SetOp::Union) {
        let boundary = left.rows.len() as u64;
        heme_rt::append_move(&mut left.rows, std::mem::take(&mut right.rows));
        if matches!(op, SetOp::UnionAll) {
            left.skipped += right.skipped;
            if merge_sorted {
                for i in 0..left.rows.len() as u64 {
                    left.rows[i as usize].ord = i;
                }
                sort_rows_by(&mut left.rows, |a: &OutRow, b: &OutRow| {
                    let cmp = set_compare(set_coll, a, b);
                    if !matches!(cmp, Ordering::Equal) {
                        return cmp;
                    }
                    a.ord.cmp(&b.ord)
                });
            }
            return Ok(());
        }
        unique_rows(set_coll, &mut left.rows, boundary);
    } else {
        unique_rows(set_coll, &mut left.rows, 0);
        unique_rows(set_coll, &mut right.rows, 0);
        let mut kept: u64 = 0;
        let mut j: u64 = 0;
        for i in 0..left.rows.len() as u64 {
            while j < right.rows.len() as u64
                && matches!(
                    set_compare(set_coll, &right.rows[j as usize], &left.rows[i as usize]),
                    Ordering::Less
                )
            {
                j += 1;
            }
            let present = j < right.rows.len() as u64
                && matches!(
                    set_compare(set_coll, &right.rows[j as usize], &left.rows[i as usize]),
                    Ordering::Equal
                );
            if present != matches!(op, SetOp::Intersect) {
                continue;
            }
            if i != kept {
                left.rows.swap(i as usize, kept as usize);
            }
            kept += 1;
        }
        left.rows.truncate(kept as usize);
    }
    left.retained = 0;
    for row in left.rows.iter() {
        left.retained += row.bytes;
    }
    Ok(())
}

#[derive(Debug)]
pub struct CompoundOrderKey {
    pub order_idx: u64,
    pub name: Str,
    pub qualifier: Option<Str>,
    pub in_main: bool,
    pub saw_truth: bool,
    pub resolved: Option<u32>,
    pub qual_span: Option<StrSpan>,
    pub field_span: Option<StrSpan>,
    pub qual_use: Option<BoundUse>,
    pub field_use: Option<BoundUse>,
}

pub fn col_rowid_source(t: TableRef<'_>, e: ExprKind) -> Option<u32> {
    match e {
        ExprKind::Rowid => Some(0),
        ExprKind::Col(ci) => {
            if is_rowid_col(t, ci) {
                return Some(if (ci as u64) < t.cols.len() as u64 {
                    t.cols[ci as usize].source
                } else {
                    0
                });
            }
            if t.root == 0 && (ci as u64) < t.cols.len() as u64 {
                let c = &t.cols[ci as usize];
                if matches!(c.visibility, Visibility::Rowid) || c.integer_pk {
                    return Some(c.source);
                }
            }
            None
        }
        _ => None,
    }
}

pub fn same_bound_col(t: TableRef<'_>, a: ExprKind, b: ExprKind) -> bool {
    if let Some(sa) = col_rowid_source(t, a)
        && let Some(sb) = col_rowid_source(t, b)
    {
        return sa == sb;
    }
    match a {
        ExprKind::Col(ci) => match b {
            ExprKind::Col(cj) => ci == cj,
            _ => false,
        },
        _ => false,
    }
}

/// Match unresolved compound ORDER BY name terms against one bound arm.
/// Within each arm, bare names match an explicit AS alias (excluding synthetic
/// single-row `VALUES` names, which SQLite lowers without aliases) before
/// resolving against the arm's FROM scope; ambiguous or missing names remain
/// unresolved so subsequent arms (left-to-right) may still match them.
pub fn match_compound_order(
    q: &Query,
    schema: &Schema,
    t: TableRef<'_>,
    wrapped_values: bool,
    keys: &mut Vec<CompoundOrderKey>,
) -> Result<(), Error> {
    for key in keys.iter_mut() {
        if key.resolved.is_some() {
            continue;
        }
        let name = &key.name;
        let in_main = key.in_main;
        if key.qualifier.is_none() && !in_main && is_truth_name(name) {
            let want = name_eq(name, "true");
            for k in 0..q.cols.len() as u64 {
                if let ExprKind::Truth(tv) = q.exprs[q.cols[k as usize].expr.raw as usize].kind
                    && tv == want
                {
                    key.saw_truth = true;
                    break;
                }
            }
        }
        if key.qualifier.is_none() && !in_main && q.value_rows.len() != 1 {
            let mut hit: Option<u32> = None;
            for k in 0..q.cols.len() as u64 {
                if let Some(alias) = &q.cols[k as usize].alias
                    && name_eq(alias, name)
                {
                    hit = Some(k as u32);
                    break;
                }
            }
            if hit.is_some() {
                if key.saw_truth {
                    return Err(Error::Unsupported);
                }
                key.resolved = hit;
                continue;
            }
        }
        let trig_qual = is_trigger_qual_str(q, &key.qualifier, in_main);
        let mut ambiguous = false;
        let resolved = match resolve_column_mode(q, t, name, &key.qualifier, in_main, !trig_qual) {
            Ok(v) => v,
            Err(Error::Ambiguous) => {
                ambiguous = true;
                None
            }
            Err(e) => return Err(e),
        };
        if ambiguous {
            continue;
        }
        let mut matched: Option<u32> = None;
        if let Some(target) = resolved {
            for k in 0..q.cols.len() as u64 {
                if same_bound_col(
                    t,
                    target,
                    q.exprs[q.cols[k as usize].expr.raw as usize].kind,
                ) {
                    matched = Some(k as u32);
                    break;
                }
            }
        } else if trig_qual
            && !wrapped_values
            && let Some(want_slot) = outer_trigger_col_slot(q, &key.qualifier, name)
        {
            for k in 0..q.cols.len() as u64 {
                let pn = q.exprs[q.cols[k as usize].expr.raw as usize];
                if pn.from_outer
                    && pn.outer_col != NO_TRIGGER_OUTER_COL
                    && pn.outer_col == want_slot
                {
                    matched = Some(k as u32);
                    break;
                }
            }
            if matched.is_none() && q.value_rows.len() > 1 {
                for ri in 1..q.value_rows.len() as u64 {
                    let vr = &q.value_rows[ri as usize];
                    let n: u64 = if vr.len() < q.cols.len() {
                        vr.len() as u64
                    } else {
                        q.cols.len() as u64
                    };
                    for k in 0..n {
                        let pn = q.exprs[vr[k as usize].raw as usize];
                        if pn.from_outer
                            && pn.outer_col != NO_TRIGGER_OUTER_COL
                            && pn.outer_col == want_slot
                        {
                            matched = Some(k as u32);
                            break;
                        }
                    }
                    if matched.is_some() {
                        break;
                    }
                }
            }
        }
        let Some(col_idx) = matched else {
            continue;
        };
        if key.saw_truth {
            return Err(Error::Unsupported);
        }
        key.resolved = Some(col_idx);
        if let Some(target) = resolved
            && (key.qual_span.is_some() || key.field_span.is_some())
        {
            let (ok, src, col) = match target {
                ExprKind::Col(slot) => (
                    true,
                    t.cols[slot as usize].source,
                    if matches!(t.cols[slot as usize].visibility, Visibility::Rowid) {
                        None
                    } else {
                        Some(slot)
                    },
                ),
                ExprKind::Rowid => (true, 0, None),
                _ => (false, 0, None),
            };
            if ok {
                if let Some(qs) = key.qual_span {
                    key.qual_use = bound_site_use(q, schema, t, src, None, true, qs)?;
                }
                if let Some(fs) = key.field_span
                    && col.is_some()
                {
                    key.field_use = bound_site_use(q, schema, t, src, col, false, fs)?;
                }
            }
        }
    }
    Ok(())
}

pub fn compound_order_keys(q: &Query) -> Vec<CompoundOrderKey> {
    let mut keys: Vec<CompoundOrderKey> = Vec::new();
    for i in 0..q.order.len() as u64 {
        let o = q.order[i as usize];
        if o.is_ord {
            continue;
        }
        let node = q.exprs[o.expr.raw as usize];
        let ExprKind::Name(span) = node.kind else {
            continue;
        };
        let name = span_str(&q.lits, span).to_text();
        let qualifier = match node.qualifier {
            Some(qs) => Some(span_str(&q.lits, qs).to_text()),
            None => None,
        };
        let mut qual_span: Option<StrSpan> = None;
        let mut field_span: Option<StrSpan> = None;
        if !q.sites.is_empty() {
            for &site in q.sites.iter() {
                match site.role {
                    TokenRole::Qualifier(id) => {
                        if id == o.expr {
                            qual_span = Some(site.span);
                        }
                    }
                    TokenRole::Field(id) => {
                        if id == o.expr {
                            field_span = Some(site.span);
                        }
                    }
                    _ => {}
                }
            }
        }
        keys.push(CompoundOrderKey {
            order_idx: i,
            name,
            qualifier,
            in_main: node.in_main,
            resolved: None,
            qual_span,
            field_span,
            saw_truth: false,
            qual_use: None,
            field_use: None,
        });
    }
    keys
}

pub fn run_compound_arm(
    p: &mut Pager,
    outer: &mut Option<OuterScope>,
    outer_extra: &mut Vec<OuterScope>,
    child: &mut Query,
    schema: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    exists_only: bool,
    rows: &mut Relation,
) -> Result<Outcome, Error> {
    let mut sink = Output::memory();
    let mode = Run {
        destination: Destination::Typed,
        depth,
        exists_only,
        header: false,
        pull: false,
        trusted_indexes: false,
        key_proj: KeyProj::None,
        pushed: PushedRef::Absent,
    };
    if outer.is_none() {
        return run_query(p, child, schema, env, mode, rows, &mut sink);
    }
    let qo = outer.take();
    let qoe = std::mem::take(outer_extra);
    let saved_o = std::mem::replace(&mut env.outer, qo);
    let saved_oe = std::mem::replace(&mut env.outer_extra, qoe);
    let arm_res = run_query(p, child, schema, env, mode, rows, &mut sink);
    *outer = std::mem::replace(&mut env.outer, saved_o);
    *outer_extra = std::mem::replace(&mut env.outer_extra, saved_oe);
    arm_res
}

pub fn compound_source(
    p: &mut Pager,
    q: &mut Query,
    schema: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    exists_only: bool,
    pushed: PushedRef<'_>,
) -> Result<u64, Error> {
    let mut result = relation();
    let mut keys = if !q.order.is_empty() {
        compound_order_keys(q)
    } else {
        Vec::new()
    };
    let mut pending = keys.len() as u64;
    let saved_desc = env.describe_only;
    let saved_orefs = env.outer_refs.len() as u64;
    let saved_nvm = env.no_values_merge;
    let result: Result<_, Error> = (|| {
        let unordered = q.order.is_empty()
            || (exists_only && q.offset == 0 && q.limit == Some(1) && !compound_wraps_order(q));
        let cap = if q.limit == Some(0) {
            env.describe_only = true;
            Some(0)
        } else if unordered && let Some(n) = q.limit {
            Some(if n > u64::MAX - q.offset {
                u64::MAX
            } else {
                q.offset + n
            })
        } else {
            None
        };
        let n_arms = q.arms.len() as u64;
        // SQLite rewrites trailing UNIONs into UNION ALL under an unordered LIMIT 1
        // without OFFSET when LIMIT is omitted or an integer literal 1 (bare only
        // after single-row subquery clamping), stopping at UNION ALL, so it fires
        // only for `UNION ALL* UNION*` when `allow_one`.
        let mut all_ua = true;
        let mut can_one = true;
        let mut saw_union = false;
        for j in 1..n_arms {
            match q.arms[j as usize].op {
                SetOp::UnionAll => {
                    if saw_union {
                        can_one = false;
                    }
                }
                SetOp::Union => {
                    all_ua = false;
                    saw_union = true;
                }
                _ => {
                    all_ua = false;
                    can_one = false;
                    break;
                }
            }
        }
        if cap == Some(1) && !all_ua && can_one && q.union_one == UnionOne::Unsupported {
            return Err(Error::Unsupported);
        }
        let allow_one = matches!(q.union_one, UnionOne::Bare | UnionOne::Signed);
        let short_one = cap == Some(1) && can_one && allow_one;
        let defer_combine = !all_ua && !short_one;
        let mut arm_rels: Vec<Relation> = Vec::new();
        let mut merged_sort = false;
        let mut any_multi_values = false;
        let mut any_arm_coll = false;
        for &ok in q.order.iter() {
            if let Some(c) = q.exprs[ok.expr.raw as usize].collate
                && !matches!(c, Collation::Binary)
            {
                any_arm_coll = true;
            }
        }
        let can_plan = all_ua
            && !env.describe_only
            && !matches!(env.pass, ReadPass::Describe(_))
            && !env.tracking;
        let push_arms = if can_plan {
            match pushed {
                PushedRef::Derived(items) => {
                    plan_compound_pushdown(p, q, schema, env, depth, items, &[])
                }
                PushedRef::View(items, cols) => {
                    plan_compound_pushdown(p, q, schema, env, depth, items, cols)
                }
                PushedRef::Absent => Vec::new(),
            }
        } else {
            Vec::new()
        };
        for ai in 0..n_arms {
            let arm = &q.arms[ai as usize];
            if arm.after_with {
                env.no_values_merge = true;
            }
            let mut child = child_query(env, &arm.sql, arm.base)?;
            if q.derived && ai == 0 {
                child.derived = true;
            }
            if !push_arms.is_empty() && !env.describe_only {
                match pushed {
                    PushedRef::Derived(items) | PushedRef::View(items, _) => {
                        apply_compound_arm_pushdown(&mut child, schema, env, &push_arms, items, ai)
                    }
                    PushedRef::Absent => {}
                }
            }
            let mut outer_charge: u64 = 0;
            let result: Result<_, Error> = (|| {
                let (co, ce, ob) = if q.outer.is_some() {
                    charge_clone_outer_pair(&mut env.retained, &q.outer, &q.outer_extra, depth)?
                } else {
                    charge_clone_outer_pair(&mut env.retained, &env.outer, &env.outer_extra, depth)?
                };
                child.outer = co;
                child.outer_extra = ce;
                outer_charge = ob;
                let arm_exists =
                    exists_only && (all_ua || short_one) && (q.offset == 0 || !child.distinct);
                let arm_desc = env.describe_only;
                let seen_total: u64 = result.rows.len() as u64 + result.skipped;
                if !arm_desc
                    && all_ua
                    && q.order.is_empty()
                    && !q.distinct
                    && seen_total < q.offset
                    && child.order.is_empty()
                    && !child.distinct
                    && child.offset == 0
                    && child.agg_args.is_empty()
                    && !has_win(&child)
                    && child.group_by.is_empty()
                    && (ai == 0 || child.value_rows.len() <= 1)
                {
                    child.skip_proj = q.offset - seen_total;
                }
                if !arm_desc
                    && let Some(need) = cap
                    && (all_ua || (need == 1 && can_one && allow_one))
                {
                    if ai > 0 && seen_total >= need {
                        env.describe_only = true;
                    } else if child.offset == 0 {
                        let rem: u64 = if ai == 0 {
                            need
                        } else if need > seen_total {
                            need - seen_total
                        } else {
                            0
                        };
                        match child.limit {
                            None => {
                                child.limit = Some(rem);
                            }
                            Some(cl) => {
                                if cl > rem {
                                    child.limit = Some(rem);
                                }
                            }
                        }
                    }
                }
                let mut rows = relation();
                if pending > 0 {
                    rows.order_keys = std::mem::take(&mut keys);
                    rows.order_wrapped_values = ai > 0 && child.value_rows.len() > 1;
                }
                let arm_out = run_compound_arm(
                    p,
                    &mut q.outer,
                    &mut q.outer_extra,
                    &mut child,
                    schema,
                    env,
                    depth,
                    arm_exists,
                    &mut rows,
                )?;
                child.outer = None;
                child.outer_extra = Vec::new();
                env.retained -= outer_charge;
                outer_charge = 0;
                if !saved_desc {
                    truncate_outer_refs(env, saved_orefs);
                }
                if arm_out.used_outer {
                    q.uses_outer = true;
                    if child.min_non_trig_depth < q.min_non_trig_depth {
                        q.min_non_trig_depth = child.min_non_trig_depth;
                    }
                    if child.min_outer_depth < q.min_outer_depth {
                        q.min_outer_depth = child.min_outer_depth;
                    }
                }
                if pending > 0 {
                    keys = std::mem::take(&mut rows.order_keys);
                    pending = 0;
                    for key in keys.iter() {
                        if key.resolved.is_none() {
                            pending += 1;
                        }
                    }
                }
                if defer_combine || !q.order.is_empty() {
                    for &has_ep in rows.in_agg_ep.iter() {
                        if has_ep {
                            return Err(Error::Unsupported);
                        }
                    }
                }
                if rows.is_multi_values {
                    any_multi_values = true;
                }
                if rows.values_later_coll {
                    any_arm_coll = true;
                } else if !any_arm_coll {
                    for &sc in rows.set_coll.iter() {
                        if let Some(c) = sc
                            && !matches!(c, Collation::Binary)
                        {
                            any_arm_coll = true;
                            break;
                        }
                    }
                }
                if (defer_combine || !q.order.is_empty()) && any_multi_values && any_arm_coll {
                    return Err(Error::Unsupported);
                }
                if defer_combine {
                    if !arm_rels.is_empty() && rows.cols.len() != arm_rels[0].cols.len() {
                        return Err(Error::Unsupported);
                    }
                    arm_rels.push(rows);
                } else if matches!(arm.op, SetOp::Start) {
                    result = rows;
                } else {
                    combine_rows(&mut result, rows, arm.op, merged_sort)?;
                    if matches!(arm.op, SetOp::Union | SetOp::Intersect | SetOp::Except)
                        && !short_one
                    {
                        merged_sort = true;
                    }
                }
                Ok(ControlFlow::<()>::Continue(()))
            })();
            env.retained -= outer_charge;
            if result?.is_break() {
                break;
            }
        }
        if defer_combine && !arm_rels.is_empty() {
            result = std::mem::replace(&mut arm_rels[0], relation());
            // Resolve each column's first non-default set collation across all arms
            // before running any UNION/INTERSECT/EXCEPT so trailing arms govern the prefix.
            for k in 0..result.set_coll.len() as u64 {
                if result.set_coll[k as usize].is_some() {
                    continue;
                }
                for ai in 1..arm_rels.len() as u64 {
                    if k < arm_rels[ai as usize].set_coll.len() as u64
                        && let Some(c) = arm_rels[ai as usize].set_coll[k as usize]
                    {
                        if matches!(c, Collation::Unknown) {
                            return Err(Error::Unsupported);
                        }
                        result.set_coll[k as usize] = Some(c);
                        break;
                    }
                }
            }
            for ai in 1..arm_rels.len() as u64 {
                let op = q.arms[ai as usize].op;
                let rhs = std::mem::replace(&mut arm_rels[ai as usize], relation());
                combine_rows(&mut result, rhs, op, merged_sort)?;
                if matches!(op, SetOp::Union | SetOp::Intersect | SetOp::Except) {
                    merged_sort = true;
                }
            }
        }
        for key in keys.iter() {
            let Some(col_idx) = key.resolved else {
                return Err(Error::NotFound);
            };
            if env.tracking {
                if let Some(u) = key.qual_use {
                    env.resolved.push(u);
                }
                if let Some(u) = key.field_use {
                    env.resolved.push(u);
                }
            }
            let e = q.order[key.order_idx as usize].expr;
            q.exprs[e.raw as usize].kind = ExprKind::Col(col_idx);
            q.exprs[e.raw as usize].qualifier = None;
            q.exprs[e.raw as usize].in_main = false;
        }
        if result.skipped > 0 {
            q.offset = if q.offset > result.skipped {
                q.offset - result.skipped
            } else {
                0
            };
            result.skipped = 0;
        }
        store_table(env, result)
    })();
    {
        env.describe_only = saved_desc;
        if !saved_desc {
            truncate_outer_refs(env, saved_orefs);
        }
        env.no_values_merge = saved_nvm;
    }
    result
}
