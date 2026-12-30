use crate::*;

/// A prepared VALUES list contains one operand per field. Only computed
/// fields need an expression arena; literals and slot references are flat.
/// Scripts keep no list, no matter how many rows pass through the decoder.
#[derive(Debug)]
pub struct ValueList {
    pub fields: Vec<ValueField>,
    pub expressions: Vec<Query>,
}

#[derive(Debug)]
pub enum ValueField {
    Literal(OwnedVal),
    Slot(ParamId),
    Scalar(u64),
}

pub fn slot_source(src: Option<SlotSource<'_>>, at: u64) -> Option<SlotSource<'_>> {
    if let Some(slots) = src {
        return Some(SlotSource {
            uses: slots.uses,
            base: Some(at),
        });
    }
    None
}

/// Parse one standalone SQL expression directly with `parse_expr` + `end_statement`
/// (never wrapping `"SELECT $sql"`), rejecting empty input, trailing tokens,
/// aggregates, window syntax, subqueries, and ordered-set aggregates.
pub fn parse_single_expr(
    sql: &[u8],
    slots: Option<SlotSource<'_>>,
    syntax: SyntaxUse,
) -> Result<Query, Error> {
    if sql.is_empty() {
        return Err(Error::Sql(0));
    }
    let toks = tokenize(sql)?;
    if syntax == SyntaxUse::StoredRead && toks.len() as u64 > MAX_STORED_READ_TOKENS {
        return Err(Error::ResourceLimit);
    }
    let mut p = Parser {
        b: sql,
        toks,
        params: &[],
        pos: 0,
        slots,
        syntax,
        depth: 0,
        parameter_uses: 0,
        seen_with: false,
    };
    let mut q = empty_query();
    let expr = parse_expr(&mut p, &mut q, 0)?;
    end_statement(&p)?;
    if !q.agg_args.is_empty() || has_win_syntax(&q) || !q.subqueries.is_empty() || q.has_ordered_agg
    {
        return Err(Error::Unsupported);
    }
    if p.parameter_uses != 1 {
        q.parameter = None;
    }
    q.cols.push(ProjCol {
        expr,
        alias: None,
        is_star: false,
        label: Str::new(),
    });
    q.projected = q.exprs.len() as u64;
    Ok(q)
}

pub fn tuple_scalar(sql: &[u8], uses: &[SlotUse], at: u64) -> Result<Query, Error> {
    let mut q = parse_single_expr(
        sql,
        Some(SlotSource {
            uses,
            base: Some(at),
        }),
        SyntaxUse::Direct,
    )?;
    bind_query(
        &mut q,
        TableRef {
            cols: &[],
            root: 0,
            rowid_alias: None,
            without_rowid: false,
            generated: None,
        },
    )?;
    Ok(q)
}

pub fn value_field(
    b: &[u8],
    uses: &[SlotUse],
    start: Token,
    next: &mut Token,
    list: &mut ValueList,
    retained: &mut u64,
) -> Result<(), Error> {
    charge(retained, 64)?;
    if is_param_sigil(b, start) {
        let site = slot_at(uses, start.off)?;
        *next = lex_at(b, site.end);
        if tok_punct(b, *next, b',') || tok_punct(b, *next, b')') {
            list.fields.push(ValueField::Slot(site.slot));
            return Ok(());
        }
    }
    if (start.kind == TK_STR || start.kind == TK_NUM || tok_is(b, start, "NULL"))
        && (tok_punct(b, *next, b',') || tok_punct(b, *next, b')'))
    {
        let mut empty = WriteRow {
            id: 0,
            vals: Vec::new(),
        };
        let value = insert_value(
            b,
            start,
            next,
            Target::Rowid,
            &mut empty,
            SqlState {
                rng: 0,
                changes: 0,
                total_changes: 0,
                last_insert_rowid: 0,
                now_ns: 0,
                now_set: false,
                zone_offset_s: 0,
                schema: false,
            },
        )?;
        charge(retained, binding_bytes(&value))?;
        list.fields.push(ValueField::Literal(value));
        return Ok(());
    }
    value_end(b, start, next)?;
    let q = tuple_scalar(&b[start.off as usize..next.off as usize], uses, start.off)?;
    charge(
        retained,
        1024 + ss_query_bytes(&q) + 128 * q.exprs.len() as u64,
    )?;
    list.fields
        .push(ValueField::Scalar(list.expressions.len() as u64));
    list.expressions.push(q);
    Ok(())
}

/// An open script normally decodes a VALUES list as it mutates the table.
/// A policy or trigger may retain the prefix or roll back the root on the
/// first conflict. Validate the *whole* list first on that path, including
/// cache hits with a different tail. Do not evaluate any expression yet.
pub fn validate_script_values(cat: &Catalog, plan: &InsertProgram, sql: &str) -> Result<(), Error> {
    if !matches!(plan.input, InsertSource::Values) {
        return Ok(());
    }
    let triggers = matches!(&cat.objects, Some(o) if !o.triggers.is_empty());
    if !triggers && !statement_policy(plan.policy) {
        return Ok(());
    }
    if plan.suffix_bytes > sql.len() as u64 {
        return Err(Error::Corrupt);
    }
    let stop = sql.len() as u64 - plan.suffix_bytes;
    let at = tok_after(ss_source(sql.as_bytes()));
    if at > stop {
        return Err(Error::Sql(stop));
    }
    let _ = plan_values(
        sql[..stop as usize].as_bytes(),
        at,
        plan.targets.len() as u64,
        &[],
        false,
    )?;
    Ok(())
}

pub fn plan_values(
    sql: &[u8],
    at: u64,
    width: u64,
    uses: &[SlotUse],
    retain: bool,
) -> Result<ValueList, Error> {
    let mut list = ValueList {
        fields: Vec::new(),
        expressions: Vec::new(),
    };
    let mut next = lex_at(sql, at);
    let mut retained = 0u64;
    loop {
        if !tok_punct(sql, next, b'(') || width == 0 {
            return Err(Error::Sql(next.off));
        }
        for j in 0..width {
            if j > 0 && !tok_punct(sql, next, b',') {
                return Err(Error::Sql(next.off));
            }
            let start = lex_at(sql, tok_after(next));
            next = lex_at(sql, tok_after(start));
            value_field(sql, uses, start, &mut next, &mut list, &mut retained)?;
            if !retain {
                list.fields.clear();
                list.expressions.clear();
                retained = 0;
            }
        }
        if !tok_punct(sql, next, b')') {
            return Err(Error::Sql(next.off));
        }
        next = lex_at(sql, tok_after(next));
        if next.kind == TK_END {
            break;
        }
        if !tok_punct(sql, next, b',') {
            return Err(Error::Sql(next.off));
        }
        next = lex_at(sql, tok_after(next));
    }
    Ok(list)
}

pub fn scalar_field(
    src: &Query,
    params: &[OwnedVal],
    tmp: &mut Bytes,
    sql: SqlState,
) -> Result<OwnedVal, Error> {
    let mut q = src.clone();
    resolve_operands(&mut q, params)?;
    let tab = TableRef {
        cols: &[],
        root: 0,
        rowid_alias: None,
        without_rowid: false,
        generated: None,
    };
    let row = RowView {
        table: tab,
        payload: b"",
        types: &[],
        offsets: &[],
        rowid: 0,
        values: &[],
        aggs: &[],
        sql,
        wins: None,
        missing: false,
    };
    tmp.clear();
    let v = eval_expr(&q, &row, q.cols[0].expr, tmp)?;
    let buf = Buf {
        row: b"",
        lits: &q.lits,
        agg: tmp,
    };
    Ok(owned_of(v, buf))
}

pub fn bind_tuple(
    list: &ValueList,
    params: &[OwnedVal],
    at: u64,
    width: u64,
    tmp: &mut Bytes,
    vals: &mut Vec<OwnedVal>,
    sql: SqlState,
) -> Result<(), Error> {
    if at + width > list.fields.len() as u64 || width == 0 {
        return Err(Error::Corrupt);
    }
    let mut data = 0u64;
    for i in at..(at + width) {
        match &list.fields[i as usize] {
            ValueField::Slot(id) => {
                if id.raw as u64 >= params.len() as u64 {
                    return Err(Error::Corrupt);
                }
                data += binding_bytes(&params[id.raw as usize]);
                if data > MAX_BUFFERED_RECORD {
                    return Err(Error::ResourceLimit);
                }
                vals.push(params[id.raw as usize].clone());
            }
            ValueField::Literal(value) => {
                data += binding_bytes(value);
                if data > MAX_BUFFERED_RECORD {
                    return Err(Error::ResourceLimit);
                }
                vals.push(value.clone());
            }
            ValueField::Scalar(index) => {
                if *index >= list.expressions.len() as u64 {
                    return Err(Error::Corrupt);
                }
                let value = scalar_field(&list.expressions[*index as usize], params, tmp, sql)?;
                data += binding_bytes(&value);
                if data > MAX_BUFFERED_RECORD {
                    return Err(Error::ResourceLimit);
                }
                vals.push(value);
            }
        }
    }
    Ok(())
}

/// Name binding and dependency analysis are stable for the layout. Only
/// now can a comparison be folded to a typed seek (or stay a predicate).
pub fn specialize_write(q: &mut Query, t: &Table, values: &[OwnedVal]) -> Result<(), Error> {
    if q.operands.is_empty() {
        return Ok(());
    }
    resolve_operands(q, values)?;
    for i in 0..q.exprs.len() as u64 {
        if let ExprKind::Bin(bn) = q.exprs[i as usize].kind
            && let Some(cmp) = fold_comparison(q, writable_ref(t), bn)
        {
            q.exprs[i as usize].kind = cmp;
        }
    }
    Ok(())
}

pub fn bound_returning(
    template: &Option<Query>,
    t: &Table,
    values: &[OwnedVal],
) -> Result<Option<Query>, Error> {
    let Some(src) = template else {
        return Ok(None);
    };
    let mut q = src.clone();
    specialize_write(&mut q, t, values)?;
    Ok(Some(q))
}

pub fn returning_columns(returning: &Option<Query>, t: &Table) -> Vec<ColSpec> {
    let mut rel = relation();
    if let Some(q) = returning {
        describe(q, writable_ref(t), &mut rel);
    }
    rel.cols
}

pub fn prepare_change(
    p: &mut Pager,
    cat: &Catalog,
    sql: &[u8],
    first: Token,
    ret: InsertTail,
    params: &SlotPlan,
    views: &[ViewSource],
    columns: &mut Vec<ColSpec>,
    fragments: &mut Vec<ReadFragment>,
) -> Result<Program, Error> {
    let slots = SlotSource {
        uses: &params.uses,
        base: Some(0),
    };
    let mut prog = if tok_is(sql, first, "UPDATE") || tok_is(sql, first, "DELETE") {
        compile_change(sql, cat, tok_is(sql, first, "UPDATE"), Some(slots), views)?
    } else {
        compile_insert(sql, cat, Some(ret), Some(slots), views)?
    };
    attach_deferred_flags(p, cat, views, &mut prog)?;
    prog.parameter_count = params.count;
    *columns = match &prog.body {
        ProgramBody::Update(m) | ProgramBody::Delete(m) => {
            if m.returning.is_some() {
                returning_columns(&m.returning, target_meta(cat, views, m.target)?)
            } else {
                Vec::new()
            }
        }
        ProgramBody::Insert(i) => {
            if let InsertSource::Select(src) = &i.input {
                let input = describe_read(p, &cat.schema, src, slots.uses, fragments)?;
                if input.len() != i.targets.len() {
                    return Err(Error::Usage);
                }
            }
            if i.returning.is_some() {
                returning_columns(&i.returning, target_meta(cat, views, i.target)?)
            } else {
                Vec::new()
            }
        }
        ProgramBody::Select(_) => return Err(Error::Corrupt),
    };
    Ok(prog)
}
