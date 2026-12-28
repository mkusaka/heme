use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedCteKind {
    Pending,
    Described,
    ReadyOuter,
}

#[derive(Debug)]
pub struct SavedCte {
    pub kind: SavedCteKind,
    pub table_rel: Relation,
    pub charged: u64,
    pub had_outer: bool,
    pub used_outer: bool,
    pub min_non_trig_depth: u32,
    pub min_outer_depth: u32,
}

#[derive(Debug)]
pub enum TempDescEntry {
    Off,
    Uncached(bool),
    Cached(SavedCte),
}

/// Scope slots hold one materialization per CTE. Multiple references bind
/// distinct source numbers and can borrow the same rows.
#[derive(Debug)]
pub struct Scope<'a> {
    pub tables: Vec<Relation>,
    pub bindings: Vec<CteBinding>,
    pub visible: Option<CteId>,
    pub view_stack: Vec<u64>,
    pub retained: u64,
    pub statements: u64,
    pub params: &'a [OwnedVal],
    pub pass: ReadPass<'a>,
    /// Bind and describe without materializing rows or committing pending CTEs.
    pub describe_only: bool,
    /// Suppress SQLite's `SCAN k-ROW VALUES CLAUSE` merging inside views and
    /// after any `WITH` clause seen earlier in the same statement.
    pub no_values_merge: bool,
    /// Avoid caching `Described` CTE metadata inside speculative probes that
    /// truncate `fragments`.
    pub no_cte_cache: bool,
    /// CTE bindings with `id.raw < cte_cache_floor` skip `.Described` caching and
    /// `.ReadyOuter` reuse/caching in `materialize_cte` so per-row probes and
    /// executions never pollute outer CTEs while keeping inner CTE diamonds bounded.
    pub cte_cache_floor: u64,
    /// Scope-local `.Described` / per-row `.ReadyOuter` cache entries (restored on exit).
    pub temp_desc: Vec<TempDescEntry>,
    /// Enclosing DML target row visible inside nested subqueries, derived
    /// tables, and CTEs (cleared when entering persisted views).
    pub outer: Option<OuterScope>,
    pub outer_extra: Vec<OuterScope>,
    pub used_outer: bool,
    pub used_nondet: bool,
    /// Speculative describe/probe work counter for the current execution (reset at most once
    /// per outer correlated row; optional pushdown probes rewind and move their delta to `push_work`).
    pub spec_work: u64,
    /// Query-wide speculative describe/probe work counter (monotonic except when
    /// `leave_push_probe` moves an optional pushdown probe's delta into `push_work`).
    pub total_spec_work: u64,
    /// Strictly monotonic query-wide optional pushdown probe work counter.
    pub push_work: u64,
    /// Strictly monotonic query-wide correlated per-row subquery execution counter.
    pub correlated_execs: u64,
    pub min_non_trig_depth: u32,
    pub min_outer_depth: u32,
    pub outer_refs: Vec<(u32, u32)>,
    pub fragments: Vec<ReadFragment>,
    pub tracking: bool,
    pub resolved: Vec<BoundUse>,
    pub fts_plans: Vec<FtsSourcePlan>,
    pub schema_trust: SchemaTrust,
    pub trust_check: TrustCheck,
    pub saw_untrusted: bool,
    pub trust_rejected: bool,
    pub hash_key: SipKey,
}

/// SQLite disambiguates duplicate output names only at a relation boundary.
/// Top-level SELECT a,a keeps two "a" headers; an outer query sees a and a:1.
pub fn relation_names(cols: &mut Vec<ColSpec>, hash_key: SipKey) {
    let mut seen = SecureMap::with_key(hash_key);
    for i in 0..cols.len() as u64 {
        if is_truth_name(&cols[i as usize].name) {
            cols[i as usize].name = heme_rt::text(&[&"column", &(i + 1)]);
        }
        let folded = cols[i as usize].name.as_str().to_ascii_lowercase();
        if seen.contains_str(&folded) {
            let mut end = folded.len() as u64;
            while end > 0 && is_digit(folded.as_bytes()[(end - 1) as usize]) {
                end -= 1;
            }
            if end > 0 && folded.as_bytes()[(end - 1) as usize] == b':' {
                end -= 1;
            } else {
                end = folded.len() as u64;
            }
            let base = &folded[..end as usize];
            let mut n: u64 = seen.get_cloned_str(base).unwrap_or(1);
            while seen.contains(&heme_rt::text(&[&base, &":", &n])) {
                n += 1;
            }
            seen.insert(heme_rt::text(&[&base, &":", &n]), 1);
            if seen.contains_str(base) {
                seen.insert(base.to_text(), n + 1);
            }
            let spelling = &cols[i as usize].name[..end as usize];
            cols[i as usize].name = heme_rt::text(&[&spelling, &":", &n]);
        } else {
            seen.insert(folded.into(), 1);
        }
    }
}

pub fn name_relation(rel: &mut Relation, names: &[Str], hash_key: SipKey) -> Result<(), Error> {
    if !names.is_empty() {
        if names.len() != rel.cols.len() {
            return Err(Error::Unsupported);
        }
        for i in 0..rel.cols.len() as u64 {
            rel.cols[i as usize].name = Str::from(&*names[i as usize]);
        }
    }
    relation_names(&mut rel.cols, hash_key);
    Ok(())
}

pub fn store_table(env: &mut Scope<'_>, rel: Relation) -> Result<u64, Error> {
    let id = env.tables.len() as u64;
    charge(&mut env.retained, rel.retained)?;
    env.tables.push(rel);
    Ok(id)
}

/// Promote integral values to `REAL` in materialized derived, CTE, and view
/// columns carrying `REAL` affinity, matching SQLite's `OP_RealAffinity` when
/// reading a subquery or view without altering top-level or scalar compounds.
pub fn apply_relation_real_affinity(rel: &mut Relation) {
    let has_real = 'find_1: {
        for c in rel.cols.iter() {
            if matches!(c.affinity, Affinity::Real) {
                break 'find_1 true;
            }
        }
        false
    };
    if !has_real {
        return;
    }
    for row in rel.rows.iter_mut() {
        let n = (row.vals.len() as u64).min(rel.cols.len() as u64);
        for k in 0..n {
            if matches!(rel.cols[k as usize].affinity, Affinity::Real)
                && let OwnedVal::Int(v) = &row.vals[k as usize]
            {
                row.vals[k as usize] = OwnedVal::Real(*v as f64);
            }
        }
    }
}

pub fn child_result(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    mut q: Query,
    pushed: PushedRef<'_>,
) -> Result<Relation, Error> {
    let mut rel = relation();
    let mut sink = Output::memory();
    let _ = run_query(
        p,
        &mut q,
        s,
        env,
        Run {
            destination: Destination::Typed,
            depth,
            pushed,
            header: false,
            pull: false,
            exists_only: false,
            trusted_indexes: false,
            key_proj: KeyProj::None,
        },
        &mut rel,
        &mut sink,
    )?;
    apply_relation_real_affinity(&mut rel);
    Ok(rel)
}

/// Query-wide monotonic cap on correlated per-row subquery executions.
pub const MAX_CORRELATED_EXECS: u64 = 1_000_000;

/// Query-wide monotonic cap on speculative describe/probe work when extended by
/// per-row correlated executions.
pub const MAX_TOTAL_SPEC_WORK: u64 = 65_536;

/// Per-query speculative describe/probe budget (re-granted per outer correlated row
/// up to `MAX_TOTAL_SPEC_WORK`).
pub const MAX_SPEC_WORK: u64 = 512;

/// Saved `Scope` fields rolled back around a speculative describe/probe call.
#[derive(Debug)]
pub struct SpecScopeSnapshot {
    pub describe_only: bool,
    pub no_values_merge: bool,
    pub cte_cache_floor: u64,
    pub used_outer: bool,
    pub used_nondet: bool,
    pub min_non_trig_depth: u32,
    pub min_outer_depth: u32,
    pub outer_refs_len: u64,
    pub tracking: bool,
    pub fragments_len: u64,
    pub resolved_len: u64,
    pub tables_len: u64,
    pub bindings_len: u64,
    pub visible: Option<CteId>,
    pub view_stack_len: u64,
    pub retained: u64,
    pub statements: u64,
    pub trust_rejected: bool,
}

pub fn save_spec_scope(env: &Scope<'_>) -> SpecScopeSnapshot {
    SpecScopeSnapshot {
        describe_only: env.describe_only,
        no_values_merge: env.no_values_merge,
        cte_cache_floor: env.cte_cache_floor,
        used_outer: env.used_outer,
        used_nondet: env.used_nondet,
        min_non_trig_depth: env.min_non_trig_depth,
        min_outer_depth: env.min_outer_depth,
        outer_refs_len: env.outer_refs.len() as u64,
        tracking: env.tracking,
        fragments_len: env.fragments.len() as u64,
        resolved_len: env.resolved.len() as u64,
        tables_len: env.tables.len() as u64,
        bindings_len: env.bindings.len() as u64,
        visible: env.visible,
        view_stack_len: env.view_stack.len() as u64,
        retained: env.retained,
        statements: env.statements,
        trust_rejected: env.trust_rejected,
    }
}

pub fn restore_spec_scope(env: &mut Scope<'_>, snap: &SpecScopeSnapshot) {
    env.describe_only = snap.describe_only;
    env.no_values_merge = snap.no_values_merge;
    env.cte_cache_floor = snap.cte_cache_floor;
    env.used_outer = snap.used_outer;
    env.used_nondet = snap.used_nondet;
    env.min_non_trig_depth = snap.min_non_trig_depth;
    env.min_outer_depth = snap.min_outer_depth;
    truncate_outer_refs(env, snap.outer_refs_len);
    env.tracking = snap.tracking;
    env.fragments.truncate(snap.fragments_len as usize);
    env.resolved.truncate(snap.resolved_len as usize);
    env.view_stack.truncate(snap.view_stack_len as usize);
    env.visible = snap.visible;
    env.bindings.truncate(snap.bindings_len as usize);
    env.tables.truncate(snap.tables_len as usize);
    let used_stmts: u64 = if env.statements > snap.statements {
        env.statements - snap.statements
    } else {
        0
    };
    charge_spec_work(env, used_stmts);
    env.retained = snap.retained;
    env.statements = snap.statements;
    env.trust_rejected = snap.trust_rejected;
}

pub fn charge_spec_work(env: &mut Scope<'_>, delta: u64) {
    env.spec_work = if delta > u64::MAX - env.spec_work {
        u64::MAX
    } else {
        env.spec_work + delta
    };
    env.total_spec_work = if delta > u64::MAX - env.total_spec_work {
        u64::MAX
    } else {
        env.total_spec_work + delta
    };
}

pub fn spec_work_exhausted(env: &Scope<'_>) -> bool {
    env.spec_work >= MAX_SPEC_WORK || env.total_spec_work >= MAX_TOTAL_SPEC_WORK
}

pub fn push_outer_ref(env: &mut Scope<'_>, pair: (u32, u32)) -> Result<(), Error> {
    for &existing in env.outer_refs.iter() {
        if existing.0 == pair.0 && existing.1 == pair.1 {
            return Ok(());
        }
    }
    charge(&mut env.retained, 8)?;
    env.outer_refs.push(pair);
    Ok(())
}

pub fn truncate_outer_refs(env: &mut Scope<'_>, target_len: u64) {
    let cur = env.outer_refs.len() as u64;
    if cur > target_len {
        let drop_bytes: u64 = (cur - target_len) * 8;
        env.retained = if drop_bytes > env.retained {
            0
        } else {
            env.retained - drop_bytes
        };
        env.outer_refs.truncate(target_len as usize);
    }
}

/// Pre-attempt `Scope` slice rolled back when a subquery is deferred to per-row or empty-IN.
#[derive(Clone, Copy, Debug)]
pub struct NestedScopeSnap {
    pub statements: u64,
    pub fragments_len: u64,
    pub resolved_len: u64,
    pub used_outer: bool,
    pub used_nondet: bool,
    pub min_non_trig_depth: u32,
    pub min_outer_depth: u32,
    pub outer_refs_len: u64,
}

pub fn save_nested_scope(env: &Scope<'_>) -> NestedScopeSnap {
    NestedScopeSnap {
        statements: env.statements,
        fragments_len: env.fragments.len() as u64,
        resolved_len: env.resolved.len() as u64,
        used_outer: env.used_outer,
        used_nondet: env.used_nondet,
        min_non_trig_depth: env.min_non_trig_depth,
        min_outer_depth: env.min_outer_depth,
        outer_refs_len: env.outer_refs.len() as u64,
    }
}

pub fn defer_nested_sub(
    env: &mut Scope<'_>,
    q: &mut Query,
    i: u64,
    target: ExprId,
    snap: NestedScopeSnap,
    empty_in: bool,
) -> Result<(), Error> {
    let used_stmts: u64 = if env.statements > snap.statements {
        env.statements - snap.statements
    } else {
        0
    };
    let was_exhausted = used_stmts > 0 && spec_work_exhausted(env);
    charge_spec_work(env, used_stmts);
    env.statements = snap.statements;
    env.fragments.truncate(snap.fragments_len as usize);
    env.resolved.truncate(snap.resolved_len as usize);
    env.used_outer = snap.used_outer;
    env.used_nondet = snap.used_nondet;
    env.min_non_trig_depth = snap.min_non_trig_depth;
    env.min_outer_depth = snap.min_outer_depth;
    truncate_outer_refs(env, snap.outer_refs_len);
    if was_exhausted {
        return Err(Error::ResourceLimit);
    }
    if empty_in {
        q.subqueries[i as usize].empty_in = true;
        q.has_empty_in_sub = true;
    } else {
        q.subqueries[i as usize].per_row = true;
        q.has_per_row_sub = true;
    }
    q.exprs[target.raw as usize].kind = ExprKind::Lit(Val::Null);
    q.exprs[target.raw as usize].json_lit = JsonLit::None;
    Ok(())
}

/// Saved state for a speculative `describe_only` bracket that rolls back
/// `Scope` mutations, temporary CTE descriptions, and dependency tracking.
#[derive(Debug)]
pub struct SpecDescribeGuard {
    pub snap: SpecScopeSnapshot,
    pub temp_desc: Vec<TempDescEntry>,
}

pub fn enter_spec_describe(env: &mut Scope<'_>) -> SpecDescribeGuard {
    let snap = save_spec_scope(env);
    env.describe_only = true;
    let temp_desc = enter_temp_desc(env);
    env.cte_cache_floor = snap.cte_cache_floor.max(env.bindings.len() as u64);
    env.tracking = false;
    SpecDescribeGuard { snap, temp_desc }
}

pub fn leave_spec_describe(env: &mut Scope<'_>, guard: SpecDescribeGuard) {
    restore_temp_desc(env, guard.temp_desc);
    restore_spec_scope(env, &guard.snap);
}

/// Describe a derived, CTE, or view source's output columns without executing
/// rows, committing pending CTEs, or recording prepared fragments/token sites.
pub fn describe_source_cols(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    src: &Source,
    depth: u64,
) -> Option<(Vec<ColSpec>, bool)> {
    if spec_work_exhausted(env) {
        return None;
    }
    charge_spec_work(env, 1);
    let guard = enter_spec_describe(env);
    let result = (|| {
        let res = source_data(p, s, env, src, u64::MAX, depth, &[]);
        let Ok((sid, is_main)) = res else {
            return None;
        };
        let mut out: Vec<ColSpec> = Vec::new();
        for c in env.tables[sid as usize].cols.iter() {
            out.push(c.clone());
        }
        Some((out, is_main))
    })();
    leave_spec_describe(env, guard);
    result
}

pub fn subquery_value(v: &OwnedVal, lits: &mut Vec<u8>) -> Result<Val, Error> {
    let at = lits.len() as u64;
    let bytes = match v {
        OwnedVal::Text(s) => s,
        OwnedVal::Blob(s) => s,
        _ => &b""[..],
    };
    if at + bytes.len() as u64 > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    lits.extend_from_slice(bytes);
    Ok(owned_ref(v, at, BytesIn::Literals))
}

pub fn bind_result(
    q: &mut Query,
    target: ExprId,
    kind: SubqueryKind,
    rel: &Relation,
) -> Result<(), Error> {
    if matches!(kind, SubqueryKind::Exists) {
        q.exprs[target.raw as usize].kind = ExprKind::Lit(truth_int(!rel.rows.is_empty()));
        q.exprs[target.raw as usize].json_lit = JsonLit::None;
        return Ok(());
    }
    if rel.cols.len() != 1 {
        return Err(Error::Unsupported);
    }
    let aff = rel_in_aff(rel, 0);
    if matches!(kind, SubqueryKind::ScalarValue) {
        let v = if rel.rows.is_empty() {
            Val::Null
        } else {
            subquery_value(&rel.rows[0].vals[0], &mut q.lits)?
        };
        q.exprs[target.raw as usize].kind = ExprKind::Lit(v);
        q.exprs[target.raw as usize].json_lit =
            if !rel.rows.is_empty() && rel.rows[0].col0_json && matches!(v, Val::LitText { .. }) {
                JsonLit::Tvf
            } else {
                JsonLit::None
            };
        q.exprs[target.raw as usize].affinity = aff;
        q.exprs[target.raw as usize].hint |= EXPR_HINT_SCALAR_SUB;
        return Ok(());
    }
    Err(Error::Unsupported)
}

pub fn parse_subquery(sub: &Subquery, env: &mut Scope<'_>) -> Result<Query, Error> {
    if !sub.values.is_empty() {
        let mut c = parse_read(
            sub.sql.as_bytes(),
            &[],
            Some(SlotSource {
                uses: &sub.uses,
                base: sub.base,
            }),
        )?;
        resolve_operands(&mut c, &sub.values)?;
        propagate_deferred_values(&mut c, &sub.values);
        return Ok(c);
    }
    child_query(env, &sub.sql, sub.base)
}

/// Uncorrelated SELECTs are independently bound. An unresolved outer name
/// cannot silently attach to an unrelated local column.
pub fn outer_shadowed_by_parent(
    p: &mut Pager,
    q: &Query,
    probe: ExprId,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
) -> bool {
    if let Some(o) = &env.outer
        && !o.require_qualifier
        && parent_shadows_outer(p, q, probe, s, env, depth, -1)
    {
        return true;
    }
    for ei in 0..env.outer_extra.len() as u64 {
        if !env.outer_extra[ei as usize].require_qualifier
            && parent_shadows_outer(p, q, probe, s, env, depth, ei as i64)
        {
            return true;
        }
    }
    false
}

pub fn apply_saved_cte(env: &mut Scope<'_>, bi: u64, sv: SavedCte) {
    if bi >= env.bindings.len() as u64 {
        return;
    }
    if !matches!(
        env.bindings[bi as usize].state,
        CteState::Described(_) | CteState::ReadyOuter(_)
    ) {
        return;
    }
    let tbl = env.bindings[bi as usize].table;
    env.tables[tbl as usize] = sv.table_rel;
    env.retained -= sv.charged;
    env.bindings[bi as usize].used_outer = sv.used_outer;
    env.bindings[bi as usize].min_non_trig_depth = sv.min_non_trig_depth;
    env.bindings[bi as usize].min_outer_depth = sv.min_outer_depth;
    let st = std::mem::replace(&mut env.bindings[bi as usize].state, CteState::Resolving);
    match st {
        CteState::Described(body) | CteState::ReadyOuter(body) => {
            env.bindings[bi as usize].state = match sv.kind {
                SavedCteKind::Pending => CteState::Pending(body),
                SavedCteKind::Described => CteState::Described(body),
                SavedCteKind::ReadyOuter => CteState::ReadyOuter(body),
            };
        }
        _ => {}
    }
}

pub fn revert_pending_cte(env: &mut Scope<'_>, bi: u64) {
    if bi < env.bindings.len() as u64
        && matches!(env.bindings[bi as usize].state, CteState::Described(_))
    {
        let st = std::mem::replace(&mut env.bindings[bi as usize].state, CteState::Resolving);
        if let CteState::Described(body) = st {
            env.bindings[bi as usize].state = CteState::Pending(body);
            env.bindings[bi as usize].used_outer = false;
            env.bindings[bi as usize].min_non_trig_depth = u32::MAX;
            env.bindings[bi as usize].min_outer_depth = u32::MAX;
            env.tables[env.bindings[bi as usize].table as usize] = relation();
        }
    }
}

pub fn restore_spec_pending(env: &mut Scope<'_>, ids: &[(u64, bool)]) {
    for &(bi, was_pending) in ids.iter() {
        if bi < env.temp_desc.len() as u64
            && matches!(env.temp_desc[bi as usize], TempDescEntry::Cached(_))
        {
            let entry = std::mem::replace(&mut env.temp_desc[bi as usize], TempDescEntry::Off);
            if let TempDescEntry::Cached(sv) = entry {
                env.temp_desc[bi as usize] = TempDescEntry::Uncached(sv.had_outer);
                apply_saved_cte(env, bi, sv);
            }
        } else if was_pending {
            revert_pending_cte(env, bi);
        }
    }
}

pub fn enter_temp_desc(env: &mut Scope<'_>) -> Vec<TempDescEntry> {
    let n = env.bindings.len() as u64;
    let mut mask = Vec::with_capacity(n as usize);
    for bi in 0..n {
        let prior_outer = temp_desc_had_outer(env, bi);
        let e = match env.bindings[bi as usize].state {
            CteState::Pending(_) | CteState::Described(_) | CteState::ReadyOuter(_) => {
                TempDescEntry::Uncached(prior_outer)
            }
            _ => TempDescEntry::Off,
        };
        mask.push(e);
    }
    std::mem::replace(&mut env.temp_desc, mask)
}

pub fn restore_temp_desc(env: &mut Scope<'_>, saved: Vec<TempDescEntry>) {
    let mut cur = std::mem::replace(&mut env.temp_desc, saved);
    for bi in 0..cur.len() as u64 {
        if matches!(cur[bi as usize], TempDescEntry::Cached(_)) {
            let entry = std::mem::replace(&mut cur[bi as usize], TempDescEntry::Off);
            if let TempDescEntry::Cached(sv) = entry {
                apply_saved_cte(env, bi, sv);
            }
        }
    }
}

/// Propagate a nested subquery's outer-column usage onto `q` and its `Subquery` slot.
pub fn record_sub_outer(q: &mut Query, i: u64, min_non_trig: u32, min_outer: u32) {
    if min_non_trig != u32::MAX {
        if min_non_trig < q.min_non_trig_depth {
            q.min_non_trig_depth = min_non_trig;
        }
        q.subqueries[i as usize].scope_ref = ScopeRef::Outer;
    }
    q.uses_outer = true;
    if min_outer < q.min_outer_depth {
        q.min_outer_depth = min_outer;
    }
}

/// Maximum outer `LIMIT` for which an indexed correlated projection subquery
/// skips eager full-table decorrelation for per-row seeks (keeps total seeks
/// well below `MAX_CORRELATED_EXECS` even with up to 128 subqueries per row).
pub const MAX_PER_ROW_SEEK_LIMIT: u64 = 4_096;

pub const MAX_POINT_JOIN_SOURCES: u64 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyMatch {
    Leading,
    Unique,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EqSide {
    Lhs,
    Rhs,
}

#[derive(Clone, Copy, Debug)]
pub struct BaseCol {
    pub src: u64,
    pub tbl: u64,
    pub col: Option<u32>,
    pub aff: Affinity,
    pub coll: Collation,
}

pub fn base_col_meta(
    q: &Query,
    tbl: &Table,
    name: &str,
) -> Option<(Option<u32>, Affinity, Collation)> {
    match resolve_column_str(q, table_ref_of(tbl), name, &None, false) {
        Ok(Some(ExprKind::Rowid)) => Some((None, Affinity::Integer, Collation::Binary)),
        Ok(Some(ExprKind::Col(ci))) if (ci as u64) < tbl.cols.len() as u64 => {
            let col = &tbl.cols[ci as usize];
            Some((Some(ci), col.affinity, col.coll))
        }
        _ => None,
    }
}

pub fn resolve_outer_base_col(
    q: &Query,
    s: &Schema,
    env: &Scope<'_>,
    e: ExprId,
) -> Option<BaseCol> {
    let node = q.exprs[e.raw as usize];
    if node.collate.is_some() || node.in_main {
        return None;
    }
    let ExprKind::Name(sp) = node.kind else {
        return None;
    };
    let si: u64 = match node.qualifier {
        Some(qsp) => {
            let qual = span_str(&q.lits, qsp);
            let mut found: Option<u64> = None;
            for k in 0..q.sources.len() as u64 {
                if qualifier_matches(&q.sources[k as usize], &qual) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(k);
                }
            }
            let Some(k) = found else {
                return None;
            };
            k
        }
        None => {
            if q.sources.len() == 1 {
                0
            } else {
                return None;
            }
        }
    };
    let src = &q.sources[si as usize];
    if !is_base_table_source(src, env) {
        return None;
    }
    let Some(ti) = s.table_index(&src.name) else {
        return None;
    };
    let tbl = &s.tables[ti as usize];
    if tbl.root < 2 {
        return None;
    }
    let Some((col, aff, coll)) = base_col_meta(q, tbl, &span_str(&q.lits, sp)) else {
        return None;
    };
    Some(BaseCol {
        src: si,
        tbl: ti,
        col,
        aff,
        coll,
    })
}

pub fn col_matches_key(
    s: &Schema,
    tbl: &Table,
    hint: &IndexHint,
    ci: Option<u32>,
    cmp_coll: Collation,
    need: KeyMatch,
) -> bool {
    if matches!(hint, IndexHint::Table) {
        return false;
    }
    let forced = matches!(hint, IndexHint::Force(_));
    let Some(c) = ci else {
        return !forced;
    };
    if !tbl.without_rowid && tbl.rowid_alias == Some(c) && !forced {
        return true;
    }
    if tbl.without_rowid && !matches!(&tbl.cluster, Some(cl0) if cl0.ordered) {
        return false;
    }
    let col = &tbl.cols[c as usize];
    if col.generated_virtual || col.slot < 0 || matches!(cmp_coll, Collation::Unknown) {
        return false;
    }
    let uniq = matches!(need, KeyMatch::Unique);
    if tbl.without_rowid
        && !forced
        && let Some(cl) = &tbl.cluster
        && !cl.terms.is_empty()
        && (!uniq || cl.terms.len() == 1)
        && cl.terms[0].column == c
        && cl.terms[0].coll == cmp_coll
    {
        return true;
    }
    for ix in s.indexes.iter() {
        if !usable_table_index(ix, tbl) {
            continue;
        }
        if uniq && (!ix.unique || ix.layout.keys.len() != 1) {
            continue;
        }
        if let IndexHint::Force(nm) = hint
            && !name_eq(&ix.name, nm)
        {
            continue;
        }
        if ix.layout.keys[0].column == c && ix.layout.keys[0].coll == cmp_coll {
            return true;
        }
    }
    false
}

pub fn is_point_const(q: &Query, e: ExprId) -> bool {
    let n = q.exprs[e.raw as usize];
    if n.collate.is_some() || !matches!(n.affinity, Affinity::None) {
        return false;
    }
    if (n.hint & (EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN)) != 0
        || find_sub_by_target(q, e).is_some()
    {
        return false;
    }
    matches!(n.kind, ExprKind::Lit(_) | ExprKind::Extension(_))
}

pub fn try_bound_side(
    q: &Query,
    s: &Schema,
    env: &Scope<'_>,
    key_e: ExprId,
    val_e: ExprId,
    side: EqSide,
    only_src: Option<u64>,
    bounded: u64,
) -> Option<u64> {
    let Some(k) = resolve_outer_base_col(q, s, env, key_e) else {
        return None;
    };
    if (bounded & (1 << k.src)) != 0 {
        return None;
    }
    if let Some(want) = only_src
        && k.src != want
    {
        return None;
    }
    let (val_aff, cmp_coll) = if is_point_const(q, val_e) {
        (Affinity::None, k.coll)
    } else if let Some(v) = resolve_outer_base_col(q, s, env, val_e) {
        if (bounded & (1 << v.src)) == 0 {
            return None;
        }
        if let Some(want) = only_src
            && v.src >= want
        {
            return None;
        }
        (
            v.aff,
            if matches!(side, EqSide::Lhs) {
                k.coll
            } else {
                v.coll
            },
        )
    } else {
        return None;
    };
    if folded_comparison_affinity(k.aff, val_aff).is_none() {
        return None;
    }
    if col_matches_key(
        s,
        &s.tables[k.tbl as usize],
        &IndexHint::Auto,
        k.col,
        cmp_coll,
        KeyMatch::Unique,
    ) {
        Some(k.src)
    } else {
        None
    }
}

pub fn mark_point_eq(
    q: &Query,
    s: &Schema,
    env: &Scope<'_>,
    e: ExprId,
    only_src: Option<u64>,
    depth: u32,
    bounded: &mut u64,
) {
    if depth >= MAX_EXPR_DEPTH {
        return;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::And(a, b) => {
            mark_point_eq(q, s, env, a, only_src, depth + 1, bounded);
            mark_point_eq(q, s, env, b, only_src, depth + 1, bounded);
        }
        ExprKind::Bin(bn) if bn.op == CMP_EQ => {
            if let Some(si) =
                try_bound_side(q, s, env, bn.lhs, bn.rhs, EqSide::Lhs, only_src, *bounded)
            {
                *bounded |= 1 << si;
            } else if let Some(si) =
                try_bound_side(q, s, env, bn.rhs, bn.lhs, EqSide::Rhs, only_src, *bounded)
            {
                *bounded |= 1 << si;
            }
        }
        _ => {}
    }
}

/// True when `WHERE` and join `ON` equalities on unique keys prove the outer
/// query yields at most one row (a `LEFT JOIN` `ON` may bound only its own RHS
/// from constants or earlier bounded sources, keeping at most one matched or
/// NULL-padded row).
pub fn outer_is_point_lookup(q: &Query, s: &Schema, env: &Scope<'_>) -> bool {
    let n = q.sources.len() as u64;
    if n == 0 || n > MAX_POINT_JOIN_SOURCES {
        return false;
    }
    let all_mask = (1u64 << n) - 1;
    let mut bounded = 0u64;
    loop {
        let prev = bounded;
        if let Some(fe) = q.filter {
            mark_point_eq(q, s, env, fe, None, 0, &mut bounded);
        }
        for si in 0..n {
            let src = &q.sources[si as usize];
            if let Some(oe) = src.on {
                let only = if matches!(src.join, JoinKind::Left) {
                    Some(si)
                } else {
                    None
                };
                mark_point_eq(q, s, env, oe, only, 0, &mut bounded);
            }
        }
        if bounded == all_mask {
            return true;
        }
        if bounded == prev {
            return false;
        }
    }
}

/// True when `ORDER BY` contains any subquery (covering unprepared `IN`/row-sub
/// operands) or may reference any projection item containing a subquery by
/// ordinal or alias, in which case `run_correlated_rows` may drop `LIMIT`.
pub fn order_may_use_sub(q: &Query) -> bool {
    if q.order.is_empty() {
        return false;
    }
    if q.subqueries.len() > 128 {
        return true;
    }
    for &ok in q.order.iter() {
        if expr_matches_mode(q, ok.expr, 0, ExprScanMode::AnySub) {
            return true;
        }
    }
    let mut saw_star = false;
    for ci in 0..q.cols.len() as u64 {
        let c = &q.cols[ci as usize];
        if c.is_star {
            saw_star = true;
            continue;
        }
        if !expr_matches_mode(q, c.expr, 0, ExprScanMode::AnySub) {
            continue;
        }
        for &ok in q.order.iter() {
            if ok.is_ord && (saw_star || ok.ord == (ci + 1) as i64) {
                return true;
            }
            if c.alias.is_some() && expr_matches_mode(q, ok.expr, 0, ExprScanMode::UnqualAlias(ci))
            {
                return true;
            }
        }
    }
    false
}

/// True when `child`'s residual `WHERE` (after `decorrelate` replaced the lifted
/// equality with `1`) may fail at runtime, including via a `SELECT`-list alias.
pub fn child_filter_may_fail(child: &Query, cols: &[ColSpec]) -> bool {
    let Some(fe) = child.filter else {
        return false;
    };
    if expr_may_fail_mode(child, fe, cols, 0, false) {
        return true;
    }
    if child.cols.len() > 64 {
        return true;
    }
    for ci in 0..child.cols.len() as u64 {
        if child.cols[ci as usize].alias.is_some()
            && expr_matches_mode(child, fe, 0, ExprScanMode::UnqualAlias(ci))
        {
            return true;
        }
    }
    false
}

/// True when a decorrelated `Scalar`/`Exists` subquery can seek its inner base
/// table by rowid, clustered primary key, or a full leading-column index, and
/// the outer query is provably bounded (at-most-one-row point lookup or a
/// pushed-down `LIMIT <= MAX_PER_ROW_SEEK_LIMIT`). Non-rowid seeks stay
/// decorrelated when the residual `WHERE` may fail, avoiding `probe_budget`
/// fallback or alternate-index evaluation on unrelated rows.
pub fn prefer_per_row_seek(
    q: &Query,
    probe: ExprId,
    child: &Query,
    c: Correlation,
    s: &Schema,
    env: &Scope<'_>,
    outer_bounded: &mut Option<bool>,
) -> bool {
    if !matches!(c.kind, TestKind::Scalar(_, _) | TestKind::Exists(_)) {
        return false;
    }
    if child.sources.len() != 1 || !child.subqueries.is_empty() {
        return false;
    }
    let ok_outer = match *outer_bounded {
        Some(b) => b,
        None => {
            let lim_ok = !q.distinct
                && matches!(q.limit, Some(lim) if lim <= MAX_PER_ROW_SEEK_LIMIT && !order_may_use_sub(q));
            let b = lim_ok || outer_is_point_lookup(q, s, env);
            *outer_bounded = Some(b);
            b
        }
    };
    if !ok_outer {
        return false;
    }
    let src = &child.sources[0];
    if matches!(src.hint, IndexHint::Table)
        || !is_base_table_source(src, env)
        || is_child_cte(&[], &child.ctes, src)
    {
        return false;
    }
    let Some(ti) = s.table_index(&src.name) else {
        return false;
    };
    let tbl = &s.tables[ti as usize];
    if tbl.root < 2 {
        return false;
    }
    let ExprKind::Name(in_sp) = child.exprs[c.inner.raw as usize].kind else {
        return false;
    };
    let Some((in_ci, in_aff, in_coll)) = base_col_meta(child, tbl, &span_str(&child.lits, in_sp))
    else {
        return false;
    };
    // `decorrelate` replaced `child.exprs[c.outer.raw]` with NULL and copied the outer ref to `probe`.
    if q.exprs[probe.raw as usize].qualifier.is_none() {
        return false;
    }
    let Some(out_col) = resolve_outer_base_col(q, s, env, probe) else {
        return false;
    };
    if folded_comparison_affinity(in_aff, out_col.aff).is_none() {
        return false;
    }
    let is_rowid = !matches!(src.hint, IndexHint::Force(_))
        && (in_ci.is_none() || (!tbl.without_rowid && tbl.rowid_alias == in_ci));
    if !is_rowid && child_filter_may_fail(child, &tbl.cols) {
        return false;
    }
    let cmp_coll = if c.inner_first { in_coll } else { out_col.coll };
    col_matches_key(s, tbl, &src.hint, in_ci, cmp_coll, KeyMatch::Leading)
}

pub fn prepare_nested_mode(
    p: &mut Pager,
    q: &mut Query,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    parent_exists: bool,
) -> Result<(), Error> {
    let mut outer_bounded: Option<bool> = None;
    for i in 0..q.subqueries.len() as u64 {
        let pre_snap = save_nested_scope(env);
        let target = q.subqueries[i as usize].target;
        let kind = q.subqueries[i as usize].kind;
        let mut child = parse_subquery(&q.subqueries[i as usize], env)?;
        let probe = q.subqueries[i as usize].probe;
        let is_plain_sub =
            q.subqueries[i as usize].row_count == 0 && q.subqueries[i as usize].row_pair == 0;
        let in_empty_in = is_plain_sub && sub_only_in_empty_row_in(q, target);
        if in_empty_in
            && q.sources.len() >= 1
            && q.arms.is_empty()
            && !q.subqueries[i as usize].empty_in
            && !q.subqueries[i as usize].per_row
        {
            defer_nested_sub(env, q, i, target, pre_snap, true)?;
            continue;
        }
        // Compute before decorrelate because decorrelate clears child.bad_limit on ScalarValue/Exists.
        // Single-row subqueries (ScalarValue/Exists) clamp non-zero bad_limit via clamp_single_row.
        let can_per_row_base = !in_empty_in
            && is_plain_sub
            && q.arms.is_empty()
            && q.sources.len() >= 1
            && !q.subqueries[i as usize].per_row
            && q.group_by.is_empty()
            && q.having.is_none()
            && q.agg_args.is_empty()
            && !has_win_syntax(q)
            && !q.defer_key_err
            && !(matches!(kind, SubqueryKind::Membership(..)) && child.distinct)
            && !(child.limit == Some(0)
                || child.bad_limit_zero
                || (matches!(kind, SubqueryKind::Membership(..)) && child.bad_limit.is_some()));
        let saved_lits_d = q.lits.len() as u64;
        let saved_sites_d = q.sites.len() as u64;
        let saved_probe_d = q.exprs[probe.raw as usize];
        let saved_child_d = if !in_empty_in && references_outer(q, &child) {
            Some(child.clone())
        } else {
            None
        };
        let mut lifted = if in_empty_in {
            None
        } else {
            decorrelate(p, q, probe, kind, s, env, depth, &mut child)
        };
        let mut per_row_proj_ok = false;
        let checked_proj = matches!(lifted, Some(c) if can_per_row_base && (child.exprs[c.inner.raw as usize].qualifier.is_none() || (!parent_exists && env.outer.is_none() && env.outer_extra.is_empty() && saved_child_d.is_some() && prefer_per_row_seek(q, probe, &child, c, s, env, &mut outer_bounded))));
        let defer_proj = checked_proj && sub_only_in_projection(p, q, target, false, s, env, depth);
        let extra_outer = !defer_proj
            && lifted.is_some()
            && has_unqualified_outer_ref_mode(p, q, probe, &mut child, s, env, depth, &None, true)?;
        if defer_proj || extra_outer {
            if defer_proj
                || (can_per_row_base
                    && !checked_proj
                    && sub_only_in_projection(p, q, target, false, s, env, depth))
            {
                if let Some(orig_child) = saved_child_d {
                    q.lits.truncate(saved_lits_d as usize);
                    q.sites.truncate(saved_sites_d as usize);
                    q.exprs[probe.raw as usize] = saved_probe_d;
                    child = orig_child;
                    lifted = None;
                    per_row_proj_ok = true;
                } else {
                    return Err(Error::Unsupported);
                }
            } else {
                return Err(Error::Unsupported);
            }
        }
        if lifted.is_some() && env.outer.is_some() {
            return Err(Error::Unsupported);
        }
        let can_per_row_shape = lifted.is_none()
            && can_per_row_base
            && (per_row_proj_ok || sub_only_in_projection(p, q, target, false, s, env, depth));
        let child_has_tvf = 'find_2: {
            for cs in child.sources.iter() {
                if !matches!(cs.tvf_kind, TvfKind::None) {
                    break 'find_2 true;
                }
            }
            false
        };
        let skip_tvf_lift = can_per_row_shape
            && child.sources.len() == 1
            && !matches!(child.sources[0].tvf_kind, TvfKind::None);
        let route_truth_per_row = can_per_row_shape && (skip_tvf_lift || child_has_tvf);
        let outer = lifted.is_none()
            && !in_empty_in
            && !skip_tvf_lift
            && lift_projection(p, q, probe, &mut child, s, env, depth)?;
        let outer_truth = !in_empty_in && child_has_outer_truth_ref(q, probe, &child, s, env)?;
        if outer_truth && !route_truth_per_row {
            return Err(Error::Unsupported);
        }
        let has_outer_ref = lifted.is_none() && !outer && references_outer(q, &child);
        let outer_ref_safe = has_outer_ref && !child_has_bad_ref(q, &child, s, env);
        if lifted.is_none() && !matches!(kind, SubqueryKind::Membership(..)) {
            clamp_single_row(&mut child);
        }
        let mut outer_charge: u64 = 0;
        let result: Result<_, Error> = (|| {
            let trig_covers = if has_outer_ref {
                if let Some(o) = &env.outer
                    && o.require_qualifier
                    && trigger_outer_covers_parent_refs(q, &child, o)
                {
                    true
                } else {
                    'find_3: {
                        for o in env.outer_extra.iter() {
                            if o.require_qualifier && trigger_outer_covers_parent_refs(q, &child, o)
                            {
                                break 'find_3 true;
                            }
                        }
                        false
                    }
                }
            } else {
                false
            };
            let copy_outer =
                lifted.is_none() && child.outer.is_none() && (!has_outer_ref || trig_covers);
            if copy_outer {
                let (co, ce, ob) = charge_clone_outer_pair(
                    &mut env.retained,
                    &env.outer,
                    &env.outer_extra,
                    depth,
                )?;
                child.outer = co;
                child.outer_extra = ce;
                outer_charge = ob;
            }
            let allow_per_row = !outer && can_per_row_shape;
            if allow_per_row
                && ((has_outer_ref && !trig_covers) || (outer_truth && route_truth_per_row))
            {
                defer_nested_sub(env, q, i, target, pre_snap, false)?;
                return Ok(ControlFlow::<()>::Continue(()));
            }
            let unresolved_outer = has_outer_ref && child.outer.is_none();
            let mut skip_exec = in_empty_in || unresolved_outer;
            if !skip_exec
                && q.value_rows.len() > 1
                && q.order.is_empty()
                && let Some(n) = q.limit
            {
                let max_vr: u64 = if n > u64::MAX - q.offset {
                    u64::MAX
                } else {
                    q.offset + n
                };
                if max_vr < q.value_rows.len() as u64
                    && !sub_reachable_in_value_rows(q, target, max_vr)
                {
                    skip_exec = true;
                }
            }
            if !skip_exec
                && parent_exists
                && q.arms.is_empty()
                && q.group_by.is_empty()
                && q.having.is_none()
                && !(q.distinct && q.has_offset && q.limit != Some(0))
                && q.agg_args.is_empty()
                && !has_win(q)
                && q.value_rows.len() <= 1
                && sub_only_in_projection(p, q, target, true, s, env, depth)
            {
                skip_exec = true;
            }
            if !skip_exec
                && outer
                && matches!(kind, SubqueryKind::Membership(..))
                && (child.limit.is_some()
                    || child.offset != 0
                    || child.bad_limit_zero
                    || child.bad_limit.is_some())
                && (child.bad_limit.is_none()
                    || (!env.describe_only && !matches!(env.pass, ReadPass::Describe(_))))
            {
                return Err(Error::Unsupported);
            }
            let exists_only = matches!(kind, SubqueryKind::Exists) && !outer;
            let key_proj = match lifted {
                Some(c) if matches!(c.kind, TestKind::Exists(_) | TestKind::SelfIn(_)) => {
                    KeyProj::Replace(c.inner)
                }
                Some(c) => KeyProj::Append(c.inner),
                None => KeyProj::None,
            };
            let can_defer_err = lifted.is_none()
                && !outer
                && !in_empty_in
                && !unresolved_outer
                && !matches!(env.pass, ReadPass::Describe(_))
                && ((is_plain_sub
                    && (sub_in_row_test(q, target)
                        || sub_in_tvf_arg(q, target)
                        || q.defer_key_err))
                    || (!is_plain_sub && sub_in_tvf_arg(q, target)));
            let after_with = q.subqueries[i as usize].after_with;
            let had_ctes = !child.ctes.is_empty();
            let saved_desc = env.describe_only;
            let saved_orefs = env.outer_refs.len() as u64;
            let saved_nvm = env.no_values_merge;
            let saved_floor = env.cte_cache_floor;
            let saved_stmts = env.statements;
            let saved_frag = env.fragments.len() as u64;
            let spec_desc = allow_per_row
                && !has_outer_ref
                && (matches!(env.pass, ReadPass::Describe(_)) || env.describe_only);
            let mut spec_pending: Vec<(u64, bool)> = Vec::new();
            if skip_exec || spec_desc {
                env.describe_only = true;
            }
            if spec_desc && !env.no_cte_cache && !env.tracking {
                for bi in 0..env.bindings.len() as u64 {
                    let was_pending = bi >= saved_floor
                        && matches!(env.bindings[bi as usize].state, CteState::Pending(_));
                    let in_temp = bi < env.temp_desc.len() as u64
                        && matches!(env.temp_desc[bi as usize], TempDescEntry::Uncached(_));
                    if was_pending || in_temp {
                        spec_pending.push((bi, was_pending));
                    }
                }
            }
            if after_with {
                env.no_values_merge = true;
            }
            let saved_used = env.used_outer;
            let saved_min_nt = env.min_non_trig_depth;
            let saved_min_d = env.min_outer_depth;
            env.used_outer = false;
            env.min_non_trig_depth = u32::MAX;
            env.min_outer_depth = u32::MAX;
            let mut rel = relation();
            let mut sink = Output::memory();
            let run_res = run_query(
                p,
                &mut child,
                s,
                env,
                Run {
                    destination: Destination::Typed,
                    depth,
                    exists_only,
                    key_proj,
                    header: false,
                    pull: false,
                    trusted_indexes: false,
                    pushed: PushedRef::Absent,
                },
                &mut rel,
                &mut sink,
            );
            let run_used_outer = child.uses_outer || env.used_outer;
            let run_min_nt = child.min_non_trig_depth.min(env.min_non_trig_depth);
            let run_min_d = child.min_outer_depth.min(env.min_outer_depth);
            env.used_outer = saved_used || env.used_outer;
            env.min_non_trig_depth = saved_min_nt.min(env.min_non_trig_depth);
            env.min_outer_depth = saved_min_d.min(env.min_outer_depth);
            child.outer = None;
            child.outer_extra = Vec::new();
            env.retained -= outer_charge;
            outer_charge = 0;
            env.describe_only = saved_desc;
            if !saved_desc {
                truncate_outer_refs(env, saved_orefs);
            }
            env.no_values_merge = saved_nvm;
            env.cte_cache_floor = saved_floor;
            match run_res {
                Ok(sub_out) => {
                    if sub_out.used_outer {
                        if sub_out.used_non_trig_outer
                            && outer_shadowed_by_parent(p, q, probe, s, env, depth)
                        {
                            restore_spec_pending(env, &spec_pending);
                            if allow_per_row {
                                defer_nested_sub(env, q, i, target, pre_snap, false)?;
                                return Ok(ControlFlow::<()>::Continue(()));
                            }
                            return Err(Error::Unsupported);
                        }
                        record_sub_outer(q, i, child.min_non_trig_depth, child.min_outer_depth);
                    }
                }
                Err(Error::NotFound) => {
                    restore_spec_pending(env, &spec_pending);
                    if allow_per_row && !has_outer_ref {
                        defer_nested_sub(env, q, i, target, pre_snap, false)?;
                        return Ok(ControlFlow::<()>::Continue(()));
                    }
                    if outer_ref_safe {
                        return Err(Error::Unsupported);
                    }
                    return Err(Error::NotFound);
                }
                Err(err) => {
                    restore_spec_pending(env, &spec_pending);
                    if !env.trust_rejected
                        && outer
                        && matches!(kind, SubqueryKind::Membership(..))
                        && !saved_desc
                        && !matches!(env.pass, ReadPass::Describe(_))
                        && is_deferrable_sub_err(err)
                    {
                        return Err(Error::Unsupported);
                    }
                    // Defer pure runtime errors inside an uncorrelated subquery nested in a
                    // row-value test so incremental short-circuiting skips unevaluated slots.
                    // Re-run with `describe_only` when the error happened before `describe` or
                    // skipped `leave_ctes` syntax checks on unused CTEs so compile-time errors
                    // still fail eagerly and output width/affinity are preserved.
                    let try_per_row_desc = allow_per_row
                        && !has_outer_ref
                        && !matches!(env.pass, ReadPass::Describe(_));
                    let need_defer_desc = can_defer_err
                        && (rel.cols.is_empty()
                            || (had_ctes && !matches!(env.pass, ReadPass::Execute(_))));
                    let mut defer_used_outer = run_used_outer;
                    let mut defer_min_nt = run_min_nt;
                    let mut defer_min_d = run_min_d;
                    if !env.trust_rejected
                        && !saved_desc
                        && is_deferrable_sub_err(err)
                        && (need_defer_desc || try_per_row_desc)
                    {
                        if spec_work_exhausted(env) {
                            return Err(Error::ResourceLimit);
                        }
                        let saved_track = env.tracking;
                        let saved_orefs_d = env.outer_refs.len() as u64;
                        let saved_used_d = env.used_outer;
                        let saved_nondet_d = env.used_nondet;
                        let saved_min_nt_d = env.min_non_trig_depth;
                        let saved_min_d_d = env.min_outer_depth;
                        let err_stmts = env.statements;
                        env.describe_only = true;
                        let saved_td_err = if try_per_row_desc {
                            Some(enter_temp_desc(env))
                        } else {
                            None
                        };
                        if try_per_row_desc {
                            env.cte_cache_floor = saved_floor.max(env.bindings.len() as u64);
                        }
                        env.tracking = false;
                        env.statements = saved_stmts;
                        if after_with {
                            env.no_values_merge = true;
                        }
                        let mut drel = relation();
                        let mut dsink = Output::memory();
                        let dres = 'try_4: {
                            let mut dchild = match parse_subquery(&q.subqueries[i as usize], env) {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(e),
                            };
                            let mut d_charge: u64 = 0;
                            let result: Result<_, Error> = (|| {
                                if dchild.outer.is_none() {
                                    let (co, ce, ob) = charge_clone_outer_pair(
                                        &mut env.retained,
                                        &env.outer,
                                        &env.outer_extra,
                                        depth,
                                    )?;
                                    dchild.outer = co;
                                    dchild.outer_extra = ce;
                                    d_charge = ob;
                                }
                                let dout = run_query(
                                    p,
                                    &mut dchild,
                                    s,
                                    env,
                                    Run {
                                        destination: Destination::Typed,
                                        depth,
                                        exists_only,
                                        header: false,
                                        pull: false,
                                        trusted_indexes: false,
                                        key_proj: KeyProj::None,
                                        pushed: PushedRef::Absent,
                                    },
                                    &mut drel,
                                    &mut dsink,
                                )?;
                                Ok((dout, dchild.min_non_trig_depth, dchild.min_outer_depth))
                            })();
                            env.retained -= d_charge;
                            result
                        };
                        if let Some(st) = saved_td_err {
                            restore_temp_desc(env, st);
                        }
                        env.describe_only = saved_desc;
                        env.no_values_merge = saved_nvm;
                        env.cte_cache_floor = saved_floor;
                        env.tracking = saved_track;
                        let retry_shadowed = try_per_row_desc
                            && (match dres {
                                Ok((sub_out, _, _)) => {
                                    sub_out.used_outer
                                        && sub_out.used_non_trig_outer
                                        && outer_shadowed_by_parent(p, q, probe, s, env, depth)
                                }
                                _ => false,
                            });
                        // Account for the describe retry's statement delta before restoring err_stmts (or deferring).
                        let retry_stmts: u64 = if env.statements > saved_stmts {
                            env.statements - saved_stmts
                        } else {
                            0
                        };
                        charge_spec_work(env, retry_stmts);
                        env.statements = err_stmts;
                        if (matches!(dres, Err(Error::NotFound)) && try_per_row_desc)
                            || retry_shadowed
                        {
                            defer_nested_sub(env, q, i, target, pre_snap, false)?;
                            return Ok(ControlFlow::<()>::Continue(()));
                        }
                        env.fragments.truncate(saved_frag as usize);
                        truncate_outer_refs(env, saved_orefs_d);
                        env.used_outer = saved_used_d;
                        env.used_nondet = saved_nondet_d;
                        env.min_non_trig_depth = saved_min_nt_d;
                        env.min_outer_depth = saved_min_d_d;
                        if let Ok((dout, d_min_nt, d_min_d)) = dres {
                            if dout.used_outer {
                                defer_used_outer = true;
                                defer_min_nt = defer_min_nt.min(d_min_nt);
                                defer_min_d = defer_min_d.min(d_min_d);
                            }
                            if need_defer_desc {
                                rel = drel;
                            }
                        } else if need_defer_desc && let Err(derr) = dres {
                            return Err(derr);
                        }
                    }
                    if !env.trust_rejected
                        && can_defer_err
                        && !saved_desc
                        && is_deferrable_sub_err(err)
                        && !rel.cols.is_empty()
                    {
                        if defer_used_outer {
                            if defer_min_nt != u32::MAX
                                && outer_shadowed_by_parent(p, q, probe, s, env, depth)
                            {
                                return Err(Error::Unsupported);
                            }
                            record_sub_outer(q, i, defer_min_nt, defer_min_d);
                        }
                        let sub_meta = &q.subqueries[i as usize];
                        if sub_meta.row_pair == 1 {
                            let sid = q.sets.len() as u64 as u32;
                            q.sets
                                .push(empty_row_membership(0, rel.cols.len() as u64 as u32));
                            q.exprs[target.raw as usize].kind = ExprKind::SetTest(SetTest {
                                probe,
                                id: sid,
                                kind: TestKind::DeferredErr(err),
                            });
                            q.exprs[target.raw as usize].json_lit = JsonLit::None;
                            return Ok(ControlFlow::<()>::Continue(()));
                        } else if sub_meta.row_pair == 2 {
                            let lhs_target = sub_meta.row_first as u64;
                            let ExprKind::SetTest(lhs_st) = q.exprs[lhs_target as usize].kind
                            else {
                                return Err(Error::Corrupt);
                            };
                            let k = q.sets[lhs_st.id as usize].width as u64;
                            if rel.cols.len() as u64 != k {
                                return Err(Error::Sql(sub_meta.row_at as u64));
                            }
                            let ferr = if sub_meta.row_op == 0 {
                                err
                            } else {
                                match lhs_st.kind {
                                    TestKind::DeferredErr(le) => le,
                                    _ => err,
                                }
                            };
                            bind_deferred_err(q, target, probe, kind, Affinity::None, ferr);
                            return Ok(ControlFlow::<()>::Continue(()));
                        } else if sub_meta.row_count >= 2 {
                            if rel.cols.len() as u64 != sub_meta.row_count as u64 {
                                return Err(Error::Sql(sub_meta.row_at as u64));
                            }
                            let sid = q.sets.len() as u64 as u32;
                            let mut m =
                                empty_row_membership(sub_meta.row_first, sub_meta.row_count);
                            m.deferred_args = sub_arg_count(sub_meta) as u32;
                            q.sets.push(m);
                            q.exprs[target.raw as usize].kind = ExprKind::SetTest(SetTest {
                                probe,
                                id: sid,
                                kind: TestKind::DeferredErr(err),
                            });
                            q.exprs[target.raw as usize].json_lit = JsonLit::None;
                            return Ok(ControlFlow::<()>::Continue(()));
                        }
                        if !matches!(kind, SubqueryKind::Exists) && rel.cols.len() != 1 {
                            return Err(Error::Unsupported);
                        }
                        bind_deferred_err(q, target, probe, kind, rel_in_aff(&rel, 0), err);
                        return Ok(ControlFlow::<()>::Continue(()));
                    }
                    return Err(err);
                }
            }
            if let Some(c) = lifted {
                bind_set(q, target, probe, c.kind, c.inner_first, &rel)?;
            } else if outer {
                q.exprs[target.raw as usize].kind = outer_result(kind, probe, !rel.rows.is_empty());
                if matches!(kind, SubqueryKind::ScalarValue) {
                    q.exprs[target.raw as usize].hint |= EXPR_HINT_SCALAR_SUB;
                    if !rel.rows.is_empty() {
                        q.exprs[target.raw as usize].hint |= EXPR_HINT_STRIP_DECL_COLL;
                    }
                } else if matches!(kind, SubqueryKind::Membership(..)) {
                    q.exprs[target.raw as usize].hint |= EXPR_HINT_LIFTED_IN;
                }
            } else if let SubqueryKind::Membership(e, negated) = kind {
                bind_set(q, target, e, TestKind::In(negated), false, &rel)?;
            } else {
                bind_result(q, target, kind, &rel)?;
            }
            Ok(ControlFlow::<()>::Continue(()))
        })();
        env.retained -= outer_charge;
        if result?.is_break() {
            break;
        }
    }
    Ok(())
}

/// Build a table scan without quoting or reparsing a user-supplied table name.
/// A hidden first value carries the actual rowid, separate from declared columns.
pub fn raw_source(name: &str, rowid: bool) -> Query {
    let mut q = empty_query();
    q.sources.push(Source {
        name: name.to_text(),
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
    if rowid {
        let id = push_node(&mut q, ExprKind::Rowid);
        q.cols.push(ProjCol {
            expr: id,
            alias: None,
            is_star: false,
            label: Str::new(),
        });
    }
    let star = push_node(&mut q, ExprKind::Star);
    q.cols.push(ProjCol {
        expr: star,
        alias: None,
        is_star: true,
        label: Str::new(),
    });
    q.projected = q.exprs.len() as u64;
    q
}

pub const STORED_ROW_BYTES: u64 = 80;

pub const STORED_SLOT_BYTES: u64 = 32;

pub fn table_description(table: &Table, rowid: bool) -> Relation {
    let mut rel = relation();
    if rowid {
        let label = if let Some(ci) = table.rowid_alias {
            table.cols[ci as usize].name.to_text()
        } else {
            Str::lit("rowid")
        };
        let mut id = result_column(label, Affinity::Integer, Collation::Binary, 0);
        id.decl = if let Some(ci) = table.rowid_alias {
            table.cols[ci as usize].decl.clone()
        } else {
            "INTEGER".into()
        };
        id.visibility = Visibility::Rowid;
        id.has_coll = false;
        rel.cols.push(id);
        rel.set_coll.push(None);
        rel.in_coll.push(Collation::Binary);
    }
    for i in 0..table.cols.len() as u64 {
        let c = &table.cols[i as usize];
        let mut col = result_column(c.name.clone(), c.affinity, c.coll, rel.cols.len() as u64);
        col.decl = c.decl.clone();
        if table.rowid_alias == Some(i as u32) {
            col.integer_pk = true;
        }
        if c.generated_virtual {
            col.generated_virtual = true;
            col.slot = -1;
        }
        rel.cols.push(col);
        rel.set_coll.push(Some(c.coll));
        rel.in_coll.push(c.coll);
    }
    rel
}

pub fn source_data(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    src: &Source,
    src_idx: u64,
    depth: u64,
    items: &[PushItem],
) -> Result<(u64, bool), Error> {
    if !matches!(src.tvf_kind, TvfKind::None) {
        return Ok((store_table(env, j_tvf_describe_rel())?, false));
    }
    let saved_nvm = env.no_values_merge;
    let result: Result<_, Error> = (|| {
        if !src.sql.is_empty() {
            let mut child = if !src.values.is_empty() {
                let mut c = parse_read(
                    src.sql.as_bytes(),
                    &[],
                    Some(SlotSource {
                        uses: &src.uses,
                        base: src.base,
                    }),
                )?;
                resolve_operands(&mut c, &src.values)?;
                propagate_deferred_values(&mut c, &src.values);
                c
            } else {
                child_query(env, &src.sql, src.base)?
            };
            if src.after_with {
                env.no_values_merge = true;
            }
            let forward = prepare_source_pushdown(
                p,
                s,
                env,
                &mut child,
                &[],
                items,
                PushSourceKind::Derived,
                depth,
            );
            let pushed = if forward {
                PushedRef::Derived(items)
            } else {
                PushedRef::Absent
            };
            let mut rel = eval_derived_with_outer(p, s, env, child, depth, pushed)?;
            relation_names(&mut rel.cols, env.hash_key);
            return Ok((store_table(env, rel)?, false));
        }
        if !src.in_main
            && let Some(id) = lookup_cte(env, &src.name)
        {
            let tid: u64 = if env.describe_only {
                describe_cte(p, s, env, id, depth)?
            } else {
                materialize_cte(p, s, env, id, depth)?
            };
            return Ok((tid, false));
        }
        if let Some(index) = s.table_index(&src.name) {
            let table = &s.tables[index as usize];
            let rowid: bool = !table.without_rowid;
            if table.cols.is_empty() {
                return Err(Error::Unsupported);
            }
            if table.root < 2 || table.root as u64 > page_count(p) {
                return Err(Error::Corrupt);
            }
            let mut rel = table_description(table, rowid);
            if !matches!(env.pass, ReadPass::Describe(_)) && !env.describe_only {
                rel.outer = Some(index);
            }
            return Ok((store_table(env, rel)?, true));
        }
        if let Some(fi) = s.fts_index(&src.name) {
            let rel = fts_source_relation(p, s, env, fi, src_idx)?;
            return Ok((store_table(env, rel)?, true));
        }
        if let Some(vi) = s.view_index(&src.name) {
            let view = &s.views[vi as usize];
            for &active in env.view_stack.iter() {
                if active == vi {
                    return Err(Error::Unsupported);
                }
            }
            // A persisted SELECT cannot capture a caller's WITH binding.
            let caller = env.visible;
            let saved_outer = env.outer.take();
            let saved_outer_extra = std::mem::take(&mut env.outer_extra);
            // Isolate outer_refs because a persisted view restarts lexical depth at 0.
            let saved_outer_refs = std::mem::take(&mut env.outer_refs);
            let saved_views = env.view_stack.len() as u64;
            env.visible = None;
            env.no_values_merge = true;
            env.view_stack.push(vi);
            let res = 'try_5: {
                let mut child = match child_query(env, &view.sql, view.base) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                let view_cols = &view.columns;
                let forward = prepare_source_pushdown(
                    p,
                    s,
                    env,
                    &mut child,
                    view_cols,
                    items,
                    PushSourceKind::MainView,
                    depth,
                );
                let pushed = if forward {
                    PushedRef::View(items, view_cols)
                } else {
                    PushedRef::Absent
                };
                Ok(match child_result(p, s, env, depth, child, pushed) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                })
            };
            env.view_stack.truncate(saved_views as usize);
            truncate_outer_refs(env, 0);
            env.outer_refs = saved_outer_refs;
            env.outer = saved_outer;
            env.outer_extra = saved_outer_extra;
            env.visible = caller;
            let mut rel = match res {
                Ok(r) => r,
                Err(e) => return Err(e),
            };
            name_relation(&mut rel, &view.columns, env.hash_key)?;
            return Ok((store_table(env, rel)?, true));
        }
        if name_eq(&src.name, "sqlite_schema") || name_eq(&src.name, "sqlite_master") {
            let child = raw_source(&src.name, true);
            let mut rel = child_result(p, s, env, depth, child, PushedRef::Absent)?;
            rel.cols[0].visibility = Visibility::Rowid;
            return Ok((store_table(env, rel)?, true));
        }
        Err(Error::NotFound)
    })();
    env.no_values_merge = saved_nvm;
    result
}

pub fn using_column(cols: &[ColSpec], name: &str, start: u64, end: u64) -> Result<u32, Error> {
    let mut result: Option<u32> = None;
    for i in start..end {
        if matches!(
            cols[i as usize].visibility,
            Visibility::Visible | Visibility::Hidden
        ) && name_eq(&cols[i as usize].name, name)
        {
            if result.is_some() {
                return Err(Error::Ambiguous);
            }
            result = Some(i as u32);
        }
    }
    let Some(ci) = result else {
        return Err(Error::NotFound);
    };
    Ok(ci)
}

/// USING becomes an equality with the left operand first, so SQLite's
/// collation precedence is preserved. The right column stays addressable by name.
pub fn lower_using(
    q: &mut Query,
    tracking: bool,
    i: u64,
    start: u64,
    cols: &mut Vec<ColSpec>,
) -> Result<(), Error> {
    for k in 0..q.sources[i as usize].using_cols.len() as u64 {
        let name = &q.sources[i as usize].using_cols[k as usize];
        let dup = 'find_6: {
            for j in 0..k {
                if name_eq(&q.sources[i as usize].using_cols[j as usize], name) {
                    break 'find_6 true;
                }
            }
            false
        };
        if dup {
            continue;
        }
        let left: u32 = using_column(cols, name, 0, start)?;
        let right: u32 = {
            let end = cols.len() as u64;
            using_column(cols, name, start, end)
        }?;
        if tracking {
            remember_join(q, left);
            remember_join(q, right);
        }
        cols[right as usize].visibility = if matches!(
            cols[right as usize].visibility,
            Visibility::Hidden | Visibility::MergedHidden
        ) {
            Visibility::MergedHidden
        } else {
            Visibility::Merged
        };
        let lhs = push_node(q, ExprKind::Col(left));
        let rhs = push_node(q, ExprKind::Col(right));
        let eq = push_node(
            q,
            ExprKind::Bin(ExprBin {
                op: CMP_EQ,
                lhs,
                rhs,
            }),
        );
        let on = if let Some(prev) = q.sources[i as usize].on {
            push_node(q, ExprKind::And(prev, eq))
        } else {
            eq
        };
        q.sources[i as usize].on = Some(on);
    }
    Ok(())
}

pub fn tvf_hidden_needs(q: &Query, bindings: &[CteBinding]) -> (bool, bool) {
    let mut need_j = false;
    let mut need_r = false;
    for src in q.sources.iter() {
        for uc in src.using_cols.iter() {
            if name_eq(uc, "json") {
                need_j = true;
            }
            if name_eq(uc, "root") {
                need_r = true;
            }
        }
    }
    for &node in q.exprs.iter() {
        if let ExprKind::Name(sp) = node.kind {
            let nm = span_str(&q.lits, sp);
            if name_eq(&nm, "json") {
                need_j = true;
            }
            if name_eq(&nm, "root") {
                need_r = true;
            }
        }
    }
    for sub in q.subqueries.iter() {
        if !need_j && sql_contains_ident_ci(sub.sql.as_bytes(), "json") {
            need_j = true;
        }
        if !need_r && sql_contains_ident_ci(sub.sql.as_bytes(), "root") {
            need_r = true;
        }
    }
    for b in bindings.iter() {
        match &b.state {
            CteState::Pending(body) | CteState::Described(body) | CteState::ReadyOuter(body) => {
                if !need_j && sql_contains_ident_ci(body.sql.as_bytes(), "json") {
                    need_j = true;
                }
                if !need_r && sql_contains_ident_ci(body.sql.as_bytes(), "root") {
                    need_r = true;
                }
            }
            _ => {}
        }
    }
    (need_j, need_r)
}

/// Evaluates the leading (`sources[0]`) TVF source after `bind_query` has bound all
/// names, validated arguments, and indexed sets. Later (`i >= 1`) TVF sources open
/// lazily on first visit in `join_next` (caching non-lateral results in `Acc.tvf_cache`)
/// so empty prefixes or falsy outer/ON guards never invoke them.
/// Returns `false` when Pass 1 or Pass 2 statement-constant guards prove the query emits no
/// joined rows (leaving shared source tables untouched; the caller substitutes empty scratch tables).
pub fn eval_eager_tvfs(
    q: &mut Query,
    t: TableRef<'_>,
    env: &mut Scope<'_>,
    ids: &[u64],
) -> Result<bool, Error> {
    if !q.arms.is_empty() || q.sources.is_empty() {
        return Ok(true);
    }
    let has_any_tvf = 'find_7: {
        for src in q.sources.iter() {
            if !matches!(src.tvf_kind, TvfKind::None) {
                break 'find_7 true;
            }
        }
        false
    };
    if !has_any_tvf {
        return Ok(true);
    }
    let empty_tuple = Tuple {
        values: Vec::new(),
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
    let mut tmp = Bytes::new();
    // Pass 1: hoist 0-column pure scalar + Pass-1 row-list constants (WHERE then INNER JOIN ON
    // in forward order, never LEFT JOIN ON) before scanning any prefix.
    if let Some(fe) = q.filter
        && !eval_tvf_const_guards(q, t, fe, &empty_tuple, &mut tmp)?
    {
        return Ok(false);
    }
    for i in 0..q.sources.len() as u64 {
        if matches!(q.sources[i as usize].join, JoinKind::Inner)
            && let Some(oe) = q.sources[i as usize].on
            && !eval_tvf_const_guards(q, t, oe, &empty_tuple, &mut tmp)?
        {
            return Ok(false);
        }
    }
    // Pass 2: top-level `=`/`IS` RowListCmp 0-column components (INNER JOIN ON in reverse
    // source order, then WHERE; conjuncts reverse, components forward; never LEFT JOIN ON).
    // Like Pass 1, SQLite `where.c` hoists deterministic 0-column components independently of
    // skipped nondeterministic, parameter, or subquery terms, so `pass2: true` ignores `pass2_skip`.
    let mut pass2_skip = false;
    let mut no_pins = new_pinned_guards(q, 0);
    let mut ri = q.sources.len() as u64;
    while ri > 0 {
        ri -= 1;
        if matches!(q.sources[ri as usize].join, JoinKind::Inner)
            && let Some(oe) = q.sources[ri as usize].on
            && !eval_tvf_row_guards(
                q,
                t,
                0,
                true,
                oe,
                &empty_tuple,
                &mut pass2_skip,
                &mut no_pins,
                &mut tmp,
            )?
        {
            return Ok(false);
        }
    }
    if let Some(fe) = q.filter
        && !eval_tvf_row_guards(
            q,
            t,
            0,
            true,
            fe,
            &empty_tuple,
            &mut pass2_skip,
            &mut no_pins,
            &mut tmp,
        )?
    {
        return Ok(false);
    }
    let src0 = &q.sources[0];
    if matches!(src0.tvf_kind, TvfKind::None) || src0.tvf_args.is_empty() {
        return Ok(true);
    }
    let rv = RowView {
        table: t,
        payload: b"",
        types: &[],
        offsets: &[],
        values: &[],
        aggs: &[],
        rowid: 0,
        sql: q.sql,
        wins: None,
        missing: false,
    };
    let mut avals = Vec::with_capacity(src0.tvf_args.len());
    for &ae in src0.tvf_args.iter() {
        tmp.clear();
        let v = eval_expr(q, &rv, ae, &mut tmp)?;
        let buf = rv.buf(q, &tmp);
        avals.push(owned_of(v, buf));
    }
    let budget: u64 = if env.retained >= MAX_RETAINED {
        0
    } else {
        MAX_RETAINED - env.retained
    };
    let r = j_tvf_eval(
        src0.tvf_kind,
        &avals,
        src0.tvf_need_json,
        src0.tvf_need_root,
        budget,
    )?;
    charge(&mut env.retained, r.retained)?;
    env.tables[ids[0] as usize] = r;
    Ok(true)
}

pub fn prepare_sources(
    p: &mut Pager,
    q: &mut Query,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    exists_only: bool,
    pushed: PushedRef<'_>,
    cols: &mut Vec<ColSpec>,
    ids: &mut Vec<u64>,
) -> Result<(), Error> {
    for i in 0..q.sources.len() as u64 {
        let id: u64 = if !q.arms.is_empty() {
            compound_source(p, q, s, env, depth, exists_only, pushed)?
        } else if !matches!(q.sources[i as usize].tvf_kind, TvfKind::None) {
            let (need_j, need_r) = tvf_hidden_needs(q, &env.bindings);
            q.sources[i as usize].tvf_need_json = need_j;
            q.sources[i as usize].tvf_need_root = need_r;
            q.sources[i as usize].tvf_lateral = false;
            q.sources[i as usize].is_main_table = false;
            store_table(env, j_tvf_describe_rel())?
        } else {
            let items = collect_source_pushdown(q, s, env, i, depth);
            let (sid, is_main) = source_data(p, s, env, &q.sources[i as usize], i, depth, &items)?;
            q.sources[i as usize].is_main_table = is_main;
            sid
        };
        // Only base tables have a scan pending here. Materialization replaces the relation.
        q.sources[i as usize].is_base_table = env.tables[id as usize].outer.is_some();
        if q.arms.is_empty() {
            for &has_ep in env.tables[id as usize].in_agg_ep.iter() {
                if has_ep {
                    return Err(Error::Unsupported);
                }
            }
        }
        let start = cols.len() as u64;
        for k in 0..env.tables[id as usize].cols.len() as u64 {
            let c = &env.tables[id as usize].cols[k as usize];
            let eff_coll =
                if !q.arms.is_empty() && k < env.tables[id as usize].set_coll.len() as u64 {
                    env.tables[id as usize].set_coll[k as usize].unwrap_or(Collation::Binary)
                } else {
                    c.coll
                };
            let mut copy_col =
                result_column(c.name.clone(), c.affinity, eff_coll, cols.len() as u64);
            if q.arms.is_empty() {
                copy_col.decl = c.decl.clone();
                copy_col.integer_pk = c.integer_pk;
                copy_col.is_json_tvf_val = c.is_json_tvf_val;
            }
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
        let tracking = env.tracking && !q.sites.is_empty();
        lower_using(q, tracking, i, start, cols)?;
        ids.push(id);
    }
    Ok(())
}
