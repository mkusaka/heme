use crate::*;
use std::collections::BTreeMap;

pub fn parent_has_fts_col(parent: &Query, name: &str, s: &Schema, env: &Scope<'_>) -> bool {
    for psrc in parent.sources.iter() {
        if !psrc.sql.is_empty()
            || !matches!(psrc.tvf_kind, TvfKind::None)
            || (!psrc.in_main && lookup_cte(env, &psrc.name).is_some())
        {
            continue;
        }
        for ft in s.fts.iter() {
            if name_eq(&ft.name, &psrc.name) {
                for fc in ft.cols.iter() {
                    if name_eq(fc, name) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Checks whether `child` may reference an enclosing `true`/`false` column or alias.
/// Derived, CTE, and view sources rename `true`/`false` to `columnN` in `relation_names`,
/// so only base tables, FTS5 tables, and projection aliases can expose them (zero speculative binds).
pub fn child_has_outer_truth_ref(
    parent: &Query,
    probe: ExprId,
    child: &Query,
    s: &Schema,
    env: &mut Scope<'_>,
) -> Result<bool, Error> {
    let has_alias_scope = probe.raw as u64 >= parent.projected
        && !parent.exprs[probe.raw as usize].no_alias
        && !parent.cols.is_empty();
    if parent.sources.is_empty() && !has_alias_scope {
        return Ok(false);
    }
    let simple_single = child.sources.len() <= 1
        && child.arms.is_empty()
        && child.ctes.is_empty()
        && child.value_rows.is_empty();
    let has_derived = child.sources.len() == 1 && !child.sources[0].sql.is_empty();
    let has_tvf = child.sources.len() == 1 && !matches!(child.sources[0].tvf_kind, TvfKind::None);
    let has_cte_src = child.sources.len() == 1
        && !child.sources[0].in_main
        && child.sources[0].sql.is_empty()
        && !has_tvf
        && lookup_cte(env, &child.sources[0].name).is_some();
    if simple_single && !has_derived && !has_cte_src && !has_tvf && child.subqueries.is_empty() {
        return Ok(false);
    }
    let p_true = parent_has_column(parent, "true", s, env)
        || parent_has_fts_col(parent, "true", s, env)
        || parent_has_alias(parent, probe, "true");
    let p_false = parent_has_column(parent, "false", s, env)
        || parent_has_fts_col(parent, "false", s, env)
        || parent_has_alias(parent, probe, "false");
    let mask = if p_true && p_false {
        OuterTruthCols::Both
    } else if p_true {
        OuterTruthCols::TrueOnly
    } else if p_false {
        OuterTruthCols::FalseOnly
    } else {
        return Ok(false);
    };
    let mut seen_ctes = vec![0; env.bindings.len()];
    query_uses_outer_truth(
        child,
        s,
        env,
        &[],
        mask,
        0,
        simple_single && !has_tvf,
        &mut seen_ctes,
    )
}

/// Report `true` when `child` contains a reference that cannot resolve in either
/// `child` or `parent`, so `NotFound` is not masked as `Unsupported`.
pub fn child_has_bad_ref(parent: &Query, child: &Query, s: &Schema, env: &Scope<'_>) -> bool {
    for i in 0..child.exprs.len() as u64 {
        let node = child.exprs[i as usize];
        let ExprKind::Name(span) = node.kind else {
            continue;
        };
        let name = span_str(&child.lits, span);
        if let Some(qs) = node.qualifier {
            let qname = span_str(&child.lits, qs);
            let in_child = 'find_1: {
                for cs in child.sources.iter() {
                    if qualifier_matches(cs, &qname) {
                        break 'find_1 true;
                    }
                }
                false
            };
            if in_child {
                continue;
            }
            let matched_parent = 'find_2: {
                for ps in parent.sources.iter() {
                    if !qualifier_matches(ps, &qname) {
                        continue;
                    }
                    if is_base_table_source(ps, env)
                        && let Some(pi) = s.table_index(&ps.name)
                        && !table_has_col_or_rowid(&s.tables[pi as usize], &name)
                    {
                        continue;
                    }
                    break 'find_2 true;
                }
                false
            };
            if !matched_parent && !env_outer_has_qual(env, &qname, &name, node.in_main) {
                return true;
            }
        } else if child.sources.is_empty() && child.arms.is_empty() {
            if i >= child.projected
                && !node.no_alias
                && !node.in_main
                && find_select_alias(&child.cols, &name).is_some()
            {
                continue;
            }
            if parent_has_column(parent, &name, s, env) || env_outer_has_unqual(env, &name) {
                continue;
            }
            let in_parent_tvf = 'find_3: {
                for ps in parent.sources.iter() {
                    if !matches!(ps.tvf_kind, TvfKind::None) && j_tvf_has_col(&name) {
                        break 'find_3 true;
                    }
                }
                false
            };
            if in_parent_tvf {
                continue;
            }
            if !node.in_main && (node.hint & EXPR_HINT_QUOTED) == 0 && is_truth_name(&name) {
                continue;
            }
            return true;
        }
    }
    false
}

pub fn lift_projection(
    p: &mut Pager,
    q: &mut Query,
    probe: ExprId,
    child: &mut Query,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
) -> Result<bool, Error> {
    if sub_is_row(q, probe) {
        if has_unqualified_outer_ref(p, q, probe, child, s, env, depth, &None)? {
            return Err(Error::Unsupported);
        }
        return Ok(false);
    }
    let has_alias_scope = probe.raw as u64 >= q.projected
        && !q.exprs[probe.raw as usize].no_alias
        && !q.cols.is_empty();
    if (q.sources.is_empty() && !has_alias_scope)
        || child.cols.len() != 1
        || child.sources.len() > 1
        || !child.arms.is_empty()
        || !child.value_rows.is_empty()
        || !child.order.is_empty()
        || !child.group_by.is_empty()
        || child.having.is_some()
        || !child.agg_args.is_empty()
        || has_win_syntax(child)
        || !child.ctes.is_empty()
    {
        if has_unqualified_outer_ref(p, q, probe, child, s, env, depth, &None)? {
            return Err(Error::Unsupported);
        }
        return Ok(false);
    }
    let e = child.cols[0].expr;
    let node = child.exprs[e.raw as usize];
    let ExprKind::Name(span) = node.kind else {
        if has_unqualified_outer_ref(p, q, probe, child, s, env, depth, &None)? {
            return Err(Error::Unsupported);
        }
        return Ok(false);
    };
    if node.collate.is_some() {
        if has_unqualified_outer_ref(p, q, probe, child, s, env, depth, &None)? {
            return Err(Error::Unsupported);
        }
        return Ok(false);
    }
    let name = span_str(&child.lits, span);
    let in_parent_unq = parent_has_column(q, &name, s, env) || parent_has_alias(q, probe, &name);
    let unquoted_truth = node.qualifier.is_none()
        && !node.in_main
        && (node.hint & EXPR_HINT_QUOTED) == 0
        && is_truth_name(&name);
    if child.sources.len() == 1 {
        let saved_main = child.sources[0].is_main_table;
        let Some((table_idx, derived_cols, dm)) =
            inspect_single_source(p, s, env, &child.sources[0], depth)
        else {
            return Ok(false);
        };
        child.sources[0].is_main_table = dm;
        let is_local = resolve_single_source_col(
            child,
            s,
            table_idx,
            &derived_cols,
            &name,
            node.qualifier,
            node.in_main,
        )?;
        let qual_local =
            node.qualifier.is_some() && in_scope(child, 0, node.qualifier, node.in_main);
        child.sources[0].is_main_table = saved_main;
        let is_truth_lit = !is_local && unquoted_truth && !in_parent_unq;
        if is_local || is_truth_lit {
            if has_unqualified_outer_ref(p, q, probe, child, s, env, depth, &None)? {
                return Err(Error::Unsupported);
            }
            return Ok(false);
        }
        if qual_local {
            if has_unqualified_outer_ref(p, q, probe, child, s, env, depth, &None)? {
                return Err(Error::Unsupported);
            }
            return Ok(false);
        }
    } else if unquoted_truth && !in_parent_unq {
        if has_unqualified_outer_ref(p, q, probe, child, s, env, depth, &None)? {
            return Err(Error::Unsupported);
        }
        return Ok(false);
    }
    let has_lifted_alias = child.cols[0].alias.is_some();
    let lifted_alias = match &child.cols[0].alias {
        Some(al) => Some(al.to_text()),
        None => None,
    };
    if let Some(qs) = node.qualifier
        && !node.in_main
    {
        let qn = span_str(&child.lits, qs);
        let is_trig_hit = if let Some(o) = &env.outer
            && o.require_qualifier
            && outer_qual_matches(o, &qn)
            && outer_has_name(o, &name)
        {
            true
        } else {
            'find_4: {
                for o in env.outer_extra.iter() {
                    if o.require_qualifier && outer_qual_matches(o, &qn) && outer_has_name(o, &name)
                    {
                        break 'find_4 true;
                    }
                }
                false
            }
        };
        if is_trig_hit {
            let shadowed = 'find_5: {
                for psrc in q.sources.iter() {
                    if qualifier_matches(psrc, &qn) {
                        break 'find_5 true;
                    }
                }
                false
            };
            if shadowed {
                if has_unqualified_outer_ref(p, q, probe, child, s, env, depth, &None)? {
                    return Err(Error::Unsupported);
                }
                return Ok(false);
            }
        }
    }
    let saved_probe = q.exprs[probe.raw as usize];
    let saved_e = child.exprs[e.raw as usize];
    let saved_sites = q.sites.len() as u64;
    let saved_lits = q.lits.len() as u64;
    let col = intern(q, &name);
    q.exprs[probe.raw as usize].kind = ExprKind::Name(col);
    q.exprs[probe.raw as usize].in_main = node.in_main;
    q.exprs[probe.raw as usize].hint = node.hint & EXPR_HINT_QUOTED;
    lift_sites(q, probe, child, e);
    if let Some(src) = node.qualifier {
        let qualifier = intern(q, &span_str(&child.lits, src));
        q.exprs[probe.raw as usize].qualifier = Some(qualifier);
    }
    child.exprs[e.raw as usize].kind = ExprKind::Lit(Val::Int(1));
    child.exprs[e.raw as usize].qualifier = None;
    if references_outer(q, child) {
        q.exprs[probe.raw as usize] = saved_probe;
        child.exprs[e.raw as usize] = saved_e;
        q.sites.truncate(saved_sites as usize);
        q.lits.truncate(saved_lits as usize);
        return Ok(false);
    }
    let valid_ref = match node.qualifier {
        Some(qs) => {
            let qname = span_str(&child.lits, qs);
            let ok = 'find_6: {
                for psrc in q.sources.iter() {
                    if qualifier_matches(psrc, &qname) {
                        break 'find_6 true;
                    }
                }
                false
            };
            ok || env_outer_has_qual(env, &qname, &name, node.in_main)
        }
        None => true,
    };
    if valid_ref
        && (has_unqualified_outer_ref(p, q, probe, child, s, env, depth, &lifted_alias)?
            || (has_lifted_alias && !child.subqueries.is_empty()))
    {
        return Err(Error::Unsupported);
    }
    Ok(true)
}

pub fn outer_result(kind: SubqueryKind, probe: ExprId, present: bool) -> ExprKind {
    match kind {
        SubqueryKind::Exists => ExprKind::Lit(truth_int(present)),
        SubqueryKind::ScalarValue => {
            if present {
                ExprKind::Alias(probe)
            } else {
                ExprKind::Lit(Val::Null)
            }
        }
        SubqueryKind::Membership(e, negated) => {
            if !present {
                return ExprKind::Lit(truth_int(negated));
            }
            let op: u8 = if negated { CMP_NE } else { CMP_EQ };
            ExprKind::Bin(ExprBin {
                lhs: e,
                rhs: probe,
                op,
            })
        }
    }
}

/// Number of `Query.args` slots starting at `set.probe_first` referenced by `kind`.
pub fn row_test_args(set: &Membership, kind: TestKind) -> u64 {
    let w = set.width as u64;
    match kind {
        TestKind::RowListCmp(_) => w * 2,
        TestKind::RowListBetween(_) => w * 3,
        TestKind::RowListIn(_, rows) => w * (1 + rows as u64),
        TestKind::RowCase(arms) => w + arms as u64 * (w + 1) + 1,
        TestKind::RowSubCmp(_, _) | TestKind::RowSubIn(_) | TestKind::RowScalar(_, _, _) => w,
        TestKind::RowSubBetween(_) => w * 2,
        TestKind::RowSubCase(arms) => arms as u64 * (w + 1) + 1,
        TestKind::DeferredErr(_) => set.deferred_args as u64,
        _ => 0,
    }
}

/// Return `(base, count, visit_probe)` when `x`'s set slot and `q.args` slice are in bounds.
/// Sets `visit_probe = false` when `x.probe` duplicates `q.args[base]` (avoiding 2^N walks on nested rows).
pub fn set_test_children(q: &Query, x: SetTest) -> Option<(u64, u64, bool)> {
    if x.id as u64 >= q.sets.len() as u64 {
        return None;
    }
    let set = &q.sets[x.id as usize];
    let n = row_test_args(set, x.kind);
    let base = set.probe_first as u64;
    if !expr_args_in_bounds(q.args.len() as u64, base, n) {
        return None;
    }
    Some((
        base,
        n,
        !(n > 0 && q.args[base as usize].raw == x.probe.raw),
    ))
}

pub fn apply_expr_collate(f: &mut ExprFacts, c: ExprCollate) {
    match c {
        ExprCollate::None => {}
        ExprCollate::Unspecified => {
            f.explicit = None;
            f.ep_collate = true;
        }
        ExprCollate::Seq(seq) => {
            f.explicit = Some(seq);
            f.ep_collate = true;
        }
    }
}

pub fn fact_explicit_coll(f: ExprFacts) -> ExprCollate {
    if !f.ep_collate {
        return ExprCollate::None;
    }
    match f.explicit {
        Some(c) => ExprCollate::Seq(c),
        None => ExprCollate::Unspecified,
    }
}

pub fn tuple_explicit_coll(
    facts: &[ExprFacts],
    args: &[ExprId],
    start: u64,
    w: u64,
) -> ExprCollate {
    for j in 0..w {
        if facts[args[(start + j) as usize].raw as usize].ep_collate {
            let f0 = facts[args[start as usize].raw as usize];
            if let Some(c) = f0.explicit {
                return ExprCollate::Seq(c);
            }
            if let Some(c) = f0.declared {
                return ExprCollate::Seq(c);
            }
            return ExprCollate::Unspecified;
        }
    }
    ExprCollate::None
}

/// SQLite's `sqlite3ExprCollSeq` for row-value expressions: a tuple carries
/// `EP_Collate` whenever any element has `EP_Collate`, stopping the left-to-right
/// scan and yielding element 0's collation (or `Unspecified` when element 0 has none,
/// so compound set operations can still inherit a later arm's collation).
pub fn row_test_explicit_coll(
    facts: &[ExprFacts],
    args: &[ExprId],
    kind: TestKind,
    base: u64,
    w: u64,
    n: u64,
) -> ExprCollate {
    if w == 0 {
        return ExprCollate::None;
    }
    match kind {
        TestKind::RowListCmp(_) => {
            let c = tuple_explicit_coll(facts, args, base, w);
            if !matches!(c, ExprCollate::None) {
                c
            } else {
                tuple_explicit_coll(facts, args, base + w, w)
            }
        }
        TestKind::RowListBetween(_) => {
            let c1 = tuple_explicit_coll(facts, args, base, w);
            if !matches!(c1, ExprCollate::None) {
                return c1;
            }
            let c2 = tuple_explicit_coll(facts, args, base + w, w);
            if !matches!(c2, ExprCollate::None) {
                c2
            } else {
                tuple_explicit_coll(facts, args, base + w * 2, w)
            }
        }
        TestKind::RowSubBetween(_) => {
            let c = tuple_explicit_coll(facts, args, base, w);
            if !matches!(c, ExprCollate::None) {
                c
            } else {
                tuple_explicit_coll(facts, args, base + w, w)
            }
        }
        TestKind::RowListIn(_, rows) => {
            if rows > 0 {
                tuple_explicit_coll(facts, args, base, w)
            } else {
                ExprCollate::None
            }
        }
        TestKind::RowSubCmp(_, _) | TestKind::RowSubIn(_) | TestKind::RowScalar(_, _, _) => {
            tuple_explicit_coll(facts, args, base, w)
        }
        TestKind::RowCase(arms) => {
            let c0 = tuple_explicit_coll(facts, args, base, w);
            if !matches!(c0, ExprCollate::None) {
                return c0;
            }
            for r in 0..arms as u64 {
                let wb: u64 = base + w + r * (w + 1);
                let cw = tuple_explicit_coll(facts, args, wb, w);
                if !matches!(cw, ExprCollate::None) {
                    return cw;
                }
                let ct = fact_explicit_coll(facts[args[(wb + w) as usize].raw as usize]);
                if !matches!(ct, ExprCollate::None) {
                    return ct;
                }
            }
            fact_explicit_coll(facts[args[(base + n - 1) as usize].raw as usize])
        }
        TestKind::RowSubCase(arms) => {
            for r in 0..arms as u64 {
                let wb: u64 = base + r * (w + 1);
                let cw = tuple_explicit_coll(facts, args, wb, w);
                if !matches!(cw, ExprCollate::None) {
                    return cw;
                }
                let ct = fact_explicit_coll(facts[args[(wb + w) as usize].raw as usize]);
                if !matches!(ct, ExprCollate::None) {
                    return ct;
                }
            }
            fact_explicit_coll(facts[args[(base + n - 1) as usize].raw as usize])
        }
        _ => ExprCollate::None,
    }
}

pub fn row_test_is_pair(kind: TestKind) -> bool {
    matches!(kind, TestKind::RowHold | TestKind::DeferredErr(_))
}

pub fn empty_row_membership(probe_first: u32, width: u32) -> Membership {
    Membership {
        keys: Vec::new(),
        payload: Vec::new(),
        index: SecureMap::with_key(default_hash_key()),
        aff: Affinity::None,
        coll: Collation::Binary,
        inner_first: false,
        width,
        probe_first,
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
        cols_aff: Vec::new(),
        cols_coll: Vec::new(),
        cols_explicit: Vec::new(),
        compound_rhs: false,
        between_mode: BetweenMode::Value,
        null_rows: Vec::new(),
        hash_key: default_hash_key(),
    }
}

pub fn push_row_test(
    q: &mut Query,
    probe: ExprId,
    probe_first: u32,
    width: u32,
    kind: TestKind,
) -> ExprId {
    let id = q.sets.len() as u64 as u32;
    q.sets.push(empty_row_membership(probe_first, width));
    push_node(q, ExprKind::SetTest(SetTest { probe, id, kind }))
}

/// `push_subquery` is the sole producer of `q.subqueries` and allocates each
/// `probe` and `target` from `q.exprs` during parsing (before execution-time
/// guard truncation), so both `probe.raw` and `target.raw` are strictly increasing.
pub fn find_sub_by_probe(q: &Query, probe: ExprId) -> Option<u64> {
    if q.subqueries.is_empty() {
        return None;
    }
    q.subqueries
        .binary_search_by_key(&probe.raw, |s| s.probe.raw)
        .ok()
        .map(|i| i as u64)
}

/// Binary-searches `q.subqueries` by strictly increasing `target.raw` (see `find_sub_by_probe`).
pub fn find_sub_by_target(q: &Query, target: ExprId) -> Option<u64> {
    if q.subqueries.is_empty() {
        return None;
    }
    q.subqueries
        .binary_search_by_key(&target.raw, |s| s.target.raw)
        .ok()
        .map(|i| i as u64)
}

pub fn sub_is_row(q: &Query, probe: ExprId) -> bool {
    if let Some(i) = find_sub_by_probe(q, probe) {
        let sub = &q.subqueries[i as usize];
        return sub.row_count >= 2 || sub.row_pair != 0;
    }
    false
}

pub fn sub_arg_count(sub: &Subquery) -> u64 {
    if sub.row_count < 2 || sub.row_pair != 0 {
        return 0;
    }
    let w = sub.row_count as u64;
    if sub.row_op == ROW_OP_BETWEEN {
        return w * 2;
    }
    if sub.row_op == ROW_OP_CASE {
        return sub.row_arms as u64 * (w + 1) + 1;
    }
    w
}

pub fn child_has_star(child: &Query) -> bool {
    for c in child.cols.iter() {
        if c.is_star || matches!(child.exprs[c.expr.raw as usize].kind, ExprKind::Star) {
            return true;
        }
    }
    false
}

pub fn col_is_virtual(cols: &[ColSpec], name: &str) -> bool {
    for c in cols.iter() {
        if c.generated_virtual && name_eq(&c.name, name) {
            return true;
        }
    }
    false
}

#[inline]
pub fn expr_args_in_bounds(args_len: u64, base: u64, count: u64) -> bool {
    count <= args_len && base <= args_len - count
}

pub fn expr_col_is_virtual(q: &Query, kind: ExprKind, cols: &[ColSpec]) -> Option<bool> {
    match kind {
        ExprKind::CmpCol(x) => Some(col_index_is_virtual(cols, x.col)),
        ExprKind::Col(ci) => Some(col_index_is_virtual(cols, ci)),
        ExprKind::Name(span) => Some(col_is_virtual(cols, &span_str(&q.lits, span))),
        ExprKind::Star => {
            for c in cols.iter() {
                if c.generated_virtual {
                    return Some(true);
                }
            }
            Some(false)
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExprWalk {
    MayFail,
    MayFailParam,
    GuardMayFail,
    UsesRow,
    ParamOrSub,
    ParamOrSubRow,
    SafePrefix,
    ColRef,
}

pub fn expr_walk_step(
    q: &Query,
    e: ExprId,
    mode: ExprWalk,
    depth: u32,
    cols: &[ColSpec],
    was_operand: &[bool],
) -> bool {
    match mode {
        ExprWalk::MayFail => expr_may_fail_mode(q, e, cols, depth, false),
        ExprWalk::MayFailParam => expr_may_fail_mode(q, e, cols, depth, true),
        ExprWalk::GuardMayFail => guard_expr_may_fail(q, e, cols, depth),
        ExprWalk::UsesRow => expr_uses_row(q, e, depth, was_operand),
        ExprWalk::ParamOrSub => expr_has_param_or_sub_mode(q, e, false, depth),
        ExprWalk::ParamOrSubRow => expr_has_param_or_sub_mode(q, e, true, depth),
        ExprWalk::SafePrefix => !expr_eval_safe_prefix(q, e, depth),
        ExprWalk::ColRef => expr_has_col_ref(q, e, depth),
    }
}

pub fn expr_any_std_child(
    q: &Query,
    kind: ExprKind,
    mode: ExprWalk,
    depth: u32,
    cols: &[ColSpec],
    was_operand: &[bool],
) -> bool {
    let check_bounds = matches!(
        mode,
        ExprWalk::GuardMayFail
            | ExprWalk::ParamOrSub
            | ExprWalk::ParamOrSubRow
            | ExprWalk::SafePrefix
    );
    let (first, count) = match kind {
        ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            return expr_walk_step(q, x, mode, depth, cols, was_operand);
        }
        ExprKind::IsNull(x) => return expr_walk_step(q, x.operand, mode, depth, cols, was_operand),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            return expr_walk_step(q, a, mode, depth, cols, was_operand)
                || expr_walk_step(q, b, mode, depth, cols, was_operand);
        }
        ExprKind::Bin(x) => {
            return expr_walk_step(q, x.lhs, mode, depth, cols, was_operand)
                || expr_walk_step(q, x.rhs, mode, depth, cols, was_operand);
        }
        ExprKind::Between(x) => {
            return expr_walk_step(q, x.operand, mode, depth, cols, was_operand)
                || expr_walk_step(q, x.lo, mode, depth, cols, was_operand)
                || expr_walk_step(q, x.hi, mode, depth, cols, was_operand);
        }
        ExprKind::Like(x) => {
            return expr_walk_step(q, x.operand, mode, depth, cols, was_operand)
                || expr_walk_step(q, x.pattern, mode, depth, cols, was_operand)
                || matches!(x.escape, Some(es) if expr_walk_step(q, es, mode, depth, cols, was_operand));
        }
        ExprKind::InList(x) => {
            if check_bounds
                && !expr_args_in_bounds(q.args.len() as u64, x.first as u64, x.count as u64)
            {
                return true;
            }
            if expr_walk_step(q, x.operand, mode, depth, cols, was_operand) {
                return true;
            }
            (x.first, x.count)
        }
        ExprKind::Call(c) => (c.first, c.count),
        _ => return false,
    };
    let base = first as u64;
    let n = count as u64;
    if check_bounds && !expr_args_in_bounds(q.args.len() as u64, base, n) {
        return true;
    }
    for k in 0..n {
        if expr_walk_step(
            q,
            q.args[(base + k) as usize],
            mode,
            depth,
            cols,
            was_operand,
        ) {
            return true;
        }
    }
    false
}

pub fn expr_may_fail_mode(
    q: &Query,
    e: ExprId,
    cols: &[ColSpec],
    depth: u32,
    param_fails: bool,
) -> bool {
    if depth >= MAX_EXPR_DEPTH {
        return true;
    }
    let kind = q.exprs[e.raw as usize].kind;
    if let Some(v) = expr_col_is_virtual(q, kind, cols) {
        return v;
    }
    match kind {
        ExprKind::Lit(_) | ExprKind::Truth(_) | ExprKind::Rowid => false,
        ExprKind::Extension(_) => param_fails,
        ExprKind::Like(_)
        | ExprKind::Call(_)
        | ExprKind::SetTest(_)
        | ExprKind::Agg(_)
        | ExprKind::Win(_) => true,
        ExprKind::Bin(x) if (x.op == OP_CONCAT || x.op == OP_ARROW || x.op == OP_ARROW2) => true,
        _ => expr_any_std_child(
            q,
            kind,
            if param_fails {
                ExprWalk::MayFailParam
            } else {
                ExprWalk::MayFail
            },
            depth + 1,
            cols,
            &[],
        ),
    }
}

pub fn expr_may_fail(q: &Query, e: ExprId, cols: &[ColSpec], depth: u32) -> bool {
    expr_may_fail_mode(q, e, cols, depth, true)
}

pub fn between_bound_may_fail(q: &Query, e: ExprId, cols: &[ColSpec], depth: u32) -> bool {
    expr_may_fail_mode(q, e, cols, depth, false)
}

pub fn child_proj_may_fail(child: &Query, s: &Schema) -> bool {
    for sub in child.subqueries.iter() {
        if (sub.target.raw as u64) < child.projected {
            return true;
        }
    }
    if child.sources.len() == 1
        && child.sources[0].sql.is_empty()
        && matches!(child.sources[0].tvf_kind, TvfKind::None)
        && let Some(ti) = s.table_index(&child.sources[0].name)
    {
        let cols = &s.tables[ti as usize].cols;
        for c in child.cols.iter() {
            if c.is_star {
                for tc in cols.iter() {
                    if tc.generated_virtual {
                        return true;
                    }
                }
            } else if expr_may_fail_mode(child, c.expr, cols, 0, false) {
                return true;
            }
        }
        return false;
    }
    let empty_cols: &[ColSpec] = &[];
    for c in child.cols.iter() {
        if !c.is_star && expr_may_fail_mode(child, c.expr, empty_cols, 0, false) {
            return true;
        }
    }
    false
}

pub fn rel_in_aff(rel: &Relation, j: u64) -> Affinity {
    if j < rel.in_aff.len() as u64 {
        rel.in_aff[j as usize]
    } else {
        rel.cols[j as usize].affinity
    }
}

pub fn rel_in_coll(rel: &Relation, j: u64) -> Collation {
    if j < rel.in_coll.len() as u64 {
        rel.in_coll[j as usize]
    } else {
        rel.cols[j as usize].coll
    }
}

pub fn rel_in_explicit(rel: &Relation, j: u64) -> bool {
    j < rel.in_explicit.len() as u64 && rel.in_explicit[j as usize]
}

pub fn rel_in_has_agg_ep(rel: &Relation, j: u64) -> bool {
    j < rel.in_agg_ep.len() as u64 && rel.in_agg_ep[j as usize]
}

/// SQLite's `sqlite3CompareAffinity` for `IN` ephemeral tables and compound comparisons.
pub fn in_compare_affinity(a: Affinity, b: Affinity) -> Affinity {
    if matches!(a, Affinity::None) {
        return if matches!(b, Affinity::Real) {
            Affinity::Numeric
        } else {
            b
        };
    }
    if matches!(b, Affinity::None) {
        return if matches!(a, Affinity::Real) {
            Affinity::Numeric
        } else {
            a
        };
    }
    if numeric_affinity(a) || numeric_affinity(b) {
        return Affinity::Numeric;
    }
    Affinity::Blob
}

pub fn apply_in_affinity(
    v: Val,
    aff: Affinity,
    payload: &[u8],
    lits: &[u8],
    tmp: &mut Bytes,
) -> Val {
    if matches!(v, Val::Null) || matches!(aff, Affinity::None | Affinity::Blob) {
        return v;
    }
    if matches!(aff, Affinity::Text) && is_num(v) {
        let start = tmp.len() as u64;
        push_val(
            v,
            Buf {
                row: payload,
                lits,
                agg: b"",
            },
            tmp,
        );
        return byte_value(
            true,
            start as u32,
            (tmp.len() as u64 - start) as u32,
            BytesIn::Computed,
        );
    }
    if numeric_affinity(aff) && is_text(v) {
        let parsed = parse_numeric(
            val_bytes(
                v,
                Buf {
                    row: payload,
                    lits,
                    agg: tmp,
                },
            ),
            true,
        );
        if let Some(n) = parsed {
            return affine_number(n, aff, AffinitySource::Text);
        }
    }
    v
}

/// Return `false` when `set_key` coercions could disagree with linear `compare`
/// on heterogeneous storage classes stored in `set.keys`.
pub fn row_in_can_index(
    facts: &[ExprFacts],
    args: &[ExprId],
    set: &Membership,
    base: u64,
    w: u64,
    rows: u64,
) -> bool {
    for j in 0..w {
        let fa = facts[args[(base + j) as usize].raw as usize].aff;
        let ca = set.cols_aff[j as usize];
        let text_mix = (matches!(fa, Affinity::None) && matches!(ca, Affinity::Text))
            || (matches!(fa, Affinity::Text) && matches!(ca, Affinity::None));
        let both_num = numeric_affinity(fa) && numeric_affinity(ca);
        if !text_mix && !both_num {
            continue;
        }
        for r in 0..rows {
            let v = set.keys[(r * w + j) as usize];
            if text_mix && is_num(v) {
                return false;
            }
            if both_num && is_text(v) {
                return false;
            }
        }
    }
    true
}

pub fn index_row_in(
    facts: &[ExprFacts],
    args: &[ExprId],
    lits: &[u8],
    set: &mut Membership,
    retained: &mut u64,
) -> Result<(), Error> {
    let w = set.width as u64;
    if w == 0 {
        return Ok(());
    }
    let base = set.probe_first as u64;
    for j in 0..w {
        let f = facts[args[(base + j) as usize].raw as usize];
        let rhs_exp = j < set.cols_explicit.len() as u64 && set.cols_explicit[j as usize];
        set.cols_coll[j as usize] = if f.ep_collate {
            f.explicit.unwrap_or(Collation::Binary)
        } else if rhs_exp {
            f.explicit.unwrap_or_else(|| set.cols_coll[j as usize])
        } else {
            f.explicit
                .unwrap_or_else(|| f.declared.unwrap_or_else(|| set.cols_coll[j as usize]))
        };
    }
    let rows: u64 = set.keys.len() as u64 / w;
    if rows <= 16 || set.compound_rhs || !row_in_can_index(facts, args, set, base, w, rows) {
        return Ok(());
    }
    if set.index.len() != 0 {
        return Err(Error::Corrupt);
    }
    set.index = SecureMap::with_key(set.hash_key);
    let buf = Buf {
        row: b"",
        lits,
        agg: b"",
    };
    let mut row_buf = Bytes::new();
    let mut col_buf = Bytes::new();
    for r in 0..rows {
        let row_off: u64 = r * w;
        let any_null = 'find_7: {
            for j in 0..w {
                if matches!(set.keys[(row_off + j) as usize], Val::Null) {
                    break 'find_7 true;
                }
            }
            false
        };
        if any_null {
            set.has_null = true;
            set.null_rows.push(r as u32);
            continue;
        }
        row_buf.clear();
        for j in 0..w {
            let f = facts[args[(base + j) as usize].raw as usize];
            let km = coercion(set.cols_aff[j as usize], f.aff);
            set_key(
                set.keys[(row_off + j) as usize],
                km,
                set.cols_coll[j as usize],
                buf,
                &mut col_buf,
            );
            row_buf.push_bytes(&((col_buf.len() as u64 & 0xffff_ffff) as u32).to_le_bytes());
            row_buf.push_bytes(&col_buf);
        }
        if set
            .index
            .index_of_slice_opt(&row_buf)
            .ok_or(NotFound {})
            .is_err()
        {
            charge(retained, row_buf.len() as u64 + 64)?;
            set.index.insert(own_bytes(&row_buf), r);
        }
    }
    Ok(())
}

/// One component step of a row-value comparison under SQLite 3VL.
/// `IS` / `IS NOT` treat `TRUE`/`FALSE` as integers `1`/`0` (never boolean truth).
pub fn cmp_row_step(
    op: u8,
    av: Val,
    aa: Affinity,
    bv: Val,
    ab: Affinity,
    coll: Collation,
    buf: Buf<'_>,
    has_null: &mut bool,
) -> Option<Val> {
    if op == CMP_IS || op == CMP_IS_NOT {
        let same = if matches!(av, Val::Null) && matches!(bv, Val::Null) {
            true
        } else if matches!(av, Val::Null) || matches!(bv, Val::Null) {
            false
        } else {
            match compare(av, aa, bv, ab, coll, buf) {
                Some(o) => matches!(o, Ordering::Equal),
                None => false,
            }
        };
        return if !same {
            Some(truth_int(op == CMP_IS_NOT))
        } else {
            None
        };
    }
    if op == CMP_EQ || op == CMP_NE {
        match compare(av, aa, bv, ab, coll, buf) {
            None => {
                *has_null = true;
            }
            Some(o) => {
                if !matches!(o, Ordering::Equal) {
                    return Some(truth_int(op == CMP_NE));
                }
            }
        }
        return None;
    }
    match compare(av, aa, bv, ab, coll, buf) {
        None => Some(Val::Null),
        Some(o) => {
            if matches!(o, Ordering::Less) {
                Some(truth_int(op == CMP_LT || op == CMP_LE))
            } else if matches!(o, Ordering::Greater) {
                Some(truth_int(op == CMP_GT || op == CMP_GE))
            } else {
                None
            }
        }
    }
}

pub fn cmp_row_finish(op: u8, has_null: bool) -> Val {
    if op == CMP_IS || op == CMP_IS_NOT {
        return truth_int(op == CMP_IS);
    }
    if op == CMP_EQ || op == CMP_NE {
        return if has_null {
            Val::Null
        } else {
            truth_int(op == CMP_EQ)
        };
    }
    truth_int(op == CMP_LE || op == CMP_GE)
}

pub fn cmp_row_step_aff(
    op: u8,
    av: Val,
    aa: Affinity,
    bv: Val,
    ab: Affinity,
    coll: Collation,
    aff_mode: RowAffMode,
    payload: &[u8],
    lits: &[u8],
    tmp: &mut Bytes,
    has_null: &mut bool,
) -> Option<Val> {
    if matches!(aff_mode, RowAffMode::Side) {
        return cmp_row_step(
            op,
            av,
            aa,
            bv,
            ab,
            coll,
            Buf {
                row: payload,
                lits,
                agg: tmp,
            },
            has_null,
        );
    }
    let eff = in_compare_affinity(aa, ab);
    let a2 = apply_in_affinity(av, eff, payload, lits, tmp);
    let b2 = apply_in_affinity(bv, eff, payload, lits, tmp);
    cmp_row_step(
        op,
        a2,
        Affinity::None,
        b2,
        Affinity::None,
        coll,
        Buf {
            row: payload,
            lits,
            agg: tmp,
        },
        has_null,
    )
}

/// Compare two equal-width row-value slices under SQLite 3VL.
pub fn cmp_row_vals(
    op: u8,
    w: u64,
    a: &[Val],
    aa: &[Affinity],
    b: &[Val],
    ab: &[Affinity],
    colls: &[Collation],
    buf: Buf<'_>,
) -> Val {
    let mut has_null = false;
    for j in 0..w {
        let av = if j < a.len() as u64 {
            a[j as usize]
        } else {
            Val::Null
        };
        let bv = if j < b.len() as u64 {
            b[j as usize]
        } else {
            Val::Null
        };
        if let Some(res) = cmp_row_step(
            op,
            av,
            aa[j as usize],
            bv,
            ab[j as usize],
            colls[j as usize],
            buf,
            &mut has_null,
        ) {
            return res;
        }
    }
    cmp_row_finish(op, has_null)
}

pub fn cmp_row_vals_aff(
    op: u8,
    w: u64,
    a: &[Val],
    aa: &[Affinity],
    b: &[Val],
    ab: &[Affinity],
    colls: &[Collation],
    aff_mode: RowAffMode,
    payload: &[u8],
    lits: &[u8],
    tmp: &mut Bytes,
) -> Val {
    let mut has_null = false;
    for j in 0..w {
        let av = if j < a.len() as u64 {
            a[j as usize]
        } else {
            Val::Null
        };
        let bv = if j < b.len() as u64 {
            b[j as usize]
        } else {
            Val::Null
        };
        let jmark = tmp.len() as u64;
        let step = cmp_row_step_aff(
            op,
            av,
            aa[j as usize],
            bv,
            ab[j as usize],
            colls[j as usize],
            aff_mode,
            payload,
            lits,
            tmp,
            &mut has_null,
        );
        tmp.truncate(jmark as usize);
        if let Some(res) = step {
            return res;
        }
    }
    cmp_row_finish(op, has_null)
}

pub fn cmp_row_exprs(
    q: &Query,
    row: &RowView<'_>,
    op: u8,
    w: u64,
    a_base: u64,
    b_base: u64,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let mut has_null = false;
    for j in 0..w {
        let ae = q.args[(a_base + j) as usize];
        let be = q.args[(b_base + j) as usize];
        let jmark = tmp.len() as u64;
        let av = eval_expr(q, row, ae, tmp)?;
        let bv = eval_expr(q, row, be, tmp)?;
        let step = cmp_row_step(
            op,
            av,
            q.facts[ae.raw as usize].aff,
            bv,
            q.facts[be.raw as usize].aff,
            comparison_coll(q, ae, be),
            row.buf(q, tmp),
            &mut has_null,
        );
        tmp.truncate(jmark as usize);
        if let Some(res) = step {
            return Ok(res);
        }
    }
    Ok(cmp_row_finish(op, has_null))
}

pub fn cmp_row_vals_vs_exprs(
    q: &Query,
    row: &RowView<'_>,
    op: u8,
    swapped: bool,
    w: u64,
    sv: &[Val],
    sa: &[Affinity],
    s_base: Option<u64>,
    expr_base: u64,
    aff_mode: RowAffMode,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let mut has_null = false;
    let lits = &q.lits;
    for j in 0..w {
        let ee = q.args[(expr_base + j) as usize];
        let ea = q.facts[ee.raw as usize].aff;
        let svj = if j < sv.len() as u64 {
            sv[j as usize]
        } else {
            Val::Null
        };
        let saj = if j < sa.len() as u64 {
            sa[j as usize]
        } else {
            Affinity::None
        };
        let coll = match s_base {
            Some(sb) => {
                if swapped {
                    comparison_coll(q, q.args[(sb + j) as usize], ee)
                } else {
                    comparison_coll(q, ee, q.args[(sb + j) as usize])
                }
            }
            None => expr_coll(q, ee),
        };
        let jmark = tmp.len() as u64;
        let ev = eval_expr(q, row, ee, tmp)?;
        let step = if swapped {
            cmp_row_step_aff(
                op,
                svj,
                saj,
                ev,
                ea,
                coll,
                aff_mode,
                row.payload,
                lits,
                tmp,
                &mut has_null,
            )
        } else {
            cmp_row_step_aff(
                op,
                ev,
                ea,
                svj,
                saj,
                coll,
                aff_mode,
                row.payload,
                lits,
                tmp,
                &mut has_null,
            )
        };
        tmp.truncate(jmark as usize);
        if let Some(res) = step {
            return Ok(res);
        }
    }
    Ok(cmp_row_finish(op, has_null))
}

pub fn eval_tuple_args(
    q: &Query,
    row: &RowView<'_>,
    base: u64,
    w: u64,
    tmp: &mut Bytes,
) -> Result<Vec<Val>, Error> {
    let mut vals: Vec<Val> = Vec::new();
    for j in 0..w {
        vals.push(eval_expr(q, row, q.args[(base + j) as usize], tmp)?);
    }
    Ok(vals)
}

pub fn tuple_affs(q: &Query, base: u64, w: u64) -> Vec<Affinity> {
    let mut out: Vec<Affinity> = Vec::new();
    for j in 0..w {
        out.push(q.facts[q.args[(base + j) as usize].raw as usize].aff);
    }
    out
}

pub fn eval_row_between_vals(
    q: &Query,
    row: &RowView<'_>,
    w: u64,
    av: &[Val],
    aa: &[Affinity],
    a_base: Option<u64>,
    lo_base: u64,
    hi_base: u64,
    negated: bool,
    mode: BetweenMode,
    aff_mode: RowAffMode,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let low = cmp_row_vals_vs_exprs(
        q, row, CMP_GE, true, w, av, aa, a_base, lo_base, aff_mode, tmp,
    )?;
    if !matches!(mode, BetweenMode::Value) {
        if matches!(low, Val::Int(0)) {
            return Ok(truth_int(negated));
        }
        let skip_null = match mode {
            BetweenMode::CondTrue => !negated,
            BetweenMode::CondFalse => negated,
            BetweenMode::Value => false,
        };
        if skip_null && matches!(low, Val::Null) {
            return Ok(Val::Null);
        }
    }
    let high = cmp_row_vals_vs_exprs(
        q, row, CMP_LE, true, w, av, aa, a_base, hi_base, aff_mode, tmp,
    )?;
    if matches!(low, Val::Int(0)) || matches!(high, Val::Int(0)) {
        return Ok(truth_int(negated));
    }
    if matches!(low, Val::Null) || matches!(high, Val::Null) {
        return Ok(Val::Null);
    }
    Ok(truth_int(!negated))
}

pub fn eval_row_set(
    q: &Query,
    row: &RowView<'_>,
    set: &Membership,
    lookup: SetTest,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let w = set.width as u64;
    let base = set.probe_first as u64;
    let mark = tmp.len() as u64;
    match lookup.kind {
        TestKind::RowHold => Ok(Val::Null),
        TestKind::DeferredErr(err) => Err(err),
        TestKind::RowListCmp(op) => {
            let res = cmp_row_exprs(q, row, op, w, base, base + w, tmp)?;
            tmp.truncate(mark as usize);
            Ok(res)
        }
        TestKind::RowListBetween(negated) => {
            let av = eval_tuple_args(q, row, base, w, tmp)?;
            let aa = tuple_affs(q, base, w);
            let res = eval_row_between_vals(
                q,
                row,
                w,
                &av,
                &aa,
                Some(base),
                base + w,
                base + w * 2,
                negated,
                set.between_mode,
                RowAffMode::Side,
                tmp,
            )?;
            tmp.truncate(mark as usize);
            Ok(res)
        }
        TestKind::RowListIn(negated, rows) => {
            if rows == 0 {
                return Ok(truth_int(negated));
            }
            // SQLite lowers `(p...) IN ((r1...), ...)` via an ephemeral table whose
            // per-column affinity and collation come from the final RHS tuple,
            // materializing every RHS tuple before probing.
            let last_base: u64 = base + rows as u64 * w;
            let mut eff: Vec<Affinity> = Vec::new();
            let mut colls: Vec<Collation> = Vec::new();
            for j in 0..w {
                let pe = q.args[(base + j) as usize];
                let le = q.args[(last_base + j) as usize];
                eff.push(in_compare_affinity(
                    q.facts[pe.raw as usize].aff,
                    q.facts[le.raw as usize].aff,
                ));
                colls.push(comparison_coll(q, pe, le));
            }
            let lits = &q.lits;
            let mut rhs_vals: Vec<Val> = Vec::new();
            for r in 0..rows as u64 {
                let rb: u64 = base + (1 + r) * w;
                for j in 0..w {
                    let v = eval_expr(q, row, q.args[(rb + j) as usize], tmp)?;
                    rhs_vals.push(apply_in_affinity(
                        v,
                        eff[j as usize],
                        row.payload,
                        lits,
                        tmp,
                    ));
                }
            }
            let mut pv: Vec<Val> = Vec::new();
            for j in 0..w {
                let v = eval_expr(q, row, q.args[(base + j) as usize], tmp)?;
                pv.push(apply_in_affinity(
                    v,
                    eff[j as usize],
                    row.payload,
                    lits,
                    tmp,
                ));
            }
            let none_a = vec![Affinity::None; w as usize];
            let buf = row.buf(q, tmp);
            let mut unknown = false;
            for r in 0..rows as u64 {
                let off: u64 = r * w;
                let hit = cmp_row_vals(
                    CMP_EQ,
                    w,
                    &pv,
                    &none_a,
                    &(&rhs_vals)[off as usize..(off + w) as usize],
                    &none_a,
                    &colls,
                    buf,
                );
                if matches!(hit, Val::Int(1)) {
                    tmp.truncate(mark as usize);
                    return Ok(truth_int(!negated));
                }
                if matches!(hit, Val::Null) {
                    unknown = true;
                }
            }
            tmp.truncate(mark as usize);
            if unknown {
                Ok(Val::Null)
            } else {
                Ok(truth_int(negated))
            }
        }
        TestKind::RowCase(arms) => {
            let av = eval_tuple_args(q, row, base, w, tmp)?;
            let aa = tuple_affs(q, base, w);
            for r in 0..arms as u64 {
                let wb: u64 = base + w + r * (w + 1);
                let hit = cmp_row_vals_vs_exprs(
                    q,
                    row,
                    CMP_EQ,
                    true,
                    w,
                    &av,
                    &aa,
                    Some(base),
                    wb,
                    RowAffMode::Side,
                    tmp,
                )?;
                if matches!(hit, Val::Int(1)) {
                    tmp.truncate(mark as usize);
                    return eval_expr(q, row, q.args[(wb + w) as usize], tmp);
                }
            }
            tmp.truncate(mark as usize);
            eval_expr(
                q,
                row,
                q.args[(base + w + arms as u64 * (w + 1)) as usize],
                tmp,
            )
        }
        TestKind::RowSubCmp(op, swapped) => {
            let res = cmp_row_vals_vs_exprs(
                q,
                row,
                op,
                swapped,
                w,
                &set.keys,
                &set.cols_aff,
                None,
                base,
                RowAffMode::Side,
                tmp,
            )?;
            tmp.truncate(mark as usize);
            Ok(res)
        }
        TestKind::RowSubBetween(negated) => {
            let res = eval_row_between_vals(
                q,
                row,
                w,
                &set.keys,
                &set.cols_aff,
                None,
                base,
                base + w,
                negated,
                set.between_mode,
                RowAffMode::Side,
                tmp,
            )?;
            tmp.truncate(mark as usize);
            Ok(res)
        }
        TestKind::RowSubCase(arms) => {
            let av = &set.keys;
            let aa = &set.cols_aff;
            for r in 0..arms as u64 {
                let wb: u64 = base + r * (w + 1);
                let hit = cmp_row_vals_vs_exprs(
                    q,
                    row,
                    CMP_EQ,
                    true,
                    w,
                    av,
                    aa,
                    None,
                    wb,
                    RowAffMode::Side,
                    tmp,
                )?;
                if matches!(hit, Val::Int(1)) {
                    tmp.truncate(mark as usize);
                    return eval_expr(q, row, q.args[(wb + w) as usize], tmp);
                }
            }
            tmp.truncate(mark as usize);
            eval_expr(q, row, q.args[(base + arms as u64 * (w + 1)) as usize], tmp)
        }
        TestKind::RowSubIn(negated) => {
            let pv = eval_tuple_args(q, row, base, w, tmp)?;
            let rows: u64 = if w == 0 { 0 } else { set.keys.len() as u64 / w };
            if rows == 0 {
                tmp.truncate(mark as usize);
                return Ok(truth_int(negated));
            }
            let pa = tuple_affs(q, base, w);
            let pnull = 'find_8: {
                for j in 0..w {
                    if matches!(pv[j as usize], Val::Null) {
                        break 'find_8 true;
                    }
                }
                false
            };
            if !pnull && (set.index.len() > 0 || !set.null_rows.is_empty()) {
                let buf = row.buf(q, tmp);
                if set.index.len() > 0 {
                    let mut row_buf = Bytes::new();
                    let mut col_buf = Bytes::new();
                    for j in 0..w {
                        let pm = coercion(pa[j as usize], set.cols_aff[j as usize]);
                        set_key(
                            pv[j as usize],
                            pm,
                            set.cols_coll[j as usize],
                            buf,
                            &mut col_buf,
                        );
                        row_buf.push_bytes(
                            &((col_buf.len() as u64 & 0xffff_ffff) as u32).to_le_bytes(),
                        );
                        row_buf.push_bytes(&col_buf);
                    }
                    if set
                        .index
                        .index_of_slice_opt(&row_buf)
                        .ok_or(NotFound {})
                        .is_ok()
                    {
                        tmp.truncate(mark as usize);
                        return Ok(truth_int(!negated));
                    }
                }
                if !set.has_null {
                    tmp.truncate(mark as usize);
                    return Ok(truth_int(negated));
                }
                for &nr in set.null_rows.iter() {
                    let off: u64 = nr as u64 * w;
                    let hit = cmp_row_vals(
                        CMP_EQ,
                        w,
                        &pv,
                        &pa,
                        &(&set.keys)[off as usize..(off + w) as usize],
                        &set.cols_aff,
                        &set.cols_coll,
                        buf,
                    );
                    if matches!(hit, Val::Null) {
                        tmp.truncate(mark as usize);
                        return Ok(Val::Null);
                    }
                }
                tmp.truncate(mark as usize);
                return Ok(truth_int(negated));
            }
            let lits = &q.lits;
            let mut unknown = false;
            for r in 0..rows {
                let off: u64 = r * w;
                let am = if set.compound_rhs {
                    RowAffMode::Combined
                } else {
                    RowAffMode::Side
                };
                let hit = cmp_row_vals_aff(
                    CMP_EQ,
                    w,
                    &pv,
                    &pa,
                    &(&set.keys)[off as usize..(off + w) as usize],
                    &set.cols_aff,
                    &set.cols_coll,
                    am,
                    row.payload,
                    lits,
                    tmp,
                );
                if matches!(hit, Val::Int(1)) {
                    tmp.truncate(mark as usize);
                    return Ok(truth_int(!negated));
                }
                if matches!(hit, Val::Null) {
                    unknown = true;
                }
            }
            tmp.truncate(mark as usize);
            if unknown {
                Ok(Val::Null)
            } else {
                Ok(truth_int(negated))
            }
        }
        TestKind::RowScalar(op, swapped, _) => {
            let kv = eval_expr(q, row, lookup.probe, tmp)?;
            let hit_row = match lookup_row_scalar(set, kv, row.payload, &q.lits, tmp) {
                Ok(r) => r,
                Err(err) => {
                    tmp.truncate(mark as usize);
                    return Err(err);
                }
            };
            let res = match hit_row {
                Some(at) => cmp_row_vals_vs_exprs(
                    q,
                    row,
                    op,
                    swapped,
                    w,
                    &(&set.payload)[(at * w) as usize..((at + 1) * w) as usize],
                    &set.cols_aff,
                    None,
                    base,
                    RowAffMode::Side,
                    tmp,
                )?,
                None => cmp_row_vals_vs_exprs(
                    q,
                    row,
                    op,
                    swapped,
                    w,
                    &[],
                    &set.cols_aff,
                    None,
                    base,
                    RowAffMode::Side,
                    tmp,
                )?,
            };
            tmp.truncate(mark as usize);
            Ok(res)
        }
        _ => Err(Error::Corrupt),
    }
}

pub fn eval_row_pair_cmp(
    op: u8,
    w: u64,
    lk: &[Val],
    la: &[Affinity],
    rk: &[Val],
    ra: &[Affinity],
    lits: &[u8],
    aff_mode: RowAffMode,
) -> Val {
    let colls = vec![Collation::Binary; w as usize];
    let mut tmp = Bytes::new();
    cmp_row_vals_aff(op, w, lk, la, rk, ra, &colls, aff_mode, b"", lits, &mut tmp)
}

pub fn eval_row_pair_in(
    negated: bool,
    w: u64,
    lk: &[Val],
    la: &[Affinity],
    rk: &[Val],
    ra: &[Affinity],
    rc: &[Collation],
    lits: &[u8],
    aff_mode: RowAffMode,
) -> Val {
    let rows: u64 = if w == 0 { 0 } else { rk.len() as u64 / w };
    if rows == 0 {
        return truth_int(negated);
    }
    let mut tmp = Bytes::new();
    let mut unknown = false;
    for r in 0..rows {
        let off: u64 = r * w;
        let hit = cmp_row_vals_aff(
            CMP_EQ,
            w,
            lk,
            la,
            &rk[off as usize..(off + w) as usize],
            ra,
            rc,
            aff_mode,
            b"",
            lits,
            &mut tmp,
        );
        if matches!(hit, Val::Int(1)) {
            return truth_int(!negated);
        }
        if matches!(hit, Val::Null) {
            unknown = true;
        }
    }
    if unknown {
        Val::Null
    } else {
        truth_int(negated)
    }
}

/// True when `kind` itself sets SQLite's `EP_HasFunc` (excluding children).
pub fn expr_kind_is_fn(kind: ExprKind) -> bool {
    match kind {
        ExprKind::Agg(_) | ExprKind::Win(_) | ExprKind::Like(_) => true,
        ExprKind::Call(c) => !matches!(
            c.func,
            Scalar::Cast(_) | Scalar::SearchedCase | Scalar::SimpleCase | Scalar::BitNot
        ),
        ExprKind::Bin(x) => x.op == OP_ARROW || x.op == OP_ARROW2,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpCache {
    Off,
    On,
}

/// Cached `EP_HasFunc` height in `0..=MAX_EXPR_DEPTH`. `Exact(h)` holds iff
/// `expr_has_ep_func(q, e, d) == (d + h >= MAX_EXPR_DEPTH)` for all `d`
/// (`MAX_EXPR_DEPTH` means always true). `AtLeast(lb)` records a short-circuit
/// lower bound `h >= lb` when a visit hit `d + lb >= MAX_EXPR_DEPTH`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpMemo {
    Exact(u32),
    AtLeast(u32),
}

/// Memo key for `ep_height_in` and `EvalMemo`. `RowArgs(probe, base, n)`
/// deduplicates `RowListBetween`/`RowSubBetween` clones from `clone_cond_alias`
/// that get distinct `ExprId`s while sharing one `q.args[base..base + n]` slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvalKey {
    Expr(u32),
    RowArgs(u32, u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EvalCapKey {
    pub key: EvalKey,
    pub depth: u32,
}

pub fn row_args_key(q: &Query, x: SetTest, fallback: ExprId) -> EvalKey {
    if let Some((base, n, _)) = set_test_children(q, x)
        && base <= 0xffff_ffff
        && n <= 0xffff_ffff
    {
        return EvalKey::RowArgs(x.probe.raw, base as u32, n as u32);
    }
    EvalKey::Expr(fallback.raw)
}

pub fn ep_fold_slice(
    q: &Query,
    xs: &[ExprId],
    depth: u32,
    best: &mut u32,
    cache: EpCache,
    memo: &mut BTreeMap<EvalKey, EpMemo>,
) -> Option<EpMemo> {
    for &c in xs.iter() {
        let (v, exact) = match ep_height_in(q, c, depth + 1, cache, memo) {
            EpMemo::Exact(h) => (h, true),
            EpMemo::AtLeast(lb) => (lb, false),
        };
        let nh: u32 = if v >= MAX_EXPR_DEPTH {
            MAX_EXPR_DEPTH
        } else {
            v + 1
        };
        if nh >= MAX_EXPR_DEPTH {
            return Some(EpMemo::Exact(MAX_EXPR_DEPTH));
        }
        if !exact || nh >= MAX_EXPR_DEPTH - depth {
            return Some(EpMemo::AtLeast(nh));
        }
        if nh > *best {
            *best = nh;
        }
    }
    None
}

pub fn ep_fold_args(
    q: &Query,
    base: u64,
    n: u64,
    depth: u32,
    best: &mut u32,
    cache: EpCache,
    memo: &mut BTreeMap<EvalKey, EpMemo>,
) -> Option<EpMemo> {
    if !expr_args_in_bounds(q.args.len() as u64, base, n) {
        return Some(EpMemo::Exact(MAX_EXPR_DEPTH));
    }
    ep_fold_slice(
        q,
        &(&q.args)[base as usize..(base + n) as usize],
        depth,
        best,
        cache,
        memo,
    )
}

pub fn ep_height_in(
    q: &Query,
    e: ExprId,
    depth: u32,
    cache: EpCache,
    memo: &mut BTreeMap<EvalKey, EpMemo>,
) -> EpMemo {
    if depth >= MAX_EXPR_DEPTH {
        return EpMemo::AtLeast(0);
    }
    if e.raw as u64 >= q.exprs.len() as u64 {
        return EpMemo::Exact(MAX_EXPR_DEPTH);
    }
    let node = q.exprs[e.raw as usize];
    if node.collate.is_some() {
        return EpMemo::Exact(0);
    }
    let key = if matches!(cache, EpCache::On)
        && let ExprKind::SetTest(x) = node.kind
        && matches!(
            x.kind,
            TestKind::RowListBetween(_) | TestKind::RowSubBetween(_)
        ) {
        row_args_key(q, x, e)
    } else {
        EvalKey::Expr(e.raw)
    };
    if matches!(cache, EpCache::On)
        && !memo.is_empty()
        && let Some(m) = memo.get(&key).copied()
        && (matches!(m, EpMemo::Exact(_))
            || matches!(m, EpMemo::AtLeast(lb) if lb >= MAX_EXPR_DEPTH - depth))
    {
        return m;
    }
    let mut best: u32 = 0;
    let early = if !matches!(node.kind, ExprKind::SetTest(_))
        && let Some(si) = find_sub_by_target(q, e)
    {
        let sub = &q.subqueries[si as usize];
        if sub.row_count >= 2 && sub.row_pair == 0 {
            ep_fold_args(
                q,
                sub.row_first as u64,
                sub_arg_count(sub),
                depth,
                &mut best,
                cache,
                memo,
            )
        } else if let SubqueryKind::Membership(pe, _) = sub.kind {
            ep_fold_slice(q, &[pe], depth, &mut best, cache, memo)
        } else {
            return EpMemo::Exact(0);
        }
    } else if expr_kind_is_fn(node.kind) {
        return EpMemo::Exact(MAX_EXPR_DEPTH);
    } else {
        match node.kind {
            ExprKind::Neg(x) | ExprKind::Not(x) | ExprKind::Positive(x) => {
                ep_fold_slice(q, &[x], depth, &mut best, cache, memo)
            }
            ExprKind::IsNull(x) => ep_fold_slice(q, &[x.operand], depth, &mut best, cache, memo),
            ExprKind::And(a, b) | ExprKind::Or(a, b) => {
                ep_fold_slice(q, &[a, b], depth, &mut best, cache, memo)
            }
            ExprKind::Bin(x) => ep_fold_slice(q, &[x.lhs, x.rhs], depth, &mut best, cache, memo),
            ExprKind::Between(x) => {
                ep_fold_slice(q, &[x.operand, x.lo, x.hi], depth, &mut best, cache, memo)
            }
            ExprKind::Call(c) => ep_fold_args(
                q,
                c.first as u64,
                c.count as u64,
                depth,
                &mut best,
                cache,
                memo,
            ),
            ExprKind::InList(x) => {
                let r = ep_fold_slice(q, &[x.operand], depth, &mut best, cache, memo);
                if r.is_some() {
                    r
                } else {
                    ep_fold_args(
                        q,
                        x.first as u64,
                        x.count as u64,
                        depth,
                        &mut best,
                        cache,
                        memo,
                    )
                }
            }
            ExprKind::SetTest(x) => match set_test_children(q, x) {
                None => {
                    if x.id == u32::MAX {
                        ep_fold_slice(q, &[x.probe], depth, &mut best, cache, memo)
                    } else {
                        return EpMemo::Exact(MAX_EXPR_DEPTH);
                    }
                }
                Some((base, n, visit_probe)) => {
                    let r = if visit_probe {
                        ep_fold_slice(q, &[x.probe], depth, &mut best, cache, memo)
                    } else {
                        None
                    };
                    let lim: u64 = if matches!(x.kind, TestKind::RowListIn(..)) {
                        q.sets[x.id as usize].width as u64
                    } else {
                        n
                    };
                    if r.is_some() {
                        r
                    } else {
                        ep_fold_args(q, base, lim, depth, &mut best, cache, memo)
                    }
                }
            },
            _ => return EpMemo::Exact(0),
        }
    };
    let res = match early {
        Some(r) => r,
        None => EpMemo::Exact(best),
    };
    if matches!(cache, EpCache::On) {
        memo.insert(key, res);
    }
    res
}

pub fn ep_has_func_in(
    q: &Query,
    e: ExprId,
    depth: u32,
    cache: EpCache,
    memo: &mut BTreeMap<EvalKey, EpMemo>,
) -> bool {
    let h: u32 = match ep_height_in(q, e, depth, cache, memo) {
        EpMemo::Exact(v) | EpMemo::AtLeast(v) => v,
    };
    depth >= MAX_EXPR_DEPTH || h >= MAX_EXPR_DEPTH - depth
}

pub fn empty_in_has_ep_func_in(
    q: &Query,
    e: ExprId,
    cache: EpCache,
    memo: &mut BTreeMap<EvalKey, EpMemo>,
) -> bool {
    if e.raw as u64 >= q.exprs.len() as u64 {
        return true;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::InList(x) => ep_has_func_in(q, x.operand, 0, cache, memo),
        ExprKind::SetTest(x) => {
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                return if x.id == u32::MAX {
                    ep_has_func_in(q, x.probe, 0, cache, memo)
                } else {
                    true
                };
            };
            if visit_probe && ep_has_func_in(q, x.probe, 0, cache, memo) {
                return true;
            }
            for k in 0..n {
                if ep_has_func_in(q, q.args[(base + k) as usize], 0, cache, memo) {
                    return true;
                }
            }
            false
        }
        _ => ep_has_func_in(q, e, 0, cache, memo),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AliasMemo {
    pub cls: ExprEvalClass,
    pub rel_depth: u32,
}

/// Per-traversal lazy memo for `expr_eval_class`. Allocates nothing unless a
/// compound node under `.Alias` is entered or `EP_HasFunc` is queried more than
/// once. Scoped to one `coll_drops_sub` value; do not reuse across differing values.
#[derive(Debug)]
pub struct EvalMemo {
    pub ep: BTreeMap<EvalKey, EpMemo>,
    pub alias: BTreeMap<EvalKey, AliasMemo>,
    pub alias_cap: BTreeMap<EvalCapKey, ExprEvalClass>,
    pub ep_calls: u32,
    pub alias_depth: u32,
    pub max_depth: u32,
    pub hit_cap: bool,
}

pub fn eval_memo_new() -> EvalMemo {
    EvalMemo {
        ep: BTreeMap::new(),
        alias: BTreeMap::new(),
        alias_cap: BTreeMap::new(),
        ep_calls: 0,
        alias_depth: 0,
        max_depth: 0,
        hit_cap: false,
    }
}

pub fn expr_kind_is_eval_leaf(kind: ExprKind) -> bool {
    matches!(
        kind,
        ExprKind::Lit(_)
            | ExprKind::Extension(_)
            | ExprKind::Col(_)
            | ExprKind::Rowid
            | ExprKind::Star
            | ExprKind::CmpCol(_)
            | ExprKind::Truth(_)
            | ExprKind::Agg(_)
            | ExprKind::Win(_)
            | ExprKind::Name(_)
    )
}

pub fn eval_ep_cache(memo: &mut EvalMemo) -> EpCache {
    let c = if memo.ep_calls > 0 {
        EpCache::On
    } else {
        EpCache::Off
    };
    memo.ep_calls = memo.ep_calls.saturating_add(1);
    c
}

pub fn eval_slice_has_sub(
    q: &Query,
    xs: &[ExprId],
    coll_drops_sub: bool,
    depth: u32,
    memo: &mut EvalMemo,
) -> bool {
    for &c in xs.iter() {
        if is_sub_bearing(expr_eval_class_in(q, c, false, coll_drops_sub, depth, memo)) {
            return true;
        }
    }
    false
}

pub fn eval_args_has_sub(
    q: &Query,
    base: u64,
    n: u64,
    coll_drops_sub: bool,
    depth: u32,
    memo: &mut EvalMemo,
) -> bool {
    !expr_args_in_bounds(q.args.len() as u64, base, n)
        || eval_slice_has_sub(
            q,
            &(&q.args)[base as usize..(base + n) as usize],
            coll_drops_sub,
            depth,
            memo,
        )
}

pub fn eval_std_child_has_sub(
    q: &Query,
    kind: ExprKind,
    coll_drops_sub: bool,
    depth: u32,
    memo: &mut EvalMemo,
) -> bool {
    match kind {
        ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            eval_slice_has_sub(q, &[x], coll_drops_sub, depth, memo)
        }
        ExprKind::IsNull(x) => eval_slice_has_sub(q, &[x.operand], coll_drops_sub, depth, memo),
        ExprKind::Bin(x) => eval_slice_has_sub(q, &[x.lhs, x.rhs], coll_drops_sub, depth, memo),
        ExprKind::Between(x) => {
            eval_slice_has_sub(q, &[x.operand, x.lo, x.hi], coll_drops_sub, depth, memo)
        }
        ExprKind::Like(x) => {
            eval_slice_has_sub(q, &[x.operand, x.pattern], coll_drops_sub, depth, memo)
                || matches!(x.escape, Some(es) if eval_slice_has_sub(q, &[es], coll_drops_sub, depth, memo))
        }
        ExprKind::InList(x) => {
            !expr_args_in_bounds(q.args.len() as u64, x.first as u64, x.count as u64)
                || eval_slice_has_sub(q, &[x.operand], coll_drops_sub, depth, memo)
                || eval_args_has_sub(
                    q,
                    x.first as u64,
                    x.count as u64,
                    coll_drops_sub,
                    depth,
                    memo,
                )
        }
        ExprKind::Call(c) => eval_args_has_sub(
            q,
            c.first as u64,
            c.count as u64,
            coll_drops_sub,
            depth,
            memo,
        ),
        _ => false,
    }
}

pub fn eval_set_test_class(
    q: &Query,
    e: ExprId,
    x: SetTest,
    has_coll: bool,
    allow_root_coll: bool,
    coll_drops_sub: bool,
    next: u32,
    memo: &mut EvalMemo,
) -> ExprEvalClass {
    if let TestKind::RowListIn(neg, 0) = x.kind {
        return empty_in_class_in(
            q,
            e,
            neg,
            has_coll,
            allow_root_coll,
            coll_drops_sub,
            next,
            memo,
        );
    }
    if !is_pure_row_list_kind(x.kind) {
        return if has_coll && coll_drops_sub {
            ExprEvalClass::Pure
        } else {
            ExprEvalClass::HasSub
        };
    }
    let Some((base, n, visit_probe)) = set_test_children(q, x) else {
        return ExprEvalClass::HasSub;
    };
    if has_coll && coll_drops_sub {
        return ExprEvalClass::Pure;
    }
    let has_s = (visit_probe && eval_slice_has_sub(q, &[x.probe], coll_drops_sub, next, memo))
        || eval_args_has_sub(q, base, n, coll_drops_sub, next, memo);
    if has_s {
        ExprEvalClass::HasSub
    } else {
        ExprEvalClass::Pure
    }
}

pub fn eval_alias(
    q: &Query,
    x: ExprId,
    coll_drops_sub: bool,
    next: u32,
    memo: &mut EvalMemo,
) -> ExprEvalClass {
    memo.alias_depth += 1;
    let cls = expr_eval_class_in(q, x, false, coll_drops_sub, next, memo);
    memo.alias_depth -= 1;
    cls
}

/// Memoize a compound, non-`allow_root_coll` node reached beneath `.Alias`,
/// including shared subtrees under distinct `clone_cond_alias` wrapper spines.
pub fn eval_cached(
    q: &Query,
    e: ExprId,
    node: ExprNode,
    coll_drops_sub: bool,
    depth: u32,
    memo: &mut EvalMemo,
) -> ExprEvalClass {
    let key = if !(node.collate.is_some() && coll_drops_sub)
        && let ExprKind::SetTest(x) = node.kind
        && matches!(x.kind, TestKind::RowListBetween(_))
    {
        row_args_key(q, x, e)
    } else {
        EvalKey::Expr(e.raw)
    };
    if let Some(m) = memo.alias.get(&key).copied()
        && m.rel_depth < MAX_EXPR_DEPTH - depth
    {
        let end_d = depth + m.rel_depth;
        if end_d > memo.max_depth {
            memo.max_depth = end_d;
        }
        return m.cls;
    }
    let ckey = EvalCapKey { key, depth };
    if let Some(cls) = memo.alias_cap.get(&ckey).copied() {
        memo.hit_cap = true;
        return cls;
    }
    let prev_max = memo.max_depth;
    let prev_cap = memo.hit_cap;
    memo.max_depth = depth;
    memo.hit_cap = false;
    let cls = expr_eval_class_body(q, e, node, false, coll_drops_sub, depth, memo);
    let sub_cap = memo.hit_cap;
    let sub_max = memo.max_depth;
    if sub_cap {
        memo.alias_cap.insert(ckey, cls);
    } else {
        memo.alias.insert(
            key,
            AliasMemo {
                cls,
                rel_depth: sub_max - depth,
            },
        );
    }
    memo.max_depth = if prev_max > sub_max {
        prev_max
    } else {
        sub_max
    };
    memo.hit_cap = prev_cap || sub_cap;
    cls
}
