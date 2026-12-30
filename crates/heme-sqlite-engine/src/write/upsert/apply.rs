use crate::*;

pub fn apply_upsert_fast(
    t: &Table,
    targets: &[Target],
    terms: &BoundTerms,
    filter: Option<ExprId>,
    stored: &WriteRow,
    proposed: &WriteRow,
    bindings: &[OwnedVal],
    sql: SqlState,
    scratch: &mut Bytes,
) -> Result<Option<UpsertChoice>, Error> {
    let q = &terms.arena;
    let n_ops = q.operands.len() as u64;
    let mut op_bytes = q.lits.len() as u64;
    if op_bytes > MAX_BUFFERED_RECORD {
        return Ok(None);
    }
    for i in 0..n_ops {
        let n = q.operands[i as usize].slot.raw as u64;
        if n >= bindings.len() as u64 {
            return Err(Error::Corrupt);
        }
        let b = binding_bytes(&bindings[n as usize]);
        if b > MAX_BUFFERED_RECORD - op_bytes {
            return Ok(None);
        }
        op_bytes += b;
    }
    let mut read_bytes = 0u64;
    for &read in terms.reads.iter() {
        let b: u64 = match read.target {
            Target::Rowid => 0,
            Target::Column(c) => {
                if matches!(read.side, RegisterSide::Target) {
                    binding_bytes(&stored.vals[c.raw as usize])
                } else {
                    binding_bytes(&proposed.vals[c.raw as usize])
                }
            }
        };
        if b > MAX_BUFFERED_RECORD - read_bytes {
            return Ok(None);
        }
        read_bytes += b;
    }
    if let Some(fe) = filter {
        scratch.clear();
        let Some(fv) = fast_eval_val(terms, stored, proposed, bindings, fe, scratch) else {
            return Ok(None);
        };
        let buf = Buf {
            row: scratch,
            lits: &q.lits,
            agg: b"",
        };
        if !matches!(truth(fv, buf), Tri::True) {
            return Ok(Some(UpsertChoice::Ignore));
        }
    }
    // Simultaneous assignment: every RHS sees the same old registers.
    let mut next = WriteRow {
        id: stored.id,
        vals: stored.vals.clone(),
    };
    let mut data = 0u64;
    for i in 0..targets.len() as u64 {
        let root = terms.roots[i as usize];
        let value = match q.exprs[root.raw as usize].kind {
            ExprKind::Lit(v) => owned_of(
                v,
                Buf {
                    row: b"",
                    lits: &q.lits,
                    agg: b"",
                },
            ),
            ExprKind::Truth(b) => {
                if b {
                    OwnedVal::Int(1)
                } else {
                    OwnedVal::Int(0)
                }
            }
            ExprKind::Extension(id) => {
                let k = id as u64;
                if k < n_ops {
                    owned_norm_val(
                        &bindings[q.operands[k as usize].slot.raw as usize],
                        Affinity::None,
                    )
                } else {
                    let read = terms.reads[(k - n_ops) as usize];
                    let aff = q.facts[root.raw as usize].aff;
                    match read.target {
                        Target::Rowid => {
                            let rid = if matches!(read.side, RegisterSide::Target) {
                                stored.id
                            } else {
                                proposed.id
                            };
                            if matches!(aff, Affinity::Real) {
                                OwnedVal::Real(rid as f64)
                            } else {
                                OwnedVal::Int(rid)
                            }
                        }
                        Target::Column(c) => {
                            if matches!(read.side, RegisterSide::Target) {
                                owned_norm_val(&stored.vals[c.raw as usize], aff)
                            } else {
                                owned_norm_val(&proposed.vals[c.raw as usize], aff)
                            }
                        }
                    }
                }
            }
            _ => {
                scratch.clear();
                let Some(v) = fast_eval_val(terms, stored, proposed, bindings, root, scratch)
                else {
                    return Ok(None);
                };
                owned_of(
                    v,
                    Buf {
                        row: scratch,
                        lits: &q.lits,
                        agg: b"",
                    },
                )
            }
        };
        mu_assign(
            &mut next,
            targets[i as usize],
            value,
            terms.affinities[i as usize],
            terms.rowid_alias,
            true,
            &mut data,
        )?;
    }
    if !t.generated_order.is_empty() {
        scratch.clear();
        compute_generated_row(t, &mut next, scratch, sql)?;
    }
    Ok(Some(UpsertChoice::Update(next)))
}

pub fn apply_upsert_into(
    t: &Table,
    arm: &UpsertArm,
    stored: &WriteRow,
    proposed: &WriteRow,
    bindings: &[OwnedVal],
    sql: SqlState,
    scratch: &mut Bytes,
) -> Result<UpsertChoice, Error> {
    let UpsertEffect::Assign(targets, terms, filter) = &arm.effect else {
        return Ok(UpsertChoice::Ignore);
    };
    if arm.fast_terms
        && let Some(choice) = apply_upsert_fast(
            t, targets, terms, *filter, stored, proposed, bindings, sql, scratch,
        )?
    {
        return Ok(choice);
    }
    let mut q = terms.arena.clone();
    resolve_operands(&mut q, bindings)?;
    let mut tuple = Tuple {
        values: Vec::new(),
        bytes: Bytes::new(),
        key: Bytes::new(),
        key_peak: 0,
        steps: 0,
        sql: SqlState {
            rng: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            now_ns: 0,
            now_set: false,
            zone_offset_s: 0,
            schema: false,
        },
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
    for &read in terms.reads.iter() {
        let v = match read.side {
            RegisterSide::Target => register_value(stored, read.target, &mut tuple.bytes)?,
            RegisterSide::Proposed => register_value(proposed, read.target, &mut tuple.bytes)?,
            RegisterSide::Old | RegisterSide::New => return Err(Error::Corrupt),
        };
        tuple.values.push(v);
    }
    for i in 0..q.exprs.len() as u64 {
        if let ExprKind::Extension(id) = q.exprs[i as usize].kind {
            if (id as u64) < q.operands.len() as u64 {
                return Err(Error::Corrupt);
            }
            let slot = id as u64 - q.operands.len() as u64;
            if slot >= tuple.values.len() as u64 {
                return Err(Error::Corrupt);
            }
            q.exprs[i as usize].kind = ExprKind::Lit(real_affinity(
                tuple.values[slot as usize],
                q.facts[i as usize].aff,
            ));
        }
    }
    let tab = TableRef {
        cols: &[],
        root: 0,
        rowid_alias: None,
        without_rowid: false,
        generated: None,
    };
    let row = mu_view(tab, &tuple, stored.id, &[], sql);
    scratch.clear();
    if let Some(e) = *filter
        && !matches!(predicate(&q, &row, e, scratch)?, Tri::True)
    {
        return Ok(UpsertChoice::Ignore);
    }
    // Simultaneous assignment: every RHS sees the same old registers.
    let mut next = WriteRow {
        id: stored.id,
        vals: stored.vals.clone(),
    };
    let mut data = 0u64;
    for i in 0..targets.len() as u64 {
        scratch.clear();
        let v = eval_expr(&q, &row, terms.roots[i as usize], scratch)?;
        let value = owned_of(v, row.buf(&q, scratch));
        mu_assign(
            &mut next,
            targets[i as usize],
            value,
            terms.affinities[i as usize],
            terms.rowid_alias,
            true,
            &mut data,
        )?;
    }
    if !t.generated_order.is_empty() {
        scratch.clear();
        compute_generated_row(t, &mut next, scratch, sql)?;
    }
    Ok(UpsertChoice::Update(next))
}

pub fn simple_default(c: &ColSpec) -> Option<OwnedVal> {
    match &c.dflt {
        Dflt::None => Some(OwnedVal::Null),
        Dflt::Null => Some(OwnedVal::Null),
        Dflt::Expr(_) | Dflt::Unsupported => None,
        Dflt::Int(n) => {
            if matches!(c.affinity, Affinity::Real) {
                Some(OwnedVal::Real(*n as f64))
            } else if matches!(c.affinity, Affinity::Text) {
                None
            } else {
                Some(OwnedVal::Int(*n))
            }
        }
        Dflt::Real(f) => {
            if matches!(c.affinity, Affinity::Text) {
                None
            } else if matches!(c.affinity, Affinity::Integer | Affinity::Numeric) {
                if let Some(i) = affinity_integer(*f, AffinitySource::Real) {
                    Some(OwnedVal::Int(i))
                } else {
                    Some(OwnedVal::Real(*f))
                }
            } else {
                Some(OwnedVal::Real(*f))
            }
        }
        _ => None,
    }
}

pub fn decode_upsert_bytes(
    primary: &TreeSpec,
    t: &Table,
    id: i64,
    now_ns: i64,
    payload: &[u8],
    rec: &mut Rec,
) -> Result<WriteRow, Error> {
    let mut vals = Vec::with_capacity(t.cols.len());
    let ok = 'find_1: {
        for c in t.cols.iter() {
            if let Some(v) = simple_default(c) {
                vals.push(v);
            } else {
                break 'find_1 false;
            }
        }
        true
    };
    if ok {
        rec_fill(payload, primary.slots.len() as u64, rec)?;
        let buf = Buf {
            row: payload,
            lits: b"",
            agg: b"",
        };
        for i in 0..primary.slots.len() as u64 {
            match primary.slots[i as usize] {
                Field::Column(c) => {
                    if c.raw as u64 >= vals.len() as u64 {
                        return Err(Error::Corrupt);
                    }
                    if i < rec.types.len() as u64 {
                        vals[c.raw as usize] = owned_of(rec_val(payload, rec, i)?, buf);
                    }
                }
                Field::NullAlias => {
                    if let Some(a) = t.rowid_alias {
                        vals[a as usize] = OwnedVal::Int(id);
                    }
                }
                Field::Rowid => return Err(Error::Corrupt),
            }
        }
    } else {
        let defaults = ss_defaults_at(t, now_ns)?;
        ss_row_values(primary, t, &defaults, payload, id, rec, &mut vals)?;
    }
    let mut row = WriteRow { id, vals };
    if !t.generated_order.is_empty() {
        let mut gtmp = Bytes::new();
        compute_virtual_row(
            t,
            &mut row,
            &mut gtmp,
            SqlState {
                rng: 0,
                changes: 0,
                total_changes: 0,
                last_insert_rowid: 0,
                now_ns: 0,
                now_set: false,
                zone_offset_s: 0,
                schema: false,
            },
        )?;
    }
    Ok(row)
}

pub fn save_key(locator: Key<'_>) -> SavedKey {
    match locator {
        Key::Rowid(id) => SavedKey::Rowid(id),
        Key::Record(b, n) => {
            let mut saved = Bytes::new();
            saved.push_bytes(b);
            SavedKey::Record(saved, n)
        }
    }
}

pub fn save_hit(
    primary: &TreeSpec,
    tree: TreeId,
    old: Option<Key<'_>>,
    buf: &[u8],
    d: &mut Decode,
    hits: &mut Vec<UniqueHit>,
    bytes: &mut u64,
) -> Result<(), Error> {
    let locator = mu_key(primary, buf)?;
    if let Some(own) = old
        && mu_same(primary, locator, own, d)?
    {
        return Ok(());
    }
    charge(bytes, buf.len() as u64 + 64)?;
    hits.push(UniqueHit {
        tree,
        victim: save_key(locator),
    });
    Ok(())
}

pub fn primary_conflict(
    p: &mut Pager,
    primary: &TreeSpec,
    bytes: &[u8],
    d: &mut Decode,
) -> Result<bool, Error> {
    mu_find(p, primary, mu_key(primary, bytes)?, d)
}

/// Collect every exact hit, including its physical primary key (which can
/// compare equal without being byte-identical). Never keep a cursor or a
/// decode buffer live across a second lookup or an edit.
pub fn probe_uniques(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    order: &[TreeId],
    proposed: &WriteRow,
    old: Option<Key<'_>>,
    facts: &Evidence,
    d: &mut Decode,
    hits: &mut Vec<UniqueHit>,
) -> Result<(), Error> {
    let t = &cat.schema.tables[table.raw as usize];
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let mut buf = Bytes::new();
    let mut bytes = 0u64;
    hits.clear();
    for &tree in order.iter() {
        let spec = &cat.trees[tree.raw as usize];
        if tree == primary.id {
            if matches!(primary.kind, TreeKind::Rowids(_)) {
                if !mu_find(p, primary, Key::Rowid(proposed.id), d)? {
                    continue;
                }
                if let Some(own) = old
                    && mu_same(primary, Key::Rowid(proposed.id), own, d)?
                {
                    continue;
                }
                charge(&mut bytes, 72)?;
                hits.push(UniqueHit {
                    tree,
                    victim: SavedKey::Rowid(proposed.id),
                });
                continue;
            }
            mu_locator(primary, proposed, &mut buf)?;
            if !primary_conflict(p, primary, &buf, d)? {
                continue;
            }
            let stored = decode_upsert_bytes(primary, t, 0, p.sql.now_ns, &d.bytes, &mut d.left)?;
            mu_locator(primary, &stored, &mut buf)?;
        } else {
            let Some(row) = mu_unique_hit(p, cat, table, spec, facts, proposed, d, &mut buf)?
            else {
                continue;
            };
            if matches!(primary.kind, TreeKind::Rowids(_)) {
                if let Some(own) = old
                    && mu_same(primary, Key::Rowid(row.id), own, d)?
                {
                    continue;
                }
                charge(&mut bytes, 72)?;
                hits.push(UniqueHit {
                    tree,
                    victim: SavedKey::Rowid(row.id),
                });
                continue;
            }
            mu_locator(primary, &row, &mut buf)?;
        }
        save_hit(primary, tree, old, &buf, d, hits, &mut bytes)?;
    }
    Ok(())
}

#[derive(Debug)]
pub enum Arbitration {
    Insert,
    Rejected(i32),
    Ignore,
    Update(WriteRow, WriteRow, u32),
}

#[derive(Debug)]
pub enum UpsertOutcome {
    CleanInsert,
    ConflictInsert,
    Rejected(i32),
    Ignore,
    Update(WriteRow, WriteRow, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowidAssign {
    Eager,
    Deferred,
}

pub fn decode_upsert_payload(
    p: &mut Pager,
    primary: &TreeSpec,
    t: &Table,
    id: i64,
    data: Payload,
    ticket: Ticket,
    d: &mut Decode,
) -> Result<WriteRow, Error> {
    let stepped = p.stepped;
    let now_ns = p.sql.now_ns;
    if data.first.is_none() {
        if stepped && data.total > MAX_BUFFERED_RECORD {
            return Err(Error::ResourceLimit);
        }
        let page = page_view(p, ticket)?;
        let off = data.off as u64;
        let len = data.local as u64;
        if off > page.len() as u64 || len > page.len() as u64 - off {
            return Err(Error::Corrupt);
        }
        return decode_upsert_bytes(
            primary,
            t,
            id,
            now_ns,
            &page[off as usize..(off + len) as usize],
            &mut d.left,
        );
    }
    load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
    decode_upsert_bytes(primary, t, id, now_ns, &d.bytes, &mut d.left)
}

pub fn upsert_unique_hit(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    ix: &TreeSpec,
    facts: &Evidence,
    row: &WriteRow,
    want_hint: bool,
    tmp: &mut TreeWork,
    buf: &mut Bytes,
    out_hint: &mut Option<ChangeHint>,
) -> Result<Option<WriteRow>, Error> {
    *out_hint = None;
    let UniquePrefix::Terms(n) = ix.unique else {
        return Ok(None);
    };
    if n == 0 || n as u64 > ix.slots.len() as u64 {
        return Err(Error::Corrupt);
    }
    let t = &cat.schema.tables[table.raw as usize];
    if ix.partial.is_some() {
        let mut pbuf = Bytes::new();
        if !partial_match(ix, t, row, &mut pbuf)? {
            return Ok(None);
        }
    }
    let prefix = &(&ix.slots)[..n as u64 as usize];
    for &field in prefix.iter() {
        let Field::Column(col) = field else {
            return Err(Error::Corrupt);
        };
        if matches!(row.vals[col.raw as usize], OwnedVal::Null) {
            return Ok(None);
        }
    }
    put_record(&row.vals, row.id, prefix, buf)?;
    let (hit, node, ticket) = tr_find_record(p, ix, buf, n, tmp)?;
    if !hit {
        mu_verify_miss(p, cat, table, ix, n, facts, row, buf, &mut tmp.decode)?;
        if want_hint && tr_order_is_prefix(ix, n) {
            *out_hint = tr_record_hint_of(p, ix, false, node, ticket, &tmp.path);
        }
        return Ok(None);
    }
    let depth = tmp.path.len() as u64 - 1;
    let at = tmp.path[depth as usize].page;
    let slot = tmp.path[depth as usize].child;
    let (_, data) = tr_cell_view(p, ticket, at, node, slot)?;
    let Some(d) = data else {
        return Err(Error::Corrupt);
    };
    if d.first.is_none() {
        let stepped = p.stepped;
        if stepped && d.total > MAX_BUFFERED_RECORD {
            return Err(Error::ResourceLimit);
        }
        let page = page_view(p, ticket)?;
        let off = d.off as u64;
        let len = d.local as u64;
        if off > page.len() as u64 || len > page.len() as u64 - off {
            return Err(Error::Corrupt);
        }
        buf.clear();
        buf.push_bytes(&page[off as usize..(off + len) as usize]);
    } else {
        load_payload(p, VisibilityAt::Current, d, buf)?;
    }
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    if matches!(primary.kind, TreeKind::Rowids(_)) {
        {
            let total = buf.len() as u64;
            checked_record(buf, total, &mut tmp.decode.left)
        }?;
        if tmp.decode.left.types.len() != ix.slots.len() {
            return Err(Error::Corrupt);
        }
        let last = ix.slots.len() as u64 - 1;
        if !matches!(ix.slots[last as usize], Field::Rowid) {
            return Err(Error::Corrupt);
        }
        let Val::Int(id) = rec_val(buf, &tmp.decode.left, last)? else {
            return Err(Error::Corrupt);
        };
        let (found, pnode, pticket) = tr_rowid_hit(p, primary, id, &mut tmp.path)?;
        let Some((pdata, pcell)) = found else {
            return Err(Error::Corrupt);
        };
        let victim = decode_upsert_payload(p, primary, t, id, pdata, pticket, &mut tmp.decode)?;
        put_record(&victim.vals, victim.id, &ix.slots, &mut tmp.decode.aux)?;
        let entry = buf;
        let expected = &tmp.decode.aux;
        if !mu_bytes(entry, expected)
            && !mu_certify_entry_eq(
                t,
                ix,
                expected,
                entry,
                &mut tmp.decode.left,
                &mut tmp.decode.right,
            )?
        {
            return Err(Error::Corrupt);
        }
        if want_hint {
            *out_hint = tr_rowid_hit_hint(p, primary, id, pnode, pticket, pdata, pcell, &tmp.path);
        }
        return Ok(Some(victim));
    }
    let victim = mu_resolve(p, primary, t, ix, buf, &mut tmp.decode)?;
    Ok(Some(victim))
}

pub fn arbitrate_upsert(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    plan: &UpsertPlan,
    row: &WriteRow,
    bindings: &[OwnedVal],
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<Arbitration, Error> {
    let mut key_buf = Bytes::new();
    let mut hint: Option<ChangeHint> = None;
    match arbitrate_upsert_inner(
        p,
        cat,
        table,
        plan,
        row,
        bindings,
        false,
        facts,
        tmp,
        &mut key_buf,
        &mut hint,
    )? {
        UpsertOutcome::CleanInsert => Ok(Arbitration::Insert),
        UpsertOutcome::ConflictInsert => Ok(Arbitration::Insert),
        UpsertOutcome::Rejected(rej) => Ok(Arbitration::Rejected(rej)),
        UpsertOutcome::Ignore => Ok(Arbitration::Ignore),
        UpsertOutcome::Update(stored, next, i) => Ok(Arbitration::Update(stored, next, i)),
    }
}

/// SQLite defers `STRICT` `TypeCheck` past the rowid probe in an `UPSERT` when
/// the first conflict arm handles `rules.primary` with `DO NOTHING` (including a
/// catch-all), regardless of the outer `INSERT OR ...` conflict clause.
pub fn upsert_defer_strict(
    t: &Table,
    rules: &Rules,
    primary: &TreeSpec,
    plan: &UpsertPlan,
) -> bool {
    if !mu_defer_strict(t, rules, primary, Conflict::Ignore) || plan.arms.is_empty() {
        return false;
    }
    if plan.order.is_empty() || plan.order[0] != rules.primary {
        return false;
    }
    let first = &plan.arms[0];
    matches!(first.effect, UpsertEffect::Nothing)
        && (first.unique.is_none() || first.unique == Some(rules.primary))
}

pub fn arbitrate_upsert_inner(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    plan: &UpsertPlan,
    row: &WriteRow,
    bindings: &[OwnedVal],
    defer_id: bool,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
    key_buf: &mut Bytes,
    hint: &mut Option<ChangeHint>,
) -> Result<UpsertOutcome, Error> {
    *hint = None;
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let defer_strict = upsert_defer_strict(t, rules, primary, plan);
    if defer_strict && primary.id != rules.primary {
        return Err(Error::Corrupt);
    }
    let rej = mu_precheck_row(p, t, rules, row, defer_strict)?;
    if rej != 0 {
        return Ok(UpsertOutcome::Rejected(rej));
    }
    // A hit, including one which suppresses a write, must not rely on a
    // missing, extra or misdirected index entry. Prove untrusted keys once
    // per evidence epoch; subsequent edits advance the same proof.
    if !rules.secondaries.is_empty() {
        mu_batch(p, cat, table, IndexSet::All, facts, tmp)?;
    }
    if plan.order.len() == 1 && plan.order[0] == rules.primary {
        if matches!(primary.kind, TreeKind::Rowids(_)) {
            if defer_id {
                if defer_strict {
                    strict_row(p, rules, row)?;
                }
                return Ok(UpsertOutcome::CleanInsert);
            }
            let (found, node, ticket) = tr_rowid_hit(p, primary, row.id, &mut tmp.path)?;
            let Some((data, cell)) = found else {
                if defer_strict {
                    strict_row(p, rules, row)?;
                }
                *hint = tr_rowid_miss_hint(p, primary, row.id, node, ticket, &tmp.path);
                return Ok(UpsertOutcome::CleanInsert);
            };
            // upsert_defer_strict + primary.id == rules.primary guarantee arm 0 is .Nothing for primary.
            if defer_strict {
                return Ok(UpsertOutcome::Ignore);
            }
            let Some(i) = select_upsert_tree(plan, primary.id) else {
                return Ok(UpsertOutcome::ConflictInsert);
            };
            let arm = &plan.arms[i as usize];
            if matches!(arm.effect, UpsertEffect::Nothing) {
                return Ok(UpsertOutcome::Ignore);
            }
            let stored = if p.fast_paths {
                decode_upsert_payload(p, primary, t, row.id, data, ticket, &mut tmp.decode)?
            } else {
                load_payload(p, VisibilityAt::Current, data, &mut tmp.decode.bytes)?;
                decode_upsert_bytes(
                    primary,
                    t,
                    row.id,
                    p.sql.now_ns,
                    &tmp.decode.bytes,
                    &mut tmp.decode.left,
                )?
            };
            let choice =
                apply_upsert_into(t, arm, &stored, row, bindings, live_sql(p), &mut tmp.cell)?;
            if matches!(choice, UpsertChoice::Ignore) {
                return Ok(UpsertOutcome::Ignore);
            }
            let UpsertChoice::Update(next) = choice else {
                return Err(Error::Corrupt);
            };
            if stored.id == next.id && arm.indexes.is_empty() {
                *hint = tr_rowid_hit_hint(p, primary, row.id, node, ticket, data, cell, &tmp.path);
            }
            return Ok(UpsertOutcome::Update(stored, next, i));
        }
        if p.fast_paths {
            let terms = primary.order.len() as u64 as u32;
            mu_locator(primary, row, key_buf)?;
            let (found, node, ticket) = tr_find_record(p, primary, key_buf, terms, tmp)?;
            if !found {
                *hint = tr_record_hint_of(p, primary, false, node, ticket, &tmp.path);
                return Ok(UpsertOutcome::CleanInsert);
            }
            let Some(i) = select_upsert_tree(plan, primary.id) else {
                return Ok(UpsertOutcome::ConflictInsert);
            };
            let arm = &plan.arms[i as usize];
            if matches!(arm.effect, UpsertEffect::Nothing) {
                return Ok(UpsertOutcome::Ignore);
            }
            let depth = tmp.path.len() as u64 - 1;
            let top = tmp.path[depth as usize];
            let (_, data) = tr_cell_view(p, ticket, top.page, node, top.child)?;
            let Some(d) = data else {
                return Err(Error::Corrupt);
            };
            let stored = decode_upsert_payload(p, primary, t, 0, d, ticket, &mut tmp.decode)?;
            if d.total > MAX_RETAINED - 64 {
                mu_locator(primary, &stored, &mut tmp.cell)?;
                let mut bytes = 0u64;
                charge(&mut bytes, tmp.cell.len() as u64 + 64)?;
            }
            let choice =
                apply_upsert_into(t, arm, &stored, row, bindings, live_sql(p), &mut tmp.cell)?;
            if matches!(choice, UpsertChoice::Ignore) {
                return Ok(UpsertOutcome::Ignore);
            }
            let UpsertChoice::Update(next) = choice else {
                return Err(Error::Corrupt);
            };
            if !arm.touches_pk && arm.indexes.is_empty() {
                *hint = tr_record_hint_of(p, primary, true, node, ticket, &tmp.path);
            }
            return Ok(UpsertOutcome::Update(stored, next, i));
        }
        mu_locator(primary, row, &mut tmp.cell)?;
        let key = mu_key(primary, &tmp.cell)?;
        if !mu_find(p, primary, key, &mut tmp.decode)? {
            return Ok(UpsertOutcome::CleanInsert);
        }
        let Some(i) = select_upsert_tree(plan, primary.id) else {
            return Ok(UpsertOutcome::ConflictInsert);
        };
        let arm = &plan.arms[i as usize];
        if matches!(arm.effect, UpsertEffect::Nothing) {
            return Ok(UpsertOutcome::Ignore);
        }
        let stored = decode_upsert_bytes(
            primary,
            t,
            0,
            p.sql.now_ns,
            &tmp.decode.bytes,
            &mut tmp.decode.left,
        )?;
        if tmp.decode.bytes.len() as u64 > MAX_RETAINED - 64 {
            mu_locator(primary, &stored, &mut tmp.cell)?;
            let mut bytes = 0u64;
            charge(&mut bytes, tmp.cell.len() as u64 + 64)?;
        }
        let choice = apply_upsert_into(t, arm, &stored, row, bindings, live_sql(p), &mut tmp.cell)?;
        if matches!(choice, UpsertChoice::Ignore) {
            return Ok(UpsertOutcome::Ignore);
        }
        let UpsertChoice::Update(next) = choice else {
            return Err(Error::Corrupt);
        };
        return Ok(UpsertOutcome::Update(stored, next, i));
    }
    let mut hits: Vec<UniqueHit> = Vec::new();
    let mut bytes = 0u64;
    let mut live_primary: Option<u64> = None;
    let mut saved_idx: Option<u64> = None;
    let mut saved_payload = Bytes::new();
    // Retain at most one decoded row for the earliest-arm, first-order winner (<= 4 KiB).
    let mut best_arm: Option<u32> = None;
    let mut best_hit = 0u64;
    let mut best_row: Option<WriteRow> = None;
    let mut best_bytes = 0u64;
    let mut start_oi: u64 = 0;
    if defer_strict {
        if defer_id {
            strict_row(p, rules, row)?;
            start_oi = 1;
        } else {
            let (found, _, _) = tr_rowid_hit(p, primary, row.id, &mut tmp.path)?;
            if found.is_some() {
                return Ok(UpsertOutcome::Ignore);
            } else {
                strict_row(p, rules, row)?;
                start_oi = 1;
            }
        }
    }
    for oi in start_oi..plan.order.len() as u64 {
        let tree = plan.order[oi as usize];
        let spec = &cat.trees[tree.raw as usize];
        let is_last = oi + 1 == plan.order.len() as u64;
        live_primary = None;
        if tree == primary.id {
            if matches!(primary.kind, TreeKind::Rowids(_)) {
                if defer_id {
                    continue;
                }
                let Some(data) = tr_rowid_path(p, primary, row.id, &mut tmp.path)? else {
                    continue;
                };
                charge(&mut bytes, 72)?;
                trim_upsert_cache(
                    bytes,
                    &mut best_row,
                    &mut best_bytes,
                    &mut saved_idx,
                    &mut saved_payload,
                );
                let idx = hits.len() as u64;
                hits.push(UniqueHit {
                    tree,
                    victim: SavedKey::Rowid(row.id),
                });
                if let Some(a) = select_upsert_tree(plan, tree)
                    && arm_beats(best_arm, a)
                {
                    best_arm = Some(a);
                    best_hit = idx;
                    best_row = None;
                    best_bytes = 0;
                    saved_idx = None;
                    saved_payload.clear();
                    if matches!(plan.arms[a as usize].effect, UpsertEffect::Assign(..)) {
                        if is_last {
                            load_payload(p, VisibilityAt::Current, data, &mut tmp.decode.bytes)?;
                            live_primary = Some(idx);
                        } else if data.total <= UPSERT_ROW_CACHE_CAP
                            && data.total <= MAX_RETAINED - bytes
                        {
                            load_payload(p, VisibilityAt::Current, data, &mut saved_payload)?;
                            saved_idx = Some(idx);
                        }
                    }
                }
            } else {
                mu_locator(primary, row, &mut tmp.cell)?;
                let key = mu_key(primary, &tmp.cell)?;
                if !mu_find(p, primary, key, &mut tmp.decode)? {
                    continue;
                }
                let stored = decode_upsert_bytes(
                    primary,
                    t,
                    0,
                    p.sql.now_ns,
                    &tmp.decode.bytes,
                    &mut tmp.decode.left,
                )?;
                mu_locator(primary, &stored, &mut tmp.cell)?;
                let loc = mu_key(primary, &tmp.cell)?;
                charge(&mut bytes, tmp.cell.len() as u64 + 64)?;
                trim_upsert_cache(
                    bytes,
                    &mut best_row,
                    &mut best_bytes,
                    &mut saved_idx,
                    &mut saved_payload,
                );
                let idx = hits.len() as u64;
                hits.push(UniqueHit {
                    tree,
                    victim: save_key(loc),
                });
                let _ = cache_upsert_winner(
                    plan,
                    tree,
                    idx,
                    bytes,
                    stored,
                    &mut best_arm,
                    &mut best_hit,
                    &mut best_row,
                    &mut best_bytes,
                );
            }
            *hint = None;
        } else {
            let mut cand_hint: Option<ChangeHint> = None;
            let found_opt = if p.fast_paths {
                upsert_unique_hit(
                    p,
                    cat,
                    table,
                    spec,
                    facts,
                    row,
                    is_last,
                    tmp,
                    key_buf,
                    &mut cand_hint,
                )?
            } else {
                mu_unique_hit(
                    p,
                    cat,
                    table,
                    spec,
                    facts,
                    row,
                    &mut tmp.decode,
                    &mut tmp.cell,
                )?
            };
            let Some(found) = found_opt else {
                if is_last && hits.is_empty() {
                    *hint = cand_hint;
                }
                continue;
            };
            let idx = hits.len() as u64;
            if matches!(primary.kind, TreeKind::Rowids(_)) {
                charge(&mut bytes, 72)?;
                trim_upsert_cache(
                    bytes,
                    &mut best_row,
                    &mut best_bytes,
                    &mut saved_idx,
                    &mut saved_payload,
                );
                hits.push(UniqueHit {
                    tree,
                    victim: SavedKey::Rowid(found.id),
                });
                if cache_upsert_winner(
                    plan,
                    tree,
                    idx,
                    bytes,
                    found,
                    &mut best_arm,
                    &mut best_hit,
                    &mut best_row,
                    &mut best_bytes,
                ) {
                    saved_idx = None;
                    saved_payload.clear();
                    *hint = if is_last { cand_hint } else { None };
                } else {
                    *hint = None;
                }
            } else {
                mu_locator(primary, &found, &mut tmp.cell)?;
                let loc = mu_key(primary, &tmp.cell)?;
                charge(&mut bytes, tmp.cell.len() as u64 + 64)?;
                trim_upsert_cache(
                    bytes,
                    &mut best_row,
                    &mut best_bytes,
                    &mut saved_idx,
                    &mut saved_payload,
                );
                hits.push(UniqueHit {
                    tree,
                    victim: save_key(loc),
                });
                let _ = cache_upsert_winner(
                    plan,
                    tree,
                    idx,
                    bytes,
                    found,
                    &mut best_arm,
                    &mut best_hit,
                    &mut best_row,
                    &mut best_bytes,
                );
                *hint = None;
            }
        }
    }
    if hits.is_empty() {
        return Ok(UpsertOutcome::CleanInsert);
    }
    let Some(i) = select_upsert(plan, &hits) else {
        *hint = None;
        return Ok(UpsertOutcome::ConflictInsert);
    };
    let arm = &plan.arms[i as usize];
    if matches!(arm.effect, UpsertEffect::Nothing) {
        *hint = None;
        return Ok(UpsertOutcome::Ignore);
    }
    let mut pick_opt: Option<u64> = None;
    for j in 0..hits.len() as u64 {
        if let Some(id) = arm.unique
            && id != hits[j as usize].tree
        {
            continue;
        }
        pick_opt = Some(j);
        break;
    }
    let Some(pick) = pick_opt else {
        return Err(Error::Corrupt);
    };
    if !(best_arm == Some(i) && best_hit == pick) {
        best_row = None;
        *hint = None;
    }
    if best_row.is_none() {
        *hint = None;
    }
    let stored = match best_row {
        Some(r) => r,
        None => match &hits[pick as usize].victim {
            SavedKey::Rowid(n) => {
                if live_primary == Some(pick) {
                    decode_upsert_bytes(
                        primary,
                        t,
                        *n,
                        p.sql.now_ns,
                        &tmp.decode.bytes,
                        &mut tmp.decode.left,
                    )?
                } else if saved_idx == Some(pick) {
                    decode_upsert_bytes(
                        primary,
                        t,
                        *n,
                        p.sql.now_ns,
                        &saved_payload,
                        &mut tmp.decode.left,
                    )?
                } else {
                    mu_load(p, primary, t, Key::Rowid(*n), &mut tmp.decode)?
                }
            }
            SavedKey::Record(b, n) => mu_load(p, primary, t, Key::Record(b, *n), &mut tmp.decode)?,
        },
    };
    let choice = apply_upsert_into(t, arm, &stored, row, bindings, live_sql(p), &mut tmp.cell)?;
    if matches!(choice, UpsertChoice::Ignore) {
        *hint = None;
        return Ok(UpsertOutcome::Ignore);
    }
    let UpsertChoice::Update(next) = choice else {
        return Err(Error::Corrupt);
    };
    if !(matches!(primary.kind, TreeKind::Rowids(_))
        && stored.id == next.id
        && arm.indexes.is_empty())
    {
        *hint = None;
    }
    Ok(UpsertOutcome::Update(stored, next, i))
}

pub fn submit_upsert_checked(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    indexes: IndexSet<'_>,
    returning: &Option<Query>,
    change: RowChange,
    hint: &Option<ChangeHint>,
    facts: &mut Evidence,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    work.conflicts.clear();
    if cat.epoch != p.schema_epoch {
        return Err(Error::Corrupt);
    }
    let inserted = matches!(change, RowChange::Insert(_));
    let inserted_id: i64 = if let RowChange::Insert(r) = &change {
        r.id
    } else {
        0
    };
    let t = &cat.schema.tables[table.raw as usize];
    if let Some(q) = returning {
        if header && work.affected == 0 {
            put_header(q, out)?;
        }
        match &change {
            RowChange::Insert(r) => {
                note_live_last(p, t, r.id);
                {
                    let sql = live_sql(p);
                    mu_return(&mut p.work, t, q, r, &mut work.val_buf.bytes, out, sql)
                }?;
            }
            RowChange::Update(_, r) => {
                let sql = live_sql(p);
                mu_return(&mut p.work, t, q, r, &mut work.val_buf.bytes, out, sql)
            }?,
            RowChange::Delete(r) => {
                let sql = live_sql(p);
                mu_return(&mut p.work, t, q, r, &mut work.val_buf.bytes, out, sql)
            }?,
        }
    }
    apply_checked_hinted(
        p, cat, table, indexes, facts, &change, hint, false, work, tmp,
    )?;
    if inserted {
        note_live_last(p, t, inserted_id);
    };
    Ok(())
}

pub fn mu_upsert(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    plan: &UpsertPlan,
    mode: Conflict,
    returning: &Option<Query>,
    mut row: WriteRow,
    assign: RowidAssign,
    src: DmlInput<'_>,
    facts: &mut Evidence,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    let defer_id = matches!(assign, RowidAssign::Deferred);
    let bindings = match src {
        DmlInput::Script => &[],
        DmlInput::Prepared(values, _) => values,
    };
    let mut hint: Option<ChangeHint> = None;
    let action = arbitrate_upsert_inner(
        p,
        cat,
        table,
        plan,
        &row,
        bindings,
        defer_id,
        facts,
        tmp,
        &mut work.key_buf.bytes,
        &mut hint,
    )?;
    match action {
        UpsertOutcome::Rejected(rej) => {
            if mode != Conflict::Ignore {
                fail_constraint(p, rej)?;
            }
            p.err_ext = 0;
            Ok(())
        }
        UpsertOutcome::Ignore => {
            p.err_ext = 0;
            Ok(())
        }
        UpsertOutcome::CleanInsert => {
            if defer_id {
                let rules = &cat.tables[table.raw as usize];
                row.id = mu_next_id(
                    p,
                    &cat.trees[rules.primary.raw as usize],
                    &cat.schema.tables[table.raw as usize].name,
                    &mut tmp.decode,
                )?;
                if matches!(src, DmlInput::Prepared(..)) || !rules.defaults.is_empty() {
                    write_budget(cat, rules, &row, IndexSet::All)?;
                }
            }
            submit_upsert_checked(
                p,
                cat,
                table,
                IndexSet::All,
                returning,
                RowChange::Insert(row),
                &hint,
                facts,
                work,
                tmp,
                header,
                out,
            )
        }
        UpsertOutcome::ConflictInsert => {
            if defer_id {
                let rules = &cat.tables[table.raw as usize];
                row.id = mu_next_id(
                    p,
                    &cat.trees[rules.primary.raw as usize],
                    &cat.schema.tables[table.raw as usize].name,
                    &mut tmp.decode,
                )?;
                if matches!(src, DmlInput::Prepared(..)) || !rules.defaults.is_empty() {
                    write_budget(cat, rules, &row, IndexSet::All)?;
                }
            }
            mu_submit(
                p,
                cat,
                table,
                IndexSet::All,
                mode,
                returning,
                RowChange::Insert(row),
                facts,
                work,
                tmp,
                header,
                out,
            )
        }
        UpsertOutcome::Update(stored, next, i) => {
            let arm = &plan.arms[i as usize];
            let rules = &cat.tables[table.raw as usize];
            let indexes: IndexSet<'_> = IndexSet::Selected(&arm.indexes);
            if matches!(src, DmlInput::Prepared(..)) || !rules.defaults.is_empty() {
                write_budget(cat, rules, &next, IndexSet::All)?;
            }
            let primary = &cat.trees[rules.primary.raw as usize];
            let same_pk = if matches!(primary.kind, TreeKind::Rowids(_)) {
                stored.id == next.id
            } else {
                !arm.touches_pk
            };
            if arm.indexes.is_empty() && same_pk {
                work.conflicts.clear();
                if cat.epoch != p.schema_epoch {
                    return Err(Error::Corrupt);
                }
                let rej = {
                    let sql = live_sql(p);
                    mu_accepts(p, &cat.schema.tables[table.raw as usize], rules, &next, sql)
                }?;
                if rej != 0 {
                    fail_constraint(p, rej)?;
                }
                submit_upsert_checked(
                    p,
                    cat,
                    table,
                    indexes,
                    returning,
                    RowChange::Update(stored, next),
                    &hint,
                    facts,
                    work,
                    tmp,
                    header,
                    out,
                )
            } else {
                // DO UPDATE always uses statement ABORT, irrespective of the enclosing INSERT.
                mu_submit(
                    p,
                    cat,
                    table,
                    indexes,
                    Conflict::Abort,
                    returning,
                    RowChange::Update(stored, next),
                    facts,
                    work,
                    tmp,
                    header,
                    out,
                )
            }
        }
    }
}
