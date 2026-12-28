use crate::*;

#[derive(Debug)]
pub struct ActionJob {
    pub rule: RuleKey,
    pub child: SavedKey,
    pub change: Option<WriteRow>,
}

pub fn assigned_field(t: &Table, assigned: &[Target], col: ColumnId) -> bool {
    for &target in assigned.iter() {
        if target == Target::Column(col)
            || (matches!(target, Target::Rowid) && t.rowid_alias == Some(col.raw))
        {
            return true;
        }
    }
    false
}

pub fn assigned_reference(t: &Table, assigned: &[Target], rule: &ReferenceRule) -> bool {
    let changed = generated_closure(t, assigned);
    for &col in rule.columns.iter() {
        if (col.raw as u64) < changed.len() as u64 && changed[col.raw as u64 as usize] {
            return true;
        }
    }
    false
}

pub fn assigned_parent(t: &Table, assigned: &[Target], rule: &ReferenceRule) -> bool {
    let changed = generated_closure(t, assigned);
    for i in 0..t.cols.len() as u64 {
        if i >= changed.len() as u64 || !changed[i as usize] {
            continue;
        }
        if rule.parent_columns.is_empty() && t.cols[i as usize].pk {
            return true;
        }
        for name in rule.parent_columns.iter() {
            if name_eq(name, &t.cols[i as usize].name) {
                return true;
            }
        }
    }
    false
}

/// Cross-table mismatches are DML errors, not database-open or CREATE
/// errors. Do not bind an unrelated column update to a missing parent.
pub fn validate_event(
    cat: &Catalog,
    table: TableId,
    verb: RowVerb,
    assigned: &[Target],
    multi_write: bool,
) -> Result<(), Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let t = &cat.schema.tables[table.raw as usize];
    for rule in objects.references.iter() {
        if rule.resolved.is_some() {
            continue;
        }
        if rule.owner == table && (verb != RowVerb::Update || assigned_reference(t, assigned, rule))
        {
            return Err(Error::Sql(0));
        }
        if !name_eq(&t.name, &rule.parent_name) {
            continue;
        }
        if verb == RowVerb::Insert && !multi_write && rule.timing != RefTime::Deferred {
            continue;
        }
        if verb == RowVerb::Update && !assigned_parent(t, assigned, rule) {
            continue;
        }
        return Err(Error::Sql(0));
    }
    Ok(())
}

/// A single INSERT without a possible delete need not look up the
/// immediate children of the target. A multi-row INSERT does. Cacheable
/// text programs share their header across VALUES lists of different sizes.
pub fn multiple_tuples(sql: &[u8], ins: &InsertProgram) -> bool {
    if !matches!(ins.input, InsertSource::Values) {
        return matches!(ins.input, InsertSource::Select(_));
    }
    if sql.is_empty() {
        return ins.tuples.fields.len() > ins.targets.len();
    }
    let mut t = lex_at(sql, tok_after(ss_source(sql)));
    let mut depth = 0u64;
    while t.kind != TK_END && t.kind != TK_BAD {
        if tok_punct(sql, t, b'(') {
            depth += 1;
        }
        if tok_punct(sql, t, b')') {
            if depth == 0 {
                return true;
            }
            depth -= 1;
            if depth == 0 {
                return tok_punct(sql, lex_at(sql, tok_after(t)), b',');
            }
        }
        t = lex_at(sql, tok_after(t));
    }
    true
}

/// The possible DELETE edge depends on the assigned keys, not merely the
/// presence of a REPLACE clause. A non-key UPDATE must not be rejected for
/// an unrelated broken DELETE trigger or foreign key. INSERT supplies
/// defaults for omitted fields; only an omitted rowid is always fresh.
pub fn may_replace(cat: &Catalog, table: TableId, verb: RowVerb, assigned: &[Target]) -> bool {
    if verb == RowVerb::Delete {
        return false;
    }
    let t = &cat.schema.tables[table.raw as usize];
    if verb == RowVerb::Insert && t.without_rowid {
        return true;
    }
    for &target in assigned.iter() {
        if matches!(target, Target::Rowid)
            || matches!(target, Target::Column(ci) if t.without_rowid && t.cols[ci.raw as usize].pk)
        {
            return true;
        }
    }
    let changed = generated_closure(t, assigned);
    for &id in cat.tables[table.raw as usize].secondaries.iter() {
        let ix = &cat.trees[id.raw as usize];
        let UniquePrefix::Terms(n) = ix.unique else {
            continue;
        };
        if verb == RowVerb::Insert {
            return true;
        }
        for i in 0..n as u64 {
            if let Field::Column(ci) = ix.slots[i as usize]
                && changed[ci.raw as u64 as usize]
            {
                return true;
            }
        }
        if let Some(pq) = &ix.partial {
            for c in 0..t.cols.len() as u64 {
                if changed[c as usize] && query_reads_col(pq, c as u32) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn validate_references(cat: &Catalog, prog: &Program, sql: &[u8]) -> Result<(), Error> {
    match &prog.body {
        ProgramBody::Select(_) => Ok(()),
        ProgramBody::Insert(ins) => {
            let ChangeTarget::Table(table) = ins.target else {
                return Ok(());
            };
            let needs_delete = ins.policy == Some(ConflictPolicy::Replace)
                && may_replace(cat, table, RowVerb::Insert, &ins.targets);
            validate_event(
                cat,
                table,
                RowVerb::Insert,
                &[],
                needs_delete || multiple_tuples(sql, ins),
            )?;
            if let Some(plan) = &ins.upsert {
                for arm in plan.arms.iter() {
                    if let UpsertEffect::Assign(cols, _, _) = &arm.effect {
                        validate_event(cat, table, RowVerb::Update, cols, false)?;
                    }
                }
            };
            Ok(())
        }
        ProgramBody::Update(m) => {
            let ChangeTarget::Table(t) = m.target else {
                return Ok(());
            };
            validate_event(cat, t, RowVerb::Update, &m.targets, false)?;
            if m.policy == Some(ConflictPolicy::Replace)
                && may_replace(cat, t, RowVerb::Update, &m.targets)
            {
                validate_event(cat, t, RowVerb::Delete, &[], false)?;
            };
            Ok(())
        }
        ProgramBody::Delete(m) => {
            if let ChangeTarget::Table(t) = m.target {
                validate_event(cat, t, RowVerb::Delete, &[], false)?;
            };
            Ok(())
        }
    }
}

pub fn parent_value(t: &Table, row: &WriteRow, target: Target) -> OwnedVal {
    match target {
        Target::Rowid => OwnedVal::Int(row.id),
        Target::Column(ci) => reference_value(t, row, ci),
    }
}

pub fn same_parent(t: &Table, key: &ParentKey, old: &WriteRow, next: &WriteRow) -> bool {
    for &pair in key.pairs.iter() {
        let a = parent_value(t, old, pair.parent);
        let b = parent_value(t, next, pair.parent);
        if !matches!(compare_owned(&a, &b, pair.coll), Ordering::Equal) {
            return false;
        }
    }
    true
}

pub fn matches_parent(
    cat: &Catalog,
    rule: &ReferenceRule,
    key: &ParentKey,
    parent: &WriteRow,
    child: &WriteRow,
) -> bool {
    if exempt(rule, child) {
        return false;
    }
    for &pair in key.pairs.iter() {
        let a = parent_value(
            &cat.schema.tables[key.table.raw as usize],
            parent,
            pair.parent,
        );
        let b = reference_operand(&cat.schema.tables[rule.owner.raw as usize], child, pair);
        if !matches!(compare_owned(&a, &b, pair.coll), Ordering::Equal) {
            return false;
        }
    }
    true
}

/// Four typed fields, never a page coordinate or a borrowed record. A
/// clustered child has a BLOB prefix and its exact term count instead
/// of an integer rowid. Every nested span starts above its caller's.
pub fn queue_action(
    w: &mut Workspace,
    jobs: &mut ScopedRows,
    id: RuleKey,
    saved: SavedKey,
) -> Result<(), Error> {
    let mut fields: Vec<OwnedVal> = vec![
        OwnedVal::Int(id.owner.rowid),
        OwnedVal::Int(id.ordinal as i64),
    ];
    match saved {
        SavedKey::Rowid(n) => {
            fields.push(OwnedVal::Int(0));
            fields.push(OwnedVal::Int(n));
        }
        SavedKey::Record(b, n) => {
            fields.push(OwnedVal::Int(n as i64));
            fields.push(OwnedVal::Blob(b));
        }
    }
    let mut buf = Bytes::new();
    buffer_record(&fields, &mut buf)?;
    spool_row(w, &mut jobs.spool, &buf)?;
    jobs.count += 1;
    Ok(())
}

pub fn next_action(
    p: &mut Pager,
    cat: &Catalog,
    jobs: &mut ScopedRows,
) -> Result<Option<ActionJob>, Error> {
    let mut buf = Bytes::new();
    if !spool_take(&mut p.work, &mut jobs.spool, &mut buf, MAX_BUFFERED_RECORD)? {
        if jobs.count != 0 {
            return Err(Error::Corrupt);
        }
        return Ok(None);
    }
    if jobs.count == 0 || jobs.width != 4 {
        return Err(Error::Corrupt);
    }
    jobs.count -= 1;
    let mut fields: Vec<OwnedVal> = Vec::new();
    decode_owned(&buf, 5, &mut fields)?;
    if fields.len() != 4 {
        return Err(Error::Corrupt);
    }
    let OwnedVal::Int(rowid) = fields[0] else {
        return Err(Error::Corrupt);
    };
    let OwnedVal::Int(ordinal) = fields[1] else {
        return Err(Error::Corrupt);
    };
    let OwnedVal::Int(terms) = fields[2] else {
        return Err(Error::Corrupt);
    };
    if ordinal < 0 || ordinal > 0xffff_ffff || terms < 0 {
        return Err(Error::Corrupt);
    }
    let rule = RuleKey {
        owner: ObjectRef { rowid },
        ordinal: ordinal as u32,
    };
    let table = object_table(cat, rule.owner)?;
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let child = if matches!(primary.kind, TreeKind::Rowids(_)) {
        if terms != 0 {
            return Err(Error::Corrupt);
        }
        let OwnedVal::Int(n) = fields[3] else {
            return Err(Error::Corrupt);
        };
        SavedKey::Rowid(n)
    } else {
        if terms as u64 != primary.order.len() as u64 {
            return Err(Error::Corrupt);
        }
        let OwnedVal::Blob(raw) = std::mem::replace(&mut fields[3], OwnedVal::Null) else {
            return Err(Error::Corrupt);
        };
        SavedKey::Record(raw, terms as u32)
    };
    Ok(Some(ActionJob {
        rule,
        child,
        change: None,
    }))
}

pub fn reference_action_for(verb: RowVerb, rule: &ReferenceRule) -> RefAction {
    if verb == RowVerb::Delete {
        rule.remove
    } else {
        rule.update
    }
}

pub fn same_locator(primary: &TreeSpec, a: &WriteRow, b: &WriteRow) -> Result<bool, Error> {
    if matches!(primary.kind, TreeKind::Rowids(_)) {
        return Ok(a.id == b.id);
    }
    let mut x = Bytes::new();
    let mut y = Bytes::new();
    mu_locator(primary, a, &mut x)?;
    mu_locator(primary, b, &mut y)?;
    Ok(mu_bytes(&x, &y))
}

pub fn fk_term_seek_val(
    tref: TableRef<'_>,
    parent: &Table,
    old: &WriteRow,
    key: &ParentKey,
    col: ColumnId,
    coll: Collation,
) -> Option<OwnedVal> {
    if matches!(coll, Collation::Unknown)
        || col.raw as u64 >= tref.cols.len() as u64
        || tref.cols[col.raw as usize].generated_virtual
    {
        return None;
    }
    let caff = column_affinity(tref, col.raw);
    for &pair in key.pairs.iter() {
        if pair.child != col || pair.coll != coll {
            continue;
        }
        let pv = parent_value(parent, old, pair.parent);
        let ok_aff = (matches!(pv, OwnedVal::Text(_))
            && matches!(caff, Affinity::Text)
            && matches!(pair.affinity, Affinity::Text))
            || (matches!(pv, OwnedVal::Int(_))
                && matches!(caff, Affinity::Integer)
                && matches!(pair.affinity, Affinity::Integer));
        if ok_aff {
            return Some(pv);
        }
    }
    None
}

pub fn fk_spec_prefix_vals(
    spec: &TreeSpec,
    tref: TableRef<'_>,
    parent: &Table,
    old: &WriteRow,
    key: &ParentKey,
) -> Vec<OwnedVal> {
    let mut vals: Vec<OwnedVal> = Vec::new();
    for idx in 0..spec.order.len() as u64 {
        let term = spec.order[idx as usize];
        if term.field as u64 != idx || matches!(term.coll, Collation::Unknown) {
            break;
        }
        if idx >= spec.slots.len() as u64 {
            break;
        }
        let Field::Column(col) = spec.slots[idx as usize] else {
            break;
        };
        if is_rowid_col(tref, col.raw) {
            break;
        }
        let Some(pv) = fk_term_seek_val(tref, parent, old, key, col, term.coll) else {
            break;
        };
        vals.push(pv);
    }
    vals
}

/// Queue incoming foreign-key actions for `old` on `rule.owner`. Prefers an
/// authoritative `WITHOUT ROWID` child primary-key prefix first, else a
/// non-partial child secondary index certified once via `mu_certify_index`
/// (preserving fail-closed `Error.Corrupt` on missing/corrupt index entries),
/// falling back to a full child-primary scan only when no eligible index exists.
pub fn collect_actions(
    p: &mut Pager,
    cat: &Catalog,
    event: &EventFrame,
    rule: &ReferenceRule,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
    jobs: &mut ScopedRows,
) -> Result<(), Error> {
    let Some(old) = &event.old else {
        return Ok(());
    };
    let Some(key) = &rule.resolved else {
        return Ok(());
    };
    if table_object(cat, key.table)? != event.target {
        return Ok(());
    }
    let t = &cat.schema.tables[rule.owner.raw as usize];
    let parent = &cat.schema.tables[key.table.raw as usize];
    if let Some(next) = &event.new
        && same_parent(parent, key, old, next)
    {
        return Ok(());
    }
    if !key.pairs.is_empty() {
        for &pair in key.pairs.iter() {
            if matches!(parent_value(parent, old, pair.parent), OwnedVal::Null) {
                return Ok(());
            }
        }
    }
    let id = rule_key(cat, rule)?;
    let primary = &cat.trees[cat.tables[rule.owner.raw as usize].primary.raw as usize];
    let mut d = decode_new();
    let tref = writable_ref(t);
    let self_next = rule.owner == key.table
        && (match &event.new {
            Some(next) => matches_parent(cat, rule, key, old, next),
            None => false,
        });
    // 1. Authoritative WITHOUT ROWID clustered primary-key prefix seek.
    if t.without_rowid && !key.pairs.is_empty() {
        let pk_vals = fk_spec_prefix_vals(primary, tref, parent, old, key);
        if !pk_vals.is_empty() && !mu_tree_prefix_has_mixed_affinity(p, primary, &pk_vals, &mut d)?
        {
            let nterms = pk_vals.len() as u64 as u32;
            let mut prefix = Bytes::new();
            put_record(&pk_vals, 0, &[], &mut prefix)?;
            let defaults = ss_defaults_at(t, p.sql.now_ns)?;
            let mut old_loc = Bytes::new();
            let mut cur_loc = Bytes::new();
            if self_next {
                mu_locator(primary, old, &mut old_loc)?;
            }
            let mut self_queued = false;
            let mut pc = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
            let mut pat = seek(
                p,
                primary,
                &mut pc,
                Key::Record(&prefix, nterms),
                BoundKind::Lower,
                &mut d,
            )?;
            while let Some(pos) = pat {
                let data = payload_at(p, primary, &pc, pos)?;
                load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
                let ord = compare_split(
                    primary,
                    &d.bytes,
                    &prefix,
                    nterms,
                    &mut d.left,
                    &mut d.right,
                )?;
                if matches!(ord, Ordering::Greater) {
                    break;
                }
                if matches!(ord, Ordering::Less) {
                    return Err(Error::Corrupt);
                }
                let child = mu_decode(primary, t, &defaults, 0, &mut d)?;
                if rule.owner == key.table && same_locator(primary, old, &child)? {
                    if self_next && !self_queued {
                        if let Some(next) = &event.new {
                            queue_action(&mut p.work, jobs, id, child_locator(primary, next)?)?;
                        }
                        self_queued = true;
                    }
                } else {
                    if self_next && !self_queued {
                        mu_locator(primary, &child, &mut cur_loc)?;
                        if matches!(
                            compare_record(
                                primary,
                                &cur_loc,
                                &old_loc,
                                primary.order.len() as u64 as u32,
                                &mut d
                            )?,
                            Ordering::Greater
                        ) {
                            if let Some(next) = &event.new {
                                queue_action(&mut p.work, jobs, id, child_locator(primary, next)?)?;
                            }
                            self_queued = true;
                        }
                    }
                    if matches_parent(cat, rule, key, old, &child) {
                        queue_action(&mut p.work, jobs, id, child_locator(primary, &child)?)?;
                    }
                }
                pat = advance(p, primary, &mut pc, &mut d)?;
            }
            if self_next
                && !self_queued
                && let Some(next) = &event.new
            {
                queue_action(&mut p.work, jobs, id, child_locator(primary, next)?)?;
            }
            return Ok(());
        }
    }
    // 2. Child secondary-index prefix seek (certified once when !facts.trusted).
    if !key.pairs.is_empty() {
        let mut best_tree: Option<TreeId> = None;
        let mut best_vals: Vec<OwnedVal> = Vec::new();
        let mut best_len = 0u64;
        for &tree in cat.tables[rule.owner.raw as usize].secondaries.iter() {
            let ix = &cat.trees[tree.raw as usize];
            if ix.partial.is_some() || ix.slots.is_empty() || ix.order.is_empty() {
                continue;
            }
            let vals = fk_spec_prefix_vals(ix, tref, parent, old, key);
            if vals.is_empty() {
                continue;
            }
            let ordered = vals.len() == 1 && mu_index_rowid_ordered(primary, ix);
            if !ordered && jobs.spool.span.is_some() {
                continue;
            }
            if vals.len() as u64 > best_len {
                best_len = vals.len() as u64;
                best_tree = Some(tree);
                best_vals = vals;
            }
        }
        if let Some(tree) = best_tree {
            let ix = &cat.trees[tree.raw as usize];
            if !facts.trusted && !mu_coverage_exact(cat, p, facts, ix) {
                mu_certify_index(p, cat, rule.owner, ix, facts, tmp)?;
            }
            if !mu_tree_prefix_has_mixed_affinity(p, ix, &best_vals, &mut d)? {
                let ordered = best_vals.len() == 1 && mu_index_rowid_ordered(primary, ix);
                let mut self_queued = false;
                let nterms = best_vals.len() as u64 as u32;
                let mut prefix = Bytes::new();
                put_record(&best_vals, 0, &[], &mut prefix)?;
                let mut ic = open_cursor(p, ix, VisibilityAt::Current, Direction::Asc);
                let mut iat = seek(
                    p,
                    ix,
                    &mut ic,
                    Key::Record(&prefix, nterms),
                    BoundKind::Lower,
                    &mut d,
                )?;
                let mut ebuf = Bytes::new();
                let sort_floor = p.work.spool_top;
                let mut sorter = sort_new(StreamKind::BuildKeys);
                let mut kbuf = Bytes::new();
                let mut sorted_count = 0u64;
                while let Some(pos) = iat {
                    let data = payload_at(p, ix, &ic, pos)?;
                    load_payload(p, VisibilityAt::Current, data, &mut ebuf)?;
                    let ord = compare_record(ix, &ebuf, &prefix, nterms, &mut d)?;
                    if matches!(ord, Ordering::Greater) {
                        break;
                    }
                    if matches!(ord, Ordering::Less) {
                        return Err(Error::Corrupt);
                    }
                    let child = mu_resolve(p, primary, t, ix, &ebuf, &mut d)?;
                    if rule.owner == key.table && same_locator(primary, old, &child)? {
                        if ordered && self_next && !self_queued {
                            if let Some(next) = &event.new {
                                queue_action(&mut p.work, jobs, id, child_locator(primary, next)?)?;
                            }
                            self_queued = true;
                        }
                    } else if ordered {
                        if self_next && !self_queued && child.id > old.id {
                            if let Some(next) = &event.new {
                                queue_action(&mut p.work, jobs, id, child_locator(primary, next)?)?;
                            }
                            self_queued = true;
                        }
                        if matches_parent(cat, rule, key, old, &child) {
                            queue_action(&mut p.work, jobs, id, child_locator(primary, &child)?)?;
                        }
                    } else if matches_parent(cat, rule, key, old, &child) {
                        mu_locator(primary, &child, &mut kbuf)?;
                        sort_add(
                            &mut p.work,
                            &mut sorter,
                            cat,
                            primary.id,
                            ChangeKind::Add,
                            sorted_count,
                            &kbuf,
                        )?;
                        sorted_count += 1;
                    }
                    iat = advance(p, ix, &mut ic, &mut d)?;
                }
                if ordered {
                    if self_next
                        && !self_queued
                        && let Some(next) = &event.new
                    {
                        queue_action(&mut p.work, jobs, id, child_locator(primary, next)?)?;
                    }
                } else {
                    if self_next {
                        mu_locator(primary, old, &mut kbuf)?;
                        sort_add(
                            &mut p.work,
                            &mut sorter,
                            cat,
                            primary.id,
                            ChangeKind::Replace,
                            sorted_count,
                            &kbuf,
                        )?;
                        sorted_count += 1;
                    }
                    if sorted_count > 0 {
                        let mut left = sorted_count;
                        sort_seal(&mut p.work, &mut sorter, cat)?;
                        while let Some(item) = sort_next(&mut p.work, &mut sorter, &mut kbuf)? {
                            if left == 0 {
                                return Err(Error::Corrupt);
                            }
                            left -= 1;
                            if matches!(item.kind, ChangeKind::Replace) {
                                if let Some(next) = &event.new {
                                    queue_action(
                                        &mut p.work,
                                        jobs,
                                        id,
                                        child_locator(primary, next)?,
                                    )?;
                                }
                            } else {
                                let saved = save_key(mu_key(primary, &kbuf)?);
                                queue_action(&mut p.work, jobs, id, saved)?;
                            }
                        }
                        if left != 0 {
                            return Err(Error::Corrupt);
                        }
                        if jobs.spool.span.is_none() {
                            rewind_spool(&mut p.work, sort_floor);
                        }
                    }
                }
                return Ok(());
            }
        }
    }
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut at = first(p, primary, &mut c)?;
    while let Some(pos) = at {
        let child = mu_at(p, primary, t, &defaults, &c, pos, &mut d)?;
        if rule.owner == key.table && same_locator(primary, old, &child)? {
            if let Some(next) = &event.new
                && matches_parent(cat, rule, key, old, next)
            {
                queue_action(&mut p.work, jobs, id, child_locator(primary, next)?)?;
            }
        } else if matches_parent(cat, rule, key, old, &child) {
            queue_action(&mut p.work, jobs, id, child_locator(primary, &child)?)?;
        }
        at = advance(p, primary, &mut c, &mut d)?;
    }
    Ok(())
}

/// Pay an existing obligation on delete or rekey, and transfer it if
/// the child remains invalid. An unrelated update of a pre-existing bad
/// row does not create a new obligation.
pub fn child_effect(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    event: &EventFrame,
    facts: &Evidence,
    state: &mut RuleState,
    d: &mut Decode,
) -> Result<(), Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let t = &cat.schema.tables[table.raw as usize];
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    for rule in objects.references.iter() {
        if let Some(key) = &rule.resolved
            && key.table == table
            && state.log.live.len() > 0
            && let Some(next) = &event.new
        {
            note_parent_repair(cat, rule, key, &event.old, next, state)?;
        }
        if rule.owner != table {
            continue;
        }
        let id = RuleKey {
            owner: event.target,
            ordinal: rule.ordinal,
        };
        let mut recheck =
            event.verb == RowVerb::Insert || assigned_reference(t, &event.assigned, rule);
        if let Some(old) = &event.old
            && state.log.live.len() > 0
        {
            let prev = Violation {
                rule: id,
                child: child_locator(primary, old)?,
                overridden: false,
            };
            if debt_active(&state.log, &prev) {
                if rule.timing == RefTime::Immediate && !state.defer_all {
                    let key = violation_key(&prev);
                    let Some(pos) = state
                        .log
                        .live
                        .index_of_slice_opt(&key)
                        .ok_or(NotFound {})
                        .ok()
                    else {
                        return Err(Error::Corrupt);
                    };
                    let at = state.log.live.values[pos as usize];
                    if let DebtDelta::Open(item) = &state.log.changes[at as usize]
                        && item.overridden
                    {
                        fail_constraint(p, EXT_CONSTRAINT_FOREIGNKEY)?;
                    }
                }
                resolve_debt(&mut state.log, prev)?;
                recheck = true;
            }
        }
        if recheck
            && let Some(row) = &event.new
            && foreign_missing(p, cat, rule, row, facts, d, true)?
        {
            let overridden = state.defer_all && rule.timing == RefTime::Immediate;
            let immediate = !state.defer_all && rule.timing == RefTime::Immediate;
            open_debt_at(
                &mut state.log,
                Violation {
                    rule: id,
                    child: child_locator(primary, row)?,
                    overridden,
                },
                immediate,
                cat.epoch,
            )?;
        }
    }
    Ok(())
}

/// An earlier cascade can have removed or redirected this child. Check
/// the actual row again, then use normal assignment and index maintenance.
pub fn action_event(
    p: &mut Pager,
    cat: &Catalog,
    event: &EventFrame,
    job: &ActionJob,
    facts: &Evidence,
    state: &mut RuleState,
    d: &mut Decode,
) -> Result<Option<EventFrame>, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let rule = rule_by_key(objects, job.rule)?;
    let Some(key) = &rule.resolved else {
        return Err(Error::Corrupt);
    };
    let Some(old) = &event.old else {
        return Err(Error::Corrupt);
    };
    let Some(child) = current_child(p, cat, rule.owner, &job.child, d)? else {
        return Ok(None);
    };
    if !matches_parent(cat, rule, key, old, &child) {
        return Ok(None);
    }
    let action = reference_action_for(event.verb, rule);
    if matches!(action, RefAction::NoAction | RefAction::Restrict) {
        if foreign_missing(p, cat, rule, &child, facts, d, true)? {
            let primary = &cat.trees[cat.tables[rule.owner.raw as usize].primary.raw as usize];
            let overridden = state.defer_all && rule.timing == RefTime::Immediate;
            let immediate = !state.defer_all && rule.timing == RefTime::Immediate;
            open_debt_at(
                &mut state.log,
                Violation {
                    rule: job.rule,
                    child: child_locator(primary, &child)?,
                    overridden,
                },
                immediate,
                cat.epoch,
            )?;
        }
        return Ok(None);
    }
    let target = job.rule.owner;
    if action == RefAction::Cascade && event.verb == RowVerb::Delete {
        return Ok(Some(EventFrame {
            target,
            verb: RowVerb::Delete,
            assigned: Vec::new(),
            old: Some(child),
            new: None,
            caller: None,
            mentioned: Vec::new(),
            automatic: false,
            silent: false,
            internal: false,
        }));
    }
    let t = &cat.schema.tables[rule.owner.raw as usize];
    let mut next = child.clone();
    let mut assigned: Vec<Target> = Vec::new();
    let mut mentioned: Vec<Str> = Vec::new();
    let rules = &cat.tables[rule.owner.raw as usize];
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut dtmp = Bytes::new();
    let mut bytes = 0u64;
    let mut default_bytes: u64 = 0;
    if action == RefAction::SetDefault && !rules.defaults.is_empty() {
        for i in 0..next.vals.len() as u64 {
            if t.cols[i as usize].generated {
                continue;
            }
            let overwritten = 'find_1: {
                for &pair in key.pairs.iter() {
                    if pair.child.raw as u64 == i {
                        break 'find_1 true;
                    }
                }
                false
            };
            if !overwritten {
                charge_buffered(&mut default_bytes, &next.vals[i as usize])?;
            }
        }
    }
    for &pair in key.pairs.iter() {
        let col = pair.child;
        if t.cols[col.raw as usize].generated {
            return Err(Error::Sql(0));
        }
        let operand = if action == RefAction::SetNull {
            OwnedVal::Null
        } else if action == RefAction::SetDefault {
            eval_col_default(
                t,
                rules,
                &defaults,
                col.raw as u64,
                live_sql(p),
                &mut dtmp,
                &mut default_bytes,
            )?
        } else {
            let Some(parent) = &event.new else {
                return Err(Error::Corrupt);
            };
            parent_value(
                &cat.schema.tables[key.table.raw as usize],
                parent,
                pair.parent,
            )
        };
        let field = if t.rowid_alias == Some(col.raw) {
            Target::Rowid
        } else {
            Target::Column(col)
        };
        mu_assign(
            &mut next,
            field,
            operand,
            assignment_affinity(t, field),
            t.rowid_alias,
            p.stepped,
            &mut bytes,
        )?;
        assigned.push(field);
        mentioned.push(t.cols[col.raw as usize].name.to_text());
    }
    let mut gtmp = Bytes::new();
    compute_generated_row(t, &mut next, &mut gtmp, live_sql(p))?;
    if p.stepped || !rules.defaults.is_empty() {
        write_budget(cat, rules, &next, IndexSet::All)?;
    }
    Ok(Some(EventFrame {
        target,
        verb: RowVerb::Update,
        assigned,
        mentioned,
        old: Some(child),
        new: Some(next),
        caller: None,
        automatic: false,
        silent: false,
        internal: false,
    }))
}
