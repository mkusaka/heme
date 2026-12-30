use crate::*;

pub fn schema_edit(
    cat: &Catalog,
    layout: Epoch,
    sql: &str,
    trust: SchemaTrust,
) -> Result<SchemaEdit, Error> {
    let mut p = Parser {
        b: sql.as_bytes(),
        toks: tokenize(sql.as_bytes())?,
        params: &[],
        pos: 0,
        depth: 0,
        parameter_uses: 0,
        syntax: SyntaxUse::Direct,
        slots: None,
        seen_with: false,
    };
    if p.word("ALTER") {
        let mut ad = Ddl {
            b: sql.as_bytes(),
            at: 0,
        };
        let _ = ad.accept("ALTER");
        let mut is_add_col = false;
        if ad.accept("TABLE") {
            if let Ok(tt) = object_name(&mut ad) {
                let tn = span_text(sql.as_bytes(), tt);
                if cat.schema.fts_index(&tn).is_some() || fts_is_shadow(&cat.schema, &tn) {
                    return Err(Error::Unsupported);
                }
            }
            if ad.accept("ADD") && !ad.is_word("CHECK") && !ad.is_word("CONSTRAINT") {
                is_add_col = true;
            }
        }
        if !is_add_col
            && let Some(o) = &cat.objects
            && !o.triggers.is_empty()
        {
            return Err(Error::Unsupported);
        }
        let lines = catalog_lines(cat)?;
        let mut delta = plan_alter(cat, &lines, sql)?;
        delta.stamp = layout;
        return Ok(SchemaEdit::Delta(delta));
    }
    let create = p.consume("CREATE");
    if !create {
        p.expect("DROP")?;
    }
    if p.word("VIEW") || p.word("TRIGGER") {
        let lines = catalog_lines(cat)?;
        let mut delta = if p.word("TRIGGER") {
            plan_trigger(cat, &lines, sql)?
        } else {
            plan_view(cat, &lines, sql)?
        };
        delta.stamp = layout;
        if delta.edits.is_empty() {
            return Ok(SchemaEdit::NoChange);
        }
        return Ok(SchemaEdit::Delta(delta));
    }
    if create && p.word("VIRTUAL") {
        let (ft, opt) = fts_parse_ddl_if(sql)?;
        let ti = cat.schema.table_index(&ft.name);
        let vi = cat.schema.view_index(&ft.name);
        let fi = cat.schema.fts_index(&ft.name);
        let ii = ss_index_of(cat, &ft.name);
        let existing = if ti.is_some() {
            ti
        } else if vi.is_some() {
            vi
        } else {
            fi
        };
        if ii.is_some() {
            return Err(Error::Sql(0));
        }
        if existing.is_some() {
            if opt {
                return Ok(SchemaEdit::NoChange);
            }
            return Err(Error::Sql(0));
        }
        let mut si = 0u32;
        while si < fts_shadow_count(&ft) {
            let (sn, _, _) = fts_shadow_sql(&ft, si);
            if cat.schema.table_index(&sn).is_some()
                || cat.schema.view_index(&sn).is_some()
                || cat.schema.fts_index(&sn).is_some()
                || ss_index_of(cat, &sn).is_some()
            {
                return Err(Error::Sql(0));
            }
            si += 1;
        }
        return Ok(SchemaEdit::CreateFts(ft));
    }
    if p.word("VIRTUAL") || p.word("TEMP") || p.word("TEMPORARY") {
        return Err(Error::Unsupported);
    }
    let unique = create && p.consume("UNIQUE");
    let table = !unique && p.consume("TABLE");
    if !table {
        p.expect("INDEX")?;
    }
    let optional = p.consume("IF");
    if optional {
        if create {
            p.expect("NOT")?;
        }
        p.expect("EXISTS")?;
    }
    let name = ddl_name(sql)?;
    let _ = main_name(&mut p)?;
    let ti = cat.schema.table_index(&name);
    let ii = ss_index_of(cat, &name);
    let vi = cat.schema.view_index(&name);
    if create {
        // The whole statement is checked before an IF NOT EXISTS no-op or a
        // schema row: stock SQLite must be able to reparse what we store.
        if table {
            let def = write_table_with_key(sql, cat.schema.hash_key)?;
            let mut retained = 0u64;
            let checks = ss_check_exprs(&def.table, &def.checks, &mut retained)?;
            let untrusted_check = checks_have_untrusted(&checks);
            let _ = ss_default_exprs(&def.table, DefaultExprMode::Strict, &mut retained)?;
            let fi = cat.schema.fts_index(&name);
            if (vi.is_some() || fi.is_some()) && !optional {
                return Err(Error::Sql(0));
            }
            let named = if ti.is_some() {
                ti
            } else if vi.is_some() {
                vi
            } else {
                fi
            };
            ss_create_target(&name, named, ii, optional)?;
            if named.is_some() {
                return Ok(SchemaEdit::NoChange);
            }
            if matches!(trust, SchemaTrust::Untrusted) && untrusted_check {
                return Err(Error::Sql(0));
            }
            Ok(SchemaEdit::CreateTable {
                def,
                untrusted_check,
            })
        } else {
            p.expect("ON")?;
            let owner = p.ident()?;
            if cat.schema.fts_index(&owner).is_some() {
                return Err(Error::Sql(0));
            }
            if fts_is_shadow(&cat.schema, &owner) {
                return Err(Error::Unsupported);
            }
            if is_schema_table(&owner) {
                return Err(Error::Sql(0));
            }
            let Some(oi) = cat.schema.table_index(&owner) else {
                return Err(Error::NotFound);
            };
            if admit_prefix(&owner, "sqlite_") {
                return Err(Error::Sql(0));
            }
            let ix = write_index(sql, &cat.schema.tables[oi as usize])?;
            if vi.is_some() || cat.schema.fts_index(&name).is_some() {
                return Err(Error::Sql(0));
            }
            ss_create_target(&name, ii, ti, optional)?;
            if ii.is_some() {
                return Ok(SchemaEdit::NoChange);
            }
            Ok(SchemaEdit::CreateIndex(ix))
        }
    } else {
        end_statement(&p)?;
        if table && vi.is_some() {
            return Err(Error::Sql(0));
        }
        if table
            && ti.is_some()
            && (name_eq(&name, "sqlite_sequence") || fts_is_shadow(&cat.schema, &name))
        {
            return Err(Error::Unsupported);
        }
        if table
            && ti.is_none()
            && let Some(fi) = cat.schema.fts_index(&name)
        {
            let ft = &cat.schema.fts[fi as usize];
            let mut names: Vec<Str> = vec![ft.name.to_text()];
            let mut trees: Vec<TreeId> = Vec::new();
            let mut si = 0u32;
            while si < fts_shadow_count(ft) {
                let (sn, _, _) = fts_shadow_sql(ft, si);
                let Some(sti) = cat.schema.table_index(&sn) else {
                    return Err(Error::Corrupt);
                };
                let st = &cat.schema.tables[sti as usize];
                names.push(st.name.to_text());
                for j in 0..cat.schema.indexes.len() as u64 {
                    if name_eq(&cat.schema.indexes[j as usize].table, &st.name) {
                        names.push(cat.schema.indexes[j as usize].name.to_text());
                        trees.push(ss_index_tree(cat, j)?);
                    }
                }
                trees.push(cat.tables[sti as usize].primary);
                si += 1;
            }
            return Ok(SchemaEdit::Drop(names, trees));
        }
        if (table && ti.is_none()) || (!table && ii.is_none()) {
            if optional {
                return Ok(SchemaEdit::NoChange);
            }
            return Err(Error::NotFound);
        }
        let mut names: Vec<Str> = Vec::new();
        let mut trees: Vec<TreeId> = Vec::new();
        if table {
            let Some(i) = ti else {
                return Err(Error::NotFound);
            };
            let t = &cat.schema.tables[i as usize];
            names.push(t.name.to_text());
            for j in 0..cat.schema.indexes.len() as u64 {
                if name_eq(&cat.schema.indexes[j as usize].table, &t.name) {
                    names.push(cat.schema.indexes[j as usize].name.to_text());
                    trees.push(ss_index_tree(cat, j)?);
                }
            }
            trees.push(cat.tables[i as usize].primary);
        } else {
            let Some(j) = ii else {
                return Err(Error::NotFound);
            };
            // A constraint's automatic index lives and dies with its table.
            if cat.schema.indexes[j as usize].sql.is_empty() {
                return Err(Error::Unsupported);
            }
            names.push(cat.schema.indexes[j as usize].name.to_text());
            trees.push(ss_index_tree(cat, j)?);
        }
        Ok(SchemaEdit::Drop(names, trees))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatColumn {
    Table,
    Index,
}

#[derive(Clone, Copy, Debug)]
pub struct StatDeletePlan {
    pub table: u64,
    pub slot: u64,
    pub affinity: Affinity,
}

/// Validate every present `sqlite_stat1` through `sqlite_stat4` table (including
/// a stat table being dropped) for shape and `DELETE` foreign-key rules, and
/// return the surviving stat tables to scan for `target`.
pub fn plan_stat_delete(
    cat: &Catalog,
    rules: &RuleState,
    field: StatColumn,
    target: &str,
) -> Result<Vec<StatDeletePlan>, Error> {
    let want_col = match field {
        StatColumn::Table => Str::lit("tbl"),
        StatColumn::Index => Str::lit("idx"),
    };
    let mut plans: Vec<StatDeletePlan> = Vec::new();
    for stat_name in STAT_TABLES.iter() {
        let Some(si) = cat.schema.table_index(stat_name) else {
            continue;
        };
        if si >= cat.tables.len() as u64 {
            return Err(Error::Corrupt);
        }
        let st = &cat.schema.tables[si as usize];
        let spec = &cat.trees[cat.tables[si as usize].primary.raw as usize];
        if !matches!(spec.kind, TreeKind::Rowids(_))
            || !cat.tables[si as usize].secondaries.is_empty()
        {
            return Err(Error::Unsupported);
        }
        let Some(ci) = st.col_index(&want_col) else {
            return Err(Error::Unsupported);
        };
        let col = &st.cols[ci as usize];
        if !is_plain_stat_column(col) {
            return Err(Error::Unsupported);
        }
        let tid = TableId { raw: si as u32 };
        if rules.foreign_keys {
            validate_event(cat, tid, RowVerb::Delete, &[], false)?;
        }
        if needs_events(cat, rules, tid) {
            return Err(Error::Unsupported);
        }
        // Run the FK check above on the dropped stat table itself too (SQLite
        // rejects DROP TABLE sqlite_stat* on mismatch), then skip scanning its
        // rows because its tree is dropped with the table.
        if matches!(field, StatColumn::Table) && name_eq(stat_name, target) {
            continue;
        }
        plans.push(StatDeletePlan {
            table: si,
            slot: col.slot as u64,
            affinity: col.affinity,
        });
    }
    Ok(plans)
}

/// Validate `sqlite_stat*` cleanup rules for a resolved `SchemaEdit.Drop` at
/// prepare time and before `drop_effects` runs.
pub fn validate_stat_drop(cat: &Catalog, rules: &RuleState, names: &[Str]) -> Result<(), Error> {
    if names.is_empty() {
        return Ok(());
    }
    let head = &names[0];
    let field = if cat.schema.table_index(head).is_some() || cat.schema.fts_index(head).is_some() {
        StatColumn::Table
    } else if ss_index_of(cat, head).is_some() {
        StatColumn::Index
    } else {
        return Ok(());
    };
    let _ = plan_stat_delete(cat, rules, field, head)?;
    Ok(())
}

pub const STAT_DELETE_BATCH: u64 = 1024;

/// Remove rows matching `target` (using `BINARY` collation and the column's
/// affinity, matching SQLite DROP cleanup) from `sqlite_stat1` through
/// `sqlite_stat4` when present, skipping the row scan only for the stat table
/// being dropped. Matching rowids are removed in bounded batches so large
/// statistics tables use O(1) memory.
pub fn stat_delete(
    p: &mut Pager,
    cat: &Catalog,
    rules: &RuleState,
    field: StatColumn,
    target: &str,
    tw: &mut TreeWork,
) -> Result<(), Error> {
    // Validate every present stat table before deleting any cell so a shape
    // or foreign-key error never leaves a partial sibling deletion behind.
    let plans = plan_stat_delete(cat, rules, field, target)?;
    if plans.is_empty() {
        return Ok(());
    }
    let want = target.as_bytes().to_vec();
    let want_val = Val::LitText {
        off: 0,
        len: want.len() as u64 as u32,
    };
    let mut doomed: Vec<i64> = Vec::new();
    let mut d = decode_new();
    for &plan in plans.iter() {
        let spec = &cat.trees[cat.tables[plan.table as usize].primary.raw as usize];
        let mut after: Option<i64> = None;
        loop {
            doomed.clear();
            let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
            let mut at = match after {
                None => first(p, spec, &mut c)?,
                Some(last) => seek(p, spec, &mut c, Key::Rowid(last), BoundKind::Upper, &mut d)?,
            };
            let mut last_seen = 0i64;
            let mut more = false;
            while let Some(pos) = at {
                let rowid = place_rowid(p, spec, &c, pos)?;
                last_seen = rowid;
                let data = payload_at(p, spec, &c, pos)?;
                load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
                let raw = &d.bytes;
                checked_record(raw, raw.len() as u64, &mut d.left)?;
                // rec_val yields Val.Null for short records lacking `plan.slot`.
                let v = rec_val(raw, &d.left, plan.slot)?;
                let buf = Buf {
                    row: raw,
                    lits: &want,
                    agg: b"",
                };
                if matches!(
                    compare(
                        v,
                        plan.affinity,
                        want_val,
                        Affinity::None,
                        Collation::Binary,
                        buf
                    ),
                    Some(Ordering::Equal)
                ) {
                    doomed.push(rowid);
                    if doomed.len() as u64 == STAT_DELETE_BATCH {
                        more = rowid < i64::MAX;
                        break;
                    }
                }
                at = advance(p, spec, &mut c, &mut d)?;
            }
            for &rowid in doomed.iter() {
                change_cell(p, spec, Change::Remove(Key::Rowid(rowid)), tw)?;
            }
            if !more {
                break;
            }
            after = Some(last_seen);
        }
    }
    Ok(())
}

/// Validate and remove `sqlite_stat*` rows for a resolved `SchemaEdit.Drop`
/// before `drop_effects` runs, matching SQLite's DROP order so cascading
/// triggers observe cleared statistics and rows they insert survive.
pub fn delete_drop_stats(s: &mut Session, names: &[Str]) -> Result<(), Error> {
    if names.is_empty() {
        return Ok(());
    }
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    if let Some(ti) = cat.schema.table_index(&names[0]) {
        stat_delete(
            &mut s.pager,
            cat,
            &s.rules,
            StatColumn::Table,
            &cat.schema.tables[ti as usize].name,
            &mut s.tree,
        )?;
    } else if let Some(ji) = ss_index_of(cat, &names[0]) {
        stat_delete(
            &mut s.pager,
            cat,
            &s.rules,
            StatColumn::Index,
            &cat.schema.indexes[ji as usize].name,
            &mut s.tree,
        )?;
    } else if let Some(fi) = cat.schema.fts_index(&names[0]) {
        stat_delete(
            &mut s.pager,
            cat,
            &s.rules,
            StatColumn::Table,
            &cat.schema.fts[fi as usize].name,
            &mut s.tree,
        )?;
        for k in 1..names.len() as u64 {
            if let Some(sti) = cat.schema.table_index(&names[k as usize]) {
                stat_delete(
                    &mut s.pager,
                    cat,
                    &s.rules,
                    StatColumn::Table,
                    &cat.schema.tables[sti as usize].name,
                    &mut s.tree,
                )?;
            }
        }
    };
    Ok(())
}

#[derive(Debug)]
pub enum AppliedSchema {
    Unchanged,
    NeedsReload,
    Ready(Catalog),
}

pub fn apply_schema_edit(s: &mut Session, edit: &SchemaEdit) -> Result<AppliedSchema, Error> {
    if s.catalog.is_none() {
        return Err(Error::Corrupt);
    }
    match edit {
        SchemaEdit::NoChange => Ok(AppliedSchema::Unchanged),
        SchemaEdit::Delta(_) => Err(Error::Corrupt),
        SchemaEdit::CreateTable { def, .. } => {
            let (make_seq, root, table_row, auto_rows) = {
                let Some(cat) = &s.catalog else {
                    return Err(Error::Corrupt);
                };
                ss_format_schema(&mut s.pager)?;
                let base = cat.trees.len() as u64;
                let make_seq = def.table.autoincrement.is_some() && seq_table(cat).is_none();
                let next = if make_seq {
                    let seq_id = TreeId { raw: base as u32 };
                    let seq_root = ss_new_root(&mut s.pager, seq_id, PAGE_LEAF_TABLE)?;
                    let _ = ss_schema_row(
                        &mut s.pager,
                        cat,
                        "table",
                        "sqlite_sequence",
                        "sqlite_sequence",
                        seq_root,
                        "CREATE TABLE sqlite_sequence(name,seq)",
                        &mut s.work,
                        &mut s.tree,
                    )?;
                    TreeId {
                        raw: (base + 1) as u32,
                    }
                } else {
                    TreeId { raw: base as u32 }
                };
                let ty = if def.table.without_rowid {
                    PAGE_LEAF_INDEX
                } else {
                    PAGE_LEAF_TABLE
                };
                let root = ss_new_root(&mut s.pager, next, ty)?;
                let table_row = ss_schema_row(
                    &mut s.pager,
                    cat,
                    "table",
                    &def.table.name,
                    &def.table.name,
                    root,
                    &def.table.sql,
                    &mut s.work,
                    &mut s.tree,
                )?;
                let mut auto_rows: Vec<(SchemaRowPos, PageId)> = Vec::new();
                for k in 0..def.autos.len() as u64 {
                    let id = TreeId {
                        raw: next.raw + 1 + k as u32,
                    };
                    let ix_root = ss_new_root(&mut s.pager, id, PAGE_LEAF_INDEX)?;
                    let arow = ss_schema_row(
                        &mut s.pager,
                        cat,
                        "index",
                        &def.autos[k as usize].name,
                        &def.table.name,
                        ix_root,
                        "",
                        &mut s.work,
                        &mut s.tree,
                    )?;
                    auto_rows.push((arow, ix_root));
                }
                (make_seq, root, table_row, auto_rows)
            };
            let before_epoch = s.pager.schema_epoch;
            ss_bump_cookie(&mut s.pager)?;
            // First AUTOINCREMENT table also creates sqlite_sequence; reload once for it.
            if make_seq || header(&s.pager).schema_format != 4 {
                return Ok(AppliedSchema::NeedsReload);
            }
            let held = s.catalog.take();
            let Some(cur) = held else {
                return Err(Error::Corrupt);
            };
            if cur.epoch != before_epoch {
                return Ok(AppliedSchema::NeedsReload);
            }
            let now = catalog_append_table(
                &s.pager,
                catalog_to_append(cur),
                def,
                table_row,
                root,
                &auto_rows,
            )?;
            Ok(AppliedSchema::Ready(now))
        }
        SchemaEdit::CreateIndex(ix) => {
            let (root, row) = {
                let Some(cat) = &s.catalog else {
                    return Err(Error::Corrupt);
                };
                let next = TreeId {
                    raw: cat.trees.len() as u64 as u32,
                };
                let root = ss_new_root(&mut s.pager, next, PAGE_LEAF_INDEX)?;
                let row = ss_schema_row(
                    &mut s.pager,
                    cat,
                    "index",
                    &ix.name,
                    &ix.table,
                    root,
                    &ix.sql,
                    &mut s.work,
                    &mut s.tree,
                )?;
                (root, row)
            };
            let before_epoch = s.pager.schema_epoch;
            ss_bump_cookie(&mut s.pager)?;
            let held = s.catalog.take();
            let (now, owner_i, tree) = match held {
                Some(cur) if cur.epoch == before_epoch && header(&s.pager).schema_format == 4 => {
                    catalog_append_index(&s.pager, catalog_to_append(cur), ix, row, root)?
                }
                Some(_) | None => {
                    let reloaded = {
                        let hash_key = s.hash_key;
                        ss_writer_catalog_with_key(&mut s.pager, hash_key)
                    }?;
                    let Some(new_ii) = ss_index_of(&reloaded, &ix.name) else {
                        return Err(Error::Corrupt);
                    };
                    let Some(oi) = reloaded.schema.table_index(&ix.table) else {
                        return Err(Error::Corrupt);
                    };
                    let tid = ss_index_tree(&reloaded, new_ii)?;
                    (reloaded, oi, tid)
                }
            };
            ss_build_index(&mut s.pager, &now, owner_i, tree, &mut s.work, &mut s.tree)?;
            Ok(AppliedSchema::Ready(now))
        }
        SchemaEdit::CreateFts(ft) => {
            {
                let Some(cat) = &s.catalog else {
                    return Err(Error::Corrupt);
                };
                ss_format_schema(&mut s.pager)?;
                let _ = ss_schema_row(
                    &mut s.pager,
                    cat,
                    "table",
                    &ft.name,
                    &ft.name,
                    PageId { raw: 0 },
                    &ft.sql,
                    &mut s.work,
                    &mut s.tree,
                )?;
                let base = cat.trees.len() as u64;
                let mut si = 0u32;
                while si < fts_shadow_count(ft) {
                    let (sn, ssql, ty) = fts_shadow_sql(ft, si);
                    let id = TreeId {
                        raw: base as u32 + si,
                    };
                    let root = ss_new_root(&mut s.pager, id, ty)?;
                    let _ = ss_schema_row(
                        &mut s.pager,
                        cat,
                        "table",
                        &sn,
                        &sn,
                        root,
                        &ssql,
                        &mut s.work,
                        &mut s.tree,
                    )?;
                    si += 1;
                }
            }
            ss_bump_cookie(&mut s.pager)?;
            let now = {
                let hash_key = s.hash_key;
                ss_writer_catalog_with_key(&mut s.pager, hash_key)
            }?;
            fts_init_rows(&mut s.pager, &now, ft, &mut s.tree)?;
            Ok(AppliedSchema::Ready(now))
        }
        SchemaEdit::Drop(names, trees) => {
            let Some(cat) = &s.catalog else {
                return Err(Error::Corrupt);
            };
            if !names.is_empty()
                && let Some(ti) = cat.schema.table_index(&names[0])
            {
                let t = &cat.schema.tables[ti as usize];
                if t.autoincrement.is_some() {
                    seq_delete(&mut s.pager, cat, &t.name)?;
                }
            }
            ss_drop_rows(&mut s.pager, cat, names, &mut s.tree)?;
            for &tree in trees.iter() {
                ss_drop_tree(&mut s.pager, &cat.trees[tree.raw as usize], &mut s.tree)?;
            }
            ss_bump_cookie(&mut s.pager)?;
            Ok(AppliedSchema::NeedsReload)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum WriteBoundary {
    Automatic,
    Nested(LevelId),
    Script,
}

/// Taking the write lock proves a shared writer's names; a transaction that
/// already holds it proves them again only at COMMIT.
pub fn open_write_boundary_mode(s: &mut Session, use_schema: bool) -> Result<WriteBoundary, Error> {
    require_writer(s)?;
    if !in_transaction(&s.pager) {
        begin_auto_session(s, use_schema)?;
        return Ok(WriteBoundary::Automatic);
    }
    if matches!(s.pager.lease.access, Access::SharedWriter) {
        let keep_read = s.active_readers != 0
            && s.pager.read_lock_held
            && !matches!(s.pager.phase, Phase::Poisoned);
        if keep_read {
            s.pager.read_lock_held = false;
        }
        let result: Result<_, Error> = (|| ensure_deferred_write_lock(&mut s.pager))();
        if keep_read {
            s.pager.read_lock_held = true;
            if matches!(s.pager.phase, Phase::Poisoned) {
                release_read_lock(&mut s.pager);
            }
        }
        result?;
    } else if is_rollback_dynamic(&s.pager)
        && !matches!(s.pager.main_lock, MainLock::Exclusive)
        && s.pager.files.main.is_some()
    {
        upgrade_rollback_write_lock(&mut s.pager)?;
    }
    if use_schema {
        fresh_catalog(s)?;
        s.rules.schema_used = true;
    }
    if matches!(s.boundary, ErrorBoundary::Script) {
        return Ok(WriteBoundary::Script);
    }
    Ok(WriteBoundary::Nested(mark_session(
        s,
        LevelName::Statement,
    )?))
}

pub fn open_write_boundary(s: &mut Session) -> Result<WriteBoundary, Error> {
    open_write_boundary_mode(s, false)
}

pub fn begin_statement(s: &mut Session) -> Result<WriteBoundary, Error> {
    let boundary = open_write_boundary_mode(s, true)?;
    // A parked shadow-table scan can resume without starting a new read.
    // Keep its interleaved writes eager, including on the C cursor paths.
    s.work.fts.batch =
        if s.active_readers == 0 && matches!(&s.catalog, Some(cat) if !cat.schema.fts.is_empty()) {
            FtsBatchPhase::Eligible
        } else {
            FtsBatchPhase::Off
        };
    Ok(boundary)
}

/// Never try to recover an uncertain editor or publisher. A local rollback
/// retains its mark, so the *empty* level must also be released.
pub fn cancel_statement(s: &mut Session, boundary: WriteBoundary) -> Result<(), Error> {
    fts_finish_statement(&mut s.work.fts, false);
    if !matches!(s.pager.phase, Phase::Editing) {
        return Ok(());
    }
    match boundary {
        WriteBoundary::Automatic => abort_session(s),
        WriteBoundary::Nested(level) => {
            let mark = mark_restamp(s);
            rollback_to(&mut s.pager, level)?;
            if s.rules.foreign_keys {
                debt_rewind(&mut s.rules.log, level)?;
            }
            s.facts.current = ClassWork::Unavailable;
            let _ = release_to(&mut s.pager, level)?;
            if s.rules.foreign_keys {
                debt_release(&mut s.rules.log, level)?;
            }
            finish_restamp(s, mark);
            Ok(())
        }
        WriteBoundary::Script => Ok(()),
    }
}

/// FAIL retains the completed prefix, but can never override an immediate
/// foreign-key error. ROLLBACK reaches the root even inside a savepoint.
pub fn failed_change(s: &mut Session, boundary: WriteBoundary) -> Result<bool, Error> {
    let flow = std::mem::replace(&mut s.rules.flow, TriggerFlow::Continue);
    if !matches!(s.pager.phase, Phase::Editing) {
        return Ok(false);
    }
    if let TriggerFlow::Raise(action) = &flow {
        if matches!(action, RaiseAction::Rollback(_)) {
            abort_session(s)?;
            return Ok(false);
        }
        if matches!(action, RaiseAction::Fail(_)) {
            let checked = 'try_1: {
                if s.rules.foreign_keys {
                    let Some(cat) = &s.catalog else {
                        break 'try_1 Err(Error::Corrupt);
                    };
                    match reconcile_debt(&mut s.pager, cat, &s.facts, &mut s.rules) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    match check_session(s, CheckTime::Statement) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }
                }
                Ok(())
            };
            if let Err(e) = checked {
                cancel_statement(s, boundary)?;
                return Err(e);
            }
            accept_statement(s, boundary)?;
            return Ok(true);
        }
    }
    cancel_statement(s, boundary)?;
    Ok(false)
}

pub fn seed_attempt(p: &mut Pager) {
    p.attempt = DmlAttempt {
        changes: 0,
        total_changes: p.sql.total_changes,
        aborted_total: p.sql.total_changes,
        last_insert_rowid: p.sql.last_insert_rowid,
    };
}

pub fn publish_attempt(s: &mut Session) {
    let a = s.pager.attempt;
    s.pager.sql.changes = a.changes;
    s.pager.sql.total_changes = a.total_changes;
    s.pager.sql.last_insert_rowid = a.last_insert_rowid;
}

/// On an aborted DML statement, SQLite resets `changes()` to 0 while keeping
/// `total_changes()` from completed nested trigger/FK sub-statements and
/// `last_insert_rowid()` from any outer rowid insert already applied.
pub fn publish_aborted(p: &mut Pager, a: DmlAttempt) {
    p.sql.changes = 0;
    p.sql.total_changes = a.aborted_total;
    p.sql.last_insert_rowid = a.last_insert_rowid;
}

pub fn publish_aborted_attempt(s: &mut Session) {
    {
        let a = s.pager.attempt;
        publish_aborted(&mut s.pager, a)
    }
}

pub fn finish_failed_attempt(s: &mut Session, boundary: WriteBoundary) -> Result<bool, Error> {
    let settled = failed_change(s, boundary);
    match settled {
        Ok(accepted) => {
            if accepted {
                publish_attempt(s);
            } else {
                publish_aborted_attempt(s);
            }
            Ok(accepted)
        }
        Err(fe) => {
            if matches!(fe, Error::Constraint) {
                publish_aborted_attempt(s);
            } else {
                s.pager.sql.changes = 0;
            }
            Err(fe)
        }
    }
}

pub fn accept_statement(s: &mut Session, boundary: WriteBoundary) -> Result<(), Error> {
    match boundary {
        WriteBoundary::Automatic => {
            // RETURNING can have delivered rows already. A deferred failure or
            // a replaced name rolls back this automatic transaction, never a
            // caller's, before the seal publishes to the held files.
            let checked = 'try_2: {
                match verify_commit_names(s) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                match check_session(s, CheckTime::Transaction) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }
                Ok(())
            };
            if let Err(e) = checked {
                cancel_statement(s, boundary)?;
                return Err(e);
            }
            commit_proved_session(s)?;
        }
        WriteBoundary::Nested(level) => {
            let before = s.pager.mutation;
            if matches!(release_to(&mut s.pager, level)?, ReleaseAction::Commit) {
                return Err(Error::Corrupt);
            }
            if s.rules.foreign_keys {
                debt_release(&mut s.rules.log, level)?;
            }
            // Folding changes ownership but not the logical contents.
            {
                let epoch = s.pager.schema_epoch;
                let current = s.pager.mutation;
                mu_advance(&mut s.facts, epoch, before, current)
            };
        }
        WriteBoundary::Script => {}
    }
    fts_finish_statement(&mut s.work.fts, true);
    Ok(())
}

/// A real change invalidates idle bindings even if rolled back later.
/// An IF [NOT] EXISTS no-op changes neither the cookie nor the layout.
pub fn change_schema(s: &mut Session, sql: &str) -> Result<(), Error> {
    require_writer(s)?;
    // Refresh catalog and layout under the write lock before planning the edit so a DDL
    // that won the lock race is never overwritten; release_session_locks preserves pinned
    // WAL read-marks when another reader on this session is active.
    let auto_lock = acquire_auto_write_lock(s)?;
    let result: Result<_, Error> = (|| {
        fresh_catalog(s)?;
        prepare_names(s, sql)?;
        let Some(cat) = &s.catalog else {
            return Err(Error::Corrupt);
        };
        let edit = match schema_edit(cat, s.layout, sql, schema_trust(&s.pager)) {
            Ok(v) => v,
            Err(e) => {
                if matches!(e, Error::Constraint) {
                    s.pager.err_ext = EXT_CONSTRAINT_UNIQUE;
                }
                return Err(e);
            }
        };
        // Reject mismatched sqlite_stat* foreign keys before fts_flush and
        // begin_statement so prepare-time errors do not clear defer_foreign_keys
        // or upgrade a deferred transaction's write lock.
        if let SchemaEdit::Drop(names, _) = &edit {
            validate_stat_drop(cat, &s.rules, names)?;
        }
        run_schema_edit(s, &edit)
    })();
    if auto_lock && (matches!(s.pager.phase, Phase::Poisoned) || !in_transaction(&s.pager)) {
        release_session_locks(s);
    }
    result
}

pub fn run_schema_edit(s: &mut Session, edit: &SchemaEdit) -> Result<(), Error> {
    fts_flush(s)?;
    stamp_sql_clock(&mut s.pager);
    if let SchemaEdit::Delta(delta) = edit {
        execute_delta(s, delta.clone())?;
        return Ok(());
    }
    if !s.pager.trusted_schema
        && matches!(
            edit,
            SchemaEdit::CreateTable {
                untrusted_check: true,
                ..
            }
        )
    {
        return Err(Error::Sql(0));
    }
    let keep = !s.trusted
        && (matches!(edit, SchemaEdit::CreateTable { .. })
            || matches!(edit, SchemaEdit::CreateIndex(_)));
    let boundary = begin_statement(s)?;
    let floor = s.pager.work.spool_top;
    let changed = 'try_3: {
        // IF NOT EXISTS no-ops arrive as SchemaEdit.NoChange (keep == false); apply_schema_edit
        // consumes s.catalog for incremental updates, so snapshot before it runs.
        let before = if keep { s.catalog.clone() } else { None };
        if let SchemaEdit::Drop(names, _) = edit {
            match delete_drop_stats(s, names) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
        }
        match drop_effects(s, edit) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        let applied = match apply_schema_edit(s, edit) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        if !matches!(applied, AppliedSchema::Unchanged) {
            match advance_layout(s) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            let next = match applied {
                AppliedSchema::Ready(cat) => cat,
                AppliedSchema::NeedsReload => match {
                    let hash_key = s.hash_key;
                    ss_writer_catalog_with_key(&mut s.pager, hash_key)
                } {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                AppliedSchema::Unchanged => break 'try_3 Err(Error::Corrupt),
            };
            if keep {
                match before {
                    Some(old) => {
                        let kept = match {
                            let hash_key = s.hash_key;
                            preserve_classes_with_key(
                                &mut s.pager,
                                &old,
                                &next,
                                &mut s.facts,
                                hash_key,
                            )
                        } {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        s.facts.current = kept;
                    }
                    None => {
                        s.facts.current = ClassWork::Unavailable;
                    }
                }
            } else {
                s.facts.current = ClassWork::Unavailable;
            }
            s.catalog = Some(Arc::new(next));
            match check_session(s, CheckTime::Statement) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            }
        }
        Ok(())
    };
    reset_work_to(&mut s.pager.work, &mut s.work, floor);
    if let Err(e) = changed {
        let _ = failed_change(s, boundary)?;
        return Err(e);
    }
    accept_statement(s, boundary)
}

// ---- statements ---------------------------------------------------------------
pub fn ss_none() -> Outcome {
    Outcome {
        rows: 0,
        peak_rows: 0,
        plan: Plan::NoTable,
        changes: 0,
        total_changes: 0,
        last_insert_rowid: 0,
        used_outer: false,
        used_non_trig_outer: false,
        ran: false,
    }
}

pub fn ss_state(p: &Pager) -> Outcome {
    Outcome {
        rows: 0,
        peak_rows: 0,
        plan: Plan::NoTable,
        changes: p.sql.changes,
        total_changes: p.sql.total_changes,
        last_insert_rowid: p.sql.last_insert_rowid,
        used_outer: false,
        used_non_trig_outer: false,
        ran: false,
    }
}

/// Look up or compile, bind, then run through the read interpreter. A
/// fresh cacheable program is kept only after it ran.
pub fn read_statement(
    s: &mut Session,
    sql: &str,
    header: bool,
    out: &mut Output,
) -> Result<Outcome, Error> {
    fresh_catalog(s)?;
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let run = Run {
        destination: Destination::Tsv,
        header,
        trusted_indexes: s.trusted,
        pull: false,
        exists_only: false,
        depth: 0,
        key_proj: KeyProj::None,
        pushed: PushedRef::Absent,
    };
    let mut rel = relation();
    if let Some(id) = cache_find(&mut s.programs, sql, cat.epoch, &[])?
        && let Some(prog) = &s.programs.entries[id.raw as usize]
    {
        bind_slots(prog, sql, &[], &mut s.exec)?;
        return read_program(&mut s.pager, cat, prog, &mut s.exec, run, &mut rel, out);
    }
    let prog = compile(sql, cat, &[])?;
    bind_slots(&prog, sql, &[], &mut s.exec)?;
    let done = read_program(&mut s.pager, cat, &prog, &mut s.exec, run, &mut rel, out)?;
    if ss_cacheable(&prog) {
        cache_put(&mut s.programs, cat.epoch, prog);
    }
    Ok(done)
}

/// INSERT/UPDATE/DELETE: an implicit transaction around one statement
/// unless a transaction is open. The work area is reset on every exit.
pub fn is_raise_fail(rules: &RuleState) -> bool {
    if let TriggerFlow::Raise(action) = &rules.flow {
        return matches!(action, RaiseAction::Fail(_));
    }
    false
}

pub fn dml_statement(
    s: &mut Session,
    sql: &str,
    header: bool,
    out: &mut Output,
    tail: Option<InsertTail>,
) -> Result<Outcome, Error> {
    let boundary = begin_statement(s)?;
    seed_attempt(&mut s.pager);
    let mut stage = Output {
        destination: out.destination,
        buf: Bytes::new(),
        scratch: out.scratch.to_text(),
        cells: Vec::new(),
        returning: spool_new(),
        spill: None,
        spilled: 0,
        sent: 0,
        sealed: 0,
        last_size: 0,
        repeats: Vec::new(),
    };
    let result: Result<_, Error> = (|| {
        let result = 'try_4: {
            let done = match cached_change(s, sql, header, &mut stage, tail) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match check_session(s, CheckTime::Statement) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            // The statement's boundary is still open here: a caller buffer that cannot
            // take the staged bytes, or a spill that cannot open, aborts instead of
            // committing rows whose output could never be delivered.
            match reserve_append(out, &stage) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(done)
        };
        match result {
            Ok(done) => {
                let accepted = accept_statement(s, boundary);
                if let Err(e) = accepted {
                    if matches!(e, Error::Constraint) {
                        publish_aborted_attempt(s);
                    } else {
                        s.pager.sql.changes = 0;
                    }
                    return Err(e);
                }
                s.pager.sql.changes = done.changes;
                s.pager.sql.total_changes = done.total_changes;
                s.pager.sql.last_insert_rowid = done.last_insert_rowid;
                append_from(out, &mut stage)?;
                Ok(done)
            }
            Err(e) => {
                if is_raise_fail(&s.rules) {
                    let ok = reserve_append(out, &stage);
                    if let Err(re) = ok {
                        s.rules.flow = TriggerFlow::Continue;
                        cancel_statement(s, boundary)?;
                        publish_aborted_attempt(s);
                        return Err(re);
                    }
                }
                if finish_failed_attempt(s, boundary)? {
                    append_from(out, &mut stage)?;
                }
                Err(e)
            }
        }
    })();
    stage.release();
    result
}

pub fn cached_change(
    s: &mut Session,
    sql: &str,
    header: bool,
    out: &mut Output,
    tail: Option<InsertTail>,
) -> Result<Outcome, Error> {
    let Some(held) = s.catalog.clone() else {
        return Err(Error::Corrupt);
    };
    let cat = &*held;
    prepare_target(&mut s.pager, cat, sql.as_bytes(), &mut s.rules.cache)?;
    let views = &s.rules.cache.views;
    let hit = cache_find(&mut s.programs, sql, cat.epoch, &[])?;
    let fresh = if hit.is_some() {
        None
    } else if tail.is_some() {
        Some(compile_insert(sql.as_bytes(), cat, tail, None, views)?)
    } else {
        Some(compile_session(sql, cat, &[], views)?)
    };
    let ran = match hit {
        Some(id) => {
            // Lent out for the call: nothing below touches the cache.
            if let Some(prog) = s.programs.entries[id.raw as usize].take() {
                let ran = 'try_5: {
                    Ok(
                        match match try_bound_update_scan(s, cat, &prog, &[]) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        } {
                            Some(done) => done,
                            None => {
                                match bind_slots(&prog, sql, &[], &mut s.exec) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_5 Err(e),
                                };
                                match run_sql_dml(
                                    &mut s.pager,
                                    cat,
                                    &prog,
                                    sql,
                                    &mut s.exec,
                                    &mut s.facts,
                                    &mut s.rules,
                                    &mut s.work,
                                    &mut s.tree,
                                    header,
                                    out,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_5 Err(e),
                                }
                            }
                        },
                    )
                };
                s.programs.entries[id.raw as usize] = Some(prog);
                ran
            } else {
                Err(Error::Corrupt)
            }
        }
        None => {
            if let Some(prog) = &fresh {
                'try_6: {
                    Ok(
                        match match try_bound_update_scan(s, cat, prog, &[]) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        } {
                            Some(done) => done,
                            None => {
                                match bind_slots(prog, sql, &[], &mut s.exec) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(e),
                                };
                                match run_sql_dml(
                                    &mut s.pager,
                                    cat,
                                    prog,
                                    sql,
                                    &mut s.exec,
                                    &mut s.facts,
                                    &mut s.rules,
                                    &mut s.work,
                                    &mut s.tree,
                                    header,
                                    out,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(e),
                                }
                            }
                        },
                    )
                }
            } else {
                Err(Error::Corrupt)
            }
        }
    };
    let done = match ran {
        Ok(o) => o,
        Err(e) => return Err(e),
    };
    match fresh {
        Some(prog) => {
            if ss_cacheable(&prog) {
                cache_put(&mut s.programs, cat.epoch, prog);
            }
        }
        None => {}
    }
    Ok(done)
}

/// Run one statement of a script in order. Reads see the live head.
pub fn execute_one(
    s: &mut Session,
    sql: &str,
    header: bool,
    out: &mut Output,
) -> Result<Outcome, Error> {
    clear_pager_err(&mut s.pager);
    let done = ss_execute(s, sql, header, out, None)?;
    clear_pager_err(&mut s.pager);
    Ok(done)
}

/// A script already found the top-level RETURNING boundary. Pass it to
/// the INSERT compiler so it need not lex the entire VALUES list again.
pub fn ss_execute(
    s: &mut Session,
    sql: &str,
    header: bool,
    out: &mut Output,
    scanned: Option<InsertTail>,
) -> Result<Outcome, Error> {
    watch_lease(&s.pager)?;
    let b = sql.as_bytes();
    let t = lex_at(b, 0);
    if t.kind == TK_END {
        return Ok(ss_state(&s.pager));
    }
    let access = active_access(s);
    if !matches!(access, ActiveAccess::Idle) {
        if is_dml(b, t) {
            if matches!(access, ActiveAccess::Writer) {
                s.pager.err_primary = ABI_BUSY;
                return Err(Error::Busy);
            }
        } else if !is_read(b, t) {
            if tok_is(b, t, "CREATE") || tok_is(b, t, "DROP") || tok_is(b, t, "ALTER") {
                s.pager.err_primary = ABI_BUSY;
                return Err(Error::Busy);
            }
            let probe = parse_control(sql.as_bytes())?;
            if !control_allowed_while_active(&probe, access) {
                s.pager.err_primary = ABI_BUSY;
                return Err(Error::Busy);
            }
        }
    }
    let active = !matches!(access, ActiveAccess::Idle);
    let saved_clock = save_sql_clock(&s.pager);
    let result: Result<_, Error> = (|| {
        if !in_transaction(&s.pager)
            && writer_access(s.pager.lease.access)
            && is_rollback_dynamic(&s.pager)
            && s.pager.files.main.is_some()
            && ss_needs_exclusive_start(sql, b, t)
        {
            ensure_rollback_write(s)?;
        } else {
            ensure_fresh_session(s)?;
        }
        stamp_sql_clock(&mut s.pager);
        if is_read(b, t) {
            fts_flush(s)?;
            let done = read_statement(s, sql, header, out)?;
            finish_read_rules(s, done);
            if !matches!(done.plan, Plan::NoTable) {
                ss_page_access(s);
            }
            return Ok(done);
        }
        if is_dml(b, t) {
            ss_page_access(s);
            let tail = if tok_is(b, t, "INSERT") || tok_is(b, t, "REPLACE") {
                scanned
            } else {
                None
            };
            return dml_statement(s, sql, header, out, tail);
        }
        if tok_is(b, t, "CREATE") || tok_is(b, t, "DROP") || tok_is(b, t, "ALTER") {
            ss_page_access(s);
            change_schema(s, sql)?;
            return Ok(ss_state(&s.pager));
        }
        let op = parse_control(sql.as_bytes())?;
        if matches!(op, Control::Schema(_)) {
            return Err(Error::Corrupt);
        }
        if ss_reads_pages(&op, b, t) {
            ss_page_access(s);
            end_read_rules(s);
        }
        control(s, op, header, out)?;
        Ok(ss_state(&s.pager))
    })();
    {
        if active {
            restore_sql_clock(&mut s.pager, saved_clock);
        }
        if matches!(s.pager.phase, Phase::Poisoned) || !in_transaction(&s.pager) {
            release_session_locks(s);
        }
    }
    result
}

/// Take the rollback exclusive lock straight from idle for statements that are
/// known to write, avoiding a shared-to-exclusive upgrade deadlock under
/// concurrent autocommit writers with busy_timeout.
pub fn control_needs_exclusive_start(op: &Control) -> bool {
    match op {
        Control::Vacuum | Control::Reindex(_) => true,
        Control::Begin(mode) => {
            matches!(*mode, BeginMode::Immediate) || matches!(*mode, BeginMode::Exclusive)
        }
        Control::Pragma(req) => matches!(
            req,
            PragmaOp::SetJournalMode(_)
                | PragmaOp::SetLockingMode(true)
                | PragmaOp::SetUserVersion(_)
                | PragmaOp::SetApplicationId(_)
        ),
        _ => false,
    }
}

pub fn ss_needs_exclusive_start(sql: &str, b: &[u8], t: Token) -> bool {
    if is_dml(b, t) || tok_is(b, t, "CREATE") || tok_is(b, t, "DROP") || tok_is(b, t, "ALTER") {
        return true;
    }
    if tok_is(b, t, "VACUUM")
        || tok_is(b, t, "REINDEX")
        || tok_is(b, t, "BEGIN")
        || tok_is(b, t, "PRAGMA")
    {
        return match parse_control(sql.as_bytes()).ok() {
            Some(op) => control_needs_exclusive_start(&op),
            None => false,
        };
    }
    false
}

/// Stock rereads page 1 for these controls. Connection settings and the
/// other transaction controls read no page.
pub fn ss_reads_pages(op: &Control, _b: &[u8], _t: Token) -> bool {
    match op {
        Control::Pragma(request) => matches!(
            request,
            PragmaOp::PageCount
                | PragmaOp::FreelistCount
                | PragmaOp::SchemaVersion
                | PragmaOp::UserVersion
                | PragmaOp::SetUserVersion(_)
                | PragmaOp::ApplicationId
                | PragmaOp::SetApplicationId(_)
                | PragmaOp::WalCheckpoint(_)
                | PragmaOp::ForeignKeyCheck
                | PragmaOp::ForeignKeyCheckTable(_)
                | PragmaOp::ForeignKeyList(_)
                | PragmaOp::TableInfo(_)
                | PragmaOp::TableXInfo(_)
                | PragmaOp::IndexList(_)
                | PragmaOp::IndexInfo(_)
                | PragmaOp::IndexXInfo(_)
                | PragmaOp::IntegrityCheck
        ),
        Control::Begin(mode) => {
            matches!(*mode, BeginMode::Immediate) || matches!(*mode, BeginMode::Exclusive)
        }
        Control::Vacuum => true,
        Control::Reindex(_) => true,
        _ => false,
    }
}

/// The first SELECT consults the schema even when it has no FROM;
/// subsequent table-free expressions need no implicit page transaction.
pub fn finish_read_rules(s: &mut Session, result: Outcome) {
    if !s.rules.schema_used || !matches!(result.plan, Plan::NoTable) {
        end_read_rules(s);
    }
    s.rules.schema_used = true;
}

/// A read outside a transaction closes its implicit transaction too.
pub fn end_read_rules(s: &mut Session) {
    if !in_transaction(&s.pager) {
        s.rules.defer_all = false;
    }
}

/// A pending WAL level becomes Apple's WAL default at the first page access.
pub fn ss_page_access(s: &mut Session) {
    if matches!(s.settings.sync, SyncPolicy::WalPending) {
        s.settings.sync = SyncPolicy::AppleWal;
    }
}

// ---- scripts ------------------------------------------------------------------
/// Lexing lookahead only: the session is read-only iff every statement
/// before the first unparseable one is a read, a deferred/savepoint read
/// transaction control, or a connection-local PRAGMA. A later invalid
/// statement fails in order, never here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptAccess {
    Empty,
    Read,
    Write,
}

pub fn is_tx_control_start(b: &[u8], t: Token) -> bool {
    tok_is(b, t, "BEGIN")
        || tok_is(b, t, "COMMIT")
        || tok_is(b, t, "END")
        || tok_is(b, t, "ROLLBACK")
        || tok_is(b, t, "SAVEPOINT")
        || tok_is(b, t, "RELEASE")
}

pub fn script_access(sql: &str) -> ScriptAccess {
    let b = sql.as_bytes();
    let mut seen = false;
    let mut at: u64 = 0;
    while at < b.len() as u64 {
        let t = lex_at(b, at);
        if t.kind == TK_END {
            break;
        }
        if tok_punct(b, t, b';') {
            at = tok_after(t);
            continue;
        }
        seen = true;
        let Some((end, _)) = next_sql(b, t.off).ok() else {
            return ScriptAccess::Read;
        };
        if !is_read(b, t) {
            if tok_is(b, t, "PRAGMA") {
                let Some(op) = parse_pragma(sql[t.off as usize..end as usize].as_bytes()).ok()
                else {
                    return ScriptAccess::Read;
                };
                if op.writes() && !matches!(op, PragmaOp::SetJournalMode(_)) {
                    return ScriptAccess::Write;
                }
            } else if is_tx_control_start(b, t) {
                let Some(op) = parse_control(sql[t.off as usize..end as usize].as_bytes()).ok()
                else {
                    return ScriptAccess::Read;
                };
                if let Control::Begin(mode) = &op
                    && (matches!(*mode, BeginMode::Immediate)
                        || matches!(*mode, BeginMode::Exclusive))
                {
                    return ScriptAccess::Write;
                }
            } else {
                return ScriptAccess::Write;
            }
        }
        at = end + 1;
    }
    if seen {
        ScriptAccess::Read
    } else {
        ScriptAccess::Empty
    }
}

/// A real journal mode change needs the writer lease; an idempotent
/// request stays a read.
pub fn ss_mode_change(sql: &str, mode: MainMode) -> bool {
    let b = sql.as_bytes();
    let mut at: u64 = 0;
    while at < b.len() as u64 {
        let t = lex_at(b, at);
        if t.kind == TK_END {
            break;
        }
        if tok_punct(b, t, b';') {
            at = tok_after(t);
            continue;
        }
        let Some((end, _)) = next_sql(b, t.off).ok() else {
            return false;
        };
        if tok_is(b, t, "PRAGMA")
            && let Some(PragmaOp::SetJournalMode(target)) =
                parse_pragma(sql[t.off as usize..end as usize].as_bytes()).ok()
            && target != mode
        {
            return true;
        }
        at = end + 1;
    }
    false
}

pub fn open_session(
    path: &str,
    sql: &str,
    scratch: &str,
    access: ScriptAccess,
) -> Result<Session, Error> {
    if path == ":memory:" {
        return writer_session(acquire_memory(&[], Access::Exclusive)?);
    }
    if matches!(access, ScriptAccess::Write) {
        return write_session(path, scratch);
    }
    let p = acquire(path, Access::Reader, "")?;
    if ss_mode_change(sql, journal_mode(header(&p))) {
        Pager::close(p);
        return write_session(path, scratch);
    }
    read_session(p)
}

/// An earlier scratch failure takes precedence over a later SQL error of
/// the same statement. Never retry an unsuccessful I/O operation.
pub fn staged_outcome(result: Result<Outcome, Error>, out: &mut Output) -> Result<Outcome, Error> {
    if let Err(e) = result
        && matches!(e, Error::Io | Error::Full | Error::BrokenPipe)
    {
        return Err(e);
    }
    out.flush_ready()?;
    match result {
        Ok(done) => Ok(done),
        Err(e) => Err(e),
    }
}

pub fn run_statements(
    s: &mut Session,
    sql: &str,
    header: bool,
    out: &mut Output,
) -> Result<Outcome, Error> {
    clear_pager_err(&mut s.pager);
    let b = sql.as_bytes();
    let mut res = ss_none();
    let mut ran = false;
    let mut at: u64 = 0;
    while at < b.len() as u64 {
        let start = lex_at(b, at);
        if start.kind == TK_END {
            break;
        }
        if tok_punct(b, start, b';') {
            at = tok_after(start);
            continue;
        }
        ran = true;
        let extent = sql_extent(b, start.off)?;
        let end = extent.end;
        clear_pager_err(&mut s.pager);
        let result = ss_execute(
            s,
            &sql[start.off as usize..end as usize],
            header,
            out,
            Some(insert_tail(extent, start.off)),
        );
        res = staged_outcome(result, out)?;
        at = end + 1;
    }
    clear_pager_err(&mut s.pager);
    res.ran = ran;
    Ok(res)
}

/// Run a script with a bounded in-memory result. Each autocommit publishes
/// separately. An error discards the entire result and any uncommitted work.
/// SQL dates use the same fixed clock as `execute_script_in`.
pub fn execute_script(path: &str, sql: &str, header: bool, fd: i32) -> Result<Outcome, Error> {
    execute_script_in(path, sql, header, fd, "")
}

/// Validate a script and open the session it needs: `.None` when it holds no statement,
/// so an empty script never opens, creates or locks the database.
pub fn open_script(path: &str, sql: &str, scratch: &str) -> Result<Option<Session>, Error> {
    if until_nul(sql.as_bytes()).len() != sql.len() {
        return Err(Error::Usage);
    }
    let access = script_access(sql);
    if matches!(access, ScriptAccess::Empty) {
        return Ok(None);
    }
    let mut s = open_session(path, sql, scratch, access)?;
    s.boundary = ErrorBoundary::Script;
    Ok(Some(s))
}

pub fn execute_script_with(
    path: &str,
    sql: &str,
    header: bool,
    fd: i32,
    scratch: &str,
    mode: WalClose,
) -> Result<Outcome, Error> {
    if fd < 0 {
        return Err(Error::Usage);
    }
    let Some(mut s) = open_script(path, sql, scratch)? else {
        return Ok(ss_none());
    };
    let result: Result<_, Error> = (|| {
        let mut out = Output::staged(scratch);
        let result: Result<_, Error> = (|| {
            let res = run_statements(&mut s, sql, header, &mut out)?;
            abort_session(&mut s)?;
            check_lease(&s.pager)?;
            out.publish(fd)?;
            Ok(res)
        })();
        out.release();
        result
    })();
    close_session_with(s, mode);
    result
}

/// With a scratch directory, spill large results into an unlinked file.
/// The descriptor belongs to the caller, even when publication fails.
/// SQL dates use the same fixed clock as a `Database` that has not set its own.
pub fn execute_script_in(
    path: &str,
    sql: &str,
    header: bool,
    fd: i32,
    scratch: &str,
) -> Result<Outcome, Error> {
    execute_script_with(path, sql, header, fd, scratch, WalClose::Checkpoint)
}

/// `execute_script_in` publishing to `std.sys.Stdio` instead of a descriptor. A result
/// under FLUSH_AT never touches `scratch`: it goes from memory straight to stdout. A
/// reader that hung up fails `BrokenPipe`. SQL dates use the UTC time the script starts,
/// read once from `std.sys.Clock`.
pub fn execute_script_stdio(
    path: &str,
    sql: &str,
    header: bool,
    scratch: &str,
) -> Result<Outcome, Error> {
    let Some(s) = open_script(path, sql, scratch)? else {
        return Ok(ss_none());
    };
    let mut s_scope = Scoped::new(s, close_session);
    let s = &mut *s_scope;
    crate::random::seed_pager_random(&mut s.pager)?;
    s.pager.clock_wall_ns = Some(clock_wall_now_ns());
    let mut out = Output::staged(scratch);
    let result: Result<_, Error> = (|| {
        let res = run_statements(s, sql, header, &mut out)?;
        abort_session(s)?;
        check_lease(&s.pager)?;
        out.publish_stdio()?;
        Ok(res)
    })();
    out.release();
    result
}
