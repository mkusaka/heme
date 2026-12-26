use crate::*;

/// Stored views and unused WITH bodies still require a complete parse,
/// including nested SELECTs. Only the latter can refer to bind slots.
#[derive(Clone, Copy, Debug)]
pub enum SyntaxSource<'a> {
    Stored,
    Direct(&'a [OwnedVal]),
    Prepared(&'a [SlotUse]),
}

pub fn check_read_tree(
    sql: &str,
    base: Option<u64>,
    source: SyntaxSource<'_>,
    depth: u64,
    statements: &mut u64,
) -> Result<(), Error> {
    if depth > 16 || *statements >= 128 {
        return Err(Error::ResourceLimit);
    }
    *statements += 1;
    let q = match source {
        SyntaxSource::Stored => read_syntax(
            sql.as_bytes(),
            &[],
            Some(SlotSource {
                uses: &[],
                base: None,
            }),
            SyntaxUse::StoredRead,
        )?,
        SyntaxSource::Direct(params) => parse_bound(sql, params)?,
        SyntaxSource::Prepared(uses) => {
            parse_read(sql.as_bytes(), &[], Some(SlotSource { uses, base }))?
        }
    };
    for cte in q.ctes.iter() {
        check_read_tree(&cte.sql, cte.base, source, depth + 1, statements)?;
    }
    for sub in q.subqueries.iter() {
        check_read_tree(&sub.sql, sub.base, source, depth + 1, statements)?;
    }
    for arm in q.arms.iter() {
        check_read_tree(&arm.sql, arm.base, source, depth + 1, statements)?;
    }
    for src in q.sources.iter() {
        if !src.sql.is_empty() {
            check_read_tree(&src.sql, src.base, source, depth + 1, statements)?;
        }
    }
    Ok(())
}

pub fn object_name(d: &mut Ddl<'_>) -> Result<Token, Error> {
    let q = ddl_qualified(d)?;
    if let Some(s) = q.schema
        && !name_eq(&span_text(d.b, s), "main")
    {
        return Err(Error::Unsupported);
    }
    Ok(q.name)
}

pub fn bind_view(sql: &str) -> Result<CommonTable, Error> {
    if sql.len() > 1_048_576 {
        return Err(Error::Unsupported);
    }
    let mut d = Ddl {
        b: sql.as_bytes(),
        at: 0,
    };
    d.expect("CREATE")?;
    d.expect("VIEW")?;
    ddl_if_clause(&mut d, true)?;
    let token = object_name(&mut d)?;
    let name = span_text(sql.as_bytes(), token);
    ddl_reserved(&name, token.off)?;
    let mut columns: Vec<String> = Vec::new();
    if d.punct(b'(') {
        let _ = d.take();
        loop {
            let tok = d.take_name()?;
            if columns.len() >= 2000 {
                return Err(Error::ResourceLimit);
            }
            columns.push(span_text(sql.as_bytes(), tok).into());
            if !d.punct(b',') {
                break;
            }
            let _ = d.take();
        }
        if !d.punct(b')') {
            return Err(Error::Sql(d.peek().off));
        }
        let _ = d.take();
    }
    d.expect("AS")?;
    let extent = sql_extent(sql.as_bytes(), d.at)?;
    ddl_finish(sql.as_bytes(), extent.end)?;
    let body = ddl_slice(sql.as_bytes(), d.at, extent.end)?;
    let mut statements = 0u64;
    check_read_tree(&body, None, SyntaxSource::Stored, 0, &mut statements)?;
    Ok(CommonTable {
        name: name.into(),
        columns,
        sql: body,
        definition: sql.to_string(),
        body_at: d.at as u32,
        base: None,
    })
}

pub fn plan_view(cat: &Catalog, rows: &[SchemaLine], sql: &str) -> Result<SchemaDelta, Error> {
    let mut d = Ddl {
        b: sql.as_bytes(),
        at: 0,
    };
    let create = d.accept("CREATE");
    if !create {
        d.expect("DROP")?;
    }
    d.expect("VIEW")?;
    let optional = d.is_word("IF");
    ddl_if_clause(&mut d, create)?;
    let token = object_name(&mut d)?;
    let name = span_text(sql.as_bytes(), token);
    let mut delta = SchemaDelta {
        stamp: cat.epoch,
        edits: Vec::new(),
        rewrite: RowRewrite::Metadata,
        alter: None,
    };
    let table = cat.schema.table_index(&name);
    let view = cat.schema.view_index(&name);
    if create {
        let _ = bind_view(sql)?;
        let fts = cat.schema.fts_index(&name);
        let same = if table.is_some() {
            table
        } else if view.is_some() {
            view
        } else {
            fts
        };
        if ss_index_of(cat, &name).is_some() || (!optional && same.is_some()) {
            return Err(Error::Sql(token.off));
        }
        if same.is_some() {
            return Ok(delta);
        }
        let extent = sql_extent(sql.as_bytes(), d.at)?;
        let canonical = ddl_canonical(
            "CREATE VIEW ",
            &raw_text(sql.as_bytes(), token),
            &d.b[tok_after(token) as usize..extent.end as usize],
        )?;
        delta.edits.push(LineEdit::Insert(SchemaLine {
            id: new_object(rows)?,
            kind: "view".to_string(),
            name: name.to_string(),
            owner: name.to_string(),
            root: 0,
            sql: Some(canonical),
        }));
    } else {
        ddl_finish(sql.as_bytes(), d.at)?;
        if table.is_some() || cat.schema.fts_index(&name).is_some() {
            return Err(Error::Sql(token.off));
        }
        if view.is_none() {
            if optional {
                return Ok(delta);
            }
            return Err(Error::NotFound);
        }
        for row in rows.iter() {
            if name_eq(&row.kind, "view") && name_eq(&row.name, &name) {
                delta.edits.push(LineEdit::Remove(row.id));
            }
        }
        if delta.edits.len() != 1 {
            return Err(Error::Corrupt);
        }
        for row in rows.iter() {
            if name_eq(&row.kind, "trigger") && name_eq(&row.owner, &name) {
                delta.edits.push(LineEdit::Remove(row.id));
            }
        }
    }
    Ok(delta)
}
