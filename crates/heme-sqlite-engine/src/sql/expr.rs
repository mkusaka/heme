use crate::*;

pub fn date_arity(f: DateFn, n: u64) -> bool {
    match f {
        DateFn::Date | DateFn::Time | DateFn::Datetime | DateFn::JulianDay | DateFn::UnixEpoch => {
            true
        }
        DateFn::Strftime => n >= 1,
        DateFn::Timediff => n == 2,
        DateFn::CurrentDate | DateFn::CurrentTime | DateFn::CurrentTimestamp => n == 0,
    }
}

pub fn json_of(name: &str) -> Option<JsonFn> {
    if name_eq(name, "json") {
        return Some(JsonFn::Json);
    }
    if name_eq(name, "json_valid") {
        return Some(JsonFn::JsonValid);
    }
    if name_eq(name, "json_type") {
        return Some(JsonFn::JsonType);
    }
    if name_eq(name, "json_extract") {
        return Some(JsonFn::JsonExtract);
    }
    if name_eq(name, "json_array") {
        return Some(JsonFn::JsonArray);
    }
    if name_eq(name, "json_object") {
        return Some(JsonFn::JsonObject);
    }
    if name_eq(name, "json_array_length") {
        return Some(JsonFn::JsonArrayLength);
    }
    if name_eq(name, "json_quote") {
        return Some(JsonFn::JsonQuote);
    }
    if name_eq(name, "json_set") {
        return Some(JsonFn::JsonSet);
    }
    if name_eq(name, "json_insert") {
        return Some(JsonFn::JsonInsert);
    }
    if name_eq(name, "json_replace") {
        return Some(JsonFn::JsonReplace);
    }
    if name_eq(name, "json_remove") {
        return Some(JsonFn::JsonRemove);
    }
    if name_eq(name, "json_patch") {
        return Some(JsonFn::JsonPatch);
    }
    if name_eq(name, "json_error_position") {
        return Some(JsonFn::JsonErrorPosition);
    }
    None
}

pub fn json_arity(f: JsonFn, n: u64) -> bool {
    match f {
        JsonFn::Json | JsonFn::JsonQuote => n == 1,
        JsonFn::JsonValid => n >= 1 && n <= 2,
        JsonFn::JsonType | JsonFn::JsonArrayLength => n >= 1 && n <= 2,
        JsonFn::JsonExtract => n >= 2,
        JsonFn::JsonArray => true,
        JsonFn::JsonObject => n % 2 == 0,
        JsonFn::JsonSet | JsonFn::JsonInsert | JsonFn::JsonReplace => n >= 1 && n % 2 == 1,
        JsonFn::JsonRemove => n >= 1,
        JsonFn::JsonPatch => n == 2,
        JsonFn::JsonErrorPosition => n == 1,
    }
}

pub fn math_of(name: &str) -> Option<MathFn> {
    if name_eq(name, "acos") {
        return Some(MathFn::Acos);
    }
    if name_eq(name, "acosh") {
        return Some(MathFn::Acosh);
    }
    if name_eq(name, "asin") {
        return Some(MathFn::Asin);
    }
    if name_eq(name, "asinh") {
        return Some(MathFn::Asinh);
    }
    if name_eq(name, "atan") {
        return Some(MathFn::Atan);
    }
    if name_eq(name, "atan2") {
        return Some(MathFn::Atan2);
    }
    if name_eq(name, "atanh") {
        return Some(MathFn::Atanh);
    }
    if name_eq(name, "ceil") || name_eq(name, "ceiling") {
        return Some(MathFn::Ceil);
    }
    if name_eq(name, "cos") {
        return Some(MathFn::Cos);
    }
    if name_eq(name, "cosh") {
        return Some(MathFn::Cosh);
    }
    if name_eq(name, "degrees") {
        return Some(MathFn::Degrees);
    }
    if name_eq(name, "exp") {
        return Some(MathFn::Exp);
    }
    if name_eq(name, "floor") {
        return Some(MathFn::Floor);
    }
    if name_eq(name, "ln") {
        return Some(MathFn::Ln);
    }
    if name_eq(name, "log") {
        return Some(MathFn::Log);
    }
    if name_eq(name, "log10") {
        return Some(MathFn::Log10);
    }
    if name_eq(name, "log2") {
        return Some(MathFn::Log2);
    }
    if name_eq(name, "mod") {
        return Some(MathFn::Mod);
    }
    if name_eq(name, "pi") {
        return Some(MathFn::Pi);
    }
    if name_eq(name, "pow") || name_eq(name, "power") {
        return Some(MathFn::Pow);
    }
    if name_eq(name, "radians") {
        return Some(MathFn::Radians);
    }
    if name_eq(name, "sin") {
        return Some(MathFn::Sin);
    }
    if name_eq(name, "sinh") {
        return Some(MathFn::Sinh);
    }
    if name_eq(name, "sqrt") {
        return Some(MathFn::Sqrt);
    }
    if name_eq(name, "tan") {
        return Some(MathFn::Tan);
    }
    if name_eq(name, "tanh") {
        return Some(MathFn::Tanh);
    }
    if name_eq(name, "trunc") {
        return Some(MathFn::Trunc);
    }
    None
}

pub fn math_arity(f: MathFn, n: u64) -> bool {
    match f {
        MathFn::Atan2 | MathFn::Mod | MathFn::Pow => n == 2,
        MathFn::Log => n == 1 || n == 2,
        MathFn::Pi => n == 0,
        _ => n == 1,
    }
}

/// Grammar-only function call parser shared by stored `CREATE VIEW` / trigger
/// queries (`.StoredRead`) and stored `DEFAULT (expr)` validation
/// (`.StoredDefault`). Checks call syntax, argument expressions (failing
/// `.ResourceLimit` past `MAX_CALL_ARGS` so `catalog_error` distinguishes the
/// portability ceiling from `.Corrupt`), and optional trailing `ORDER BY`
/// clauses (including zero-arg non-`*` forms; non-zero-arg calls fail `.Sql`
/// past `MAX_CALL_ORDER_TERMS`) without validating function existence or
/// specific arity; `.StoredDefault` rejects `FILTER` and window `OVER` clauses,
/// and `.StoredRead` also rejects `OVER` on `DISTINCT` calls or non-zero-arg
/// calls with `ORDER BY`.
pub fn parse_stored_call(p: &mut Parser<'_>, q: &mut Query) -> Result<ExprId, Error> {
    p.expect_punct(b'(')?;
    let mut distinct = false;
    let mut arg_count: u64 = 0;
    let mut has_order = false;
    if p.punct(b'*') {
        p.pos += 1;
        p.expect_punct(b')')?;
    } else {
        distinct = p.consume("DISTINCT");
        if !distinct {
            let _ = p.consume("ALL");
        }
        if !p.punct(b')') && !(p.word("ORDER") && p.word_at(1, "BY")) {
            loop {
                if arg_count >= MAX_CALL_ARGS {
                    return Err(Error::ResourceLimit);
                }
                arg_count += 1;
                let _ = parse_expr(p, q, 0)?;
                if !p.punct(b',') {
                    break;
                }
                p.pos += 1;
            }
        }
        if p.word("ORDER") && p.word_at(1, "BY") {
            let order_limit = if arg_count > 0 {
                Some(MAX_CALL_ORDER_TERMS)
            } else {
                None
            };
            parse_agg_order_by(p, q, order_limit)?;
            has_order = true;
        }
        p.expect_punct(b')')?;
    }
    if p.consume("FILTER") {
        if p.syntax == SyntaxUse::StoredDefault {
            return Err(Error::Sql(p.toks[(p.pos - 1) as usize].off));
        }
        p.expect_punct(b'(')?;
        p.expect("WHERE")?;
        let _ = parse_expr(p, q, 0)?;
        p.expect_punct(b')')?;
    }
    if is_over_clause(p) {
        if p.syntax == SyntaxUse::StoredDefault || distinct || (has_order && arg_count > 0) {
            return Err(Error::Sql(p.peek().off));
        }
        let _ = parse_over(p, q)?;
    }
    Ok(push_node(q, ExprKind::Lit(Val::Null)))
}

pub fn parse_call(p: &mut Parser<'_>, q: &mut Query, name: &str) -> Result<ExprId, Error> {
    if matches!(p.syntax, SyntaxUse::StoredRead | SyntaxUse::StoredDefault)
        && !name_eq(name, "cast")
    {
        return parse_stored_call(p, q);
    }
    let at = p.peek().off;
    p.expect_punct(b'(')?;
    if name_eq(name, "string_agg") {
        return parse_aggregate(p, q, Aggregate::Concat, true);
    }
    if name_eq(name, "json_group_array") || name_eq(name, "json_group_object") {
        let two = name_eq(name, "json_group_object");
        let id = parse_aggregate(
            p,
            q,
            if two {
                Aggregate::Concat
            } else {
                Aggregate::Sum
            },
            two,
        )?;
        q.has_ordered_agg = true;
        return Ok(id);
    }
    if let Some(func) = aggregate_of(name) {
        return parse_aggregate(p, q, func, false);
    }
    if let Some(wf) = win_fn_of(name) {
        return parse_builtin_window(p, q, wf, at);
    }
    if name_eq(name, "cast") {
        let e = parse_expr(p, q, 0)?;
        p.expect("AS")?;
        let decl = parse_type_name(p)?;
        p.expect_punct(b')')?;
        if is_over_clause(p) {
            return Err(Error::Sql(p.peek().off));
        }
        return Ok(scalar_call(
            q,
            Scalar::Cast(affinity_of(decl.as_bytes())),
            vec![e],
        ));
    }
    let args = arguments(p, q)?;
    if args.len() as u64 > MAX_CALL_ARGS {
        return Err(Error::ResourceLimit);
    }
    let scalar_id = parse_scalar_call(p, q, name, at, args)?;
    if is_over_clause(p) {
        return Err(Error::Sql(p.peek().off));
    }
    Ok(scalar_id)
}

pub fn parse_scalar_call(
    _p: &mut Parser<'_>,
    q: &mut Query,
    name: &str,
    at: u64,
    mut args: Vec<ExprId>,
) -> Result<ExprId, Error> {
    let n = args.len() as u64;
    if name_eq(name, "coalesce") && n >= 2 {
        return Ok(scalar_call(q, Scalar::Coalesce, args));
    }
    if name_eq(name, "ifnull") && n == 2 {
        return Ok(scalar_call(q, Scalar::Coalesce, args));
    }
    if name_eq(name, "nullif") && n == 2 {
        return Ok(scalar_call(q, Scalar::NullIf, args));
    }
    if name_eq(name, "iif") || name_eq(name, "if") {
        if n < 2 {
            return Err(Error::Sql(at));
        }
        if n % 2 == 0 {
            args.push(push_node(q, ExprKind::Lit(Val::Null)));
        }
        return Ok(scalar_call(q, Scalar::If, args));
    }
    if name_eq(name, "char") {
        return Ok(scalar_call(q, Scalar::Char, args));
    }
    if n == 1 {
        if name_eq(name, "length") {
            return Ok(scalar_call(q, Scalar::Length, args));
        }
        if name_eq(name, "octet_length") {
            return Ok(scalar_call(q, Scalar::Octets, args));
        }
        if name_eq(name, "typeof") {
            return Ok(scalar_call(q, Scalar::TypeOf, args));
        }
        if name_eq(name, "abs") {
            return Ok(scalar_call(q, Scalar::Abs, args));
        }
        if name_eq(name, "upper") {
            return Ok(scalar_call(q, Scalar::Upper, args));
        }
        if name_eq(name, "lower") {
            return Ok(scalar_call(q, Scalar::Lower, args));
        }
        if name_eq(name, "hex") {
            return Ok(scalar_call(q, Scalar::Hex, args));
        }
    }
    if let Some(f) = core_of(name) {
        if !core_arity(f, n) {
            return Err(Error::Sql(at));
        }
        if matches!(f, CoreFn::Likelihood) {
            let prob = q.exprs[args[1].raw as usize];
            let ok = prob.collate.is_none()
                && matches!(prob.kind, ExprKind::Lit(Val::Real(r)) if r >= 0.0 && r <= 1.0 && r.to_bits() != (1u64 << 63));
            if !ok {
                return Err(Error::Sql(at));
            }
        }
        return Ok(scalar_call(q, Scalar::Core(f), args));
    }
    if let Some(f) = date_of(name) {
        if !date_arity(f, n) {
            return Err(Error::Sql(at));
        }
        return Ok(scalar_call(q, Scalar::Date(f), args));
    }
    if let Some(f) = json_of(name) {
        if !json_arity(f, n) {
            return Err(Error::Sql(at));
        }
        return Ok(scalar_call(q, Scalar::Json(f), args));
    }
    if let Some(f) = math_of(name) {
        if !math_arity(f, n) {
            return Err(Error::Sql(at));
        }
        return Ok(scalar_call(q, Scalar::Math(f), args));
    }
    if n != 1 {
        return Err(Error::Sql(at));
    }
    Err(Error::Unsupported)
}

/// An unquoted expression head is not always a name. In particular,
/// keywords before `.*` don't go through the single-column parser.
pub fn stored_reference(b: &[u8], t: Token, call: bool) -> Result<(), Error> {
    if ddl_word_in(b, t, &DDL_NAME_WORDS)
        || (tok_is(b, t, "CAST") && !call)
        || tok_is(b, t, "RAISE")
    {
        return Err(Error::Sql(t.off));
    }
    if tok_is(b, t, "CURRENT_DATE")
        || tok_is(b, t, "CURRENT_TIME")
        || tok_is(b, t, "CURRENT_TIMESTAMP")
    {
        return Err(Error::Unsupported);
    };
    Ok(())
}

pub fn parse_primary(p: &mut Parser<'_>, q: &mut Query) -> Result<ExprId, Error> {
    let t = p.take();
    if is_param_sigil(p.b, t) {
        let id = parse_operand(p, q, t)?;
        p.parameter_uses += 1;
        q.parameter = Some(id);
        return Ok(id);
    }
    let b = p.b;
    if t.kind == TK_NUM {
        return parse_number(q, b, t);
    }
    if t.kind == TK_STR {
        let v = push_lit_bytes(&mut q.lits, span_text(b, t).as_bytes())?;
        return Ok(push_node(q, ExprKind::Lit(v)));
    }
    if t.kind == TK_BLOB {
        let v = decode_blob(&mut q.lits, &span_text(b, t), t.off)?;
        return Ok(push_node(q, ExprKind::Lit(v)));
    }
    if t.kind == TK_PUNCT {
        if tok_punct(b, t, b'(') {
            if p.word("SELECT") || p.word("WITH") || p.word("VALUES") {
                return parse_nested(p, q, SubqueryKind::ScalarValue);
            }
            let inner = parse_expr(p, q, 0)?;
            p.expect_punct(b')')?;
            return Ok(inner);
        }
        if tok_punct(b, t, b'-') {
            let inner = parse_expr(p, q, 11)?;
            match expr_neg_lit(q, inner) {
                Some(NegLit::Hex) => return Err(Error::Sql(t.off)),
                Some(NegLit::Dec) => return Ok(push_node(q, ExprKind::Lit(Val::Int(i64::MIN)))),
                Some(NegLit::PosZero) => return Ok(push_node(q, ExprKind::Lit(Val::Real(-0.0)))),
                None => {}
            }
            if q.exprs[inner.raw as usize].collate.is_none()
                && let ExprKind::Lit(v) = q.exprs[inner.raw as usize].kind
                && let Val::Int(i) = v
                && i != i64::MIN
            {
                return Ok(push_node(q, ExprKind::Lit(Val::Int(0 - i))));
            }
            return Ok(push_node(q, ExprKind::Neg(inner)));
        }
        if tok_punct(b, t, b'~') {
            let e = parse_expr(p, q, 11)?;
            return Ok(scalar_call(q, Scalar::BitNot, vec![e]));
        }
        if tok_punct(b, t, b'+') {
            let e = parse_expr(p, q, 11)?;
            return Ok(push_node(q, ExprKind::Positive(e)));
        }
        return Err(Error::Sql(t.off));
    }
    if !is_ident_token(t) {
        return Err(Error::Sql(t.off));
    }
    if tok_is(b, t, "NULL") {
        return Ok(push_node(q, ExprKind::Lit(Val::Null)));
    }
    if tok_is(b, t, "NOT") {
        let inner = parse_expr(p, q, 3)?;
        return Ok(push_node(q, ExprKind::Not(inner)));
    }
    if tok_is(b, t, "CURRENT_DATE") {
        return Ok(scalar_call(
            q,
            Scalar::Date(DateFn::CurrentDate),
            Vec::new(),
        ));
    }
    if tok_is(b, t, "CURRENT_TIME") {
        return Ok(scalar_call(
            q,
            Scalar::Date(DateFn::CurrentTime),
            Vec::new(),
        ));
    }
    if tok_is(b, t, "CURRENT_TIMESTAMP") {
        return Ok(scalar_call(
            q,
            Scalar::Date(DateFn::CurrentTimestamp),
            Vec::new(),
        ));
    }
    if tok_is(b, t, "CASE") {
        return parse_case(p, q);
    }
    if tok_is(b, t, "EXISTS") {
        p.expect_punct(b'(')?;
        return parse_nested(p, q, SubqueryKind::Exists);
    }
    if p.syntax != SyntaxUse::Direct {
        stored_reference(b, t, p.punct(b'('))?;
    }
    let name = span_text(b, t);
    if p.punct(b'.') {
        p.pos += 1;
        let second_tok = p.peek();
        let second = p.ident()?;
        if p.punct(b'.') {
            // `.Direct` skips the earlier keyword checks; the schema token follows
            // expression-head rules, while table and column tokens follow identifier rules.
            stored_reference(p.b, t, false)?;
            if ddl_word_in(p.b, second_tok, &DDL_NAME_WORDS) {
                return Err(Error::Sql(second_tok.off));
            }
            p.pos += 1;
            let third_tok = p.peek();
            let third = p.ident()?;
            if ddl_word_in(p.b, third_tok, &DDL_NAME_WORDS) {
                return Err(Error::Sql(third_tok.off));
            }
            if !name_eq(&name, "main") {
                return Err(Error::NotFound);
            }
            let qualifier = intern(q, &second);
            let span = intern(q, &third);
            let e = push_node(q, ExprKind::Name(span));
            q.exprs[e.raw as usize].qualifier = Some(qualifier);
            q.exprs[e.raw as usize].in_main = true;
            if p.syntax == SyntaxUse::Track {
                {
                    let t = p.toks[(p.pos - 3) as usize];
                    remember_token(q, p, TokenRole::Qualifier(e), t)
                }?;
                {
                    let t = p.toks[(p.pos - 1) as usize];
                    remember_token(q, p, TokenRole::Field(e), t)
                }?;
            }
            return Ok(e);
        }
        let qualifier = intern(q, &name);
        let span = intern(q, &second);
        let e = push_node(q, ExprKind::Name(span));
        q.exprs[e.raw as usize].qualifier = Some(qualifier);
        if p.syntax == SyntaxUse::Track {
            remember_token(q, p, TokenRole::Qualifier(e), t)?;
            {
                let t = p.toks[(p.pos - 1) as usize];
                remember_token(q, p, TokenRole::Field(e), t)
            }?;
        }
        return Ok(e);
    }
    if p.punct(b'(') {
        if t.kind == TK_QUOTED && name_eq(&name, "cast") {
            if p.syntax == SyntaxUse::StoredDefault {
                return parse_stored_call(p, q);
            }
            return Err(Error::Unsupported);
        }
        return parse_call(p, q, &name);
    }
    let span = intern(q, &name);
    let e = push_node(q, ExprKind::Name(span));
    if t.kind == TK_QUOTED {
        q.exprs[e.raw as usize].hint |= EXPR_HINT_QUOTED;
    }
    if p.syntax == SyntaxUse::Track {
        remember_token(q, p, TokenRole::Field(e), t)?;
    }
    Ok(e)
}

/// Returns extra wrapping '(' count when IN (...) directly encloses a single
/// SELECT/WITH/VALUES query (e.g. `x IN ((SELECT ...))`), or None for an expression list.
pub fn in_subquery_parens(p: &Parser<'_>) -> Result<Option<u64>, Error> {
    let mut extra: u64 = 0;
    while tok_punct(p.b, p.peek_at(extra), b'(') {
        extra += 1;
        if p.depth as u64 + extra >= MAX_EXPR_DEPTH as u64 {
            return Err(Error::Unsupported);
        }
    }
    if !p.word_at(extra, "SELECT") && !p.word_at(extra, "WITH") && !p.word_at(extra, "VALUES") {
        return Ok(None);
    }
    if extra == 0 {
        return Ok(Some(0));
    }
    let mut idx: u64 = p.pos + extra;
    let mut depth: u64 = 0;
    while idx < p.toks.len() as u64 {
        let t = p.toks[idx as usize];
        if tok_punct(p.b, t, b'(') {
            depth += 1;
        } else if tok_punct(p.b, t, b')') {
            if depth == 0 {
                break;
            }
            depth -= 1;
        }
        idx += 1;
    }
    for k in 0..(extra + 1) {
        if idx + k >= p.toks.len() as u64 || !tok_punct(p.b, p.toks[(idx + k) as usize], b')') {
            return Ok(None);
        }
    }
    Ok(Some(extra))
}

pub fn parse_in(
    p: &mut Parser<'_>,
    q: &mut Query,
    operand: ExprId,
    negated: bool,
) -> Result<ExprId, Error> {
    if !p.punct(b'(') {
        let (sql, base, _) = parse_bare_in_table(p)?;
        return Ok(push_subquery(
            q,
            sql,
            base,
            SubqueryKind::Membership(operand, negated),
            Vec::new(),
            p.seen_with,
        ));
    }
    p.pos += 1;
    if let Some(extra) = in_subquery_parens(p)? {
        p.pos += extra;
        let e = parse_nested(p, q, SubqueryKind::Membership(operand, negated))?;
        for _ in 0..extra {
            p.expect_punct(b')')?;
        }
        return Ok(e);
    }
    let args = arguments(p, q)?;
    let first = q.args.len() as u64 as u32;
    let count = args.len() as u64 as u32;
    heme_rt::append_move(&mut q.args, args);
    Ok(push_node(
        q,
        ExprKind::InList(InList {
            operand,
            first,
            count,
            negated,
        }),
    ))
}

pub fn paren_followed_by_word(b: &[u8], toks: &[Token], open_idx: u64, word: &str) -> bool {
    match find_matching_rparen(b, toks, open_idx) {
        Some(close) => close + 1 < toks.len() as u64 && tok_is(b, toks[(close + 1) as usize], word),
        None => false,
    }
}

pub fn find_matching_rparen(b: &[u8], toks: &[Token], open_idx: u64) -> Option<u64> {
    if open_idx >= toks.len() as u64 || !tok_punct(b, toks[open_idx as usize], b'(') {
        return None;
    }
    let mut depth: u64 = 0;
    let mut i = open_idx;
    while i < toks.len() as u64 {
        let t = toks[i as usize];
        if tok_punct(b, t, b'(') {
            depth += 1;
        } else if tok_punct(b, t, b')') {
            if depth == 1 {
                return Some(i);
            }
            depth -= 1;
        }
        i += 1;
    }
    None
}

/// If `toks[start]` starts a parenthesized row value `(e1, e2, ...)` (possibly
/// wrapped in redundant matching outer parens like `((e1, e2))`), return the
/// count of redundant outer paren pairs. Pure token lookahead, no side effects.
pub fn paren_row_unwrap(b: &[u8], toks: &[Token], start: u64) -> Option<u64> {
    let mut extra: u64 = 0;
    let mut cur = start;
    while extra < MAX_EXPR_DEPTH as u64 {
        let Some(close) = find_matching_rparen(b, toks, cur) else {
            return None;
        };
        if cur + 1 >= close {
            return None;
        }
        let inner = toks[(cur + 1) as usize];
        if inner.kind == TK_IDENT
            && (tok_is(b, inner, "SELECT")
                || tok_is(b, inner, "WITH")
                || tok_is(b, inner, "VALUES"))
        {
            return None;
        }
        if tok_punct(b, inner, b'(') && find_matching_rparen(b, toks, cur + 1) == Some(close - 1) {
            cur += 1;
            extra += 1;
            continue;
        }
        let mut depth: u64 = 0;
        let mut i: u64 = cur + 1;
        while i < close {
            let t = toks[i as usize];
            if tok_punct(b, t, b'(') {
                depth += 1;
            } else if tok_punct(b, t, b')') {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            } else if depth == 0 && tok_punct(b, t, b',') {
                return Some(extra);
            }
            i += 1;
        }
        return None;
    }
    None
}

pub fn is_select_proj_end(b: &[u8], t: Token) -> bool {
    if t.kind != TK_IDENT {
        return false;
    }
    tok_is(b, t, "FROM")
        || tok_is(b, t, "WHERE")
        || tok_is(b, t, "GROUP")
        || tok_is(b, t, "HAVING")
        || tok_is(b, t, "ORDER")
        || tok_is(b, t, "LIMIT")
        || tok_is(b, t, "UNION")
        || tok_is(b, t, "INTERSECT")
        || tok_is(b, t, "EXCEPT")
        || tok_is(b, t, "WINDOW")
}

pub const SUB_NONE: u8 = 0;

pub const SUB_ONE: u8 = 1;

pub const SUB_STAR_WHERE: u8 = 2;

pub const SUB_STAR: u8 = 3;

pub const SUB_MULTI: u8 = 4;

/// Classify a subquery body `toks[start..close]`: `SUB_NONE` = not a subquery,
/// `SUB_ONE` = definitely 1-column (no comma or wildcard `*`),
/// `SUB_STAR_WHERE` = wildcard `*` with `WHERE`,
/// `SUB_STAR` = unguarded wildcard `*`, `SUB_MULTI` = definitely multi-column.
pub fn subquery_multi_at(b: &[u8], toks: &[Token], start: u64, close: u64) -> u8 {
    let mut i = start;
    if i < close && tok_is(b, toks[i as usize], "WITH") {
        i += 1;
        if i < close && tok_is(b, toks[i as usize], "RECURSIVE") {
            i += 1;
        }
        loop {
            if i >= close || !is_ident_token(toks[i as usize]) {
                return SUB_ONE;
            }
            i += 1;
            if i < close && tok_punct(b, toks[i as usize], b'(') {
                let Some(c) = find_matching_rparen(b, toks, i) else {
                    return SUB_ONE;
                };
                i = c + 1;
            }
            if i >= close || !tok_is(b, toks[i as usize], "AS") {
                return SUB_ONE;
            }
            i += 1;
            if i < close && tok_is(b, toks[i as usize], "NOT") {
                i += 1;
            }
            if i < close && tok_is(b, toks[i as usize], "MATERIALIZED") {
                i += 1;
            }
            let Some(body_end) = find_matching_rparen(b, toks, i) else {
                return SUB_ONE;
            };
            i = body_end + 1;
            if i < close && tok_punct(b, toks[i as usize], b',') {
                i += 1;
            } else {
                break;
            }
        }
    }
    if i >= close {
        return SUB_NONE;
    }
    if tok_is(b, toks[i as usize], "VALUES") {
        i += 1;
        let Some(vc) = find_matching_rparen(b, toks, i) else {
            return SUB_ONE;
        };
        let mut depth: u64 = 0;
        let mut k: u64 = i + 1;
        while k < vc {
            if tok_punct(b, toks[k as usize], b'(') {
                depth += 1;
            } else if tok_punct(b, toks[k as usize], b')') {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            } else if depth == 0 && tok_punct(b, toks[k as usize], b',') {
                return SUB_MULTI;
            }
            k += 1;
        }
        return SUB_ONE;
    }
    if !tok_is(b, toks[i as usize], "SELECT") {
        return SUB_NONE;
    }
    i += 1;
    if i < close && (tok_is(b, toks[i as usize], "DISTINCT") || tok_is(b, toks[i as usize], "ALL"))
    {
        i += 1;
    }
    let proj_start = i;
    let mut depth: u64 = 0;
    let mut saw_star = false;
    while i < close {
        let t = toks[i as usize];
        if tok_punct(b, t, b'(') {
            depth += 1;
        } else if tok_punct(b, t, b')') {
            if depth == 0 {
                break;
            }
            depth -= 1;
        } else if depth == 0 {
            if tok_punct(b, t, b',') {
                return SUB_MULTI;
            }
            // Only a bare leading `*` or `qual.*` is a wildcard, never binary multiply.
            if tok_punct(b, t, b'*')
                && (i == proj_start || tok_punct(b, toks[(i - 1) as usize], b'.'))
            {
                saw_star = true;
            }
            if is_select_proj_end(b, t) {
                break;
            }
        }
        i += 1;
    }
    if !saw_star {
        return SUB_ONE;
    }
    while i < close {
        let t = toks[i as usize];
        if tok_punct(b, t, b'(') {
            depth += 1;
        } else if tok_punct(b, t, b')') {
            if depth == 0 {
                break;
            }
            depth -= 1;
        } else if depth == 0 && tok_is(b, t, "WHERE") {
            return SUB_STAR_WHERE;
        }
        i += 1;
    }
    SUB_STAR
}

pub fn cmp_op_prec(op: u8) -> u8 {
    if op == CMP_IS || op == CMP_IS_NOT || op == ROW_OP_BETWEEN {
        4
    } else {
        unprec(op)
    }
}

pub fn token_tighter_than(b: &[u8], t: Token, op_prec: u8) -> bool {
    if t.kind == TK_END {
        return false;
    }
    if tok_is(b, t, "COLLATE") {
        return true;
    }
    let op = punct_op(b, t);
    op != 0 && unprec(op) > op_prec
}

pub fn reject_tighter_rhs(p: &Parser<'_>, op_prec: u8) -> Result<(), Error> {
    let t = p.peek();
    if token_tighter_than(p.b, t, op_prec) {
        return Err(Error::Sql(t.off));
    };
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct ParenSubInfo {
    pub multi: u8,
    pub extra: u64,
    pub after: u64,
}

pub fn paren_subquery_info(b: &[u8], toks: &[Token], start: u64) -> ParenSubInfo {
    let Some(outer_close) = find_matching_rparen(b, toks, start) else {
        return ParenSubInfo {
            multi: 0,
            extra: 0,
            after: start,
        };
    };
    let mut extra: u64 = 0;
    let mut cur = start;
    let mut close = outer_close;
    while extra < MAX_EXPR_DEPTH as u64 {
        if cur + 1 >= close {
            return ParenSubInfo {
                multi: 0,
                extra: 0,
                after: start,
            };
        }
        let inner = toks[(cur + 1) as usize];
        if inner.kind == TK_IDENT
            && (tok_is(b, inner, "SELECT")
                || tok_is(b, inner, "WITH")
                || tok_is(b, inner, "VALUES"))
        {
            let m = subquery_multi_at(b, toks, cur + 1, close);
            return ParenSubInfo {
                multi: m,
                extra,
                after: outer_close + 1,
            };
        }
        if tok_punct(b, inner, b'(') && find_matching_rparen(b, toks, cur + 1) == Some(close - 1) {
            cur += 1;
            close -= 1;
            extra += 1;
            continue;
        }
        return ParenSubInfo {
            multi: 0,
            extra: 0,
            after: start,
        };
    }
    ParenSubInfo {
        multi: 0,
        extra: 0,
        after: start,
    }
}

pub fn parse_row_tuple(p: &mut Parser<'_>, q: &mut Query) -> Result<Vec<ExprId>, Error> {
    let at = p.peek().off;
    let Some(extra) = paren_row_unwrap(p.b, &p.toks, p.pos) else {
        return Err(Error::Sql(at));
    };
    if p.depth as u64 + extra + 1 >= MAX_EXPR_DEPTH as u64 {
        return Err(Error::Unsupported);
    }
    p.depth += (extra + 1) as u32;
    p.pos += extra + 1;
    let elems = arguments(p, q)?;
    for _ in 0..extra {
        p.expect_punct(b')')?;
    }
    p.depth -= (extra + 1) as u32;
    if elems.len() < 2 {
        return Err(Error::Sql(at));
    }
    Ok(elems)
}

#[derive(Debug)]
pub struct RawSub {
    pub sql: Str,
    pub base: Option<u64>,
    pub uses: Vec<SlotUse>,
    pub at: u32,
    pub after_with: bool,
}

pub fn parse_raw_sub(p: &mut Parser<'_>, extra: u64) -> Result<RawSub, Error> {
    let at = p.peek().off as u32;
    if p.depth as u64 + extra >= MAX_EXPR_DEPTH as u64 {
        return Err(Error::Unsupported);
    }
    p.pos += extra + 1;
    let base = {
        let off = p.peek().off;
        fragment_base(p, off)
    };
    let after_with = p.seen_with;
    let sql = p.nested()?;
    let mut uses: Vec<SlotUse> = Vec::new();
    if let Some(src) = p.slots {
        for &use_ in src.uses.iter() {
            uses.push(use_);
        }
    }
    for _ in 0..extra {
        p.expect_punct(b')')?;
    }
    Ok(RawSub {
        sql,
        base,
        uses,
        at,
        after_with,
    })
}

#[derive(Clone, Copy, Debug)]
pub struct RowSubSpec {
    pub first: u32,
    pub count: u32,
    pub op: u8,
    pub negated: bool,
    pub swapped: bool,
    pub pair: u8,
    pub arms: u32,
}

pub fn push_row_sub(q: &mut Query, raw: RawSub, first_probe: ExprId, spec: RowSubSpec) -> ExprId {
    let target = push_subquery(
        q,
        raw.sql,
        raw.base,
        SubqueryKind::Membership(first_probe, spec.negated),
        raw.uses,
        raw.after_with,
    );
    let i: u64 = q.subqueries.len() as u64 - 1;
    q.subqueries[i as usize].row_first = spec.first;
    q.subqueries[i as usize].row_count = spec.count;
    q.subqueries[i as usize].row_op = spec.op;
    q.subqueries[i as usize].row_swapped = spec.swapped;
    q.subqueries[i as usize].row_pair = spec.pair;
    q.subqueries[i as usize].row_arms = spec.arms;
    q.subqueries[i as usize].row_at = raw.at;
    target
}

pub fn parse_bare_in_table(p: &mut Parser<'_>) -> Result<(Str, Option<u64>, u32), Error> {
    let first = p.peek();
    let name = p.ident()?;
    if first.kind == TK_IDENT && ddl_word_in(p.b, first, &DDL_NAME_WORDS) {
        return Err(Error::Sql(first.off));
    }
    let mut last = first;
    if p.punct(b'.') {
        if !name_eq(&name, "main") {
            return Err(Error::Unsupported);
        }
        p.pos += 1;
        last = p.peek();
        let _ = p.ident()?;
        if last.kind == TK_IDENT && ddl_word_in(p.b, last, &DDL_NAME_WORDS) {
            return Err(Error::Sql(last.off));
        }
    }
    if p.punct(b'(') {
        return Err(Error::Unsupported);
    }
    let raw = raw_text(
        p.b,
        Token {
            kind: TK_IDENT,
            off: first.off,
            len: tok_after(last) - first.off,
        },
    );
    let base = if p.syntax == SyntaxUse::Track {
        match fragment_base(p, first.off) {
            Some(b) => {
                if b >= 14 {
                    Some(b - 14)
                } else {
                    return Err(Error::Corrupt);
                }
            }
            None => None,
        }
    } else {
        None
    };
    Ok((
        heme_rt::text(&[&"SELECT * FROM ", &raw]),
        base,
        first.off as u32,
    ))
}

pub fn parse_row_cmp_rhs(
    p: &mut Parser<'_>,
    q: &mut Query,
    lhs: Vec<ExprId>,
    op: u8,
) -> Result<ExprId, Error> {
    let w = lhs.len() as u64 as u32;
    let fp = lhs[0];
    let rat = p.peek().off;
    let op_prec = cmp_op_prec(op);
    if paren_row_unwrap(p.b, &p.toks, p.pos).is_some() {
        let rhs = parse_row_tuple(p, q)?;
        if rhs.len() as u64 != w as u64 {
            return Err(Error::Sql(rat));
        }
        reject_tighter_rhs(p, op_prec)?;
        let first = q.args.len() as u64 as u32;
        heme_rt::append_move(&mut q.args, lhs);
        heme_rt::append_move(&mut q.args, rhs);
        return Ok(push_row_test(q, fp, first, w, TestKind::RowListCmp(op)));
    }
    let info = paren_subquery_info(p.b, &p.toks, p.pos);
    if info.multi != SUB_NONE {
        let raw = parse_raw_sub(p, info.extra)?;
        reject_tighter_rhs(p, op_prec)?;
        let first = q.args.len() as u64 as u32;
        heme_rt::append_move(&mut q.args, lhs);
        return Ok(push_row_sub(
            q,
            raw,
            fp,
            RowSubSpec {
                first,
                count: w,
                op,
                negated: false,
                swapped: false,
                pair: 0,
                arms: 0,
            },
        ));
    }
    Err(Error::Sql(rat))
}

pub fn parse_row_in_rhs(
    p: &mut Parser<'_>,
    q: &mut Query,
    lhs: Vec<ExprId>,
    negated: bool,
    at: u64,
) -> Result<ExprId, Error> {
    let w = lhs.len() as u64 as u32;
    let fp = lhs[0];
    if !p.punct(b'(') {
        let (sql, base, _) = parse_bare_in_table(p)?;
        let first = q.args.len() as u64 as u32;
        heme_rt::append_move(&mut q.args, lhs);
        return Ok(push_row_sub(
            q,
            RawSub {
                sql,
                base,
                uses: Vec::new(),
                at: at as u32,
                after_with: p.seen_with,
            },
            fp,
            RowSubSpec {
                first,
                count: w,
                negated,
                op: 0,
                swapped: false,
                pair: 0,
                arms: 0,
            },
        ));
    }
    p.pos += 1;
    if let Some(extra) = in_subquery_parens(p)? {
        p.pos += extra;
        let base = {
            let off = p.peek().off;
            fragment_base(p, off)
        };
        let after_with = p.seen_with;
        let sql = p.nested()?;
        let mut uses: Vec<SlotUse> = Vec::new();
        if let Some(src) = p.slots {
            for &use_ in src.uses.iter() {
                uses.push(use_);
            }
        }
        for _ in 0..extra {
            p.expect_punct(b')')?;
        }
        let first = q.args.len() as u64 as u32;
        heme_rt::append_move(&mut q.args, lhs);
        return Ok(push_row_sub(
            q,
            RawSub {
                sql,
                base,
                uses,
                at: at as u32,
                after_with,
            },
            fp,
            RowSubSpec {
                first,
                count: w,
                negated,
                op: 0,
                swapped: false,
                pair: 0,
                arms: 0,
            },
        ));
    }
    if p.punct(b')') {
        p.pos += 1;
        let first = q.args.len() as u64 as u32;
        heme_rt::append_move(&mut q.args, lhs);
        return Ok(push_row_test(
            q,
            fp,
            first,
            w,
            TestKind::RowListIn(negated, 0),
        ));
    }
    let mut all = lhs;
    let mut rows: u32 = 0;
    loop {
        let item_at = p.peek().off;
        if paren_row_unwrap(p.b, &p.toks, p.pos).is_none() {
            return Err(Error::Sql(item_at));
        }
        let tup = parse_row_tuple(p, q)?;
        if tup.len() as u64 != w as u64 {
            return Err(Error::Sql(item_at));
        }
        heme_rt::append_move(&mut all, tup);
        rows += 1;
        if p.punct(b',') {
            p.pos += 1;
        } else {
            break;
        }
    }
    p.expect_punct(b')')?;
    let first = q.args.len() as u64 as u32;
    heme_rt::append_move(&mut q.args, all);
    // Keep rows == 1 as RowListIn so explicit COLLATE propagation matches SQLite
    // (LHS-only, never RHS), while eval_row_set still compares 1-element IN with `=`.
    Ok(push_row_test(
        q,
        fp,
        first,
        w,
        TestKind::RowListIn(negated, rows),
    ))
}

/// Classify a subquery lower bound of a row-value `BETWEEN`:
/// definitely 1-column subqueries (or missing `AND` / non-row upper bounds) fail
/// with `Error.Sql`; plausible multi-column bounds fail with `Error.Unsupported`.
pub fn fail_row_between_sub_lo(
    p: &Parser<'_>,
    lo_pos: u64,
    lo_info: ParenSubInfo,
) -> Result<(), Error> {
    let lo_at = p.toks[lo_pos as usize].off;
    if lo_info.multi < SUB_STAR_WHERE {
        return Err(Error::Sql(lo_at));
    }
    let n = p.toks.len() as u64;
    if lo_info.after >= n || !tok_is(p.b, p.toks[lo_info.after as usize], "AND") {
        let at: u64 = if lo_info.after < n {
            p.toks[lo_info.after as usize].off
        } else {
            lo_at
        };
        return Err(Error::Sql(at));
    }
    let hi_pos: u64 = lo_info.after + 1;
    if hi_pos >= n {
        return Err(Error::Sql(lo_at));
    }
    if paren_row_unwrap(p.b, &p.toks, hi_pos).is_some() {
        return Err(Error::Unsupported);
    }
    if paren_subquery_info(p.b, &p.toks, hi_pos).multi >= SUB_STAR_WHERE {
        return Err(Error::Unsupported);
    }
    Err(Error::Sql(p.toks[hi_pos as usize].off))
}

pub fn parse_row_expr(
    p: &mut Parser<'_>,
    q: &mut Query,
    min_prec: u8,
    at: u64,
) -> Result<ExprId, Error> {
    let lhs = parse_row_tuple(p, q)?;
    let w = lhs.len() as u64 as u32;
    let fp = lhs[0];
    if p.word("COLLATE") {
        return Err(Error::Sql(p.peek().off));
    }
    if min_prec <= 4 {
        if p.consume("IS") {
            let mut negated = p.consume("NOT");
            if p.consume("DISTINCT") {
                p.expect("FROM")?;
                negated = !negated;
            }
            if p.word("NULL") {
                return Err(Error::Sql(p.peek().off));
            }
            return parse_row_cmp_rhs(p, q, lhs, if negated { CMP_IS_NOT } else { CMP_IS });
        }
        let negated = p.word("NOT") && (p.word_at(1, "IN") || p.word_at(1, "BETWEEN"));
        if negated {
            p.pos += 1;
        }
        if p.consume("IN") {
            return parse_row_in_rhs(p, q, lhs, negated, at);
        }
        if p.consume("BETWEEN") {
            let lo_at = p.peek().off;
            if paren_row_unwrap(p.b, &p.toks, p.pos).is_none() {
                let lo_info = paren_subquery_info(p.b, &p.toks, p.pos);
                if lo_info.multi != SUB_NONE {
                    {
                        let lo_pos = p.pos;
                        fail_row_between_sub_lo(p, lo_pos, lo_info)
                    }?;
                }
                return Err(Error::Sql(lo_at));
            }
            let lo = parse_row_tuple(p, q)?;
            if lo.len() as u64 != w as u64 {
                return Err(Error::Sql(lo_at));
            }
            reject_tighter_rhs(p, 4)?;
            p.expect("AND")?;
            let hi_at = p.peek().off;
            if paren_row_unwrap(p.b, &p.toks, p.pos).is_none() {
                if paren_subquery_info(p.b, &p.toks, p.pos).multi >= SUB_STAR_WHERE {
                    return Err(Error::Unsupported);
                }
                return Err(Error::Sql(hi_at));
            }
            let hi = parse_row_tuple(p, q)?;
            if hi.len() as u64 != w as u64 {
                return Err(Error::Sql(hi_at));
            }
            reject_tighter_rhs(p, 4)?;
            let first = q.args.len() as u64 as u32;
            heme_rt::append_move(&mut q.args, lhs);
            heme_rt::append_move(&mut q.args, lo);
            heme_rt::append_move(&mut q.args, hi);
            return Ok(push_row_test(
                q,
                fp,
                first,
                w,
                TestKind::RowListBetween(negated),
            ));
        }
    }
    let op = punct_op(p.b, p.peek());
    if op >= CMP_EQ && op <= CMP_GE && unprec(op) >= min_prec {
        p.pos += 1;
        return parse_row_cmp_rhs(p, q, lhs, op);
    }
    Err(Error::Sql(at))
}

pub fn try_parse_subquery_row_expr(
    p: &mut Parser<'_>,
    q: &mut Query,
    min_prec: u8,
) -> Result<Option<ExprId>, Error> {
    let info = paren_subquery_info(p.b, &p.toks, p.pos);
    if info.multi == 0 {
        return Ok(None);
    }
    let n = p.toks.len() as u64;
    let after = info.after;
    if after >= n {
        return Ok(None);
    }
    let t = p.toks[after as usize];
    if min_prec <= 4 && tok_is(p.b, t, "IS") {
        let mut neg = false;
        let mut rp: u64 = after + 1;
        if rp < n && tok_is(p.b, p.toks[rp as usize], "NOT") {
            neg = true;
            rp += 1;
        }
        if rp < n && tok_is(p.b, p.toks[rp as usize], "DISTINCT") {
            rp += 1;
            if rp >= n || !tok_is(p.b, p.toks[rp as usize], "FROM") {
                return Ok(None);
            }
            rp += 1;
            neg = !neg;
        }
        if rp >= n || tok_is(p.b, p.toks[rp as usize], "NULL") {
            return Ok(None);
        }
        let op: u8 = if neg { CMP_IS_NOT } else { CMP_IS };
        return finish_subquery_row_cmp(p, q, info, op, rp);
    }
    let op = punct_op(p.b, t);
    if op >= CMP_EQ && op <= CMP_GE && unprec(op) >= min_prec {
        return finish_subquery_row_cmp(p, q, info, op, after + 1);
    }
    if min_prec <= 4 {
        let neg = tok_is(p.b, t, "NOT");
        let kw_pos: u64 = if neg { after + 1 } else { after };
        if kw_pos >= n {
            return Ok(None);
        }
        let kw = p.toks[kw_pos as usize];
        if info.multi >= SUB_STAR && tok_is(p.b, kw, "IN") {
            let rp: u64 = kw_pos + 1;
            if rp >= n {
                return Ok(None);
            }
            let rinfo = paren_subquery_info(p.b, &p.toks, rp);
            if rinfo.multi != SUB_NONE {
                if info.multi == SUB_MULTI || rinfo.multi >= SUB_STAR {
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
                            swapped: neg,
                            pair: 2,
                            count: 0,
                            op: 0,
                            negated: false,
                            arms: 0,
                        },
                    )));
                }
                return Ok(None);
            }
            if !tok_punct(p.b, p.toks[rp as usize], b'(') {
                let lraw = parse_raw_sub(p, info.extra)?;
                p.pos = rp;
                let (sql, base, rat) = parse_bare_in_table(p)?;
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
                    RawSub {
                        sql,
                        base,
                        uses: Vec::new(),
                        at: rat,
                        after_with: p.seen_with,
                    },
                    d2,
                    RowSubSpec {
                        first: ltarget.raw,
                        swapped: neg,
                        pair: 2,
                        count: 0,
                        op: 0,
                        negated: false,
                        arms: 0,
                    },
                )));
            }
            return Ok(None);
        }
        if tok_is(p.b, kw, "BETWEEN") {
            let lo_pos: u64 = kw_pos + 1;
            if info.multi == SUB_MULTI && lo_pos < n {
                let lo_info = paren_subquery_info(p.b, &p.toks, lo_pos);
                if lo_info.multi != SUB_NONE {
                    fail_row_between_sub_lo(p, lo_pos, lo_info)?;
                }
            }
            if paren_row_unwrap(p.b, &p.toks, lo_pos).is_some()
                && (info.multi == SUB_MULTI || paren_followed_by_word(p.b, &p.toks, lo_pos, "AND"))
            {
                let raw = parse_raw_sub(p, info.extra)?;
                p.pos = lo_pos;
                let lo = parse_row_tuple(p, q)?;
                reject_tighter_rhs(p, 4)?;
                p.expect("AND")?;
                let hi_at = p.peek().off;
                if paren_row_unwrap(p.b, &p.toks, p.pos).is_none() {
                    if paren_subquery_info(p.b, &p.toks, p.pos).multi >= SUB_STAR_WHERE {
                        return Err(Error::Unsupported);
                    }
                    return Err(Error::Sql(hi_at));
                }
                let hi = parse_row_tuple(p, q)?;
                if hi.len() != lo.len() {
                    return Err(Error::Sql(hi_at));
                }
                reject_tighter_rhs(p, 4)?;
                let w = lo.len() as u64 as u32;
                let fp = lo[0];
                let first = q.args.len() as u64 as u32;
                heme_rt::append_move(&mut q.args, lo);
                heme_rt::append_move(&mut q.args, hi);
                return Ok(Some(push_row_sub(
                    q,
                    raw,
                    fp,
                    RowSubSpec {
                        first,
                        count: w,
                        op: ROW_OP_BETWEEN,
                        swapped: neg,
                        negated: false,
                        pair: 0,
                        arms: 0,
                    },
                )));
            }
        }
    }
    Ok(None)
}
