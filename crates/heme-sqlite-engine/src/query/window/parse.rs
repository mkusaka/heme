use crate::*;

pub const MAX_WINDOW_DEFS: u64 = 128;

pub const MAX_WINDOW_EXPRS: u64 = 512;

/// Built-in SQLite window function kind, plus `.Agg` for aggregate functions with `OVER`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinFunc {
    Agg,
    RowNumber,
    Rank,
    DenseRank,
    PercentRank,
    CumeDist,
    Ntile,
    Lag,
    Lead,
    FirstValue,
    LastValue,
    NthValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinFrameUnit {
    Range,
    Rows,
    Groups,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinBoundKind {
    UnboundedPreceding,
    Preceding,
    CurrentRow,
    Following,
    UnboundedFollowing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WinBound {
    pub kind: WinBoundKind,
    pub expr: Option<ExprId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinExclude {
    Omitted,
    NoOthers,
    CurrentRow,
    Group,
    Ties,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WinFrame {
    pub unit: WinFrameUnit,
    pub start: WinBound,
    pub end: WinBound,
    pub exclude: WinExclude,
}

/// Reusable window definition: either a named `WINDOW w AS (...)` or an inline `OVER (...)`.
/// `part_first`/`part_count` index into `Query.win_parts`; `ord_first`/`ord_count` index into
/// `Query.win_orders` (with `is_ord = false`, since bare integers are constants inside `OVER`).
#[derive(Clone, Debug)]
pub struct WinSpec {
    pub base_name: Option<StrSpan>,
    pub part_first: u32,
    pub part_count: u32,
    pub ord_first: u32,
    pub ord_count: u32,
    pub frame: Option<WinFrame>,
    pub at: u32,
}

/// One named entry in a `SELECT ... WINDOW name AS (...)` clause.
#[derive(Clone, Debug)]
pub struct WinDef {
    pub name: StrSpan,
    pub spec: WinSpec,
    pub at: u32,
    pub expr_start: u32,
    pub expr_end: u32,
}

/// One window function invocation `fn(...) [FILTER (...)] OVER (spec | ref_name)`.
#[derive(Clone, Debug)]
pub struct WinExpr {
    pub func: WinFunc,
    pub agg: AggArg,
    pub arg0: Option<ExprId>,
    pub arg1: Option<ExprId>,
    pub arg2: Option<ExprId>,
    pub ref_name: Option<StrSpan>,
    pub spec: WinSpec,
    pub at: u32,
    pub node: ExprId,
}

#[inline]
pub fn has_win(q: &Query) -> bool {
    !q.windows.is_empty()
}

#[inline]
pub fn has_win_syntax(q: &Query) -> bool {
    !q.windows.is_empty() || !q.window_defs.is_empty()
}

pub fn win_fn_of(name: &str) -> Option<WinFunc> {
    if name_eq(name, "row_number") {
        return Some(WinFunc::RowNumber);
    }
    if name_eq(name, "rank") {
        return Some(WinFunc::Rank);
    }
    if name_eq(name, "dense_rank") {
        return Some(WinFunc::DenseRank);
    }
    if name_eq(name, "percent_rank") {
        return Some(WinFunc::PercentRank);
    }
    if name_eq(name, "cume_dist") {
        return Some(WinFunc::CumeDist);
    }
    if name_eq(name, "ntile") {
        return Some(WinFunc::Ntile);
    }
    if name_eq(name, "lag") {
        return Some(WinFunc::Lag);
    }
    if name_eq(name, "lead") {
        return Some(WinFunc::Lead);
    }
    if name_eq(name, "first_value") {
        return Some(WinFunc::FirstValue);
    }
    if name_eq(name, "last_value") {
        return Some(WinFunc::LastValue);
    }
    if name_eq(name, "nth_value") {
        return Some(WinFunc::NthValue);
    }
    None
}

pub fn win_fn_arity(f: WinFunc, n: u64) -> bool {
    match f {
        WinFunc::RowNumber
        | WinFunc::Rank
        | WinFunc::DenseRank
        | WinFunc::PercentRank
        | WinFunc::CumeDist => n == 0,
        WinFunc::Ntile | WinFunc::FirstValue | WinFunc::LastValue => n == 1,
        WinFunc::NthValue => n == 2,
        WinFunc::Lag | WinFunc::Lead => n >= 1 && n <= 3,
        WinFunc::Agg => false,
    }
}

/// True when `t` is a valid base-window name token inside `OVER (base ...)`
/// (quoted identifier, string literal, or unquoted word outside `DDL_NAME_WORDS`).
pub fn is_win_base_token(b: &[u8], t: Token) -> bool {
    t.kind == TK_QUOTED
        || t.kind == TK_STR
        || (t.kind == TK_IDENT && !ddl_word_in(b, t, &DDL_NAME_WORDS))
}

/// True when `t` is a valid window name token after `OVER` or `WINDOW`
/// (SQLite also rejects unquoted `FILTER` and `INDEXED` there).
pub fn is_win_name_token(b: &[u8], t: Token) -> bool {
    is_win_base_token(b, t) && !tok_is(b, t, "FILTER") && !tok_is(b, t, "INDEXED")
}

/// True when `p` sits on `OVER` introducing `OVER (...)` or `OVER window_name`
/// rather than an unquoted column alias (e.g. `SELECT count(*) OVER FROM t`).
pub fn is_over_clause(p: &Parser<'_>) -> bool {
    if !p.word("OVER") {
        return false;
    }
    let next = p.peek_at(1);
    tok_punct(p.b, next, b'(') || is_win_base_token(p.b, next)
}

/// True when `p` sits on `WINDOW name AS (` so `parse_alias` does not consume `WINDOW`
/// as an alias while still permitting `SELECT 1 WINDOW FROM t`.
pub fn is_window_clause(p: &Parser<'_>) -> bool {
    p.word("WINDOW")
        && is_win_base_token(p.b, p.peek_at(1))
        && p.word_at(2, "AS")
        && tok_punct(p.b, p.peek_at(3), b'(')
}

pub fn parse_win_bound(p: &mut Parser<'_>, q: &mut Query) -> Result<(WinBound, u64), Error> {
    let at = p.peek().off;
    if p.consume("UNBOUNDED") {
        if p.consume("PRECEDING") {
            return Ok((
                WinBound {
                    kind: WinBoundKind::UnboundedPreceding,
                    expr: None,
                },
                at,
            ));
        }
        p.expect("FOLLOWING")?;
        return Ok((
            WinBound {
                kind: WinBoundKind::UnboundedFollowing,
                expr: None,
            },
            at,
        ));
    }
    if p.consume("CURRENT") {
        p.expect("ROW")?;
        return Ok((
            WinBound {
                kind: WinBoundKind::CurrentRow,
                expr: None,
            },
            at,
        ));
    }
    let e = parse_expr(p, q, 0)?;
    if p.consume("PRECEDING") {
        return Ok((
            WinBound {
                kind: WinBoundKind::Preceding,
                expr: Some(e),
            },
            at,
        ));
    }
    p.expect("FOLLOWING")?;
    Ok((
        WinBound {
            kind: WinBoundKind::Following,
            expr: Some(e),
        },
        at,
    ))
}

pub fn parse_win_frame(
    p: &mut Parser<'_>,
    q: &mut Query,
    unit: WinFrameUnit,
) -> Result<WinFrame, Error> {
    let start: WinBound;
    let mut end = WinBound {
        kind: WinBoundKind::CurrentRow,
        expr: None,
    };
    if p.consume("BETWEEN") {
        let (s, sat) = parse_win_bound(p, q)?;
        p.expect("AND")?;
        let (e, eat) = parse_win_bound(p, q)?;
        if matches!(s.kind, WinBoundKind::UnboundedFollowing) {
            return Err(Error::Sql(sat));
        }
        if matches!(e.kind, WinBoundKind::UnboundedPreceding) {
            return Err(Error::Sql(eat));
        }
        if matches!(s.kind, WinBoundKind::CurrentRow) && matches!(e.kind, WinBoundKind::Preceding) {
            return Err(Error::Sql(eat));
        }
        if matches!(s.kind, WinBoundKind::Following)
            && matches!(e.kind, WinBoundKind::Preceding | WinBoundKind::CurrentRow)
        {
            return Err(Error::Sql(eat));
        }
        start = s;
        end = e;
    } else {
        let (s, sat) = parse_win_bound(p, q)?;
        if matches!(
            s.kind,
            WinBoundKind::UnboundedFollowing | WinBoundKind::Following
        ) {
            return Err(Error::Sql(sat));
        }
        start = s;
    }
    let mut exclude: WinExclude = WinExclude::Omitted;
    if p.consume("EXCLUDE") {
        if p.consume("CURRENT") {
            p.expect("ROW")?;
            exclude = WinExclude::CurrentRow;
        } else if p.consume("GROUP") {
            exclude = WinExclude::Group;
        } else if p.consume("TIES") {
            exclude = WinExclude::Ties;
        } else {
            p.expect("NO")?;
            p.expect("OTHERS")?;
            exclude = WinExclude::NoOthers;
        }
    }
    Ok(WinFrame {
        unit,
        start,
        end,
        exclude,
    })
}

pub fn parse_window_spec(p: &mut Parser<'_>, q: &mut Query, at: u64) -> Result<WinSpec, Error> {
    let mut spec = WinSpec {
        at: at as u32,
        base_name: None,
        part_first: 0,
        part_count: 0,
        ord_first: 0,
        ord_count: 0,
        frame: None,
    };
    if !p.word("PARTITION")
        && !p.word("ORDER")
        && !p.word("ROWS")
        && !p.word("RANGE")
        && !p.word("GROUPS")
        && !p.punct(b')')
    {
        let bt = p.peek();
        if !is_win_base_token(p.b, bt) {
            return Err(Error::Sql(bt.off));
        }
        p.pos += 1;
        // SQLite compares window names by raw unstripped token spelling (case-insensitively).
        spec.base_name = Some(intern(q, &raw_text(p.b, bt)));
    }
    if p.consume("PARTITION") {
        p.expect("BY")?;
        let mut parts: Vec<ExprId> = Vec::new();
        loop {
            parts.push(parse_expr(p, q, 0)?);
            if p.punct(b',') {
                p.pos += 1;
            } else {
                break;
            }
        }
        let first = q.win_parts.len() as u64 as u32;
        let count = parts.len() as u64 as u32;
        for &e in parts.iter() {
            q.win_parts.push(e);
        }
        spec.part_first = first;
        spec.part_count = count;
    }
    if p.consume("ORDER") {
        p.expect("BY")?;
        let mut ords: Vec<OrderKey> = Vec::new();
        loop {
            let e = parse_expr(p, q, 0)?;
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
            // Bare integers inside a window ORDER BY are constant expressions, not select-list ordinals.
            ords.push(OrderKey {
                expr: e,
                desc,
                nulls,
                is_ord: false,
                ord: 0,
                ord_at: 0,
            });
            if p.punct(b',') {
                p.pos += 1;
            } else {
                break;
            }
        }
        let first = q.win_orders.len() as u64 as u32;
        let count = ords.len() as u64 as u32;
        for &ok in ords.iter() {
            q.win_orders.push(ok);
        }
        spec.ord_first = first;
        spec.ord_count = count;
    }
    if p.consume("ROWS") {
        spec.frame = Some(parse_win_frame(p, q, WinFrameUnit::Rows)?);
    } else if p.consume("RANGE") {
        spec.frame = Some(parse_win_frame(p, q, WinFrameUnit::Range)?);
    } else if p.consume("GROUPS") {
        spec.frame = Some(parse_win_frame(p, q, WinFrameUnit::Groups)?);
    }
    Ok(spec)
}

pub fn parse_over(p: &mut Parser<'_>, q: &mut Query) -> Result<(Option<StrSpan>, WinSpec), Error> {
    let at = p.peek().off;
    p.expect("OVER")?;
    if p.punct(b'(') {
        p.pos += 1;
        let spec = parse_window_spec(p, q, at)?;
        p.expect_punct(b')')?;
        return Ok((None, spec));
    }
    let nt = p.peek();
    if !is_win_name_token(p.b, nt) {
        return Err(Error::Sql(nt.off));
    }
    p.pos += 1;
    Ok((
        Some(intern(q, &raw_text(p.b, nt))),
        WinSpec {
            at: at as u32,
            base_name: None,
            part_first: 0,
            part_count: 0,
            ord_first: 0,
            ord_count: 0,
            frame: None,
        },
    ))
}

pub fn push_matching_win_defs(
    q: &Query,
    span: StrSpan,
    marked: &mut Vec<bool>,
    stack: &mut Vec<u64>,
) {
    let want = span_str(&q.lits, span);
    for i in 0..q.window_defs.len() as u64 {
        if !marked[i as usize] && name_eq(&span_str(&q.lits, q.window_defs[i as usize].name), &want)
        {
            marked[i as usize] = true;
            stack.push(i);
        }
    }
}

/// Mark expressions inside `WINDOW` definitions `no_alias = true` when referenced
/// (directly or transitively via `base_name`) before `ORDER BY`. SQLite clones `WINDOW`
/// definitions to each call site, so `ORDER BY`-only references still see `SELECT` aliases
/// while `SELECT`-list references (or both) forbid them.
pub fn mark_win_def_no_alias(q: &mut Query) {
    let nd = q.window_defs.len() as u64;
    if nd == 0 || q.windows.is_empty() {
        return;
    }
    let mut marked = vec![false; nd as usize];
    let mut stack: Vec<u64> = Vec::new();
    for wi in 0..q.windows.len() as u64 {
        if let Some(rn) = q.windows[wi as usize].ref_name {
            push_matching_win_defs(q, rn, &mut marked, &mut stack);
        }
        if let Some(bn) = q.windows[wi as usize].spec.base_name {
            push_matching_win_defs(q, bn, &mut marked, &mut stack);
        }
    }
    while let Some(idx) = stack.pop().ok_or(NotFound {}).ok() {
        if let Some(bn) = q.window_defs[idx as usize].spec.base_name {
            push_matching_win_defs(q, bn, &mut marked, &mut stack);
        }
    }
    for i in 0..nd {
        if !marked[i as usize] {
            continue;
        }
        let lo = q.window_defs[i as usize].expr_start as u64;
        let hi = q.window_defs[i as usize].expr_end as u64;
        for ei in lo..hi {
            q.exprs[ei as usize].no_alias = true;
        }
    }
}

pub fn parse_window_clause(p: &mut Parser<'_>, q: &mut Query) -> Result<(), Error> {
    p.expect("WINDOW")?;
    loop {
        if q.window_defs.len() as u64 >= MAX_WINDOW_DEFS {
            return Err(Error::ResourceLimit);
        }
        let nt = p.peek();
        if !is_win_name_token(p.b, nt) {
            return Err(Error::Sql(nt.off));
        }
        p.pos += 1;
        let name = intern(q, &raw_text(p.b, nt));
        p.expect("AS")?;
        p.expect_punct(b'(')?;
        let expr_start = q.exprs.len() as u64;
        let spec = parse_window_spec(p, q, nt.off)?;
        p.expect_punct(b')')?;
        let expr_end = q.exprs.len() as u64;
        q.window_defs.push(WinDef {
            name,
            spec,
            at: nt.off as u32,
            expr_start: expr_start as u32,
            expr_end: expr_end as u32,
        });
        if !p.punct(b',') {
            break;
        }
        p.pos += 1;
    }
    // `ORDER BY` has not been parsed yet, so `q.windows` holds only pre-`ORDER BY` call sites.
    mark_win_def_no_alias(q);
    Ok(())
}

pub fn push_win_expr(q: &mut Query, mut w: WinExpr) -> Result<ExprId, Error> {
    if q.windows.len() as u64 >= MAX_WINDOW_EXPRS {
        return Err(Error::ResourceLimit);
    }
    let idx = q.windows.len() as u64 as u32;
    let node = push_node(q, ExprKind::Win(idx));
    w.node = node;
    q.windows.push(w);
    Ok(node)
}

pub fn parse_builtin_window(
    p: &mut Parser<'_>,
    q: &mut Query,
    wf: WinFunc,
    at: u64,
) -> Result<ExprId, Error> {
    let args = arguments(p, q)?;
    let n = args.len() as u64;
    if !win_fn_arity(wf, n) {
        return Err(Error::Sql(at));
    }
    if p.word("FILTER") {
        return Err(Error::Sql(p.peek().off));
    }
    if !is_over_clause(p) {
        return Err(Error::Sql(at));
    }
    let over_at = p.peek().off;
    let (ref_name, spec) = parse_over(p, q)?;
    let a0 = if n >= 1 { Some(args[0]) } else { None };
    let a1 = if n >= 2 { Some(args[1]) } else { None };
    let a2 = if n >= 3 { Some(args[2]) } else { None };
    push_win_expr(
        q,
        WinExpr {
            func: wf,
            arg0: a0,
            arg1: a1,
            arg2: a2,
            ref_name,
            spec,
            at: over_at as u32,
            node: expr_id(0),
            agg: AggArg {
                func: Aggregate::Count,
                arg: None,
                separator: None,
                filter: None,
                distinct: false,
            },
        },
    )
}

pub fn find_win_def(q: &Query, span: StrSpan) -> Option<u64> {
    let want = span_str(&q.lits, span);
    for i in 0..q.window_defs.len() as u64 {
        let cur = span_str(&q.lits, q.window_defs[i as usize].name);
        if name_eq(&cur, &want) {
            return Some(i);
        }
    }
    None
}

pub fn check_win_frame_spec(q: &Query, spec: &WinSpec) -> Result<(), Error> {
    let at = spec.at as u64;
    let Some(fr) = spec.frame else {
        return Ok(());
    };
    let has_off = matches!(
        fr.start.kind,
        WinBoundKind::Preceding | WinBoundKind::Following
    ) || matches!(
        fr.end.kind,
        WinBoundKind::Preceding | WinBoundKind::Following
    );
    if matches!(fr.unit, WinFrameUnit::Range) && has_off && spec.ord_count != 1 {
        return Err(Error::Sql(at));
    }
    if let Some(e) = fr.start.expr
        && (q.facts[e.raw as usize].window || q.facts[e.raw as usize].aggregate)
    {
        return Err(Error::Sql(at));
    }
    if let Some(e) = fr.end.expr
        && (q.facts[e.raw as usize].window || q.facts[e.raw as usize].aggregate)
    {
        return Err(Error::Sql(at));
    };
    Ok(())
}

pub fn inherit_win_spec(base: &WinSpec, spec: &WinSpec, at: u64) -> Result<WinSpec, Error> {
    if base.frame.is_some() {
        return Err(Error::Sql(at));
    }
    if spec.part_count > 0 {
        return Err(Error::Sql(at));
    }
    if base.ord_count > 0 && spec.ord_count > 0 {
        return Err(Error::Sql(at));
    }
    let mut out = spec.clone();
    out.part_first = base.part_first;
    out.part_count = base.part_count;
    if out.ord_count == 0 {
        out.ord_first = base.ord_first;
        out.ord_count = base.ord_count;
    }
    out.base_name = None;
    Ok(out)
}

pub fn resolve_win_def(q: &mut Query, idx: u64, state: &mut Vec<u8>) -> Result<(), Error> {
    if state[idx as usize] == 2 {
        return Ok(());
    }
    if state[idx as usize] == 1 {
        return Err(Error::Sql(q.window_defs[idx as usize].at as u64));
    }
    state[idx as usize] = 1;
    let mut spec = q.window_defs[idx as usize].spec.clone();
    let at = q.window_defs[idx as usize].at as u64;
    if let Some(bn) = spec.base_name {
        let Some(bi) = find_win_def(q, bn) else {
            return Err(Error::Sql(at));
        };
        resolve_win_def(q, bi, state)?;
        let base = &q.window_defs[bi as usize].spec;
        spec = inherit_win_spec(base, &spec, at)?;
    }
    for k in 0..spec.part_count as u64 {
        let e = q.win_parts[(spec.part_first as u64 + k) as usize];
        if q.facts[e.raw as usize].window {
            return Err(Error::Sql(at));
        }
    }
    for k in 0..spec.ord_count as u64 {
        let e = q.win_orders[(spec.ord_first as u64 + k) as usize].expr;
        if q.facts[e.raw as usize].window {
            return Err(Error::Sql(at));
        }
    }
    check_win_frame_spec(q, &spec)?;
    q.window_defs[idx as usize].spec = spec;
    state[idx as usize] = 2;
    Ok(())
}

pub fn absorb_win_child(
    q: &Query,
    e: ExprId,
    at: u64,
    has_agg: &mut bool,
    need: &mut u64,
) -> Result<(), Error> {
    if e.raw as u64 >= q.facts.len() as u64 {
        return Err(Error::Corrupt);
    }
    let f = q.facts[e.raw as usize];
    if f.window {
        return Err(Error::Sql(at));
    }
    if f.aggregate {
        *has_agg = true;
    }
    if f.need > *need {
        *need = f.need;
    };
    Ok(())
}

pub fn merge_fact_child(dst: &mut ExprFacts, child: ExprFacts) {
    if child.aggregate {
        dst.aggregate = true;
    }
    if child.window {
        dst.window = true;
    }
    if child.need > dst.need {
        dst.need = child.need;
    }
}

/// Resolve `WINDOW` definitions and `OVER` specs after initial bottom-up `ExprFacts`,
/// reject duplicate names, cycles, invalid inheritance/frames, nested windows, and
/// propagate aggregate/window/need flags back up through wrapping expressions.
pub fn bind_windows(q: &mut Query) -> Result<(), Error> {
    if !has_win_syntax(q) {
        return Ok(());
    }
    let nd = q.window_defs.len() as u64;
    for i in 0..nd {
        let ni = span_str(&q.lits, q.window_defs[i as usize].name);
        for j in (i + 1)..nd {
            let nj = span_str(&q.lits, q.window_defs[j as usize].name);
            if name_eq(&ni, &nj) {
                return Err(Error::Sql(q.window_defs[j as usize].at as u64));
            }
        }
    }
    let mut state = vec![0; nd as usize];
    for i in 0..nd {
        resolve_win_def(q, i, &mut state)?;
    }
    for wi in 0..q.windows.len() as u64 {
        let mut w = q.windows[wi as usize].clone();
        let at = w.at as u64;
        if let Some(rn) = w.ref_name {
            let Some(bi) = find_win_def(q, rn) else {
                return Err(Error::Sql(at));
            };
            w.spec = q.window_defs[bi as usize].spec.clone();
            w.ref_name = None;
        } else if let Some(bn) = w.spec.base_name {
            let Some(bi) = find_win_def(q, bn) else {
                return Err(Error::Sql(at));
            };
            w.spec = inherit_win_spec(&q.window_defs[bi as usize].spec, &w.spec, at)?;
        }
        check_win_frame_spec(q, &w.spec)?;
        let mut w_agg = false;
        let mut w_need: u64 = 0;
        if matches!(w.func, WinFunc::Agg) {
            if let Some(e) = w.agg.arg {
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)?;
            }
            if let Some(e) = w.agg.separator {
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)?;
            }
            if let Some(e) = w.agg.filter {
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)?;
            }
        } else {
            if let Some(e) = w.arg0 {
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)?;
            }
            if let Some(e) = w.arg1 {
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)?;
            }
            if let Some(e) = w.arg2 {
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)?;
            }
        }
        for k in 0..w.spec.part_count as u64 {
            {
                let e = q.win_parts[(w.spec.part_first as u64 + k) as usize];
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)
            }?;
        }
        for k in 0..w.spec.ord_count as u64 {
            {
                let e = q.win_orders[(w.spec.ord_first as u64 + k) as usize].expr;
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)
            }?;
        }
        if let Some(fr) = w.spec.frame {
            if let Some(e) = fr.start.expr {
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)?;
            }
            if let Some(e) = fr.end.expr {
                absorb_win_child(q, e, at, &mut w_agg, &mut w_need)?;
            }
        }
        let mut nf = q.facts[w.node.raw as usize];
        nf.window = true;
        if w_agg {
            nf.aggregate = true;
        }
        if w_need > nf.need {
            nf.need = w_need;
        }
        q.facts[w.node.raw as usize] = nf;
        if w_need > q.need {
            q.need = w_need;
        }
        q.windows[wi as usize] = w;
    }
    // Re-propagate aggregate/window/need upward now that forward `WINDOW` references are resolved.
    for i in 0..q.exprs.len() as u64 {
        let mut f = q.facts[i as usize];
        match q.exprs[i as usize].kind {
            ExprKind::Neg(e) | ExprKind::Not(e) | ExprKind::Positive(e) | ExprKind::Alias(e) => {
                merge_fact_child(&mut f, q.facts[e.raw as usize])
            }
            ExprKind::IsNull(x) => merge_fact_child(&mut f, q.facts[x.operand.raw as usize]),
            ExprKind::Bin(x) => {
                merge_fact_child(&mut f, q.facts[x.lhs.raw as usize]);
                merge_fact_child(&mut f, q.facts[x.rhs.raw as usize]);
            }
            ExprKind::And(a, b) | ExprKind::Or(a, b) => {
                merge_fact_child(&mut f, q.facts[a.raw as usize]);
                merge_fact_child(&mut f, q.facts[b.raw as usize]);
            }
            ExprKind::Between(x) => {
                merge_fact_child(&mut f, q.facts[x.operand.raw as usize]);
                merge_fact_child(&mut f, q.facts[x.lo.raw as usize]);
                merge_fact_child(&mut f, q.facts[x.hi.raw as usize]);
            }
            ExprKind::Like(x) => {
                merge_fact_child(&mut f, q.facts[x.operand.raw as usize]);
                merge_fact_child(&mut f, q.facts[x.pattern.raw as usize]);
                if let Some(es) = x.escape {
                    merge_fact_child(&mut f, q.facts[es.raw as usize]);
                }
            }
            ExprKind::InList(x) => {
                merge_fact_child(&mut f, q.facts[x.operand.raw as usize]);
                for k in 0..x.count as u64 {
                    merge_fact_child(
                        &mut f,
                        q.facts[q.args[(x.first as u64 + k) as usize].raw as usize],
                    );
                }
            }
            ExprKind::SetTest(x) => {
                merge_fact_child(&mut f, q.facts[x.probe.raw as usize]);
                if (x.id as u64) < q.sets.len() as u64 {
                    let set = &q.sets[x.id as usize];
                    let n = row_test_args(set, x.kind);
                    for k in 0..n {
                        merge_fact_child(
                            &mut f,
                            q.facts[q.args[(set.probe_first as u64 + k) as usize].raw as usize],
                        );
                    }
                }
            }
            ExprKind::Call(x) => {
                for k in 0..x.count as u64 {
                    merge_fact_child(
                        &mut f,
                        q.facts[q.args[(x.first as u64 + k) as usize].raw as usize],
                    );
                }
            }
            ExprKind::Agg(ai) => {
                let spec = q.agg_args[ai as usize];
                if let Some(e) = spec.arg
                    && q.facts[e.raw as usize].window
                {
                    return Err(Error::Sql(0));
                }
                if let Some(e) = spec.separator
                    && q.facts[e.raw as usize].window
                {
                    return Err(Error::Sql(0));
                }
                if let Some(e) = spec.filter
                    && q.facts[e.raw as usize].window
                {
                    return Err(Error::Sql(0));
                }
            }
            _ => {}
        }
        q.facts[i as usize] = f;
    }
    Ok(())
}

/// Record column/sample demand for every expression inside invoked window functions.
pub fn record_win_needs(q: &mut Query) {
    let sample = q.has_agg;
    for i in 0..q.windows.len() as u64 {
        let w = q.windows[i as usize].clone();
        if matches!(w.func, WinFunc::Agg) {
            if let Some(e) = w.agg.arg {
                record_need(q, e, sample);
            }
            if let Some(e) = w.agg.separator {
                record_need(q, e, sample);
            }
            if let Some(e) = w.agg.filter {
                record_need(q, e, sample);
            }
        } else {
            if let Some(e) = w.arg0 {
                record_need(q, e, sample);
            }
            if let Some(e) = w.arg1 {
                record_need(q, e, sample);
            }
            if let Some(e) = w.arg2 {
                record_need(q, e, sample);
            }
        }
        for k in 0..w.spec.part_count as u64 {
            {
                let e = q.win_parts[(w.spec.part_first as u64 + k) as usize];
                record_need(q, e, sample)
            };
        }
        for k in 0..w.spec.ord_count as u64 {
            {
                let e = q.win_orders[(w.spec.ord_first as u64 + k) as usize].expr;
                record_need(q, e, sample)
            };
        }
        if let Some(fr) = w.spec.frame {
            if let Some(e) = fr.start.expr {
                record_need(q, e, sample);
            }
            if let Some(e) = fr.end.expr {
                record_need(q, e, sample);
            }
        }
    }
}
