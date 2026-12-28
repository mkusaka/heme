use crate::*;

pub fn mutation_event(cat: &Catalog, m: &Mutation, change: RowChange) -> Result<EventFrame, Error> {
    // A suspended callback owns the assignments and spellings. Never
    // retain a slice of a cached statement in a row-program frame.
    let mut event = row_event(
        change_object(cat, m.target)?,
        change,
        m.targets.clone(),
        None,
    );
    event.mentioned = m.mentioned.clone();
    Ok(event)
}

pub fn mu_modify(
    p: &mut Pager,
    cat: &Catalog,
    m: &Mutation,
    e: &mut ExecScratch,
    facts: &mut Evidence,
    state: &mut RuleState,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    if let ChangeTarget::View(id) = m.target {
        return modify_view(p, cat, id, m, e, facts, state, work, tmp, header, out);
    }
    if let ChangeTarget::Virtual(id) = m.target {
        return modify_virtual(p, cat, id, m, e, facts, state, work, tmp, header, out);
    }
    let ChangeTarget::Table(table) = m.target else {
        return Err(Error::Corrupt);
    };
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let t = &cat.schema.tables[table.raw as usize];
    let events = m.policy == Some(ConflictPolicy::Replace)
        || statement_policy(m.policy)
        || needs_events(cat, state, table);
    let deleting = m.targets.is_empty();
    let indexes = if deleting {
        IndexSet::All
    } else {
        IndexSet::Selected(&m.indexes)
    };
    let deferred = m.deferred;
    let mut cache = if deferred {
        if !m.validated || m.correlated.len() != m.query.subqueries.len() {
            let flags = validate_deferred_query(p, cat, t, &m.alias, &m.query)?;
            init_sub_cache(&flags)
        } else {
            init_sub_cache(&m.correlated)
        }
    } else {
        Vec::new()
    };
    let in_filter = if deferred {
        filter_mask(&m.query)
    } else {
        Vec::new()
    };
    let point = if deferred {
        None
    } else {
        mu_point(m, t, &e.values)
    };
    if deferred {
        collect_deferred_targets(
            p, cat, table, &m.alias, &m.query, facts, tmp, &mut cache, &in_filter, e, work,
        )?;
    } else if point.is_none() {
        if cat.epoch != p.schema_epoch {
            return Err(Error::Corrupt);
        }
        if e.values.is_empty() {
            let _ = mu_select_for_modify(p, cat, table, &m.query, facts, e, work, tmp)?;
        } else {
            let Some(expr) = m.query.filter else {
                return Err(Error::Corrupt);
            };
            let holes = [Hole {
                param: ParamId { raw: 0 },
                expr,
                kind: HoleKind::Int,
            }];
            let q = bound_query(&m.query, &holes, &e.values)?;
            let _ = mu_select_for_modify(p, cat, table, &q, facts, e, work, tmp)?;
        }
    }
    loop {
        let old = if let Some(id) = point {
            let Some(data) = tr_rowid_path(p, primary, id, &mut tmp.path)? else {
                return Ok(());
            };
            load_payload(p, VisibilityAt::Current, data, &mut e.decode.bytes)?;
            let defaults = ss_defaults_at(t, p.sql.now_ns)?;
            mu_decode(primary, t, &defaults, id, &mut e.decode)?
        } else {
            if !spool_next(&mut p.work, &mut work.targets, &mut e.row)? {
                break;
            }
            let key = mu_key(primary, &e.row)?;
            if state.callbacks {
                // A preceding action may have deleted a later frozen target.
                if !mu_find(p, primary, key, &mut e.decode)? {
                    continue;
                }
                let id = if let Key::Rowid(n) = key { n } else { 0 };
                let defaults = ss_defaults_at(t, p.sql.now_ns)?;
                mu_decode(primary, t, &defaults, id, &mut e.decode)?
            } else {
                mu_load(p, primary, t, key, &mut e.decode)?
            }
        };
        let q = if deferred && !deleting {
            resolve_dml_subset_with_key(
                p, cat, t, &m.alias, &m.query, &old, &mut cache, false, &in_filter, e.hash_key,
            )?
        } else {
            empty_query()
        };
        let change = if deleting {
            RowChange::Delete(old)
        } else {
            let next = if deferred {
                mu_update_q(
                    t,
                    &q,
                    &m.targets,
                    &old,
                    p.stepped,
                    &mut e.result,
                    live_sql(p),
                )?
            } else {
                mu_update(t, m, &old, p.stepped, &mut e.result, live_sql(p))?
            };
            let defer_replace_budget = events && m.policy == Some(ConflictPolicy::Replace);
            if !defer_replace_budget && matches!(out.destination, Destination::Typed) {
                write_budget(cat, &cat.tables[table.raw as usize], &next, indexes)?;
            }
            RowChange::Update(old, next)
        };
        if events {
            let event = mutation_event(cat, m, change)?;
            run_event(
                p,
                cat,
                facts,
                state,
                work,
                tmp,
                event,
                m.policy,
                &None,
                &[],
                &m.returning,
                header,
                out,
            )?;
        } else {
            mu_submit(
                p,
                cat,
                table,
                indexes,
                row_policy(m.policy),
                &m.returning,
                change,
                facts,
                work,
                tmp,
                header,
                out,
            )?;
        }
        if point.is_some() {
            break;
        }
    }
    Ok(())
}

pub fn mu_next_id(
    p: &mut Pager,
    primary: &TreeSpec,
    name: &str,
    d: &mut Decode,
) -> Result<i64, Error> {
    let last = if p.fast_paths {
        let Some(k) = tr_max_rowid(p, primary)? else {
            return Ok(1);
        };
        k
    } else {
        let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Desc);
        let Some(pos) = first(p, primary, &mut c)? else {
            return Ok(1);
        };
        place_rowid(p, primary, &c, pos)?
    };
    if last != i64::MAX {
        return Ok(last + 1);
    }
    let (pid, nonce) = if matches!(p.lease.scope, LeaseScope::PrivateVolume) {
        (0, 0)
    } else {
        fs::temp_seed(name)
    };
    let mut rng = Rng {
        state: nonce ^ pid as u64 ^ p.mutation.raw,
    };
    for _ in 0u64..100 {
        let id = (rng.next() >> 2) as i64 + 1;
        if !mu_find(p, primary, Key::Rowid(id), d)? {
            return Ok(id);
        }
    }
    Err(Error::ResourceLimit)
}

pub fn mu_source(
    p: &mut Pager,
    cat: &Catalog,
    query: &Query,
    arity: u64,
    input: DmlInput<'_>,
    e: &mut ExecScratch,
    rows: &mut Spool,
) -> Result<(), Error> {
    // Freeze the input before editing, including a self-insert. Prepared
    // physical scans feed the spool one row at a time, not via a RowSet.
    let mut source = relation();
    let mut sink = Output::memory();
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &e.values,
        hash_key: e.hash_key,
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
    // hand: clone until the SELECT runner separates binding from execution.
    let mut q = query.clone();
    if let DmlInput::Prepared(values, fragments) = input {
        resolve_operands(&mut q, values)?;
        env.params = values;
        env.pass = ReadPass::Execute(fragments);
    }
    let mode = Run {
        destination: Destination::Typed,
        pull: matches!(input, DmlInput::Prepared(..)),
        header: false,
        exists_only: false,
        trusted_indexes: false,
        depth: 0,
        key_proj: KeyProj::None,
        pushed: PushedRef::Absent,
    };
    let _ = run_query(
        p,
        &mut q,
        &cat.schema,
        &mut env,
        mode,
        &mut source,
        &mut sink,
    )?;
    if source.cols.len() as u64 != arity {
        return Err(Error::Usage);
    }
    if matches!(input, DmlInput::Prepared(..)) {
        let mut read = read_cursor(p, &cat.schema, q, source)?;
        let mut vals: Vec<OwnedVal> = Vec::new();
        while matches!(
            resume_cursor(p, &cat.schema, &mut read, &mut vals)?,
            StepResult::Row
        ) {
            if vals.len() as u64 != arity {
                return Err(Error::Corrupt);
            }
            buffer_record(&vals, &mut e.row)?;
            spool_row(&mut p.work, rows, &e.row)?;
            vals.clear();
        }
        return Ok(());
    }
    for r in source.rows.iter() {
        put_record(&r.vals, 0, &[], &mut e.row)?;
        spool_row(&mut p.work, rows, &e.row)?;
    }
    Ok(())
}

pub fn mu_values(
    b: &[u8],
    next: &mut Token,
    targets: &[Target],
    row: &mut WriteRow,
    vals: &mut Vec<OwnedVal>,
    sql: SqlState,
) -> Result<(), Error> {
    if !tok_punct(b, *next, b'(') {
        return Err(Error::Sql(next.off));
    }
    for j in 0..targets.len() as u64 {
        if j > 0 && !tok_punct(b, *next, b',') {
            return Err(Error::Sql(next.off));
        }
        let start = lex_at(b, tok_after(*next));
        *next = lex_at(b, tok_after(start));
        vals.push(insert_value(b, start, next, targets[j as usize], row, sql)?);
    }
    if !tok_punct(b, *next, b')') {
        return Err(Error::Sql(next.off));
    }
    *next = lex_at(b, tok_after(*next));
    if next.kind != TK_END {
        if !tok_punct(b, *next, b',') {
            return Err(Error::Sql(next.off));
        }
        *next = lex_at(b, tok_after(*next));
        if next.kind == TK_END {
            return Err(Error::Sql(next.off));
        }
    };
    Ok(())
}

/// One tuple from a script, a prepared list, or a detached SELECT. Views
/// and tables share decoding, but only stored INSERT rows take affinity.
pub fn insert_fields(
    p: &mut Pager,
    plan: &InsertProgram,
    src: DmlInput<'_>,
    input: &[u8],
    next: &mut Token,
    at: &mut u64,
    e: &mut ExecScratch,
    rows: &mut Spool,
    row: &mut WriteRow,
    vals: &mut Vec<OwnedVal>,
) -> Result<bool, Error> {
    let arity = plan.targets.len() as u64;
    vals.clear();
    match plan.input {
        InsertSource::Defaults => {}
        InsertSource::Values => {
            if let DmlInput::Prepared(values, _) = src {
                bind_tuple(
                    &plan.tuples,
                    values,
                    *at,
                    arity,
                    &mut e.result,
                    vals,
                    live_sql(p),
                )?;
                *at += arity;
            } else {
                mu_values(input, next, &plan.targets, row, vals, live_sql(p))?;
            }
        }
        InsertSource::Select(_) => {
            let cap = if p.stepped || matches!(plan.target, ChangeTarget::View(_)) {
                MAX_BUFFERED_RECORD
            } else {
                MAX_FILE_LEN
            };
            if !spool_take(&mut p.work, rows, &mut e.row, cap)? {
                return Ok(false);
            }
            decode_owned(&e.row, arity + 1, vals)?;
            if vals.len() as u64 != arity {
                return Err(Error::Corrupt);
            }
        }
    }
    Ok(true)
}

/// True when an `ON CONFLICT ... DO UPDATE` arm can fire an `UPDATE` trigger or touch a child
/// foreign-key column or referenced parent key (including via generated columns).
pub fn upsert_update_needs_journal(
    cat: &Catalog,
    table: TableId,
    target: ObjectRef,
    objects: &SqlObjects,
    arm: &UpsertArm,
) -> bool {
    let UpsertEffect::Assign(cols, _, _) = &arm.effect else {
        return false;
    };
    let t = &cat.schema.tables[table.raw as usize];
    let mentioned = &arm.mentioned;
    for rule in objects.triggers.iter() {
        if fires_for(rule, target, RowVerb::Update, mentioned) {
            return true;
        }
    }
    let assigned = cols;
    for rule in objects.references.iter() {
        if rule.owner == table && assigned_reference(t, assigned, rule) {
            return true;
        }
        if let Some(key) = &rule.resolved
            && key.table == table
            && assigned_parent(t, assigned, rule)
        {
            return true;
        }
    }
    false
}

/// True when a conflict on `tree` can execute a journaled action under `plan`: the first matching
/// UPSERT arm (or catch-all) wins over `plan.policy`; DDL accepts only `ON CONFLICT ABORT`.
pub fn unique_tree_needs_journal(
    cat: &Catalog,
    table: TableId,
    target: ObjectRef,
    objects: &SqlObjects,
    tree: TreeId,
    plan: &InsertProgram,
) -> bool {
    if let Some(up) = &plan.upsert {
        for arm in up.arms.iter() {
            if arm.unique == Some(tree) || arm.unique.is_none() {
                return upsert_update_needs_journal(cat, table, target, objects, arm);
            }
        }
    }
    plan.policy == Some(ConflictPolicy::Replace)
}

/// True when SQLite 3.55 compiles a single-row `INSERT` without a statement journal and checks
/// immediate child foreign keys before `OP_Insert`, leaving `last_insert_rowid()` unchanged on
/// immediate FK failure. Multi-row `VALUES`, `INSERT ... SELECT`, `RETURNING`, any `INSERT`
/// trigger on the target table (even with `WHEN 0`), and any active unique constraint (the rowid
/// tree when explicitly targeted in `plan.targets`, plus every unique secondary index including
/// partial ones) whose winning conflict handler is `OR REPLACE` or a `DO UPDATE` touching an
/// `UPDATE` trigger, child FK column, or referenced parent key run `OP_Insert` first instead.
pub fn insert_checks_fk_eagerly(cat: &Catalog, plan: &InsertProgram) -> Result<bool, Error> {
    if !matches!(plan.input, InsertSource::Defaults | InsertSource::Values)
        || plan.returning.is_some()
    {
        return Ok(false);
    }
    let ChangeTarget::Table(table) = plan.target else {
        return Ok(false);
    };
    let Some(objects) = &cat.objects else {
        return Ok(false);
    };
    let target = table_object(cat, table)?;
    for rule in objects.triggers.iter() {
        if fires_for(rule, target, RowVerb::Insert, &[]) {
            return Ok(false);
        }
    }
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let has_rowid_target = !t.without_rowid
        && 'find_1: {
            for &col in plan.targets.iter() {
                if matches!(col, Target::Rowid) {
                    break 'find_1 true;
                }
            }
            false
        };
    if has_rowid_target
        && unique_tree_needs_journal(cat, table, target, objects, rules.primary, plan)
    {
        return Ok(false);
    }
    for &sid in rules.secondaries.iter() {
        if matches!(cat.trees[sid.raw as usize].unique, UniquePrefix::Terms(_))
            && unique_tree_needs_journal(cat, table, target, objects, sid, plan)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn mu_insert(
    p: &mut Pager,
    cat: &Catalog,
    plan: &InsertProgram,
    sql: &[u8],
    src: DmlInput<'_>,
    returning: &Option<Query>,
    e: &mut ExecScratch,
    facts: &mut Evidence,
    state: &mut RuleState,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    header: bool,
    out: &mut Output,
) -> Result<bool, Error> {
    if let ChangeTarget::View(id) = plan.target {
        insert_view(
            p, cat, id, plan, sql, src, returning, e, facts, state, work, tmp, header, out,
        )?;
        return Ok(false);
    }
    if let ChangeTarget::Virtual(id) = plan.target {
        insert_virtual(
            p, cat, id, plan, sql, src, returning, e, facts, state, work, tmp, header, out,
        )?;
        return Ok(false);
    }
    let ChangeTarget::Table(table) = plan.target else {
        return Err(Error::Corrupt);
    };
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut omitted = vec![true; t.cols.len()];
    for &target in plan.targets.iter() {
        if let Target::Column(col) = target {
            omitted[col.raw as usize] = false;
        }
    }
    let arity = plan.targets.len() as u64;
    let mut input: &[u8] = b"";
    let mut next = Token {
        kind: TK_END,
        off: 0,
        len: 0,
    };
    let mut at = 0u64;
    if matches!(plan.input, InsertSource::Values) && matches!(src, DmlInput::Script) {
        if plan.suffix_bytes > sql.len() as u64 {
            return Err(Error::Corrupt);
        }
        let b = sql;
        input = &b[..(sql.len() as u64 - plan.suffix_bytes) as usize];
        next = lex_at(input, tok_after(ss_source(input)));
    }
    if let InsertSource::Select(q) = &plan.input {
        mu_source(p, cat, q, arity, src, e, &mut work.targets)?;
    }
    let primary = &cat.trees[rules.primary.raw as usize];
    let autoinc = t.autoincrement.is_some();
    let events = statement_policy(plan.policy) || needs_events(cat, state, table);
    let simple = matches!(plan.input, InsertSource::Values)
        && plan.upsert.is_none()
        && returning.is_none()
        && rules.secondaries.is_empty()
        && matches!(primary.kind, TreeKind::Rowids(_))
        && !events
        && !autoinc;
    let mut can_defer_upsert_id = false;
    if !t.without_rowid
        && !events
        && !autoinc
        && t.rowid_alias.is_none()
        && t.generated.is_empty()
        && rules.checks.is_empty()
        && let Some(up) = &plan.upsert
        && !up.reads_proposed_rowid
    {
        let any_partial = 'find_2: {
            for &tree in rules.secondaries.iter() {
                if cat.trees[tree.raw as usize].partial.is_some() {
                    break 'find_2 true;
                }
            }
            false
        };
        can_defer_upsert_id = !any_partial;
    }
    let mut edge: Option<RightEdge> = None;
    let mut image = Bytes::new();
    let mut gtmp = Bytes::new();
    let result: Result<_, Error> = (|| {
        let mut seq: SeqCache = SeqCache::Unknown;
        let mut vals: Vec<OwnedVal> = Vec::new();
        let mut row = WriteRow {
            id: 0,
            vals: vec![OwnedVal::Null; t.cols.len()],
        };
        let mut rows_seen: u64 = 0;
        loop {
            if !insert_fields(
                p,
                plan,
                src,
                input,
                &mut next,
                &mut at,
                e,
                &mut work.targets,
                &mut row,
                &mut vals,
            )? {
                break;
            }
            rows_seen += 1;
            let last_tuple = if matches!(src, DmlInput::Prepared(..)) {
                at == plan.tuples.fields.len() as u64
            } else {
                next.kind == TK_END
            };
            if simple && edge.is_none() && (!last_tuple || work.affected != 0) {
                edge = Some(tr_right(p, primary, &mut image, tmp)?);
            }
            let mut hidden: OwnedVal = OwnedVal::Null;
            let mut row_bytes: u64 = 0;
            vals.reverse();
            for &target in plan.targets.iter() {
                let Some(value) = vals.pop().ok_or(NotFound {}).ok() else {
                    return Err(Error::Corrupt);
                };
                match target {
                    Target::Column(col) => {
                        let stored = coerce(value, t.cols[col.raw as usize].affinity);
                        if !rules.defaults.is_empty() {
                            charge_buffered(&mut row_bytes, &stored)?;
                        }
                        row.vals[col.raw as usize] = stored;
                    }
                    Target::Rowid => {
                        hidden = coerce_rowid(value);
                    }
                }
            }
            let automatic = !t.without_rowid && matches!(hidden, OwnedVal::Null);
            let defer_id = automatic && can_defer_upsert_id && p.fast_paths;
            if !t.without_rowid {
                row.id = match &hidden {
                    OwnedVal::Int(id) => *id,
                    OwnedVal::Null => {
                        if events {
                            -1
                        } else if defer_id {
                            0
                        } else if autoinc && plan.upsert.is_none() {
                            autoinc_next_cached(p, cat, &t.name, primary, &mut seq)?
                        } else if autoinc {
                            autoinc_next_id(p, cat, &t.name, primary)?
                        } else if let Some(tail) = edge
                            && let Some(last) = tail.last
                            && last != i64::MAX
                        {
                            last + 1
                        } else {
                            if let Some(full) = edge
                                && full.last == Some(i64::MAX)
                            {
                                tr_flush_right(p, full, &image)?;
                                mu_advance(facts, cat.epoch, full.revision, p.mutation);
                                edge = None;
                            }
                            mu_next_id(p, primary, &t.name, &mut e.decode)?
                        }
                    }
                    _ => return Err(Error::Mismatch),
                };
                if let Some(ci) = t.rowid_alias {
                    row.vals[ci as usize] = OwnedVal::Int(row.id);
                }
            }
            for i in 0..row.vals.len() as u64 {
                if t.rowid_alias == Some(i as u32) {
                    continue;
                }
                if omitted[i as usize]
                    || (!events
                        && plan.policy == Some(ConflictPolicy::Replace)
                        && rules.required[i as usize]
                        && matches!(row.vals[i as usize], OwnedVal::Null))
                {
                    // An omitted value must outlive the statement's defaults.
                    row.vals[i as usize] = eval_col_default(
                        t,
                        rules,
                        &defaults,
                        i,
                        live_sql(p),
                        &mut gtmp,
                        &mut row_bytes,
                    )?;
                }
            }
            compute_generated_row(t, &mut row, &mut gtmp, live_sql(p))?;
            if autoinc && !events {
                let seq_rev = p.mutation;
                if plan.upsert.is_none() {
                    seq_advance_cached(p, cat, &t.name, row.id, &mut seq)?;
                } else {
                    seq_advance(p, cat, &t.name, row.id)?;
                }
                mu_advance_seq(facts, cat, seq_rev, p.mutation);
            }
            let defer_replace_budget = events && plan.policy == Some(ConflictPolicy::Replace);
            if !defer_replace_budget
                && (matches!(src, DmlInput::Prepared(..)) || !rules.defaults.is_empty())
            {
                write_budget(cat, rules, &row, IndexSet::All)?;
            }
            // With no secondary trees, a key beyond the current maximum
            // proves every uniqueness obligation. Keep constraints and deltas
            // identical; any disorder or overflow goes through ordinary DML.
            if let Some(tail) = edge
                && !matches!(tail.last, Some(last) if row.id <= last)
                && {
                    let sql = live_sql(p);
                    mu_accepts(p, t, rules, &row, sql)
                }? == 0
            {
                encode_record_into(&row, &primary.slots, &mut work.val_buf)?;
                let payload = &work.val_buf.bytes;
                if (payload.len() as u64) <= p.pool.geometry.usable - 35 {
                    edge = tr_append(p, primary, tail, row.id, payload, &mut image, tmp)?;
                    mu_account(facts, table, &row, true);
                    work.affected += 1;
                    work.last_rowid = row.id;
                    work.has_insert = true;
                    note_live_last(p, t, row.id);
                    if edge.is_none() {
                        mu_advance(facts, cat.epoch, tail.revision, p.mutation);
                    }
                    if last_tuple {
                        break;
                    }
                    continue;
                }
            }
            if let Some(done) = edge {
                tr_flush_right(p, done, &image)?;
                mu_advance(facts, cat.epoch, done.revision, p.mutation);
                edge = None;
            }
            if events {
                let mut event = row_event(
                    table_object(cat, table)?,
                    RowChange::Insert(row),
                    Vec::new(),
                    None,
                );
                event.automatic = automatic;
                let bindings = match src {
                    DmlInput::Script => &[],
                    DmlInput::Prepared(values, _) => values,
                };
                run_event(
                    p,
                    cat,
                    facts,
                    state,
                    work,
                    tmp,
                    event,
                    plan.policy,
                    &plan.upsert,
                    bindings,
                    returning,
                    header,
                    out,
                )?;
            } else if let Some(arms) = &plan.upsert {
                let assign = if defer_id {
                    RowidAssign::Deferred
                } else {
                    RowidAssign::Eager
                };
                mu_upsert(
                    p,
                    cat,
                    table,
                    arms,
                    row_policy(plan.policy),
                    returning,
                    row,
                    assign,
                    src,
                    facts,
                    work,
                    tmp,
                    header,
                    out,
                )?;
            } else {
                mu_submit(
                    p,
                    cat,
                    table,
                    IndexSet::All,
                    row_policy(plan.policy),
                    returning,
                    RowChange::Insert(row),
                    facts,
                    work,
                    tmp,
                    header,
                    out,
                )?;
            }
            if matches!(plan.input, InsertSource::Defaults)
                || (matches!(plan.input, InsertSource::Values) && last_tuple)
            {
                break;
            }
            row = WriteRow {
                id: 0,
                vals: vec![OwnedVal::Null; t.cols.len()],
            };
        }
        if let Some(done) = edge {
            tr_flush_right(p, done, &image)?;
            mu_advance(facts, cat.epoch, done.revision, p.mutation);
        }
        Ok(rows_seen == 1)
    })();
    if result.is_err() && edge.is_some() {
        facts.current = ClassWork::Unavailable;
    }
    result
}

/// Precomputed layout for `fast_append_ints`: a 1..=8-column non-STRICT table
/// whose columns are all bound by parameter slots `< 256` (no literals) with
/// non-`TEXT`/`REAL` affinities. Validity is owned by the enclosing prepared
/// plan's `Statement.plan.stamp` (`schema_stamp`), which every production
/// `fast_dml` caller checks before entry and `ss_restamp` preserves across
/// schema-preserving commits.
#[derive(Clone, Copy, Debug)]
pub struct IntShape {
    pub slot_of_col: [u8; 8],
    pub primary: TreeId,
    pub ncols: u8,
    pub null_alias_mask: u8,
    pub rowid_mask: u8,
    pub alias_col: Option<u8>,
}

/// A prepared single-row INSERT whose checks all run before the first byte
/// changes: a rowid table with no secondary tree, CHECK, generated column,
/// AUTOINCREMENT or clock default, and a tuple of slots and literals only.
#[derive(Debug)]
pub struct FastInsert {
    pub table: TableId,
    pub defaults: Vec<OwnedVal>,
    pub int_shape: Option<IntShape>,
}

/// The right edge the last fast row installed. Every write, fold, rollback
/// and commit ticks the pager's mutation and a refresh mints a new snapshot,
/// so a match on both proves the image is still the live leaf.
#[derive(Clone, Copy, Debug)]
pub struct EdgeMark {
    pub table: TableId,
    pub epoch: Epoch,
    pub snapshot: Epoch,
    pub levels: u64,
    pub edge: RightEdge,
}

/// Foreign-key mode recorded by `ReadyTableMemo` (`.Empty` means unpopulated).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadyFkMode {
    Empty,
    Off,
    On,
}

/// Single-slot cache of a positive `fd_table_ready(cat, rules, table, .Rowid)`
/// check, keyed by the monotonic `Pager.schema_epoch`, `TableId`, and
/// `RuleState.foreign_keys`.
#[derive(Clone, Copy, Debug)]
pub struct ReadyTableMemo {
    pub epoch: Epoch,
    pub table: TableId,
    pub fk_mode: ReadyFkMode,
}

/// Session-owned buffers for fast INSERT, UPDATE and DELETE rows, reused across steps.
#[derive(Debug)]
pub struct InsertScratch {
    pub image: Bytes,
    pub row: WriteRow,
    pub record: Encoded,
    pub mark: Option<EdgeMark>,
    pub cells: Vec<FastCell>,
    pub ready: ReadyTableMemo,
}

pub fn insert_scratch() -> InsertScratch {
    InsertScratch {
        image: Bytes::new(),
        row: WriteRow {
            id: 0,
            vals: Vec::new(),
        },
        record: encoded_new(),
        mark: None,
        cells: Vec::new(),
        ready: ReadyTableMemo {
            epoch: Epoch { raw: 0 },
            table: TableId { raw: 0 },
            fk_mode: ReadyFkMode::Empty,
        },
    }
}

#[inline]
pub fn fast_table(cat: &Catalog, table: TableId, width: u64) -> bool {
    if table.raw as u64 >= cat.tables.len() as u64 {
        return false;
    }
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    !t.without_rowid
        && t.autoincrement.is_none()
        && t.generated.is_empty()
        && t.cols.len() as u64 == width
        && rules.secondaries.is_empty()
        && rules.checks.is_empty()
        && matches!(
            cat.trees[rules.primary.raw as usize].kind,
            TreeKind::Rowids(_)
        )
}

/// Decide once per prepared plan. `Statement.plan.stamp` (`schema_stamp`) owns
/// validity for the returned plan (including `int_shape`); `fast_append_general`
/// also repeats `fast_table` before coercion.
pub fn fast_insert_plan(cat: &Catalog, prog: &Program) -> Option<FastInsert> {
    let ProgramBody::Insert(ins) = &prog.body else {
        return None;
    };
    let ChangeTarget::Table(table) = ins.target else {
        return None;
    };
    if !matches!(ins.input, InsertSource::Values) || ins.upsert.is_some() || ins.returning.is_some()
    {
        return None;
    }
    if !(ins.policy.is_none()
        || ins.policy == Some(ConflictPolicy::Abort)
        || ins.policy == Some(ConflictPolicy::Ignore))
    {
        return None;
    }
    if ins.targets.is_empty() || ins.tuples.fields.len() != ins.targets.len() {
        return None;
    }
    for field in ins.tuples.fields.iter() {
        if matches!(field, ValueField::Scalar(_)) {
            return None;
        }
    }
    if table.raw as u64 >= cat.tables.len() as u64 {
        return None;
    }
    let t = &cat.schema.tables[table.raw as usize];
    if !fast_table(cat, table, t.cols.len() as u64) {
        return None;
    }
    for c in t.cols.iter() {
        if dflt_is_dynamic(&c.dflt) {
            return None;
        }
    }
    let Ok(defaults) = ss_defaults_at(t, 0) else {
        return None;
    };
    let int_shape = fast_insert_int_shape(cat, table, ins);
    Some(FastInsert {
        table,
        defaults,
        int_shape,
    })
}

pub fn fast_int_slot_masks(slots: &[Field], ncols: u64) -> Option<(u8, u8)> {
    if slots.is_empty() {
        return Some((0, 0));
    }
    if slots.len() as u64 != ncols {
        return None;
    }
    let mut null_alias_mask = 0u8;
    let mut rowid_mask = 0u8;
    for i in 0..ncols {
        match slots[i as usize] {
            Field::Column(col) => {
                if col.raw as u64 != i {
                    return None;
                }
            }
            Field::NullAlias => {
                null_alias_mask |= 1 << i as u8;
            }
            Field::Rowid => {
                rowid_mask |= 1 << i as u8;
            }
        }
    }
    Some((null_alias_mask, rowid_mask))
}

pub fn fast_insert_int_shape(
    cat: &Catalog,
    table: TableId,
    ins: &InsertProgram,
) -> Option<IntShape> {
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let ncols = t.cols.len() as u64;
    if ncols == 0
        || ncols > 8
        || !rules.strict.is_empty()
        || ins.targets.len() as u64 != ncols
        || ins.tuples.fields.len() as u64 != ncols
    {
        return None;
    }
    let Some((null_alias_mask, rowid_mask)) =
        fast_int_slot_masks(&cat.trees[rules.primary.raw as usize].slots, ncols)
    else {
        return None;
    };
    let mut slot_of_col = [0u8; 8];
    let mut seen_mask = 0u8;
    let mut has_hidden = false;
    let alias_col = match t.rowid_alias {
        Some(ci) if (ci as u64) < ncols => Some(ci as u8),
        _ => None,
    };
    for j in 0..ncols {
        let ValueField::Slot(sid) = &ins.tuples.fields[j as usize] else {
            return None;
        };
        if sid.raw >= 256 {
            return None;
        }
        match ins.targets[j as usize] {
            Target::Column(col) => {
                let ci = col.raw as u64;
                if ci >= ncols
                    || matches!(
                        t.cols[ci as usize].affinity,
                        Affinity::Text | Affinity::Real
                    )
                {
                    return None;
                }
                seen_mask |= 1 << ci as u8;
                slot_of_col[ci as usize] = sid.raw as u8;
            }
            Target::Rowid => {
                let Some(ac) = alias_col else {
                    return None;
                };
                has_hidden = true;
                seen_mask |= 1 << ac;
                slot_of_col[ac as usize] = sid.raw as u8;
            }
        }
    }
    if seen_mask != ((1u64 << ncols) - 1) as u8 {
        return None;
    }
    if alias_col.is_some() && !has_hidden {
        return None;
    }
    Some(IntShape {
        slot_of_col,
        primary: rules.primary,
        ncols: ncols as u8,
        null_alias_mask,
        rowid_mask,
        alias_col,
    })
}

#[inline]
pub fn fast_edge(s: &Session, table: TableId, epoch: Epoch) -> Option<RightEdge> {
    let Some(m) = s.insert.mark else {
        return None;
    };
    if m.table.raw != table.raw
        || m.epoch.raw != epoch.raw
        || m.snapshot.raw != s.pager.snap.id.raw
        || m.levels != s.pager.edits.levels.len() as u64
        || m.edge.revision.raw != s.pager.mutation.raw
    {
        return None;
    }
    Some(m.edge)
}

pub fn fast_mark(s: &Session, table: TableId, epoch: Epoch, edge: RightEdge) -> EdgeMark {
    EdgeMark {
        table,
        epoch,
        snapshot: s.pager.snap.id,
        levels: s.pager.edits.levels.len() as u64,
        edge,
    }
}

/// A coerced INSERT operand referencing unchanged defaults/bindings/literals
/// in place without cloning heap bytes. Owned holds a number formatted as TEXT.
#[derive(Clone, Copy, Debug)]
pub enum FastArg {
    Null,
    Int(i64),
    Real(f64),
    Default(u32),
    Slot(u32),
    Lit(u32),
    Owned(u32),
}

#[inline(always)]
pub fn fa_coerce(
    v: &OwnedVal,
    ref_arg: FastArg,
    aff: Affinity,
    owned: &mut Vec<OwnedVal>,
) -> FastArg {
    if let OwnedVal::Int(i) = v {
        if !matches!(aff, Affinity::Text | Affinity::Real) {
            return FastArg::Int(*i);
        }
        if matches!(aff, Affinity::Real) {
            return FastArg::Real(*i as f64);
        }
    }
    if matches!(v, OwnedVal::Null) {
        return FastArg::Null;
    }
    if matches!(v, OwnedVal::Blob(_)) {
        return ref_arg;
    }
    if let OwnedVal::Text(b) = v {
        if numeric_affinity(aff)
            && let Some(n) = parse_numeric(b, true)
        {
            match affine_number(n, aff, AffinitySource::Text) {
                Val::Int(i) => return FastArg::Int(i),
                Val::Real(r) => return FastArg::Real(r),
                _ => {}
            }
        }
        return ref_arg;
    }
    let val = match v {
        OwnedVal::Int(i) => Val::Int(*i),
        OwnedVal::Real(r) => Val::Real(*r),
        _ => Val::Null,
    };
    if matches!(aff, Affinity::Text) {
        let idx = owned.len() as u64 as u32;
        owned.push(coerce(
            match v {
                OwnedVal::Int(i) => OwnedVal::Int(*i),
                OwnedVal::Real(r) => OwnedVal::Real(*r),
                _ => OwnedVal::Null,
            },
            aff,
        ));
        return FastArg::Owned(idx);
    }
    match if matches!(aff, Affinity::Blob | Affinity::None) {
        val
    } else {
        affine_number(val, aff, AffinitySource::Real)
    } {
        Val::Int(i) => FastArg::Int(i),
        Val::Real(r) => FastArg::Real(r),
        _ => FastArg::Null,
    }
}

#[inline]
pub fn fa_coerce_rowid(v: &OwnedVal) -> Option<Option<i64>> {
    match v {
        OwnedVal::Null => Some(None),
        OwnedVal::Int(i) => Some(Some(*i)),
        OwnedVal::Blob(_) => None,
        OwnedVal::Real(r) => {
            if let Some(id) = real_as_exact_int(*r) {
                Some(Some(id))
            } else if let Val::Int(i) =
                affine_number(Val::Real(*r), Affinity::Integer, AffinitySource::Real)
            {
                Some(Some(i))
            } else {
                None
            }
        }
        OwnedVal::Text(b) => {
            if let Some(n) = parse_numeric(b, true)
                && let Val::Int(i) = affine_number(n, Affinity::Integer, AffinitySource::Text)
            {
                Some(Some(i))
            } else {
                None
            }
        }
    }
}

#[inline(always)]
pub fn fa_serial(
    a: FastArg,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
    owned: &[OwnedVal],
) -> Result<u64, Error> {
    match a {
        FastArg::Null => Ok(0),
        FastArg::Int(i) => Ok(serial_int(i)),
        FastArg::Real(_) => Ok(7),
        FastArg::Default(i) => tr_serial(&defaults[i as usize]),
        FastArg::Slot(i) => tr_serial(&values[i as usize]),
        FastArg::Lit(i) => match &fields[i as usize] {
            ValueField::Literal(v) => tr_serial(v),
            _ => Ok(0),
        },
        FastArg::Owned(i) => tr_serial(&owned[i as usize]),
    }
}

#[inline]
pub fn fa_put(
    a: FastArg,
    code: u64,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
    owned: &[OwnedVal],
    out: &mut Bytes,
) {
    match a {
        FastArg::Null => {}
        FastArg::Int(i) => tr_put_int(out, i, tr_int_width(code)),
        FastArg::Real(f) => out.push_bytes(&f.to_bits().to_be_bytes()),
        FastArg::Default(i) => tr_put_body_as(&defaults[i as usize], code, out),
        FastArg::Slot(i) => tr_put_body_as(&values[i as usize], code, out),
        FastArg::Lit(i) => {
            if let ValueField::Literal(v) = &fields[i as usize] {
                tr_put_body_as(v, code, out);
            }
        }
        FastArg::Owned(i) => tr_put_body_as(&owned[i as usize], code, out),
    }
}

#[inline]
pub fn fa_cls(v: &OwnedVal) -> OwnedVal {
    match v {
        OwnedVal::Null => OwnedVal::Null,
        OwnedVal::Int(i) => OwnedVal::Int(*i),
        _ => OwnedVal::Real(0.0),
    }
}

#[inline]
pub fn fa_class(
    a: FastArg,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
) -> OwnedVal {
    match a {
        FastArg::Null => OwnedVal::Null,
        FastArg::Int(i) => OwnedVal::Int(i),
        FastArg::Default(i) => fa_cls(&defaults[i as usize]),
        FastArg::Slot(i) => fa_cls(&values[i as usize]),
        FastArg::Lit(i) => match &fields[i as usize] {
            ValueField::Literal(v) => fa_cls(v),
            _ => OwnedVal::Real(0.0),
        },
        FastArg::Real(_) | FastArg::Owned(_) => OwnedVal::Real(0.0),
    }
}

/// Update tracked integer class histograms for an inserted all-integer row
/// of `ncols` (1..=8) values without rebuilding a `Vec<OwnedVal>`.
#[inline(always)]
pub fn mu_account_ints(facts: &mut Evidence, table: TableId, vals: [i64; 8], ncols: u64) {
    if ncols > 8 {
        return;
    }
    match &facts.current {
        ClassWork::Active(cs) if cs.is_empty() => (),
        ClassWork::Same if facts.committed.is_empty() => (),
        _ => mu_account_ints_active(facts, table, vals, ncols),
    }
}

#[cold]
pub fn mu_account_ints_active(facts: &mut Evidence, table: TableId, vals: [i64; 8], ncols: u64) {
    if matches!(facts.current, ClassWork::Unavailable) {
        facts.current = ClassWork::Active(Vec::new());
        return;
    }
    if matches!(facts.current, ClassWork::Same) || matches!(facts.current, ClassWork::Delta(_)) {
        let pending = if let ClassWork::Delta(d) = &facts.current {
            *d
        } else {
            ClassDelta {
                entries: [0; 4],
                len: 0,
            }
        };
        let mut next = pending;
        let mask = CLASS_BUCKETS.wrapping_sub(1);
        let mut ci = 0u64;
        let fallback = 'find_3: {
            for class in facts.committed.iter() {
                let idx = ci;
                ci = ci.wrapping_add(1);
                if class.table != table || matches!(class.state, ClassCounts::Unavailable) {
                    continue;
                }
                let col = class.column.raw as u64;
                if col >= ncols {
                    break 'find_3 true;
                }
                if !class_delta_record(
                    &mut next,
                    &class.state,
                    idx,
                    vals[col as usize] as u64 & mask,
                    ClassDeltaDir::Add,
                ) {
                    break 'find_3 true;
                }
            }
            false
        };
        if !fallback {
            facts.current = if next.len > 0 {
                ClassWork::Delta(next)
            } else {
                ClassWork::Same
            };
            return;
        }
        facts.current = ClassWork::Active(materialize_class_deltas(&facts.committed, pending));
    }
    let held = std::mem::replace(&mut facts.current, ClassWork::Unavailable);
    match held {
        ClassWork::Active(mut classes) => {
            let committed = &facts.committed;
            let mask = CLASS_BUCKETS.wrapping_sub(1);
            for class in classes.iter_mut() {
                if class.table != table {
                    continue;
                }
                let col = class.column.raw as u64;
                if col >= ncols {
                    class.state = ClassEntry::Owned(ClassCounts::Unavailable);
                } else {
                    class_entry_apply(
                        committed,
                        &mut class.state,
                        vals[col as usize] as u64 & mask,
                        ClassDeltaDir::Add,
                    );
                }
            }
            facts.current = ClassWork::Active(classes);
        }
        _ => {}
    }
}

/// Decrement active integer class histograms for `slots[0..n]`, where each entry
/// packs `(class_idx << 16) | bucket_slot` produced by `fd_delete_class_slots`.
/// Retires any underflowing or malformed class to `.Unavailable`.
#[inline(always)]
pub fn mu_unaccount_slots(facts: &mut Evidence, slots: [u32; 8], n: u64) {
    if n == 0 || n > 8 || !matches!(facts.current, ClassWork::Active(_)) {
        return;
    }
    let held = std::mem::replace(&mut facts.current, ClassWork::Unavailable);
    match held {
        ClassWork::Active(mut classes) => {
            let committed = &facts.committed;
            for k in 0u64..n {
                let entry = slots[k as usize];
                let ci = (entry >> 16u32) as u64;
                let slot = (entry & 0xFFFF) as u64;
                if ci < classes.len() as u64 {
                    class_entry_apply(
                        committed,
                        &mut classes[ci as usize].state,
                        slot,
                        ClassDeltaDir::Sub,
                    );
                }
            }
            facts.current = ClassWork::Active(classes);
        }
        _ => {}
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FastIntResult {
    Done,
    Fallback,
    Conflict,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FastPlaceResult {
    Placed,
    Ignored,
    Conflict,
}

/// Publish the single-row change counters and advance evidence for a fast insert.
#[inline(always)]
pub fn fast_publish_counters(s: &mut Session, epoch: Epoch, before: Epoch, id: i64) {
    {
        let current = s.pager.mutation;
        mu_advance(&mut s.facts, epoch, before, current)
    };
    let base_total = s.pager.sql.total_changes;
    let total = if base_total == i64::MAX {
        i64::MAX
    } else {
        base_total + 1
    };
    s.pager.attempt = DmlAttempt {
        changes: 1,
        total_changes: total,
        aborted_total: base_total,
        last_insert_rowid: id,
    };
    s.pager.sql.changes = 1;
    s.pager.sql.total_changes = total;
    s.pager.sql.last_insert_rowid = id;
}

#[inline]
pub fn fast_is_virtual(p: &Pager) -> bool {
    matches!(p.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual))
}

#[inline(never)]
pub fn fast_lc_sync_leaf_active(
    s: &mut Session,
    leaf: PageId,
    next_t: Option<Ticket>,
    before: Epoch,
    was_virtual: bool,
) {
    // Only advance lc_mutation when the cache was already synced to `before`
    // at the current savepoint depth, so stale or outer-level entries are
    // never falsely revalidated.
    if s.pager.fast_paths
        && !was_virtual
        && s.tree.lc_mutation == before
        && s.tree.lc_levels == s.pager.edits.levels.len() as u64
    {
        {
            let mutation = s.pager.mutation;
            fd_lc_finish(&mut s.tree, leaf, next_t, was_virtual, None, mutation)
        };
    }
}

/// Update or drop `leaf`'s cache entry after a fast insert that kept it local.
#[inline(always)]
pub fn fast_lc_sync_leaf(
    s: &mut Session,
    leaf: PageId,
    next_t: Option<Ticket>,
    before: Epoch,
    was_virtual: bool,
) {
    if s.tree.lc_gen != 0 {
        fast_lc_sync_leaf_active(s, leaf, next_t, before, was_virtual);
    }
}

/// Compact all-integer bound insert for 1..=8-column non-STRICT tables,
/// encoding straight into a 96-byte stack buffer (max 1 header + 8 serials +
/// 64 body bytes = 73 B). Handles both right-edge appends and in-tree inserts,
/// returning `.Conflict` when the rowid already exists and `.Fallback` to
/// delegate to `fast_append_general` with no pager mutation on any bailout.
pub fn fast_append_ints(
    s: &mut Session,
    table: TableId,
    epoch: Epoch,
    shape: IntShape,
    policy: Option<ConflictPolicy>,
    values: &[OwnedVal],
) -> Result<FastIntResult, Error> {
    let Some(mut edge) = fast_edge(s, table, epoch) else {
        return Ok(FastIntResult::Fallback);
    };
    let ncols = shape.ncols as u64;
    if ncols > 8 {
        return Ok(FastIntResult::Fallback);
    }
    let vlen = values.len() as u64;
    let id = if let Some(ac) = shape.alias_col {
        let aidx = shape.slot_of_col[ac as usize] as u64;
        if aidx >= vlen {
            return Ok(FastIntResult::Fallback);
        }
        let OwnedVal::Int(aid) = &values[aidx as usize] else {
            return Ok(FastIntResult::Fallback);
        };
        *aid
    } else {
        match edge.last {
            Some(last) => {
                if last == i64::MAX {
                    return Ok(FastIntResult::Fallback);
                }
                last.wrapping_add(1)
            }
            None => 1,
        }
    };
    let mut vals = [0i64; 8];
    let h = ncols.wrapping_add(1);
    let mut rec = [0u8; 96];
    rec[0] = h as u8;
    let mut pos = h;
    let null_mask = shape.null_alias_mask;
    let rowid_mask = shape.rowid_mask;
    for i in 0..ncols {
        let sidx = shape.slot_of_col[i as usize] as u64;
        if sidx >= vlen {
            return Ok(FastIntResult::Fallback);
        }
        let OwnedVal::Int(iv) = &values[sidx as usize] else {
            return Ok(FastIntResult::Fallback);
        };
        vals[i as usize] = *iv;
        let bit = 1u8.wrapping_shl(i as u8 as u32);
        if (null_mask & bit) == 0 {
            let ev = if (rowid_mask & bit) != 0 { id } else { *iv };
            let sc = serial_int(ev) as u8;
            rec[1u64.wrapping_add(i) as usize] = sc;
            let w = serial_width_1b(sc);
            if w != 0 {
                // ncols <= 8 and w in {1, 2, 3, 4, 6, 8}, so pos <= 9 + 7 * 8 = 65 and pos + 8 <= 73 <= 96.
                store_u64_be(
                    &mut rec[..96],
                    pos,
                    (ev as u64).wrapping_shl(64u64.wrapping_sub(w << 3) as u32),
                );
                pos = pos.wrapping_add(w);
            }
        }
    }
    let before = s.pager.mutation;
    if let Some(last) = edge.last
        && id <= last
    {
        let Some(held) = s.catalog.clone() else {
            return Ok(FastIntResult::Fallback);
        };
        let cat = &*held;
        let primary = &cat.trees[shape.primary.raw as usize];
        match fast_place_inside(
            s,
            table,
            epoch,
            primary,
            edge,
            id,
            &rec[..pos as usize],
            policy == Some(ConflictPolicy::Ignore),
        )? {
            FastPlaceResult::Placed => {
                mu_account_ints(&mut s.facts, table, vals, ncols);
                fast_publish_counters(s, epoch, before, id);
                return Ok(FastIntResult::Done);
            }
            FastPlaceResult::Ignored => {
                s.pager.err_ext = 0;
                fd_finish(s, epoch, before, 0);
                return Ok(FastIntResult::Done);
            }
            FastPlaceResult::Conflict => return Ok(FastIntResult::Conflict),
        }
    }
    let result: Result<_, Error> = (|| {
        let was_virtual = fast_is_virtual(&s.pager);
        s.insert.mark = None;
        if tr_append_now_in_place(
            &mut s.pager,
            &mut edge,
            id,
            &rec[..pos as usize],
            &mut s.insert.image,
            &mut s.tree,
        )? {
            fast_lc_sync_leaf(s, edge.page, edge.ticket, before, was_virtual);
            s.insert.mark = Some(fast_mark(s, table, epoch, edge));
            mu_account_ints(&mut s.facts, table, vals, ncols);
            fast_publish_counters(s, epoch, before, id);
            Ok(FastIntResult::Done)
        } else {
            Ok(FastIntResult::Fallback)
        }
    })();
    if result.is_err() && s.pager.mutation != before {
        s.pager.phase = Phase::Poisoned;
    }
    result
}

/// Append one prepared row inside an open write transaction without a
/// statement mark: every constraint is proved before the leaf changes, and
/// the write or split either lands or poisons the pager. False means nothing
/// changed and ordinary DML must decide the row (a conflict, an overflow
/// record, an error with its exact code). An error is reported as is, and
/// one after the first page edit poisons the pager. `fast_dml` clears the
/// session scratch and the change count around it.
pub fn fast_append(
    s: &mut Session,
    fast: &FastInsert,
    plan: &InsertProgram,
    values: &[OwnedVal],
) -> Result<bool, Error> {
    if !fd_ready(s, fast.table) {
        return Ok(false);
    }
    s.rules.schema_used = true;
    if let Some(shape) = fast.int_shape
        && s.pager.pool.geometry.usable >= 131
    {
        let epoch = s.pager.schema_epoch;
        match fast_append_ints(s, fast.table, epoch, shape, plan.policy, values)? {
            FastIntResult::Done => return Ok(true),
            FastIntResult::Conflict => return Ok(false),
            FastIntResult::Fallback => {}
        }
    }
    fast_append_general(s, fast, plan, values)
}

pub fn fast_append_general(
    s: &mut Session,
    fast: &FastInsert,
    plan: &InsertProgram,
    values: &[OwnedVal],
) -> Result<bool, Error> {
    let Some(held) = s.catalog.clone() else {
        return Ok(false);
    };
    let cat = &*held;
    let ncols = fast.defaults.len() as u64;
    if !fast_table(cat, fast.table, ncols) {
        return Ok(false);
    }
    let t = &cat.schema.tables[fast.table.raw as usize];
    let rules = &cat.tables[fast.table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let slots = &primary.slots;
    let nfields = if slots.is_empty() {
        ncols
    } else {
        slots.len() as u64
    };
    if ncols > 32 || nfields > 32 {
        return Ok(false);
    }
    if !rules.strict.is_empty() && rules.strict.len() as u64 != ncols {
        return Ok(false);
    }
    let fields = &plan.tuples.fields;
    let usable = s.pager.pool.geometry.usable;
    if usable < 35 {
        return Ok(false);
    }
    let max_local = usable - 35;
    let mut args = [FastArg::Null; 32];
    let mut hidden: Option<i64> = None;
    if !fd_coerce_insert(
        t,
        plan,
        ncols,
        values,
        &mut args,
        &mut hidden,
        &mut s.insert.row.vals,
    ) {
        return Ok(false);
    }
    // Without a statement mark, a failure after the first page edit cannot
    // be undone row by row: the transaction is lost.
    let before = s.pager.mutation;
    let result: Result<_, Error> = (|| {
        let edge = match fast_edge(s, fast.table, cat.epoch) {
            Some(e) => e,
            None => {
                s.insert.mark = None;
                tr_right_lazy(&mut s.pager, primary, &mut s.insert.image, &mut s.tree)?
            }
        };
        let id: i64 = match hidden {
            Some(n) => n,
            None => match edge.last {
                Some(last) => {
                    if last == i64::MAX {
                        return Ok(false);
                    }
                    last + 1
                }
                // An empty table numbers its first row 1.
                None => 1,
            },
        };
        s.insert.row.id = id;
        if let Some(ci) = t.rowid_alias {
            args[ci as usize] = FastArg::Int(id);
        }
        let defaults = &fast.defaults;
        let owned = &s.insert.row.vals;
        let has_strict = !rules.strict.is_empty();
        let mut serials = 0u64;
        let mut body = 0u64;
        let mut rowid_code = 0u64;
        let mut out_codes = [0u64; 32];
        let no_slots = slots.is_empty();
        let mut identity = no_slots || slots.len() as u64 == ncols;
        if identity {
            for i in 0..ncols {
                let Ok(c) = fa_serial(args[i as usize], defaults, values, fields, owned) else {
                    return Ok(false);
                };
                if c == 0 && rules.required[i as usize] {
                    return Ok(false);
                }
                if has_strict && !strict_admits(rules.strict[i as usize], c) {
                    return Ok(false);
                }
                let oc = if no_slots {
                    c
                } else {
                    match slots[i as usize] {
                        Field::Column(col) => {
                            if col.raw as u64 == i {
                                c
                            } else {
                                identity = false;
                                break;
                            }
                        }
                        Field::NullAlias => 0,
                        Field::Rowid => {
                            identity = false;
                            break;
                        }
                    }
                };
                out_codes[i as usize] = oc;
                serials += varint_len(oc);
                let Ok(w) = serial_len(oc) else {
                    return Ok(false);
                };
                if w > max_local - body {
                    return Ok(false);
                }
                body += w;
            }
        }
        if !identity {
            let mut col_codes = [0u64; 32];
            for i in 0..ncols {
                let Ok(c) = fa_serial(args[i as usize], defaults, values, fields, owned) else {
                    return Ok(false);
                };
                if c == 0 && rules.required[i as usize] {
                    return Ok(false);
                }
                if has_strict && !strict_admits(rules.strict[i as usize], c) {
                    return Ok(false);
                }
                col_codes[i as usize] = c;
            }
            serials = 0;
            body = 0;
            rowid_code = serial_int(id);
            for i in 0..nfields {
                let c = match slots[i as usize] {
                    Field::Column(col) => {
                        if col.raw as u64 >= ncols {
                            return Ok(false);
                        }
                        col_codes[col.raw as usize]
                    }
                    Field::NullAlias => 0,
                    Field::Rowid => rowid_code,
                };
                out_codes[i as usize] = c;
                serials += varint_len(c);
                let Ok(w) = serial_len(c) else {
                    return Ok(false);
                };
                if w > max_local - body {
                    return Ok(false);
                }
                body += w;
            }
        }
        let h = serial_header_len(serials);
        if h > max_local - body {
            return Ok(false);
        }
        s.insert.record.bytes.clear();
        s.insert.record.bytes.make_room(h + body);
        put_varint(&mut s.insert.record.bytes, h);
        for i in 0..nfields {
            put_varint(&mut s.insert.record.bytes, out_codes[i as usize]);
        }
        if slots.is_empty() {
            for i in 0..nfields {
                fa_put(
                    args[i as usize],
                    out_codes[i as usize],
                    defaults,
                    values,
                    fields,
                    owned,
                    &mut s.insert.record.bytes,
                );
            }
        } else if identity {
            for i in 0..ncols {
                if !matches!(slots[i as usize], Field::NullAlias) {
                    fa_put(
                        args[i as usize],
                        out_codes[i as usize],
                        defaults,
                        values,
                        fields,
                        owned,
                        &mut s.insert.record.bytes,
                    );
                }
            }
        } else {
            for i in 0..nfields {
                match slots[i as usize] {
                    Field::Column(col) => fa_put(
                        args[col.raw as usize],
                        out_codes[i as usize],
                        defaults,
                        values,
                        fields,
                        owned,
                        &mut s.insert.record.bytes,
                    ),
                    Field::NullAlias => {}
                    Field::Rowid => {
                        tr_put_int(&mut s.insert.record.bytes, id, tr_int_width(rowid_code))
                    }
                }
            }
        }
        let none_sets: [FastSet; 0] = [];
        let tracked = fd_tracked(&s.facts, fast.table, &none_sets, true);
        if tracked {
            s.insert.row.vals.clear();
            for i in 0..ncols {
                s.insert
                    .row
                    .vals
                    .push(fa_class(args[i as usize], defaults, values, fields));
            }
        }
        if let Some(last) = edge.last
            && id <= last
        {
            return fast_insert_inside(
                s,
                fast.table,
                cat.epoch,
                edge,
                id,
                tracked,
                plan.policy == Some(ConflictPolicy::Ignore),
            );
        }
        // A key beyond the current maximum proves every uniqueness obligation.
        let payload = &s.insert.record.bytes;
        let was_virtual = fast_is_virtual(&s.pager);
        s.insert.mark = None;
        match tr_append_now(
            &mut s.pager,
            edge,
            id,
            payload,
            &mut s.insert.image,
            &mut s.tree,
        )? {
            Some(next) => {
                fast_lc_sync_leaf(s, next.page, next.ticket, before, was_virtual);
                s.insert.mark = Some(fast_mark(s, fast.table, cat.epoch, next));
            }
            None => {
                // A full leaf grows a fresh right sibling, as a multi-row VALUES
                // does. The split needs the path of a fresh descent.
                let fresh = tr_right(&mut s.pager, primary, &mut s.insert.image, &mut s.tree)?;
                if let Some(open) = tr_append(
                    &mut s.pager,
                    primary,
                    fresh,
                    id,
                    payload,
                    &mut s.insert.image,
                    &mut s.tree,
                )? {
                    tr_flush_right(&mut s.pager, open, &s.insert.image)?;
                }
            }
        }
        fast_counted_opt(s, fast.table, cat.epoch, before, id, tracked);
        Ok(true)
    })();
    if result.is_err() && s.pager.mutation != before {
        s.pager.phase = Phase::Poisoned;
    }
    result
}

/// A key at or below the right edge takes its own descent: a hit is a
/// conflict for ordinary DML, a miss lands in its leaf, which rebalances as
/// change_cell does when the cell does not fit. The edge image stays live
/// when the cell fit another page.
pub fn fast_place_inside(
    s: &mut Session,
    table: TableId,
    epoch: Epoch,
    primary: &TreeSpec,
    edge: RightEdge,
    id: i64,
    payload: &[u8],
    ignore_conflict: bool,
) -> Result<FastPlaceResult, Error> {
    let before = s.pager.mutation;
    let result: Result<_, Error> = (|| {
        let (hit, node, ticket) = tr_rowid_hit_cached(&mut s.pager, primary, id, &mut s.tree)?;
        if let Some((old, _)) = hit {
            if ignore_conflict && old.first.is_none() && old.total <= MAX_BUFFERED_RECORD {
                if s.insert.mark.is_none() && edge.revision == before && edge.initial == edge.count
                {
                    s.insert.mark = Some(fast_mark(s, table, epoch, edge));
                }
                return Ok(FastPlaceResult::Ignored);
            }
            return Ok(FastPlaceResult::Conflict);
        }
        let depth = s.tree.path.len() as u64 - 1;
        let leaf = s.tree.path[depth as usize].page;
        let slot = s.tree.path[depth as usize].child;
        s.insert.mark = None;
        let mut next_t: Option<Ticket> = None;
        let was_virtual = fast_is_virtual(&s.pager);
        let fits = tr_local_leaf_next(
            &mut s.pager,
            primary,
            leaf,
            ticket,
            node,
            LocalEdit::Insert(slot),
            id,
            payload,
            &mut s.tree,
            &mut next_t,
        )?;
        if fits {
            fast_lc_sync_leaf(s, leaf, next_t, before, was_virtual);
        } else {
            {
                let usable = s.pager.pool.geometry.usable;
                cell_body(
                    NodeKind::TableLeaf,
                    Some(id),
                    payload,
                    None,
                    usable,
                    &mut s.tree.cell,
                )
            }?;
            s.tree.pending_replace = None;
            tr_add_group(&mut s.pager, primary, leaf, slot, Some(id), &mut s.tree)?;
            balance(&mut s.pager, primary, depth as u32, None, &mut s.tree)?;
        }
        if fits
            && !was_virtual
            && leaf != edge.page
            && edge.revision == before
            && edge.initial == edge.count
        {
            let kept = RightEdge {
                page: edge.page,
                initial: edge.count,
                count: edge.count,
                last: edge.last,
                revision: s.pager.mutation,
                ticket: edge.ticket,
            };
            s.insert.mark = Some(fast_mark(s, table, epoch, kept));
        }
        Ok(FastPlaceResult::Placed)
    })();
    if result.is_err() && s.pager.mutation != before {
        s.pager.phase = Phase::Poisoned;
    }
    result
}

/// Fast in-tree insert: materialize the record without aliasing `s`, land it
/// through the cached descent, then publish the row counters.
pub fn fast_insert_inside(
    s: &mut Session,
    table: TableId,
    epoch: Epoch,
    edge: RightEdge,
    id: i64,
    tracked: bool,
    ignore_conflict: bool,
) -> Result<bool, Error> {
    let Some(held) = s.catalog.clone() else {
        return Ok(false);
    };
    let cat = &*held;
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let before = s.pager.mutation;
    let rec_buf = std::mem::take(&mut s.insert.record.bytes);
    let result: Result<_, Error> = (|| match fast_place_inside(
        s,
        table,
        epoch,
        primary,
        edge,
        id,
        &rec_buf,
        ignore_conflict,
    )? {
        FastPlaceResult::Placed => {
            fast_counted_opt(s, table, epoch, before, id, tracked);
            Ok(true)
        }
        FastPlaceResult::Ignored => {
            s.pager.err_ext = 0;
            fd_finish(s, epoch, before, 0);
            Ok(true)
        }
        FastPlaceResult::Conflict => Ok(false),
    })();
    s.insert.record.bytes = rec_buf;
    result
}

/// Publish one fast row, skipping `mu_account` when `tracked` is false while
/// preserving the `.Unavailable -> .Active([])` transition on mutations and
/// saturating `total_changes` at `std.i64.MAX`.
#[inline]
pub fn fast_counted_opt(
    s: &mut Session,
    table: TableId,
    epoch: Epoch,
    before: Epoch,
    id: i64,
    tracked: bool,
) {
    if tracked {
        mu_account(&mut s.facts, table, &s.insert.row, true);
    } else if matches!(s.facts.current, ClassWork::Unavailable) {
        s.facts.current = ClassWork::Active(Vec::new());
    }
    fast_publish_counters(s, epoch, before, id);
    s.rules.schema_used = true;
}

pub fn run_sql_dml(
    p: &mut Pager,
    cat: &Catalog,
    prog: &Program,
    sql: &str,
    e: &mut ExecScratch,
    facts: &mut Evidence,
    state: &mut RuleState,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    header: bool,
    out: &mut Output,
) -> Result<Outcome, Error> {
    let floor = p.work.spool_top;
    let result: Result<_, Error> = (|| {
        if prog.epoch != cat.epoch {
            return Err(Error::Corrupt);
        }
        if let ProgramBody::Insert(ins) = &prog.body {
            validate_script_values(cat, ins, sql)?;
        }
        execute_dml(
            p,
            cat,
            prog,
            sql.as_bytes(),
            DmlInput::Script,
            e,
            facts,
            state,
            work,
            tmp,
            header,
            out,
        )
    })();
    reset_work_to(&mut p.work, work, floor);
    result
}

#[derive(Clone, Copy, Debug)]
pub enum DmlInput<'a> {
    Script,
    Prepared(&'a [OwnedVal], &'a [ReadFragment]),
}

pub fn make_attempt(p: &Pager, work: &StatementWork) -> DmlAttempt {
    let max_i64 = i64::MAX as u64;
    let nested = work.nested_total.min(max_i64) as i64;
    let affected = work.affected.min(max_i64) as i64;
    let aborted = p.sql.total_changes.saturating_add(nested);
    let total = aborted.saturating_add(affected);
    let last: i64 = if work.has_insert {
        work.last_rowid
    } else {
        p.sql.last_insert_rowid
    };
    DmlAttempt {
        changes: affected,
        total_changes: total,
        aborted_total: aborted,
        last_insert_rowid: last,
    }
}

/// A cached script carries the matching catalog epoch. A caller-owned
/// program instead enters after validation of the session's layout stamp.
pub fn execute_dml(
    p: &mut Pager,
    cat: &Catalog,
    prog: &Program,
    sql: &[u8],
    src: DmlInput<'_>,
    e: &mut ExecScratch,
    facts: &mut Evidence,
    state: &mut RuleState,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    header: bool,
    out: &mut Output,
) -> Result<Outcome, Error> {
    if cat.epoch != p.schema_epoch {
        return Err(Error::Corrupt);
    }
    let saved_live = p.live_sql;
    seed_attempt(p);
    stamp_sql_clock(p);
    let live0 = p.sql;
    p.live_sql = Some(live0);
    let result: Result<_, Error> = (|| {
        let result: Result<_, Error> = (|| {
            state.callbacks = false;
            state.repair = false;
            if !cat.schema.fts.is_empty() {
                fts_begin_dml(p, cat, prog, &mut work.fts, facts, tmp)?;
            }
            if matches!(src, DmlInput::Script) {
                if state.foreign_keys {
                    validate_references(cat, prog, sql)?;
                }
                prepare_triggers(p, cat, state, prog)?;
            } else if !p.trusted_schema {
                prepare_triggers(p, cat, state, prog)?;
            }
            let (returning, single_insert) = match &prog.body {
                ProgramBody::Select(_) => return Err(Error::Usage),
                ProgramBody::Insert(ins) => {
                    let single = if let DmlInput::Prepared(values, _) = src {
                        let result = bound_returning(
                            &ins.returning,
                            target_meta(cat, &state.cache.views, ins.target)?,
                            values,
                        )?;
                        mu_insert(
                            p, cat, ins, sql, src, &result, e, facts, state, work, tmp, header, out,
                        )?
                    } else {
                        mu_insert(
                            p,
                            cat,
                            ins,
                            sql,
                            src,
                            &ins.returning,
                            e,
                            facts,
                            state,
                            work,
                            tmp,
                            header,
                            out,
                        )?
                    };
                    (ins.returning.is_some(), single)
                }
                ProgramBody::Update(m) | ProgramBody::Delete(m) => {
                    if let DmlInput::Prepared(values, _) = src
                        && prog.parameter_count != 0
                    {
                        let t = target_meta(cat, &state.cache.views, m.target)?;
                        let mut q = m.query.clone();
                        if m.deferred {
                            resolve_operands(&mut q, values)?;
                            for subquery in q.subqueries.iter_mut() {
                                let mut vals: Vec<OwnedVal> = Vec::new();
                                for v in values.iter() {
                                    vals.push(v.clone());
                                }
                                subquery.values = vals;
                            }
                        } else {
                            specialize_write(&mut q, t, values)?;
                        }
                        let bound = Mutation {
                            target: m.target,
                            policy: m.policy,
                            alias: m.alias.clone(),
                            targets: m.targets.clone(),
                            indexes: m.indexes.clone(),
                            mentioned: m.mentioned.clone(),
                            query: q,
                            returning: bound_returning(&m.returning, t, values)?,
                            deferred: m.deferred,
                            validated: m.validated,
                            correlated: m.correlated.clone(),
                        };
                        mu_modify(p, cat, &bound, e, facts, state, work, tmp, header, out)?;
                    } else {
                        mu_modify(p, cat, m, e, facts, state, work, tmp, header, out)?;
                    }
                    (m.returning.is_some(), false)
                }
            };
            if state.foreign_keys {
                reconcile_debt(p, cat, facts, state)?;
                if !state.defer_all
                    && single_insert
                    && work.has_insert
                    && state.log.immediate_live > 0
                    && let ProgramBody::Insert(ins) = &prog.body
                    && insert_checks_fk_eagerly(cat, ins)?
                {
                    let checked = check_debt(p, cat, &state.log, CheckTime::Statement);
                    if let Err(err) = checked {
                        if matches!(err, Error::Constraint) {
                            work.has_insert = false;
                        }
                        return Err(err);
                    }
                }
            }
            if matches!(p.edits.tx, Transaction::Auto) && work.fts.prior.bytes != 0 {
                fts_spill(p, cat, &mut work.fts, facts, tmp)?;
            }
            // Preserve the public executor's result counts: only RETURNING emits rows.
            let rows = if returning {
                work.affected + work.view_rows
            } else {
                0
            };
            let attempt = make_attempt(p, work);
            p.attempt = attempt;
            Ok(Outcome {
                rows,
                peak_rows: rows,
                plan: Plan::NoTable,
                changes: attempt.changes,
                total_changes: attempt.total_changes,
                last_insert_rowid: attempt.last_insert_rowid,
                used_outer: false,
                used_non_trig_outer: false,
                ran: false,
            })
        })();
        if result.is_err() {
            p.attempt = make_attempt(p, work);
        }
        result
    })();
    p.live_sql = saved_live;
    result
}
