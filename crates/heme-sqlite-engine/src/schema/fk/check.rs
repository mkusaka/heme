use crate::*;

/// A REAL column can store an integral payload compactly, but the value
/// handed to TEXT affinity (and to an ON UPDATE assignment) is still REAL.
pub fn reference_value(t: &Table, row: &WriteRow, col: ColumnId) -> OwnedVal {
    let v = &row.vals[col.raw as usize];
    if matches!(t.cols[col.raw as usize].affinity, Affinity::Real)
        && let OwnedVal::Int(n) = v
    {
        return OwnedVal::Real(*n as f64);
    }
    v.clone()
}

/// A key probe applies the parent's *comparison* affinity. In particular
/// REAL does not round a child INTEGER to double before comparing it.
pub fn reference_operand(t: &Table, child: &WriteRow, pair: RefPair) -> OwnedVal {
    let v = reference_value(t, child, pair.child);
    let aff = if matches!(pair.affinity, Affinity::Real) {
        Affinity::Numeric
    } else {
        pair.affinity
    };
    coerce(v, aff)
}

pub fn exempt(rule: &ReferenceRule, child: &WriteRow) -> bool {
    if let Some(key) = &rule.resolved {
        for &pair in key.pairs.iter() {
            if matches!(child.vals[pair.child.raw as usize], OwnedVal::Null) {
                return true;
            }
        }
    } else {
        for &col in rule.columns.iter() {
            if matches!(child.vals[col.raw as usize], OwnedVal::Null) {
                return true;
            }
        }
    }
    false
}

#[derive(Clone, Copy, Debug)]
pub enum ForeignProbe {
    Present,
    Missing,
    SecondaryMiss(TableId, TreeId, IndexId, u32),
}

/// Per-index miss certification state within a single read-only report at a
/// fixed `(cat.epoch, p.mutation)`. The first miss checks only its own prefix;
/// a second miss certifies the whole secondary index once via `mu_certify` so
/// subsequent orphans skip full parent scans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissCert {
    Unseen,
    Seen,
    Certified,
    Uncertifiable,
}

pub fn probe_foreign(
    p: &mut Pager,
    cat: &Catalog,
    rule: &ReferenceRule,
    child: &WriteRow,
    buf: &mut Bytes,
    d: &mut Decode,
    enforcing: bool,
) -> Result<ForeignProbe, Error> {
    if exempt(rule, child) {
        return Ok(ForeignProbe::Present);
    }
    let Some(key) = &rule.resolved else {
        return Ok(ForeignProbe::Missing);
    };
    let t = &cat.schema.tables[rule.owner.raw as usize];
    let spec = &cat.trees[key.tree.raw as usize];
    if matches!(spec.kind, TreeKind::Rowids(_)) {
        let v = if enforcing {
            reference_value(t, child, key.pairs[0].child)
        } else {
            reference_operand(t, child, key.pairs[0])
        };
        // The diagnostic uses a rowid *seek*, not an assignment. Even
        // TEXT which converts to an integral REAL is comparable here.
        let OwnedVal::Int(id) = coerce_rowid(v) else {
            return Ok(ForeignProbe::Missing);
        };
        return Ok(if mu_find(p, spec, Key::Rowid(id), d)? {
            ForeignProbe::Present
        } else {
            ForeignProbe::Missing
        });
    }
    // Keep one operand per key *term*, not per column. For an implicit
    // composite PK(x,x), REFERENCES p compares both child fields to x.
    let mut vals: Vec<OwnedVal> = Vec::new();
    let mut retained = 0u64;
    for &pair in key.pairs.iter() {
        charge(
            &mut retained,
            64 + binding_bytes(&child.vals[pair.child.raw as usize]),
        )?;
        vals.push(reference_operand(t, child, pair));
    }
    let n = vals.len() as u64 as u32;
    put_record(&vals, 0, &[], buf)?;
    let found = mu_find(p, spec, Key::Record(buf, n), d)?;
    if let TreeKind::Secondary(id) = spec.kind {
        if found {
            let primary = &cat.trees[cat.tables[key.table.raw as usize].primary.raw as usize];
            buf.clear();
            buf.extend_from_slice(&d.bytes);
            let _ = mu_resolve(
                p,
                primary,
                &cat.schema.tables[key.table.raw as usize],
                spec,
                buf,
                d,
            )?;
            return Ok(ForeignProbe::Present);
        }
        return Ok(ForeignProbe::SecondaryMiss(key.table, key.tree, id, n));
    }
    if found {
        Ok(ForeignProbe::Present)
    } else {
        Ok(ForeignProbe::Missing)
    }
}

/// Use the same checked unique hit and miss proof as a write. A stale
/// secondary is corruption, not a missing parent or a satisfied reference.
pub fn foreign_missing(
    p: &mut Pager,
    cat: &Catalog,
    rule: &ReferenceRule,
    child: &WriteRow,
    facts: &Evidence,
    d: &mut Decode,
    enforcing: bool,
) -> Result<bool, Error> {
    let mut buf = Bytes::new();
    match probe_foreign(p, cat, rule, child, &mut buf, d, enforcing)? {
        ForeignProbe::Present => Ok(false),
        ForeignProbe::Missing => Ok(true),
        ForeignProbe::SecondaryMiss(table, tree, _, n) => {
            let spec = &cat.trees[tree.raw as usize];
            if !facts.trusted && !mu_coverage_exact(cat, p, facts, spec) {
                verify_prefix_miss(p, cat, table, spec, n, &buf, d)?;
            }
            Ok(true)
        }
    }
}

pub fn verify_report_miss(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    spec: &TreeSpec,
    id: IndexId,
    terms: u32,
    prefix: &[u8],
    facts: &Evidence,
    certs: &mut Vec<MissCert>,
    tw: &mut TreeWork,
    d: &mut Decode,
) -> Result<(), Error> {
    if facts.trusted || mu_coverage_exact(cat, p, facts, spec) {
        return Ok(());
    }
    let slot = id.raw as u64;
    if slot >= cat.schema.indexes.len() as u64 {
        return Err(Error::Corrupt);
    }
    if (certs.len() as u64) <= slot {
        certs.reserve((slot + 1 - certs.len() as u64) as usize);
    }
    while (certs.len() as u64) <= slot {
        certs.push(MissCert::Unseen);
    }
    match certs[slot as usize] {
        MissCert::Certified => Ok(()),
        MissCert::Unseen => {
            verify_prefix_miss(p, cat, table, spec, terms, prefix, d)?;
            certs[slot as usize] = MissCert::Seen;
            Ok(())
        }
        MissCert::Seen => {
            let floor = p.work.spool_top;
            let ok = match 'try_1: {
                match mu_certify(p, cat, table, spec, tw) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(Error::Unsupported) => {
                    rewind_spool(&mut p.work, floor);
                    if !matches!(p.work.policy, ScratchPolicy::ReadOnly) {
                        return Err(Error::Unsupported);
                    }
                    false
                }
                Err(e) => {
                    rewind_spool(&mut p.work, floor);
                    return Err(e);
                }
            };
            if ok {
                certs[slot as usize] = MissCert::Certified;
                Ok(())
            } else {
                // Read-only readers cannot spill large external sorts; keep
                // checking each miss directly instead of failing Unsupported.
                certs[slot as usize] = MissCert::Uncertifiable;
                verify_prefix_miss(p, cat, table, spec, terms, prefix, d)
            }
        }
        MissCert::Uncertifiable => verify_prefix_miss(p, cat, table, spec, terms, prefix, d),
    }
}

/// Ordinary read-only connections need not understand every sibling's
/// writable schema. Only the metadata query requests the checked binding,
/// once per snapshot. Never cache a failure as an empty list of rules.
pub fn reference_catalog(s: &mut Session) -> Result<(), Error> {
    fresh_catalog(s)?;
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    if cat.objects.is_some() {
        return Ok(());
    }
    if writer_access(s.pager.lease.access) {
        return Err(Error::Corrupt);
    }
    let checked = {
        let hash_key = s.hash_key;
        ss_writer_catalog_with_key(&mut s.pager, hash_key)
    }?;
    if cat.trees.len() != checked.trees.len()
        || cat.schema.views.len() != checked.schema.views.len()
    {
        return Err(Error::Unsupported);
    }
    for i in 0..cat.trees.len() as u64 {
        if cat.trees[i as usize].root != checked.trees[i as usize].root
            || cat.trees[i as usize].kind != checked.trees[i as usize].kind
        {
            return Err(Error::Corrupt);
        }
    }
    s.catalog = Some(Arc::new(checked));
    Ok(())
}

pub fn reporting(schema: &Schema, op: &PragmaOp, owner: TableId) -> bool {
    match op {
        PragmaOp::ForeignKeyCheck => true,
        PragmaOp::ForeignKeyCheckTable(name) | PragmaOp::ForeignKeyList(Some(name)) => {
            name_eq(&schema.tables[owner.raw as usize].name, name)
        }
        _ => false,
    }
}

pub fn prepare_foreign_report(s: &mut Session, op: &PragmaOp) -> Result<(), Error> {
    reference_catalog(s)?;
    if matches!(op, PragmaOp::ForeignKeyList(_)) {
        return Ok(());
    }
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    if let PragmaOp::ForeignKeyCheckTable(name) = op
        && cat.schema.table_index(name).is_none()
        && cat.schema.view_index(name).is_none()
    {
        return Err(Error::NotFound);
    }
    for rule in objects.references.iter() {
        if !reporting(&cat.schema, op, rule.owner) || rule.resolved.is_some() {
            continue;
        }
        // No table: report each non-NULL child. Wrong key: fail even if
        // the child table is empty, before exposing any result rows.
        if cat.schema.table_index(&rule.parent_name).is_some()
            || cat.schema.view_index(&rule.parent_name).is_some()
        {
            return Err(Error::Sql(0));
        }
    }
    Ok(())
}

pub fn action_text(action: RefAction) -> String {
    match action {
        RefAction::NoAction => "NO ACTION".to_string(),
        RefAction::Restrict => "RESTRICT".to_string(),
        RefAction::Cascade => "CASCADE".to_string(),
        RefAction::SetNull => "SET NULL".to_string(),
        RefAction::SetDefault => "SET DEFAULT".to_string(),
    }
}

pub fn report_row(r: &mut Relation, vals: Vec<OwnedVal>) -> Result<(), Error> {
    let mut bytes = 80 + vals.len() as u64 * 32;
    for v in vals.iter() {
        bytes += binding_bytes(v);
    }
    charge(&mut r.retained, bytes)?;
    r.rows.push(OutRow {
        vals,
        keys: Vec::new(),
        ord: r.rows.len() as u64,
        bytes,
        col0_json: false,
    });
    Ok(())
}

pub fn list_references(
    cat: &Catalog,
    rules: &[ReferenceRule],
    r: &mut Relation,
) -> Result<(), Error> {
    for rule in rules.iter() {
        let t = &cat.schema.tables[rule.owner.raw as usize];
        for i in 0..rule.columns.len() as u64 {
            let parent = if !rule.parent_columns.is_empty() {
                ss_text(&rule.parent_columns[i as usize])
            } else {
                OwnedVal::Null
            };
            report_row(
                r,
                vec![
                    OwnedVal::Int(rule.ordinal as i64),
                    OwnedVal::Int(i as i64),
                    ss_text(&rule.parent_name),
                    ss_text(&t.cols[rule.columns[i as usize].raw as usize].name),
                    parent,
                    ss_text(&action_text(rule.update)),
                    ss_text(&action_text(rule.remove)),
                    ss_text("NONE"),
                ],
            )?;
        }
    }
    Ok(())
}

pub fn check_references(
    p: &mut Pager,
    cat: &Catalog,
    rules: &[ReferenceRule],
    facts: &Evidence,
    certs: &mut Vec<MissCert>,
    tw: &mut TreeWork,
    r: &mut Relation,
) -> Result<(), Error> {
    let owner = rules[0].owner;
    let t = &cat.schema.tables[owner.raw as usize];
    let primary = &cat.trees[cat.tables[owner.raw as usize].primary.raw as usize];
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut d = decode_new();
    let mut buf = Bytes::new();
    let mut cursor = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut at = first(p, primary, &mut cursor)?;
    while let Some(pos) = at {
        let row = mu_at(p, primary, t, &defaults, &cursor, pos, &mut d)?;
        for rule in rules.iter() {
            let missing = match probe_foreign(p, cat, rule, &row, &mut buf, &mut d, false)? {
                ForeignProbe::Present => false,
                ForeignProbe::Missing => true,
                ForeignProbe::SecondaryMiss(table, tree, id, n) => {
                    verify_report_miss(
                        p,
                        cat,
                        table,
                        &cat.trees[tree.raw as usize],
                        id,
                        n,
                        &buf,
                        facts,
                        certs,
                        tw,
                        &mut d,
                    )?;
                    true
                }
            };
            if missing {
                let id = if t.without_rowid {
                    OwnedVal::Null
                } else {
                    OwnedVal::Int(row.id)
                };
                report_row(
                    r,
                    vec![
                        ss_text(&t.name),
                        id,
                        ss_text(&rule.parent_name),
                        OwnedVal::Int(rule.ordinal as i64),
                    ],
                )?;
            }
        }
        at = advance(p, primary, &mut cursor, &mut d)?;
    }
    Ok(())
}

pub fn foreign_report(
    s: &mut Session,
    op: &PragmaOp,
    labels: bool,
    out: &mut Output,
) -> Result<(), Error> {
    prepare_foreign_report(s, op)?;
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let rules = &objects.references;
    let mut r = relation();
    let mut certs: Vec<MissCert> = Vec::new();
    let mut tw = tree_work();
    let mut start = 0u64;
    while start < rules.len() as u64 {
        let owner = rules[start as usize].owner;
        let mut end = start + 1;
        while end < rules.len() as u64 && rules[end as usize].owner == owner {
            end += 1;
        }
        if reporting(&cat.schema, op, owner) {
            if matches!(op, PragmaOp::ForeignKeyList(_)) {
                list_references(cat, &rules[start as usize..end as usize], &mut r)?;
            } else {
                check_references(
                    &mut s.pager,
                    cat,
                    &rules[start as usize..end as usize],
                    &s.facts,
                    &mut certs,
                    &mut tw,
                    &mut r,
                )?;
            }
        }
        start = end;
    }
    if matches!(out.destination, Destination::Typed) {
        let cursor = read_cursor(&s.pager, &cat.schema, empty_query(), r)?;
        s.reading.push(cursor);
        Ok(())
    } else {
        let rows = r.rows;
        for row in rows {
            pragma_output(op, row.vals.clone(), labels && row.ord == 0, out)?;
        }
        Ok(())
    }
}
