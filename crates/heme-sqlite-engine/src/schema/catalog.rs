use crate::*;

/// Catalog edits address sqlite_schema's physical integer keys. In
/// particular neither vector position nor root page identifies an object:
/// deletes leave holes, compaction moves roots, and all views have root 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectRef {
    pub rowid: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefPart {
    Object,
    Column(ColumnId),
}

#[derive(Clone, Copy, Debug)]
pub struct NameUse {
    pub source: ObjectRef,
    pub span: StrSpan,
    pub target: ObjectRef,
    pub part: RefPart,
}

#[derive(Clone, Copy, Debug)]
pub enum ObjectSlot {
    Table(TableId),
    Index(IndexId),
    View(u32),
    Trigger(u32),
    Virtual(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct CatalogEntry {
    pub id: ObjectRef,
    pub slot: ObjectSlot,
}

#[derive(Clone, Copy, Debug)]
pub enum BindingState {
    Deferred,
    Resolved,
    InvalidView,
}

/// Running byte budgets mirrored from a full `sqlite_schema` load so
/// incremental DDL enforces the same caps without rescanning page 1.
/// Stored as `u32` (`MAX_BUFFERED_RECORD` is 64 MiB and `MAX_RETAINED`
/// is 128 MiB) so it packs beside `BindingState` (+8 B on `SqlObjects`).
#[derive(Clone, Copy, Debug)]
pub struct CatalogBytes {
    pub schema: u32,
    pub exprs: u32,
    pub refs: u32,
}

/// Physical rowid and encoded record charge (`payload_len + 128`) of one
/// appended `sqlite_schema` row.
#[derive(Clone, Copy, Debug)]
pub struct SchemaRowPos {
    pub rowid: i64,
    pub bytes: u64,
}

#[derive(Clone, Debug)]
pub struct SqlObjects {
    pub triggers: Vec<TriggerRule>,
    pub references: Vec<ReferenceRule>,
    pub order: Vec<CatalogEntry>,
    pub names: Vec<NameUse>,
    pub joins: Vec<(ObjectRef, ColumnId)>,
    pub state: BindingState,
    pub bytes: CatalogBytes,
}

#[derive(Clone, Debug)]
pub struct SchemaLine {
    pub id: ObjectRef,
    pub kind: Str,
    pub name: Str,
    pub owner: Str,
    pub root: u32,
    pub sql: Option<Str>,
}

#[derive(Clone, Debug)]
pub enum LineEdit {
    Insert(SchemaLine),
    Replace(ObjectRef, SchemaLine),
    Remove(ObjectRef),
}

#[derive(Clone, Debug)]
pub enum RowRewrite {
    Metadata,
    Validate(TableId),
    Rebuild(TableId, Vec<ColumnId>),
}

#[derive(Clone, Debug)]
pub struct SchemaDelta {
    pub stamp: Epoch,
    pub edits: Vec<LineEdit>,
    pub rewrite: RowRewrite,
    pub alter: Option<AlterRule>,
}

/// The schema binder enumerates each kind in physical order, even when
/// secondary trees are later proved in owner order. Keep the same indices.
pub fn catalog_slot(
    counts: &mut [u64; 5],
    kind: &str,
    is_virtual: bool,
) -> Result<ObjectSlot, Error> {
    if name_eq(kind, "table") && is_virtual {
        counts[4] += 1;
        Ok(ObjectSlot::Virtual((counts[4] - 1) as u32))
    } else if name_eq(kind, "table") {
        counts[0] += 1;
        Ok(ObjectSlot::Table(TableId {
            raw: (counts[0] - 1) as u32,
        }))
    } else if name_eq(kind, "index") {
        counts[1] += 1;
        Ok(ObjectSlot::Index(IndexId {
            raw: (counts[1] - 1) as u32,
        }))
    } else if name_eq(kind, "view") {
        counts[2] += 1;
        Ok(ObjectSlot::View((counts[2] - 1) as u32))
    } else if name_eq(kind, "trigger") {
        counts[3] += 1;
        Ok(ObjectSlot::Trigger((counts[3] - 1) as u32))
    } else {
        Err(Error::Unsupported)
    }
}

pub fn validate_objects(cat: &Catalog, counts: [u64; 5]) -> Result<(), Error> {
    if counts[0] != cat.schema.tables.len() as u64
        || counts[1] != cat.schema.indexes.len() as u64
        || counts[2] != cat.schema.views.len() as u64
        || counts[4] != cat.schema.fts.len() as u64
    {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn physical_catalog(p: &Pager, rows: &[Vec<OwnedVal>], ids: &[i64]) -> Result<Catalog, Error> {
    physical_catalog_with_key(p, rows, ids, default_hash_key())
}

/// Reconstitute an editable image on demand, not on a point read or an
/// ordinary write. The live schema is the sole owner of definition text.
pub fn catalog_lines(cat: &Catalog) -> Result<Vec<SchemaLine>, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let mut lines: Vec<SchemaLine> = Vec::new();
    for &entry in objects.order.iter() {
        let id = entry.id;
        let line = match entry.slot {
            ObjectSlot::Table(table) => {
                let t = &cat.schema.tables[table.raw as usize];
                SchemaLine {
                    id,
                    kind: Str::lit("table"),
                    name: t.name.to_text(),
                    owner: t.name.to_text(),
                    root: t.root,
                    sql: Some(t.sql.to_text()),
                }
            }
            ObjectSlot::Index(index) => {
                let ix = &cat.schema.indexes[index.raw as usize];
                let sql = if ix.sql.is_empty() {
                    None
                } else {
                    Some(ix.sql.to_text())
                };
                SchemaLine {
                    id,
                    kind: Str::lit("index"),
                    name: ix.name.to_text(),
                    owner: ix.table.to_text(),
                    root: ix.root,
                    sql,
                }
            }
            ObjectSlot::Trigger(i) => {
                let r = &objects.triggers[i as usize];
                if r.line != id {
                    return Err(Error::Corrupt);
                }
                SchemaLine {
                    id,
                    kind: Str::lit("trigger"),
                    name: r.name.to_text(),
                    owner: r.owner.to_text(),
                    root: 0,
                    sql: Some(r.definition.to_text()),
                }
            }
            ObjectSlot::View(i) => {
                let v = &cat.schema.views[i as usize];
                SchemaLine {
                    id,
                    kind: Str::lit("view"),
                    name: v.name.to_text(),
                    owner: v.name.to_text(),
                    root: 0,
                    sql: Some(v.definition.to_text()),
                }
            }
            ObjectSlot::Virtual(i) => {
                let ft = &cat.schema.fts[i as usize];
                SchemaLine {
                    id,
                    kind: Str::lit("table"),
                    name: ft.name.to_text(),
                    owner: ft.name.to_text(),
                    root: 0,
                    sql: Some(ft.sql.to_text()),
                }
            }
        };
        lines.push(line);
    }
    Ok(lines)
}

pub fn new_object(rows: &[SchemaLine]) -> Result<ObjectRef, Error> {
    if rows.is_empty() {
        return Ok(ObjectRef { rowid: 1 });
    }
    let last = rows[rows.len() - 1].id.rowid;
    if last == i64::MAX {
        return Err(Error::ResourceLimit);
    }
    Ok(ObjectRef { rowid: last + 1 })
}

pub fn line_values(line: &SchemaLine) -> Vec<OwnedVal> {
    let text = if let Some(sql) = &line.sql {
        ss_text(sql)
    } else {
        OwnedVal::Null
    };
    vec![
        ss_text(&line.kind),
        ss_text(&line.name),
        ss_text(&line.owner),
        OwnedVal::Int(line.root as i64),
        text,
    ]
}

pub fn edit_catalog_rows(
    p: &mut Pager,
    edits: &[LineEdit],
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let spec = schema_tree();
    let mut bytes = Bytes::new();
    for edit in edits.iter() {
        match edit {
            LineEdit::Insert(line) => {
                let vals = line_values(line);
                put_record(&vals, line.id.rowid, &[], &mut bytes)?;
                change_cell(
                    p,
                    &spec,
                    Change::Add(Key::Rowid(line.id.rowid), &bytes),
                    tmp,
                )?;
            }
            LineEdit::Replace(id, line) => {
                if line.id != *id {
                    return Err(Error::Corrupt);
                }
                let vals = line_values(line);
                put_record(&vals, id.rowid, &[], &mut bytes)?;
                change_cell(p, &spec, Change::Replace(Key::Rowid(id.rowid), &bytes), tmp)?;
            }
            LineEdit::Remove(id) => {
                change_cell(p, &spec, Change::Remove(Key::Rowid(id.rowid)), tmp)?
            }
        }
    }
    Ok(())
}

/// The layout stamp belongs to this connection, not the transient pager
/// epoch, which can change on a data-only commit. Edits, the new cookie and
/// a full bind of the edited schema are one statement or nothing.
pub fn execute_delta(s: &mut Session, delta: SchemaDelta) -> Result<(), Error> {
    if delta.stamp != s.layout {
        return Err(Error::Corrupt);
    }
    let projected = if let Some(rule) = &delta.alter {
        if rule.rejected {
            return Err(Error::Sql(0));
        }
        let Some(before) = &s.catalog else {
            return Err(Error::Corrupt);
        };
        if rule.non_constant_default && !alter_table_empty(&mut s.pager, before, rule.table)? {
            return Err(Error::Sql(0));
        }
        if rule.stored_added && !alter_table_empty(&mut s.pager, before, rule.table)? {
            return Err(Error::Sql(0));
        }
        let after = {
            let hash_key = s.hash_key;
            project_alter(&mut s.pager, before, &delta.edits, rule, hash_key)
        }?;
        if !s.pager.trusted_schema {
            for rules in after.tables.iter() {
                reject_untrusted_checks(&rules.checks)?;
            }
        }
        Some(after)
    } else {
        None
    };
    if delta.edits.is_empty() {
        if !matches!(delta.rewrite, RowRewrite::Metadata) {
            return Err(Error::Corrupt);
        }
        return Ok(());
    }
    let boundary = begin_statement(s)?;
    let floor = s.pager.work.spool_top;
    let changed = 'try_1: {
        match ss_format_schema(&mut s.pager) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        if let Some(after) = &projected {
            let Some(before) = &s.catalog else {
                break 'try_1 Err(Error::Corrupt);
            };
            if s.rules.foreign_keys
                && let Some(rule) = &delta.alter
            {
                match alter_debt(
                    &mut s.pager,
                    before,
                    after,
                    rule,
                    &delta.rewrite,
                    &mut s.rules.log,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            }
            match {
                let hash_key = s.hash_key;
                alter_rows(
                    &mut s.pager,
                    before,
                    after,
                    &delta.rewrite,
                    &mut s.work,
                    &mut s.tree,
                    hash_key,
                )
            } {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if let Some(rule2) = &delta.alter
                && !rule2.rename_from.is_empty()
            {
                match seq_rename(&mut s.pager, before, &rule2.rename_from, &rule2.rename_to) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            }
        } else if !matches!(delta.rewrite, RowRewrite::Metadata) {
            break 'try_1 Err(Error::Corrupt);
        }
        match edit_catalog_rows(&mut s.pager, &delta.edits, &mut s.tree) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let mut next = match {
            let hash_key = s.hash_key;
            ss_writer_catalog_with_key(&mut s.pager, hash_key)
        } {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        match ss_bump_cookie(&mut s.pager) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        next.epoch = s.pager.schema_epoch;
        match advance_layout(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        s.catalog = Some(Arc::new(next));
        s.facts.current = ClassWork::Unavailable;
        Ok(())
    };
    reset_work_to(&mut s.pager.work, &mut s.work, floor);
    if let Err(e) = changed {
        cancel_statement(s, boundary)?;
        return Err(e);
    }
    accept_statement(s, boundary)
}
