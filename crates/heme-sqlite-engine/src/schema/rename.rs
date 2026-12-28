use crate::*;

pub fn add_key_uses(
    sql: &str,
    open: u64,
    t: &Table,
    table: TableId,
    refs: &mut Vec<BoundUse>,
) -> Result<(), Error> {
    let end = find_close_paren(sql.as_bytes(), open);
    if end >= sql.len() as u64 {
        return Err(Error::Corrupt);
    }
    for &seg in split_items(sql.as_bytes(), open + 1, end).iter() {
        let key = plain_key(sql.as_bytes(), seg, false)?;
        let Some(ci) = t.col_index(&span_text(sql.as_bytes(), key.field)) else {
            return Err(Error::Corrupt);
        };
        let part: RefPart = RefPart::Column(ColumnId { raw: ci as u32 });
        refs.push(BoundUse {
            table,
            part,
            span: token_span(key.field, 0)?,
        });
    }
    Ok(())
}

pub fn index_uses(schema: &Schema, ix: &DbIndex) -> Result<Vec<BoundUse>, Error> {
    let mut refs: Vec<BoundUse> = Vec::new();
    if ix.sql.is_empty() {
        return Ok(refs);
    }
    let Some(ti) = schema.table_index(&ix.table) else {
        return Err(Error::Corrupt);
    };
    let table = TableId { raw: ti as u32 };
    let mut d = Ddl {
        b: ix.sql.as_bytes(),
        at: 0,
    };
    d.expect("CREATE")?;
    let _ = d.accept("UNIQUE");
    d.expect("INDEX")?;
    ddl_if_clause(&mut d, true)?;
    let _ = object_name(&mut d)?;
    d.expect("ON")?;
    let owner = d.take_name()?;
    refs.push(BoundUse {
        table,
        part: RefPart::Object,
        span: token_span(owner, 0)?,
    });
    add_key_uses(
        &ix.sql,
        d.peek().off,
        &schema.tables[ti as usize],
        table,
        &mut refs,
    )?;
    let Some(open) = find_open_paren(ix.sql.as_bytes(), 0) else {
        return Ok(refs);
    };
    let close = find_close_paren(ix.sql.as_bytes(), open);
    let at = lex_at(ix.sql.as_bytes(), close + 1);
    if tok_is(ix.sql.as_bytes(), at, "WHERE") {
        let first = lex_at(ix.sql.as_bytes(), tok_after(at));
        if first.kind != TK_END {
            let end = sql_extent(ix.sql.as_bytes(), first.off)?.end;
            if end > first.off {
                span_uses(
                    schema,
                    &schema.tables[ti as usize],
                    &ix.sql,
                    first.off,
                    end,
                    &mut refs,
                )?;
            }
        }
    }
    Ok(refs)
}

pub fn bind_stored_expr(q: &mut Query, t: &Table) -> Result<(), Error> {
    if !q.agg_args.is_empty() || has_win_syntax(q) || !q.subqueries.is_empty() {
        return Err(Error::Unsupported);
    }
    q.sources.push(Source {
        name: t.name.to_text(),
        alias: None,
        sql: Str::new(),
        is_main_table: true,
        join: JoinKind::First,
        on: None,
        using_cols: Vec::new(),
        tvf_kind: TvfKind::None,
        tvf_args: Vec::new(),
        tvf_lateral: false,
        tvf_need_json: false,
        tvf_need_root: false,
        base: None,
        uses: Vec::new(),
        values: Vec::new(),
        hint: IndexHint::Auto,
        in_main: false,
        is_base_table: false,
        after_with: false,
        cross: false,
    });
    bind_query(q, writable_ref(t))
}

pub fn span_uses(
    schema: &Schema,
    t: &Table,
    sql: &str,
    from: u64,
    to: u64,
    refs: &mut Vec<BoundUse>,
) -> Result<(), Error> {
    if to <= from || to > sql.len() as u64 {
        return Err(Error::Corrupt);
    }
    // Parse the original slice directly so comments, whitespace, and multibyte
    // names keep their exact byte offsets against `base = Some(from)`.
    let expr = &sql[from as usize..to as usize];
    let slots = SlotSource {
        uses: &[],
        base: Some(from),
    };
    let mut q = parse_single_expr(expr.as_bytes(), Some(slots), SyntaxUse::Track)?;
    bind_stored_expr(&mut q, t)?;
    resolve_sites(&q, schema, writable_ref(t), refs)
}

pub fn check_uses(
    schema: &Schema,
    t: &Table,
    open: u64,
    refs: &mut Vec<BoundUse>,
) -> Result<(), Error> {
    let close = find_close_paren(t.sql.as_bytes(), open);
    if close >= t.sql.len() as u64 {
        return Err(Error::Corrupt);
    }
    span_uses(schema, t, &t.sql, open, close + 1, refs)
}

pub fn table_uses(schema: &Schema, table: TableId) -> Result<Vec<BoundUse>, Error> {
    let t = &schema.tables[table.raw as usize];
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
        schema.hash_key,
        DefaultExprMode::DeferUnsupported,
    )?;
    let Some(header) = sites.table else {
        return Err(Error::Corrupt);
    };
    let mut refs: Vec<BoundUse> = vec![BoundUse {
        table,
        part: RefPart::Object,
        span: token_span(header, 0)?,
    }];
    for i in 0..t.cols.len() as u64 {
        let col = lex_at(t.sql.as_bytes(), sites.segments[i as usize].0);
        let part: RefPart = RefPart::Column(ColumnId { raw: i as u32 });
        refs.push(BoundUse {
            table,
            part,
            span: token_span(col, 0)?,
        });
    }
    for &site in sites.rules.iter() {
        let mut d = Ddl {
            b: t.sql.as_bytes(),
            at: tok_after(site.keyword),
        };
        if tok_is(t.sql.as_bytes(), site.keyword, "CHECK") {
            check_uses(schema, t, d.peek().off, &mut refs)?;
        } else if site.column.is_none() && !tok_is(t.sql.as_bytes(), site.keyword, "FOREIGN") {
            if tok_is(t.sql.as_bytes(), site.keyword, "PRIMARY") {
                d.expect("KEY")?;
            }
            add_key_uses(&t.sql, d.peek().off, t, table, &mut refs)?;
        } else if !site.column.is_none() {
            let Some(col) = site.column else {
                continue;
            };
            if !t.cols[col as usize].generated
                || !(tok_is(t.sql.as_bytes(), site.keyword, "GENERATED")
                    || tok_is(t.sql.as_bytes(), site.keyword, "AS"))
            {
                continue;
            }
            if tok_is(t.sql.as_bytes(), site.keyword, "GENERATED") {
                if d.is_word("ALWAYS") {
                    d.take();
                }
                if !d.accept("AS") {
                    continue;
                }
            }
            let open = d.peek();
            if !tok_punct(t.sql.as_bytes(), open, b'(') {
                continue;
            }
            let close = find_close_paren(t.sql.as_bytes(), open.off);
            if close >= t.sql.len() as u64
                || !tok_punct(t.sql.as_bytes(), lex_at(t.sql.as_bytes(), close), b')')
            {
                return Err(Error::Corrupt);
            }
            span_uses(schema, t, &t.sql, open.off, close + 1, &mut refs)?;
        }
    }
    for site in sites.references.iter() {
        reference_uses(schema, table, site, &mut refs)?;
    }
    Ok(refs)
}

/// Write definitions have already passed admission; the additional spans
/// are only needed by a dependency edit. View uses were bound by describe.
pub fn resolve_objects(cat: &Catalog, rows: &[SchemaLine]) -> Result<SqlObjects, Error> {
    let Some(input) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    if input.order.len() != rows.len() {
        return Err(Error::Corrupt);
    }
    if matches!(input.state, BindingState::Deferred) && !cat.schema.views.is_empty() {
        return Err(Error::Usage);
    }
    let ids = table_ids(input)?;
    let mut objects = SqlObjects {
        triggers: input.triggers.clone(),
        references: input.references.clone(),
        order: input.order.clone(),
        names: input.names.clone(),
        joins: input.joins.clone(),
        state: input.state,
        bytes: CatalogBytes {
            schema: 0,
            exprs: 0,
            refs: 0,
        },
    };
    for i in 0..rows.len() as u64 {
        let entry = input.order[i as usize];
        if entry.id != rows[i as usize].id {
            return Err(Error::Corrupt);
        }
        let refs = match entry.slot {
            ObjectSlot::Table(table) => table_uses(&cat.schema, table)?,
            ObjectSlot::Index(index) => {
                index_uses(&cat.schema, &cat.schema.indexes[index.raw as usize])?
            }
            // Trigger bodies need a pager-backed bind pass to track token spans;
            // fail closed instead of emitting a delta with stale trigger SQL.
            ObjectSlot::Trigger(_) => return Err(Error::Unsupported),
            ObjectSlot::View(_) | ObjectSlot::Virtual(_) => continue,
        };
        bind_uses(&mut objects, &ids, entry.id, &refs)?;
    }
    objects.names.sort_by(|&a, &b| {
        if a.source == b.source {
            b.span.off.cmp(&a.span.off)
        } else {
            a.source.rowid.cmp(&b.source.rowid)
        }
    });
    Ok(objects)
}

/// Fill backwards in one allocation. A replacement that ends in a quote
/// must not coalesce with an immediately following double-quoted alias.
pub fn rename_tokens(
    sql: &str,
    spans: &[StrSpan],
    old: &str,
    name: &str,
    quote: bool,
) -> Result<Str, Error> {
    let quoted = quoted_name(name);
    let mut total = 0u64;
    let mut end = sql.len() as u64;
    for &span in spans.iter() {
        let off = span.off as u64;
        let after = off + span.len as u64;
        if span.len == 0 || after > end {
            return Err(Error::Corrupt);
        }
        let tok = lex_at(sql.as_bytes(), off);
        if tok.off != off
            || tok_after(tok) != after
            || !name_eq(&span_text(sql.as_bytes(), tok), old)
        {
            return Err(Error::Corrupt);
        }
        let escape = quote || tok.kind != TK_IDENT;
        total += (end - after)
            + (if escape {
                quoted.len() as u64
            } else {
                name.len() as u64
            });
        if escape && after < sql.len() as u64 && sql.as_bytes()[after as usize] == b'"' {
            total += 1;
        }
        if total > 1_048_576 {
            return Err(Error::ResourceLimit);
        }
        end = off;
    }
    total += end;
    if total > 1_048_576 {
        return Err(Error::ResourceLimit);
    }
    let mut result = Bytes::new();
    result.resize(total as usize, 0);
    let mut dest = total;
    end = sql.len() as u64;
    for &span in spans.iter() {
        let off = span.off as u64;
        let after = off + span.len as u64;
        dest -= end - after;
        copy_bytes(&mut result, dest, sql.as_bytes(), after, end - after);
        let escape = quote || lex_at(sql.as_bytes(), off).kind != TK_IDENT;
        if escape && after < sql.len() as u64 && sql.as_bytes()[after as usize] == b'"' {
            dest -= 1;
            copy_bytes(&mut result, dest, b" ", 0, 1);
        }
        if escape {
            dest -= quoted.len() as u64;
            copy_bytes(&mut result, dest, quoted.as_bytes(), 0, quoted.len() as u64);
        } else {
            dest -= name.len() as u64;
            copy_bytes(&mut result, dest, name.as_bytes(), 0, name.len() as u64);
        }
        end = off;
    }
    if dest != end {
        return Err(Error::Corrupt);
    }
    copy_bytes(&mut result, 0, sql.as_bytes(), 0, end);
    bytes_to_str(&result).map_err(|_| Error::Corrupt)
}

/// Admission has checked the complete automatic index name against the
/// canonical DDL. Retain its ordinal (including gaps for a clustered PK).
pub fn renamed_index(index: &str, table: &str, name: &str) -> Result<Str, Error> {
    let prefix = heme_rt::text(&[&"sqlite_autoindex_", &table, &"_"]);
    if index.len() <= prefix.len() || !admit_prefix(index, &prefix) {
        return Err(Error::Corrupt);
    }
    let number = &index[prefix.len()..index.len()];
    Ok(heme_rt::text(&[&"sqlite_autoindex_", &name, &"_", &number]))
}

/// Owner and object name are independent fields of the durable record.
pub fn rename_owner(
    line: &mut SchemaLine,
    target: ObjectRef,
    table: &str,
    name: &str,
) -> Result<(), Error> {
    line.owner = name.to_text();
    if line.id == target {
        line.name = name.to_text();
    } else if line.sql.is_none() {
        line.name = renamed_index(&line.name, table, name)?;
    };
    Ok(())
}

pub fn plan_rename(
    cat: &Catalog,
    rows: &[SchemaLine],
    table: TableId,
    part: RefPart,
    name: &str,
    quote: bool,
) -> Result<SchemaDelta, Error> {
    let t = &cat.schema.tables[table.raw as usize];
    if name.is_empty() {
        return Err(Error::Unsupported);
    }
    if name.len() > 1_048_576 {
        return Err(Error::ResourceLimit);
    }
    if matches!(part, RefPart::Object) {
        if cat.schema.table_index(name).is_some()
            || cat.schema.view_index(name).is_some()
            || ss_index_of(cat, name).is_some()
        {
            return Err(Error::Sql(0));
        }
    } else if shadows_rowid(t, name) {
        return Err(Error::Sql(0));
    }
    let objects = resolve_objects(cat, rows)?;
    let ids = table_ids(&objects)?;
    let target = ids[table.raw as usize];
    let mut rule = AlterRule {
        table,
        dependencies: true,
        renamed: true,
        rejected: matches!(objects.state, BindingState::InvalidView),
        label: None,
        reference_default: false,
        non_constant_default: false,
        stored_added: false,
        rename_from: Str::new(),
        rename_to: Str::new(),
        drop_column: false,
    };
    if matches!(part, RefPart::Object) {
        rule.rename_from = t.name.to_text();
        rule.rename_to = name.to_text();
    }
    for &pair in objects.joins.iter() {
        if pair.0 == target && part == RefPart::Column(pair.1) {
            rule.rejected = true;
        }
    }
    let mut edits: Vec<LineEdit> = Vec::new();
    let mut pos = 0u64;
    let mut retained = 0u64;
    let mut spans: Vec<StrSpan> = Vec::new();
    for row in rows.iter() {
        spans.clear();
        while pos < objects.names.len() as u64 && objects.names[pos as usize].source == row.id {
            let item = objects.names[pos as usize];
            if item.target == target && item.part == part {
                spans.push(item.span);
            }
            pos += 1;
        }
        let owned = matches!(part, RefPart::Object) && name_eq(&row.owner, &t.name);
        if !owned && spans.is_empty() {
            continue;
        }
        let mut line = row.clone();
        if owned {
            rename_owner(&mut line, target, &t.name, name)?;
        }
        charge(
            &mut retained,
            128 + line.name.len() as u64 + line.owner.len() as u64,
        )?;
        if let Some(sql) = &row.sql {
            let changed = if let RefPart::Column(col) = part {
                rename_tokens(sql, &spans, &t.cols[col.raw as usize].name, name, quote)?
            } else {
                rename_tokens(sql, &spans, &t.name, name, true)?
            };
            charge(&mut retained, changed.len() as u64)?;
            line.sql = Some(changed);
        } else if !spans.is_empty() {
            return Err(Error::Corrupt);
        }
        edits.push(LineEdit::Replace(row.id, line));
    }
    if pos != objects.names.len() as u64 || edits.is_empty() {
        return Err(Error::Corrupt);
    }
    Ok(SchemaDelta {
        stamp: cat.epoch,
        edits,
        rewrite: RowRewrite::Metadata,
        alter: Some(rule),
    })
}
