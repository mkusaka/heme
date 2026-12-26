use crate::*;

/// DROP TABLE performs the FK part of a DELETE before unlinking schema
/// rows. A mismatched definition itself must still be droppable. Capture
/// locators outside the action stack; a cascade can delete a later target.
pub fn drop_effects(s: &mut Session, edit: &SchemaEdit) -> Result<(), Error> {
    if !s.rules.foreign_keys {
        return Ok(());
    }
    let SchemaEdit::Drop(names, _) = edit else {
        return Ok(());
    };
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let Some(i) = cat.schema.table_index(&names[0]) else {
        return Ok(());
    };
    let table = TableId { raw: i as u32 };
    if !needs_events(cat, &s.rules, table) {
        return Ok(());
    }
    let target = table_object(cat, table)?;
    if let Some(o) = &cat.objects
        && !o.triggers.is_empty()
    {
        let mut visits = TriggerVisits {
            queue: Vec::new(),
            seen: Vec::new(),
            actions: Vec::new(),
            bytes: 0,
        };
        visit_trigger(
            &mut visits,
            ChangeTarget::Table(table),
            RowVerb::Delete,
            None,
            &[],
            &[],
            true,
        )?;
        visit_programs(&mut s.pager, cat, &mut s.rules, &mut visits)?;
    }
    let mut e = exec_scratch();
    e.hash_key = s.hash_key;
    mu_primary(
        &mut s.pager,
        cat,
        table,
        &empty_query(),
        None,
        &mut e,
        &mut s.work,
    )?;
    let mut stack = TriggerStack {
        active: Vec::new(),
        frames: Vec::new(),
        command_rows: Vec::new(),
        budget: CallBudget {
            frames: 0,
            work: 0,
            bytes: 0,
        },
    };
    while spool_next(&mut s.pager.work, &mut s.work.targets, &mut e.row)? {
        let Some(now) = &s.catalog else {
            return Err(Error::Corrupt);
        };
        let t = &now.schema.tables[i as usize];
        let spec = &now.trees[now.tables[i as usize].primary.raw as usize];
        let key = mu_key(spec, &e.row)?;
        if !mu_find(&mut s.pager, spec, key, &mut e.decode)? {
            continue;
        }
        let id = if let Key::Rowid(n) = key { n } else { 0 };
        let defaults = ss_defaults_at(t, s.pager.sql.now_ns)?;
        let old = mu_decode(spec, t, &defaults, id, &mut e.decode)?;
        let event = row_event(target, RowChange::Delete(old), Vec::new(), None);
        let flow = submit_event(s, event, &mut stack)?;
        if matches!(flow, TriggerFlow::Raise(_)) {
            s.rules.flow = flow;
            if s.pager.err_ext == 0 {
                s.pager.err_ext = EXT_CONSTRAINT_TRIGGER;
            }
            return Err(Error::Constraint);
        }
    }
    let Some(now) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    reconcile_debt(&mut s.pager, now, &s.facts, &mut s.rules)
}

pub fn references_new(rule: &ReferenceRule, cols: u64) -> bool {
    for &ci in rule.columns.iter() {
        if ci.raw as u64 >= cols {
            return true;
        }
    }
    false
}

pub fn references_removed(rule: &ReferenceRule, how: &RowRewrite) -> bool {
    let RowRewrite::Rebuild(_, mapping) = how else {
        return false;
    };
    for &ci in rule.columns.iter() {
        let kept = 'find_1: {
            for &source in mapping.iter() {
                if ci == source {
                    break 'find_1 true;
                }
            }
            false
        };
        if !kept {
            return true;
        }
    }
    false
}

/// Adding a column inserts its rules *before* table constraints in the
/// text, not necessarily at ordinal zero. Match the surviving declarations
/// in order. DROP's layout proof guarantees identical primary locators.
pub fn alter_rule_map(
    before: &Catalog,
    after: &Catalog,
    table: TableId,
    how: &RowRewrite,
) -> Result<Vec<Option<u32>>, Error> {
    let Some(a) = &before.objects else {
        return Err(Error::Corrupt);
    };
    let Some(b) = &after.objects else {
        return Err(Error::Corrupt);
    };
    let width = before.schema.tables[table.raw as usize].cols.len() as u64;
    let mut kept: Vec<u32> = Vec::new();
    for rule in b.references.iter() {
        if rule.owner == table && !references_new(rule, width) {
            kept.push(rule.ordinal);
        }
    }
    let mut ordinals: Vec<Option<u32>> = Vec::new();
    let mut i = 0u64;
    for rule in a.references.iter() {
        if rule.owner != table {
            continue;
        }
        if references_removed(rule, how) {
            ordinals.push(None);
            continue;
        }
        if i >= kept.len() as u64 {
            return Err(Error::Corrupt);
        }
        ordinals.push(Some(kept[i as usize]));
        i += 1;
    }
    if i != kept.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok(ordinals)
}

/// Transfer obligations all at once: adjacent ordinal shifts must not
/// consume each other's entries. Do not silently forgive an outstanding
/// obligation by dropping the very column which declared it.
pub fn alter_debt(
    p: &mut Pager,
    before: &Catalog,
    after: &Catalog,
    rule: &AlterRule,
    how: &RowRewrite,
    log: &mut ConstraintLog,
) -> Result<(), Error> {
    let table = rule.table;
    if rule.reference_default {
        let primary = &before.trees[before.tables[table.raw as usize].primary.raw as usize];
        let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
        if first(p, primary, &mut c)?.is_some() {
            return Err(Error::Sql(0));
        }
    }
    if log.live.len() == 0
        || before.schema.tables[table.raw as usize].cols.len()
            == after.schema.tables[table.raw as usize].cols.len()
    {
        return Ok(());
    }
    let owner = table_object(before, table)?;
    let ordinals = alter_rule_map(before, after, table, how)?;
    let mut changed: Vec<u64> = Vec::new();
    for &at in log.live.values_view().iter() {
        let DebtDelta::Open(v) = &log.changes[at as usize] else {
            return Err(Error::Corrupt);
        };
        if v.rule.owner != owner {
            continue;
        }
        if v.rule.ordinal as u64 >= ordinals.len() as u64 {
            return Err(Error::Corrupt);
        }
        let Some(dest) = ordinals[v.rule.ordinal as usize] else {
            return Err(Error::Sql(0));
        };
        if dest != v.rule.ordinal {
            changed.push(at);
        }
    }
    for &at in changed.iter() {
        let DebtDelta::Open(v) = &log.changes[at as usize] else {
            return Err(Error::Corrupt);
        };
        let item = copy_violation(v);
        resolve_debt(log, item)?;
    }
    for &at in changed.iter() {
        let DebtDelta::Open(v) = &log.changes[at as usize] else {
            return Err(Error::Corrupt);
        };
        let mut item = copy_violation(v);
        let immediate = debt_entry_immediate(log, at)?;
        let Some(dest) = ordinals[item.rule.ordinal as usize] else {
            return Err(Error::Corrupt);
        };
        item.rule.ordinal = dest;
        open_debt(log, item, immediate)?;
    }
    Ok(())
}
