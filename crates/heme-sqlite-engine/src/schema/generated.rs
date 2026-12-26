use crate::*;

// Generated-column and partial-index expressions: one binder/validator shared
// by CREATE TABLE, CREATE INDEX and read-time evaluation.
pub fn schema_has_dot(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    let mut at: u64 = 0;
    while at < b.len() as u64 {
        let t = lex_at(b, at);
        if t.kind == TK_PUNCT && tok_punct(b, t, b'.') {
            // A leading-dot numeral (`.5`) is a number token, never a qualifier.
            if t.off + 1 >= b.len() as u64 || !is_digit(b[(t.off + 1) as usize]) {
                return Some(t.off);
            }
        }
        if t.kind == TK_END || t.kind == TK_BAD {
            break;
        }
        at = tok_after(t);
    }
    None
}

pub fn parse_schema_expr_with(text: &str, syntax: SyntaxUse) -> Result<Query, Error> {
    if text.is_empty() {
        return Err(Error::Sql(0));
    }
    let toks = tokenize(text.as_bytes())?;
    let mut p = Parser {
        b: text.as_bytes(),
        toks,
        params: &[],
        pos: 0,
        slots: None,
        syntax,
        depth: 0,
        parameter_uses: 0,
        seen_with: false,
    };
    let mut q = empty_query();
    let e = parse_expr(&mut p, &mut q, 0)?;
    let tail = p.peek();
    if tail.kind != TK_END {
        return Err(Error::Sql(tail.off));
    }
    if q.has_ordered_agg {
        return Err(Error::Unsupported);
    }
    q.cols.push(ProjCol {
        expr: e,
        alias: None,
        is_star: false,
        label: String::new(),
    });
    Ok(q)
}

pub fn parse_schema_expr(text: &str) -> Result<Query, Error> {
    parse_schema_expr_with(text, SyntaxUse::SchemaExpr)
}

pub fn schema_text_arg_ok(q: &Query, arg: ExprId, timestring: bool) -> bool {
    let ExprKind::Lit(v) = q.exprs[arg.raw as usize].kind else {
        return true;
    };
    if matches!(v, Val::Null) || is_num(v) {
        return true;
    }
    let buf = Buf {
        row: b"",
        lits: &q.lits,
        agg: b"",
    };
    let s = bytes_to_str(until_nul(val_bytes(v, buf))).unwrap_or_default();
    let t = s.trim();
    if timestring {
        return !name_eq(t, "now");
    }
    !(name_eq(t, "localtime") || name_eq(t, "utc") || name_eq(t, "subsec"))
}

pub fn schema_call_allowed(q: &Query, c: Call) -> bool {
    match c.func {
        Scalar::Core(f) => !matches!(
            f,
            CoreFn::Random
                | CoreFn::RandomBlob
                | CoreFn::SqliteVersion
                | CoreFn::Changes
                | CoreFn::TotalChanges
                | CoreFn::LastInsertRowid
                | CoreFn::FtsMatch
                | CoreFn::FtsCheck
        ),
        Scalar::Date(f) => {
            if matches!(
                f,
                DateFn::CurrentDate | DateFn::CurrentTime | DateFn::CurrentTimestamp
            ) {
                return false;
            }
            if c.count == 0 {
                return false;
            }
            if matches!(f, DateFn::Strftime) {
                if c.count < 2 {
                    return false;
                }
                // Format text (argument 0) may contain the word "now".
                for k in 1..c.count as u64 {
                    let arg = q.args[(c.first as u64 + k) as usize];
                    if !schema_text_arg_ok(q, arg, k == 1) {
                        return false;
                    }
                }
                return true;
            }
            for k in 0..c.count as u64 {
                let arg = q.args[(c.first as u64 + k) as usize];
                let timestring = matches!(f, DateFn::Timediff) || k == 0;
                if !schema_text_arg_ok(q, arg, timestring) {
                    return false;
                }
            }
            true
        }
        _ => true,
    }
}

/// Whether a parsed query is exactly one scalar projection over no table,
/// with no clause tails, limits, parameters or nested queries.
pub fn is_plain_schema_query(q: &Query) -> bool {
    q.cols.len() == 1
        && q.sources.is_empty()
        && q.filter.is_none()
        && q.order.is_empty()
        && q.group_by.is_empty()
        && q.having.is_none()
        && q.parameter.is_none()
        && !q.distinct
        && q.subqueries.is_empty()
        && q.agg_args.is_empty()
        && !has_win_syntax(q)
        && q.group_ord.is_empty()
        && q.limit.is_none()
        && q.offset == 0
        && q.bad_limit.is_none()
        && !q.bad_limit_zero
        && !q.has_limit
        && q.bounds.is_empty()
        && q.ctes.is_empty()
        && q.arms.is_empty()
}

/// Bind one scalar schema expression (generated column or partial index
/// predicate), rejecting subqueries, aggregates, non-deterministic functions
/// (including date/time calls with literal `'now'`, `'localtime'`, `'utc'` or
/// `'subsec'` arguments; non-literal date/time arguments are not statically
/// rejected), LIMIT/OFFSET and set-operation tails, and, for generated columns
/// only, rowid and qualified column references.
pub fn bind_schema_expr_ref(
    q: &mut Query,
    t: TableRef<'_>,
    name: &str,
    generated: bool,
) -> Result<(), Error> {
    if !is_plain_schema_query(q) {
        return Err(Error::Sql(0));
    }
    q.sources.push(Source {
        name: name.to_string(),
        alias: None,
        sql: String::new(),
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
    bind_query(q, t)?;
    for &node in q.exprs.iter() {
        match node.kind {
            ExprKind::Rowid => {
                if generated {
                    return Err(Error::Sql(0));
                }
            }
            ExprKind::Agg(_) | ExprKind::Win(_) => return Err(Error::Sql(0)),
            ExprKind::Call(c) => {
                if !schema_call_allowed(q, c) {
                    return Err(Error::Sql(0));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn bind_schema_expr(t: &Table, text: &str) -> Result<Query, Error> {
    if let Some(at) = schema_has_dot(text) {
        return Err(Error::Sql(at));
    }
    let mut q0 = parse_schema_expr(text)?;
    bind_schema_expr_ref(&mut q0, writable_ref(t), &t.name, true)?;
    Ok(q0)
}

pub fn bind_partial_expr(t: &Table, text: &str) -> Result<Query, Error> {
    let mut q0 = parse_schema_expr(text)?;
    bind_schema_expr_ref(&mut q0, writable_ref(t), &t.name, false)?;
    Ok(q0)
}

pub fn bind_generated_text(t: TableRef<'_>, text: &str) -> Result<Query, Error> {
    if let Some(at) = schema_has_dot(text) {
        return Err(Error::Sql(at));
    }
    let mut q0 = parse_schema_expr(text)?;
    bind_schema_expr_ref(&mut q0, t, "", true)?;
    Ok(q0)
}

pub fn bind_default_expr_with(text: &str, syntax: SyntaxUse) -> Result<Query, Error> {
    let mut q = match parse_schema_expr_with(text, syntax) {
        Ok(v) => v,
        Err(e) => {
            if matches!(e, Error::Usage | Error::NotFound) {
                return Err(Error::Sql(0));
            }
            return Err(e);
        }
    };
    if !is_plain_schema_query(&q) {
        return Err(Error::Sql(0));
    }
    let empty = TableRef {
        cols: &[],
        root: 0,
        rowid_alias: None,
        without_rowid: false,
        generated: None,
    };
    if let Err(e) = bind_query(&mut q, empty) {
        if matches!(e, Error::NotFound) {
            return Err(Error::Sql(0));
        }
        return Err(e);
    }
    for &node in q.exprs.iter() {
        match node.kind {
            ExprKind::Col(_)
            | ExprKind::CmpCol(_)
            | ExprKind::Rowid
            | ExprKind::Name(_)
            | ExprKind::Star
            | ExprKind::Agg(_)
            | ExprKind::Win(_)
            | ExprKind::Extension(_) => {
                return Err(Error::Sql(0));
            }
            ExprKind::Call(c) => {
                if matches!(c.func, Scalar::Core(CoreFn::FtsMatch | CoreFn::FtsCheck)) {
                    return Err(Error::Sql(0));
                }
            }
            _ => {}
        }
    }
    Ok(q)
}

/// Parse and validate a `DEFAULT (expr)` column default as a standalone scalar
/// expression with no column references, subqueries, parameters, aggregates,
/// window functions, or FTS operators. Unlike generated columns, SQLite permits
/// non-deterministic and date/time functions in `DEFAULT (expr)`.
pub fn bind_default_expr(text: &str) -> Result<Query, Error> {
    bind_default_expr_with(text, SyntaxUse::SchemaExpr)
}

/// Structurally validates a stored `DEFAULT (expr)` using `.StoredDefault`:
/// accepts arbitrary function names/arities (including quoted `"cast"(...)`)
/// and bare aggregates (as SQLite does at `CREATE TABLE`), while rejecting
/// syntax errors, column/rowid references, subqueries, bound parameters,
/// window `OVER` clauses, and aggregate `FILTER` clauses.
pub fn validate_stored_default_expr(text: &str) -> Result<(), Error> {
    let _ = bind_default_expr_with(text, SyntaxUse::StoredDefault)?;
    Ok(())
}

pub fn generated_dep(q: &Query, ci: u32) -> bool {
    for &node in q.exprs.iter() {
        match node.kind {
            ExprKind::Col(c) => {
                if c == ci {
                    return true;
                }
            }
            ExprKind::CmpCol(c) => {
                if c.col == ci {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

pub fn generated_closure(t: &Table, assigned: &[Target]) -> Vec<bool> {
    let mut changed = vec![false; t.cols.len()];
    for &target in assigned.iter() {
        if let Target::Column(c) = target {
            if (c.raw as u64) < changed.len() as u64 {
                changed[c.raw as u64 as usize] = true;
            }
        } else if matches!(target, Target::Rowid)
            && let Some(a) = t.rowid_alias
        {
            changed[a as u64 as usize] = true;
        }
    }
    // Every column passes its change on to the generated columns that read it, once.
    let mut readers: Vec<Vec<u32>> = vec![Vec::new(); t.cols.len()];
    for g in t.generated.iter() {
        for c in generated_reads(&g.query) {
            if let Some(list) = readers.get_mut(c as usize) {
                list.push(g.col);
            }
        }
    }
    let mut work: Vec<u32> = (0..changed.len() as u64)
        .filter(|&c| changed[c as usize])
        .map(|c| c as u32)
        .collect();
    while let Some(c) = work.pop() {
        for &reader in readers[c as usize].iter() {
            if (reader as u64) < changed.len() as u64 && !changed[reader as usize] {
                changed[reader as usize] = true;
                work.push(reader);
            }
        }
    }
    changed
}

/// The columns that an expression reads, in order.
pub fn generated_reads(q: &Query) -> Vec<u32> {
    let mut cols: Vec<u32> = Vec::new();
    for &node in q.exprs.iter() {
        match node.kind {
            ExprKind::Col(c) => cols.push(c),
            ExprKind::CmpCol(c) => cols.push(c.col),
            _ => {}
        }
    }
    cols.sort_unstable();
    cols.dedup();
    cols
}

pub fn generated_deps(t: &Table, gq: &Query, ci: u32) -> Vec<u32> {
    let mut deps = generated_reads(gq);
    deps.retain(|&j| j != ci && (j as u64) < t.cols.len() as u64 && t.cols[j as usize].generated);
    deps
}

/// The order in which generated columns can be computed. Blood repeats passes over all columns
/// and takes those whose dependencies are done, which is cubic for a chain written backwards.
/// This finds the pass of each column directly and gives the same order.
pub fn generated_order(t: &Table, exprs: &[GenExpr]) -> Result<Vec<u32>, Error> {
    let mut pass: Vec<u32> = vec![0; t.cols.len()];
    let mut missing: Vec<u32> = vec![0; t.cols.len()];
    let mut readers: Vec<Vec<u32>> = vec![Vec::new(); t.cols.len()];
    let mut ready: Vec<u32> = Vec::new();
    for g in exprs.iter() {
        let deps = generated_deps(t, &g.query, g.col);
        missing[g.col as usize] = deps.len() as u64 as u32;
        if deps.is_empty() {
            ready.push(g.col);
        }
        for &d in deps.iter() {
            readers[d as usize].push(g.col);
        }
    }
    let mut order: Vec<u32> = Vec::with_capacity(exprs.len());
    while let Some(c) = ready.pop() {
        order.push(c);
        for &reader in readers[c as usize].iter() {
            // A column that stands later in the table is only done in the next pass.
            let after = pass[c as usize] + u32::from(c > reader);
            let i = reader as usize;
            pass[i] = pass[i].max(after);
            missing[i] -= 1;
            if missing[i] == 0 {
                ready.push(reader);
            }
        }
    }
    if order.len() < exprs.len() {
        return Err(Error::Sql(0));
    }
    order.sort_unstable_by_key(|&c| (pass[c as usize], c));
    Ok(order)
}

pub fn compile_generated(t: &Table) -> Result<(Vec<GenExpr>, Vec<u32>), Error> {
    let mut exprs: Vec<GenExpr> = Vec::new();
    for i in 0..t.cols.len() as u64 {
        let c = &t.cols[i as usize];
        if !c.generated {
            continue;
        }
        let q = bind_schema_expr(t, &c.generated_expr)?;
        if generated_dep(&q, i as u32) {
            return Err(Error::Sql(0));
        }
        let nested = query_uses_generated(writable_ref(t), &q);
        exprs.push(GenExpr {
            col: i as u32,
            nested,
            query: q,
        });
    }
    let order = generated_order(t, &exprs)?;
    Ok((exprs, order))
}

pub fn populate_generated(t: &mut Table) -> Result<(), Error> {
    let (exprs, order) = compile_generated(t)?;
    t.generated = exprs;
    t.generated_order = order;
    Ok(())
}

/// Index of the bound generated expression for a declared column.
pub fn generated_index_table(t: &Table, ci: u32) -> Option<u64> {
    generated_index(&t.generated, ci)
}

/// The same in a list, which is in declaration order.
#[inline]
pub fn generated_index(exprs: &[GenExpr], ci: u32) -> Option<u64> {
    let i = exprs.binary_search_by_key(&ci, |g| g.col).ok()?;
    Some(i as u64)
}

pub fn generated_need(t: TableRef<'_>, ci: u32) -> u64 {
    let _ = ci;
    let mut n: u64 = 0;
    for c in t.cols.iter() {
        if c.slot >= 0 {
            let end: u64 = c.slot as u64 + 1;
            if end > n {
                n = end;
            }
        }
    }
    n
}

pub fn query_uses_generated(t: TableRef<'_>, q: &Query) -> bool {
    for &node in q.exprs.iter() {
        match node.kind {
            ExprKind::Col(ci) => {
                if (ci as u64) < t.cols.len() as u64 && t.cols[ci as usize].generated_virtual {
                    return true;
                }
            }
            ExprKind::CmpCol(x) => {
                if (x.col as u64) < t.cols.len() as u64 && t.cols[x.col as usize].generated_virtual
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Evaluate one generated column over an already materialized row view and
/// coerce the result to the column's affinity.
pub fn eval_generated(
    gq: &Query,
    row: RowView<'_>,
    aff: Affinity,
    tmp: &mut Bytes,
) -> Result<OwnedVal, Error> {
    let v = eval_expr(gq, row, gq.cols[0].expr, tmp)?;
    let owned = owned_of(v, row.buf(gq, tmp));
    Ok(coerce(owned, aff))
}

/// Evaluate every generated column of a write row in dependency order.
pub fn compute_generated_row(
    t: &Table,
    row: &mut WriteRow,
    tmp: &mut Bytes,
    sql: SqlState,
) -> Result<(), Error> {
    compute_generated_cols(t, row, tmp, sql, false)
}

/// Evaluate only VIRTUAL generated columns of a decoded row in dependency order,
/// preserving physical values read from the primary record for STORED columns.
pub fn compute_virtual_row(
    t: &Table,
    row: &mut WriteRow,
    tmp: &mut Bytes,
    sql: SqlState,
) -> Result<(), Error> {
    compute_generated_cols(t, row, tmp, sql, true)
}

pub fn compute_generated_cols(
    t: &Table,
    row: &mut WriteRow,
    tmp: &mut Bytes,
    sql: SqlState,
    virtual_only: bool,
) -> Result<(), Error> {
    if !virtual_only {
        for &ci in t.generated_order.iter() {
            row.vals[ci as u64 as usize] = OwnedVal::Null;
        }
    }
    for &ci in t.generated_order.iter() {
        if virtual_only && !t.cols[ci as u64 as usize].generated_virtual {
            continue;
        }
        let Some(gi) = generated_index_table(t, ci) else {
            return Err(Error::Corrupt);
        };
        let tuple = mu_tuple(t, row)?;
        let mut view = mu_view(writable_ref(t), &tuple, row.id, &[], sql);
        view.sql.schema = true;
        tmp.clear();
        let val = eval_generated(
            &t.generated[gi as usize].query,
            view,
            t.cols[ci as u64 as usize].affinity,
            tmp,
        )?;
        row.vals[ci as u64 as usize] = val;
    }
    Ok(())
}
