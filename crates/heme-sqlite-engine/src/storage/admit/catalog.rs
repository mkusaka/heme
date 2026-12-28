use crate::*;

pub fn catalog_root(p: &Pager, n: u32) -> Result<PageId, Error> {
    if n < 2 {
        return Err(Error::Corrupt);
    }
    page_id(p.pool.geometry, n as u64, page_count(p))
}

/// Build in schema order, keying internal lookup maps with `hash_key`. An
/// IndexId addresses Schema.indexes, not the ordinal of that tree during a
/// table-grouped proof.
pub fn writer_catalog_with_bytes(
    p: &Pager,
    rows: &[Vec<OwnedVal>],
    hash_key: SipKey,
) -> Result<(Catalog, u64), Error> {
    let mut defs: Vec<WriteDef> = Vec::new();
    let mut fts: Vec<FtsTable> = Vec::new();
    let mut indexes =
        bind_catalog_with_key(rows, header(p).schema_format, &mut defs, &mut fts, hash_key)?;
    let mut trees: Vec<TreeSpec> = vec![schema_tree()];
    let mut rules: Vec<Rules> = Vec::new();
    let group_idx = defs.len() as u64 >= ADMIT_INDEX_MIN && indexes.len() as u64 >= ADMIT_INDEX_MIN;
    let (idx_head, idx_next) = if group_idx {
        admit_group_indexes_by_table_with_key(&defs, &indexes, hash_key)
    } else {
        (Vec::new(), Vec::new())
    };
    for ti in 0..defs.len() as u64 {
        let t = &defs[ti as usize].table;
        let primary = TreeId {
            raw: trees.len() as u64 as u32,
        };
        trees.push(primary_spec(
            t,
            &defs[ti as usize].primary,
            TableId { raw: ti as u32 },
            primary,
            catalog_root(p, t.root)?,
        )?);
        let mut secondaries: Vec<TreeId> = Vec::new();
        if group_idx {
            let mut ii = idx_head[ti as usize];
            while ii != ADMIT_NONE {
                writer_attach_index(
                    p,
                    &defs[ti as usize],
                    &mut indexes,
                    ii,
                    &mut trees,
                    &mut secondaries,
                )?;
                ii = idx_next[ii as usize];
            }
        } else {
            for ii in 0..indexes.len() as u64 {
                if !name_eq(&indexes[ii as usize].table, &t.name) {
                    continue;
                }
                writer_attach_index(
                    p,
                    &defs[ti as usize],
                    &mut indexes,
                    ii,
                    &mut trees,
                    &mut secondaries,
                )?;
            }
        }
        rules.push(Rules {
            primary,
            secondaries,
            required: Vec::new(),
            checks: Vec::new(),
            defaults: Vec::new(),
            strict: Vec::new(),
            primary_index: None,
            has_references: false,
        });
    }
    let mut tables: Vec<Table> = Vec::new();
    let mut retained = 0u64;
    for def in defs {
        let WriteDef {
            mut table,
            required,
            strict,
            checks,
            primary,
            primary_index,
            has_references,
            ..
        } = def;
        if table.without_rowid {
            table.cluster = Some(ClusterKey {
                terms: primary,
                number: primary_index,
                ordered: true,
            });
        }
        let i = tables.len() as u64;
        rules[i as usize].primary_index = primary_index;
        rules[i as usize].has_references = has_references;
        rules[i as usize].required = required;
        rules[i as usize].strict = strict;
        rules[i as usize].checks = ss_check_exprs(&table, &checks, &mut retained)?;
        rules[i as usize].defaults =
            ss_default_exprs(&table, DefaultExprMode::DeferUnsupported, &mut retained)?;
        tables.push(table);
    }
    let mut schema = Schema {
        tables,
        indexes,
        views: Vec::new(),
        fts,
        hash_key,
    };
    for ft in schema.fts.iter() {
        fts_validate_shadows(&schema, ft)?;
    }
    for row in rows.iter() {
        if !name_eq(&text_field(row, 0)?, "view") {
            continue;
        }
        let name = text_field(row, 1)?;
        if row.len() != 5
            || !matches!(row[3], OwnedVal::Int(0))
            || !name_eq(&name, &text_field(row, 2)?)
            || schema.table_index(&name).is_some()
            || schema.view_index(&name).is_some()
            || schema.fts_index(&name).is_some()
        {
            return Err(Error::Corrupt);
        }
        for ix in schema.indexes.iter() {
            if name_eq(&ix.name, &name) {
                return Err(Error::Corrupt);
            }
        }
        let sql = text_field(row, 4)?;
        let view = bind_view(&sql).map_err(|e| catalog_error(e))?;
        if !name_eq(&name, &view.name) {
            return Err(Error::Corrupt);
        }
        schema.views.push(view);
    }
    Ok((
        Catalog {
            epoch: p.schema_epoch,
            schema,
            trees,
            tables: rules,
            objects: None,
        },
        retained,
    ))
}

/// Build in schema order. Delegates to `writer_catalog_with_bytes` with the all-zero `SipKey`.
pub fn writer_catalog(p: &Pager, rows: &[Vec<OwnedVal>]) -> Result<Catalog, Error> {
    let (cat, _) = writer_catalog_with_bytes(p, rows, default_hash_key())?;
    Ok(cat)
}

/// Narrow a byte-budget total to `u32`, failing closed with `over` if it
/// exceeds `cap` or `std.u32.MAX`.
pub fn catalog_budget_u32(bytes: u64, cap: u64, over: Error) -> Result<u32, Error> {
    if bytes > cap || bytes > u32::MAX as u64 {
        return Err(over);
    }
    Ok(bytes as u32)
}

/// Record the buffered `sqlite_schema` byte charge on a freshly built writer catalog.
pub fn set_catalog_schema_bytes(cat: &mut Catalog, schema_bytes: u64) -> Result<(), Error> {
    let narrowed = catalog_budget_u32(schema_bytes, MAX_BUFFERED_RECORD, Error::Unsupported)?;
    let held = cat.objects.take();
    match held {
        Some(mut objects) => {
            objects.bytes.schema = narrowed;
            cat.objects = Some(objects);
            Ok(())
        }
        None => Ok(()),
    }
}

/// Same as `physical_catalog`, threading `hash_key` into `writer_catalog_with_bytes`
/// (`physical_catalog` in `catalog.blood` delegates here with `default_hash_key()`).
pub fn physical_catalog_with_key(
    p: &Pager,
    rows: &[Vec<OwnedVal>],
    ids: &[i64],
    hash_key: SipKey,
) -> Result<Catalog, Error> {
    if rows.len() != ids.len() {
        return Err(Error::Corrupt);
    }
    let (mut cat, expr_bytes) = writer_catalog_with_bytes(p, rows, hash_key)?;
    let mut objects = SqlObjects {
        order: Vec::new(),
        triggers: Vec::new(),
        references: Vec::new(),
        names: Vec::new(),
        joins: Vec::new(),
        state: BindingState::Deferred,
        bytes: CatalogBytes {
            schema: 0,
            exprs: 0,
            refs: 0,
        },
    };
    let mut counts: [u64; 5] = [0, 0, 0, 0, 0];
    for i in 0..ids.len() as u64 {
        if (i > 0 && ids[(i - 1) as usize] >= ids[i as usize]) || rows[i as usize].len() != 5 {
            return Err(Error::Corrupt);
        }
        let kind = text_field(&rows[i as usize], 0)?;
        let is_virt = name_eq(&kind, "table")
            && matches!(rows[i as usize][3], OwnedVal::Int(0))
            && matches!(rows[i as usize][4], OwnedVal::Text(_))
            && starts_create_virtual(text_field(&rows[i as usize], 4)?.as_bytes());
        let slot = catalog_slot(&mut counts, &kind, is_virt)?;
        objects.order.push(CatalogEntry {
            id: ObjectRef {
                rowid: ids[i as usize],
            },
            slot,
        });
    }
    validate_objects(&cat, counts)?;
    let (refs, ref_bytes) = catalog_references_with_bytes(&cat)?;
    objects.references = refs;
    let exprs = catalog_budget_u32(expr_bytes, MAX_RETAINED, Error::ResourceLimit)?;
    let refs_bytes = catalog_budget_u32(ref_bytes, MAX_RETAINED, Error::ResourceLimit)?;
    objects.bytes = CatalogBytes {
        schema: 0,
        exprs,
        refs: refs_bytes,
    };
    cat.objects = Some(objects);
    if counts[3] > 0 {
        let triggers = catalog_triggers(&cat, rows)?;
        if triggers.len() as u64 != counts[3] {
            return Err(Error::Corrupt);
        }
        let held = cat.objects.take();
        let Some(mut next) = held else {
            return Err(Error::Corrupt);
        };
        next.triggers = triggers;
        cat.objects = Some(next);
    }
    fts_validate_write_catalog(&cat)?;
    Ok(cat)
}

pub fn catalog_name_taken(schema: &Schema, name: &str) -> bool {
    if schema.table_index(name).is_some()
        || schema.view_index(name).is_some()
        || schema.fts_index(name).is_some()
    {
        return true;
    }
    for ix in schema.indexes.iter() {
        if name_eq(&ix.name, name) {
            return true;
        }
    }
    false
}

/// True when any autoindex name duplicates another in `autos` or collides with
/// an existing table, view, FTS table, or index (ASCII case-insensitive). Uses
/// a keyed `SecureMap` from `ADMIT_INDEX_MIN` upward so both self-duplicate and
/// existing-schema checks stay `O(autos + existing)`.
pub fn catalog_autos_collide(schema: &Schema, autos: &[DbIndex]) -> bool {
    if (autos.len() as u64) < ADMIT_INDEX_MIN {
        for k in 0..autos.len() as u64 {
            let aname = &autos[k as usize].name;
            if catalog_name_taken(schema, aname) {
                return true;
            }
            for j in 0..k {
                if name_eq(&autos[j as usize].name, aname) {
                    return true;
                }
            }
        }
        return false;
    }
    let mut seen = SecureMap::with_key_and_capacity(schema.hash_key, autos.len() as u64);
    for ix in autos.iter() {
        let folded = admit_fold_name(&ix.name);
        if seen.contains(&folded) {
            return true;
        }
        seen.insert(folded, ());
    }
    for t in schema.tables.iter() {
        if seen.contains(&admit_fold_name(&t.name)) {
            return true;
        }
    }
    for v in schema.views.iter() {
        if seen.contains(&admit_fold_name(&v.name)) {
            return true;
        }
    }
    for ft in schema.fts.iter() {
        if seen.contains(&admit_fold_name(&ft.name)) {
            return true;
        }
    }
    for ix in schema.indexes.iter() {
        if seen.contains(&admit_fold_name(&ix.name)) {
            return true;
        }
    }
    false
}

pub fn catalog_charge_row(objects: &mut SqlObjects, row: SchemaRowPos) -> Result<(), Error> {
    let n = objects.order.len() as u64;
    if n != 0 && objects.order[(n - 1) as usize].id.rowid >= row.rowid {
        return Err(Error::Corrupt);
    }
    let used = objects.bytes.schema as u64;
    if used > MAX_BUFFERED_RECORD || row.bytes > MAX_BUFFERED_RECORD - used {
        return Err(Error::Unsupported);
    }
    objects.bytes.schema =
        catalog_budget_u32(used + row.bytes, MAX_BUFFERED_RECORD, Error::Unsupported)?;
    Ok(())
}

pub fn catalog_reset_bindings(objects: &mut SqlObjects) {
    objects.names.clear();
    objects.joins.clear();
    objects.state = BindingState::Deferred;
}

pub fn catalog_reresolve_parent(cat: &Catalog, objects: &mut SqlObjects, parent: &str) {
    for i in 0..objects.references.len() as u64 {
        if name_eq(&objects.references[i as usize].parent_name, parent) {
            let resolved = resolve_parent(cat, &objects.references[i as usize]);
            objects.references[i as usize].resolved = resolved;
        }
    }
}

/// A copy of a shared list that is about to grow. It keeps the room that the list has, as Blood's copy on write does: a
/// `clone` has none, so that each statement would ask for a large block of a new size, and macOS keeps those that are freed.
fn copy_with_room<T: Clone>(list: &Vec<T>) -> Vec<T> {
    let room = if list.len() < list.capacity() {
        list.capacity()
    } else {
        list.len() * 2
    };
    let mut copy = Vec::with_capacity(room);
    copy.extend_from_slice(list);
    copy
}

/// The catalog for `catalog_append_table` and `catalog_append_index`: itself, or a copy while someone else has it.
pub fn catalog_to_append(cat: Arc<Catalog>) -> Catalog {
    Arc::try_unwrap(cat).unwrap_or_else(|cat| Catalog {
        epoch: cat.epoch,
        schema: Schema {
            tables: copy_with_room(&cat.schema.tables),
            indexes: copy_with_room(&cat.schema.indexes),
            views: cat.schema.views.clone(),
            fts: cat.schema.fts.clone(),
            hash_key: cat.schema.hash_key,
        },
        trees: copy_with_room(&cat.trees),
        tables: copy_with_room(&cat.tables),
        objects: cat.objects.as_ref().map(|o| SqlObjects {
            order: copy_with_room(&o.order),
            references: o.references.clone(),
            triggers: o.triggers.clone(),
            names: o.names.clone(),
            joins: o.joins.clone(),
            ..*o
        }),
    })
}

/// Append one newly written `CREATE TABLE` (and its implicit autoindexes) to a
/// current writer catalog, preserving the exact `physical_catalog_with_key`
/// layout, `TreeId` order, FK ordering, and byte budgets without rescanning
/// `sqlite_schema`. Consumes `cat` so a failure never leaves a partial catalog.
pub fn catalog_append_table(
    p: &Pager,
    mut cat: Catalog,
    stored: &WriteDef,
    table_row: SchemaRowPos,
    root: PageId,
    auto_rows: &[(SchemaRowPos, PageId)],
) -> Result<Catalog, Error> {
    if header(p).schema_format != 4 {
        return Err(Error::Unsupported);
    }
    if cat.tables.len() != cat.schema.tables.len() || auto_rows.len() != stored.autos.len() {
        return Err(Error::Corrupt);
    }
    let held = cat.objects.take();
    let Some(mut objects) = held else {
        return Err(Error::Corrupt);
    };
    // Precharge the table row and every autoindex row in physical order before
    // reparsing so MAX_BUFFERED_RECORD matches collect_physical's error order.
    catalog_charge_row(&mut objects, table_row)?;
    let mut prev_rowid = table_row.rowid;
    for &pair in auto_rows.iter() {
        let arow = pair.0;
        if prev_rowid >= arow.rowid {
            return Err(Error::Corrupt);
        }
        catalog_charge_row(&mut objects, arow)?;
        prev_rowid = arow.rowid;
    }
    let sql = stored.table.sql.to_text();
    if stored.table.name.is_empty()
        || sql.is_empty()
        || catalog_name_taken(&cat.schema, &stored.table.name)
    {
        return Err(Error::Corrupt);
    }
    if admit_prefix(&stored.table.name, "sqlite_")
        && !name_eq(&stored.table.name, "sqlite_sequence")
    {
        return Err(Error::Unsupported);
    }
    // Reparse only the stored canonical SQL so anything a full reload rejects
    // (such as stripped `main.` before `if` or `MAX_SQL_BYTES` growth) fails now.
    let mut def =
        write_table_with_key_mode(&sql, cat.schema.hash_key, DefaultExprMode::DeferUnsupported)
            .map_err(|e| catalog_error(e))?;
    if !name_eq(&stored.table.name, &def.table.name) || def.autos.len() != auto_rows.len() {
        return Err(Error::Corrupt);
    }
    def.table.sql = sql;
    let autos = std::mem::take(&mut def.autos);
    for k in 0..autos.len() as u64 {
        let aname = &autos[k as usize].name;
        if aname.is_empty()
            || !name_eq(aname, &stored.autos[k as usize].name)
            || name_eq(aname, &def.table.name)
        {
            return Err(Error::Corrupt);
        }
    }
    if catalog_autos_collide(&cat.schema, &autos) {
        return Err(Error::Corrupt);
    }
    def.table.root = root.raw;
    let ti = cat.schema.tables.len() as u64;
    let tid = TableId { raw: ti as u32 };
    let primary_id = TreeId {
        raw: cat.trees.len() as u64 as u32,
    };
    let pspec = primary_spec(
        &def.table,
        &def.primary,
        tid,
        primary_id,
        catalog_root(p, root.raw)?,
    )?;
    cat.trees.push(pspec);
    objects.order.push(CatalogEntry {
        id: ObjectRef {
            rowid: table_row.rowid,
        },
        slot: ObjectSlot::Table(tid),
    });
    let mut secondaries: Vec<TreeId> = Vec::new();
    let mut k = 0u64;
    for mut ix in autos {
        let (arow, aroot) = auto_rows[k as usize];
        k += 1;
        ix.root = aroot.raw;
        let ii = cat.schema.indexes.len() as u64;
        let id = TreeId {
            raw: cat.trees.len() as u64 as u32,
        };
        let (spec, layout) = writer_index_spec(p, &def.table, &def.primary, &ix, ii, id)?;
        ix.layout = layout;
        cat.trees.push(spec);
        cat.schema.indexes.push(ix);
        secondaries.push(id);
        let slot = ObjectSlot::Index(IndexId { raw: ii as u32 });
        objects.order.push(CatalogEntry {
            id: ObjectRef { rowid: arow.rowid },
            slot,
        });
    }
    let WriteDef {
        mut table,
        required,
        strict,
        checks,
        primary,
        primary_index,
        has_references,
        ..
    } = def;
    if table.without_rowid {
        table.cluster = Some(ClusterKey {
            terms: primary,
            number: primary_index,
            ordered: true,
        });
    }
    let mut expr_bytes = objects.bytes.exprs as u64;
    let bound_checks = ss_check_exprs(&table, &checks, &mut expr_bytes)?;
    let bound_defaults =
        ss_default_exprs(&table, DefaultExprMode::DeferUnsupported, &mut expr_bytes)?;
    objects.bytes.exprs = catalog_budget_u32(expr_bytes, MAX_RETAINED, Error::ResourceLimit)?;
    cat.tables.push(Rules {
        primary: primary_id,
        secondaries,
        required,
        checks: bound_checks,
        defaults: bound_defaults,
        strict,
        primary_index,
        has_references,
    });
    cat.schema.tables.push(table);
    catalog_reset_bindings(&mut objects);
    catalog_reresolve_parent(&cat, &mut objects, &cat.schema.tables[ti as usize].name);
    if has_references {
        let mut added = reference_rules(&cat, tid, &cat.schema.tables[ti as usize].sql)?;
        let mut ref_bytes = objects.bytes.refs as u64;
        for r in added.iter() {
            charge_reference_rule(&mut ref_bytes, r)?;
        }
        objects.bytes.refs = catalog_budget_u32(ref_bytes, MAX_RETAINED, Error::ResourceLimit)?;
        // Match catalog_references_with_bytes, which walks tables in reverse order.
        let prior = std::mem::take(&mut objects.references);
        heme_rt::append_move(&mut added, prior);
        objects.references = added;
    }
    cat.objects = Some(objects);
    cat.epoch = p.schema_epoch;
    fts_validate_write_catalog(&cat)?;
    Ok(cat)
}

/// Insert one newly written `CREATE INDEX` into a current writer catalog at its
/// owner's table-grouped `cat.trees` slot (shifting later `TreeId`s so `ALTER`
/// `same_layout` matches a full `physical_catalog_with_key` rebuild). Consumes
/// `cat` so a failure never leaves a partial catalog.
pub fn catalog_append_index(
    p: &Pager,
    mut cat: Catalog,
    stored: &DbIndex,
    row: SchemaRowPos,
    root: PageId,
) -> Result<(Catalog, u64, TreeId), Error> {
    if header(p).schema_format != 4 {
        return Err(Error::Unsupported);
    }
    if cat.tables.len() != cat.schema.tables.len() {
        return Err(Error::Corrupt);
    }
    let held = cat.objects.take();
    let Some(mut objects) = held else {
        return Err(Error::Corrupt);
    };
    catalog_charge_row(&mut objects, row)?;
    let sql = stored.sql.to_text();
    if stored.name.is_empty() || sql.is_empty() || catalog_name_taken(&cat.schema, &stored.name) {
        return Err(Error::Corrupt);
    }
    let Some(owner_i) = cat.schema.table_index(&stored.table) else {
        return Err(Error::Corrupt);
    };
    // Reparse only the stored canonical SQL so reload-invalid definitions fail now.
    let mut ix =
        write_index(&sql, &cat.schema.tables[owner_i as usize]).map_err(|e| catalog_error(e))?;
    if !name_eq(&ix.name, &stored.name) {
        return Err(Error::Corrupt);
    }
    ix.sql = sql;
    ix.root = root.raw;
    let ii = cat.schema.indexes.len() as u64;
    let pos = {
        let owner_rules = &cat.tables[owner_i as usize];
        let nsec = owner_rules.secondaries.len() as u64;
        if nsec == 0 {
            owner_rules.primary.raw as u64 + 1
        } else {
            owner_rules.secondaries[(nsec - 1) as usize].raw as u64 + 1
        }
    };
    if pos > cat.trees.len() as u64 {
        return Err(Error::Corrupt);
    }
    let id = TreeId { raw: pos as u32 };
    let (spec, layout) = {
        let t = &cat.schema.tables[owner_i as usize];
        let primary = if t.without_rowid {
            let Some(cluster) = &t.cluster else {
                return Err(Error::Corrupt);
            };
            &cluster.terms[..]
        } else {
            &[][..]
        };
        writer_index_spec(p, t, primary, &ix, ii, id)?
    };
    if pos == cat.trees.len() as u64 {
        cat.trees.push(spec);
    } else {
        match insert_at(&mut cat.trees, pos, spec) {
            Ok(()) => {}
            Err(NotFound {}) => return Err(Error::Corrupt),
        };
        for k in (pos + 1)..cat.trees.len() as u64 {
            cat.trees[k as usize].id.raw += 1;
        }
        for ti in (owner_i + 1)..cat.tables.len() as u64 {
            cat.tables[ti as usize].primary.raw += 1;
            for si in 0..cat.tables[ti as usize].secondaries.len() as u64 {
                cat.tables[ti as usize].secondaries[si as usize].raw += 1;
            }
        }
        for r in objects.references.iter_mut() {
            let prev = r.resolved.take();
            r.resolved = match prev {
                Some(mut key) => {
                    if key.tree.raw >= id.raw {
                        key.tree.raw += 1;
                    }
                    Some(key)
                }
                None => None,
            };
        }
    }
    ix.layout = layout;
    cat.schema.indexes.push(ix);
    cat.tables[owner_i as usize].secondaries.push(id);
    let slot = ObjectSlot::Index(IndexId { raw: ii as u32 });
    objects.order.push(CatalogEntry {
        id: ObjectRef { rowid: row.rowid },
        slot,
    });
    catalog_reset_bindings(&mut objects);
    catalog_reresolve_parent(
        &cat,
        &mut objects,
        &cat.schema.tables[owner_i as usize].name,
    );
    cat.objects = Some(objects);
    cat.epoch = p.schema_epoch;
    fts_validate_write_catalog(&cat)?;
    Ok((cat, owner_i, id))
}

pub fn prove_free(p: &mut Pager, a: &mut Admission) -> Result<(), Error> {
    let h = p.snap.head.header;
    let mut remaining = h.freelist_pages as u64;
    if remaining >= page_count(p) {
        return Err(Error::Corrupt);
    }
    let mut trunk = h.freelist_trunk;
    let mut leaves: Vec<PageId> = Vec::new();
    while trunk != 0 {
        if remaining == 0 {
            return Err(Error::Corrupt);
        }
        let id = PageId { raw: trunk };
        prove_edge(p, a, id, OwnerEdge::Trunk)?;
        let hit = proof_page(p, id)?;
        let page = &proof_view(p, hit)?[..p.pool.geometry.usable as usize];
        trunk = be32(page, 0)?;
        let count = be32(page, 4)? as u64;
        if count >= remaining || count > page.len() as u64 / 4 - 2 {
            return Err(Error::Corrupt);
        }
        remaining -= count + 1;
        leaves.clear();
        for i in 0..count {
            leaves.push(PageId {
                raw: be32(page, 8 + 4 * i)?,
            });
        }
        for &leaf in leaves.iter() {
            prove_edge(p, a, leaf, OwnerEdge::Free)?;
        }
    }
    if remaining != 0 {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// Header-and-lease-only writer admission for caller-vouched local databases.
/// Rejects non-snapshot/wrong-lease/live-edit states with `Error.Corrupt` and
/// `largest_root != 0`, `incremental != 0`, or `write_version != read_version`
/// with `Error.Unsupported`, then verifies the lease and seals `p.proof`
/// without walking every B-tree and freelist page. Callers still load and
/// validate the catalog via `ss_writer_catalog`. Never call on untrusted files;
/// run `PRAGMA integrity_check` to verify on-disk integrity.
pub fn admit_writer_trusted(p: &mut Pager, facts: &mut Evidence) -> Result<(), Error> {
    if !matches!(p.proof, Proof::Needed)
        || !matches!(p.phase, Phase::Snapshot)
        || !writer_access(p.lease.access)
        || p.edits.live.is_some()
        || p.edits.heads.count != 0
    {
        return Err(Error::Corrupt);
    }
    p.observed.admissions += 1;
    *facts = empty_evidence();
    let head = p.snap.head;
    if head.rest.largest_root != 0
        || head.rest.incremental != 0
        || head.header.write_version != head.header.read_version
    {
        return Err(Error::Unsupported);
    }
    check_lease(p)?;
    facts.trusted = true;
    p.io.proof_run = None;
    p.proof = Proof::Closed(p.lease.id, p.snap.id);
    p.observed.closed += 1;
    Ok(())
}

/// Same as `admit_writer`, seeding internal schema maps with `hash_key`.
pub fn admit_writer_with_key(
    p: &mut Pager,
    facts: &mut Evidence,
    hash_key: SipKey,
) -> Result<Catalog, Error> {
    if !matches!(p.proof, Proof::Needed)
        || !matches!(p.phase, Phase::Snapshot)
        || !writer_access(p.lease.access)
        || p.edits.live.is_some()
        || p.edits.heads.count != 0
    {
        return Err(Error::Corrupt);
    }
    p.observed.admissions += 1;
    *facts = empty_evidence();
    let head = p.snap.head;
    if head.rest.largest_root != 0
        || head.rest.incremental != 0
        || head.header.write_version != head.header.read_version
    {
        return Err(Error::Unsupported);
    }
    p.io.proof_run = None;
    p.proof = Proof::Checking;
    let mut a = Admission {
        claims: Claims { count: 0 },
    };
    Ok(match admit_snapshot_with_key(p, &mut a, facts, hash_key) {
        Ok(v) => v,
        Err(e) => {
            p.io.proof_run = None;
            p.proof = Proof::Needed;
            // An I/O fault while unwinding private scratch makes this pager
            // close-only. Preserve the error that actually stopped the walk.
            if finish_claims(&mut p.work, &mut a.claims).is_err() {
                p.phase = Phase::Poisoned;
                return Err(e);
            }
            return Err(e);
        }
    })
}

pub fn admit_writer(p: &mut Pager, facts: &mut Evidence) -> Result<Catalog, Error> {
    admit_writer_with_key(p, facts, default_hash_key())
}

pub fn admit_snapshot_with_key(
    p: &mut Pager,
    a: &mut Admission,
    facts: &mut Evidence,
    hash_key: SipKey,
) -> Result<Catalog, Error> {
    let cat = {
        let mut sink = admit_sink();
        if !matches!(p.snap.head.extent, Extent::Virtual) {
            proof_walk(p, a, &schema_tree(), &mut sink)?;
        }
        p.observed.catalogs += 1;
        let mut built = physical_catalog_with_key(p, &sink.catalog, &sink.rowids, hash_key)?;
        set_catalog_schema_bytes(&mut built, sink.catalog_bytes)?;
        built
    };
    let mut classes: Vec<Classes> = Vec::new();
    for i in 0..cat.tables.len() as u64 {
        let t = &cat.schema.tables[i as usize];
        let rules = &cat.tables[i as usize];
        let primary = &cat.trees[rules.primary.raw as usize];
        let mut rows = primary_sink(primary, t, rules)?;
        proof_walk(p, a, primary, &mut rows)?;
        finish_classes(TableId { raw: i as u32 }, rows, &mut classes);
        for &tree in rules.secondaries.iter() {
            let spec = &cat.trees[tree.raw as usize];
            let mut index = secondary_sink(spec, t, rules);
            proof_walk(p, a, spec, &mut index)?;
        }
    }
    prove_free(p, a)?;
    close_admission(p, a)?;
    facts.committed = classes;
    facts.coverage = vec![Coverage::Unknown; cat.schema.indexes.len()];
    Ok(cat)
}

/// Compare two stored values under one term. Text and blob bytes come from
/// their own payloads; the scalar classes never read either buffer.
#[inline]
pub fn admit_value_cmp(a: Val, left: &[u8], b: Val, right: &[u8], coll: Collation) -> Ordering {
    if let Val::Int(x) = a
        && let Val::Int(y) = b
    {
        return x.cmp(&y);
    }
    let lbuf = Buf {
        row: left,
        lits: b"",
        agg: b"",
    };
    let rbuf = Buf {
        row: right,
        lits: b"",
        agg: b"",
    };
    if is_text(a) && is_text(b) {
        return compare_text(val_bytes(a, lbuf), val_bytes(b, rbuf), coll);
    }
    if class_rank(a) == 3 && class_rank(b) == 3 {
        return bytes_cmp(val_bytes(a, lbuf), val_bytes(b, rbuf));
    }
    sort_cmp(a, b, lbuf)
}

pub const KP_MAX_TERMS: u64 = 8;

pub const KP_MAX_FIELDS: u64 = 8;

pub const KP_LESS: i8 = -1;

pub const KP_EQ: i8 = 0;

pub const KP_GREATER: i8 = 1;

pub const KP_FALLBACK: i8 = 2;

/// Pre-decoded probe key for zero-copy record comparisons across a B-tree descent.
/// Built without throwing so empty pages and malformed keys preserve `compare_split`'s
/// exact validation order when `valid` is false.
#[derive(Debug)]
pub struct KeyProbe {
    pub valid: bool,
    pub terms: u8,
    pub min_cols: u8,
    pub desc_mask: u8,
    pub seq: bool,
    pub r_types: [u64; 8],
    pub r_offs: [u32; 8],
    pub r_ints: [i64; 8],
    pub fields: [u8; 8],
    pub colls: [u8; 8],
}

#[inline]
pub fn kp_ord_i8(o: Ordering) -> i8 {
    match o {
        Ordering::Less => KP_LESS,
        Ordering::Equal => KP_EQ,
        Ordering::Greater => KP_GREATER,
    }
}

#[inline]
pub fn kp_i8_ord(o: i8) -> Ordering {
    if o < 0 {
        Ordering::Less
    } else if o > 0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

#[inline]
pub fn kp_coll_tag(c: Collation) -> u8 {
    match c {
        Collation::Binary => 0,
        Collation::NoCase => 1,
        Collation::RTrim => 2,
        Collation::Unknown => 0,
    }
}

/// On-disk byte width for serial `s`, or `std.u64.MAX` for reserved serials 10 and 11.
#[inline]
pub fn kp_serial_width(s: u64) -> u64 {
    if s >= 12 {
        (s - 12) >> 1
    } else if s <= 4 {
        s
    } else if s == 8 || s == 9 {
        0
    } else if s == 6 || s == 7 {
        8
    } else if s == 5 {
        6
    } else {
        u64::MAX
    }
}

#[inline]
pub fn kp_cmp_bytes(a: &[u8], b: &[u8]) -> i8 {
    let n = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    if n >= 8 && n <= 16 {
        let xa = load_u64_be(a, 0);
        let xb = load_u64_be(b, 0);
        if xa != xb {
            return if xa < xb { KP_LESS } else { KP_GREATER };
        }
        let ta = load_u64_be(a, n - 8);
        let tb = load_u64_be(b, n - 8);
        if ta != tb {
            return if ta < tb { KP_LESS } else { KP_GREATER };
        }
        return if a.len() < b.len() {
            KP_LESS
        } else if a.len() > b.len() {
            KP_GREATER
        } else {
            KP_EQ
        };
    }
    if n >= 32 {
        return kp_ord_i8(cmp_bytes(a, b));
    }
    let mut i = 0u64;
    while n - i >= 8 {
        let xa = load_u64_be(a, i);
        let xb = load_u64_be(b, i);
        if xa != xb {
            return if xa < xb { KP_LESS } else { KP_GREATER };
        }
        i += 8;
    }
    if n - i >= 4 {
        let xa = load_u32_be(a, i);
        let xb = load_u32_be(b, i);
        if xa != xb {
            return if xa < xb { KP_LESS } else { KP_GREATER };
        }
        i += 4;
    }
    while i < n {
        let xa = a[i as usize];
        let xb = b[i as usize];
        if xa != xb {
            return if xa < xb { KP_LESS } else { KP_GREATER };
        }
        i += 1;
    }
    if a.len() < b.len() {
        KP_LESS
    } else if a.len() > b.len() {
        KP_GREATER
    } else {
        KP_EQ
    }
}

#[inline]
pub fn kp_is_int(s: u64) -> bool {
    s != 0 && s <= 9 && s != 7
}

#[inline]
pub fn kp_is_text(s: u64) -> bool {
    s >= 13 && (s & 1) == 1
}

/// Validate remaining 1-byte serials `start..hlen` inside `bytes[body..body + total]`.
/// Returns `false` if any serial is multi-byte, reserved (10/11), or sizes mismatch `total`.
#[inline]
pub fn kp_tail_short(
    bytes: &[u8],
    body: u64,
    hlen: u64,
    start: u64,
    used: u64,
    total: u64,
) -> bool {
    let mut k = start;
    let mut acc = used;
    while k < hlen {
        let sk = bytes[(body + k) as usize];
        if sk >= 0x80 || sk == 10 || sk == 11 {
            return false;
        }
        let wk = kp_serial_width(sk as u64);
        if wk > total - acc {
            return false;
        }
        acc += wk;
        k += 1;
    }
    acc == total
}

/// Validate remaining 1-byte serials when `hlen <= 4` using the branchless nibble table,
/// falling back to `kp_tail_short` for wider records.
#[inline(always)]
pub fn kp_tail_fast(bytes: &[u8], body: u64, hlen: u64, used: u64, total: u64) -> bool {
    if hlen < 2
        || body > bytes.len() as u64
        || hlen > (bytes.len() as u64).wrapping_sub(body)
        || used > total
        || hlen > total
    {
        return false;
    }
    let rem = total.wrapping_sub(used);
    if hlen == 2 {
        return rem == 0;
    }
    if hlen == 3 {
        let s1 = bytes[body.wrapping_add(2) as usize];
        if s1 >= 0x80 || s1 == 10 || s1 == 11 {
            return false;
        }
        let w1 = fast_serial_len(s1);
        return w1 == rem;
    }
    if hlen == 4 {
        let s1 = bytes[body.wrapping_add(2) as usize];
        let s2 = bytes[body.wrapping_add(3) as usize];
        if (s1 | s2) >= 0x80 || s1 == 10 || s1 == 11 || s2 == 10 || s2 == 11 {
            return false;
        }
        let w1 = fast_serial_len(s1);
        let w2 = fast_serial_len(s2);
        return w1 <= rem && w2 == rem.wrapping_sub(w1);
    }
    kp_tail_short(bytes, body, hlen, 2, used, total)
}

#[derive(Clone, Copy, Debug)]
pub struct KpPage {
    pub id_raw: u32,
    pub lock_pg: u32,
    pub first: u64,
    pub content: u64,
    pub count: u32,
    pub max_local: u64,
    pub branch: bool,
    pub flags: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct KpTextKey {
    pub rlen: u64,
    pub is_4_7: bool,
    pub is_8_16: bool,
    pub r4_off: u64,
    pub r4_64: u64,
    pub r8_0: u64,
    pub r8_off: u64,
    pub r8_t: u64,
    pub r_st: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum KpKey<'a> {
    Text1(&'a [u8]),
    Int1(i64),
    TextInt2(&'a [u8], i64),
    IntInt2(i64, i64),
}

#[inline(always)]
pub fn kp_text_key(rk: &[u8]) -> KpTextKey {
    let rlen = rk.len() as u64;
    let is_4_7 = rlen >= 4 && rlen < 8;
    let is_8_16 = rlen >= 8 && rlen <= 16;
    let r4_off = if is_4_7 { rlen.wrapping_sub(4) } else { 0 };
    let r4_64 = if is_4_7 {
        ((load_u32_be(rk, 0) as u64) << 32u64) | load_u32_be(rk, r4_off) as u64
    } else {
        0
    };
    let r8_off = if is_8_16 { rlen.wrapping_sub(8) } else { 0 };
    KpTextKey {
        rlen,
        is_4_7,
        is_8_16,
        r4_off,
        r4_64,
        r8_0: if is_8_16 { load_u64_be(rk, 0) } else { 0 },
        r8_off,
        r8_t: if is_8_16 { load_u64_be(rk, r8_off) } else { 0 },
        r_st: if rlen <= 57 {
            (rlen << 1u64).wrapping_add(13)
        } else {
            0
        },
    }
}

#[inline(always)]
pub fn kp_leaf_text_voff(bytes: &[u8], off: u64, content: u64, rlen: u64, r_st_sh: u32) -> u64 {
    let u = bytes.len() as u64;
    if off < content || off.wrapping_add(4) > u {
        return 0;
    }
    let w = load_u32_le(bytes, off);
    if (w & 0x00ff_8080) != r_st_sh {
        return 0;
    }
    let total = (w & 0xff) as u64;
    let hlen = ((w >> 8u32) & 0xff) as u64;
    let s1 = (w >> 24u32) as u8;
    let end_k = hlen.wrapping_add(rlen);
    if total > u.wrapping_sub(off.wrapping_add(1))
        || hlen < 3
        || hlen > 4
        || end_k > total
        || s1 >= 0x80
        || s1 == 10
        || s1 == 11
    {
        return 0;
    }
    let rem = total.wrapping_sub(end_k);
    let w1 = fast_serial_len(s1);
    let tail_ok = if hlen == 3 {
        w1 == rem
    } else {
        let s2 = bytes[off.wrapping_add(4) as usize];
        s2 < 0x80 && s2 != 10 && s2 != 11 && w1.wrapping_add(fast_serial_len(s2)) == rem
    };
    if tail_ok {
        off.wrapping_add(1).wrapping_add(hlen)
    } else {
        0
    }
}

#[inline(always)]
pub fn kp_text_cmp(
    bytes: &[u8],
    voff: u64,
    s0: u64,
    w0: u64,
    rk: &[u8],
    tk: KpTextKey,
) -> (bool, bool) {
    if tk.is_4_7 && s0 == tk.r_st {
        let a64 = ((load_u32_be(bytes, voff) as u64) << 32u64)
            | load_u32_be(bytes, voff.wrapping_add(tk.r4_off)) as u64;
        return (a64 == tk.r4_64, a64 < tk.r4_64);
    }
    if tk.is_8_16 && s0 == tk.r_st {
        let xa = load_u64_be(bytes, voff);
        if xa != tk.r8_0 {
            return (false, xa < tk.r8_0);
        }
        let ta = load_u64_be(bytes, voff.wrapping_add(tk.r8_off));
        return (ta == tk.r8_t, ta < tk.r8_t);
    }
    let raw = kp_cmp_bytes(&bytes[voff as usize..voff.wrapping_add(w0) as usize], rk);
    (raw == KP_EQ, raw < 0)
}

#[inline(always)]
pub fn kp_tail_ok2(bytes: &[u8], body: u64, hlen: u64, wsum: u64, total: u64) -> bool {
    if hlen == 3 {
        wsum == total.wrapping_sub(hlen)
    } else {
        kp_tail_short(bytes, body, hlen, 3, hlen.wrapping_add(wsum), total)
    }
}

#[inline(always)]
pub fn kp_slot_search(
    bytes: &[u8],
    pg: KpPage,
    key: KpKey<'_>,
    lo: &mut u32,
    hi: &mut u32,
    eq_slot: &mut u32,
) -> bool {
    let u = bytes.len() as u64;
    if u > MAX_PAGE_SIZE
        || pg.count > 32768
        || pg.content > u
        || pg.first > pg.content
        || ((pg.count as u64) << 1u64) > pg.content.wrapping_sub(pg.first)
        || *hi > pg.count
        || *lo > *hi
    {
        return false;
    }
    let strict = (pg.flags & 1) != 0;
    let desc0 = (pg.flags & 2) != 0;
    let desc1 = (pg.flags & 4) != 0;
    let (has_text, rk, min_hlen): (bool, &[u8], u64) = match key {
        KpKey::Text1(r) => (true, r, 2),
        KpKey::Int1(_) => (false, &[], 2),
        KpKey::TextInt2(r, _) => (true, r, 3),
        KpKey::IntInt2(_, _) => (false, &[], 3),
    };
    let tk = if has_text {
        kp_text_key(rk)
    } else {
        kp_text_key(&[])
    };
    let (mut l, mut h, mut eq) = (*lo, *hi, *eq_slot);
    if !pg.branch && pg.flags == 0 && pg.max_local >= 127 {
        match key {
            KpKey::Text1(_) => {
                if tk.is_4_7 || tk.is_8_16 {
                    let sh = if tk.is_4_7 {
                        8u64.wrapping_sub(tk.rlen) << 3u64
                    } else {
                        0
                    };
                    let r_mask = u64::MAX.wrapping_shl(sh as u32);
                    let r_key = (tk.r4_64 & 0xffff_ffff_0000_0000)
                        | (tk.r4_64 & 0xffff_ffff).wrapping_shl(sh as u32);
                    let r_st_sh = (tk.r_st as u32) << 16u32;
                    while l < h {
                        let mid = l.wrapping_add(h.wrapping_sub(l) >> 1u32);
                        let off =
                            load_u16_be(bytes, pg.first.wrapping_add((mid as u64) << 1u64)) as u64;
                        let voff = kp_leaf_text_voff(bytes, off, pg.content, tk.rlen, r_st_sh);
                        if voff == 0 {
                            break;
                        }
                        let (is_eq, go_right) = if tk.is_4_7 {
                            let a = if voff.wrapping_add(8) <= u {
                                load_u64_be(bytes, voff) & r_mask
                            } else {
                                ((load_u32_be(bytes, voff) as u64) << 32u64)
                                    | (load_u32_be(bytes, voff.wrapping_add(tk.r4_off)) as u64)
                                        .wrapping_shl(sh as u32)
                            };
                            (a == r_key, a < r_key)
                        } else {
                            let xa = load_u64_be(bytes, voff);
                            if xa != tk.r8_0 {
                                (false, xa < tk.r8_0)
                            } else {
                                let ta = load_u64_be(bytes, voff.wrapping_add(tk.r8_off));
                                (ta == tk.r8_t, ta < tk.r8_t)
                            }
                        };
                        eq = if is_eq { mid } else { eq };
                        l = if go_right { mid.wrapping_add(1) } else { l };
                        h = if go_right { h } else { mid };
                    }
                }
            }
            KpKey::Int1(ri) => {
                while l < h {
                    let mid = l.wrapping_add(h.wrapping_sub(l) >> 1u32);
                    let off =
                        load_u16_be(bytes, pg.first.wrapping_add((mid as u64) << 1u64)) as u64;
                    if off < pg.content || off.wrapping_add(4) > u {
                        break;
                    }
                    let w = load_u32_le(bytes, off);
                    if (w & 0x8080_ff80) != 0x0000_0300 {
                        break;
                    }
                    let total = (w & 0xff) as u64;
                    let s0 = (w >> 16u32) & 0xff;
                    let s1 = (w >> 24u32) as u8;
                    if s0 > 9 || (0x37eu32.wrapping_shr(s0) & 1) == 0 || s1 == 10 || s1 == 11 {
                        break;
                    }
                    let w0 = serial_width_1b(s0 as u8);
                    if 3u64.wrapping_add(w0).wrapping_add(fast_serial_len(s1)) != total
                        || total > u.wrapping_sub(off.wrapping_add(1))
                    {
                        break;
                    }
                    let li = page_int_inline(bytes, off.wrapping_add(4), s0 as u8, w0);
                    let is_eq = li == ri;
                    let go_right = li < ri;
                    eq = if is_eq { mid } else { eq };
                    l = if go_right { mid.wrapping_add(1) } else { l };
                    h = if go_right { h } else { mid };
                }
            }
            _ => {}
        }
    }
    while l < h {
        let mid = l.wrapping_add(h.wrapping_sub(l) >> 1u32);
        let off = load_u16_be(bytes, pg.first.wrapping_add((mid as u64) << 1u64)) as u64;
        if off < pg.content || off >= u || u.wrapping_sub(off) < 4 {
            break;
        }
        let start = if pg.branch {
            let ch = load_u32_be(bytes, off);
            if ch <= 1 || ch == pg.id_raw || ch == pg.lock_pg || ch as u64 > MAX_DB_PAGES {
                break;
            }
            off.wrapping_add(4)
        } else {
            off
        };
        let (total, body) = if start < u && bytes[start as usize] < 0x80 {
            (bytes[start as usize] as u64, start.wrapping_add(1))
        } else {
            page_varint(bytes, start)
        };
        if body == 0
            || body > u
            || total < min_hlen
            || total > pg.max_local
            || total > u.wrapping_sub(body)
        {
            break;
        }
        let hlen = bytes[body as usize] as u64;
        if hlen < min_hlen || hlen >= 0x80 || hlen > total {
            break;
        }
        let s0 = bytes[body.wrapping_add(1) as usize] as u64;
        let voff = body.wrapping_add(hlen);
        let rem = total.wrapping_sub(hlen);
        let mut is_eq = false;
        let go_right: bool;
        match key {
            KpKey::Text1(_) => {
                let w0 = if (tk.is_4_7 || tk.is_8_16) && s0 == tk.r_st {
                    tk.rlen
                } else {
                    if s0 >= 0x80 || !kp_is_text(s0) {
                        break;
                    }
                    s0.wrapping_sub(13) >> 1u64
                };
                if w0 > rem || !kp_tail_fast(bytes, body, hlen, hlen.wrapping_add(w0), total) {
                    break;
                }
                let (ce, cl) = kp_text_cmp(bytes, voff, s0, w0, rk, tk);
                is_eq = ce;
                go_right = if ce { strict } else { cl != desc0 };
            }
            KpKey::Int1(ri) => {
                if !kp_is_int(s0) {
                    break;
                }
                let w0 = serial_width_1b(s0 as u8);
                if w0 > rem || !kp_tail_fast(bytes, body, hlen, hlen.wrapping_add(w0), total) {
                    break;
                }
                let li = page_int_inline(bytes, voff, s0 as u8, w0);
                is_eq = li == ri;
                go_right = if is_eq { strict } else { (li < ri) != desc0 };
            }
            KpKey::TextInt2(_, ri1) => {
                let s1 = bytes[body.wrapping_add(2) as usize] as u64;
                if !kp_is_int(s1) {
                    break;
                }
                let w1 = serial_width_1b(s1 as u8);
                let w0 = if (tk.is_4_7 || tk.is_8_16) && s0 == tk.r_st {
                    tk.rlen
                } else {
                    if s0 >= 0x80 || !kp_is_text(s0) {
                        break;
                    }
                    s0.wrapping_sub(13) >> 1u64
                };
                if w0 > rem
                    || w1 > rem.wrapping_sub(w0)
                    || !kp_tail_ok2(bytes, body, hlen, w0.wrapping_add(w1), total)
                {
                    break;
                }
                let (c0_eq, c0_lt) = kp_text_cmp(bytes, voff, s0, w0, rk, tk);
                if !c0_eq {
                    go_right = c0_lt != desc0;
                } else {
                    let li = page_int_inline(bytes, voff.wrapping_add(w0), s1 as u8, w1);
                    is_eq = li == ri1;
                    go_right = if is_eq { strict } else { (li < ri1) != desc1 };
                }
            }
            KpKey::IntInt2(ri0, ri1) => {
                let s1 = bytes[body.wrapping_add(2) as usize] as u64;
                if !kp_is_int(s0) || !kp_is_int(s1) {
                    break;
                }
                let w0 = serial_width_1b(s0 as u8);
                let w1 = serial_width_1b(s1 as u8);
                if w0.wrapping_add(w1) > rem
                    || !kp_tail_ok2(bytes, body, hlen, w0.wrapping_add(w1), total)
                {
                    break;
                }
                let li0 = page_int_inline(bytes, voff, s0 as u8, w0);
                if li0 != ri0 {
                    go_right = (li0 < ri0) != desc0;
                } else {
                    let li1 = page_int_inline(bytes, voff.wrapping_add(w0), s1 as u8, w1);
                    is_eq = li1 == ri1;
                    go_right = if is_eq { strict } else { (li1 < ri1) != desc1 };
                }
            }
        }
        eq = if !go_right && is_eq { mid } else { eq };
        l = if go_right { mid.wrapping_add(1) } else { l };
        h = if go_right { h } else { mid };
    }
    *lo = l;
    *hi = h;
    *eq_slot = eq;
    l == h
}

/// Fast local-cell binary search for single-term BINARY TEXT (1-byte header & serials).
/// Returns `true` if the full range `[lo, hi)` resolved; `false` leaves `(lo, hi, eq_slot)`
/// at the unresolved midpoint for the general zero-copy loop to handle.
pub fn kp_slot_text1(
    bytes: &[u8],
    id_raw: u32,
    lock_pg: u32,
    first: u64,
    content: u64,
    count: u32,
    kind: SlotKind,
    max_local: u64,
    rk: &[u8],
    flags: u8,
    lo: &mut u32,
    hi: &mut u32,
    eq_slot: &mut u32,
) -> bool {
    let pg = KpPage {
        id_raw,
        lock_pg,
        first,
        content,
        count,
        max_local,
        branch: matches!(kind, SlotKind::Branch),
        flags,
    };
    kp_slot_search(bytes, pg, KpKey::Text1(rk), lo, hi, eq_slot)
}

/// Fast local-cell binary search for single-term INT (1-byte header & serials).
pub fn kp_slot_int1(
    bytes: &[u8],
    id_raw: u32,
    lock_pg: u32,
    first: u64,
    content: u64,
    count: u32,
    kind: SlotKind,
    max_local: u64,
    ri: i64,
    flags: u8,
    lo: &mut u32,
    hi: &mut u32,
    eq_slot: &mut u32,
) -> bool {
    let pg = KpPage {
        id_raw,
        lock_pg,
        first,
        content,
        count,
        max_local,
        branch: matches!(kind, SlotKind::Branch),
        flags,
    };
    kp_slot_search(bytes, pg, KpKey::Int1(ri), lo, hi, eq_slot)
}

/// Fast local-cell binary search for 2-term `(TEXT BINARY, INT)` (1-byte header & serials).
pub fn kp_slot_text_int2(
    bytes: &[u8],
    id_raw: u32,
    lock_pg: u32,
    first: u64,
    content: u64,
    count: u32,
    kind: SlotKind,
    max_local: u64,
    rk0: &[u8],
    ri1: i64,
    flags: u8,
    lo: &mut u32,
    hi: &mut u32,
    eq_slot: &mut u32,
) -> bool {
    let pg = KpPage {
        id_raw,
        lock_pg,
        first,
        content,
        count,
        max_local,
        branch: matches!(kind, SlotKind::Branch),
        flags,
    };
    kp_slot_search(bytes, pg, KpKey::TextInt2(rk0, ri1), lo, hi, eq_slot)
}

/// Fast local-cell binary search for 2-term `(INT, INT)` (1-byte header & serials).
pub fn kp_slot_int_int2(
    bytes: &[u8],
    id_raw: u32,
    lock_pg: u32,
    first: u64,
    content: u64,
    count: u32,
    kind: SlotKind,
    max_local: u64,
    ri0: i64,
    ri1: i64,
    flags: u8,
    lo: &mut u32,
    hi: &mut u32,
    eq_slot: &mut u32,
) -> bool {
    let pg = KpPage {
        id_raw,
        lock_pg,
        first,
        content,
        count,
        max_local,
        branch: matches!(kind, SlotKind::Branch),
        flags,
    };
    kp_slot_search(bytes, pg, KpKey::IntInt2(ri0, ri1), lo, hi, eq_slot)
}

#[inline]
pub fn kp_cmp_text(a: &[u8], b: &[u8], coll: u8) -> i8 {
    if coll == 0 {
        return kp_cmp_bytes(a, b);
    }
    if coll == 2 {
        return kp_cmp_bytes(&a[..rtrim_len(a) as usize], &b[..rtrim_len(b) as usize]);
    }
    kp_ord_i8(compare_text_slice(a, b, Collation::NoCase))
}

pub fn kp_cmp_slow(left: &[u8], lt: u64, lo: u64, right: &[u8], rt: u64, ro: u64, coll: u8) -> i8 {
    let Ok(lv) = val_from_serial(left, lt, lo) else {
        return KP_FALLBACK;
    };
    let Ok(rv) = val_from_serial(right, rt, ro) else {
        return KP_FALLBACK;
    };
    let c = if coll == 1 {
        Collation::NoCase
    } else if coll == 2 {
        Collation::RTrim
    } else {
        Collation::Binary
    };
    kp_ord_i8(admit_value_cmp(lv, left, rv, right, c))
}

#[inline]
pub fn kp_cmp_term(
    left: &[u8],
    lt: u64,
    lo: u64,
    right: &[u8],
    rt: u64,
    ro: u64,
    ri: i64,
    coll: u8,
) -> i8 {
    if lt >= 13 && rt >= 13 && ((lt & 1) == 1) && ((rt & 1) == 1) {
        let lw = (lt - 13) >> 1;
        let rw = (rt - 13) >> 1;
        return kp_cmp_text(
            &left[lo as usize..(lo + lw) as usize],
            &right[ro as usize..(ro + rw) as usize],
            coll,
        );
    }
    if lt != 0 && lt <= 9 && lt != 7 && rt != 0 && rt <= 9 && rt != 7 {
        let li = page_int(left, lo, lt as u8);
        return if li < ri {
            KP_LESS
        } else if li > ri {
            KP_GREATER
        } else {
            KP_EQ
        };
    }
    if lt == 7 && rt == 7 {
        let lf = f64::from_bits(load_u64_be(left, lo));
        let rf = f64::from_bits(load_u64_be(right, ro));
        let lnan = lf.is_nan();
        let rnan = rf.is_nan();
        if lnan || rnan {
            return if lnan && rnan {
                KP_EQ
            } else if lnan {
                KP_LESS
            } else {
                KP_GREATER
            };
        }
        return if lf < rf {
            KP_LESS
        } else if lf > rf {
            KP_GREATER
        } else {
            KP_EQ
        };
    }
    if lt == 0 && rt == 0 {
        return KP_EQ;
    }
    if lt >= 12 && rt >= 12 && ((lt & 1) == 0) && ((rt & 1) == 0) {
        let lw = (lt - 12) >> 1;
        let rw = (rt - 12) >> 1;
        return kp_cmp_bytes(
            &left[lo as usize..(lo + lw) as usize],
            &right[ro as usize..(ro + rw) as usize],
        );
    }
    kp_cmp_slow(left, lt, lo, right, rt, ro, coll)
}

/// Validate a complete record header and exact body length, storing the first 8 columns.
/// Returns `std.u64.MAX` on malformed headers or reserved serials 10/11.
#[inline]
pub fn kp_scan_header(rec: &[u8], types: &mut [u64; 8], offs: &mut [u32; 8]) -> u64 {
    let n = rec.len() as u64;
    if n == 0 || n > 0xffff_ffff {
        return u64::MAX;
    }
    let b0 = rec[0];
    let (hlen, first) = if b0 < 0x80 {
        (b0 as u64, 1u64)
    } else {
        page_varint(rec, 0)
    };
    if first == 0 || hlen < first || hlen > n || hlen > 98_307 {
        return u64::MAX;
    }
    let hdr = &rec[..hlen as usize];
    let mut at = first;
    let mut body = hlen;
    let mut col = 0u64;
    while at < hlen {
        let b = hdr[at as usize];
        let (s, next) = if b < 0x80 {
            (b as u64, at + 1)
        } else {
            page_varint(hdr, at)
        };
        if next == 0 {
            return u64::MAX;
        }
        let w = kp_serial_width(s);
        if w > n - body {
            return u64::MAX;
        }
        if col < KP_MAX_FIELDS {
            types[col as usize] = s;
            offs[col as usize] = body as u32;
        }
        body += w;
        at = next;
        col += 1;
    }
    if body != n {
        return u64::MAX;
    }
    col
}

#[inline]
pub fn kp_validate_tail(hdr: &[u8], start: u64, init_body: u64, total: u64) -> bool {
    let hlen = hdr.len() as u64;
    let mut at = start;
    let mut body = init_body;
    while at < hlen {
        let b = hdr[at as usize];
        let (s, next) = if b < 0x80 {
            (b as u64, at + 1)
        } else {
            page_varint(hdr, at)
        };
        if next == 0 {
            return false;
        }
        let w = kp_serial_width(s);
        if w > total - body {
            return false;
        }
        body += w;
        at = next;
    }
    body == total
}

pub fn key_probe_new(spec: &TreeSpec, right: &[u8], terms: u32) -> KeyProbe {
    let mut out = KeyProbe {
        valid: false,
        terms: 0,
        min_cols: 0,
        desc_mask: 0,
        seq: true,
        r_types: [0; 8],
        r_offs: [0; 8],
        r_ints: [0; 8],
        fields: [0; 8],
        colls: [0; 8],
    };
    let lim = terms as u64;
    if lim == 0 || lim > KP_MAX_TERMS || lim > spec.order.len() as u64 {
        return out;
    }
    let mut r_all_types = [0u64; 8];
    let mut r_all_offs = [0u32; 8];
    let cols = kp_scan_header(right, &mut r_all_types, &mut r_all_offs);
    if cols == u64::MAX {
        return out;
    }
    let nslots = spec.slots.len() as u64;
    let mut max_f = 0u64;
    let mut seq = true;
    let mut desc = 0u8;
    for t in 0..lim {
        let term = spec.order[t as usize];
        let slot = term.field as u64;
        if slot >= KP_MAX_FIELDS || slot >= nslots || slot >= cols {
            return out;
        }
        if slot != t {
            seq = false;
        }
        if slot > max_f {
            max_f = slot;
        }
        let st = r_all_types[slot as usize];
        let so = r_all_offs[slot as usize];
        out.r_types[t as usize] = st;
        out.r_offs[t as usize] = so;
        if st != 0 && st <= 9 && st != 7 {
            out.r_ints[t as usize] = page_int(right, so as u64, st as u8);
        }
        out.fields[t as usize] = slot as u8;
        out.colls[t as usize] = kp_coll_tag(term.coll);
        if matches!(term.direction, Direction::Desc) {
            desc |= 1 << t as u8;
        }
    }
    out.valid = true;
    out.terms = lim as u8;
    out.min_cols = (max_f + 1) as u8;
    out.desc_mask = desc;
    out.seq = seq;
    out
}

#[inline]
pub fn kp_cmp_local_1(probe: &KeyProbe, left: &[u8], right: &[u8]) -> i8 {
    let n = left.len() as u64;
    if n < 2 || n > 0xffff_ffff {
        return KP_FALLBACK;
    }
    let b0 = left[0];
    let (hlen, first) = if b0 < 0x80 {
        (b0 as u64, 1u64)
    } else {
        page_varint(left, 0)
    };
    if first == 0 || hlen <= first || hlen > n || hlen > 98_307 {
        return KP_FALLBACK;
    }
    let hdr = &left[..hlen as usize];
    let b1 = hdr[first as usize];
    let (s0, at) = if b1 < 0x80 {
        (b1 as u64, first + 1)
    } else {
        page_varint(hdr, first)
    };
    if at == 0 {
        return KP_FALLBACK;
    }
    let w0 = kp_serial_width(s0);
    if w0 > n - hlen {
        return KP_FALLBACK;
    }
    if !kp_validate_tail(hdr, at, hlen + w0, n) {
        return KP_FALLBACK;
    }
    let o = kp_cmp_term(
        left,
        s0,
        hlen,
        right,
        probe.r_types[0],
        probe.r_offs[0] as u64,
        probe.r_ints[0],
        probe.colls[0],
    );
    if (probe.desc_mask & 1) != 0 && o != KP_FALLBACK {
        -o
    } else {
        o
    }
}

#[inline]
pub fn kp_cmp_local_2(probe: &KeyProbe, left: &[u8], right: &[u8]) -> i8 {
    let n = left.len() as u64;
    if n < 3 || n > 0xffff_ffff {
        return KP_FALLBACK;
    }
    let b0 = left[0];
    let (hlen, first) = if b0 < 0x80 {
        (b0 as u64, 1u64)
    } else {
        page_varint(left, 0)
    };
    if first == 0 || hlen <= first || hlen > n || hlen > 98_307 {
        return KP_FALLBACK;
    }
    let hdr = &left[..hlen as usize];
    let b1 = hdr[first as usize];
    let (s0, at1) = if b1 < 0x80 {
        (b1 as u64, first + 1)
    } else {
        page_varint(hdr, first)
    };
    if at1 == 0 || at1 >= hlen {
        return KP_FALLBACK;
    }
    let w0 = kp_serial_width(s0);
    if w0 > n - hlen {
        return KP_FALLBACK;
    }
    let o1 = hlen + w0;
    let b2 = hdr[at1 as usize];
    let (s1, at2) = if b2 < 0x80 {
        (b2 as u64, at1 + 1)
    } else {
        page_varint(hdr, at1)
    };
    if at2 == 0 {
        return KP_FALLBACK;
    }
    let w1 = kp_serial_width(s1);
    if w1 > n - o1 {
        return KP_FALLBACK;
    }
    if !kp_validate_tail(hdr, at2, o1 + w1, n) {
        return KP_FALLBACK;
    }
    let c0 = kp_cmp_term(
        left,
        s0,
        hlen,
        right,
        probe.r_types[0],
        probe.r_offs[0] as u64,
        probe.r_ints[0],
        probe.colls[0],
    );
    if c0 != KP_EQ {
        return if (probe.desc_mask & 1) != 0 && c0 != KP_FALLBACK {
            -c0
        } else {
            c0
        };
    }
    let c1 = kp_cmp_term(
        left,
        s1,
        o1,
        right,
        probe.r_types[1],
        probe.r_offs[1] as u64,
        probe.r_ints[1],
        probe.colls[1],
    );
    if (probe.desc_mask & 2) != 0 && c1 != KP_FALLBACK {
        -c1
    } else {
        c1
    }
}

pub fn kp_cmp_local_gen(probe: &KeyProbe, left: &[u8], right: &[u8]) -> i8 {
    let mut l_types = [0u64; 8];
    let mut l_offs = [0u32; 8];
    let cols = kp_scan_header(left, &mut l_types, &mut l_offs);
    if cols == u64::MAX || cols < probe.min_cols as u64 {
        return KP_FALLBACK;
    }
    let lim = probe.terms as u64;
    for t in 0..lim {
        let f = probe.fields[t as usize] as u64;
        let o = kp_cmp_term(
            left,
            l_types[f as usize],
            l_offs[f as usize] as u64,
            right,
            probe.r_types[t as usize],
            probe.r_offs[t as usize] as u64,
            probe.r_ints[t as usize],
            probe.colls[t as usize],
        );
        if o != KP_EQ {
            return if ((probe.desc_mask >> t as u8) & 1) != 0 && o != KP_FALLBACK {
                -o
            } else {
                o
            };
        }
    }
    KP_EQ
}

/// Zero-copy comparison of complete record `left` against a pre-decoded `probe`
/// over `right`. Returns `KP_LESS`/`KP_EQ`/`KP_GREATER`, or `KP_FALLBACK`
/// when `left` is malformed, uses reserved serials 10/11, or misses a column.
#[inline]
pub fn compare_probe_local(probe: &KeyProbe, left: &[u8], right: &[u8]) -> i8 {
    if !probe.valid {
        return KP_FALLBACK;
    }
    if probe.seq {
        if probe.terms == 1 {
            return kp_cmp_local_1(probe, left, right);
        }
        if probe.terms == 2 {
            return kp_cmp_local_2(probe, left, right);
        }
    }
    kp_cmp_local_gen(probe, left, right)
}

pub fn compare_record(
    spec: &TreeSpec,
    left: &[u8],
    right: &[u8],
    terms: u32,
    tmp: &mut Decode,
) -> Result<Ordering, Error> {
    compare_split(spec, left, right, terms, &mut tmp.left, &mut tmp.right)
}

/// Scalar fast path for sequential `compare_split` (1..=KP_MAX_TERMS) with 1-byte headers
/// and 1-byte serials, avoiding `KeyProbe` stack-array initialization on one-shot comparisons.
#[inline]
pub fn kp_compare_fast(spec: &TreeSpec, left: &[u8], right: &[u8], terms: u32) -> i8 {
    let ln = left.len() as u64;
    let rn = right.len() as u64;
    if ln < 2
        || rn < 2
        || ln > 0xffff_ffff
        || rn > 0xffff_ffff
        || terms as u64 > spec.order.len() as u64
    {
        return KP_FALLBACK;
    }
    let lh = left[0] as u64;
    let rh = right[0] as u64;
    if lh >= 0x80 || rh >= 0x80 || lh > ln || rh > rn {
        return KP_FALLBACK;
    }
    let t0 = spec.order[0];
    if t0.field != 0 || spec.slots.is_empty() {
        return KP_FALLBACK;
    }
    if terms == 1 {
        if lh < 2 || rh < 2 {
            return KP_FALLBACK;
        }
        let ls0 = left[1] as u64;
        let rs0 = right[1] as u64;
        if ls0 >= 0x80 || rs0 >= 0x80 {
            return KP_FALLBACK;
        }
        let lw0 = kp_serial_width(ls0);
        let rw0 = kp_serial_width(rs0);
        if lw0 > ln - lh || rw0 > rn - rh {
            return KP_FALLBACK;
        }
        if !kp_tail_short(left, 0, lh, 2, lh + lw0, ln)
            || !kp_tail_short(right, 0, rh, 2, rh + rw0, rn)
        {
            return KP_FALLBACK;
        }
        let ri0 = if kp_is_int(rs0) {
            page_int(right, rh, rs0 as u8)
        } else {
            0
        };
        let o = kp_cmp_term(left, ls0, lh, right, rs0, rh, ri0, kp_coll_tag(t0.coll));
        return if matches!(t0.direction, Direction::Desc) && o != KP_FALLBACK {
            -o
        } else {
            o
        };
    }
    if terms == 2 {
        let t1 = spec.order[1];
        if t1.field != 1 || spec.slots.len() < 2 || lh < 3 || rh < 3 {
            return KP_FALLBACK;
        }
        let ls0 = left[1] as u64;
        let ls1 = left[2] as u64;
        let rs0 = right[1] as u64;
        let rs1 = right[2] as u64;
        if ls0 >= 0x80 || ls1 >= 0x80 || rs0 >= 0x80 || rs1 >= 0x80 {
            return KP_FALLBACK;
        }
        let lw0 = kp_serial_width(ls0);
        let rw0 = kp_serial_width(rs0);
        if lw0 > ln - lh || rw0 > rn - rh {
            return KP_FALLBACK;
        }
        let lw1 = kp_serial_width(ls1);
        let rw1 = kp_serial_width(rs1);
        let lo1 = lh + lw0;
        let ro1 = rh + rw0;
        if lw1 > ln - lo1 || rw1 > rn - ro1 {
            return KP_FALLBACK;
        }
        if !kp_tail_short(left, 0, lh, 3, lo1 + lw1, ln)
            || !kp_tail_short(right, 0, rh, 3, ro1 + rw1, rn)
        {
            return KP_FALLBACK;
        }
        let ri0 = if kp_is_int(rs0) {
            page_int(right, rh, rs0 as u8)
        } else {
            0
        };
        let c0 = kp_cmp_term(left, ls0, lh, right, rs0, rh, ri0, kp_coll_tag(t0.coll));
        if c0 != KP_EQ {
            return if matches!(t0.direction, Direction::Desc) && c0 != KP_FALLBACK {
                -c0
            } else {
                c0
            };
        }
        let ri1 = if kp_is_int(rs1) {
            page_int(right, ro1, rs1 as u8)
        } else {
            0
        };
        let c1 = kp_cmp_term(left, ls1, lo1, right, rs1, ro1, ri1, kp_coll_tag(t1.coll));
        return if matches!(t1.direction, Direction::Desc) && c1 != KP_FALLBACK {
            -c1
        } else {
            c1
        };
    }
    let lim = terms as u64;
    if lim >= 3 && lim <= KP_MAX_TERMS {
        if (spec.slots.len() as u64) < lim || lh < 1 + lim || rh < 1 + lim {
            return KP_FALLBACK;
        }
        let mut lo = lh;
        let mut ro = rh;
        for i in 0..lim {
            let term = spec.order[i as usize];
            if term.field as u64 != i {
                return KP_FALLBACK;
            }
            let ls = left[(1 + i) as usize] as u64;
            let rs = right[(1 + i) as usize] as u64;
            if ls >= 0x80 || rs >= 0x80 {
                return KP_FALLBACK;
            }
            let lw = kp_serial_width(ls);
            let rw = kp_serial_width(rs);
            if lw > ln - lo || rw > rn - ro {
                return KP_FALLBACK;
            }
            let ri = if kp_is_int(rs) {
                page_int(right, ro, rs as u8)
            } else {
                0
            };
            let c = kp_cmp_term(left, ls, lo, right, rs, ro, ri, kp_coll_tag(term.coll));
            if c == KP_FALLBACK {
                return KP_FALLBACK;
            }
            lo += lw;
            ro += rw;
            if c != KP_EQ {
                if !kp_tail_short(left, 0, lh, 2 + i, lo, ln)
                    || !kp_tail_short(right, 0, rh, 2 + i, ro, rn)
                {
                    return KP_FALLBACK;
                }
                return if matches!(term.direction, Direction::Desc) {
                    -c
                } else {
                    c
                };
            }
        }
        if !kp_tail_short(left, 0, lh, 1 + lim, lo, ln)
            || !kp_tail_short(right, 0, rh, 1 + lim, ro, rn)
        {
            return KP_FALLBACK;
        }
        return KP_EQ;
    }
    KP_FALLBACK
}

/// compare_record over split header scratch, so a caller can compare
/// against bytes it holds in another field of the same work area.
pub fn compare_split(
    spec: &TreeSpec,
    left: &[u8],
    right: &[u8],
    terms: u32,
    lrec: &mut Rec,
    rrec: &mut Rec,
) -> Result<Ordering, Error> {
    if terms >= 1 && terms <= KP_MAX_TERMS as u32 {
        let fast = kp_compare_fast(spec, left, right, terms);
        if fast != KP_FALLBACK {
            return Ok(kp_i8_ord(fast));
        }
    }
    let probe = key_probe_new(spec, right, terms);
    if probe.valid {
        let r = compare_probe_local(&probe, left, right);
        if r != KP_FALLBACK {
            return Ok(kp_i8_ord(r));
        }
    }
    compare_split_slow(spec, left, right, terms, lrec, rrec)
}

pub fn compare_split_slow(
    spec: &TreeSpec,
    left: &[u8],
    right: &[u8],
    terms: u32,
    lrec: &mut Rec,
    rrec: &mut Rec,
) -> Result<Ordering, Error> {
    checked_record(left, left.len() as u64, lrec)?;
    checked_record(right, right.len() as u64, rrec)?;
    if terms as u64 > spec.order.len() as u64 {
        return Err(Error::Corrupt);
    }
    let limit = terms as u64;
    let mut t: u64 = 0;
    while t < limit {
        let term = spec.order[t as usize];
        let slot = term.field as u64;
        if slot >= spec.slots.len() as u64
            || slot >= lrec.types.len() as u64
            || slot >= rrec.types.len() as u64
        {
            return Err(Error::Corrupt);
        }
        let lv = rec_val(left, lrec, slot)?;
        let rv = rec_val(right, rrec, slot)?;
        let ord = admit_value_cmp(lv, left, rv, right, term.coll);
        let directed = if matches!(term.direction, Direction::Desc) {
            flip_ord(ord)
        } else {
            ord
        };
        if !matches!(directed, Ordering::Equal) {
            return Ok(directed);
        }
        t += 1;
    }
    Ok(Ordering::Equal)
}

/// Read-only layouts retain every distinct clustered term; reconstructing
/// them from projected slots loses repeated columns and their collations.
pub fn reader_primary(
    t: &Table,
    tid: TableId,
    id: TreeId,
    root: PageId,
) -> Result<TreeSpec, Error> {
    if let Some(key) = &t.cluster {
        return primary_spec(t, &key.terms, tid, id, root);
    }
    primary_spec(t, &[], tid, id, root)
}

pub fn reader_unique(
    t: &Table,
    ix: &DbIndex,
    count: u64,
    ti: u64,
    defs: &mut Vec<CachedDef>,
    hash_key: SipKey,
) -> UniquePrefix {
    if ix.layout.keys.is_empty() {
        return UniquePrefix::None;
    }
    if ix.sql.is_empty() {
        ensure_table_def(&t.sql, count, ti, defs, hash_key);
        if let CachedDef::Ready(d) = &defs[ti as usize] {
            for auto in d.autos.iter() {
                if name_eq(&auto.name, &ix.name) {
                    return UniquePrefix::Terms(auto.layout.keys.len() as u64 as u32);
                }
            }
        }
    } else if ix.unique {
        if !t.without_rowid {
            return UniquePrefix::Terms(ix.layout.keys.len() as u64 as u32);
        }
        if let Some(bound) = write_index(&ix.sql, t).ok() {
            return UniquePrefix::Terms(bound.layout.keys.len() as u64 as u32);
        }
    }
    UniquePrefix::None
}

pub fn read_catalog(p: &mut Pager, at: VisibilityAt) -> Result<Catalog, Error> {
    read_catalog_with_key(p, at, default_hash_key())
}

pub fn read_catalog_with_key(
    p: &mut Pager,
    at: VisibilityAt,
    hash_key: SipKey,
) -> Result<Catalog, Error> {
    if matches!(at, VisibilityAt::Committed) && p.edits.live.is_some() {
        return Err(Error::Transaction);
    }
    let mut defs: Vec<CachedDef> = Vec::new();
    let mut s = load_schema_with(p, &mut defs, hash_key)?;
    let mut trees: Vec<TreeSpec> = vec![schema_tree()];
    let mut rules: Vec<Rules> = Vec::new();
    for ti in 0..s.tables.len() as u64 {
        let t = &s.tables[ti as usize];
        let primary = TreeId {
            raw: trees.len() as u64 as u32,
        };
        trees.push(reader_primary(
            t,
            TableId { raw: ti as u32 },
            primary,
            catalog_root(p, t.root)?,
        )?);
        let mut secondaries: Vec<TreeId> = Vec::new();
        for ii in 0..s.indexes.len() as u64 {
            let ix = &s.indexes[ii as usize];
            if !name_eq(&ix.table, &t.name) {
                continue;
            }
            let id = TreeId {
                raw: trees.len() as u64 as u32,
            };
            let unique = reader_unique(t, ix, s.tables.len() as u64, ti, &mut defs, hash_key);
            let pred = if !ix.predicate.is_empty() {
                Some(bind_partial_expr(t, &ix.predicate)?)
            } else {
                None
            };
            trees.push(secondary_spec(
                t,
                &ix.layout.keys,
                unique,
                IndexId { raw: ii as u32 },
                id,
                catalog_root(p, ix.root)?,
                &pred,
            ));
            if matches!(unique, UniquePrefix::Terms(_)) {
                s.indexes[ii as usize].unique = true;
            }
            secondaries.push(id);
        }
        rules.push(Rules {
            primary,
            secondaries,
            required: Vec::new(),
            checks: Vec::new(),
            defaults: Vec::new(),
            strict: Vec::new(),
            primary_index: None,
            has_references: false,
        });
    }
    Ok(Catalog {
        epoch: p.schema_epoch,
        schema: s,
        trees,
        tables: rules,
        objects: None,
    })
}
