use crate::*;

pub fn quoted_name(name: &str) -> Str {
    let escaped = heme_rt::text::replace(name, "\"", "\"\"");
    heme_rt::text(&[&"\"", &escaped, &"\""])
}

/// Deferred views and triggers can be created before their sources, but
/// not carried through DROP COLUMN or RENAME with invalid dependencies.
/// Describe and trigger binding have no executor side effects.
pub fn check_dependents(p: &mut Pager, cat: &Catalog, hash_key: SipKey) -> Result<(), Error> {
    for v in cat.schema.views.iter() {
        let mut q = parse_select(&format!("SELECT * FROM {}", quoted_name(&v.name)))?;
        let mut env = Scope {
            tables: Vec::new(),
            retained: 0,
            statements: 0,
            params: &[],
            pass: ReadPass::Describe(&[]),
            trust_check: TrustCheck::InspectDirectView,
            hash_key: cat.schema.hash_key,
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
    }
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    if !objects.triggers.is_empty() {
        let mut cache = trigger_cache_with_key(hash_key);
        for rule in objects.triggers.iter() {
            ensure_view(p, cat, &rule.owner, &mut cache)?;
            bind_trigger(p, cat, rule, &mut cache)?;
        }
    };
    Ok(())
}

/// Rebind *before* editing the first cell. The input catalog and its roots
/// were admitted; a syntax/binding error in the hypothetical definitions
/// rejects the request, it does not diagnose a damaged on-disk schema.
pub fn project_alter(
    p: &mut Pager,
    before: &Catalog,
    edits: &[LineEdit],
    rule: &AlterRule,
    hash_key: SipKey,
) -> Result<Catalog, Error> {
    if rule.dependencies {
        check_dependents(p, before, hash_key)?;
    }
    let lines = catalog_lines(before)?;
    let mut rows: Vec<Vec<OwnedVal>> = Vec::new();
    let mut ids: Vec<i64> = Vec::new();
    let mut next = 0u64;
    for line in lines.iter() {
        ids.push(line.id.rowid);
        if next < edits.len() as u64
            && let LineEdit::Replace(id, entry) = &edits[next as usize]
            && line.id == *id
        {
            if entry.id != *id || entry.kind != line.kind || entry.root != line.root {
                return Err(Error::Corrupt);
            }
            rows.push(line_values(entry));
            next += 1;
        } else {
            rows.push(line_values(line));
        }
    }
    if next != edits.len() as u64 {
        return Err(Error::Corrupt);
    }
    let after = match physical_catalog_with_key(p, &rows, &ids, hash_key) {
        Ok(v) => v,
        Err(e) => {
            if matches!(e, Error::Corrupt) {
                return Err(Error::Sql(0));
            }
            if matches!(e, Error::NotFound) && rule.drop_column {
                return Err(Error::Sql(0));
            }
            return Err(e);
        }
    };
    if rule.dependencies {
        check_dependents(p, &after, hash_key)?;
    }
    if rule.renamed {
        let mut mapping: Vec<ColumnId> = Vec::new();
        for i in 0..before.schema.tables[rule.table.raw as usize].cols.len() as u64 {
            mapping.push(ColumnId { raw: i as u32 });
        }
        same_layout(before, &after, rule.table, &mapping)?;
    }
    Ok(after)
}

/// The logical column numbers in surviving indexes can change on DROP.
/// Their physical bytes may stay only if every term, direction, collation
/// and locator still describes the same value. This also checks the PK.
pub fn same_layout(
    before: &Catalog,
    after: &Catalog,
    table: TableId,
    mapping: &[ColumnId],
) -> Result<(), Error> {
    if before.trees.len() != after.trees.len() {
        return Err(Error::Corrupt);
    }
    let rules = &after.tables[table.raw as usize];
    if mapping.len() != after.schema.tables[table.raw as usize].cols.len() {
        return Err(Error::Corrupt);
    }
    let n = before.schema.tables[table.raw as usize].cols.len() as u64;
    for i in 0..mapping.len() as u64 {
        if mapping[i as usize].raw as u64 >= n
            || (i > 0 && mapping[(i - 1) as usize].raw >= mapping[i as usize].raw)
        {
            return Err(Error::Corrupt);
        }
    }
    for k in 0..rules.secondaries.len() as u64 + 1 {
        let id = if k == 0 {
            rules.primary
        } else {
            rules.secondaries[(k - 1) as usize]
        };
        let a = &before.trees[id.raw as usize];
        let b = &after.trees[id.raw as usize];
        if a.kind != b.kind
            || a.root != b.root
            || a.order.len() != b.order.len()
            || a.unique != b.unique
        {
            return Err(Error::Sql(0));
        }
        if k != 0 && a.slots.len() != b.slots.len() {
            return Err(Error::Sql(0));
        }
        for j in 0..b.order.len() as u64 {
            let x = a.order[j as usize];
            let y = b.order[j as usize];
            if x.field != y.field || x.direction != y.direction || x.coll != y.coll {
                return Err(Error::Sql(0));
            }
            let field = if let Field::Column(col) = b.slots[y.field as usize] {
                Field::Column(mapping[col.raw as usize])
            } else {
                b.slots[y.field as usize]
            };
            if a.slots[x.field as usize] != field {
                return Err(Error::Sql(0));
            }
        }
    }
    Ok(())
}

pub fn validate_existing(
    p: &mut Pager,
    before: &Catalog,
    after: &Catalog,
    table: TableId,
) -> Result<(), Error> {
    let t = &after.schema.tables[table.raw as usize];
    let rules = &after.tables[table.raw as usize];
    let primary = &after.trees[rules.primary.raw as usize];
    let adding = t.cols.len() > before.schema.tables[table.raw as usize].cols.len();
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut d = decode_new();
    let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut at = first(p, primary, &mut c)?;
    while let Some(pos) = at {
        // ADD appends one non-key slot. Decode the short physical row
        // with the new defaults, just as an ordinary read will see it.
        let row = mu_at(p, primary, t, &defaults, &c, pos, &mut d)?;
        let rej = match {
            let sql = live_sql(p);
            mu_accepts(p, t, rules, &row, sql)
        } {
            Ok(v) => v,
            Err(e) => {
                if !matches!(e, Error::Constraint) {
                    return Err(e);
                }
                if p.err_ext != 0 {
                    p.err_ext
                } else {
                    EXT_CONSTRAINT_DATATYPE
                }
            }
        };
        if rej != 0 {
            if adding {
                p.err_ext = 0;
                return Err(Error::Sql(0));
            }
            fail_constraint(p, rej)?;
        }
        at = advance(p, primary, &mut c, &mut d)?;
    }
    Ok(())
}

pub fn alter_rows(
    p: &mut Pager,
    before: &Catalog,
    after: &Catalog,
    how: &RowRewrite,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    hash_key: SipKey,
) -> Result<(), Error> {
    match how {
        RowRewrite::Metadata => Ok(()),
        RowRewrite::Validate(table) => validate_existing(p, before, after, *table),
        RowRewrite::Rebuild(table, mapping) => {
            same_layout(before, after, *table, mapping)?;
            let source = &before.trees[before.tables[table.raw as usize].primary.raw as usize];
            let destination = &after.trees[after.tables[table.raw as usize].primary.raw as usize];
            let t = &before.schema.tables[table.raw as usize];
            let next = &after.schema.tables[table.raw as usize];
            let mut e = exec_scratch();
            e.hash_key = hash_key;
            // Mutating a page can move a promoted record or split its
            // ancestors. Finish the cursor and freeze all keys first.
            mu_primary(p, before, *table, &empty_query(), None, &mut e, work)?;
            while spool_next(&mut p.work, &mut work.targets, &mut e.row)? {
                let key = mu_key(source, &e.row)?;
                let old = mu_load(p, source, t, key, &mut e.decode)?;
                let mut row = WriteRow {
                    id: old.id,
                    vals: Vec::new(),
                };
                for &col in mapping.iter() {
                    row.vals.push(old.vals[col.raw as usize].clone());
                }
                let rej = {
                    let sql = live_sql(p);
                    mu_accepts(p, next, &after.tables[table.raw as usize], &row, sql)
                }?;
                if rej != 0 {
                    fail_constraint(p, rej)?;
                }
                record_budget(&row.vals, row.id, &destination.slots)?;
                put_record(&row.vals, row.id, &destination.slots, &mut e.result)?;
                change_cell(p, destination, Change::Replace(key, &e.result), tmp)?;
            }
            Ok(())
        }
    }
}
