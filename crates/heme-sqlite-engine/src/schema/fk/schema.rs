use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefAction {
    NoAction,
    Restrict,
    Cascade,
    SetNull,
    SetDefault,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefTime {
    Immediate,
    Deferred,
}

#[derive(Clone, Copy, Debug)]
pub struct RefPair {
    pub child: ColumnId,
    pub parent: Target,
    pub affinity: Affinity,
    pub coll: Collation,
}

#[derive(Clone, Debug)]
pub struct ParentKey {
    pub table: TableId,
    pub tree: TreeId,
    pub pairs: Vec<RefPair>,
}

#[derive(Clone, Debug)]
pub struct ReferenceRule {
    pub owner: TableId,
    pub ordinal: u32,
    pub columns: Vec<ColumnId>,
    pub parent_name: Str,
    pub parent_columns: Vec<Str>,
    pub resolved: Option<ParentKey>,
    pub remove: RefAction,
    pub update: RefAction,
    pub timing: RefTime,
}

/// DDL coordinates are transient. Only a table constraint spells the
/// child field names; an inline REFERENCES belongs to its declaring field.
#[derive(Debug)]
pub struct ReferenceSite {
    pub columns: Vec<ColumnId>,
    pub children: Vec<Token>,
    pub parent: Token,
    pub targets: Vec<Token>,
    pub remove: RefAction,
    pub update: RefAction,
    pub timing: RefTime,
}

pub fn reference_names(d: &mut Ddl<'_>) -> Result<Vec<Token>, Error> {
    if !d.punct(b'(') {
        return Err(Error::Sql(d.peek().off));
    }
    d.take();
    let mut names: Vec<Token> = Vec::new();
    loop {
        let token = d.take_name()?;
        if names.len() >= 2000 {
            return Err(Error::ResourceLimit);
        }
        names.push(token);
        if d.punct(b')') {
            d.take();
            break;
        }
        if !d.punct(b',') {
            return Err(Error::Sql(d.peek().off));
        }
        let _ = d.take();
    }
    Ok(names)
}

pub fn reference_action(d: &mut Ddl<'_>) -> Result<RefAction, Error> {
    if d.accept("RESTRICT") {
        return Ok(RefAction::Restrict);
    }
    if d.accept("CASCADE") {
        return Ok(RefAction::Cascade);
    }
    if d.accept("SET") {
        if d.accept("NULL") {
            return Ok(RefAction::SetNull);
        }
        d.expect("DEFAULT")?;
        return Ok(RefAction::SetDefault);
    }
    d.expect("NO")?;
    d.expect("ACTION")?;
    Ok(RefAction::NoAction)
}

/// Always consume the complete action grammar, including with enforcement
/// disabled. SQLite accepts MATCH names as SIMPLE and ignores ON INSERT.
pub fn ddl_reference(
    d: &mut Ddl<'_>,
    to: u64,
    columns: Vec<ColumnId>,
    children: Vec<Token>,
) -> Result<ReferenceSite, Error> {
    let parent = d.take_name()?;
    let targets = if d.punct(b'(') {
        reference_names(d)?
    } else {
        Vec::new()
    };
    if !targets.is_empty() && targets.len() != columns.len() {
        return Err(Error::Sql(parent.off));
    }
    let mut remove = RefAction::NoAction;
    let mut update = RefAction::NoAction;
    while d.peek().off < to {
        if d.accept("MATCH") {
            let _ = d.take_name()?;
            continue;
        }
        if !d.accept("ON") {
            break;
        }
        if d.accept("DELETE") {
            remove = reference_action(d)?;
        } else if d.accept("UPDATE") {
            update = reference_action(d)?;
        } else {
            d.expect("INSERT")?;
            let _ = reference_action(d)?;
        }
    }
    let mut timing = RefTime::Immediate;
    let negative = d.is_word("NOT") && tok_is(d.b, lex_at(d.b, tok_after(d.peek())), "DEFERRABLE");
    if negative {
        d.take();
    }
    if d.accept("DEFERRABLE") && d.accept("INITIALLY") {
        if d.accept("DEFERRED") {
            if !negative {
                timing = RefTime::Deferred;
            }
        } else {
            d.expect("IMMEDIATE")?;
        }
    }
    if d.at > to {
        return Err(Error::Sql(parent.off));
    }
    Ok(ReferenceSite {
        columns,
        children,
        parent,
        targets,
        remove,
        update,
        timing,
    })
}

pub fn reference_uses(
    schema: &Schema,
    table: TableId,
    site: &ReferenceSite,
    refs: &mut Vec<BoundUse>,
) -> Result<(), Error> {
    let sql = &schema.tables[table.raw as usize].sql;
    for i in 0..site.children.len() as u64 {
        let part = RefPart::Column(site.columns[i as usize]);
        refs.push(BoundUse {
            table,
            part,
            span: token_span(site.children[i as usize], 0)?,
        });
    }
    let Some(ti) = schema.table_index(&span_text(sql.as_bytes(), site.parent)) else {
        return Ok(());
    };
    let parent = TableId { raw: ti as u32 };
    refs.push(BoundUse {
        table: parent,
        part: RefPart::Object,
        span: token_span(site.parent, 0)?,
    });
    for &name in site.targets.iter() {
        if let Some(index) = schema.tables[ti as usize].col_index(&span_text(sql.as_bytes(), name))
        {
            let part = RefPart::Column(ColumnId { raw: index as u32 });
            refs.push(BoundUse {
                table: parent,
                part,
                span: token_span(name, 0)?,
            });
        }
    }
    Ok(())
}

/// Implicit references use the entire declared primary key, not just
/// some UNIQUE index on the same table and never the hidden rowid.
pub fn declared_primary(cat: &Catalog, table: TableId, spec: &TreeSpec) -> bool {
    let t = &cat.schema.tables[table.raw as usize];
    if matches!(spec.kind, TreeKind::Rowids(_)) {
        return t.rowid_alias.is_some();
    }
    if matches!(spec.kind, TreeKind::Clustered(_)) {
        return true;
    }
    let TreeKind::Secondary(ix) = spec.kind else {
        return false;
    };
    let Some(n) = cat.tables[table.raw as usize].primary_index else {
        return false;
    };
    name_eq(
        &cat.schema.indexes[ix.raw as usize].name,
        &ddl_auto_name(&t.name, n),
    )
}

pub fn key_conflict_ext(cat: &Catalog, table: TableId, spec: &TreeSpec) -> i32 {
    if declared_primary(cat, table, spec) {
        return EXT_CONSTRAINT_PRIMARYKEY;
    }
    if matches!(spec.kind, TreeKind::Rowids(_)) {
        return EXT_CONSTRAINT_ROWID;
    }
    EXT_CONSTRAINT_UNIQUE
}

/// Emit pairs in physical parent key order. An explicit target may
/// permute the unique columns, but its collations come from the column
/// declarations. The implicit form names the PK as declared, in order.
pub fn match_parent(
    cat: &Catalog,
    table: TableId,
    spec: &TreeSpec,
    rule: &ReferenceRule,
) -> Option<ParentKey> {
    if spec.partial.is_some() {
        return None;
    }
    let t = &cat.schema.tables[table.raw as usize];
    let implicit = rule.parent_columns.is_empty();
    if implicit && !declared_primary(cat, table, spec) {
        return None;
    }
    let mut pairs: Vec<RefPair> = Vec::new();
    if matches!(spec.kind, TreeKind::Rowids(_)) {
        let Some(ci) = t.rowid_alias else {
            return None;
        };
        if rule.columns.len() != 1
            || (!implicit && !name_eq(&t.cols[ci as usize].name, &rule.parent_columns[0]))
        {
            return None;
        }
        pairs.push(RefPair {
            child: rule.columns[0],
            parent: Target::Rowid,
            affinity: Affinity::Integer,
            coll: Collation::Binary,
        });
    } else {
        let n = if let UniquePrefix::Terms(k) = spec.unique {
            k as u64
        } else {
            spec.order.len() as u64
        };
        if n == 0 || n != rule.columns.len() as u64 {
            return None;
        }
        for i in 0..n {
            let Field::Column(col) = spec.slots[i as usize] else {
                return None;
            };
            let c = &t.cols[col.raw as usize];
            let coll = spec.order[i as usize].coll;
            let mut j = i;
            if !implicit {
                if coll != c.coll {
                    return None;
                }
                j = 0;
                // SQLite looks up each physical term independently. A
                // repeated unique term binds the first matching name.
                while j < n && !name_eq(&rule.parent_columns[j as usize], &c.name) {
                    j += 1;
                }
                if j == n {
                    return None;
                }
            }
            pairs.push(RefPair {
                child: rule.columns[j as usize],
                parent: Target::Column(col),
                affinity: c.affinity,
                coll: c.coll,
            });
        }
    }
    Some(ParentKey {
        table,
        tree: spec.id,
        pairs,
    })
}

pub fn resolve_parent(cat: &Catalog, rule: &ReferenceRule) -> Option<ParentKey> {
    let Some(i) = cat.schema.table_index(&rule.parent_name) else {
        return None;
    };
    let table = TableId { raw: i as u32 };
    for &tree in unique_order(cat, table).iter() {
        let key = match_parent(cat, table, &cat.trees[tree.raw as usize], rule);
        if key.is_some() {
            return key;
        }
    }
    None
}

/// Local DDL errors have already failed CREATE. Only now, with every
/// table and explicit index bound, resolve the other side. Record absent
/// and incompatible parents too: a later DDL can make either valid.
pub fn reference_rules(
    cat: &Catalog,
    table: TableId,
    sql: &str,
) -> Result<Vec<ReferenceRule>, Error> {
    let mut sites = DefinitionSites {
        references: Vec::new(),
        collect: false,
        table: None,
        close: 0,
        segments: Vec::new(),
        rules: Vec::new(),
    };
    let _ = table_definition_with_key_mode(
        sql,
        &mut sites,
        cat.schema.hash_key,
        DefaultExprMode::DeferUnsupported,
    )?;
    let mut rules: Vec<ReferenceRule> = Vec::new();
    let mut entries = sites.references;
    entries.reverse();
    for site in entries {
        let mut parent_columns: Vec<Str> = Vec::new();
        for &token in site.targets.iter() {
            parent_columns.push(span_text(sql.as_bytes(), token));
        }
        let mut rule = ReferenceRule {
            owner: table,
            ordinal: rules.len() as u64 as u32,
            columns: site.columns,
            parent_name: span_text(sql.as_bytes(), site.parent),
            parent_columns,
            resolved: None,
            remove: site.remove,
            update: site.update,
            timing: site.timing,
        };
        rule.resolved = resolve_parent(cat, &rule);
        rules.push(rule);
    }
    Ok(rules)
}

pub fn charge_reference_rule(retained: &mut u64, rule: &ReferenceRule) -> Result<(), Error> {
    charge(
        retained,
        192 + rule.parent_name.len() as u64 + 64 * rule.columns.len() as u64,
    )?;
    for name in rule.parent_columns.iter() {
        charge(retained, name.len() as u64)?;
    }
    Ok(())
}

pub fn catalog_references_with_bytes(cat: &Catalog) -> Result<(Vec<ReferenceRule>, u64), Error> {
    let mut rules: Vec<ReferenceRule> = Vec::new();
    let mut retained = 0u64;
    let mut i = cat.tables.len() as u64;
    while i > 0 {
        i -= 1;
        if !cat.tables[i as usize].has_references {
            continue;
        }
        let table = TableId { raw: i as u32 };
        for rule in reference_rules(cat, table, &cat.schema.tables[i as usize].sql)? {
            charge_reference_rule(&mut retained, &rule)?;
            rules.push(rule);
        }
    }
    Ok((rules, retained))
}
