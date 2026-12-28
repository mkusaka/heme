use crate::*;

/// A WITH body sees the entire list that declared it, even if its first
/// reference comes from inside a different WITH. Links skip those inner names.
#[derive(Clone, Copy, Debug)]
pub struct CteId {
    pub raw: u64,
}

#[derive(Debug)]
pub struct CteBody {
    pub head: CteId,
    pub sql: Str,
    pub base: Option<u64>,
    pub columns: Vec<Str>,
}

#[derive(Debug)]
pub enum CteState {
    Pending(CteBody),
    Described(CteBody),
    Resolving,
    Ready,
    ReadyOuter(CteBody),
}

#[derive(Debug)]
pub struct CteBinding {
    pub name: Str,
    pub next: Option<CteId>,
    pub table: u64,
    pub state: CteState,
    pub used_outer: bool,
    pub min_non_trig_depth: u32,
    pub min_outer_depth: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct CteOuterMeta {
    pub used_outer: bool,
    pub min_non_trig_depth: u32,
    pub min_outer_depth: u32,
}

/// Copy projection of `TempDescEntry`, carrying whether the saved slot records
/// an outer dependency (`Uncached(had_outer)` or `Cached(had_saved_outer)`).
#[derive(Clone, Copy, Debug)]
pub enum CteTempSlot {
    Off,
    Uncached(bool),
    Cached(bool),
}

pub fn cte_prior_kind(b: &CteBinding) -> SavedCteKind {
    match b.state {
        CteState::ReadyOuter(_) => SavedCteKind::ReadyOuter,
        CteState::Described(_) => SavedCteKind::Described,
        CteState::Pending(_) | CteState::Resolving | CteState::Ready => SavedCteKind::Pending,
    }
}

pub fn cte_binding_meta(b: &CteBinding) -> CteOuterMeta {
    CteOuterMeta {
        used_outer: b.used_outer,
        min_non_trig_depth: b.min_non_trig_depth,
        min_outer_depth: b.min_outer_depth,
    }
}

pub fn cte_commit_binding(b: &mut CteBinding, meta: CteOuterMeta, state: CteState) {
    b.used_outer = meta.used_outer;
    b.min_non_trig_depth = meta.min_non_trig_depth;
    b.min_outer_depth = meta.min_outer_depth;
    b.state = state;
}

pub fn restore_cte_state(b: &mut CteBinding, kind: SavedCteKind, body: CteBody) {
    match kind {
        SavedCteKind::ReadyOuter => {
            b.state = CteState::ReadyOuter(body);
        }
        SavedCteKind::Described => {
            b.state = CteState::Described(body);
        }
        SavedCteKind::Pending => cte_commit_binding(
            b,
            CteOuterMeta {
                used_outer: false,
                min_non_trig_depth: u32::MAX,
                min_outer_depth: u32::MAX,
            },
            CteState::Pending(body),
        ),
    }
}

pub fn cte_propagate_outer(env: &mut Scope<'_>, meta: CteOuterMeta) {
    if meta.used_outer {
        env.used_outer = true;
        env.min_non_trig_depth = env.min_non_trig_depth.min(meta.min_non_trig_depth);
        env.min_outer_depth = env.min_outer_depth.min(meta.min_outer_depth);
    }
}

pub fn cte_temp_slot(env: &Scope<'_>, bi: u64) -> CteTempSlot {
    if bi >= env.temp_desc.len() as u64 {
        return CteTempSlot::Off;
    }
    match &env.temp_desc[bi as usize] {
        TempDescEntry::Uncached(ho) => CteTempSlot::Uncached(*ho),
        TempDescEntry::Cached(sv) => CteTempSlot::Cached(
            matches!(sv.kind, SavedCteKind::ReadyOuter) || sv.charged > 0 || sv.had_outer,
        ),
        TempDescEntry::Off => CteTempSlot::Off,
    }
}

pub fn temp_desc_had_outer(env: &Scope<'_>, bi: u64) -> bool {
    match cte_temp_slot(env, bi) {
        CteTempSlot::Uncached(ho) | CteTempSlot::Cached(ho) => ho,
        CteTempSlot::Off => false,
    }
}

pub fn cte_commit_temp(
    env: &mut Scope<'_>,
    id: CteId,
    table: u64,
    td: CteTempSlot,
    prior_kind: SavedCteKind,
    prev: CteOuterMeta,
    rel_ret: u64,
    rel: Relation,
) {
    match td {
        CteTempSlot::Uncached(had_outer) => {
            let prev_rel = std::mem::replace(&mut env.tables[table as usize], rel);
            env.temp_desc[id.raw as usize] = TempDescEntry::Cached(SavedCte {
                kind: prior_kind,
                table_rel: prev_rel,
                charged: rel_ret,
                had_outer,
                used_outer: prev.used_outer,
                min_non_trig_depth: prev.min_non_trig_depth,
                min_outer_depth: prev.min_outer_depth,
            });
        }
        CteTempSlot::Cached(_) => {
            env.tables[table as usize] = rel;
            let prev_entry =
                std::mem::replace(&mut env.temp_desc[id.raw as usize], TempDescEntry::Off);
            if let TempDescEntry::Cached(mut sv) = prev_entry {
                sv.charged += rel_ret;
                env.temp_desc[id.raw as usize] = TempDescEntry::Cached(sv);
            }
        }
        CteTempSlot::Off => {}
    }
}

/// Evaluate a derived-table or CTE child query (`c.derived = true`), charging
/// any cloned enclosing outer scopes to `env.retained` for the duration of the call.
pub fn eval_derived_with_outer(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    child: Query,
    depth: u64,
    pushed: PushedRef<'_>,
) -> Result<Relation, Error> {
    let mut c = child;
    c.derived = true;
    let mut outer_charge: u64 = 0;
    let result: Result<_, Error> = (|| {
        if c.outer.is_none() {
            let (co, ce, ob) =
                charge_clone_outer_pair(&mut env.retained, &env.outer, &env.outer_extra, depth)?;
            c.outer = co;
            c.outer_extra = ce;
            outer_charge = ob;
        }
        child_result(p, s, env, depth, c, pushed)
    })();
    env.retained -= outer_charge;
    result
}

pub fn eval_cte_body(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    body: &CteBody,
    depth: u64,
) -> (Result<Relation, Error>, CteOuterMeta) {
    let caller = env.visible;
    let saved_used = env.used_outer;
    let saved_min_nt = env.min_non_trig_depth;
    let saved_min_d = env.min_outer_depth;
    env.visible = Some(body.head);
    env.used_outer = false;
    env.min_non_trig_depth = u32::MAX;
    env.min_outer_depth = u32::MAX;
    let res = 'try_1: {
        let child = match child_query(env, &body.sql, body.base) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let mut rel = match eval_derived_with_outer(p, s, env, child, depth, PushedRef::Absent) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        match name_relation(&mut rel, &body.columns, env.hash_key) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(rel)
    };
    let meta = CteOuterMeta {
        used_outer: env.used_outer,
        min_non_trig_depth: env.min_non_trig_depth,
        min_outer_depth: env.min_outer_depth,
    };
    env.visible = caller;
    env.used_outer = saved_used || meta.used_outer;
    env.min_non_trig_depth = saved_min_nt.min(meta.min_non_trig_depth);
    env.min_outer_depth = saved_min_d.min(meta.min_outer_depth);
    (res, meta)
}

pub fn declare_ctes(q: &mut Query, env: &mut Scope<'_>) -> Result<(), Error> {
    if q.ctes.is_empty() {
        return Ok(());
    }
    if q.ctes.len() as u64 > 128 - env.statements {
        return Err(Error::ResourceLimit);
    }
    let head = CteId {
        raw: env.bindings.len() as u64 + q.ctes.len() as u64 - 1,
    };
    while let Some(cte) = q.ctes.pop().ok_or(NotFound {}).ok() {
        let CommonTable {
            name,
            columns,
            sql,
            base,
            ..
        } = cte;
        // Reserve in the declaring query. A child's scratch tables go
        // away when it returns, but a CTE first used there must survive.
        let table = env.tables.len() as u64;
        env.tables.push(relation());
        let next = env.visible;
        env.visible = Some(CteId {
            raw: env.bindings.len() as u64,
        });
        let body = CteBody {
            head,
            sql,
            base,
            columns,
        };
        env.bindings.push(CteBinding {
            name,
            next,
            table,
            state: CteState::Pending(body),
            used_outer: false,
            min_non_trig_depth: u32::MAX,
            min_outer_depth: u32::MAX,
        });
    }
    Ok(())
}

pub fn lookup_cte(env: &Scope<'_>, name: &str) -> Option<CteId> {
    let mut at = env.visible;
    while let Some(id) = at {
        if name_eq(&env.bindings[id.raw as usize].name, name) {
            return Some(id);
        }
        at = env.bindings[id.raw as usize].next;
    }
    None
}

pub fn enter_cte(binding: &mut CteBinding) -> Result<CteBody, Error> {
    let state = std::mem::replace(&mut binding.state, CteState::Resolving);
    // Re-entering a definition is a cycle, never a reference to a disk table.
    match state {
        CteState::Pending(body) | CteState::Described(body) | CteState::ReadyOuter(body) => {
            Ok(body)
        }
        _ => Err(Error::Unsupported),
    }
}

pub fn materialize_cte(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    id: CteId,
    depth: u64,
) -> Result<u64, Error> {
    let table = env.bindings[id.raw as usize].table;
    let no_cache = env.no_cte_cache || id.raw < env.cte_cache_floor;
    let prior_kind = cte_prior_kind(&env.bindings[id.raw as usize]);
    let was_ready_outer = matches!(prior_kind, SavedCteKind::ReadyOuter);
    let was_described = matches!(prior_kind, SavedCteKind::Described);
    let prev = cte_binding_meta(&env.bindings[id.raw as usize]);
    let td = cte_temp_slot(env, id.raw);
    if matches!(env.bindings[id.raw as usize].state, CteState::Ready)
        || (was_ready_outer
            && (!no_cache || (!env.no_cte_cache && matches!(td, CteTempSlot::Cached(_)))))
    {
        cte_propagate_outer(env, prev);
        return Ok(table);
    }
    let body = enter_cte(&mut env.bindings[id.raw as usize])?;
    let saved_nondet = env.used_nondet;
    env.used_nondet = false;
    let (res, meta) = eval_cte_body(p, s, env, &body, depth);
    let cte_nondet = env.used_nondet;
    // An uncorrelated CTE cached as .Ready freezes its rows across reuses, so
    // only an uncached outer-dependent volatile CTE propagates nondeterminism.
    env.used_nondet = saved_nondet || (cte_nondet && meta.used_outer);
    let saved_ready_outer = temp_desc_had_outer(env, id.raw);
    let can_temp = !env.no_cte_cache
        && id.raw < env.cte_cache_floor
        && (matches!(td, CteTempSlot::Uncached(_))
            || (matches!(td, CteTempSlot::Cached(_)) && was_described));
    match res {
        Ok(rel) => {
            if (was_ready_outer || saved_ready_outer || (meta.used_outer && no_cache))
                && can_temp
                && !cte_nondet
            {
                let rel_ret = rel.retained;
                if let Err(e) = charge(&mut env.retained, rel_ret) {
                    restore_cte_state(&mut env.bindings[id.raw as usize], prior_kind, body);
                    return Err(e);
                }
                cte_commit_temp(env, id, table, td, prior_kind, prev, rel_ret, rel);
                cte_commit_binding(
                    &mut env.bindings[id.raw as usize],
                    meta,
                    CteState::ReadyOuter(body),
                );
                return Ok(table);
            }
            if was_ready_outer || saved_ready_outer || (meta.used_outer && (no_cache || cte_nondet))
            {
                restore_cte_state(&mut env.bindings[id.raw as usize], prior_kind, body);
                return store_table(env, rel);
            }
            if let Err(e) = charge(&mut env.retained, rel.retained) {
                restore_cte_state(&mut env.bindings[id.raw as usize], prior_kind, body);
                return Err(e);
            }
            if !matches!(td, CteTempSlot::Off) {
                env.temp_desc[id.raw as usize] = TempDescEntry::Off;
            }
            env.tables[table as usize] = rel;
            let next_state = if meta.used_outer {
                CteState::ReadyOuter(body)
            } else {
                CteState::Ready
            };
            cte_commit_binding(&mut env.bindings[id.raw as usize], meta, next_state);
            Ok(table)
        }
        Err(e) => {
            restore_cte_state(&mut env.bindings[id.raw as usize], prior_kind, body);
            Err(e)
        }
    }
}

pub fn describe_cte(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    id: CteId,
    depth: u64,
) -> Result<u64, Error> {
    let table = env.bindings[id.raw as usize].table;
    let td = cte_temp_slot(env, id.raw);
    let allow_cache = !env.no_cte_cache && !env.tracking;
    let can_perm = allow_cache && id.raw >= env.cte_cache_floor;
    let can_temp =
        allow_cache && id.raw < env.cte_cache_floor && matches!(td, CteTempSlot::Uncached(_));
    let prior_kind = cte_prior_kind(&env.bindings[id.raw as usize]);
    let was_ready_outer = matches!(prior_kind, SavedCteKind::ReadyOuter);
    let has_schema = matches!(
        prior_kind,
        SavedCteKind::Described | SavedCteKind::ReadyOuter
    );
    let prev = cte_binding_meta(&env.bindings[id.raw as usize]);
    if matches!(env.bindings[id.raw as usize].state, CteState::Ready)
        || (has_schema && ((allow_cache && matches!(td, CteTempSlot::Cached(_))) || can_perm))
    {
        cte_propagate_outer(env, prev);
        return Ok(table);
    }
    let body = enter_cte(&mut env.bindings[id.raw as usize])?;
    let (res, meta) = eval_cte_body(p, s, env, &body, depth);
    match res {
        Ok(rel) => {
            if can_temp {
                cte_commit_temp(env, id, table, td, prior_kind, prev, 0, rel);
                cte_commit_binding(
                    &mut env.bindings[id.raw as usize],
                    meta,
                    CteState::Described(body),
                );
                return Ok(table);
            }
            if can_perm && !was_ready_outer {
                env.tables[table as usize] = rel;
                cte_commit_binding(
                    &mut env.bindings[id.raw as usize],
                    meta,
                    CteState::Described(body),
                );
                return Ok(table);
            }
            restore_cte_state(&mut env.bindings[id.raw as usize], prior_kind, body);
            store_table(env, rel)
        }
        Err(e) => {
            restore_cte_state(&mut env.bindings[id.raw as usize], prior_kind, body);
            Err(e)
        }
    }
}

pub fn leave_ctes(env: &mut Scope<'_>, first: u64, depth: u64) -> Result<(), Error> {
    if first == env.bindings.len() as u64 {
        return Ok(());
    }
    // Unused definitions still have to parse. They need neither a catalog
    // lookup nor an evaluation. Prepared executions reuse that syntax check.
    if !matches!(env.pass, ReadPass::Execute(_)) {
        let mut count = env.statements;
        let source = if !env.view_stack.is_empty() {
            SyntaxSource::Stored
        } else if let ReadPass::Describe(uses) = env.pass {
            SyntaxSource::Prepared(uses)
        } else {
            SyntaxSource::Direct(env.params)
        };
        for i in first..env.bindings.len() as u64 {
            if let CteState::Pending(body) = &env.bindings[i as usize].state {
                check_read_tree(&body.sql, body.base, source, depth, &mut count)?;
            }
        }
        env.statements = count;
    }
    env.visible = env.bindings[first as usize].next;
    env.bindings.truncate(first as usize);
    Ok(())
}
