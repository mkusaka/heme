use crate::*;

pub const TRIG_DIRECT_ROW_LIMIT: u64 = 1_048_576;

pub const TRIG_DIRECT_CELL_LIMIT: u64 = 65_536;

/// A suspended trigger command owns detached rows (INSERT) or detached
/// primary keys (UPDATE, DELETE), or whole OLD images for a view. Child
/// edits can spill but must release that suffix before this command advances.
#[derive(Debug)]
pub struct TriggerCursor {
    pub rows: Spool,
    pub floor: u64,
    pub retained: u64,
    pub sql: SqlState,
}

#[derive(Debug)]
pub enum TriggerStepFlow {
    Complete,
    Submit(EventFrame, Option<ConflictPolicy>),
    Raise(RaiseAction),
}

#[inline]
pub fn row_target_bytes(row: &WriteRow, target: Target) -> u64 {
    match target {
        Target::Rowid => 0,
        Target::Column(ci) => binding_bytes(&row.vals[ci.raw as usize]),
    }
}

#[inline]
pub fn trigger_read_bytes(event: &EventFrame, read: RegisterRead) -> Result<u64, Error> {
    if matches!(read.side, RegisterSide::Old) {
        let Some(row) = &event.old else {
            return Err(Error::Corrupt);
        };
        return Ok(row_target_bytes(row, read.target));
    }
    if !matches!(read.side, RegisterSide::New) {
        return Err(Error::Corrupt);
    }
    let Some(row) = &event.new else {
        return Err(Error::Corrupt);
    };
    Ok(row_target_bytes(row, read.target))
}

#[inline]
pub fn trigger_read_value(
    owner: &Table,
    event: &EventFrame,
    read: RegisterRead,
) -> Result<OwnedVal, Error> {
    if matches!(read.side, RegisterSide::Old) {
        let Some(row) = &event.old else {
            return Err(Error::Corrupt);
        };
        return Ok(parent_value(owner, row, read.target));
    }
    if !matches!(read.side, RegisterSide::New) {
        return Err(Error::Corrupt);
    }
    let Some(row) = &event.new else {
        return Err(Error::Corrupt);
    };
    Ok(parent_value(owner, row, read.target))
}

pub fn trigger_values(
    owner: &Table,
    event: &EventFrame,
    reads: &[RegisterRead],
) -> Result<Vec<OwnedVal>, Error> {
    let mut values = Vec::with_capacity(reads.len());
    let mut bytes = 0u64;
    for &read in reads.iter() {
        let value = trigger_read_value(owner, event, read)?;
        charge(&mut bytes, 64 + binding_bytes(&value))?;
        values.push(value);
    }
    Ok(values)
}

pub fn trigger_table_defaults(t: &Table, now_ns: i64) -> Result<Vec<OwnedVal>, Error> {
    let all_null = 'find_1: {
        for col in t.cols.iter() {
            if !matches!(col.dflt, Dflt::None | Dflt::Null) {
                break 'find_1 false;
            }
        }
        true
    };
    if all_null {
        return Ok(vec![OwnedVal::Null; t.cols.len()]);
    }
    ss_defaults_at(t, now_ns)
}

pub fn trigger_single_values_kind(step: &TriggerStep) -> u8 {
    // Returns 0 = ineligible, 1 = bare registers/literals/bools, 2 = non-volatile scalar exprs.
    if !step.fragments.is_empty() || step.targets.len() as u64 != step.width {
        return 0;
    }
    if step.width > 1024 {
        return 0;
    }
    let q = &step.arena;
    if !q.sources.is_empty()
        || !q.ctes.is_empty()
        || !q.arms.is_empty()
        || !q.subqueries.is_empty()
        || !q.sets.is_empty()
        || !q.bounds.is_empty()
        || !q.agg_args.is_empty()
        || has_win_syntax(q)
        || !q.group_by.is_empty()
        || !q.order.is_empty()
        || q.filter.is_some()
        || q.having.is_some()
        || q.distinct
        || q.limit.is_some()
        || q.offset != 0
        || q.bad_limit.is_some()
        || q.value_rows.len() != 1
    {
        return 0;
    }
    if q.value_rows[0].len() as u64 != step.width {
        return 0;
    }
    let simple = 'find_2: {
        for &e in q.value_rows[0].iter() {
            match q.exprs[e.raw as usize].kind {
                ExprKind::Extension(_) | ExprKind::Lit(_) | ExprKind::Truth(_) => {}
                _ => {
                    break 'find_2 false;
                }
            }
        }
        true
    };
    if simple {
        return 1;
    }
    for &node in q.exprs.iter() {
        match node.kind {
            ExprKind::Name(_)
            | ExprKind::Star
            | ExprKind::Agg(_)
            | ExprKind::Col(_)
            | ExprKind::Rowid
            | ExprKind::SetTest(_)
            | ExprKind::CmpCol(_) => return 0,
            ExprKind::Call(c) => match c.func {
                Scalar::Core(f) => match f {
                    CoreFn::Random | CoreFn::RandomBlob => return 0,
                    _ => {}
                },
                _ => {}
            },
            _ => {}
        }
    }
    2
}

#[inline]
pub fn trigger_spool_cap_upper(width: u64, payload: u64) -> u64 {
    // One buffered SQLite record fits in <= 9 + 17*width + payload bytes (9-byte
    // header varint plus up to 9-byte serial varint and 8-byte scalar body per cell).
    // spool_row writes an 8-byte length prefix then the record into a fresh Bytes
    // buffer. Bytes.grow(8) allocates len=64 with backing cap=120 via buf_class_span
    // (+8 BUF_GUARD_BYTES, or cap=64 under BLOOD_RT_GUARD=1); for want in 65..=128,
    // Bytes.grow(want) requests 128 > 120 and BirOp.BufGrowU8 computes
    // max(128, 120 * 2) = 240 (spool_retained = 240). For want >= 129, next_cap is
    // 64 * 2^m >= 256 > 240 with next_cap < 2 * want. max(256, 4 * want) strictly
    // bounds spool_retained for all want >= 1 (plain and BLOOD_RT_GUARD=1). Callers
    // cap width <= 1024 and payload <= MAX_BUFFERED_RECORD, so want <= 67_126_289
    // and cap <= 268_505_156 (no u64 overflow).
    let want = 17 + width * 17 + payload;
    let cap = want * 4;
    if cap < 256 { 256 } else { cap }
}

#[inline]
pub fn trigger_target_has_trigger(cat: &Catalog, target: ObjectRef) -> bool {
    let Some(objects) = &cat.objects else {
        return true;
    };
    for rule in objects.triggers.iter() {
        if rule.target == target {
            return true;
        }
    }
    false
}

pub fn try_direct_trigger_insert(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    event: &EventFrame,
    step: &TriggerStep,
    caller: ObjectRef,
    effective_mode: Option<ConflictPolicy>,
    stack_bytes: u64,
) -> Result<Option<EventFrame>, Error> {
    let Some(ChangeTarget::Table(ti)) = step.target else {
        return Ok(None);
    };
    // The bypassed cursor.retained is not charged to stack.budget.bytes while the
    // child INSERT runs. Restrict the direct path to leaf targets that cannot raise
    // stack.budget.bytes or push child events/spools: non-REPLACE mode (no NOT NULL
    // DEFAULT expansion or conflict-victim DELETE; DDL accepts only ON CONFLICT
    // ABORT), no generated columns (no post-rowid frame growth), and no triggers on
    // target (INSERT never collects FK cascade actions).
    if effective_mode == Some(ConflictPolicy::Replace) {
        return Ok(None);
    }
    let kind = trigger_single_values_kind(step);
    if kind == 0 {
        return Ok(None);
    }
    if stack_bytes > MAX_RETAINED {
        return Ok(None);
    }
    let headroom = MAX_RETAINED - stack_bytes;
    if trigger_spool_cap_upper(step.width, 0) > headroom {
        return Ok(None);
    }
    let t = &cat.schema.tables[ti.raw as usize];
    if !t.generated_order.is_empty() || table_has_expr_default(t, &cat.tables[ti.raw as usize]) {
        return Ok(None);
    }
    let Some(target) = table_object(cat, ti).ok() else {
        return Ok(None);
    };
    if trigger_target_has_trigger(cat, target) {
        return Ok(None);
    }
    let q = &step.arena;
    let exprs = &q.value_rows[0];
    let mut automatic = !t.without_rowid;
    let mut data = 0u64;
    let spool_need: u64;
    let mut row = WriteRow {
        id: 0,
        vals: Vec::new(),
    };
    if kind == 1 {
        let mut read_bytes = 0u64;
        for &read in step.reads.iter() {
            charge(&mut read_bytes, 64 + trigger_read_bytes(event, read)?)?;
        }
        if !q.operands.is_empty() {
            if read_bytes > MAX_BUFFERED_RECORD
                || q.lits.len() as u64 > MAX_BUFFERED_RECORD - read_bytes
            {
                return Ok(None);
            }
            for i in 0..q.operands.len() as u64 {
                let site = q.operands[i as usize];
                if site.slot.raw as u64 >= step.reads.len() as u64
                    || site.node.raw as u64 >= q.exprs.len() as u64
                {
                    return Ok(None);
                }
                if !matches!(q.exprs[site.node.raw as usize].kind, ExprKind::Extension(id) if id as u64 == i)
                {
                    return Ok(None);
                }
            }
        }
        let lit_buf = Buf {
            row: b"",
            lits: &q.lits,
            agg: b"",
        };
        let mut raw_data = 0u64;
        for k in 0..step.width {
            let vb: u64 = match q.exprs[exprs[k as usize].raw as usize].kind {
                ExprKind::Extension(site) => {
                    if site as u64 >= q.operands.len() as u64 {
                        return Err(Error::Corrupt);
                    }
                    let slot = q.operands[site as usize].slot.raw as u64;
                    if slot >= step.reads.len() as u64 {
                        return Err(Error::Corrupt);
                    }
                    trigger_read_bytes(event, step.reads[slot as usize])?
                }
                ExprKind::Lit(v) => val_bytes(v, lit_buf).len() as u64,
                ExprKind::Truth(_) => 0,
                _ => return Err(Error::Corrupt),
            };
            if vb > TRIG_DIRECT_CELL_LIMIT || raw_data > TRIG_DIRECT_ROW_LIMIT - vb {
                return Ok(None);
            }
            raw_data += vb;
        }
        spool_need = trigger_spool_cap_upper(step.width, raw_data);
        if spool_need > headroom {
            return Ok(None);
        }
        stamp_sql_clock(p);
        row.vals = trigger_table_defaults(t, p.sql.now_ns)?;
        for k in 0..step.width {
            let e = exprs[k as usize];
            let value = match q.exprs[e.raw as usize].kind {
                ExprKind::Extension(site) => {
                    let slot = q.operands[site as usize].slot.raw as u64;
                    let v = trigger_read_value(owner, event, step.reads[slot as usize])?;
                    if let OwnedVal::Real(f) = &v
                        && (*f).is_nan()
                    {
                        OwnedVal::Null
                    } else {
                        v
                    }
                }
                ExprKind::Lit(v) => {
                    if let Val::Real(f) = v
                        && f.is_nan()
                    {
                        OwnedVal::Null
                    } else {
                        owned_of(v, lit_buf)
                    }
                }
                ExprKind::Truth(b) => OwnedVal::Int(if b { 1 } else { 0 }),
                _ => return Err(Error::Corrupt),
            };
            let field = step.targets[k as usize];
            if matches!(field, Target::Rowid) {
                if matches!(value, OwnedVal::Null) {
                    continue;
                }
                automatic = false;
            }
            let aff = assignment_affinity(t, field);
            mu_assign(&mut row, field, value, aff, t.rowid_alias, true, &mut data)?;
        }
    } else {
        let values = trigger_values(owner, event, &step.reads)?;
        let mut bq = q.clone();
        resolve_operands(&mut bq, &values)?;
        stamp_sql_clock(p);
        let tab = TableRef {
            cols: &[],
            root: 0,
            rowid_alias: None,
            without_rowid: false,
            generated: None,
        };
        bind_query(&mut bq, tab)?;
        let rview = RowView {
            table: tab,
            payload: b"",
            types: &[],
            offsets: &[],
            rowid: 0,
            values: &[],
            aggs: &[],
            sql: live_sql(p),
            wins: None,
            missing: false,
        };
        let mut tmp = Bytes::new();
        let mut vals = Vec::with_capacity(step.width as usize);
        let mut eval_data = 0u64;
        for k in 0..step.width {
            let v = eval_expr(&bq, &rview, bq.value_rows[0][k as usize], &mut tmp)?;
            let buf = Buf {
                row: b"",
                lits: &bq.lits,
                agg: &tmp,
            };
            let vb = val_bytes(v, buf).len() as u64;
            if vb > MAX_BUFFERED_RECORD - eval_data {
                return Err(Error::ResourceLimit);
            }
            eval_data += vb;
            vals.push(owned_of(v, buf));
        }
        if eval_data > TRIG_DIRECT_ROW_LIMIT {
            record_budget(&vals, 0, &[])?;
        }
        spool_need = trigger_spool_cap_upper(step.width, eval_data);
        if spool_need > headroom {
            return Ok(None);
        }
        row.vals = trigger_table_defaults(t, p.sql.now_ns)?;
        vals.reverse();
        for &field in step.targets.iter() {
            let Some(value) = vals.pop().ok_or(NotFound {}).ok() else {
                return Err(Error::Corrupt);
            };
            if matches!(field, Target::Rowid) {
                if matches!(value, OwnedVal::Null) {
                    continue;
                }
                automatic = false;
            }
            let aff = assignment_affinity(t, field);
            mu_assign(&mut row, field, value, aff, t.rowid_alias, true, &mut data)?;
        }
    }
    if automatic {
        row.id = -1;
        if let Some(ci) = t.rowid_alias {
            row.vals[ci as usize] = OwnedVal::Int(-1);
        }
    }
    let mut out = row_event(target, RowChange::Insert(row), Vec::new(), Some(caller));
    out.automatic = automatic;
    if frame_size(&out) > headroom - spool_need {
        return Ok(None);
    }
    Ok(Some(out))
}

pub fn trigger_resolve_subqueries(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    event: &EventFrame,
    q: &mut Query,
    hash_key: SipKey,
    root: Option<ExprId>,
) -> Result<(), Error> {
    for si in 0..q.subqueries.len() as u64 {
        let sub = &q.subqueries[si as usize];
        if let Some(e) = root
            && !{
                let target = enclosing_sub_target(q, sub.target);
                expr_reaches(q, e, target, 0)
            }
        {
            continue;
        }
        if sub.row_count >= 2 || sub.row_pair != 0 {
            return Err(Error::Unsupported);
        }
        if sub_only_in_empty_row_in(q, sub.target) {
            q.exprs[sub.target.raw as usize].kind = ExprKind::Lit(Val::Null);
            q.exprs[sub.target.raw as usize].hint |= EXPR_HINT_EMPTY_IN_SUB;
            continue;
        }
        let (side, used_cols) =
            trigger_sub_outer_side(p, &cat.schema, owner, &sub.sql, event.verb)?;
        let outer_row = if side == 1 {
            &event.new
        } else if side == 2 {
            &event.old
        } else {
            &None
        };
        let outer = trigger_outer_scope(owner, side, outer_row, &used_cols)?;
        // A WHEN or RAISE expression can skip a nested CASE arm. Writes
        // without an expression root retain the ordinary DML deferral rules.
        let can_defer = root.is_some() || sub_in_row_test(q, sub.target);
        let mut tmpl: Option<Query> = None;
        let entry = deferred_plain_entry_cached(
            p, cat, sub, &outer, sub.kind, can_defer, hash_key, &mut tmpl,
        )?;
        apply_entry(q, sub.target, sub.probe, sub.kind, &entry)?;
    }
    for set in q.sets.iter_mut() {
        set.hash_key = hash_key;
    }
    Ok(())
}

/// WHERE, WHEN and the two result arms share an arena. Only execute
/// subqueries belonging to the expression selected by this firing.
pub fn bind_trigger_expr(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    event: &EventFrame,
    q: &mut Query,
    hash_key: SipKey,
    expr: ExprId,
    tab: TableRef<'_>,
) -> Result<(), Error> {
    trigger_resolve_subqueries(p, cat, owner, event, q, hash_key, Some(expr))?;
    bind_query(q, tab)
}

pub fn trigger_predicate(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    event: &EventFrame,
    q: &Query,
    hash_key: SipKey,
    expr: ExprId,
    row: &RowView<'_>,
) -> Result<bool, Error> {
    let mut tmp = Bytes::new();
    if q.subqueries.is_empty() {
        return Ok(matches!(predicate(q, row, expr, &mut tmp)?, Tri::True));
    }
    let mut bound = q.clone();
    bound.filter = Some(expr);
    bind_trigger_expr(p, cat, owner, event, &mut bound, hash_key, expr, row.table)?;
    Ok(matches!(predicate(&bound, row, expr, &mut tmp)?, Tri::True))
}

pub fn trigger_guard(
    p: &mut Pager,
    cat: &Catalog,
    hash_key: SipKey,
    terms: &BoundTerms,
    owner: &Table,
    event: &EventFrame,
    sql: SqlState,
) -> Result<bool, Error> {
    let values = trigger_values(owner, event, &terms.reads)?;
    let mut q = terms.arena.clone();
    resolve_operands(&mut q, &values)?;
    let tab = TableRef {
        cols: &[],
        root: 0,
        rowid_alias: None,
        without_rowid: false,
        generated: None,
    };
    if !q.subqueries.is_empty() {
        bind_trigger_expr(p, cat, owner, event, &mut q, hash_key, terms.roots[0], tab)?;
    }
    let row = RowView {
        table: tab,
        payload: b"",
        types: &[],
        offsets: &[],
        rowid: 0,
        values: &[],
        aggs: &[],
        sql,
        wins: None,
        missing: false,
    };
    let mut tmp = Bytes::new();
    Ok(matches!(
        predicate(&q, &row, terms.roots[0], &mut tmp)?,
        Tri::True
    ))
}

pub fn trigger_raise(
    p: &mut Pager,
    cat: &Catalog,
    owner: &Table,
    event: &EventFrame,
    step: &TriggerStep,
    values: &[OwnedVal],
    hash_key: SipKey,
) -> Result<TriggerFlow, Error> {
    let Some(spec) = step.action else {
        return Err(Error::Corrupt);
    };
    let mut q = step.arena.clone();
    resolve_operands(&mut q, values)?;
    if !q.sources.is_empty() {
        let mut env = Scope {
            tables: Vec::new(),
            retained: 0,
            statements: 0,
            params: values,
            hash_key,
            pass: ReadPass::Execute(&step.fragments),
            bindings: Vec::new(),
            visible: None,
            view_stack: Vec::new(),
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
        let _ = run_query(
            p,
            &mut q,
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
        if rel.rows.is_empty() {
            return Ok(TriggerFlow::Continue);
        }
        if matches!(spec.kind, RaiseKind::Ignore) {
            return Ok(TriggerFlow::Raise(RaiseAction::Ignore));
        }
        return Ok(raise_message(
            spec.kind,
            std::mem::replace(&mut rel.rows[0].vals[0], OwnedVal::Null),
        ));
    }
    let tab = TableRef {
        cols: &[],
        root: 0,
        rowid_alias: None,
        without_rowid: false,
        generated: None,
    };
    let row = RowView {
        table: tab,
        payload: b"",
        types: &[],
        offsets: &[],
        rowid: 0,
        values: &[],
        aggs: &[],
        sql: live_sql(p),
        wins: None,
        missing: false,
    };
    if let Some(e) = q.filter
        && !trigger_predicate(p, cat, owner, event, &q, hash_key, e, &row)?
    {
        return Ok(TriggerFlow::Continue);
    }
    let mut selected = spec.message;
    let mut raising = true;
    if let Some(guard) = spec.guard
        && !trigger_predicate(p, cat, owner, event, &q, hash_key, guard.condition, &row)?
    {
        // A trigger discards SELECT results, but a chosen ELSE can still fail.
        selected = guard.otherwise;
        raising = false;
    }
    if raising && matches!(spec.kind, RaiseKind::Ignore) {
        return Ok(TriggerFlow::Raise(RaiseAction::Ignore));
    }
    let Some(e) = selected else {
        if raising {
            return Err(Error::Corrupt);
        }
        return Ok(TriggerFlow::Continue);
    };
    if !q.subqueries.is_empty() {
        bind_trigger_expr(p, cat, owner, event, &mut q, hash_key, e, tab)?;
    }
    let mut tmp = Bytes::new();
    let v = eval_expr(&q, &row, e, &mut tmp)?;
    if !raising {
        return Ok(TriggerFlow::Continue);
    }
    Ok(raise_message(spec.kind, owned_of(v, row.buf(&q, &tmp))))
}

pub fn raise_message(kind: RaiseKind, raw: OwnedVal) -> TriggerFlow {
    let value = coerce(raw, Affinity::Text);
    let message = match &value {
        OwnedVal::Text(b) => bytes_to_str(b).unwrap_or_default(),
        OwnedVal::Blob(b) => bytes_to_str(b).unwrap_or_default(),
        _ => Str::new(),
    };
    if matches!(kind, RaiseKind::Rollback) {
        return TriggerFlow::Raise(RaiseAction::Rollback(message));
    }
    if matches!(kind, RaiseKind::Fail) {
        return TriggerFlow::Raise(RaiseAction::Fail(message));
    }
    TriggerFlow::Raise(RaiseAction::Abort(message))
}

pub fn open_command(
    p: &mut Pager,
    cat: &Catalog,
    cache: &TriggerCache,
    owner: &Table,
    event: &EventFrame,
    step: &TriggerStep,
    values: &[OwnedVal],
    facts: &Evidence,
    budget: &mut CallBudget,
) -> Result<TriggerCursor, Error> {
    let floor = p.work.spool_top;
    let mut e = exec_scratch();
    e.hash_key = cache.hash_key;
    let mut rows = spool_new();
    if step.verb == TriggerVerb::Insert || step.verb == TriggerVerb::Select {
        let input = DmlInput::Prepared(values, &step.fragments);
        mu_source(p, cat, &step.arena, step.width, input, &mut e, &mut rows)?;
    } else {
        let Some(dest) = step.target else {
            return Err(Error::Corrupt);
        };
        let mut q = step.arena.clone();
        let dest_t = target_meta(cat, &cache.views, dest)?;
        if !q.subqueries.is_empty() {
            resolve_operands(&mut q, values)?;
            trigger_resolve_subqueries(p, cat, owner, event, &mut q, cache.hash_key, None)?;
            bind_write_resolved(&mut q, dest_t, &None)?;
        } else {
            specialize_write(&mut q, dest_t, values)?;
        }
        match dest {
            ChangeTarget::View(id) => view_targets(
                p,
                cat,
                view_source(&cache.views, id)?,
                &q,
                &mut rows,
                cache.hash_key,
            )?,
            ChangeTarget::Virtual(id) => virtual_targets(p, cat, id, &q, &mut rows)?,
            ChangeTarget::Table(ti) => {
                let mut w = statement_work();
                let _ = mu_select(p, cat, ti, &q, facts, &mut e, &mut w)?;
                rows = w.targets;
            }
        }
    }
    let retained = spool_retained(&rows);
    charge(&mut budget.bytes, retained)?;
    Ok(TriggerCursor {
        rows,
        floor,
        retained,
        sql: live_sql(p),
    })
}

pub fn table_has_expr_default(t: &Table, rules: &Rules) -> bool {
    if !rules.defaults.is_empty() {
        return true;
    }
    for c in t.cols.iter() {
        if dflt_short_unsupported(&c.dflt) {
            return true;
        }
    }
    false
}

pub fn trigger_insert(
    cat: &Catalog,
    dest: ChangeTarget,
    t: &Table,
    sql: SqlState,
    step: &TriggerStep,
    bytes: &[u8],
    target: ObjectRef,
    caller: ObjectRef,
) -> Result<EventFrame, Error> {
    let mut row = WriteRow {
        id: 0,
        vals: trigger_table_defaults(t, state_now_ns(sql))?,
    };
    let mut automatic = !t.without_rowid;
    let has_expr_defaults = matches!(dest, ChangeTarget::Table(ti) if table_has_expr_default(t, &cat.tables[ti.raw as usize]));
    let mut omitted = if has_expr_defaults {
        vec![true; t.cols.len()]
    } else {
        Vec::new()
    };
    let mut vals = Vec::with_capacity(step.width as usize);
    decode_owned(bytes, step.width + 1, &mut vals)?;
    if vals.len() as u64 != step.width {
        return Err(Error::Corrupt);
    }
    vals.reverse();
    let mut data = 0u64;
    for &field in step.targets.iter() {
        let Some(value) = vals.pop().ok_or(NotFound {}).ok() else {
            return Err(Error::Corrupt);
        };
        match field {
            Target::Column(col) => {
                if has_expr_defaults {
                    omitted[col.raw as usize] = false;
                }
            }
            Target::Rowid => {
                if matches!(value, OwnedVal::Null) {
                    continue;
                }
                automatic = false;
            }
        }
        let aff = if matches!(
            step.target,
            Some(ChangeTarget::View(_) | ChangeTarget::Virtual(_))
        ) {
            Affinity::None
        } else {
            assignment_affinity(t, field)
        };
        mu_assign(&mut row, field, value, aff, t.rowid_alias, true, &mut data)?;
    }
    if let ChangeTarget::Table(ti) = dest
        && has_expr_defaults
    {
        let rules = &cat.tables[ti.raw as usize];
        let mut dtmp = Bytes::new();
        for i in 0..t.cols.len() as u64 {
            if t.rowid_alias == Some(i as u32) || !omitted[i as usize] {
                continue;
            }
            if dflt_short_unsupported(&t.cols[i as usize].dflt) {
                row.vals[i as usize] =
                    eval_col_default(t, rules, &[], i, sql, &mut dtmp, &mut data)?;
            }
        }
    }
    if automatic {
        row.id = -1;
        if let Some(ci) = t.rowid_alias {
            row.vals[ci as usize] = OwnedVal::Int(-1);
        }
    }
    if !t.generated_order.is_empty() {
        let mut gtmp = Bytes::new();
        compute_generated_row(t, &mut row, &mut gtmp, sql)?;
    }
    if matches!(step.target, Some(ChangeTarget::View(_))) {
        record_budget(&row.vals, 0, &[])?;
    }
    let mut event = row_event(target, RowChange::Insert(row), Vec::new(), Some(caller));
    event.automatic = automatic;
    Ok(event)
}

pub fn command_row(
    p: &mut Pager,
    cat: &Catalog,
    cache: &TriggerCache,
    step: &TriggerStep,
    values: &[OwnedVal],
    caller: ObjectRef,
    cursor: &mut TriggerCursor,
) -> Result<Option<EventFrame>, Error> {
    if step.verb == TriggerVerb::Select {
        return Ok(None);
    }
    let Some(dest) = step.target else {
        return Err(Error::Corrupt);
    };
    let t = target_meta(cat, &cache.views, dest)?;
    let target = change_object(cat, dest)?;
    if step.verb == TriggerVerb::Insert {
        let mut row_buf = Bytes::new();
        if spool_take(
            &mut p.work,
            &mut cursor.rows,
            &mut row_buf,
            MAX_BUFFERED_RECORD,
        )? {
            return Ok(Some(trigger_insert(
                cat,
                dest,
                t,
                live_sql(p),
                step,
                &row_buf,
                target,
                caller,
            )?));
        }
        return Ok(None);
    }
    let mut e = exec_scratch();
    e.hash_key = cache.hash_key;
    while spool_take(
        &mut p.work,
        &mut cursor.rows,
        &mut e.row,
        MAX_BUFFERED_RECORD,
    )? {
        let old = if let ChangeTarget::Table(ti) = dest {
            let primary = &cat.trees[cat.tables[ti.raw as usize].primary.raw as usize];
            let key = mu_key(primary, &e.row)?;
            if !mu_find(p, primary, key, &mut e.decode)? {
                continue;
            }
            let id = if let Key::Rowid(n) = key { n } else { 0 };
            let defaults = trigger_table_defaults(t, p.sql.now_ns)?;
            mu_decode(primary, t, &defaults, id, &mut e.decode)?
        } else if let ChangeTarget::Virtual(vid) = dest {
            let img = virtual_image(&e.row)?;
            if step.verb == TriggerVerb::Delete {
                img
            } else {
                let Some(full) = virtual_load_row(p, cat, vid, img.id, &mut e.decode)? else {
                    continue;
                };
                full
            }
        } else {
            view_image(t, &e.row)?
        };
        let change = if step.verb == TriggerVerb::Delete {
            RowChange::Delete(old)
        } else {
            let mut q = step.arena.clone();
            specialize_write(&mut q, t, values)?;
            // Virtual-table UPDATE reads the command-start last_insert_rowid() on every row.
            let (rowid_mode, sql) = if matches!(dest, ChangeTarget::Virtual(_)) {
                (RowidMode::StrictInt, cursor.sql)
            } else {
                (RowidMode::Table, live_sql(p))
            };
            let next = assign_terms(
                t,
                &q,
                &step.targets,
                &old,
                true,
                rowid_mode,
                &mut e.result,
                sql,
            )?;
            if matches!(dest, ChangeTarget::View(_)) {
                record_budget(&next.vals, 0, &[])?;
            }
            RowChange::Update(old, next)
        };
        let mut event = row_event(target, change, step.targets.clone(), Some(caller));
        event.mentioned = step.mentioned.clone();
        return Ok(Some(event));
    }
    Ok(None)
}

pub fn finish_trigger_command(
    p: &mut Pager,
    verb: TriggerVerb,
    stack: &mut TriggerStack,
    frame: &mut EventResume,
    work: &mut StatementWork,
) {
    if verb != TriggerVerb::Select && !stack.command_rows.is_empty() {
        let done_rows = stack.command_rows[stack.command_rows.len() - 1];
        if done_rows > 0 {
            record_nested_changes(p, work, done_rows as u64);
        }
        if let Some(live) = p.live_sql {
            let mut st = live;
            st.changes = done_rows;
            p.live_sql = Some(st);
        }
    }
    frame.command += 1;
    if !stack.command_rows.is_empty() {
        let last = stack.command_rows.len() - 1;
        stack.command_rows[last] = 0;
    }
}

pub fn leave_trigger(
    p: &mut Pager,
    stack: &mut TriggerStack,
    frame: &mut EventResume,
) -> Result<(), Error> {
    let id = stack
        .active
        .pop()
        .ok_or(NotFound {})
        .map_err(|_| Error::Corrupt)?;
    let _ = stack
        .command_rows
        .pop()
        .ok_or(NotFound {})
        .map_err(|_| Error::Corrupt)?;
    if frame.firing != Some(id) {
        return Err(Error::Corrupt);
    }
    frame.firing = None;
    frame.single_done = false;
    if let Some(outer) = frame.trigger_outer_sql {
        if let Some(live) = p.live_sql {
            let mut st = live;
            st.changes = outer.changes;
            st.last_insert_rowid = outer.last_insert_rowid;
            p.live_sql = Some(st);
        }
        frame.trigger_outer_sql = None;
    };
    Ok(())
}

/// Peer order is newest-first. With recursion disabled it is the same
/// program on the active path which is suppressed, not all nested calls.
pub fn run_triggers(
    p: &mut Pager,
    cat: &Catalog,
    state: &RuleState,
    facts: &Evidence,
    frame: &mut EventResume,
    at: FireAt,
    stack: &mut TriggerStack,
    work: &mut StatementWork,
) -> Result<TriggerStepFlow, Error> {
    if frame.event.silent {
        return Ok(TriggerStepFlow::Complete);
    }
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let ntrig = objects.triggers.len() as u64;
    if ntrig == 0 {
        return Ok(TriggerStepFlow::Complete);
    }
    if frame.firing.is_none() {
        let any = 'find_3: {
            for probe in frame.peer..ntrig {
                let rule = &objects.triggers[(ntrig - (probe + 1)) as usize];
                if rule.timing == at
                    && fires_for(
                        rule,
                        frame.event.target,
                        frame.event.verb,
                        &frame.event.mentioned,
                    )
                {
                    frame.peer = probe;
                    break 'find_3 true;
                }
            }
            false
        };
        if !any {
            frame.peer = ntrig;
            return Ok(TriggerStepFlow::Complete);
        }
    }
    let dest = event_target(cat, frame.event.target)?;
    let owner = target_meta(cat, &state.cache.views, dest)?;
    loop {
        if frame.firing.is_none() {
            if frame.peer >= ntrig {
                return Ok(TriggerStepFlow::Complete);
            }
            frame.peer += 1;
            let rule = &objects.triggers[(ntrig - frame.peer) as usize];
            if rule.timing != at
                || !fires_for(
                    rule,
                    frame.event.target,
                    frame.event.verb,
                    &frame.event.mentioned,
                )
            {
                continue;
            }
            // A matching BEFORE program consumes the typed NEW image.
            // Check it even before WHEN or recursion suppression. The
            // eventual write still checks again after callbacks/defaults.
            if at == FireAt::Before
                && let Some(row) = &frame.event.new
            {
                let ChangeTarget::Table(t) = dest else {
                    return Err(Error::Corrupt);
                };
                strict_row(p, &cat.tables[t.raw as usize], row)?;
            }
            if !state.recursive {
                let active = 'find_4: {
                    for &other in stack.active.iter() {
                        if other == rule.line {
                            break 'find_4 true;
                        }
                    }
                    false
                };
                if active {
                    continue;
                }
            }
            if stack.budget.frames > 1000 {
                return Err(Error::Sql(0));
            }
            let unit = trigger_unit(&state.cache, rule.line)?;
            if let Some(guard) = &unit.condition
                && !{
                    let sql = live_sql(p);
                    trigger_guard(
                        p,
                        cat,
                        state.cache.hash_key,
                        guard,
                        owner,
                        &frame.event,
                        sql,
                    )
                }?
            {
                continue;
            }
            frame.trigger_outer_sql = Some(live_sql(p));
            stack.active.push(rule.line);
            stack.command_rows.push(0);
            frame.firing = Some(rule.line);
            frame.command = 0;
            frame.single_done = false;
            frame.called = true;
        }
        let Some(id) = frame.firing else {
            return Err(Error::Corrupt);
        };
        let unit = trigger_unit(&state.cache, id)?;
        if frame.command as u64 >= unit.steps.len() as u64 {
            leave_trigger(p, stack, frame)?;
            continue;
        }
        let step = &unit.steps[frame.command as usize];
        if frame.single_done {
            frame.single_done = false;
            finish_trigger_command(p, step.verb, stack, frame, work);
            continue;
        }
        if frame.cursor.is_none()
            && step.verb == TriggerVerb::Insert
            && p.fast_paths
            && !matches!(p.lease.guard, Guard::Absent | Guard::Watch)
        {
            let effective_mode = trigger_mode(frame.mode, step.mode);
            if let Some(event) = try_direct_trigger_insert(
                p,
                cat,
                owner,
                &frame.event,
                step,
                id,
                effective_mode,
                stack.budget.bytes,
            )? {
                frame.single_done = true;
                return Ok(TriggerStepFlow::Submit(event, effective_mode));
            }
        }
        let need_values = frame.cursor.is_none() || step.verb == TriggerVerb::Update;
        let values = if need_values {
            trigger_values(owner, &frame.event, &step.reads)?
        } else {
            Vec::new()
        };
        if step.verb == TriggerVerb::Raise {
            let result = trigger_raise(
                p,
                cat,
                owner,
                &frame.event,
                step,
                &values,
                state.cache.hash_key,
            )?;
            if let TriggerFlow::Raise(action) = result {
                if !matches!(action, RaiseAction::Ignore) {
                    p.err_ext = EXT_CONSTRAINT_TRIGGER;
                }
                leave_trigger(p, stack, frame)?;
                return Ok(TriggerStepFlow::Raise(action));
            }
            frame.command += 1;
            if !stack.command_rows.is_empty() {
                let last = stack.command_rows.len() - 1;
                stack.command_rows[last] = 0;
            }
            continue;
        }
        let current = frame.cursor.take();
        let mut cursor = match current {
            Some(existing) => existing,
            None => open_command(
                p,
                cat,
                &state.cache,
                owner,
                &frame.event,
                step,
                &values,
                facts,
                &mut stack.budget,
            )?,
        };
        let child = command_row(p, cat, &state.cache, step, &values, id, &mut cursor)?;
        if let Some(event) = child {
            frame.cursor = Some(cursor);
            let policy = if matches!(step.target, Some(ChangeTarget::Virtual(_))) {
                step.mode
            } else {
                trigger_mode(frame.mode, step.mode)
            };
            return Ok(TriggerStepFlow::Submit(event, policy));
        }
        if cursor.floor > p.work.spool_top {
            return Err(Error::Corrupt);
        }
        rewind_spool(&mut p.work, cursor.floor);
        stack.budget.bytes -= cursor.retained;
        finish_trigger_command(p, step.verb, stack, frame, work);
    }
}
