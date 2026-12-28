use crate::*;

#[derive(Debug)]
pub enum AlterOp {
    RenameTable(Str),
    RenameColumn(ColumnId, Str),
    AddColumn(Str),
    DropColumn(ColumnId),
    AddCheck(Str),
    DropConstraint(Str),
    SetNotNull(ColumnId),
    DropNotNull(ColumnId),
}

/// Boundaries from the same grammar that admits a writable table. A column
/// rule includes its optional CONSTRAINT name and ON CONFLICT clause. These
/// coordinates always address the original (un-normalized) schema text.
#[derive(Clone, Copy, Debug)]
pub struct RuleSite {
    pub column: Option<u64>,
    pub name: Option<Token>,
    pub keyword: Token,
    pub start: u64,
    pub end: u64,
    pub next: u64,
    pub to: u64,
}

#[derive(Debug)]
pub struct DefinitionSites {
    pub references: Vec<ReferenceSite>,
    pub collect: bool,
    pub table: Option<Token>,
    pub close: u64,
    pub segments: Vec<(u64, u64)>,
    pub rules: Vec<RuleSite>,
}

/// A failing runtime schema guard is different from invalid statement
/// syntax. 3.55 also reports the guard's result column at prepare time,
/// even though it never delivers a row.
#[derive(Clone, Debug)]
pub struct AlterRule {
    pub table: TableId,
    pub dependencies: bool,
    pub rejected: bool,
    pub label: Option<Str>,
    pub renamed: bool,
    pub reference_default: bool,
    pub non_constant_default: bool,
    pub stored_added: bool,
    pub rename_from: Str,
    pub rename_to: Str,
    pub drop_column: bool,
}

pub fn alter_table_empty(p: &mut Pager, cat: &Catalog, table: TableId) -> Result<bool, Error> {
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    Ok(first(p, primary, &mut c)?.is_none())
}

pub fn shadows_rowid(t: &Table, name: &str) -> bool {
    !t.without_rowid && (name_eq(name, "rowid") || name_eq(name, "oid") || name_eq(name, "_rowid_"))
}

pub fn alter_column(t: &Table, d: &mut Ddl<'_>) -> Result<ColumnId, Error> {
    let token = d.take_name()?;
    let Some(i) = t.col_index(&span_text(d.b, token)) else {
        return Err(Error::NotFound);
    };
    Ok(ColumnId { raw: i as u32 })
}

/// Slices the trailing clause of an `ALTER TABLE` statement up to the last
/// non-comment token before `;` or EOF, so trailing comments cannot swallow
/// the closing `)` when spliced into `CREATE TABLE (...)`.
pub fn alter_body(d: &mut Ddl<'_>) -> Result<Str, Error> {
    let mut t = d.peek();
    let from = t.off;
    let mut last_end = from;
    loop {
        if t.kind == TK_BAD {
            return Err(Error::Sql(t.off));
        }
        if t.kind == TK_END || tok_punct(d.b, t, b';') {
            break;
        }
        last_end = tok_after(t);
        t = lex_at(d.b, last_end);
    }
    if last_end == from {
        return Err(Error::Sql(from));
    }
    d.at = t.off;
    ddl_slice(d.b, from, last_end)
}

pub fn alter_op(
    t: &Table,
    d: &mut Ddl<'_>,
    suffix: &mut Str,
    quoted: &mut bool,
) -> Result<AlterOp, Error> {
    if d.accept("ADD") {
        if d.is_word("CHECK") || d.is_word("CONSTRAINT") {
            return Ok(AlterOp::AddCheck(alter_body(d)?));
        }
        let _ = d.accept("COLUMN");
        return Ok(AlterOp::AddColumn(alter_body(d)?));
    }
    if d.accept("DROP") {
        if d.accept("CONSTRAINT") {
            let tok = d.take_name()?;
            return Ok(AlterOp::DropConstraint(span_text(d.b, tok)));
        }
        let _ = d.accept("COLUMN");
        return Ok(AlterOp::DropColumn(alter_column(t, d)?));
    }
    if d.accept("ALTER") {
        let _ = d.accept("COLUMN");
        let col = alter_column(t, d)?;
        let add = d.accept("SET");
        if !add {
            d.expect("DROP")?;
        }
        let start = d.peek().off;
        d.expect("NOT")?;
        d.expect("NULL")?;
        if !add {
            return Ok(AlterOp::DropNotNull(col));
        }
        {
            let to = d.b.len() as u64;
            ddl_conflict(d, to, ConflictMode::AbortOnly)
        }?;
        *suffix = ddl_slice(d.b, start, d.at)?;
        return Ok(AlterOp::SetNotNull(col));
    }
    if d.accept("RENAME") {
        if d.accept("TO") {
            let token = d.take_name()?;
            let name = span_text(d.b, token);
            ddl_reserved(&name, token.off)?;
            return Ok(AlterOp::RenameTable(name));
        }
        let _ = d.accept("COLUMN");
        let col = alter_column(t, d)?;
        d.expect("TO")?;
        let token = d.take_name()?;
        *quoted = token.kind != TK_IDENT;
        return Ok(AlterOp::RenameColumn(col, span_text(d.b, token)));
    }
    Err(Error::Sql(d.peek().off))
}

pub fn sql_splice(sql: &str, start: u64, end: u64, insert: &str) -> Result<Str, Error> {
    if end < start || end > sql.len() as u64 {
        return Err(Error::Corrupt);
    }
    if sql.len() as u64 - (end - start) + insert.len() as u64 > 1_048_576 {
        return Err(Error::ResourceLimit);
    }
    let mut out =
        Str::with_capacity((sql.len() as u64 - (end - start) + insert.len() as u64) as usize);
    out.push_str(&sql[..start as usize]);
    out.push_str(insert);
    out.push_str(&sql[end as usize..sql.len()]);
    Ok(out)
}

pub fn constraint_site(sql: &str, sites: &DefinitionSites, name: &str) -> Option<RuleSite> {
    for &site in sites.rules.iter() {
        if let Some(token) = site.name
            && name_eq(name, &span_text(sql.as_bytes(), token))
        {
            return Some(site);
        }
    }
    None
}

pub fn remove_rule(sql: &str, site: RuleSite) -> Result<Str, Error> {
    if site.column.is_none() {
        if site.start == 0 || sql.as_bytes()[(site.start - 1) as usize] != b',' {
            return Err(Error::Corrupt);
        }
        return sql_splice(sql, site.start - 1, site.to, "");
    }
    let gap = if site.next < site.to {
        Str::lit(" ")
    } else {
        Str::new()
    };
    sql_splice(sql, site.start, site.next, &gap)
}

pub fn null_rule(
    t: &Table,
    sites: &DefinitionSites,
    col: ColumnId,
    suffix: &str,
) -> Result<Str, Error> {
    let end = sites.segments[col.raw as usize].1;
    if end > t.sql.len() as u64 {
        return Err(Error::Corrupt);
    }
    let add_len: u64 = if !suffix.is_empty() {
        suffix.len() as u64 + 1
    } else {
        0
    };
    if add_len > 1_048_576 {
        return Err(Error::ResourceLimit);
    }
    let target = col.raw as u64;
    let mut out = Str::with_capacity((t.sql.len() as u64 + add_len) as usize);
    let mut cursor: u64 = 0;
    let mut have_span = false;
    let mut span_start: u64 = 0;
    let mut span_next: u64 = 0;
    for &site in sites.rules.iter() {
        if site.column != Some(target) || !tok_is(t.sql.as_bytes(), site.keyword, "NOT") {
            continue;
        }
        let min_start = if have_span { span_start } else { cursor };
        if site.start < min_start || site.next < site.start || site.next > end {
            return Err(Error::Corrupt);
        }
        // Adjacent column rules overlap on the separating gap (`prev.next > site.start`),
        // so merge overlapping or touching spans before copying kept slices once.
        if have_span && site.start <= span_next {
            if site.next > span_next {
                span_next = site.next;
            }
            continue;
        }
        if have_span {
            out.push_str(&t.sql[cursor as usize..span_start as usize]);
            out.push(' ');
            cursor = span_next;
        }
        have_span = true;
        span_start = site.start;
        span_next = site.next;
    }
    if have_span {
        out.push_str(&t.sql[cursor as usize..span_start as usize]);
        if span_next < end {
            out.push(' ');
        }
        cursor = span_next;
    }
    out.push_str(&t.sql[cursor as usize..end as usize]);
    if !suffix.is_empty() {
        out.push(' ');
        out.push_str(suffix);
    }
    out.push_str(&t.sql[end as usize..t.sql.len()]);
    if out.len() > 1_048_576 {
        return Err(Error::ResourceLimit);
    }
    Ok(out)
}

pub fn drop_segment(t: &Table, sites: &DefinitionSites, col: ColumnId) -> Result<Str, Error> {
    let i = col.raw as u64;
    if t.cols.len() == 1 || t.cols[i as usize].pk {
        return Err(Error::Sql(sites.segments[i as usize].0));
    }
    let mut remaining: u64 = 0;
    for j in 0..t.cols.len() as u64 {
        if j != i && !t.cols[j as usize].generated {
            remaining += 1;
        }
    }
    if remaining == 0 {
        return Err(Error::Sql(sites.segments[i as usize].0));
    }
    for &site in sites.rules.iter() {
        if site.column == Some(i) && tok_is(t.sql.as_bytes(), site.keyword, "UNIQUE") {
            return Err(Error::Sql(site.keyword.off));
        }
    }
    let (start, end) = sites.segments[i as usize];
    if i + 1 == t.cols.len() as u64 {
        return sql_splice(&t.sql, start - 1, end, "");
    }
    let next = lex_at(t.sql.as_bytes(), sites.segments[(i + 1) as usize].0);
    sql_splice(&t.sql, lex_at(t.sql.as_bytes(), start).off, next.off, "")
}

pub fn add_definition(
    t: &Table,
    sites: &DefinitionSites,
    text: &str,
    rule: &mut AlterRule,
    rewrite: &mut RowRewrite,
    hash_key: SipKey,
) -> Result<Str, Error> {
    let n = t.cols.len() as u64;
    let end = sites.segments[(n - 1) as usize].1;
    let next = sql_splice(&t.sql, end, end, &heme_rt::text(&[&", ", &text]))?;
    // A single column, not a splice of multiple definitions or a tail.
    let mut cols: Vec<ColDdl> = Vec::new();
    let mut keys: Vec<KeyDef> = Vec::new();
    let mut checks: Vec<Str> = Vec::new();
    let mut discard = DefinitionSites {
        references: Vec::new(),
        collect: false,
        table: None,
        close: 0,
        segments: Vec::new(),
        rules: Vec::new(),
    };
    ddl_column(
        text.as_bytes(),
        0,
        text.len() as u64,
        n,
        DefaultExprMode::Strict,
        ConflictMode::AbortOnly,
        &mut cols,
        &mut keys,
        &mut checks,
        &mut discard,
    )?;
    if !keys.is_empty() {
        return Err(Error::Sql(keys[0].at));
    }
    if shadows_rowid(t, &cols[0].name) || t.col_index(&cols[0].name).is_some() {
        return Err(Error::Sql(end));
    }
    let mut desc = false;
    let Some(added) = parse_column_def(text.as_bytes(), 0, text.len() as u64, &mut desc) else {
        return Err(Error::Sql(end));
    };
    rule.reference_default =
        !discard.references.is_empty() && !matches!(added.dflt, Dflt::Null | Dflt::None);
    rule.non_constant_default = dflt_is_dynamic(&added.dflt);
    rule.stored_added = added.generated && !added.generated_virtual;
    if let Dflt::Expr(expr) = &added.dflt {
        let mut q = bind_default_expr(expr)?;
        q.dup_coll_exprs = Vec::new();
        let mut retained: u64 = 0;
        ss_charge_default_expr(&q, &mut retained)?;
    }
    if cols[0].not_null && matches!(added.dflt, Dflt::Null | Dflt::None) {
        rule.label = Some(Str::lit(
            "sqlite_fail('Cannot add a NOT NULL column with default value NULL', 1)",
        ));
        *rewrite = RowRewrite::Validate(rule.table);
    }
    if table_option(t.sql.as_bytes(), "STRICT") && ddl_strict_type(&added.decl, end).is_err() {
        rule.rejected = true;
        return Ok(next);
    }
    let def = write_table_with_key_mode(&next, hash_key, DefaultExprMode::DeferUnsupported)?;
    if def.table.cols.len() as u64 != n + 1 {
        return Err(Error::Sql(end));
    }
    if !checks.is_empty() || !def.strict.is_empty() {
        *rewrite = RowRewrite::Validate(rule.table);
    }
    Ok(next)
}

pub fn add_check(
    t: &Table,
    sites: &DefinitionSites,
    text: &str,
    rule: &mut AlterRule,
    hash_key: SipKey,
) -> Result<Str, Error> {
    let mut d = Ddl {
        b: text.as_bytes(),
        at: 0,
    };
    rule.label = Some(Str::lit("sqlite_fail('constraint failed', 19)"));
    if d.accept("CONSTRAINT") {
        let tok = d.take_name()?;
        let name = span_text(text.as_bytes(), tok);
        let escaped = heme_rt::text::replace(&name, "'", "''");
        rule.label = Some(heme_rt::text(&[
            &"sqlite_fail('constraint ",
            &escaped,
            &" already exists', 1)",
        ]));
        rule.rejected = constraint_site(&t.sql, sites, &name).is_some();
    }
    d.expect("CHECK")?;
    let mut keys: Vec<KeyDef> = Vec::new();
    let mut checks: Vec<Str> = Vec::new();
    let mut discard = DefinitionSites {
        references: Vec::new(),
        collect: false,
        table: None,
        close: 0,
        segments: Vec::new(),
        rules: Vec::new(),
    };
    ddl_table_constraint(
        text.as_bytes(),
        0,
        text.len() as u64,
        &[],
        &mut keys,
        &mut checks,
        &mut discard,
    )?;
    let mut retained = 0u64;
    let _ = ss_check_exprs(t, &checks, &mut retained)?;
    let next = sql_splice(
        &t.sql,
        sites.close,
        sites.close,
        &heme_rt::text(&[&", ", &text]),
    )?;
    let _ = write_table_with_key_mode(&next, hash_key, DefaultExprMode::DeferUnsupported)?;
    Ok(next)
}

pub fn drop_constraint(
    t: &Table,
    sites: &DefinitionSites,
    name: &str,
    rule: &mut AlterRule,
) -> Result<Str, Error> {
    if let Some(site) = constraint_site(&t.sql, sites, name) {
        if tok_is(t.sql.as_bytes(), site.keyword, "CHECK")
            || tok_is(t.sql.as_bytes(), site.keyword, "NOT")
        {
            return remove_rule(&t.sql, site);
        }
        if tok_is(t.sql.as_bytes(), site.keyword, "DEFAULT")
            || tok_is(t.sql.as_bytes(), site.keyword, "COLLATE")
        {
            return sql_splice(&t.sql, site.start, site.keyword.off, " ");
        }
    }
    rule.rejected = true;
    Ok(t.sql.to_text())
}

pub fn plan_alter(cat: &Catalog, rows: &[SchemaLine], sql: &str) -> Result<SchemaDelta, Error> {
    let mut d = Ddl {
        b: sql.as_bytes(),
        at: 0,
    };
    d.expect("ALTER")?;
    d.expect("TABLE")?;
    let name = object_name(&mut d)?;
    let target = span_text(sql.as_bytes(), name);
    if is_schema_table(&target) {
        return Err(Error::Unsupported);
    }
    let Some(ti) = cat.schema.table_index(&target) else {
        return Err(Error::NotFound);
    };
    if admit_prefix(&target, "sqlite_") {
        return Err(Error::Unsupported);
    }
    let t = &cat.schema.tables[ti as usize];
    let mut suffix = Str::new();
    let mut quoted = false;
    let op = alter_op(t, &mut d, &mut suffix, &mut quoted)?;
    ddl_finish(sql.as_bytes(), d.at)?;
    let table = TableId { raw: ti as u32 };
    if let AlterOp::RenameTable(next) = &op {
        return plan_rename(cat, rows, table, RefPart::Object, next, true);
    }
    if let AlterOp::RenameColumn(col, next) = &op {
        return plan_rename(cat, rows, table, RefPart::Column(*col), next, quoted);
    }
    let mut sites = DefinitionSites {
        collect: true,
        references: Vec::new(),
        table: None,
        close: 0,
        segments: Vec::new(),
        rules: Vec::new(),
    };
    let _ = table_definition_with_key_mode(
        &t.sql,
        &mut sites,
        cat.schema.hash_key,
        DefaultExprMode::DeferUnsupported,
    )?;
    let mut rule = AlterRule {
        table,
        dependencies: false,
        rejected: false,
        label: None,
        renamed: false,
        reference_default: false,
        non_constant_default: false,
        stored_added: false,
        rename_from: Str::new(),
        rename_to: Str::new(),
        drop_column: false,
    };
    let mut rewrite: RowRewrite = RowRewrite::Metadata;
    let changed = match &op {
        AlterOp::AddColumn(text) => add_definition(
            t,
            &sites,
            text,
            &mut rule,
            &mut rewrite,
            cat.schema.hash_key,
        )?,
        AlterOp::AddCheck(text) => {
            rewrite = RowRewrite::Validate(rule.table);
            add_check(t, &sites, text, &mut rule, cat.schema.hash_key)?
        }
        AlterOp::DropConstraint(key) => drop_constraint(t, &sites, key, &mut rule)?,
        AlterOp::SetNotNull(col) => {
            rule.label = Some(Str::lit("sqlite_fail('constraint failed', 19)"));
            rewrite = RowRewrite::Validate(rule.table);
            null_rule(t, &sites, *col, &suffix)?
        }
        AlterOp::DropNotNull(col) => null_rule(t, &sites, *col, "")?,
        AlterOp::DropColumn(col) => {
            rule.drop_column = true;
            let mut mapping: Vec<ColumnId> = Vec::new();
            for i in 0..t.cols.len() as u64 {
                if i != col.raw as u64 {
                    mapping.push(ColumnId { raw: i as u32 });
                }
            }
            rule.dependencies = true;
            rewrite = RowRewrite::Rebuild(rule.table, mapping);
            drop_segment(t, &sites, *col)?
        }
        AlterOp::RenameTable(_) | AlterOp::RenameColumn(..) => return Err(Error::Corrupt),
    };
    let mut edits: Vec<LineEdit> = Vec::new();
    for row in rows.iter() {
        if !name_eq(&row.kind, "table") || !name_eq(&row.name, &t.name) {
            continue;
        }
        let mut line = row.clone();
        line.sql = Some(changed);
        edits.push(LineEdit::Replace(row.id, line));
        break;
    }
    if edits.len() != 1 {
        return Err(Error::Corrupt);
    }
    Ok(SchemaDelta {
        stamp: cat.epoch,
        edits,
        rewrite,
        alter: Some(rule),
    })
}
