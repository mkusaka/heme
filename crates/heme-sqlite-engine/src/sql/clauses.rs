use crate::*;

pub fn finish_subquery_row_cmp(
    p: &mut Parser<'_>,
    q: &mut Query,
    info: ParenSubInfo,
    op: u8,
    rp: u64,
) -> Result<Option<ExprId>, Error> {
    let op_prec = cmp_op_prec(op);
    if paren_row_unwrap(p.b, &p.toks, rp).is_some() {
        if let Some(rclose) = find_matching_rparen(p.b, &p.toks, rp)
            && rclose + 1 < p.toks.len() as u64
        {
            let next = p.toks[(rclose + 1) as usize];
            let nop = punct_op(p.b, next);
            if nop >= CMP_LT && nop <= CMP_GE && unprec(nop) > op_prec {
                if info.multi == SUB_MULTI {
                    return Err(Error::Sql(next.off));
                }
                return Ok(None);
            }
        }
        let raw = parse_raw_sub(p, info.extra)?;
        p.pos = rp;
        let rhs = parse_row_tuple(p, q)?;
        reject_tighter_rhs(p, op_prec)?;
        let w = rhs.len() as u64 as u32;
        let fp = rhs[0];
        let first = q.args.len() as u64 as u32;
        heme_rt::append_move(&mut q.args, rhs);
        return Ok(Some(push_row_sub(
            q,
            raw,
            fp,
            RowSubSpec {
                first,
                count: w,
                op,
                swapped: true,
                negated: false,
                pair: 0,
                arms: 0,
            },
        )));
    }
    let rinfo = paren_subquery_info(p.b, &p.toks, rp);
    if rinfo.multi != SUB_NONE {
        let definite = info.multi == SUB_MULTI || rinfo.multi == SUB_MULTI;
        // Keep SUB_STAR_WHERE on the scalar path so correlated 1-column
        // `SELECT * FROM c WHERE c.k = p.k` continues to decorrelate.
        let star_pair = info.multi == SUB_STAR && rinfo.multi == SUB_STAR;
        if definite || star_pair {
            if rinfo.after < p.toks.len() as u64
                && token_tighter_than(p.b, p.toks[rinfo.after as usize], op_prec)
            {
                let next = p.toks[rinfo.after as usize];
                let nop = punct_op(p.b, next);
                if info.multi != SUB_MULTI
                    && nop >= CMP_LT
                    && nop <= CMP_GE
                    && unprec(nop) > op_prec
                {
                    return Ok(None);
                }
                if definite {
                    return Err(Error::Sql(next.off));
                }
                return Ok(None);
            }
            let lraw = parse_raw_sub(p, info.extra)?;
            p.pos = rp;
            let rraw = parse_raw_sub(p, rinfo.extra)?;
            let d1 = push_node(q, ExprKind::Lit(Val::Null));
            let ltarget = push_row_sub(
                q,
                lraw,
                d1,
                RowSubSpec {
                    pair: 1,
                    first: 0,
                    count: 0,
                    op: 0,
                    negated: false,
                    swapped: false,
                    arms: 0,
                },
            );
            let d2 = push_node(q, ExprKind::Lit(Val::Null));
            return Ok(Some(push_row_sub(
                q,
                rraw,
                d2,
                RowSubSpec {
                    first: ltarget.raw,
                    op,
                    pair: 2,
                    count: 0,
                    negated: false,
                    swapped: false,
                    arms: 0,
                },
            )));
        }
    }
    Ok(None)
}

pub fn parse_row_case_arms(
    p: &mut Parser<'_>,
    q: &mut Query,
    want_w: u32,
    packed: &mut Vec<ExprId>,
) -> Result<(u32, u32), Error> {
    if !p.word("WHEN") {
        return Err(Error::Sql(p.peek().off));
    }
    let mut w = want_w;
    let mut arms: u32 = 0;
    while p.consume("WHEN") {
        let wat = p.peek().off;
        if paren_row_unwrap(p.b, &p.toks, p.pos).is_none() {
            if paren_subquery_info(p.b, &p.toks, p.pos).multi >= SUB_STAR_WHERE {
                return Err(Error::Unsupported);
            }
            return Err(Error::Sql(wat));
        }
        let wt = parse_row_tuple(p, q)?;
        if w == 0 {
            w = wt.len() as u64 as u32;
        } else if wt.len() as u64 != w as u64 {
            return Err(Error::Sql(wat));
        }
        heme_rt::append_move(packed, wt);
        p.expect("THEN")?;
        packed.push(parse_expr(p, q, 0)?);
        arms += 1;
    }
    if p.consume("ELSE") {
        packed.push(parse_expr(p, q, 0)?);
    } else {
        packed.push(push_node(q, ExprKind::Lit(Val::Null)));
    }
    p.expect("END")?;
    Ok((w, arms))
}

pub fn parse_expr(p: &mut Parser<'_>, q: &mut Query, min_prec: u8) -> Result<ExprId, Error> {
    if p.depth >= MAX_EXPR_DEPTH {
        return Err(Error::Unsupported);
    }
    p.depth += 1;
    let mut lhs = if p.punct(b'(') && paren_row_unwrap(p.b, &p.toks, p.pos).is_some() {
        {
            let at = p.peek().off;
            parse_row_expr(p, q, min_prec, at)
        }?
    } else if p.punct(b'(') {
        match try_parse_subquery_row_expr(p, q, min_prec)? {
            Some(e) => e,
            None => parse_primary(p, q)?,
        }
    } else {
        parse_primary(p, q)?
    };
    loop {
        let t = p.peek();
        if t.kind == TK_END {
            break;
        }
        if min_prec <= 10 && p.consume("COLLATE") {
            let coll = collation(&type_word(p)?);
            if matches!(coll, Collation::Unknown)
                && !matches!(p.syntax, SyntaxUse::StoredRead | SyntaxUse::StoredDefault)
            {
                return Err(Error::Unsupported);
            }
            if q.exprs[lhs.raw as usize].collate.is_some() {
                q.dup_coll_exprs.push(lhs.raw);
            }
            q.exprs[lhs.raw as usize].collate = Some(coll);
            continue;
        }
        if min_prec <= 4
            && (p.word("ISNULL") || p.word("NOTNULL") || (p.word("NOT") && p.word_at(1, "NULL")))
        {
            let negated: bool = !p.word("ISNULL");
            if p.word("NOT") {
                p.pos += 1;
            }
            p.pos += 1;
            lhs = push_node(
                q,
                ExprKind::IsNull(BoolArg {
                    operand: lhs,
                    negated,
                }),
            );
            continue;
        }
        if min_prec <= 4 && p.consume("IS") {
            let mut negated = p.consume("NOT");
            if p.consume("DISTINCT") {
                p.expect("FROM")?;
                negated = !negated;
            }
            // Parse RHS at precedence 5 so `NULL IS NULL < 1` binds as `NULL IS (NULL < 1)`.
            // Fold only a literal (optionally parenthesized) `NULL` token; subquery placeholders also start as `Lit(.Null)`.
            let rhs_pos = p.pos;
            let rhs = parse_expr(p, q, 5)?;
            let mut rlo = rhs_pos;
            let mut rhi = p.pos;
            let rtoks = &p.toks;
            while rlo + 1 < rhi
                && tok_punct(p.b, rtoks[rlo as usize], b'(')
                && tok_punct(p.b, rtoks[(rhi - 1) as usize], b')')
            {
                rlo += 1;
                rhi -= 1;
            }
            if rlo + 1 == rhi && tok_is(p.b, rtoks[rlo as usize], "NULL") {
                lhs = push_node(
                    q,
                    ExprKind::IsNull(BoolArg {
                        operand: lhs,
                        negated,
                    }),
                );
            } else {
                let op: u8 = if negated { CMP_IS_NOT } else { CMP_IS };
                lhs = push_node(q, ExprKind::Bin(ExprBin { op, lhs, rhs }));
            }
            continue;
        }
        if min_prec <= 4 {
            let negated = p.word("NOT")
                && (p.word_at(1, "IN")
                    || p.word_at(1, "LIKE")
                    || p.word_at(1, "BETWEEN")
                    || p.word_at(1, "GLOB")
                    || p.word_at(1, "MATCH")
                    || p.word_at(1, "REGEXP"));
            if negated {
                p.pos += 1;
            }
            if matches!(p.syntax, SyntaxUse::StoredRead | SyntaxUse::StoredDefault)
                && (p.consume("GLOB") || p.consume("REGEXP") || p.consume("MATCH"))
            {
                let _ = parse_expr(p, q, 5)?;
                if p.consume("ESCAPE") {
                    let _ = parse_expr(p, q, 5)?;
                }
                lhs = push_node(q, ExprKind::Lit(Val::Null));
                continue;
            }
            if p.word("REGEXP") {
                return Err(Error::Unsupported);
            }
            if p.word("GLOB") {
                let at = p.take().off;
                let pattern = parse_expr(p, q, 5)?;
                if p.word("ESCAPE") {
                    return Err(Error::Sql(at));
                }
                lhs = scalar_call(q, Scalar::Core(CoreFn::Glob), vec![pattern, lhs]);
                if negated {
                    lhs = push_node(q, ExprKind::Not(lhs));
                }
                continue;
            }
            if p.consume("MATCH") {
                if negated || matches!(p.syntax, SyntaxUse::SchemaExpr) {
                    return Err(Error::Unsupported);
                }
                let rhs = parse_expr(p, q, 5)?;
                let first = q.args.len() as u64 as u32;
                q.args.push(lhs);
                q.args.push(rhs);
                lhs = push_node(
                    q,
                    ExprKind::Call(Call {
                        func: Scalar::Core(CoreFn::FtsMatch),
                        first,
                        count: 2,
                    }),
                );
                continue;
            }
            if p.consume("IN") {
                lhs = parse_in(p, q, lhs, negated)?;
                continue;
            }
            if p.consume("BETWEEN") {
                let lo = parse_expr(p, q, 4)?;
                p.expect("AND")?;
                let hi = parse_expr(p, q, 5)?;
                lhs = push_node(
                    q,
                    ExprKind::Between(BetweenArg {
                        operand: lhs,
                        lo,
                        hi,
                        negated,
                    }),
                );
                continue;
            }
            if p.consume("LIKE") {
                let pattern = parse_expr(p, q, 5)?;
                let escape = if p.consume("ESCAPE") {
                    Some(parse_expr(p, q, 5)?)
                } else {
                    None
                };
                lhs = push_node(
                    q,
                    ExprKind::Like(LikeArg {
                        operand: lhs,
                        pattern,
                        negated,
                        escape,
                        fast_mode: 0,
                        fast_p0: 0,
                        fast_len: 0,
                    }),
                );
                continue;
            }
        }
        let op: u8 = if p.word("AND") {
            BIN_AND
        } else if p.word("OR") {
            BIN_OR
        } else {
            punct_op(p.b, t)
        };
        if op == 0 {
            break;
        }
        let prec = unprec(op);
        if prec < min_prec {
            break;
        }
        p.pos += 1;
        let rhs = parse_expr(p, q, prec + 1)?;
        if op == BIN_AND {
            lhs = push_node(q, ExprKind::And(lhs, rhs));
        } else if op == BIN_OR {
            lhs = push_node(q, ExprKind::Or(lhs, rhs));
        } else {
            lhs = push_node(q, ExprKind::Bin(ExprBin { op, lhs, rhs }));
        }
    }
    p.depth -= 1;
    Ok(lhs)
}

pub fn parse_alias(p: &mut Parser<'_>) -> Result<Option<Str>, Error> {
    let explicit = p.consume("AS");
    let t = p.peek();
    if p.word("SELECT")
        || p.word("AS")
        || p.word("FROM")
        || p.word("INSERT")
        || p.word("UPDATE")
        || p.word("DROP")
        || p.word("DELETE")
        || p.word("CREATE")
    {
        if explicit {
            return Err(Error::Sql(t.off));
        }
        return Ok(None);
    }
    if !explicit
        && (is_projection_end(t, p.b)
            || unsupported_clause(p.b, t)
            || p.word("ON")
            || p.word("USING")
            || p.word("INDEXED")
            || p.word("NOT")
            || p.word("OUTER")
            || is_window_clause(p))
    {
        return Ok(None);
    }
    if t.kind == TK_STR || is_ident_token(t) {
        if p.syntax != SyntaxUse::Direct && ddl_word_in(p.b, t, &DDL_NAME_WORDS) {
            return Err(Error::Sql(t.off));
        }
        p.pos += 1;
        return Ok(Some(span_text(p.b, t)));
    }
    if explicit {
        return Err(Error::Sql(t.off));
    }
    Ok(None)
}

pub fn is_projection_end(t: Token, b: &[u8]) -> bool {
    tok_is(b, t, "FROM")
        || tok_is(b, t, "WHERE")
        || tok_is(b, t, "GROUP")
        || tok_is(b, t, "ORDER")
        || tok_is(b, t, "HAVING")
        || tok_is(b, t, "LIMIT")
        || tok_is(b, t, "OFFSET")
        || tok_is(b, t, "UNION")
        || tok_is(b, t, "INTERSECT")
        || tok_is(b, t, "EXCEPT")
        || t.kind == TK_END
        || tok_punct(b, t, b';')
}

pub fn parse_projection(p: &mut Parser<'_>, q: &mut Query) -> Result<(), Error> {
    loop {
        let t = p.peek();
        let qualified = is_ident_token(t)
            && tok_punct(p.b, p.peek_at(1), b'.')
            && tok_punct(p.b, p.peek_at(2), b'*');
        if qualified || p.punct(b'*') {
            let e = push_node(q, ExprKind::Star);
            if qualified {
                if p.syntax != SyntaxUse::Direct {
                    stored_reference(p.b, t, false)?;
                }
                let qualifier = intern(q, &span_text(p.b, t));
                q.exprs[e.raw as usize].qualifier = Some(qualifier);
                if p.syntax == SyntaxUse::Track {
                    remember_token(q, p, TokenRole::Qualifier(e), t)?;
                }
                p.pos += 2;
            }
            p.pos += 1;
            q.cols.push(ProjCol {
                expr: e,
                alias: None,
                is_star: true,
                label: Str::new(),
            });
        } else {
            let e = parse_expr(p, q, 0)?;
            let label = p.fragment(t.off);
            let alias = parse_alias(p)?;
            q.cols.push(ProjCol {
                expr: e,
                alias,
                label,
                is_star: false,
            });
        }
        if !p.punct(b',') {
            break;
        }
        p.pos += 1;
    }
    q.projected = q.exprs.len() as u64;
    Ok(())
}

/// Recognizes a bare signed integer written as a term: SQLite reads `ORDER BY 1` and
/// `GROUP BY 2` as the N-th select-list expression, not as a constant.
pub fn ordinal_of(p: &Parser<'_>, q: &Query, start: u64, e: ExprId) -> Ordinal {
    if p.pos <= start {
        return Ordinal {
            is_ord: false,
            n: 0,
            at: 0,
        };
    }
    for idx in start..p.pos {
        if is_param_sigil(p.b, p.toks[idx as usize]) {
            return Ordinal {
                is_ord: false,
                n: 0,
                at: 0,
            };
        }
    }
    let at = p.toks[start as usize].off as u32;
    let mut sign: i64 = 1;
    let mut cur = e;
    let mut steps: u32 = 0;
    while steps < MAX_EXPR_DEPTH {
        match q.exprs[cur.raw as usize].kind {
            ExprKind::Lit(v) => {
                if let Val::Int(n) = v
                    && n.unsigned_abs() <= i32::MAX as u64
                    && tokens_no_neg_hex(p.b, &p.toks, start, p.pos)
                {
                    let ord = sign * n;
                    return Ordinal {
                        is_ord: true,
                        n: ord,
                        at,
                    };
                }
                break;
            }
            ExprKind::Positive(inner) => {
                cur = inner;
            }
            ExprKind::Neg(inner) => {
                sign = 0 - sign;
                cur = inner;
            }
            _ => break,
        }
        steps += 1;
    }
    Ordinal {
        is_ord: false,
        n: 0,
        at: 0,
    }
}

pub fn parse_order(p: &mut Parser<'_>, q: &mut Query) -> Result<(), Error> {
    loop {
        let start = p.pos;
        let e = parse_expr(p, q, 0)?;
        let od = ordinal_of(p, q, start, e);
        if !q.arms.is_empty()
            && !od.is_ord
            && !matches!(q.exprs[e.raw as usize].kind, ExprKind::Name(_))
        {
            return Err(Error::Unsupported);
        }
        let mut desc = false;
        if p.word("DESC") {
            p.pos += 1;
            desc = true;
        } else if p.word("ASC") {
            p.pos += 1;
        }
        let mut nulls: NullPlacement = NullPlacement::Native;
        if p.consume("NULLS") {
            if p.consume("LAST") {
                nulls = NullPlacement::Last;
            } else {
                p.expect("FIRST")?;
                nulls = NullPlacement::First;
            }
        }
        q.order.push(OrderKey {
            expr: e,
            desc,
            nulls,
            is_ord: od.is_ord,
            ord: od.n,
            ord_at: od.at,
        });
        if p.punct(b',') {
            p.pos += 1;
        } else {
            break;
        }
    }
    Ok(())
}

pub fn limit_term(p: &mut Parser<'_>) -> Result<LimitTerm, Error> {
    let at = p.peek().off;
    let mut lq = empty_query();
    let e = parse_expr(p, &mut lq, 0)?;
    if !lq.agg_args.is_empty() || has_win(&lq) {
        return Err(Error::Sql(at));
    }
    if !lq.subqueries.is_empty() {
        return Err(Error::Unsupported);
    }
    if !lq.sets.is_empty() {
        return Err(Error::Unsupported);
    }
    if p.syntax == SyntaxUse::StoredRead {
        let Query {
            exprs,
            args,
            lits,
            facts,
            operands,
            ..
        } = lq;
        return Ok(LimitTerm {
            exprs,
            args,
            literals: lits,
            facts,
            sites: operands,
            root: e,
            at,
        });
    }
    let no_cols: Vec<ColSpec> = Vec::new();
    let empty_t = TableRef {
        cols: &no_cols,
        rowid_alias: None,
        root: 0,
        without_rowid: false,
        generated: None,
    };
    match bind_query(&mut lq, empty_t) {
        Ok(()) => {}
        Err(Error::NotFound) => return Err(Error::Sql(at)),
        Err(err) => return Err(err),
    };
    let Query {
        exprs,
        args,
        lits,
        facts,
        operands,
        ..
    } = lq;
    Ok(LimitTerm {
        exprs,
        args,
        literals: lits,
        facts,
        sites: operands,
        root: e,
        at,
    })
}

#[derive(Clone, Copy, Debug)]
pub enum LimitVal {
    Int(i64),
    NonInt(u64),
    NegZero(u64),
}

pub fn eval_limit_val(
    lq: &Query,
    empty_t: TableRef<'_>,
    e: ExprId,
    at: u64,
    tmp: &mut Bytes,
) -> Result<LimitVal, Error> {
    let row = RowView {
        table: empty_t,
        payload: b"",
        types: &[],
        offsets: &[],
        rowid: 0,
        values: &[],
        aggs: &[],
        wins: None,
        missing: false,
        sql: lq.sql,
    };
    let val = eval_expr(lq, &row, e, tmp)?;
    if matches!(val, Val::Null) {
        return Err(Error::Sql(at));
    }
    if let Val::Int(i) = val {
        return Ok(LimitVal::Int(i));
    }
    if let Val::Real(f) = val {
        if let Some(i) = real_as_exact_int(f) {
            return Ok(LimitVal::Int(i));
        }
        return Ok(LimitVal::NonInt(at));
    }
    if is_text(val) {
        let parsed = parse_numeric(val_bytes(val, row.buf(lq, tmp)), true).unwrap_or(Val::Null);
        if let Val::Int(i) = parsed {
            return Ok(LimitVal::Int(i));
        }
        if let Val::Real(f) = parsed {
            // Text is first converted by numeric affinity. A floating
            // spelling of the lower endpoint stays REAL at this step.
            if let Some(i) = affinity_integer(f, AffinitySource::Text) {
                return Ok(LimitVal::Int(i));
            }
            if f == 0.0 {
                return Ok(LimitVal::NegZero(at));
            }
        }
    }
    Ok(LimitVal::NonInt(at))
}

/// Eligibility of an unordered compound `LIMIT 1` (without `OFFSET`) for
/// SQLite's `UNION -> UNION ALL` rewrite. Single-row subquery clamping keeps
/// only `Bare` (omitted `LIMIT`, optionally parenthesized integer literal `1`,
/// or a folded non-null `IS NOT NULL` / function-free `NOT IN ()`);
/// signed forms like `+1` or `-(-1)` are wrapped by SQLite and become `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnionOne {
    Bare,
    Signed,
    None,
    Unsupported,
}

pub fn clamp_single_row(q: &mut Query) {
    if q.bad_limit_zero {
        q.limit = Some(0);
        q.bad_limit = None;
        q.bad_limit_zero = false;
        q.union_one = UnionOne::None;
        return;
    }
    if q.limit == Some(0) {
        return;
    }
    q.bad_limit = None;
    q.limit = Some(1);
    if q.union_one == UnionOne::Signed {
        q.union_one = UnionOne::None;
    }
}

pub fn limit_term_has_ambig_empty_in(term: &LimitTerm) -> bool {
    let mut has_empty_in = false;
    let mut has_collate = false;
    for i in 0..term.exprs.len() as u64 {
        let node = term.exprs[i as usize];
        if node.collate.is_some() {
            has_collate = true;
        }
        match node.kind {
            ExprKind::InList(x) if x.count == 0 => {
                has_empty_in = true;
            }
            ExprKind::SetTest(st) if matches!(st.kind, TestKind::RowListIn(_, rows) if rows == 0) =>
            {
                return true;
            }
            _ => {}
        }
    }
    has_empty_in && has_collate
}

pub fn limit_expr_has_fn(term: &LimitTerm, e: ExprId, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH {
        return true;
    }
    if term.exprs[e.raw as usize].collate.is_some() {
        return false;
    }
    match term.exprs[e.raw as usize].kind {
        ExprKind::Lit(_)
        | ExprKind::Extension(_)
        | ExprKind::Col(_)
        | ExprKind::Rowid
        | ExprKind::Star
        | ExprKind::Truth(_)
        | ExprKind::CmpCol(_)
        | ExprKind::Name(_) => false,
        ExprKind::Neg(x) | ExprKind::Not(x) | ExprKind::Positive(x) | ExprKind::Alias(x) => {
            limit_expr_has_fn(term, x, depth + 1)
        }
        ExprKind::IsNull(x) => limit_expr_has_fn(term, x.operand, depth + 1),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            limit_expr_has_fn(term, a, depth + 1) || limit_expr_has_fn(term, b, depth + 1)
        }
        ExprKind::Bin(x) => {
            x.op == OP_ARROW
                || x.op == OP_ARROW2
                || limit_expr_has_fn(term, x.lhs, depth + 1)
                || limit_expr_has_fn(term, x.rhs, depth + 1)
        }
        ExprKind::Between(x) => {
            limit_expr_has_fn(term, x.operand, depth + 1)
                || limit_expr_has_fn(term, x.lo, depth + 1)
                || limit_expr_has_fn(term, x.hi, depth + 1)
        }
        ExprKind::InList(x) => {
            if limit_expr_has_fn(term, x.operand, depth + 1) {
                return true;
            }
            for k in 0..x.count as u64 {
                if limit_expr_has_fn(term, term.args[(x.first as u64 + k) as usize], depth + 1) {
                    return true;
                }
            }
            false
        }
        ExprKind::Call(c) => {
            if !matches!(
                c.func,
                Scalar::Cast(_) | Scalar::SearchedCase | Scalar::SimpleCase | Scalar::BitNot
            ) {
                return true;
            }
            for k in 0..c.count as u64 {
                if limit_expr_has_fn(term, term.args[(c.first as u64 + k) as usize], depth + 1) {
                    return true;
                }
            }
            false
        }
        ExprKind::Like(_) | ExprKind::Agg(_) | ExprKind::Win(_) | ExprKind::SetTest(_) => true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitFold {
    NoLit,
    NonHexLit,
    Full,
}

pub fn limit_expr_nonnull_lit(term: &LimitTerm, e: ExprId, depth: u32, fold: LimitFold) -> bool {
    if depth >= MAX_EXPR_DEPTH {
        return false;
    }
    let node = term.exprs[e.raw as usize];
    if node.collate.is_some() {
        return false;
    }
    match node.kind {
        ExprKind::Lit(v) => fold != LimitFold::NoLit && !matches!(v, Val::Null),
        ExprKind::Positive(inner) | ExprKind::Neg(inner) => {
            limit_expr_nonnull_lit(term, inner, depth + 1, fold)
        }
        ExprKind::IsNull(_) | ExprKind::InList(_) => {
            limit_expr_folded_int(term, e, depth + 1, fold).is_some()
        }
        _ => false,
    }
}

pub fn limit_expr_folded_int(
    term: &LimitTerm,
    e: ExprId,
    depth: u32,
    fold: LimitFold,
) -> Option<i64> {
    if depth >= MAX_EXPR_DEPTH {
        return None;
    }
    let node = term.exprs[e.raw as usize];
    if node.collate.is_some() {
        return None;
    }
    match node.kind {
        ExprKind::Lit(Val::Int(i)) => {
            if fold == LimitFold::Full {
                Some(i)
            } else {
                None
            }
        }
        ExprKind::IsNull(x) => {
            if limit_expr_nonnull_lit(term, x.operand, depth + 1, fold) {
                Some(if x.negated { 1 } else { 0 })
            } else {
                None
            }
        }
        ExprKind::InList(x) if x.count == 0 => {
            if !limit_expr_has_fn(term, x.operand, depth + 1) {
                Some(if x.negated { 1 } else { 0 })
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn limit_term_is_int_lit_one(term: &LimitTerm, fold: LimitFold) -> bool {
    let mut cur = term.root;
    let mut want: i64 = 1;
    let mut steps: u32 = 0;
    while steps < MAX_EXPR_DEPTH {
        let node = term.exprs[cur.raw as usize];
        if node.collate.is_some() {
            return false;
        }
        match node.kind {
            ExprKind::Positive(inner) => {
                cur = inner;
            }
            ExprKind::Neg(inner) => {
                want = 0 - want;
                cur = inner;
            }
            _ => return limit_expr_folded_int(term, cur, steps, fold) == Some(want),
        }
        steps += 1;
    }
    false
}

pub fn tokens_bare_num(b: &[u8], toks: &[Token], start: u64, end: u64) -> bool {
    let mut lo = start;
    let mut hi = end;
    while lo + 1 < hi
        && tok_punct(b, toks[lo as usize], b'(')
        && tok_punct(b, toks[(hi - 1) as usize], b')')
    {
        lo += 1;
        hi -= 1;
    }
    lo + 1 == hi && toks[lo as usize].kind == TK_NUM
}

pub fn tokens_no_neg_hex(b: &[u8], toks: &[Token], start: u64, end: u64) -> bool {
    let mut i = start;
    while i < end {
        let t = toks[i as usize];
        if is_hex_token(b, t) && !matches!(literal_number(b, t), Some(Val::Int(v)) if v >= 0) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn limit_plan_has_random(plan: &LimitPlan) -> bool {
    std::iter::once(&plan.first).chain(&plan.second).any(|term| {
        term.exprs.iter().any(|node| matches!(node.kind, ExprKind::Call(c) if matches!(c.func, Scalar::Core(CoreFn::Random | CoreFn::RandomBlob))))
    })
}

pub fn apply_limit_plan(q: &mut Query, plan: &LimitPlan, values: &[OwnedVal]) -> Result<(), Error> {
    let limit_eval_val = |term, values| limit_eval_val(term, values, q.sql);
    let limit_value = |term, values| limit_value(term, values, q.sql);
    if !plan.swap {
        match limit_eval_val(&plan.first, values)? {
            LimitVal::Int(count) => {
                let offset: i64 = if count != 0
                    && let Some(term) = &plan.second
                {
                    limit_value(term, values)?
                } else {
                    0
                };
                set_limit(q, count, offset, false);
                Ok(())
            }
            LimitVal::NonInt(at) => {
                let offset: i64 = if let Some(term) = &plan.second {
                    limit_value(term, values)?
                } else {
                    0
                };
                q.limit = None;
                q.offset = if offset > 0 { offset as u64 } else { 0 };
                q.bad_limit = Some(at);
                q.bad_limit_zero = false;
                q.union_one = UnionOne::None;
                Ok(())
            }
            LimitVal::NegZero(at) => {
                q.limit = None;
                q.offset = 0;
                q.bad_limit = Some(at);
                q.bad_limit_zero = true;
                q.union_one = UnionOne::None;
                Ok(())
            }
        }
    } else {
        let count_val = if let Some(term) = &plan.second {
            limit_eval_val(term, values)?
        } else {
            LimitVal::Int(0)
        };
        match count_val {
            LimitVal::Int(count) => {
                let offset: i64 = if count != 0 {
                    limit_value(&plan.first, values)?
                } else {
                    0
                };
                set_limit(q, offset, count, true);
                Ok(())
            }
            LimitVal::NonInt(at) => {
                let offset: i64 = limit_value(&plan.first, values)?;
                q.limit = None;
                q.offset = if offset > 0 { offset as u64 } else { 0 };
                q.bad_limit = Some(at);
                q.bad_limit_zero = false;
                q.union_one = UnionOne::None;
                Ok(())
            }
            LimitVal::NegZero(at) => {
                q.limit = None;
                q.offset = 0;
                q.bad_limit = Some(at);
                q.bad_limit_zero = true;
                q.union_one = UnionOne::None;
                Ok(())
            }
        }
    }
}

pub fn parse_limit(p: &mut Parser<'_>, q: &mut Query) -> Result<(), Error> {
    q.has_limit = true;
    let lo = p.pos;
    let params_before = p.parameter_uses;
    let first = limit_term(p)?;
    let hi = p.pos;
    let toks = &p.toks;
    let fold = if p.parameter_uses != params_before {
        LimitFold::NoLit
    } else if tokens_no_neg_hex(p.b, toks, lo, hi) {
        LimitFold::Full
    } else {
        LimitFold::NonHexLit
    };
    let signed_one = limit_term_is_int_lit_one(&first, fold);
    let root_node = first.exprs[first.root.raw as usize];
    let bare_root = if matches!(root_node.kind, ExprKind::IsNull(_) | ExprKind::InList(_)) {
        root_node.collate.is_none()
    } else {
        tokens_bare_num(p.b, toks, lo, hi)
    };
    let bare_one = signed_one && bare_root;
    let swap = p.punct(b',');
    if swap {
        p.pos += 1;
    }
    let second = if swap || p.consume("OFFSET") {
        Some(limit_term(p)?)
    } else {
        None
    };
    q.has_offset = second.is_some();
    q.union_one = if second.is_some() {
        UnionOne::None
    } else if limit_term_has_ambig_empty_in(&first) {
        UnionOne::Unsupported
    } else if !signed_one {
        UnionOne::None
    } else if bare_one {
        UnionOne::Bare
    } else {
        UnionOne::Signed
    };
    if exprs_have_untrusted(&first.exprs)
        || matches!(&second, Some(sec) if exprs_have_untrusted(&sec.exprs))
    {
        q.has_untrusted = true;
    }
    let plan = LimitPlan {
        first,
        second,
        swap,
    };
    if p.slots.is_some() || limit_plan_has_random(&plan) {
        q.bounds.push(plan);
        Ok(())
    } else {
        apply_limit_plan(q, &plan, &[])
    }
}

pub fn ident_list(p: &mut Parser<'_>) -> Result<Vec<Str>, Error> {
    p.expect_punct(b'(')?;
    let mut names: Vec<Str> = Vec::new();
    loop {
        names.push(p.ident()?);
        if !p.punct(b',') {
            break;
        }
        p.pos += 1;
    }
    p.expect_punct(b')')?;
    Ok(names)
}

pub fn parse_ctes(p: &mut Parser<'_>, q: &mut Query) -> Result<(), Error> {
    if p.word("RECURSIVE") {
        return Err(Error::Unsupported);
    }
    loop {
        let name = p.ident()?;
        for c in q.ctes.iter() {
            if name_eq(&c.name, &name) {
                return Err(Error::Sql(p.peek().off));
            }
        }
        let columns = if p.punct(b'(') {
            ident_list(p)?
        } else {
            Vec::new()
        };
        p.expect("AS")?;
        // Both hints allow a materialized result. Reuse one relation per name.
        if p.consume("NOT") {
            p.expect("MATERIALIZED")?;
        } else {
            let _ = p.consume("MATERIALIZED");
        }
        p.expect_punct(b'(')?;
        let base = {
            let off = p.peek().off;
            fragment_base(p, off)
        };
        let sql = p.nested()?;
        q.ctes.push(CommonTable {
            name,
            columns,
            sql,
            base,
            definition: Str::new(),
            body_at: 0,
        });
        if !p.punct(b',') {
            break;
        }
        p.pos += 1;
    }
    Ok(())
}

pub const JT_INNER: u8 = 1;

pub const JT_CROSS: u8 = 2;

pub const JT_NATURAL: u8 = 4;

pub const JT_LEFT: u8 = 8;

pub const JT_RIGHT: u8 = 16;

pub const JT_OUTER: u8 = 32;

pub fn join_modifier_bit(b: &[u8], t: Token) -> u8 {
    if tok_is(b, t, "INNER") {
        return JT_INNER;
    }
    if tok_is(b, t, "CROSS") {
        return JT_CROSS;
    }
    if tok_is(b, t, "NATURAL") {
        return JT_NATURAL;
    }
    if tok_is(b, t, "LEFT") {
        return JT_LEFT;
    }
    if tok_is(b, t, "RIGHT") {
        return JT_RIGHT;
    }
    if tok_is(b, t, "FULL") {
        return JT_LEFT | JT_RIGHT;
    }
    if tok_is(b, t, "OUTER") {
        return JT_OUTER;
    }
    0
}

pub fn parse_join_kind(p: &mut Parser<'_>) -> Result<Option<(JoinKind, bool)>, Error> {
    let first_at = p.peek().off;
    let mut bits: u8 = 0;
    let mut count: u8 = 0;
    while count < 3 {
        let bit = join_modifier_bit(p.b, p.peek());
        if bit == 0 {
            break;
        }
        bits |= bit;
        p.pos += 1;
        count += 1;
    }
    if bits == 0 && !p.word("JOIN") {
        return Ok(None);
    }
    p.expect("JOIN")?;
    let is_inner = (bits & (JT_INNER | JT_CROSS)) != 0;
    let is_outer_side = (bits & (JT_LEFT | JT_RIGHT)) != 0;
    let has_outer = (bits & JT_OUTER) != 0;
    if (is_inner && (is_outer_side || has_outer)) || (has_outer && !is_outer_side) {
        return Err(Error::Sql(first_at));
    }
    if (bits & (JT_NATURAL | JT_RIGHT)) != 0 {
        return Err(Error::Unsupported);
    }
    let kind = if (bits & JT_LEFT) != 0 {
        JoinKind::Left
    } else {
        JoinKind::Inner
    };
    Ok(Some((kind, (bits & JT_CROSS) != 0)))
}

pub fn parse_sources(p: &mut Parser<'_>, q: &mut Query) -> Result<(), Error> {
    let mut join: JoinKind = JoinKind::First;
    let mut cross = false;
    loop {
        if q.sources.len() >= 16 {
            return Err(Error::Unsupported);
        }
        let mut name = Str::new();
        let mut sql = Str::new();
        let mut base: Option<u64> = None;
        let mut uses: Vec<SlotUse> = Vec::new();
        let mut in_main = false;
        let after_with = p.seen_with;
        let mut tvf_kind: TvfKind = TvfKind::None;
        let mut tvf_args: Vec<ExprId> = Vec::new();
        if p.punct(b'(') {
            p.pos += 1;
            base = {
                let off = p.peek().off;
                fragment_base(p, off)
            };
            if let Some(src) = p.slots {
                for &use_ in src.uses.iter() {
                    uses.push(use_);
                }
            }
            sql = p.nested()?;
        } else {
            name = p.ident()?;
            if p.punct(b'.') {
                if !name_eq(&name, "main") {
                    return Err(Error::Unsupported);
                }
                p.pos += 1;
                name = p.ident()?;
                in_main = true;
            }
            if p.punct(b'(') {
                if in_main {
                    return Err(Error::Unsupported);
                }
                if name_eq(&name, "json_each") {
                    tvf_kind = TvfKind::JsonEach;
                } else if name_eq(&name, "json_tree") {
                    tvf_kind = TvfKind::JsonTree;
                } else {
                    return Err(Error::Unsupported);
                }
                let open_at = p.peek().off;
                p.pos += 1;
                if !p.punct(b')') {
                    loop {
                        tvf_args.push(parse_expr(p, q, 0)?);
                        if !p.punct(b',') {
                            break;
                        }
                        p.pos += 1;
                    }
                }
                p.expect_punct(b')')?;
                if tvf_args.len() > 2 {
                    return Err(Error::Sql(open_at));
                }
            } else if p.syntax == SyntaxUse::Track {
                let src = q.sources.len() as u64 as u32;
                {
                    let t = p.toks[(p.pos - 1) as usize];
                    remember_token(q, p, TokenRole::Source(src), t)
                }?;
            }
        }
        let alias = parse_alias(p)?;
        let hint = if p.consume("INDEXED") {
            p.expect("BY")?;
            IndexHint::Force(p.ident()?)
        } else if p.consume("NOT") {
            p.expect("INDEXED")?;
            IndexHint::Table
        } else {
            IndexHint::Auto
        };
        if (!sql.is_empty() || !matches!(tvf_kind, TvfKind::None))
            && !matches!(hint, IndexHint::Auto)
        {
            return Err(Error::Sql(p.peek().off));
        }
        let mut on: Option<ExprId> = None;
        let mut using_cols: Vec<Str> = Vec::new();
        if !matches!(join, JoinKind::First) {
            if p.consume("ON") {
                on = Some(parse_expr(p, q, 0)?);
            } else if p.consume("USING") {
                using_cols = ident_list(p)?;
            }
        }
        q.sources.push(Source {
            tvf_kind,
            tvf_args,
            name,
            alias,
            sql,
            join,
            cross,
            on,
            using_cols,
            hint,
            in_main,
            after_with,
            base,
            uses,
            tvf_lateral: false,
            tvf_need_json: false,
            tvf_need_root: false,
            values: Vec::new(),
            is_main_table: false,
            is_base_table: false,
        });
        if p.punct(b',') {
            p.pos += 1;
            join = JoinKind::Inner;
            cross = false;
            continue;
        }
        let Some((next_join, next_cross)) = parse_join_kind(p)? else {
            break;
        };
        join = next_join;
        cross = next_cross;
    }
    Ok(())
}

#[inline]
pub fn empty_query() -> Query {
    Query {
        exprs: Vec::new(),
        args: Vec::new(),
        facts: Vec::new(),
        lits: Vec::new(),
        cols: Vec::new(),
        sources: Vec::new(),
        ctes: Vec::new(),
        arms: Vec::new(),
        subqueries: Vec::new(),
        sets: Vec::new(),
        value_rows: Vec::new(),
        filter: None,
        group_by: Vec::new(),
        group_ord: Vec::new(),
        having: None,
        order: Vec::new(),
        limit: None,
        offset: 0,
        distinct: false,
        agg_args: Vec::new(),
        resident: Vec::new(),
        need_cmp: 0,
        need: 0,
        has_agg: false,
        stream: false,
        defaults: Vec::new(),
        outer: None,
        outer_extra: Vec::new(),
        uses_outer: false,
        min_non_trig_depth: u32::MAX,
        min_outer_depth: u32::MAX,
        has_per_row_sub: false,
        derived: false,
        has_empty_in_sub: false,
        has_untrusted: false,
        outer_refs: Vec::new(),
        per_row_need_cols: Vec::new(),
        outer_track: Vec::new(),
        sites: Vec::new(),
        operands: Vec::new(),
        syntax_ints: Vec::new(),
        dup_coll_exprs: Vec::new(),
        bounds: Vec::new(),
        stepped: false,
        values_no_merge_from: u64::MAX,
        projected: 0,
        parameter: None,
        defer_filter: None,
        defer_key_err: false,
        bad_limit: None,
        bad_limit_zero: false,
        has_limit: false,
        has_offset: false,
        skip_proj: 0,
        union_one: UnionOne::Bare,
        row_order: None,
        needs_sample: false,
        windows: Vec::new(),
        window_defs: Vec::new(),
        win_parts: Vec::new(),
        win_orders: Vec::new(),
        blob_len_only: Vec::new(),
        has_ordered_agg: false,
        sql: SqlState {
            rng: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            now_ns: 0,
            now_set: false,
            zone_offset_s: 0,
            schema: false,
        },
    }
}

/// A VALUES table is an expression matrix, not a text round-trip. Each
/// column name is the SQLite spelling column1, column2, ... .
pub fn parse_values(p: &mut Parser<'_>, q: &mut Query) -> Result<(), Error> {
    loop {
        p.expect_punct(b'(')?;
        let args = arguments(p, q)?;
        if args.is_empty() || (!q.cols.is_empty() && args.len() != q.cols.len()) {
            return Err(Error::Sql(p.peek().off));
        }
        if q.cols.is_empty() {
            for i in 0..args.len() as u64 {
                q.cols.push(ProjCol {
                    expr: args[i as usize],
                    is_star: false,
                    alias: Some(heme_rt::text(&[&"column", &(i + 1)])),
                    label: Str::new(),
                });
            }
        }
        if p.seen_with && q.values_no_merge_from == u64::MAX {
            q.values_no_merge_from = q.value_rows.len() as u64;
        }
        q.value_rows.push(args);
        if !p.punct(b',') {
            break;
        }
        p.pos += 1;
    }
    if !q.agg_args.is_empty() || has_win(q) {
        return Err(Error::Unsupported);
    }
    q.projected = q.exprs.len() as u64;
    Ok(())
}

pub fn parse_body(p: &mut Parser<'_>, q: &mut Query) -> Result<(), Error> {
    if p.consume("VALUES") {
        parse_values(p, q)?;
        if p.word("LIMIT") || p.word("ORDER") {
            return Err(Error::Sql(p.peek().off));
        }
        return Ok(());
    }
    p.expect("SELECT")?;
    if p.consume("DISTINCT") {
        q.distinct = true;
    } else {
        let _ = p.consume("ALL");
    }
    parse_projection(p, q)?;
    if p.consume("FROM") {
        parse_sources(p, q)?;
    }
    if p.word("WHERE") {
        p.pos += 1;
        q.filter = Some(parse_expr(p, q, 0)?);
    }
    if p.word("GROUP") {
        p.pos += 1;
        if !p.word("BY") {
            return Err(Error::Sql(p.peek().off));
        }
        p.pos += 1;
        loop {
            let start = p.pos;
            let e = parse_expr(p, q, 0)?;
            let od = ordinal_of(p, q, start, e);
            q.group_ord.push(Ordinal {
                is_ord: od.is_ord,
                n: od.n,
                at: od.at,
            });
            q.group_by.push(e);
            if p.punct(b',') {
                p.pos += 1;
            } else {
                break;
            }
        }
    }
    if p.word("HAVING") {
        p.pos += 1;
        q.having = Some(parse_expr(p, q, 0)?);
    }
    if p.word("WINDOW") {
        parse_window_clause(p, q)?;
    };
    Ok(())
}

/// Parses exactly one read statement. No trailing tokens are ignored.
pub fn parse_select(src: &str) -> Result<Query, Error> {
    parse_bound(src, &[])
}

pub fn parse_bound(src: &str, params: &[OwnedVal]) -> Result<Query, Error> {
    parse_read(src.as_bytes(), params, None)
}

pub fn parse_read(
    src: &[u8],
    params: &[OwnedVal],
    slots: Option<SlotSource<'_>>,
) -> Result<Query, Error> {
    read_syntax(src, params, slots, SyntaxUse::Direct)
}

pub fn read_syntax(
    src: &[u8],
    params: &[OwnedVal],
    slots: Option<SlotSource<'_>>,
    syntax: SyntaxUse,
) -> Result<Query, Error> {
    let toks = tokenize(src)?;
    read_syntax_with(src, toks, params, slots, syntax)
}

/// Fast pre-filter for [[compound_tail]]: returns false only when no token
/// from `from` onward is UNION, EXCEPT, or INTERSECT.
pub fn has_set_op(b: &[u8], toks: &[Token], from: u64) -> bool {
    for i in from..toks.len() as u64 {
        let t = toks[i as usize];
        if t.kind != TK_IDENT {
            continue;
        }
        let c = b[t.off as usize] | 32;
        if (t.len == 5 && c == b'u' && tok_is(b, t, "UNION"))
            || (t.len == 6 && c == b'e' && tok_is(b, t, "EXCEPT"))
            || (t.len == 9 && c == b'i' && tok_is(b, t, "INTERSECT"))
        {
            return true;
        }
    }
    false
}

/// Parse a read into an empty `q` from tokens the caller already lexed from `src`.
pub fn read_syntax_into(
    src: &[u8],
    toks: Vec<Token>,
    params: &[OwnedVal],
    slots: Option<SlotSource<'_>>,
    syntax: SyntaxUse,
    q: &mut Query,
) -> Result<(), Error> {
    // Also bound the flat chains which don't consume parser recursion.
    // This includes nested fragments, function arity and result lists.
    if syntax == SyntaxUse::StoredRead && toks.len() as u64 > MAX_STORED_READ_TOKENS {
        return Err(Error::ResourceLimit);
    }
    let allow_with_dml =
        syntax == SyntaxUse::Direct && matches!(slots, Some(s) if s.base == Some(0));
    let mut p = Parser {
        b: src,
        toks,
        params,
        pos: 0,
        slots,
        syntax,
        depth: 0,
        parameter_uses: 0,
        seen_with: false,
    };
    if p.consume("WITH") {
        p.seen_with = true;
        parse_ctes(&mut p, q)?;
    }
    if !p.word("SELECT") && !p.word("VALUES") {
        if allow_with_dml
            && !q.ctes.is_empty()
            && (p.word("INSERT") || p.word("UPDATE") || p.word("DELETE") || p.word("REPLACE"))
        {
            return Err(Error::Unsupported);
        }
        return Err(Error::Sql(p.peek().off));
    }
    if !(has_set_op(p.b, &p.toks, p.pos) && compound_tail(&mut p, q)?) {
        parse_body(&mut p, q)?;
    }
    if p.word("ORDER") {
        p.pos += 1;
        if !p.word("BY") {
            return Err(Error::Sql(p.peek().off));
        }
        p.pos += 1;
        parse_order(&mut p, q)?;
    }
    if p.word("LIMIT") {
        if matches!(p.syntax, SyntaxUse::SchemaExpr) {
            return Err(Error::Sql(p.peek().off));
        }
        p.pos += 1;
        parse_limit(&mut p, q)?;
    }
    if p.punct(b';') {
        p.pos += 1;
    }
    let tail = p.peek();
    if tail.kind != TK_END {
        if unsupported_clause(p.b, tail) {
            return Err(Error::Unsupported);
        }
        return Err(Error::Sql(tail.off));
    }
    if q.has_ordered_agg {
        return Err(Error::Unsupported);
    }
    if p.parameter_uses != 1 {
        q.parameter = None;
    };
    Ok(())
}

/// Parse a read from tokens the caller already lexed from `src`.
pub fn read_syntax_with(
    src: &[u8],
    toks: Vec<Token>,
    params: &[OwnedVal],
    slots: Option<SlotSource<'_>>,
    syntax: SyntaxUse,
) -> Result<Query, Error> {
    let mut q = empty_query();
    read_syntax_into(src, toks, params, slots, syntax, &mut q)?;
    Ok(q)
}

/// A trailing keyword this engine knows but cannot execute, reported as `Unsupported`
/// rather than silently ignored.
pub fn unsupported_clause(b: &[u8], t: Token) -> bool {
    if t.kind != TK_IDENT {
        return false;
    }
    tok_is(b, t, "COLLATE")
        || tok_is(b, t, "MATCH")
        || tok_is(b, t, "REGEXP")
        || tok_is(b, t, "UNION")
        || tok_is(b, t, "INTERSECT")
        || tok_is(b, t, "EXCEPT")
        || tok_is(b, t, "JOIN")
        || tok_is(b, t, "INNER")
        || tok_is(b, t, "LEFT")
        || tok_is(b, t, "RIGHT")
        || tok_is(b, t, "FULL")
        || tok_is(b, t, "CROSS")
        || tok_is(b, t, "NATURAL")
        || tok_is(b, t, "FILTER")
        || tok_is(b, t, "ESCAPE")
}
