use crate::*;

/// A view is an addressable DML target, never a table number. Only the
/// table alternative can reach the physical editor or key projections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeTarget {
    Table(TableId),
    View(ObjectRef),
    Virtual(ObjectRef),
}

/// Derived under the trigger cache's layout stamp. Just the result shape
/// for name binding and the compiled fragments; no stored rows or index.
#[derive(Debug)]
pub struct ViewSource {
    pub line: ObjectRef,
    pub shape: Table,
    pub fragments: Vec<ReadFragment>,
}

pub fn view_object(cat: &Catalog, index: u64) -> Result<ObjectRef, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    for &entry in objects.order.iter() {
        if let ObjectSlot::View(i) = entry.slot
            && i as u64 == index
        {
            return Ok(entry.id);
        }
    }
    Err(Error::Corrupt)
}

pub fn fts_object(cat: &Catalog, index: u64) -> Result<ObjectRef, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    for &entry in objects.order.iter() {
        if let ObjectSlot::Virtual(i) = entry.slot
            && i as u64 == index
        {
            return Ok(entry.id);
        }
    }
    Err(Error::Corrupt)
}

pub fn fts_slot(cat: &Catalog, id: ObjectRef) -> Result<u64, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    for &entry in objects.order.iter() {
        if entry.id == id
            && let ObjectSlot::Virtual(i) = entry.slot
        {
            return Ok(i as u64);
        }
    }
    Err(Error::Corrupt)
}

pub fn change_object(cat: &Catalog, target: ChangeTarget) -> Result<ObjectRef, Error> {
    match target {
        ChangeTarget::Table(t) => table_object(cat, t),
        ChangeTarget::View(id) | ChangeTarget::Virtual(id) => Ok(id),
    }
}

pub fn event_target(cat: &Catalog, id: ObjectRef) -> Result<ChangeTarget, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    for &entry in objects.order.iter() {
        if entry.id != id {
            continue;
        }
        if let ObjectSlot::Table(t) = entry.slot {
            return Ok(ChangeTarget::Table(t));
        }
        if matches!(entry.slot, ObjectSlot::View(_)) {
            return Ok(ChangeTarget::View(id));
        }
        if matches!(entry.slot, ObjectSlot::Virtual(_)) {
            return Ok(ChangeTarget::Virtual(id));
        }
        return Err(Error::Corrupt);
    }
    Err(Error::Corrupt)
}

pub fn view_slot(views: &[ViewSource], id: ObjectRef) -> Result<u64, Error> {
    for i in 0..views.len() as u64 {
        if views[i as usize].line == id {
            return Ok(i);
        }
    }
    Err(Error::Corrupt)
}

pub fn view_source(views: &[ViewSource], id: ObjectRef) -> Result<&ViewSource, Error> {
    Ok(&views[view_slot(views, id)? as usize])
}

pub fn target_meta<'a>(
    cat: &'a Catalog,
    views: &'a [ViewSource],
    target: ChangeTarget,
) -> Result<&'a Table, Error> {
    if let ChangeTarget::View(id) = target {
        return Ok(&views[view_slot(views, id)? as usize].shape);
    }
    if let ChangeTarget::Virtual(id) = target {
        return Ok(&cat.schema.fts[fts_slot(cat, id)? as usize].shape);
    }
    let ChangeTarget::Table(t) = target else {
        return Err(Error::Corrupt);
    };
    Ok(&cat.schema.tables[t.raw as usize])
}

pub fn resolve_target(cat: &Catalog, name: &str) -> Result<ChangeTarget, Error> {
    if let Some(i) = cat.schema.view_index(name) {
        return Ok(ChangeTarget::View(view_object(cat, i)?));
    }
    if let Some(i) = cat.schema.fts_index(name) {
        return Ok(ChangeTarget::Virtual(fts_object(cat, i)?));
    }
    if fts_is_shadow(&cat.schema, name) {
        return Err(Error::Unsupported);
    }
    Ok(ChangeTarget::Table(TableId {
        raw: ss_table(cat, name)? as u32,
    }))
}

pub fn ensure_view(
    p: &mut Pager,
    cat: &Catalog,
    name: &str,
    cache: &mut TriggerCache,
) -> Result<(), Error> {
    let Some(vi) = cat.schema.view_index(name) else {
        return Ok(());
    };
    let id = view_object(cat, vi)?;
    for prior in cache.views.iter() {
        if prior.line == id {
            return Ok(());
        }
    }
    let view_name = &cat.schema.views[vi as usize].name;
    let mut fragments: Vec<ReadFragment> = Vec::new();
    let cols = describe_read(
        p,
        &cat.schema,
        &raw_source(view_name, false),
        &[],
        &mut fragments,
    )?;
    let mut size = view_name.len() as u64 + 512;
    if cols.is_empty() || cols.len() > 32_767 {
        return Err(Error::Unsupported);
    }
    for col in cols.iter() {
        charge(
            &mut size,
            192 + col.name.len() as u64 + col.decl.len() as u64,
        )?;
    }
    for frag in fragments.iter() {
        charge(
            &mut size,
            2048 + frag.sql.len() as u64 * 3
                + ss_query_bytes(&frag.query)
                + frag.query.exprs.len() as u64 * 192,
        )?;
    }
    charge(&mut cache.retained, size)?;
    let shape = Table {
        name: view_name.to_text(),
        root: 0,
        sql: Str::new(),
        cols,
        without_rowid: true,
        rowid_alias: None,
        cluster: None,
        generated: Vec::new(),
        generated_order: Vec::new(),
        autoincrement: None,
    };
    cache.views.push(ViewSource {
        line: id,
        shape,
        fragments,
    });
    Ok(())
}

/// Resolve only the target's result shape here. The DML compiler below
/// this boundary remains responsible for syntax, slots and field binding.
pub fn prepare_target(
    p: &mut Pager,
    cat: &Catalog,
    sql: &[u8],
    cache: &mut TriggerCache,
) -> Result<(), Error> {
    if cat.schema.views.is_empty() {
        return Ok(());
    }
    let mut d = Ddl { b: sql, at: 0 };
    let first = d.take();
    if d.accept("OR") {
        d.take();
    }
    if tok_is(sql, first, "DELETE") {
        d.expect("FROM")?;
    } else if !tok_is(sql, first, "UPDATE") {
        d.expect("INTO")?;
    }
    let name = span_text(sql, object_name(&mut d)?);
    ensure_view(p, cat, &name, cache)
}

/// Views do not have locators. Freeze every matching OLD image before
/// any callback, including duplicates and rows a callback will remove.
/// Reuse the typed read binder and already compiled view definitions.
pub fn view_targets(
    p: &mut Pager,
    cat: &Catalog,
    src: &ViewSource,
    filter: &Query,
    rows: &mut Spool,
    hash_key: SipKey,
) -> Result<(), Error> {
    reject_indexed_between(writable_ref(&src.shape), filter)?;
    let mut query = raw_source(&src.shape.name, false);
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        pass: ReadPass::Execute(&src.fragments),
        hash_key,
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
    let mut source = relation();
    let mut sink = Output::memory();
    let _ = run_query(
        p,
        &mut query,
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
        &mut source,
        &mut sink,
    )?;
    if source.cols.len() != src.shape.cols.len() {
        return Err(Error::Corrupt);
    }
    let mut tmp = Bytes::new();
    for tuple in source.rows {
        if tuple.vals.len() != src.shape.cols.len() {
            return Err(Error::Corrupt);
        }
        let row = WriteRow {
            id: 0,
            vals: tuple.vals,
        };
        if !mu_matches(filter, &src.shape, &row, &mut tmp, live_sql(p))? {
            continue;
        }
        buffer_record(&row.vals, &mut tmp)?;
        spool_row(&mut p.work, rows, &tmp)?;
    }
    Ok(())
}

pub fn view_image(t: &Table, bytes: &[u8]) -> Result<WriteRow, Error> {
    let mut vals: Vec<OwnedVal> = Vec::new();
    decode_owned(bytes, t.cols.len() as u64 + 1, &mut vals)?;
    if vals.len() != t.cols.len() {
        return Err(Error::Corrupt);
    }
    Ok(WriteRow { id: 0, vals })
}

pub fn modify_view(
    p: &mut Pager,
    cat: &Catalog,
    id: ObjectRef,
    m: &Mutation,
    e: &mut ExecScratch,
    facts: &mut Evidence,
    state: &mut RuleState,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    let src = view_source(&state.cache.views, id)?;
    view_targets(
        p,
        cat,
        src,
        &m.query,
        &mut work.targets,
        state.cache.hash_key,
    )?;
    while spool_take(
        &mut p.work,
        &mut work.targets,
        &mut e.row,
        MAX_BUFFERED_RECORD,
    )? {
        let t = &view_source(&state.cache.views, id)?.shape;
        let old = view_image(t, &e.row)?;
        let change = if m.targets.is_empty() {
            RowChange::Delete(old)
        } else {
            let next = mu_update(t, m, &old, true, &mut e.result, live_sql(p))?;
            record_budget(&next.vals, 0, &[])?;
            RowChange::Update(old, next)
        };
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
    }
    Ok(())
}

/// A view has no storage step, not even for a projected INTEGER PRIMARY
/// KEY. INSERT presents the supplied types to NEW and NULL for omissions.
/// UPDATE instead applies the result columns' affinities on assignment.
pub fn insert_view(
    p: &mut Pager,
    cat: &Catalog,
    id: ObjectRef,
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
) -> Result<(), Error> {
    if plan.upsert.is_some() {
        return Err(Error::Corrupt);
    }
    let width = view_source(&state.cache.views, id)?.shape.cols.len() as u64;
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
        input = &sql[..(sql.len() as u64 - plan.suffix_bytes) as usize];
        next = lex_at(input, tok_after(ss_source(input)));
    }
    if let InsertSource::Select(q) = &plan.input {
        mu_source(
            p,
            cat,
            q,
            plan.targets.len() as u64,
            src,
            e,
            &mut work.targets,
        )?;
    }
    let mut vals: Vec<OwnedVal> = Vec::new();
    loop {
        let mut row = WriteRow {
            id: 0,
            vals: vec![OwnedVal::Null; width as usize],
        };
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
        vals.reverse();
        for &dest in plan.targets.iter() {
            let Target::Column(ci) = dest else {
                return Err(Error::Corrupt);
            };
            let value = vals.pop().ok_or(NotFound {}).map_err(|_| Error::Corrupt)?;
            row.vals[ci.raw as usize] = value;
        }
        record_budget(&row.vals, 0, &[])?;
        let event = row_event(id, RowChange::Insert(row), Vec::new(), None);
        run_event(
            p,
            cat,
            facts,
            state,
            work,
            tmp,
            event,
            plan.policy,
            &None,
            &[],
            returning,
            header,
            out,
        )?;
        let last = if matches!(src, DmlInput::Prepared(..)) {
            at == plan.tuples.fields.len() as u64
        } else {
            next.kind == TK_END
        };
        if matches!(plan.input, InsertSource::Defaults)
            || (matches!(plan.input, InsertSource::Values) && last)
        {
            break;
        }
    }
    Ok(())
}

pub fn virtual_point_rowid(filter: &Query) -> Option<Option<i64>> {
    let Some(fe) = filter.filter else {
        return None;
    };
    let node = filter.exprs[fe.raw as usize];
    if let ExprKind::CmpCol(cc) = node.kind {
        if cc.col == ROWID_COL && cc.op == CMP_EQ {
            return match cc.lit {
                Val::Int(v) => Some(Some(v)),
                Val::Null => Some(None),
                _ => None,
            };
        }
        return None;
    }
    let ExprKind::Bin(bn) = node.kind else {
        return None;
    };
    if bn.op != CMP_EQ && bn.op != CMP_IS {
        return None;
    }
    let lhs = filter.exprs[bn.lhs.raw as usize].kind;
    let rhs = filter.exprs[bn.rhs.raw as usize].kind;
    let lit = if matches!(lhs, ExprKind::Rowid) {
        if let ExprKind::Lit(v) = rhs {
            Some(v)
        } else {
            None
        }
    } else if matches!(rhs, ExprKind::Rowid) {
        if let ExprKind::Lit(v) = lhs {
            Some(v)
        } else {
            None
        }
    } else {
        None
    };
    match lit {
        Some(Val::Int(v)) => Some(Some(v)),
        Some(Val::Null) => Some(None),
        _ => None,
    }
}

pub fn virtual_targets(
    p: &mut Pager,
    cat: &Catalog,
    id: ObjectRef,
    filter: &Query,
    rows: &mut Spool,
) -> Result<(), Error> {
    let fi = fts_slot(cat, id)?;
    let ft = &cat.schema.fts[fi as usize];
    if matches!(
        ft.content,
        FtsContent::External(_) | FtsContent::Contentless
    ) {
        return Err(Error::Sql(0));
    }
    if fts_query_has_match(filter) {
        return Err(Error::Unsupported);
    }
    let mut hci = ft.cols.len() as u64;
    while hci < ft.shape.cols.len() as u64 {
        if query_reads_col(filter, hci as u32) {
            return Err(Error::Unsupported);
        }
        hci += 1;
    }
    reject_indexed_between(writable_ref(&ft.shape), filter)?;
    let sh = fts_open_shadows_cat(cat, ft)?;
    let mut d = decode_new();
    let _ = fts_read_config(p, &sh, &mut d)?;
    let scan_spec = match &sh.content {
        Some(cs) => cs,
        None => &sh.docsize,
    };
    let mut tmp = Bytes::new();
    if let Some(opt_rid) = virtual_point_rowid(filter) {
        if let Some(rid) = opt_rid
            && fts_rowid_exists(p, scan_spec, rid, &mut d)?
        {
            let key_vals: [OwnedVal; 1] = [OwnedVal::Int(rid)];
            buffer_record(&key_vals, &mut tmp)?;
            spool_row(&mut p.work, rows, &tmp)?;
        }
        return Ok(());
    }
    let ncols = ft.cols.len() as u64;
    let is_normal = matches!(ft.content, FtsContent::Normal);
    let mut decoded: Vec<OwnedVal> = Vec::new();
    let mut c = open_cursor(p, scan_spec, VisibilityAt::Current, Direction::Asc);
    let mut at = first(p, scan_spec, &mut c)?;
    while let Some(pos) = at {
        let rid = place_rowid(p, scan_spec, &c, pos)?;
        let mut vals = vec![OwnedVal::Null; ft.shape.cols.len()];
        if is_normal {
            let data = payload_at(p, scan_spec, &c, pos)?;
            fts_decode_content_payload(p, data, ncols, &mut d, &mut decoded)?;
            let mut ci: u64 = 0;
            while ci < ncols {
                vals[ci as usize] = decoded[(ci + 1) as usize].clone();
                ci += 1;
            }
        }
        let row = WriteRow { id: rid, vals };
        tmp.clear();
        if mu_matches(filter, &ft.shape, &row, &mut tmp, live_sql(p))? {
            tmp.clear();
            let key_vals: [OwnedVal; 1] = [OwnedVal::Int(rid)];
            buffer_record(&key_vals, &mut tmp)?;
            spool_row(&mut p.work, rows, &tmp)?;
        }
        at = advance(p, scan_spec, &mut c, &mut d)?;
    }
    Ok(())
}

pub fn virtual_image(bytes: &[u8]) -> Result<WriteRow, Error> {
    let mut vals: Vec<OwnedVal> = Vec::new();
    decode_owned(bytes, 2, &mut vals)?;
    if vals.len() != 1 {
        return Err(Error::Corrupt);
    }
    let OwnedVal::Int(rid) = &vals[0] else {
        return Err(Error::Corrupt);
    };
    Ok(WriteRow {
        id: *rid,
        vals: Vec::new(),
    })
}

pub fn virtual_load_row(
    p: &mut Pager,
    cat: &Catalog,
    id: ObjectRef,
    rid: i64,
    d: &mut Decode,
) -> Result<Option<WriteRow>, Error> {
    let ft = &cat.schema.fts[fts_slot(cat, id)? as usize];
    let sh = fts_open_shadows_cat(cat, ft)?;
    let Some(cs) = &sh.content else {
        return Err(Error::Corrupt);
    };
    let Some(mut vals) = fts_get_content_row(p, cs, rid, ft.cols.len() as u64, d)? else {
        return Ok(None);
    };
    while vals.len() < ft.shape.cols.len() {
        vals.push(OwnedVal::Null);
    }
    Ok(Some(WriteRow { id: rid, vals }))
}

pub fn modify_virtual(
    p: &mut Pager,
    cat: &Catalog,
    id: ObjectRef,
    m: &Mutation,
    e: &mut ExecScratch,
    facts: &mut Evidence,
    state: &mut RuleState,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    if m.returning.is_some() || matches!(m.policy, Some(pol) if pol != ConflictPolicy::Abort) {
        return Err(Error::Unsupported);
    }
    let updating = !m.targets.is_empty();
    let fi = fts_slot(cat, id)?;
    let ft = &cat.schema.fts[fi as usize];
    if updating {
        fts_require_updatable(cat, id)?;
    } else if matches!(
        ft.content,
        FtsContent::External(_) | FtsContent::Contentless
    ) {
        return Err(Error::Sql(0));
    }
    let mut cache: Vec<SubCacheEntry> = Vec::new();
    let mut in_filter: Vec<bool> = Vec::new();
    let resolved;
    let filter_q = if m.deferred {
        let flags = if !m.validated || m.correlated.len() != m.query.subqueries.len() {
            validate_deferred_query(p, cat, &ft.shape, &m.alias, &m.query)?
        } else {
            m.correlated.clone()
        };
        for &fl in flags.iter() {
            if fl {
                return Err(Error::Unsupported);
            }
        }
        cache = init_sub_cache(&flags);
        in_filter = filter_mask(&m.query);
        let dummy = WriteRow {
            id: 0,
            vals: vec![OwnedVal::Null; ft.shape.cols.len()],
        };
        let hash_key = state.cache.hash_key;
        resolved = resolve_dml_subset_with_key(
            p, cat, &ft.shape, &m.alias, &m.query, &dummy, &mut cache, true, &in_filter, hash_key,
        )?;
        &resolved
    } else {
        &m.query
    };
    virtual_targets(p, cat, id, filter_q, &mut work.targets)?;
    // SQLite 3.55.0 reads the statement-start last_insert_rowid() across all
    // rows of a multi-row FTS5 UPDATE, even though each row updates it.
    let stmt_sql = live_sql(p);
    let mut set_q: Option<Query> = None;
    while spool_take(
        &mut p.work,
        &mut work.targets,
        &mut e.row,
        MAX_BUFFERED_RECORD,
    )? {
        let img = virtual_image(&e.row)?;
        let change = if updating {
            let Some(old) = virtual_load_row(p, cat, id, img.id, &mut e.decode)? else {
                continue;
            };
            let next = if m.deferred {
                if set_q.is_none() {
                    set_q = Some({
                        let hash_key = state.cache.hash_key;
                        resolve_dml_subset_with_key(
                            p, cat, &ft.shape, &m.alias, &m.query, &old, &mut cache, false,
                            &in_filter, hash_key,
                        )
                    }?);
                }
                let Some(sq) = &set_q else {
                    return Err(Error::Corrupt);
                };
                assign_terms(
                    &ft.shape,
                    sq,
                    &m.targets,
                    &old,
                    p.stepped,
                    RowidMode::StrictInt,
                    &mut e.result,
                    stmt_sql,
                )?
            } else {
                assign_terms(
                    &ft.shape,
                    &m.query,
                    &m.targets,
                    &old,
                    p.stepped,
                    RowidMode::StrictInt,
                    &mut e.result,
                    stmt_sql,
                )?
            };
            RowChange::Update(old, next)
        } else {
            RowChange::Delete(img)
        };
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
            &None,
            header,
            out,
        )?;
    }
    Ok(())
}

pub fn insert_virtual(
    p: &mut Pager,
    cat: &Catalog,
    id: ObjectRef,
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
) -> Result<(), Error> {
    if plan.policy.is_some() || plan.upsert.is_some() || returning.is_some() {
        return Err(Error::Unsupported);
    }
    let fi = fts_slot(cat, id)?;
    let width = cat.schema.fts[fi as usize].shape.cols.len() as u64;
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
        input = &sql[..(sql.len() as u64 - plan.suffix_bytes) as usize];
        next = lex_at(input, tok_after(ss_source(input)));
    }
    if let InsertSource::Select(q) = &plan.input {
        mu_source(
            p,
            cat,
            q,
            plan.targets.len() as u64,
            src,
            e,
            &mut work.targets,
        )?;
    }
    let mut vals: Vec<OwnedVal> = Vec::new();
    loop {
        let mut row = WriteRow {
            id: 0,
            vals: vec![OwnedVal::Null; width as usize],
        };
        let mut automatic = true;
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
        vals.reverse();
        let mut data = 0u64;
        for &dest in plan.targets.iter() {
            let value = vals.pop().ok_or(NotFound {}).map_err(|_| Error::Corrupt)?;
            if matches!(dest, Target::Rowid) {
                if matches!(value, OwnedVal::Null) {
                    continue;
                }
                automatic = false;
                mu_assign(
                    &mut row,
                    Target::Rowid,
                    value,
                    Affinity::Integer,
                    None,
                    true,
                    &mut data,
                )?;
            } else if let Target::Column(ci) = dest {
                row.vals[ci.raw as usize] = value;
            }
        }
        let mut event = row_event(id, RowChange::Insert(row), Vec::new(), None);
        event.automatic = automatic;
        run_event(
            p,
            cat,
            facts,
            state,
            work,
            tmp,
            event,
            plan.policy,
            &None,
            &[],
            &None,
            header,
            out,
        )?;
        let last = if matches!(src, DmlInput::Prepared(..)) {
            at == plan.tuples.fields.len() as u64
        } else {
            next.kind == TK_END
        };
        if matches!(plan.input, InsertSource::Defaults)
            || (matches!(plan.input, InsertSource::Values) && last)
        {
            break;
        }
    }
    Ok(())
}
