use crate::*;

/// A trigger owns a separate schema name. Its owner, on the other hand,
/// must be an existing object in the table/view namespace. As for views,
/// validate the whole stored grammar now, not the body's dependencies.
#[derive(Clone, Debug)]
pub struct TriggerRule {
    pub line: ObjectRef,
    pub target: ObjectRef,
    pub verb: RowVerb,
    pub timing: FireAt,
    pub update_of: Vec<Str>,
    pub guard: Str,
    pub body: Vec<Str>,
    pub name: Str,
    pub owner: Str,
    pub definition: Str,
}

/// A semicolon inside BEGIN ends a command. Only a command boundary
/// followed by the unquoted END token can terminate a trigger. In
/// particular, CASE ... END and quoted or commented '; END' cannot.
pub fn trigger_end(sql: &[u8], head: Token, out: &mut TokenSink) -> Result<u64, Error> {
    let mut token = head;
    let mut boundary = false;
    let mut closing = false;
    loop {
        if token.kind == TK_BAD {
            return Err(Error::Sql(token.off));
        }
        if token.kind == TK_END || (closing && tok_punct(sql, token, b';')) {
            return Ok(token.off);
        }
        out.push(token);
        closing = boundary && tok_is(sql, token, "END");
        boundary = tok_punct(sql, token, b';');
        token = lex_at(sql, tok_after(token));
    }
}

pub fn trigger_target(cat: &Catalog, owner: &str, timing: FireAt) -> Result<ObjectRef, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    if let Some(i) = cat.schema.view_index(owner) {
        if timing != FireAt::Instead {
            return Err(Error::Sql(0));
        }
        return view_object(cat, i);
    }
    if is_schema_table(owner) {
        return Err(Error::Sql(0));
    }
    if fts_is_shadow(&cat.schema, owner) {
        return Err(Error::Unsupported);
    }
    let Some(t) = cat.schema.table_index(owner) else {
        return Err(Error::NotFound);
    };
    if admit_prefix(owner, "sqlite_") {
        return Err(Error::Sql(0));
    }
    if timing == FireAt::Instead {
        return Err(Error::Sql(0));
    }
    for &entry in objects.order.iter() {
        if let ObjectSlot::Table(table) = entry.slot
            && table.raw as u64 == t
        {
            return Ok(entry.id);
        }
    }
    Err(Error::Corrupt)
}

pub fn trigger_tokens(sql: &[u8]) -> Result<Vec<Token>, Error> {
    let toks = tokenize(sql)?;
    if toks.len() > 960 {
        return Err(Error::ResourceLimit);
    }
    Ok(toks)
}

pub fn trigger_when_end(sql: &[u8], start: u64) -> Result<u64, Error> {
    let mut at = start;
    let mut paren: u64 = 0;
    let mut case_depth: u64 = 0;
    let mut after_dot = false;
    loop {
        let t = lex_at(sql, at);
        if t.kind == TK_BAD {
            return Err(Error::Sql(t.off));
        }
        if t.kind == TK_END {
            return Ok(t.off);
        }
        if tok_punct(sql, t, b'(') {
            paren += 1;
        } else if tok_punct(sql, t, b')') && paren > 0 {
            paren -= 1;
        } else if !after_dot && tok_is(sql, t, "CASE") {
            case_depth += 1;
        } else if !after_dot && tok_is(sql, t, "END") && case_depth > 0 {
            case_depth -= 1;
        } else if paren == 0
            && case_depth == 0
            && !after_dot
            && (tok_is(sql, t, "BEGIN") || tok_punct(sql, t, b';'))
        {
            return Ok(t.off);
        }
        after_dot = tok_punct(sql, t, b'.');
        at = tok_after(t);
    }
}

pub fn trigger_header(sql: &str, id: ObjectRef, target: ObjectRef) -> Result<TriggerRule, Error> {
    let mut d = Ddl {
        b: sql.as_bytes(),
        at: 0,
    };
    d.expect("CREATE")?;
    d.expect("TRIGGER")?;
    ddl_if_clause(&mut d, true)?;
    let token = object_name(&mut d)?;
    let name = span_text(sql.as_bytes(), token);
    ddl_reserved(&name, token.off)?;
    let timing = if d.accept("AFTER") {
        FireAt::After
    } else if d.accept("INSTEAD") {
        d.expect("OF")?;
        FireAt::Instead
    } else {
        let _ = d.accept("BEFORE");
        FireAt::Before
    };
    let mut update_of: Vec<Str> = Vec::new();
    let verb = if d.accept("INSERT") {
        RowVerb::Insert
    } else if d.accept("DELETE") {
        RowVerb::Delete
    } else {
        d.expect("UPDATE")?;
        if d.accept("OF") {
            loop {
                if update_of.len() >= 2000 {
                    return Err(Error::ResourceLimit);
                }
                update_of.push(span_text(sql.as_bytes(), d.take_name()?));
                if !d.punct(b',') {
                    break;
                }
                let _ = d.take();
            }
        }
        RowVerb::Update
    };
    d.expect("ON")?;
    let owner = span_text(sql.as_bytes(), object_name(&mut d)?);
    if d.accept("FOR") {
        d.expect("EACH")?;
        d.expect("ROW")?;
    }
    let mut guard = Str::new();
    if d.accept("WHEN") {
        let start = d.peek().off;
        let end = trigger_when_end(sql.as_bytes(), start)?;
        let tail = &sql[start as usize..end as usize];
        let mut p = Parser {
            b: tail.as_bytes(),
            toks: trigger_tokens(tail.as_bytes())?,
            params: &[],
            pos: 0,
            syntax: SyntaxUse::StoredRead,
            slots: Some(SlotSource {
                uses: &[],
                base: None,
            }),
            depth: 0,
            parameter_uses: 0,
            seen_with: false,
        };
        let mut q = empty_query();
        let _ = parse_expr(&mut p, &mut q, 0)?;
        if !q.subqueries.is_empty() {
            trigger_check_subqueries(&q.subqueries, 0)?;
        }
        d.at = start + p.peek().off;
        guard = ddl_slice(sql.as_bytes(), start, d.at)?;
    }
    d.expect("BEGIN")?;
    let mut body: Vec<Str> = Vec::new();
    loop {
        if body.len() >= 128 {
            return Err(Error::ResourceLimit);
        }
        let start = d.peek().off;
        if !is_dml(sql.as_bytes(), d.peek()) && !d.is_word("SELECT") {
            return Err(Error::Sql(start));
        }
        let extent = sql_extent(sql.as_bytes(), start)?;
        if extent.end == sql.len() as u64 || extent.returning.is_some() {
            return Err(Error::Sql(extent.end));
        }
        let command = ddl_slice(sql.as_bytes(), start, extent.end)?;
        check_trigger_command(&command)?;
        body.push(command);
        d.at = extent.end + 1;
        if d.accept("END") {
            break;
        }
    }
    ddl_finish(sql.as_bytes(), d.at)?;
    let definition = ddl_canonical(
        "CREATE TRIGGER ",
        &raw_text(sql.as_bytes(), token),
        &d.b[tok_after(token) as usize..d.at as usize],
    )?;
    Ok(TriggerRule {
        line: id,
        target,
        verb,
        timing,
        update_of,
        guard,
        body,
        name,
        owner,
        definition,
    })
}

pub fn parse_trigger(cat: &Catalog, rows: &[SchemaLine], sql: &str) -> Result<TriggerRule, Error> {
    let id = new_object(rows)?;
    let mut rule = trigger_header(sql, id, id)?;
    rule.target = trigger_target(cat, &rule.owner, rule.timing)?;
    Ok(rule)
}

pub fn plan_trigger(cat: &Catalog, rows: &[SchemaLine], sql: &str) -> Result<SchemaDelta, Error> {
    let mut d = Ddl {
        b: sql.as_bytes(),
        at: 0,
    };
    let create = d.accept("CREATE");
    if !create {
        d.expect("DROP")?;
    }
    d.expect("TRIGGER")?;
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
    let mut found: Option<ObjectRef> = None;
    for row in rows.iter() {
        if name_eq(&row.kind, "trigger") && name_eq(&row.name, &name) {
            found = Some(row.id);
            break;
        }
    }
    if create {
        let rule = parse_trigger(cat, rows, sql)?;
        if found.is_some() {
            if optional {
                return Ok(delta);
            }
            return Err(Error::Sql(token.off));
        }
        delta.edits.push(LineEdit::Insert(SchemaLine {
            id: rule.line,
            kind: Str::lit("trigger"),
            name: rule.name,
            owner: rule.owner,
            root: 0,
            sql: Some(rule.definition),
        }));
    } else {
        ddl_finish(sql.as_bytes(), d.at)?;
        if let Some(id) = found {
            delta.edits.push(LineEdit::Remove(id));
        } else if !optional {
            return Err(Error::NotFound);
        }
    }
    Ok(delta)
}

pub fn catalog_triggers(cat: &Catalog, rows: &[Vec<OwnedVal>]) -> Result<Vec<TriggerRule>, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let mut rules: Vec<TriggerRule> = Vec::new();
    let mut retained = 0u64;
    for i in 0..objects.order.len() as u64 {
        let entry = objects.order[i as usize];
        if !matches!(entry.slot, ObjectSlot::Trigger(_)) {
            continue;
        }
        if !matches!(rows[i as usize][3], OwnedVal::Int(0)) {
            return Err(Error::Corrupt);
        }
        let sql = text_field(&rows[i as usize], 4)?;
        if sql.len() > 1_048_576 {
            return Err(Error::ResourceLimit);
        }
        let mut rule = trigger_header(&sql, entry.id, entry.id).map_err(|e| catalog_error(e))?;
        if !name_eq(&rule.name, &text_field(&rows[i as usize], 1)?)
            || !name_eq(&rule.owner, &text_field(&rows[i as usize], 2)?)
        {
            return Err(Error::Corrupt);
        }
        for prior in rules.iter() {
            if name_eq(&rule.name, &prior.name) {
                return Err(Error::Corrupt);
            }
        }
        rule.target = match trigger_target(cat, &rule.owner, rule.timing) {
            Ok(v) => v,
            Err(e) => {
                if matches!(e, Error::NotFound) {
                    return Err(Error::Corrupt);
                }
                return Err(catalog_error(e));
            }
        };
        charge(
            &mut retained,
            512 + sql.len() as u64 * 3
                + (rule.update_of.len() as u64 + rule.body.len() as u64) * 48,
        )?;
        rule.definition = sql;
        rules.push(rule);
    }
    Ok(rules)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerVerb {
    Select,
    Insert,
    Update,
    Delete,
    Raise,
}

#[derive(Clone, Copy, Debug)]
pub enum RaiseKind {
    Ignore,
    Fail,
    Abort,
    Rollback,
}

#[derive(Clone, Copy, Debug)]
pub struct RaiseGuard {
    pub condition: ExprId,
    pub otherwise: Option<ExprId>,
}

#[derive(Clone, Copy, Debug)]
pub struct RaiseSpec {
    pub kind: RaiseKind,
    pub message: Option<ExprId>,
    pub guard: Option<RaiseGuard>,
}

#[derive(Debug)]
pub struct TriggerSyntax {
    pub verb: TriggerVerb,
    pub table: Str,
    pub fields: Vec<Str>,
    pub mode: Option<ConflictPolicy>,
    pub arena: Query,
    pub action: Option<RaiseSpec>,
}

pub fn raise_syntax(p: &mut Parser<'_>) -> Result<TriggerSyntax, Error> {
    let mut q = empty_query();
    p.expect("SELECT")?;
    let mut predicate_id: Option<ExprId> = None;
    if p.consume("CASE") {
        p.expect("WHEN")?;
        predicate_id = Some(parse_expr(p, &mut q, 0)?);
        p.expect("THEN")?;
    }
    p.expect("RAISE")?;
    p.expect_punct(b'(')?;
    let mut message: Option<ExprId> = None;
    let kind = if p.consume("IGNORE") {
        RaiseKind::Ignore
    } else {
        let effect = if p.consume("FAIL") {
            RaiseKind::Fail
        } else if p.consume("ROLLBACK") {
            RaiseKind::Rollback
        } else {
            p.expect("ABORT")?;
            RaiseKind::Abort
        };
        p.expect_punct(b',')?;
        message = Some(parse_expr(p, &mut q, 0)?);
        effect
    };
    p.expect_punct(b')')?;
    let guard = if let Some(condition) = predicate_id {
        let mut otherwise: Option<ExprId> = None;
        if p.consume("ELSE") {
            otherwise = Some(parse_expr(p, &mut q, 0)?);
        }
        p.expect("END")?;
        Some(RaiseGuard {
            condition,
            otherwise,
        })
    } else {
        None
    };
    if p.consume("FROM") {
        // The first result invokes RAISE. Project its message (or a dummy
        // value for IGNORE) so the read engine binds and filters local rows.
        if guard.is_some() {
            return Err(Error::Unsupported);
        }
        let expr = if let Some(e) = message {
            e
        } else {
            push_node(&mut q, ExprKind::Lit(Val::Int(1)))
        };
        q.cols.push(ProjCol {
            expr,
            alias: None,
            is_star: false,
            label: Str::new(),
        });
        q.projected = q.exprs.len() as u64;
        parse_sources(p, &mut q)?;
        for src in q.sources.iter() {
            if !src.sql.is_empty() {
                return Err(Error::Unsupported);
            }
        }
        clamp_single_row(&mut q);
    }
    if p.consume("WHERE") {
        q.filter = Some(parse_expr(p, &mut q, 0)?);
    }
    end_statement(p)?;
    if !q.agg_args.is_empty() || has_win_syntax(&q) {
        return Err(Error::Unsupported);
    }
    if !q.subqueries.is_empty() {
        if !q.sources.is_empty() {
            return Err(Error::Unsupported);
        }
        trigger_check_subqueries(&q.subqueries, 0)?;
    }
    let action = RaiseSpec {
        kind,
        message,
        guard,
    };
    Ok(TriggerSyntax {
        verb: TriggerVerb::Raise,
        arena: q,
        action: Some(action),
        table: Str::new(),
        fields: Vec::new(),
        mode: None,
    })
}

/// Trigger DML has its own, narrower grammar (in particular no schema on
/// the target, DEFAULT VALUES, ORDER/LIMIT, WITH or RETURNING). SELECT and
/// expression parsing use the ordinary parser in syntax and binding passes.
pub fn trigger_syntax(sql: &str, syntax: SyntaxUse) -> Result<TriggerSyntax, Error> {
    let mut p = Parser {
        b: sql.as_bytes(),
        toks: trigger_tokens(sql.as_bytes())?,
        params: &[],
        pos: 0,
        syntax,
        slots: Some(SlotSource {
            uses: &[],
            base: None,
        }),
        depth: 0,
        parameter_uses: 0,
        seen_with: false,
    };
    let select = p.word("SELECT");
    if select {
        for i in 0..p.toks.len() as u64 {
            if tok_is(sql.as_bytes(), p.toks[i as usize], "RAISE") {
                return raise_syntax(&mut p);
            }
        }
    }
    let replace = p.consume("REPLACE");
    let verb = if select {
        TriggerVerb::Select
    } else if replace || p.consume("INSERT") {
        TriggerVerb::Insert
    } else if p.consume("UPDATE") {
        TriggerVerb::Update
    } else {
        p.expect("DELETE")?;
        p.expect("FROM")?;
        TriggerVerb::Delete
    };
    let mode = if replace {
        Some(ConflictPolicy::Replace)
    } else if verb == TriggerVerb::Insert || verb == TriggerVerb::Update {
        conflict_policy(&mut p)?
    } else {
        None
    };
    if verb == TriggerVerb::Insert {
        p.expect("INTO")?;
    }
    let table = if select { Str::new() } else { p.ident()? };
    if p.punct(b'.') {
        return Err(Error::Sql(p.peek().off));
    }
    let mut fields: Vec<Str> = Vec::new();
    let mut q = empty_query();
    if verb == TriggerVerb::Insert || select {
        if !select && p.punct(b'(') {
            fields = ident_list(&mut p)?;
        }
        if !p.word("SELECT") && !p.word("VALUES") {
            return Err(Error::Sql(p.peek().off));
        }
        let at = p.peek().off;
        let sb = sql.as_bytes();
        q = read_syntax(
            &sb[at as usize..sb.len()],
            &[],
            Some(SlotSource {
                uses: &[],
                base: None,
            }),
            syntax,
        )?;
        if !q.arms.is_empty() || !q.ctes.is_empty() {
            return Err(Error::Unsupported);
        }
        for src in q.sources.iter() {
            if !src.sql.is_empty() {
                return Err(Error::Unsupported);
            }
        }
    } else {
        if verb == TriggerVerb::Update {
            p.expect("SET")?;
            loop {
                let cols = if p.punct(b'(') {
                    ident_list(&mut p)?
                } else {
                    vec![p.ident()?]
                };
                p.expect_punct(b'=')?;
                let exprs = parse_assign_rhs(&mut p, &mut q, cols.len())?;
                for (column, expr) in cols.into_iter().zip(exprs) {
                    fields.push(column);
                    q.cols.push(ProjCol {
                        expr,
                        alias: None,
                        is_star: false,
                        label: Str::new(),
                    });
                }
                if !p.punct(b',') {
                    break;
                }
                p.pos += 1;
            }
        }
        q.projected = q.exprs.len() as u64;
        if p.consume("WHERE") {
            q.filter = Some(parse_expr(&mut p, &mut q, 0)?);
        }
        end_statement(&p)?;
    }
    if !q.subqueries.is_empty() {
        if verb != TriggerVerb::Delete {
            return Err(Error::Unsupported);
        }
        trigger_check_subqueries(&q.subqueries, 0)?;
    }
    Ok(TriggerSyntax {
        verb,
        table: table.to_text(),
        fields,
        mode,
        arena: q,
        action: None,
    })
}

pub fn check_trigger_command(sql: &str) -> Result<(), Error> {
    let _ = trigger_syntax(sql, SyntaxUse::StoredRead)?;
    Ok(())
}
