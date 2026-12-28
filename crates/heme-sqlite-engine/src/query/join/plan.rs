use crate::*;

#[derive(Clone, Copy, Debug)]
pub enum ReadyKeyMode {
    CountOnly,
    Collect,
}

/// Counts unassigned source-bearing conjuncts ready once `s` is placed. When `mode` is `.Collect`, appends each
/// distinct equi-join key to `keys` and calls `on_key` with its conjunct index.
#[inline]
pub fn collect_ready_equi_keys(
    q: &Query,
    t: TableRef<'_>,
    s: u64,
    start: u64,
    placed: &[bool],
    conjuncts: &[Conjunct],
    assigned: &[bool],
    mode: ReadyKeyMode,
    keys: &mut Vec<JoinKey>,
    mut on_key: impl FnMut(u64),
) -> u64 {
    let mut preds: u64 = 0;
    for ci in 0..conjuncts.len() as u64 {
        if assigned[ci as usize] || conjuncts[ci as usize].srcs.is_empty() {
            continue;
        }
        if !conjunct_ready(&conjuncts[ci as usize].srcs, placed, s) {
            continue;
        }
        preds += 1;
        if matches!(mode, ReadyKeyMode::Collect)
            && let Some(key) = equi_key(q, t, s, start, placed, conjuncts[ci as usize].expr)
            && push_unique_join_key(key, keys)
        {
            on_key(ci);
        }
    }
    preds
}

pub fn pick_inner_step(
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    ests: &[SourceEstimate],
    conjuncts: &[Conjunct],
    assigned: &[bool],
    placed: &[bool],
    k: u64,
    outer_est: u64,
) -> CandScore {
    let n = ids.len() as u64;
    let mut has_best = false;
    let mut best_score = CandScore {
        tier: 0,
        probe_rank: 0,
        equi: 0,
        rows: 0,
        preds: 0,
        source: 0,
    };
    for s in 0..n {
        if placed[s as usize] || cross_blocked(q, placed, s) {
            continue;
        }
        let rows = ests[s as usize].est_rows;
        let mut cand_keys: Vec<JoinKey> = Vec::new();
        let tidx = env.tables[ids[s as usize] as usize].outer;
        let hint = &q.sources[s as usize].hint;
        let mode = if k > 0 {
            ReadyKeyMode::Collect
        } else {
            ReadyKeyMode::CountOnly
        };
        let preds = collect_ready_equi_keys(
            q,
            t,
            s,
            starts[s as usize],
            placed,
            conjuncts,
            assigned,
            mode,
            &mut cand_keys,
            |_| {},
        );
        let equi = cand_keys.len() as u64;
        let cand_rank: u64 = if k > 0
            && equi > 0
            && let Some(ti) = tidx
        {
            match find_best_join_probe(schema, &schema.tables[ti as usize], hint, &cand_keys) {
                Some(pm) => {
                    if should_use_join_probe(pm, equi, outer_est, rows) {
                        probe_match_score(pm)
                    } else {
                        0
                    }
                }
                None => 0,
            }
        } else {
            0
        };
        let tier: u64 = if rows == 0 {
            0
        } else if k > 0 && cand_rank > 0 {
            1
        } else if rows <= 1 && equi > 0 {
            2
        } else if rows <= 1 && preds > 0 {
            3
        } else if rows <= 1 {
            4
        } else if equi > 0 {
            5
        } else if preds > 0 {
            6
        } else {
            7
        };
        let score = CandScore {
            tier,
            probe_rank: cand_rank,
            equi,
            rows,
            preds,
            source: s,
        };
        if !has_best || better_candidate(score, best_score) {
            has_best = true;
            best_score = score;
        }
    }
    best_score
}

/// Checks whether the greedy order starting at `first > 0` actually probes
/// unmaterialized source 0 via `ProbeRowid` or `ProbeIndex` without reading
/// pages or mutating planner state.
pub fn order_probes_source_zero(
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    ests: &[SourceEstimate],
    conjuncts: &[Conjunct],
    first: u64,
) -> Result<bool, Error> {
    if env.tables[ids[0] as usize].outer.is_none() {
        return Ok(true);
    }
    let n = ids.len() as u64;
    let mut placed = vec![false; n as usize];
    let mut assigned = Vec::with_capacity(conjuncts.len());
    for ci in 0..conjuncts.len() as u64 {
        assigned.push(conjuncts[ci as usize].assigned);
    }
    let mut outer_est: u64 = 1;
    for k in 0..n {
        let score = if k == 0 {
            CandScore {
                tier: 0,
                probe_rank: 0,
                equi: 0,
                rows: 0,
                preds: 0,
                source: first,
            }
        } else {
            pick_inner_step(
                q, t, schema, env, ids, starts, ests, conjuncts, &assigned, &placed, k, outer_est,
            )
        };
        let s = score.source;
        let inner_est = ests[s as usize].est_rows;
        if k == 0 {
            outer_est = limit_cap_est(q, inner_est.max(1));
        } else {
            let mut step_keys: Vec<JoinKey> = Vec::new();
            let _ = collect_ready_equi_keys(
                q,
                t,
                s,
                starts[s as usize],
                &placed,
                conjuncts,
                &assigned,
                ReadyKeyMode::Collect,
                &mut step_keys,
                |_| {},
            );
            let idx_step = if !step_keys.is_empty()
                && let Some(ti) = env.tables[ids[s as usize] as usize].outer
            {
                try_build_index_step_many(
                    q,
                    schema,
                    ti,
                    &q.sources[s as usize].hint,
                    &step_keys,
                    &[],
                    ProbeOn::None,
                    outer_est,
                    inner_est,
                )?
            } else {
                None
            };
            if s == 0 {
                return Ok(idx_step.is_some());
            }
            let joined: u64 = match &idx_step {
                Some((step, _)) => next_outer_est(outer_est, inner_est, step, false),
                None => {
                    if !step_keys.is_empty() {
                        outer_est.saturating_mul(2).min(outer_est.max(inner_est))
                    } else {
                        outer_est.saturating_mul(inner_est.max(1))
                    }
                }
            };
            outer_est = limit_cap_est(q, MAX_EST_ROWS.min(joined.max(1)));
        }
        placed[s as usize] = true;
        for ci in 0..conjuncts.len() as u64 {
            if !assigned[ci as usize] && conjunct_ready(&conjuncts[ci as usize].srcs, &placed, s) {
                assigned[ci as usize] = true;
            }
        }
    }
    Ok(false)
}

/// Builds the greedy inner-join plan from `forced_first`. When
/// `require_probe_zero` is true, returns `.None` before materializing an
/// unmaterialized source 0 so the caller can roll back and stream it first.
pub fn plan_inner_order(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    widths: &[u64],
    scans: &[SourceScan],
    ests: &mut Vec<SourceEstimate>,
    base_plan: Plan,
    conjuncts: &mut Vec<Conjunct>,
    single_ids_by_src: &[Vec<u64>],
    single_exprs_by_src: &[Vec<ExprId>],
    kept: &mut Vec<Kept>,
    is_packed_mat: &[bool],
    forced_first: Option<u64>,
    require_probe_zero: bool,
    tail_where: TailWhere,
    retained: &mut u64,
    tuple: &mut Tuple,
    tmp: &mut Bytes,
) -> Result<Option<InnerPlan>, Error> {
    let n = ids.len() as u64;
    let mut plan = base_plan;
    let mut placed = vec![false; n as usize];
    let mut assigned = Vec::with_capacity(conjuncts.len());
    for ci in 0..conjuncts.len() as u64 {
        assigned.push(conjuncts[ci as usize].assigned);
    }
    let mut steps = Vec::with_capacity(n as usize);
    let mut outer_est: u64 = 1;
    for k in 0..n {
        let best_score = if k == 0
            && let Some(first) = forced_first
        {
            CandScore {
                tier: 0,
                probe_rank: 0,
                equi: 0,
                rows: 0,
                preds: 0,
                source: first,
            }
        } else {
            pick_inner_step(
                q, t, schema, env, ids, starts, ests, conjuncts, &assigned, &placed, k, outer_est,
            )
        };
        let s = best_score.source;
        let id = ids[s as usize];
        let tidx = env.tables[id as usize].outer;
        let is_outer_stream = k == 0 && tidx.is_some();
        let use_keep = kept[s as usize].active;
        let mut stripped_cis: Vec<u64> = Vec::new();
        let (mut packed, mut packed_locals) = if is_packed_mat[s as usize] {
            step_packing(&scans[s as usize])
        } else {
            (false, Vec::new())
        };
        let mut step_keys: Vec<JoinKey> = Vec::new();
        let mut step_cis: Vec<u64> = Vec::new();
        if !is_outer_stream && k > 0 {
            let _ = collect_ready_equi_keys(
                q,
                t,
                s,
                starts[s as usize],
                &placed,
                conjuncts,
                &assigned,
                ReadyKeyMode::Collect,
                &mut step_keys,
                |ci| step_cis.push(ci),
            );
        }
        let step = if is_outer_stream {
            JoinStep::Walk(Residual::None)
        } else if !step_keys.is_empty() {
            let idx_step = if let Some(ti) = tidx {
                try_build_index_step_many(
                    q,
                    schema,
                    ti,
                    &q.sources[s as usize].hint,
                    &step_keys,
                    &[],
                    ProbeOn::None,
                    outer_est,
                    ests[s as usize].est_rows,
                )?
            } else {
                None
            };
            if let Some((built, stripped)) = idx_step {
                let sec_inline = tail_where == TailWhere::Inline && is_secondary_index_step(&built);
                for &ki in stripped.iter() {
                    let ci = step_cis[ki as usize];
                    if !(sec_inline && conjuncts[ci as usize].from_where) {
                        stripped_cis.push(ci);
                    }
                }
                built
            } else {
                if require_probe_zero && s == 0 && tidx.is_some() {
                    return Ok(None);
                }
                if tidx.is_some() {
                    let (count, filtered, pk_flag, pk_locs) = materialize_src(
                        p,
                        q,
                        t,
                        schema,
                        env,
                        ids,
                        s,
                        starts[s as usize],
                        &scans[s as usize],
                        &ests[s as usize].access,
                        &single_exprs_by_src[s as usize],
                        retained,
                        tuple,
                        tmp,
                    )?;
                    if filtered {
                        for &sci in single_ids_by_src[s as usize].iter() {
                            assigned[sci as usize] = true;
                        }
                    }
                    if count == 0 {
                        return Ok(Some(InnerPlan {
                            steps: Vec::new(),
                            plan,
                            empty: true,
                        }));
                    }
                    ests[s as usize].est_rows = count;
                    packed = pk_flag;
                    packed_locals = pk_locs;
                }
                let pkeys = pack_join_keys(&step_keys, packed, &packed_locals)?;
                let (built, stripped) = build_probe_with_keys(
                    q,
                    &pkeys,
                    &[],
                    &env.tables[id as usize],
                    &kept[s as usize].rows,
                    use_keep,
                    ProbeOn::None,
                    env.hash_key,
                    retained,
                )?;
                for &ki in stripped.iter() {
                    stripped_cis.push(step_cis[ki as usize]);
                }
                if use_keep {
                    *retained -= kept[s as usize].rows.len() as u64 * 8;
                    kept[s as usize].rows.clear();
                }
                plan = Plan::HashJoin;
                built
            }
        } else if use_keep {
            JoinStep::WalkRows(std::mem::take(&mut kept[s as usize].rows), Residual::None)
        } else {
            if require_probe_zero && s == 0 && tidx.is_some() {
                return Ok(None);
            }
            if tidx.is_some() {
                let (count, filtered, pk_flag, pk_locs) = materialize_src(
                    p,
                    q,
                    t,
                    schema,
                    env,
                    ids,
                    s,
                    starts[s as usize],
                    &scans[s as usize],
                    &ests[s as usize].access,
                    &single_exprs_by_src[s as usize],
                    retained,
                    tuple,
                    tmp,
                )?;
                if filtered {
                    for &sci in single_ids_by_src[s as usize].iter() {
                        assigned[sci as usize] = true;
                    }
                }
                if count == 0 {
                    return Ok(Some(InnerPlan {
                        steps: Vec::new(),
                        plan,
                        empty: true,
                    }));
                }
                ests[s as usize].est_rows = count;
                packed = pk_flag;
                packed_locals = pk_locs;
            }
            JoinStep::Walk(Residual::None)
        };
        if k == 0 {
            outer_est = limit_cap_est(q, ests[s as usize].est_rows.max(1));
        } else {
            outer_est = limit_cap_est(
                q,
                next_outer_est(outer_est, ests[s as usize].est_rows, &step, false),
            );
        }
        placed[s as usize] = true;
        let mut on_filters: Vec<ExprId> = Vec::new();
        for ci in 0..conjuncts.len() as u64 {
            if assigned[ci as usize] {
                continue;
            }
            if !conjunct_ready(&conjuncts[ci as usize].srcs, &placed, s) {
                continue;
            }
            assigned[ci as usize] = true;
            if contains_u64(&stripped_cis, ci) {
                continue;
            }
            if tail_where == TailWhere::Defer && k + 1 == n && conjuncts[ci as usize].from_where {
                continue;
            }
            on_filters.push(conjuncts[ci as usize].expr);
        }
        steps.push(StepPlan {
            source: s,
            start: starts[s as usize],
            width: widths[s as usize],
            packed,
            packed_locals,
            step,
            on_filters,
            post_filters: Vec::new(),
        });
    }
    for ci in 0..conjuncts.len() as u64 {
        conjuncts[ci as usize].assigned = assigned[ci as usize];
    }
    Ok(Some(InnerPlan {
        steps,
        plan,
        empty: false,
    }))
}

#[derive(Clone, Copy, Debug)]
pub enum EstScope {
    None,
    OuterOnly,
    All,
}

pub fn collect_estimates(
    p: &mut Pager,
    q: &Query,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    widths: &[u64],
    src_conj: &[Conjunct],
    scope: EstScope,
    ests: &mut Vec<SourceEstimate>,
) -> Result<(), Error> {
    collect_estimates_in(
        p,
        q,
        TableRef {
            cols: &[],
            rowid_alias: None,
            root: 0,
            without_rowid: false,
            generated: None,
        },
        schema,
        env,
        ids,
        starts,
        widths,
        src_conj,
        scope,
        ests,
    )
}

pub fn collect_estimates_in(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    widths: &[u64],
    src_conj: &[Conjunct],
    scope: EstScope,
    ests: &mut Vec<SourceEstimate>,
) -> Result<(), Error> {
    for s in 0..ids.len() as u64 {
        if let Some(tidx) = env.tables[ids[s as usize] as usize].outer {
            let mut sexprs: Vec<ExprId> = Vec::new();
            let push_single = match scope {
                EstScope::All => true,
                EstScope::OuterOnly => s == 0,
                EstScope::None => false,
            };
            if push_single {
                for ci in 0..src_conj.len() as u64 {
                    if src_conj[ci as usize].srcs.len() == 1 && src_conj[ci as usize].srcs[0] == s {
                        sexprs.push(src_conj[ci as usize].expr);
                    }
                }
            }
            ests.push(plan_src_access(
                p,
                q,
                t,
                schema,
                tidx,
                &q.sources[s as usize].hint,
                starts[s as usize],
                widths[s as usize],
                &sexprs,
            )?);
        } else {
            let rows = env.tables[ids[s as usize] as usize].rows.len() as u64;
            ests.push(SourceEstimate {
                access: SourceAccess::Materialized(rows),
                table_rows: rows,
                est_rows: rows,
                selective: rows <= 1,
            });
        }
    }
    Ok(())
}

pub const ACCESS_FULL_TABLE: u8 = 0;

pub const ACCESS_ROWID_POINT: u8 = 1;

pub const ACCESS_ROWID_RANGE: u8 = 2;

pub const ACCESS_INDEX_UNIQUE_EQ: u8 = 3;

pub const ACCESS_INDEX_EQ: u8 = 4;

pub const ACCESS_INDEX_CLOSED_RANGE: u8 = 5;

pub const ACCESS_INDEX_OPEN_RANGE: u8 = 6;

pub const ACCESS_INVALID: u8 = 255;

#[derive(Debug)]
pub struct CachedJoinSteps {
    pub steps: Vec<StepPlan>,
    pub plan: Plan,
    pub snap_id: Epoch,
    pub mutation: Epoch,
    pub lease_id: Epoch,
    pub schema_epoch: Epoch,
    pub saved_limit: Option<u64>,
    pub saved_offset: u64,
    pub outer_source: u64,
    pub outer_table_idx: u64,
    pub outer_has_param: bool,
    pub outer_fixed_access: SourceAccess,
    pub outer_table_rows: u64,
    pub outer_est_rows: u64,
    pub outer_selective: bool,
    pub outer_access_kind: u8,
    pub outer_index_root: u32,
    pub outer_exprs: Vec<ExprId>,
    pub outer_indexes: Vec<u64>,
    pub filter_done: bool,
    pub outer_fast_kind: u8,
    pub outer_fast_e0: u32,
    pub outer_fast_e1: u32,
    pub outer_fast_span: u64,
}

/// Bound multi-table base-relation SELECT plan owned by one prepared statement,
/// invalidated automatically whenever the statement's `SchemaStamp` changes.
#[derive(Debug)]
pub struct JoinPlan {
    pub query: Query,
    pub cols: Vec<ColSpec>,
    pub starts: Vec<u64>,
    pub widths: Vec<u64>,
    pub table_idxs: Vec<u64>,
    pub table_roots: Vec<u32>,
    pub scans: Vec<SourceScan>,
    pub has_operand: Vec<bool>,
    pub has_left: bool,
    pub has_clock_default: bool,
    pub base_lits_len: u64,
    pub base_limit: Option<u64>,
    pub base_offset: u64,
    pub base_bad_limit: Option<u64>,
    pub base_bad_limit_zero: bool,
    pub base_skip_proj: u64,
    pub cached: Option<Box<CachedJoinSteps>>,
    pub cached_alt: Option<Box<CachedJoinSteps>>,
    pub tuple: Tuple,
    pub probes: Vec<ProbeState>,
    pub outer_walk: TableCursor,
    pub acc: Vec<Acc>,
}

pub fn mark_has_operand(q: &Query, id: ExprId, depth: u32, state: &mut Vec<u8>) -> bool {
    let idx = id.raw as u64;
    if depth >= MAX_EXPR_DEPTH || idx >= state.len() as u64 || idx >= q.exprs.len() as u64 {
        return true;
    }
    let cur = state[idx as usize];
    if cur == 1 {
        return false;
    }
    if cur == 2 || cur == 3 {
        return true;
    }
    state[idx as usize] = 3;
    let next: u32 = depth + 1;
    let hit = match q.exprs[idx as usize].kind {
        ExprKind::Extension(_) => true,
        ExprKind::Lit(_)
        | ExprKind::Truth(_)
        | ExprKind::Col(_)
        | ExprKind::Rowid
        | ExprKind::CmpCol(_)
        | ExprKind::Star => false,
        ExprKind::Neg(x) | ExprKind::Not(x) | ExprKind::Alias(x) | ExprKind::Positive(x) => {
            mark_has_operand(q, x, next, state)
        }
        ExprKind::Bin(b) => {
            mark_has_operand(q, b.lhs, next, state) || mark_has_operand(q, b.rhs, next, state)
        }
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            mark_has_operand(q, a, next, state) || mark_has_operand(q, b, next, state)
        }
        ExprKind::IsNull(x) => mark_has_operand(q, x.operand, next, state),
        ExprKind::Between(x) => {
            mark_has_operand(q, x.operand, next, state)
                || mark_has_operand(q, x.lo, next, state)
                || mark_has_operand(q, x.hi, next, state)
        }
        ExprKind::Like(x) => {
            mark_has_operand(q, x.operand, next, state)
                || mark_has_operand(q, x.pattern, next, state)
                || matches!(x.escape, Some(esc) if mark_has_operand(q, esc, next, state))
        }
        ExprKind::InList(x) => {
            let mut found = mark_has_operand(q, x.operand, next, state);
            if !found {
                for k in 0..x.count as u64 {
                    if mark_has_operand(q, q.args[(x.first as u64 + k) as usize], next, state) {
                        found = true;
                        break;
                    }
                }
            }
            found
        }
        ExprKind::Call(x) => 'find_1: {
            for k in 0..x.count as u64 {
                if mark_has_operand(q, q.args[(x.first as u64 + k) as usize], next, state) {
                    break 'find_1 true;
                }
            }
            false
        }
        _ => true,
    };
    state[idx as usize] = if hit { 2 } else { 1 };
    hit
}

pub fn compute_has_operand(q: &Query) -> Vec<bool> {
    if q.operands.is_empty() {
        return Vec::new();
    }
    let n = q.exprs.len() as u64;
    let mut state = vec![0; n as usize];
    let mut out = Vec::with_capacity(n as usize);
    for i in 0..n {
        out.push(mark_has_operand(q, expr_id(i), 0, &mut state));
    }
    out
}

#[inline]
pub fn expr_has_op(has_operand: &[bool], e: ExprId) -> bool {
    !has_operand.is_empty()
        && (e.raw as u64 >= has_operand.len() as u64 || has_operand[e.raw as usize])
}

#[derive(Debug)]
pub struct CompiledJoin {
    pub columns: Vec<ColSpec>,
    pub plan: Option<JoinPlan>,
}

pub fn may_join_plan(q: &Query, schema: &Schema) -> bool {
    if q.sources.len() < 2 || !q.arms.is_empty() || !q.ctes.is_empty() {
        return false;
    }
    if !q.subqueries.is_empty()
        || has_win_syntax(q)
        || !q.value_rows.is_empty()
        || !q.sets.is_empty()
        || q.outer.is_some()
    {
        return false;
    }
    for i in 0..q.sources.len() as u64 {
        if !q.sources[i as usize].sql.is_empty()
            || !matches!(q.sources[i as usize].tvf_kind, TvfKind::None)
            || matches!(q.sources[i as usize].hint, IndexHint::Force(_))
        {
            return false;
        }
        if schema.table_index(&q.sources[i as usize].name).is_none() {
            return false;
        }
    }
    true
}

pub fn has_risky_param_between(t: TableRef<'_>, q: &Query) -> bool {
    if q.operands.is_empty() {
        return false;
    }
    let mut checked_ops = false;
    let mut was_operand: Vec<bool> = Vec::new();
    for &node in q.exprs.iter() {
        if matches!(node.kind, ExprKind::Between(_))
            && (node.hint & (EXPR_HINT_BET_TRUE | EXPR_HINT_BET_FALSE)) != 0
        {
            if !checked_ops {
                checked_ops = true;
                was_operand = build_operand_mask(q);
            }
            let mut strict_budget: u64 = 0;
            if between_has_indexed_risk(t, q, node, false, &was_operand, &mut strict_budget) {
                return true;
            }
        }
    }
    false
}

/// Bind a base-table multi-source SELECT once during prepare, keeping operand
/// sites as `.Extension` until each execution substitutes live bindings.
pub fn compile_join_read(p: &Pager, schema: &Schema, mut q: Query) -> Result<CompiledJoin, Error> {
    let n = q.sources.len() as u64;
    let pages = page_count(p);
    let mut cols: Vec<ColSpec> = Vec::new();
    let mut starts = Vec::with_capacity(n as usize);
    let mut widths = Vec::with_capacity(n as usize);
    let mut table_idxs = Vec::with_capacity(n as usize);
    let mut table_roots = Vec::with_capacity(n as usize);
    let mut has_left = false;
    let mut has_clock_default = false;
    for i in 0..n {
        let Some(tidx) = schema.table_index(&q.sources[i as usize].name) else {
            return Err(Error::NotFound);
        };
        let table = &schema.tables[tidx as usize];
        if table.cols.is_empty() {
            return Err(Error::Unsupported);
        }
        if table.root < 2 || table.root as u64 > pages {
            return Err(Error::Corrupt);
        }
        q.sources[i as usize].is_main_table = true;
        q.sources[i as usize].is_base_table = true;
        if matches!(q.sources[i as usize].join, JoinKind::Left) {
            has_left = true;
        }
        for col in table.cols.iter() {
            if matches!(
                col.dflt,
                Dflt::CurrentDate | Dflt::CurrentTime | Dflt::CurrentTimestamp
            ) {
                has_clock_default = true;
            }
        }
        let desc = table_description(table, !table.without_rowid);
        let start = cols.len() as u64;
        let w = desc.cols.len() as u64;
        cols.reserve(w as usize);
        for k in 0..w {
            let c = &desc.cols[k as usize];
            let mut copy_col = result_column(c.name.clone(), c.affinity, c.coll, cols.len() as u64);
            copy_col.decl = c.decl.clone();
            copy_col.integer_pk = c.integer_pk;
            copy_col.has_coll = c.has_coll;
            if c.generated_virtual {
                copy_col.generated_virtual = true;
                copy_col.slot = -1;
            }
            copy_col.visibility = c.visibility;
            copy_col.source = i as u32;
            cols.push(copy_col);
        }
        if cols.len() > 32_767 {
            return Err(Error::ResourceLimit);
        }
        lower_using(&mut q, false, i, start, &mut cols)?;
        starts.push(start);
        widths.push(w);
        table_idxs.push(tidx);
        table_roots.push(table.root);
    }
    let total_cols = cols.len() as u64;
    let t = TableRef {
        cols: &cols,
        rowid_alias: None,
        root: 0,
        without_rowid: false,
        generated: None,
    };
    q.sql = live_sql(p);
    bind_query(&mut q, t)?;
    reject_indexed_between(t, &q)?;
    let mut described = relation();
    describe(&q, t, &mut described);
    watch_lease(p)?;
    let bad_on = 'find_2: {
        for i in 0..n {
            if let Some(e) = q.sources[i as usize].on
                && q.facts[e.raw as usize].need > starts[i as usize] + widths[i as usize]
            {
                break 'find_2 true;
            }
        }
        false
    };
    if bad_on || has_risky_param_between(t, &q) {
        return Ok(CompiledJoin {
            columns: described.cols,
            plan: None,
        });
    }
    q.stepped = true;
    q.stream = false;
    q.need_cmp = q.need;
    q.resident = resident_slots(&q, t);
    if q.order.is_empty() && !q.distinct && !has_win(&q) && q.offset > 0 && q.skip_proj == 0 {
        q.skip_proj = q.offset;
    }
    let mut scans = Vec::with_capacity(n as usize);
    for i in 0..n {
        scans.push(build_source_scan(
            &q,
            &schema.tables[table_idxs[i as usize] as usize],
            starts[i as usize],
            widths[i as usize],
        )?);
    }
    strip_plan_query(&mut q);
    let has_operand = compute_has_operand(&q);
    let base_lits_len = q.lits.len() as u64;
    let base_limit = q.limit;
    let base_offset = q.offset;
    let base_bad_limit = q.bad_limit;
    let base_bad_limit_zero = q.bad_limit_zero;
    let base_skip_proj = q.skip_proj;
    let sql_state = q.sql;
    let mut direct_cols: Vec<u32> = Vec::new();
    if !q.has_agg
        && !has_win(&q)
        && !q.stream
        && q.order.is_empty()
        && !q.distinct
        && !q.cols.is_empty()
    {
        let all_direct = 'find_3: {
            for j in 0..q.cols.len() as u64 {
                if let ExprKind::Col(ci) = q.exprs[q.cols[j as usize].expr.raw as usize].kind
                    && ci != ROWID_COL
                    && (ci as u64) < total_cols
                {
                    direct_cols.push(ci);
                } else {
                    break 'find_3 false;
                }
            }
            true
        };
        if !all_direct {
            direct_cols.clear();
        }
    }
    let mut probes = Vec::with_capacity(n as usize);
    for _ in 0..n {
        probes.push(empty_probe_state());
    }
    let jp = JoinPlan {
        query: q,
        cols,
        starts,
        widths,
        table_idxs,
        table_roots,
        scans,
        has_operand,
        has_left,
        has_clock_default,
        base_lits_len,
        base_limit,
        base_offset,
        base_bad_limit,
        base_bad_limit_zero,
        base_skip_proj,
        cached: None,
        tuple: Tuple {
            values: vec![Val::Null; total_cols as usize],
            bytes: Bytes::new(),
            key: Bytes::new(),
            sql: sql_state,
            direct_cols,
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
        },
        probes,
        outer_walk: idle_walk(),
        cached_alt: None,
        acc: Vec::new(),
    };
    Ok(CompiledJoin {
        columns: described.cols,
        plan: Some(jp),
    })
}

#[inline]
pub fn index_access_is_closed(ia: &IndexAccess) -> bool {
    match ia {
        IndexAccess::All => false,
        IndexAccess::Bounded(_, _, b) => b.equal || (b.lo.is_some() && b.hi.is_some()),
        IndexAccess::Composite(s) => s.has_range && s.range_lo.is_some() && s.range_hi.is_some(),
    }
}

#[inline]
pub fn access_kind_and_root(access: &SourceAccess) -> (u8, u32) {
    match access {
        SourceAccess::FullTable => (ACCESS_FULL_TABLE, 0),
        SourceAccess::RowidPoint(_) => (ACCESS_ROWID_POINT, 0),
        SourceAccess::RowidRange(_) => (ACCESS_ROWID_RANGE, 0),
        SourceAccess::IndexScan(ip, unique_eq, has_eq) => {
            let kind: u8 = if *unique_eq {
                ACCESS_INDEX_UNIQUE_EQ
            } else if *has_eq {
                ACCESS_INDEX_EQ
            } else if index_access_is_closed(&ip.access) {
                ACCESS_INDEX_CLOSED_RANGE
            } else {
                ACCESS_INDEX_OPEN_RANGE
            };
            (kind, ip.root)
        }
        SourceAccess::Empty | SourceAccess::Materialized(_) => (ACCESS_INVALID, 0),
    }
}

pub fn eval_cached_outer_est(
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    cs: &CachedJoinSteps,
    starts: &[u64],
    widths: &[u64],
) -> SourceEstimate {
    let s0 = cs.outer_source;
    let tidx = cs.outer_table_idx;
    let table = &schema.tables[tidx as usize];
    let exprs = &cs.outer_exprs;
    if has_null_outer_conjunct(q, t, exprs) {
        return SourceEstimate {
            access: SourceAccess::Empty,
            table_rows: 0,
            est_rows: 0,
            selective: true,
        };
    }
    let range =
        extract_src_rowid_range(q, t, table, starts[s0 as usize], widths[s0 as usize], exprs);
    if range.lo > range.hi {
        return SourceEstimate {
            access: SourceAccess::Empty,
            table_rows: 0,
            est_rows: 0,
            selective: true,
        };
    }
    if range.lo == range.hi {
        return SourceEstimate {
            access: SourceAccess::RowidPoint(range.lo),
            table_rows: 1,
            est_rows: 1,
            selective: true,
        };
    }
    // Captured RowidPoint did not read estimate_table_rows (table_rows was 1);
    // any non-Empty, non-RowidPoint access misses the cache and runs fresh planning.
    if cs.outer_access_kind == ACCESS_ROWID_POINT
        || (cs.outer_access_kind == ACCESS_ROWID_RANGE
            && range.lo == i64::MIN
            && range.hi == i64::MAX)
    {
        return SourceEstimate {
            access: SourceAccess::FullTable,
            table_rows: 0,
            est_rows: 0,
            selective: false,
        };
    }
    if cs.outer_table_rows == 0 {
        return SourceEstimate {
            access: SourceAccess::Empty,
            table_rows: 0,
            est_rows: 0,
            selective: true,
        };
    }
    plan_src_access_with_rows(
        q,
        t,
        schema,
        tidx,
        table,
        &q.sources[s0 as usize].hint,
        starts[s0 as usize],
        exprs,
        range,
        cs.outer_table_rows,
        &cs.outer_indexes,
        true,
    )
}

pub fn bin_eq_param_raw(q: &Query, ce: ExprId, col: u32) -> Option<u32> {
    if let ExprKind::Bin(bn) = q.exprs[ce.raw as usize].kind
        && bn.op == CMP_EQ
    {
        if let ExprKind::Col(c) = q.exprs[bn.lhs.raw as usize].kind
            && c == col
            && matches!(q.facts[bn.rhs.raw as usize].aff, Affinity::None)
            && q.exprs[bn.rhs.raw as usize].collate.is_none()
        {
            return Some(bn.rhs.raw);
        }
        if let ExprKind::Col(c) = q.exprs[bn.rhs.raw as usize].kind
            && c == col
            && matches!(q.facts[bn.lhs.raw as usize].aff, Affinity::None)
            && q.exprs[bn.lhs.raw as usize].collate.is_none()
        {
            return Some(bn.lhs.raw);
        }
    }
    None
}

pub fn classify_outer_fast(
    q: &Query,
    t: TableRef<'_>,
    table: &Table,
    start: u64,
    width: u64,
    outer_kind: u8,
    est0: &SourceEstimate,
    outer_conj: &[ExprId],
    outer_indexes: &[u64],
) -> (u8, u32, u32, u64) {
    if outer_conj.len() != 1 || table.without_rowid {
        return (0, 0, 0, 0);
    }
    let ce = outer_conj[0];
    if outer_kind == ACCESS_ROWID_POINT {
        if let Some(x) = as_col_lit_cmp(q, t, ce)
            && x.op == CMP_EQ
        {
            let cu = x.col as u64;
            if cu >= start
                && cu < start + width
                && is_src_rowid_local(table, cu - start)
                && let Some(eraw) = bin_eq_param_raw(q, ce, x.col)
            {
                return (1, eraw, 0, 0);
            }
        } else if let ExprKind::Between(bt) = q.exprs[ce.raw as usize].kind
            && !bt.negated
            && let ExprKind::Col(c) = q.exprs[bt.operand.raw as usize].kind
        {
            let cu = c as u64;
            if cu >= start
                && cu < start + width
                && is_src_rowid_local(table, cu - start)
                && matches!(q.facts[bt.operand.raw as usize].aff, Affinity::Integer)
            {
                return (5, bt.lo.raw, bt.hi.raw, 0);
            }
        }
    } else if outer_kind == ACCESS_ROWID_RANGE {
        if let ExprKind::Between(bt) = q.exprs[ce.raw as usize].kind
            && !bt.negated
            && let ExprKind::Col(c) = q.exprs[bt.operand.raw as usize].kind
        {
            let cu = c as u64;
            if cu >= start
                && cu < start + width
                && is_src_rowid_local(table, cu - start)
                && matches!(q.facts[bt.operand.raw as usize].aff, Affinity::Integer)
            {
                return (2, bt.lo.raw, bt.hi.raw, 0);
            }
        }
    } else if (outer_kind == ACCESS_INDEX_EQ || outer_kind == ACCESS_INDEX_UNIQUE_EQ)
        && outer_indexes.len() == 1
        && est0.table_rows > 0
    {
        if let SourceAccess::IndexScan(ip, _, _) = est0.access
            && let IndexAccess::Bounded(key, aff, b) = ip.access
            && b.equal
            && !matches!(aff, Affinity::Real | Affinity::Text)
        {
            let gcol = (start + 1 + key.column as u64) as u32;
            if let Some(x) = as_col_lit_cmp(q, t, ce)
                && x.op == CMP_EQ
                && x.col == gcol
                && x.coll == key.coll
                && x.aff == aff
                && let Some(eraw) = bin_eq_param_raw(q, ce, gcol)
            {
                return (3, eraw, 0, 0);
            }
        }
    } else if outer_kind == ACCESS_INDEX_CLOSED_RANGE
        && outer_indexes.len() == 1
        && est0.table_rows > 0
        && let SourceAccess::IndexScan(ip, _, _) = est0.access
        && let IndexAccess::Bounded(key, aff, b) = ip.access
        && !b.equal
        && !matches!(aff, Affinity::Real | Affinity::Text)
        && let Some(le) = b.lo
        && let Some(he) = b.hi
        && le.inclusive
        && he.inclusive
        && let Val::Int(lv) = le.value
        && let Val::Int(hv) = he.value
        && lv < hv
    {
        let gcol = (start + 1 + key.column as u64) as u32;
        if let ExprKind::Between(bt) = q.exprs[ce.raw as usize].kind
            && !bt.negated
            && let ExprKind::Col(c) = q.exprs[bt.operand.raw as usize].kind
            && c == gcol
            && q.facts[bt.operand.raw as usize].aff == aff
            && comparison_coll(q, bt.operand, bt.lo) == key.coll
            && comparison_coll(q, bt.operand, bt.hi) == key.coll
            && matches!(q.facts[bt.lo.raw as usize].aff, Affinity::None)
            && matches!(q.facts[bt.hi.raw as usize].aff, Affinity::None)
        {
            return (4, bt.lo.raw, bt.hi.raw, (hv as u64).wrapping_sub(lv as u64));
        }
    }
    (0, 0, 0, 0)
}

#[inline]
pub fn eval_cached_outer_fast(q: &Query, cs: &CachedJoinSteps) -> Option<SourceEstimate> {
    let fk = cs.outer_fast_kind;
    if fk == 0 {
        return None;
    }
    if fk == 1 {
        match q.exprs[cs.outer_fast_e0 as u64 as usize].kind {
            ExprKind::Lit(Val::Int(v)) => {
                return Some(SourceEstimate {
                    access: SourceAccess::RowidPoint(v),
                    table_rows: 1,
                    est_rows: 1,
                    selective: true,
                });
            }
            ExprKind::Lit(Val::Null) => {
                return Some(SourceEstimate {
                    access: SourceAccess::Empty,
                    table_rows: 0,
                    est_rows: 0,
                    selective: true,
                });
            }
            _ => return None,
        }
    }
    if fk == 5 {
        let e0 = cs.outer_fast_e0 as u64;
        let e1 = cs.outer_fast_e1 as u64;
        if e0 < q.exprs.len() as u64
            && e1 < q.exprs.len() as u64
            && let ExprKind::Lit(Val::Int(lv)) = q.exprs[e0 as usize].kind
            && let ExprKind::Lit(Val::Int(hv)) = q.exprs[e1 as usize].kind
        {
            if lv > hv {
                return Some(SourceEstimate {
                    access: SourceAccess::Empty,
                    table_rows: 0,
                    est_rows: 0,
                    selective: true,
                });
            }
            if lv == hv {
                return Some(SourceEstimate {
                    access: SourceAccess::RowidPoint(lv),
                    table_rows: 1,
                    est_rows: 1,
                    selective: true,
                });
            }
            return Some(SourceEstimate {
                access: SourceAccess::FullTable,
                table_rows: 0,
                est_rows: 0,
                selective: false,
            });
        }
        return None;
    }
    if fk == 2 {
        if let ExprKind::Lit(Val::Int(lv)) = q.exprs[cs.outer_fast_e0 as u64 as usize].kind
            && let ExprKind::Lit(Val::Int(hv)) = q.exprs[cs.outer_fast_e1 as u64 as usize].kind
        {
            if lv > hv {
                return Some(SourceEstimate {
                    access: SourceAccess::Empty,
                    table_rows: 0,
                    est_rows: 0,
                    selective: true,
                });
            }
            if lv < hv && lv != i64::MIN && hv != i64::MAX && cs.outer_table_rows > 0 {
                let span = (hv as u64).wrapping_sub(lv as u64);
                let est: u64 = if span == u64::MAX {
                    cs.outer_table_rows
                } else {
                    cs.outer_table_rows.min(span + 1)
                };
                let sel = est <= 64 || est.saturating_mul(4) <= cs.outer_table_rows;
                return Some(SourceEstimate {
                    access: SourceAccess::RowidRange(RowRange { lo: lv, hi: hv }),
                    table_rows: cs.outer_table_rows,
                    est_rows: est,
                    selective: sel,
                });
            }
        }
        return None;
    }
    if fk == 3 {
        match q.exprs[cs.outer_fast_e0 as u64 as usize].kind {
            ExprKind::Lit(Val::Null) => {
                return Some(SourceEstimate {
                    access: SourceAccess::Empty,
                    table_rows: 0,
                    est_rows: 0,
                    selective: true,
                });
            }
            ExprKind::Lit(Val::Int(v)) => {
                if let SourceAccess::IndexScan(bp, ueq, heq) = cs.outer_fixed_access
                    && let IndexAccess::Bounded(key, aff, _) = bp.access
                {
                    let edge = Edge {
                        value: Val::Int(v),
                        inclusive: true,
                    };
                    let ip = IndexPlan {
                        tail: bp.tail,
                        root: bp.root,
                        unique_eq: bp.unique_eq,
                        arity: bp.arity,
                        access: IndexAccess::Bounded(
                            key,
                            aff,
                            Bounds {
                                lo: Some(edge),
                                hi: Some(edge),
                                equal: true,
                            },
                        ),
                        all_stripped: false,
                    };
                    return Some(SourceEstimate {
                        access: SourceAccess::IndexScan(ip, ueq, heq),
                        table_rows: cs.outer_table_rows,
                        est_rows: cs.outer_est_rows,
                        selective: cs.outer_selective,
                    });
                }
            }
            _ => {}
        }
        return None;
    }
    if fk == 4
        && let ExprKind::Lit(Val::Int(lv)) = q.exprs[cs.outer_fast_e0 as u64 as usize].kind
        && let ExprKind::Lit(Val::Int(hv)) = q.exprs[cs.outer_fast_e1 as u64 as usize].kind
        && lv < hv
        && (hv as u64).wrapping_sub(lv as u64) == cs.outer_fast_span
        && let SourceAccess::IndexScan(bp, ueq, heq) = cs.outer_fixed_access
        && let IndexAccess::Bounded(key, aff, _) = bp.access
    {
        let le = Edge {
            value: Val::Int(lv),
            inclusive: true,
        };
        let he = Edge {
            value: Val::Int(hv),
            inclusive: true,
        };
        let ip = IndexPlan {
            tail: bp.tail,
            root: bp.root,
            unique_eq: bp.unique_eq,
            arity: bp.arity,
            access: IndexAccess::Bounded(
                key,
                aff,
                Bounds {
                    lo: Some(le),
                    hi: Some(he),
                    equal: false,
                },
            ),
            all_stripped: false,
        };
        return Some(SourceEstimate {
            access: SourceAccess::IndexScan(ip, ueq, heq),
            table_rows: cs.outer_table_rows,
            est_rows: cs.outer_est_rows,
            selective: cs.outer_selective,
        });
    }
    None
}

pub fn reset_probe_key_peaks(probes: &mut Vec<ProbeState>) {
    for ps in probes.iter_mut() {
        if ps.key_peak > 4096 || ps.key_buf.len() > 4096 {
            ps.key_buf = Bytes::new();
        }
        ps.key_peak = 0;
    }
}

pub fn run_cached_steps(
    p: &mut Pager,
    jp: &mut JoinPlan,
    schema: &Schema,
    cs: &CachedJoinSteps,
    access: &SourceAccess,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    init_tuple_snap(p, &mut jp.tuple);
    let t = TableRef {
        cols: &jp.cols,
        rowid_alias: None,
        root: 0,
        without_rowid: false,
        generated: None,
    };
    let saved_tvf_ret = acc.tvf_retained;
    let result: Result<_, Error> = (|| {
        let empty_env = Scope {
            tables: Vec::new(),
            retained: 0,
            statements: 0,
            params: &[],
            hash_key: schema.hash_key,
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
            correlated_execs: 0,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
            outer_refs: Vec::new(),
            fragments: Vec::new(),
            tracking: false,
            resolved: Vec::new(),
            fts_plans: Vec::new(),
        };
        if cs.filter_done && p.fast_paths {
            jp.tuple.skip_filter = true;
            let saved_filter = jp.query.filter;
            jp.query.filter = None;
            let result: Result<_, Error> = (|| {
                join_outer(
                    p,
                    &mut jp.query,
                    t,
                    schema,
                    &schema.tables[cs.outer_table_idx as usize],
                    &jp.scans[cs.outer_source as usize],
                    access,
                    &empty_env,
                    &[],
                    &jp.scans,
                    &cs.steps,
                    &mut jp.tuple,
                    &mut jp.probes,
                    &mut jp.outer_walk,
                    acc,
                    out,
                )?;
                Ok(())
            })();
            {
                jp.query.filter = saved_filter;
                jp.tuple.skip_filter = false;
            }
            return result;
        }
        join_outer(
            p,
            &mut jp.query,
            t,
            schema,
            &schema.tables[cs.outer_table_idx as usize],
            &jp.scans[cs.outer_source as usize],
            access,
            &empty_env,
            &[],
            &jp.scans,
            &cs.steps,
            &mut jp.tuple,
            &mut jp.probes,
            &mut jp.outer_walk,
            acc,
            out,
        )
    })();
    {
        jp.tuple.memo_gen = 0;
        acc.tvf_retained = saved_tvf_ret;
        reset_probe_key_peaks(&mut jp.probes);
    }
    result
}

#[inline]
pub fn cached_join_same_snap(p: &Pager, cs: &CachedJoinSteps) -> bool {
    p.mutation == cs.mutation
        && p.schema_epoch == cs.schema_epoch
        && p.snap.id == cs.snap_id
        && p.lease.id == cs.lease_id
}

/// Evaluate whether cached join steps `cs` match the current query's bounds and
/// driving-source estimate. Returns `.Some(access)` on a hit (including `.Empty`),
/// or `.None` on a mismatch.
#[inline]
pub fn cached_join_match(
    p: &Pager,
    jp: &JoinPlan,
    t: TableRef<'_>,
    schema: &Schema,
    cs: &CachedJoinSteps,
) -> Option<SourceAccess> {
    let same_bounds = jp.query.bounds.is_empty()
        || (jp.query.limit == cs.saved_limit && jp.query.offset == cs.saved_offset);
    if !same_bounds {
        return None;
    }
    if !cs.outer_has_param {
        return Some(cs.outer_fixed_access);
    }
    let new_est = if p.fast_paths {
        match eval_cached_outer_fast(&jp.query, cs) {
            Some(fast_est) => fast_est,
            None => eval_cached_outer_est(&jp.query, t, schema, cs, &jp.starts, &jp.widths),
        }
    } else {
        eval_cached_outer_est(&jp.query, t, schema, cs, &jp.starts, &jp.widths)
    };
    if matches!(new_est.access, SourceAccess::Empty) {
        return Some(SourceAccess::Empty);
    }
    let (new_kind, new_root) = access_kind_and_root(&new_est.access);
    if new_kind == cs.outer_access_kind
        && new_root == cs.outer_index_root
        && new_est.est_rows == cs.outer_est_rows
        && new_est.selective == cs.outer_selective
    {
        return Some(new_est.access);
    }
    None
}

pub fn run_cached_join(
    p: &mut Pager,
    jp: &mut JoinPlan,
    schema: &Schema,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(Plan, Option<Box<CachedJoinSteps>>), Error> {
    let mut cache_mode: StepCacheMode = StepCacheMode::Capture;
    let t = TableRef {
        cols: &jp.cols,
        rowid_alias: None,
        root: 0,
        without_rowid: false,
        generated: None,
    };
    jp.tuple.fast = p.fast_paths;
    jp.tuple.skip_filter = false;
    if jp.cached.is_some() {
        let Some(cs_box) = jp.cached.take() else {
            return Err(Error::Corrupt);
        };
        let cs = &*cs_box;
        if cached_join_same_snap(p, cs) {
            if let Some(acc_plan) = cached_join_match(p, jp, t, schema, cs) {
                let plan = cs.plan;
                let result = if matches!(acc_plan, SourceAccess::Empty) {
                    Ok(())
                } else {
                    run_cached_steps(p, jp, schema, &cs_box, &acc_plan, acc, out)
                };
                jp.cached = Some(cs_box);
                return result.map(|_| (plan, None));
            }
            jp.cached = Some(cs_box);
            if jp.cached_alt.is_some() {
                let Some(alt_box) = jp.cached_alt.take() else {
                    return Err(Error::Corrupt);
                };
                let alt = &*alt_box;
                if cached_join_same_snap(p, alt) {
                    if let Some(acc_plan) = cached_join_match(p, jp, t, schema, alt) {
                        let plan = alt.plan;
                        let result = if matches!(acc_plan, SourceAccess::Empty) {
                            Ok(())
                        } else {
                            run_cached_steps(p, jp, schema, &alt_box, &acc_plan, acc, out)
                        };
                        jp.cached_alt = Some(alt_box);
                        return result.map(|_| (plan, None));
                    }
                    jp.cached_alt = Some(alt_box);
                    cache_mode = StepCacheMode::Discard;
                }
            }
        } else {
            // Stale snapshot/mutation: drop both slots and recapture after this run succeeds.
            jp.cached_alt = None;
        }
    } else if jp.cached_alt.is_some() {
        jp.cached_alt = None;
    }
    let n = jp.table_idxs.len() as u64;
    let mut env = Scope {
        tables: Vec::with_capacity(n as usize),
        retained: 0,
        statements: 0,
        params: &[],
        hash_key: schema.hash_key,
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
        correlated_execs: 0,
        min_non_trig_depth: u32::MAX,
        min_outer_depth: u32::MAX,
        outer_refs: Vec::new(),
        fragments: Vec::new(),
        tracking: false,
        resolved: Vec::new(),
        fts_plans: Vec::new(),
    };
    let mut ids = Vec::with_capacity(n as usize);
    for i in 0..n {
        let mut r = relation();
        r.outer = Some(jp.table_idxs[i as usize]);
        env.tables.push(r);
        ids.push(i);
    }
    {
        let has_left = jp.has_left;
        plan_and_run_relations(
            p,
            &mut jp.query,
            t,
            schema,
            &mut env,
            &ids,
            &jp.starts,
            &jp.widths,
            &jp.scans,
            has_left,
            &jp.has_operand,
            &mut jp.tuple,
            &mut jp.probes,
            &mut jp.outer_walk,
            acc,
            out,
            cache_mode,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepCacheMode {
    Discard,
    Capture,
}

pub fn plan_and_run_relations(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    widths: &[u64],
    scans: &[SourceScan],
    has_left: bool,
    has_operand: &[bool],
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    outer_walk: &mut TableCursor,
    acc: &mut Acc,
    out: &mut Output,
    cache_mode: StepCacheMode,
) -> Result<(Plan, Option<Box<CachedJoinSteps>>), Error> {
    let saved_fast = tuple.fast;
    let saved_skip = tuple.skip_filter;
    let saved_gen = tuple.memo_gen;
    let saved_tvf_end = tuple.tvf_guard_end;
    let saved_guard_skip = tuple.guard_skipped;
    let saved_pending_res = tuple.pending_inner_res;
    tuple.fast = p.fast_paths;
    tuple.skip_filter = false;
    tuple.tvf_guard_end = 0;
    tuple.guard_skipped = false;
    tuple.pending_inner_res = Residual::None;
    init_tuple_snap(p, tuple);
    let result: Result<_, Error> = (|| {
        let want_cache = cache_mode == StepCacheMode::Capture;
        let cap_snap_id = p.snap.id;
        let cap_mutation = p.mutation;
        let cap_lease_id = p.lease.id;
        let cap_schema_epoch = p.schema_epoch;
        let n = ids.len() as u64;
        let base_plan = if !q.arms.is_empty() {
            Plan::Compound
        } else if n == 1 {
            Plan::Derived
        } else {
            Plan::Join
        };
        let mut steps: Vec<StepPlan> = Vec::new();
        let mut plan = base_plan;
        let mut ests = Vec::with_capacity(n as usize);
        let mut outer_conj: Vec<ExprId> = Vec::new();
        let mut outer_has_param = false;
        let has_tvf = 'find_4: {
            for src in q.sources.iter() {
                if !matches!(src.tvf_kind, TvfKind::None) {
                    break 'find_4 true;
                }
            }
            false
        };
        if has_tvf && n >= 2 {
            tuple.tvf_guard_end = n - 1;
        }
        let mut can_cache_steps = want_cache && n >= 2 && !has_tvf;
        let mut collect_outer_src: Option<u64> = None;
        let mut filter_done = false;
        let mut join_extra: u64 = 0;
        if n == 1 {
            if let Some(tidx) = env.tables[ids[0] as usize].outer {
                ests.push(plan_src_access(
                    p,
                    q,
                    t,
                    schema,
                    tidx,
                    &q.sources[0].hint,
                    0,
                    widths[0],
                    &[],
                )?);
            } else {
                let rows = env.tables[ids[0] as usize].rows.len() as u64;
                ests.push(SourceEstimate {
                    access: SourceAccess::Materialized(rows),
                    table_rows: rows,
                    est_rows: rows,
                    selective: false,
                });
            }
            steps.push(StepPlan {
                source: 0,
                start: 0,
                width: widths[0],
                packed: false,
                packed_locals: Vec::new(),
                step: JoinStep::Walk(Residual::All),
                on_filters: Vec::new(),
                post_filters: Vec::new(),
            });
        } else {
            let mut retained = env.retained;
            let mut all_safe = true;
            let mut conjuncts: Vec<Conjunct> = Vec::new();
            for i in 1..n {
                if let Some(e) = q.sources[i as usize].on {
                    let mut raw: Vec<ExprId> = Vec::new();
                    flatten_and(q, e, &mut raw);
                    for &ce in raw.iter() {
                        if !push_conjunct(q, t, n, ce, false, &mut conjuncts) {
                            all_safe = false;
                            break;
                        }
                    }
                    if !all_safe {
                        break;
                    }
                }
            }
            let mut wconj: Vec<Conjunct> = Vec::new();
            if all_safe && let Some(fe) = q.filter {
                let mut raw: Vec<ExprId> = Vec::new();
                flatten_and(q, fe, &mut raw);
                for &ce in raw.iter() {
                    if !push_conjunct(q, t, n, ce, true, &mut wconj) {
                        all_safe = false;
                        break;
                    }
                }
            }
            if !all_safe {
                wconj.clear();
            }
            let tail_where = if all_safe && p.fast_paths {
                TailWhere::Inline
            } else {
                TailWhere::Defer
            };
            filter_done = tail_where == TailWhere::Inline;
            if !has_left && !has_tvf && all_safe {
                heme_rt::append_move(&mut conjuncts, wconj);
                collect_estimates_in(
                    p,
                    q,
                    t,
                    schema,
                    env,
                    ids,
                    starts,
                    widths,
                    &conjuncts,
                    EstScope::All,
                    &mut ests,
                )?;
                let built = plan_inner_with(
                    p,
                    q,
                    t,
                    schema,
                    env,
                    ids,
                    starts,
                    widths,
                    scans,
                    &mut ests,
                    base_plan,
                    &mut conjuncts,
                    tail_where,
                    &mut retained,
                    tuple,
                    &mut acc.tmp,
                )?;
                if built.empty {
                    return Ok((built.plan, None));
                }
                let InnerPlan {
                    steps: is_steps,
                    plan: is_plan,
                    ..
                } = built;
                steps = is_steps;
                plan = is_plan;
                if can_cache_steps && steps.len() as u64 == n {
                    let s0 = steps[0].source;
                    collect_outer_src = Some(s0);
                    for ci in 0..conjuncts.len() as u64 {
                        let ce = conjuncts[ci as usize].expr;
                        let c_has_op = expr_has_op(has_operand, ce);
                        if conjuncts[ci as usize].srcs.len() == 1
                            && conjuncts[ci as usize].srcs[0] == s0
                        {
                            outer_conj.push(ce);
                            if c_has_op {
                                outer_has_param = true;
                            }
                        } else if c_has_op {
                            can_cache_steps = false;
                            break;
                        }
                    }
                } else {
                    can_cache_steps = false;
                }
            } else {
                let scope = if all_safe {
                    EstScope::OuterOnly
                } else {
                    EstScope::None
                };
                collect_estimates_in(
                    p, q, t, schema, env, ids, starts, widths, &wconj, scope, &mut ests,
                )?;
                let (fsteps, fplan, empty) = plan_fixed(
                    p,
                    q,
                    t,
                    schema,
                    env,
                    ids,
                    starts,
                    widths,
                    scans,
                    &mut ests,
                    &wconj,
                    all_safe,
                    tail_where,
                    base_plan,
                    &mut retained,
                    tuple,
                    &mut acc.tmp,
                )?;
                if empty {
                    return Ok((fplan, None));
                }
                steps = fsteps;
                plan = fplan;
                if can_cache_steps && steps.len() as u64 == n {
                    if !all_safe {
                        if !has_operand.is_empty() {
                            can_cache_steps = false;
                        } else {
                            collect_outer_src = Some(steps[0].source);
                        }
                    } else if steps[0].source != 0 {
                        can_cache_steps = false;
                    } else {
                        collect_outer_src = Some(0);
                        for ci in 0..conjuncts.len() as u64 {
                            if expr_has_op(has_operand, conjuncts[ci as usize].expr) {
                                can_cache_steps = false;
                                break;
                            }
                        }
                        if can_cache_steps {
                            for ci in 0..wconj.len() as u64 {
                                let ce = wconj[ci as usize].expr;
                                let c_has_op = expr_has_op(has_operand, ce);
                                if wconj[ci as usize].srcs.len() == 1
                                    && wconj[ci as usize].srcs[0] == 0
                                {
                                    outer_conj.push(ce);
                                    if c_has_op {
                                        outer_has_param = true;
                                    }
                                } else if c_has_op {
                                    can_cache_steps = false;
                                    break;
                                }
                            }
                        }
                    }
                } else {
                    can_cache_steps = false;
                }
            }
            if retained > env.retained {
                join_extra = retained - env.retained;
            }
        }
        let need_probes = 'find_5: {
            for k in 0..steps.len() as u64 {
                if matches!(
                    steps[k as usize].step,
                    JoinStep::ProbeRowid(..) | JoinStep::ProbeIndex(..)
                ) {
                    break 'find_5 true;
                }
            }
            false
        };
        if need_probes && (probes.len() as u64) < n {
            probes.reserve((n - probes.len() as u64) as usize);
            while (probes.len() as u64) < n {
                probes.push(empty_probe_state());
            }
        }
        let saved_tvf_ret = acc.tvf_retained;
        acc.tvf_retained = if saved_tvf_ret > u64::MAX - join_extra {
            u64::MAX
        } else {
            saved_tvf_ret + join_extra
        };
        let result: Result<_, Error> = (|| {
            tuple.skip_filter = filter_done;
            let s0 = steps[0].source;
            let outer_tidx = env.tables[ids[s0 as usize] as usize].outer;
            if let Some(tidx0) = outer_tidx {
                join_outer(
                    p,
                    q,
                    t,
                    schema,
                    &schema.tables[tidx0 as usize],
                    &scans[s0 as usize],
                    &ests[s0 as usize].access,
                    env,
                    ids,
                    scans,
                    &steps,
                    tuple,
                    probes,
                    outer_walk,
                    acc,
                    out,
                )?;
            } else {
                join_next(
                    p, q, t, schema, env, ids, scans, &steps, 0, tuple, probes, acc, out,
                )?;
            }
            if !can_cache_steps || n < 2 || steps.len() as u64 != n {
                return Ok((plan, None));
            }
            let Some(tidx0) = outer_tidx else {
                return Ok((plan, None));
            };
            if collect_outer_src != Some(s0) {
                return Ok((plan, None));
            }
            for s in 0..n {
                if env.tables[ids[s as usize] as usize].outer.is_none() {
                    return Ok((plan, None));
                }
            }
            for k in 1..n {
                if !matches!(
                    steps[k as usize].step,
                    JoinStep::ProbeRowid(..) | JoinStep::ProbeIndex(..)
                ) {
                    return Ok((plan, None));
                }
            }
            let est0 = &ests[s0 as usize];
            if matches!(
                est0.access,
                SourceAccess::Empty | SourceAccess::Materialized(_)
            ) {
                return Ok((plan, None));
            }
            if outer_has_param && matches!(est0.access, SourceAccess::FullTable) {
                return Ok((plan, None));
            }
            let (outer_kind, outer_root) = access_kind_and_root(&est0.access);
            if outer_kind == ACCESS_INVALID {
                return Ok((plan, None));
            }
            let mut outer_indexes: Vec<u64> = Vec::new();
            if outer_has_param
                && outer_kind >= ACCESS_INDEX_UNIQUE_EQ
                && !matches!(q.sources[s0 as usize].hint, IndexHint::Table)
                && !matches!(q.sources[s0 as usize].hint, IndexHint::Force(_))
            {
                let table0 = &schema.tables[tidx0 as usize];
                for i in 0..schema.indexes.len() as u64 {
                    if usable_table_index(&schema.indexes[i as usize], table0) {
                        outer_indexes.push(i);
                    }
                }
            }
            let (outer_fast_kind, outer_fast_e0, outer_fast_e1, outer_fast_span) =
                if outer_has_param {
                    classify_outer_fast(
                        q,
                        t,
                        &schema.tables[tidx0 as usize],
                        starts[s0 as usize],
                        widths[s0 as usize],
                        outer_kind,
                        est0,
                        &outer_conj,
                        &outer_indexes,
                    )
                } else {
                    (0, 0, 0, 0)
                };
            Ok((
                plan,
                Some(Box::new(CachedJoinSteps {
                    steps,
                    plan,
                    snap_id: cap_snap_id,
                    mutation: cap_mutation,
                    lease_id: cap_lease_id,
                    schema_epoch: cap_schema_epoch,
                    saved_limit: q.limit,
                    saved_offset: q.offset,
                    outer_source: s0,
                    outer_table_idx: tidx0,
                    outer_has_param,
                    outer_fixed_access: est0.access,
                    outer_table_rows: est0.table_rows,
                    outer_est_rows: est0.est_rows,
                    outer_selective: est0.selective,
                    outer_access_kind: outer_kind,
                    outer_index_root: outer_root,
                    outer_exprs: outer_conj,
                    outer_indexes,
                    filter_done,
                    outer_fast_kind,
                    outer_fast_e0,
                    outer_fast_e1,
                    outer_fast_span,
                })),
            ))
        })();
        {
            acc.tvf_retained = saved_tvf_ret;
            acc.tvf_cache.clear();
            if tuple.key_peak > 4096 || tuple.key.len() > 4096 {
                tuple.key = Bytes::new();
            }
            tuple.key_peak = 0;
            reset_probe_key_peaks(probes);
        }
        result
    })();
    {
        tuple.fast = saved_fast;
        tuple.skip_filter = saved_skip;
        tuple.memo_gen = saved_gen;
        tuple.tvf_guard_end = saved_tvf_end;
        tuple.guard_skipped = saved_guard_skip;
        tuple.pending_inner_res = saved_pending_res;
    }
    result
}

pub fn scan_relations(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    acc: &mut Acc,
    out: &mut Output,
) -> Result<Plan, Error> {
    let n = ids.len() as u64;
    let mut starts = Vec::with_capacity(n as usize);
    let mut widths = Vec::with_capacity(n as usize);
    let mut scans = Vec::with_capacity(n as usize);
    let mut total_cols: u64 = 0;
    let mut has_left = false;
    for i in 0..n {
        let w = env.tables[ids[i as usize] as usize].cols.len() as u64;
        starts.push(total_cols);
        widths.push(w);
        if let Some(tidx) = env.tables[ids[i as usize] as usize].outer {
            scans.push(build_source_scan(
                q,
                &schema.tables[tidx as usize],
                total_cols,
                w,
            )?);
        } else {
            scans.push(empty_source_scan());
        }
        total_cols += w;
        if matches!(q.sources[i as usize].join, JoinKind::Left)
            || !matches!(q.sources[i as usize].tvf_kind, TvfKind::None)
        {
            has_left = true;
        }
        if let Some(e) = q.sources[i as usize].on
            && q.facts[e.raw as usize].need > total_cols
        {
            return Err(Error::Unsupported);
        }
    }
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
    let mut probes: Vec<ProbeState> = Vec::new();
    let mut outer_walk = idle_walk();
    let (plan, _) = plan_and_run_relations(
        p,
        q,
        t,
        schema,
        env,
        ids,
        &starts,
        &widths,
        &scans,
        has_left,
        &[],
        &mut tuple,
        &mut probes,
        &mut outer_walk,
        acc,
        out,
        StepCacheMode::Discard,
    )?;
    Ok(plan)
}
