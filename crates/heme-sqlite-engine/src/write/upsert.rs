pub mod apply;
pub use apply::*;

use crate::*;

// A conflict target is a tree identity, not an index name or a predicate
// to re-evaluate on the conflicting row. A missing identity is the final
// catch-all clause only.
#[derive(Debug)]
pub enum UpsertEffect {
    Nothing,
    Assign(Vec<Target>, BoundTerms, Option<ExprId>),
}

#[derive(Debug)]
pub struct UpsertArm {
    pub unique: Option<TreeId>,
    pub effect: UpsertEffect,
    pub mentioned: Vec<String>,
    pub indexes: Vec<TreeId>,
    pub touches_pk: bool,
    pub fast_terms: bool,
}

#[derive(Debug)]
pub struct UpsertPlan {
    pub arms: Vec<UpsertArm>,
    pub order: Vec<TreeId>,
    pub reads_proposed_rowid: bool,
}

#[derive(Debug)]
pub struct UniqueHit {
    pub tree: TreeId,
    pub victim: SavedKey,
}

#[derive(Debug)]
pub enum UpsertChoice {
    Insert,
    Ignore,
    Update(WriteRow),
}

pub const UPSERT_ROW_CACHE_CAP: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterSide {
    Target,
    Proposed,
    Old,
    New,
}

#[derive(Clone, Copy, Debug)]
pub struct RegisterRead {
    pub side: RegisterSide,
    pub target: Target,
}

#[derive(Debug)]
pub struct BoundTerms {
    pub arena: Query,
    pub roots: Vec<ExprId>,
    pub reads: Vec<RegisterRead>,
    pub affinities: Vec<Affinity>,
    pub rowid_alias: Option<u32>,
}

pub fn upsert_bytes(plan: &UpsertPlan) -> u64 {
    let mut n = plan.arms.len() as u64 * 1024 + plan.order.len() as u64 * 4;
    for arm in plan.arms.iter() {
        n += arm.indexes.len() as u64 * 4;
        for name in arm.mentioned.iter() {
            n += name.len() as u64 + 32;
        }
        if let UpsertEffect::Assign(targets, terms, _) = &arm.effect {
            n += ss_query_bytes(&terms.arena)
                + targets.len() as u64 * 16
                + terms.reads.len() as u64 * 24;
            n += terms.arena.operands.len() as u64 * 8 + terms.arena.args.len() as u64 * 4;
            for src in terms.arena.sources.iter() {
                n += src.name.len() as u64;
            }
        }
    }
    n
}

pub fn tail_slots(src: Option<SlotSource<'_>>, stop: u64, ret: u64) -> SlotPlan {
    let mut plan = SlotPlan {
        count: 0,
        uses: Vec::new(),
    };
    if let Some(s) = src {
        for &site in s.uses.iter() {
            if site.at >= stop && site.at < ret {
                plan.uses.push(SlotUse {
                    at: site.at - stop,
                    end: site.end - stop,
                    slot: site.slot,
                });
                if site.slot.raw >= plan.count {
                    plan.count = site.slot.raw + 1;
                }
            }
        }
    }
    plan
}

/// In INSERT SELECT, a trailing FROM term still permits an ON join
/// constraint. SQLite shifts ON rather than reducing to an upsert.
pub fn ambiguous_join(b: &[u8]) -> bool {
    let mut t = lex_at(b, 0);
    let mut depth = 0u64;
    let mut open = false;
    while t.kind != TK_END && t.kind != TK_BAD {
        if tok_punct(b, t, b'(') {
            depth += 1;
        } else if tok_punct(b, t, b')') && depth > 0 {
            depth -= 1;
        } else if depth == 0 && t.kind == TK_IDENT {
            if tok_is(b, t, "FROM") || tok_is(b, t, "JOIN") {
                open = true;
            }
            if tok_is(b, t, "SELECT")
                || tok_is(b, t, "WHERE")
                || tok_is(b, t, "GROUP")
                || tok_is(b, t, "ORDER")
                || tok_is(b, t, "LIMIT")
                || tok_is(b, t, "HAVING")
                || tok_is(b, t, "ON")
                || tok_is(b, t, "USING")
            {
                open = false;
            } else if tok_is(b, t, "WINDOW") {
                let t1 = lex_at(b, tok_after(t));
                let t2 = lex_at(b, tok_after(t1));
                let t3 = lex_at(b, tok_after(t2));
                if is_win_name_token(b, t1) && tok_is(b, t2, "AS") && tok_punct(b, t3, b'(') {
                    open = false;
                }
            }
        }
        t = lex_at(b, tok_after(t));
    }
    open
}

/// A rowid table checks its integer key first. Secondary UNIQUE indexes
/// are linked newest first. The clustered primary occupies its original
/// declaration position even though it has no sqlite_schema index row.
pub fn unique_order(cat: &Catalog, table: TableId) -> Vec<TreeId> {
    let rules = &cat.tables[table.raw as usize];
    let mut ids: Vec<TreeId> = Vec::new();
    let t = &cat.schema.tables[table.raw as usize];
    let cluster = if let Some(k) = &t.cluster {
        k.number
    } else {
        None
    };
    if !t.without_rowid {
        ids.push(rules.primary);
    }
    let mut remaining = rules.secondaries.len() as u64;
    while remaining > 0 {
        if t.without_rowid && cluster == Some(remaining + 1) {
            ids.push(rules.primary);
        }
        remaining -= 1;
        let id = rules.secondaries[remaining as usize];
        if matches!(cat.trees[id.raw as usize].unique, UniquePrefix::Terms(_)) {
            ids.push(id);
        }
    }
    if t.without_rowid && (cluster.is_none() || cluster == Some(1)) {
        ids.push(rules.primary);
    }
    ids
}

pub fn str_bytes_same(a: &str, b: &str) -> bool {
    a == b
}

pub fn owned_same(a: &OwnedVal, b: &OwnedVal) -> bool {
    match a {
        OwnedVal::Null => matches!(b, OwnedVal::Null),
        OwnedVal::Int(x) => match b {
            OwnedVal::Int(y) => *x == *y,
            _ => false,
        },
        OwnedVal::Real(x) => match b {
            OwnedVal::Real(y) => (*x).to_bits() == (*y).to_bits(),
            _ => false,
        },
        OwnedVal::Text(x) => match b {
            OwnedVal::Text(y) => bytes_eq(x, y),
            _ => false,
        },
        OwnedVal::Blob(x) => match b {
            OwnedVal::Blob(y) => bytes_eq(x, y),
            _ => false,
        },
    }
}

pub fn same_lit(a: &Query, av: Val, b: &Query, bv: Val) -> bool {
    let abuf = Buf {
        row: b"",
        lits: &a.lits,
        agg: b"",
    };
    let bbuf = Buf {
        row: b"",
        lits: &b.lits,
        agg: b"",
    };
    owned_same(&owned_of(av, abuf), &owned_of(bv, bbuf))
}

pub fn same_arg(a: &Query, ai: u32, b: &Query, bi: u32) -> bool {
    let ax = a.args[ai as u64 as usize];
    let bx = b.args[bi as u64 as usize];
    same_expr(a, ax, b, bx)
}

pub fn same_expr(a: &Query, ae: ExprId, b: &Query, be: ExprId) -> bool {
    let x = a.exprs[ae.raw as usize];
    let y = b.exprs[be.raw as usize];
    if x.collate != y.collate {
        return false;
    }
    match x.kind {
        ExprKind::Lit(v) => match y.kind {
            ExprKind::Lit(w) => same_lit(a, v, b, w),
            _ => false,
        },
        ExprKind::Col(ci) => match y.kind {
            ExprKind::Col(cj) => ci == cj,
            _ => false,
        },
        ExprKind::Rowid => matches!(y.kind, ExprKind::Rowid),
        ExprKind::Star => matches!(y.kind, ExprKind::Star),
        ExprKind::Neg(e) => match y.kind {
            ExprKind::Neg(f) => same_expr(a, e, b, f),
            _ => false,
        },
        ExprKind::Not(e) => match y.kind {
            ExprKind::Not(f) => same_expr(a, e, b, f),
            _ => false,
        },
        ExprKind::Positive(e) => match y.kind {
            ExprKind::Positive(f) => same_expr(a, e, b, f),
            _ => false,
        },
        ExprKind::Alias(e) => match y.kind {
            ExprKind::Alias(f) => same_expr(a, e, b, f),
            _ => false,
        },
        ExprKind::Bin(xb) => match y.kind {
            ExprKind::Bin(yb) => {
                xb.op == yb.op && same_expr(a, xb.lhs, b, yb.lhs) && same_expr(a, xb.rhs, b, yb.rhs)
            }
            _ => false,
        },
        ExprKind::CmpCol(xc) => match y.kind {
            ExprKind::CmpCol(yc) => {
                xc.col == yc.col
                    && xc.op == yc.op
                    && xc.aff == yc.aff
                    && xc.coll == yc.coll
                    && same_lit(a, xc.lit, b, yc.lit)
            }
            _ => false,
        },
        ExprKind::And(l, r) => match y.kind {
            ExprKind::And(yl, yr) => same_expr(a, l, b, yl) && same_expr(a, r, b, yr),
            _ => false,
        },
        ExprKind::Or(l, r) => match y.kind {
            ExprKind::Or(yl, yr) => same_expr(a, l, b, yl) && same_expr(a, r, b, yr),
            _ => false,
        },
        ExprKind::IsNull(xa) => match y.kind {
            ExprKind::IsNull(ya) => {
                xa.negated == ya.negated && same_expr(a, xa.operand, b, ya.operand)
            }
            _ => false,
        },
        ExprKind::InList(xa) => match y.kind {
            ExprKind::InList(ya) => {
                if xa.negated != ya.negated
                    || xa.count != ya.count
                    || !same_expr(a, xa.operand, b, ya.operand)
                {
                    return false;
                }
                for k in 0..xa.count as u64 {
                    if !same_arg(a, xa.first + k as u32, b, ya.first + k as u32) {
                        return false;
                    }
                }
                true
            }
            _ => false,
        },
        ExprKind::Between(xa) => match y.kind {
            ExprKind::Between(ya) => {
                xa.negated == ya.negated
                    && same_expr(a, xa.operand, b, ya.operand)
                    && same_expr(a, xa.lo, b, ya.lo)
                    && same_expr(a, xa.hi, b, ya.hi)
            }
            _ => false,
        },
        ExprKind::Like(xa) => match y.kind {
            ExprKind::Like(ya) => {
                if xa.negated != ya.negated
                    || !same_expr(a, xa.operand, b, ya.operand)
                    || !same_expr(a, xa.pattern, b, ya.pattern)
                {
                    return false;
                }
                match xa.escape {
                    None => ya.escape.is_none(),
                    Some(xe) => match ya.escape {
                        Some(ye) => same_expr(a, xe, b, ye),
                        None => false,
                    },
                }
            }
            _ => false,
        },
        ExprKind::Truth(xb) => match y.kind {
            ExprKind::Truth(yb) => xb == yb,
            _ => false,
        },
        ExprKind::Call(xc) => match y.kind {
            ExprKind::Call(yc) => {
                if xc.func != yc.func || xc.count != yc.count {
                    return false;
                }
                for k in 0..xc.count as u64 {
                    if !same_arg(a, xc.first + k as u32, b, yc.first + k as u32) {
                        return false;
                    }
                }
                true
            }
            _ => false,
        },
        ExprKind::Name(xs) => match y.kind {
            ExprKind::Name(ys) => str_bytes_same(&span_str(&a.lits, xs), &span_str(&b.lits, ys)),
            _ => false,
        },
        _ => false,
    }
}

pub fn partial_target_matches(q: &Query, spec: &TreeSpec) -> bool {
    match &spec.partial {
        None => true,
        Some(pq) => match q.filter {
            None => false,
            Some(filter) => same_expr(pq, pq.cols[0].expr, q, filter),
        },
    }
}

pub fn matches_unique(q: &Query, t: &Table, spec: &TreeSpec) -> bool {
    if !partial_target_matches(q, spec) {
        return false;
    }
    if matches!(spec.kind, TreeKind::Rowids(_)) {
        if q.cols.len() != 1 {
            return false;
        }
        let node = q.exprs[q.cols[0].expr.raw as usize];
        return node.collate.is_none()
            && (matches!(node.kind, ExprKind::Rowid)
                || matches!(node.kind, ExprKind::Col(ci) if t.rowid_alias == Some(ci)));
    }
    let n = if let UniquePrefix::Terms(k) = spec.unique {
        k as u64
    } else {
        spec.order.len() as u64
    };
    if n == 0 || n != q.cols.len() as u64 {
        return false;
    }
    // An omitted COLLATE matches any collation. Consume explicitly
    // collated terms first so a wildcard cannot starve a later term.
    let mut used = vec![false; n as usize];
    for pass in 0u64..2 {
        for col in q.cols.iter() {
            let node = q.exprs[col.expr.raw as usize];
            if node.collate.is_none() != (pass == 1) {
                continue;
            }
            let ExprKind::Col(ci) = node.kind else {
                return false;
            };
            let found = 'find_1: {
                for j in 0..n {
                    if used[j as usize]
                        || spec.slots[j as usize] != (Field::Column(ColumnId { raw: ci }))
                    {
                        continue;
                    }
                    if let Some(coll) = node.collate
                        && coll != spec.order[j as usize].coll
                    {
                        continue;
                    }
                    used[j as usize] = true;
                    break 'find_1 true;
                }
                false
            };
            if !found {
                return false;
            }
        }
    }
    true
}

pub fn upsert_source(q: &mut Query, alias: &str) -> Result<(), Error> {
    if !q.agg_args.is_empty() || has_win_syntax(q) || !q.subqueries.is_empty() {
        return Err(Error::Unsupported);
    }
    q.sources.push(Source {
        name: alias.to_string(),
        alias: None,
        sql: String::new(),
        join: JoinKind::First,
        on: None,
        using_cols: Vec::new(),
        is_main_table: true,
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
    Ok(())
}

pub fn conflict_target(
    p: &mut Parser<'_>,
    cat: &Catalog,
    table: TableId,
    alias: &str,
    order: &[TreeId],
) -> Result<TreeId, Error> {
    let mut q = empty_query();
    p.expect_punct(b'(')?;
    loop {
        let e = parse_expr(p, &mut q, 0)?;
        q.cols.push(ProjCol {
            expr: e,
            alias: None,
            is_star: false,
            label: String::new(),
        });
        let _ = p.consume("ASC") || p.consume("DESC");
        if !p.punct(b',') {
            break;
        }
        p.pos += 1;
    }
    p.expect_punct(b')')?;
    q.projected = q.exprs.len() as u64;
    // Resolve even a redundant predicate. A full unique key implies
    // uniqueness over every subset, not just the named subset.
    if p.consume("WHERE") {
        q.filter = Some(parse_expr(p, &mut q, 0)?);
    }
    let t = &cat.schema.tables[table.raw as usize];
    upsert_source(&mut q, alias)?;
    bind_query(&mut q, writable_ref(t))?;
    for &tree in order.iter() {
        if matches_unique(&q, t, &cat.trees[tree.raw as usize]) {
            return Ok(tree);
        }
    }
    Err(Error::NotFound)
}

pub fn register_id(reads: &mut Vec<RegisterRead>, side: RegisterSide, target: Target) -> u64 {
    for j in 0..reads.len() as u64 {
        if reads[j as usize].side == side && reads[j as usize].target == target {
            return j;
        }
    }
    reads.push(RegisterRead { side, target });
    reads.len() as u64 - 1
}

/// Bind both scopes against real columns. Compute affinity and collation
/// before substituting the register operand. In particular, do not let a
/// comparison fast path turn excluded.c into a read of the stored row.
pub fn bind_upsert(
    mut q: Query,
    t: &Table,
    alias: &str,
    targets: &[Target],
) -> Result<BoundTerms, Error> {
    upsert_source(&mut q, alias)?;
    let tab = writable_ref(t);
    let mut reads: Vec<RegisterRead> = Vec::new();
    for i in 0..q.exprs.len() as u64 {
        let mut node = q.exprs[i as usize];
        let mut side = RegisterSide::Target;
        if let ExprKind::Name(span) = node.kind {
            let name = span_str(&q.lits, span);
            let mut qualifier = node.qualifier;
            if let Some(a) = qualifier
                && name_eq(&span_str(&q.lits, a), "excluded")
                && !name_eq(alias, "excluded")
            {
                if node.in_main {
                    return Err(Error::NotFound);
                }
                side = RegisterSide::Proposed;
                qualifier = None;
            }
            let Some(kind) = resolve_name(&q, tab, &name, qualifier, node.in_main)? else {
                return Err(Error::NotFound);
            };
            if side == RegisterSide::Proposed && matches!(kind, ExprKind::Truth(_)) {
                return Err(Error::NotFound);
            }
            // An actual column of a target named excluded wins a name
            // collision. Its implicit rowid has lower priority.
            if matches!(kind, ExprKind::Rowid)
                && qualifier.is_some()
                && name_eq(alias, "excluded")
                && !node.in_main
            {
                side = RegisterSide::Proposed;
            }
            node.kind = kind;
        }
        let facts = expression_facts(&q, tab, node)?;
        q.facts.push(facts);
        let target = match node.kind {
            ExprKind::Col(ci) => Some(Target::Column(ColumnId { raw: ci })),
            ExprKind::Rowid => Some(Target::Rowid),
            _ => None,
        };
        if let Some(dest) = target {
            let id = q.operands.len() as u64 + register_id(&mut reads, side, dest);
            node.kind = ExprKind::Extension(id as u32);
            node.from_outer = true;
        }
        q.exprs[i as usize] = node;
    }
    let mut roots: Vec<ExprId> = Vec::new();
    let mut affinities: Vec<Affinity> = Vec::new();
    for i in 0..targets.len() as u64 {
        roots.push(q.cols[i as usize].expr);
        affinities.push(assignment_affinity(t, targets[i as usize]));
    }
    Ok(BoundTerms {
        arena: q,
        roots,
        reads,
        affinities,
        rowid_alias: t.rowid_alias,
    })
}

pub fn plan_upsert(
    cat: &Catalog,
    table: TableId,
    alias: &str,
    tail: &[u8],
    slots: &SlotPlan,
) -> Result<UpsertPlan, Error> {
    let mut p = Parser {
        b: tail,
        toks: tokenize(tail)?,
        params: &[],
        pos: 0,
        slots: Some(SlotSource {
            uses: &slots.uses,
            base: Some(0),
        }),
        depth: 0,
        parameter_uses: 0,
        syntax: SyntaxUse::Direct,
        seen_with: false,
    };
    let t = &cat.schema.tables[table.raw as usize];
    let mut plan = UpsertPlan {
        arms: Vec::new(),
        order: Vec::new(),
        reads_proposed_rowid: false,
    };
    let order = unique_order(cat, table);
    let mut bytes = 0u64;
    loop {
        p.expect("ON")?;
        p.expect("CONFLICT")?;
        let unique = if p.punct(b'(') {
            Some(conflict_target(&mut p, cat, table, alias, &order)?)
        } else {
            None
        };
        p.expect("DO")?;
        charge(&mut bytes, 1024)?;
        let mut mentioned: Vec<String> = Vec::new();
        let mut indexes: Vec<TreeId> = Vec::new();
        let mut touches_pk = false;
        let mut fast_terms = false;
        let effect = if p.consume("NOTHING") {
            UpsertEffect::Nothing
        } else {
            p.expect("UPDATE")?;
            let mut q = empty_query();
            let mut targets: Vec<Target> = Vec::new();
            assignments(&mut p, t, &mut q, &mut targets, &mut mentioned)?;
            q.projected = q.exprs.len() as u64;
            if p.consume("WHERE") {
                q.filter = Some(parse_expr(&mut p, &mut q, 0)?);
            }
            let filter = q.filter;
            charge(&mut bytes, ss_query_bytes(&q) + alias.len() as u64)?;
            let terms = bind_upsert(q, t, alias, &targets)?;
            indexes = dependent_indexes(cat, table.raw as u64, &targets)?;
            charge(&mut bytes, indexes.len() as u64 * 4)?;
            touches_pk = targets_touch_pk(
                t,
                &cat.trees[cat.tables[table.raw as usize].primary.raw as usize],
                &targets,
            );
            fast_terms = fast_terms_ok(t, &terms, filter);
            for &read in terms.reads.iter() {
                if matches!(read.side, RegisterSide::Proposed)
                    && (matches!(read.target, Target::Rowid)
                        || matches!(t.rowid_alias, Some(ci) if read.target == (Target::Column(ColumnId { raw: ci }))))
                {
                    plan.reads_proposed_rowid = true;
                }
            }
            UpsertEffect::Assign(targets, terms, filter)
        };
        plan.arms.push(UpsertArm {
            unique,
            effect,
            mentioned,
            indexes,
            touches_pk,
            fast_terms,
        });
        if unique.is_none() || p.peek().kind == TK_END {
            break;
        }
    }
    end_statement(&p)?;
    plan.order = order;
    Ok(plan)
}

pub fn targets_touch_pk(t: &Table, primary: &TreeSpec, targets: &[Target]) -> bool {
    if !t.generated.is_empty() {
        return true;
    }
    for &target in targets.iter() {
        match target {
            Target::Rowid => return true,
            Target::Column(c) => {
                let ci = c.raw as u64;
                if t.rowid_alias == Some(c.raw) {
                    return true;
                }
                if ci < t.cols.len() as u64 && t.cols[ci as usize].pk {
                    return true;
                }
                for j in 0..primary.order.len() as u64 {
                    if primary.slots[j as usize] == Field::Column(c) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn fast_expr_ok(q: &Query, e: ExprId, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(v) => !matches!(
            v,
            Val::Text { .. }
                | Val::Blob { .. }
                | Val::AggText { .. }
                | Val::AggBlob { .. }
                | Val::JsonText { .. }
        ),
        ExprKind::Truth(_) => true,
        ExprKind::Extension(_) => true,
        ExprKind::Alias(inner) => fast_expr_ok(q, inner, depth + 1),
        ExprKind::Positive(inner) => fast_expr_ok(q, inner, depth + 1),
        ExprKind::Neg(inner) => fast_expr_ok(q, inner, depth + 1),
        ExprKind::Not(inner) => fast_expr_ok(q, inner, depth + 1),
        ExprKind::IsNull(x) => fast_expr_ok(q, x.operand, depth + 1),
        ExprKind::And(l, r) => fast_expr_ok(q, l, depth + 1) && fast_expr_ok(q, r, depth + 1),
        ExprKind::Or(l, r) => fast_expr_ok(q, l, depth + 1) && fast_expr_ok(q, r, depth + 1),
        ExprKind::Bin(x) => {
            let ok = (x.op >= OP_ADD && x.op <= OP_MOD)
                || x.op == OP_AND
                || x.op == OP_OR
                || x.op == OP_SHL
                || x.op == OP_SHR
                || (x.op >= CMP_EQ && x.op <= CMP_GE)
                || x.op == CMP_IS
                || x.op == CMP_IS_NOT;
            ok && fast_expr_ok(q, x.lhs, depth + 1) && fast_expr_ok(q, x.rhs, depth + 1)
        }
        _ => false,
    }
}

pub fn fast_terms_ok(t: &Table, terms: &BoundTerms, filter: Option<ExprId>) -> bool {
    let q = &terms.arena;
    if !q.bounds.is_empty()
        || !q.subqueries.is_empty()
        || !q.agg_args.is_empty()
        || has_win_syntax(q)
    {
        return false;
    }
    if q.facts.len() != q.exprs.len() {
        return false;
    }
    let n_ops = q.operands.len() as u64;
    for i in 0..n_ops {
        let site = q.operands[i as usize];
        if site.node.raw as u64 >= q.exprs.len() as u64 {
            return false;
        }
        if !matches!(q.exprs[site.node.raw as usize].kind, ExprKind::Extension(id) if id as u64 == i)
        {
            return false;
        }
    }
    for i in 0..q.exprs.len() as u64 {
        if let ExprKind::Extension(id) = q.exprs[i as usize].kind {
            let k = id as u64;
            if k < n_ops {
                if q.operands[k as usize].node.raw as u64 != i {
                    return false;
                }
            } else if k - n_ops >= terms.reads.len() as u64 {
                return false;
            }
        }
    }
    for &read in terms.reads.iter() {
        if !matches!(read.side, RegisterSide::Target | RegisterSide::Proposed) {
            return false;
        }
        if let Target::Column(c) = read.target
            && c.raw as u64 >= t.cols.len() as u64
        {
            return false;
        }
    }
    if let Some(e) = filter
        && !fast_expr_ok(q, e, 0)
    {
        return false;
    }
    for &root in terms.roots.iter() {
        if !fast_expr_ok(q, root, 0) {
            return false;
        }
    }
    true
}

pub fn select_upsert_tree(plan: &UpsertPlan, tree: TreeId) -> Option<u32> {
    for i in 0..plan.arms.len() as u64 {
        let unique = plan.arms[i as usize].unique;
        if unique.is_none() || unique == Some(tree) {
            return Some(i as u32);
        }
    }
    None
}

pub fn select_upsert(plan: &UpsertPlan, hits: &[UniqueHit]) -> Option<u32> {
    if hits.is_empty() {
        return None;
    }
    for i in 0..plan.arms.len() as u64 {
        let unique = plan.arms[i as usize].unique;
        if unique.is_none() {
            return Some(i as u32);
        }
        for hit in hits.iter() {
            if unique == Some(hit.tree) {
                return Some(i as u32);
            }
        }
    }
    None
}

#[inline]
pub fn arm_beats(best: Option<u32>, cand: u32) -> bool {
    match best {
        None => true,
        Some(cur) => cand < cur,
    }
}

pub fn upsert_row_bytes(row: &WriteRow) -> u64 {
    let cols = row.vals.len() as u64;
    if cols > MAX_RETAINED / 32 {
        return MAX_RETAINED;
    }
    let mut n = cols * 32;
    for val in row.vals.iter() {
        let b = binding_bytes(val);
        if b > MAX_RETAINED - n {
            return MAX_RETAINED;
        }
        n += b;
    }
    n
}

#[inline]
pub fn trim_upsert_cache(
    bytes: u64,
    best_row: &mut Option<WriteRow>,
    best_bytes: &mut u64,
    saved_idx: &mut Option<u64>,
    saved_payload: &mut Bytes,
) {
    let room = MAX_RETAINED - bytes;
    if *best_bytes > room {
        *best_row = None;
        *best_bytes = 0;
    }
    if saved_payload.len() as u64 > room {
        *saved_idx = None;
        saved_payload.clear();
    }
}

pub fn cache_upsert_winner(
    plan: &UpsertPlan,
    tree: TreeId,
    idx: u64,
    bytes: u64,
    candidate: WriteRow,
    best_arm: &mut Option<u32>,
    best_hit: &mut u64,
    best_row: &mut Option<WriteRow>,
    best_bytes: &mut u64,
) -> bool {
    let Some(a) = select_upsert_tree(plan, tree) else {
        return false;
    };
    if !arm_beats(*best_arm, a) {
        return false;
    }
    *best_arm = Some(a);
    *best_hit = idx;
    if matches!(plan.arms[a as usize].effect, UpsertEffect::Assign(..)) {
        let rb = upsert_row_bytes(&candidate);
        if rb <= UPSERT_ROW_CACHE_CAP && rb <= MAX_RETAINED - bytes {
            *best_row = Some(candidate);
            *best_bytes = rb;
            return true;
        }
    }
    *best_row = None;
    *best_bytes = 0;
    true
}

pub fn register_value(row: &WriteRow, target: Target, data: &mut Bytes) -> Result<Val, Error> {
    match target {
        Target::Rowid => Ok(Val::Int(row.id)),
        Target::Column(c) => lend_owned(&row.vals[c.raw as usize], BytesIn::Row, data),
    }
}

#[inline]
pub fn owned_norm_val(v: &OwnedVal, aff: Affinity) -> OwnedVal {
    match v {
        OwnedVal::Null => OwnedVal::Null,
        OwnedVal::Int(n) => {
            if matches!(aff, Affinity::Real) {
                OwnedVal::Real(*n as f64)
            } else {
                OwnedVal::Int(*n)
            }
        }
        OwnedVal::Real(f) => {
            if (*f).is_nan() {
                OwnedVal::Null
            } else {
                OwnedVal::Real(*f)
            }
        }
        OwnedVal::Text(b) => OwnedVal::Text(b.clone()),
        OwnedVal::Blob(b) => OwnedVal::Blob(b.clone()),
    }
}

#[inline]
pub fn fast_lend(v: &OwnedVal, scratch: &mut Bytes) -> Option<Val> {
    match v {
        OwnedVal::Null => Some(Val::Null),
        OwnedVal::Int(n) => Some(Val::Int(*n)),
        OwnedVal::Real(f) => Some(number_result(*f)),
        OwnedVal::Text(b) => {
            let at = scratch.len() as u64;
            if b.len() as u64 > MAX_BUFFERED_RECORD - at {
                return None;
            }
            scratch.push_bytes(b);
            Some(Val::Text {
                off: at as u32,
                len: b.len() as u64 as u32,
            })
        }
        OwnedVal::Blob(b) => {
            let at = scratch.len() as u64;
            if b.len() as u64 > MAX_BUFFERED_RECORD - at {
                return None;
            }
            scratch.push_bytes(b);
            Some(Val::Blob {
                off: at as u32,
                len: b.len() as u64 as u32,
            })
        }
    }
}

pub fn fast_eval_bin(
    terms: &BoundTerms,
    stored: &WriteRow,
    proposed: &WriteRow,
    bindings: &[OwnedVal],
    x: ExprBin,
    scratch: &mut Bytes,
) -> Option<Val> {
    let q = &terms.arena;
    let Some(a) = fast_eval_val(terms, stored, proposed, bindings, x.lhs, scratch) else {
        return None;
    };
    let Some(b) = fast_eval_val(terms, stored, proposed, bindings, x.rhs, scratch) else {
        return None;
    };
    let buf = Buf {
        row: scratch,
        lits: &q.lits,
        agg: b"",
    };
    if x.op >= OP_ADD && x.op <= OP_MOD {
        return Some(arith(x.op, a, b, buf));
    }
    if x.op == OP_AND || x.op == OP_OR || x.op == OP_SHL || x.op == OP_SHR {
        return Some(bitwise(x.op, a, b, buf));
    }
    let coll = comparison_coll(q, x.lhs, x.rhs);
    let ord = compare(
        a,
        q.facts[x.lhs.raw as usize].aff,
        b,
        q.facts[x.rhs.raw as usize].aff,
        coll,
        buf,
    );
    if x.op == CMP_IS || x.op == CMP_IS_NOT {
        let same = if let Some(want) = expr_truth_literal(q, x.rhs) {
            let tr = truth(a, buf);
            !matches!(tr, Tri::Unknown) && matches!(tr, Tri::True) == want
        } else if let Some(o) = ord {
            matches!(o, Ordering::Equal)
        } else {
            matches!(a, Val::Null) && matches!(b, Val::Null)
        };
        return Some(truth_int(same == (x.op == CMP_IS)));
    }
    Some(cmp_result(x.op, ord))
}

pub fn fast_eval_val(
    terms: &BoundTerms,
    stored: &WriteRow,
    proposed: &WriteRow,
    bindings: &[OwnedVal],
    e: ExprId,
    scratch: &mut Bytes,
) -> Option<Val> {
    let q = &terms.arena;
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(v) => Some(v),
        ExprKind::Truth(b) => Some(truth_int(b)),
        ExprKind::Extension(id) => {
            let k = id as u64;
            let n_ops = q.operands.len() as u64;
            if k < n_ops {
                return fast_lend(&bindings[q.operands[k as usize].slot.raw as usize], scratch);
            }
            let read = terms.reads[(k - n_ops) as usize];
            let raw = match read.target {
                Target::Rowid => Val::Int(if matches!(read.side, RegisterSide::Target) {
                    stored.id
                } else {
                    proposed.id
                }),
                Target::Column(c) => {
                    let Some(lv) = (if matches!(read.side, RegisterSide::Target) {
                        fast_lend(&stored.vals[c.raw as usize], scratch)
                    } else {
                        fast_lend(&proposed.vals[c.raw as usize], scratch)
                    }) else {
                        return None;
                    };
                    lv
                }
            };
            Some(real_affinity(raw, q.facts[e.raw as usize].aff))
        }
        ExprKind::Alias(inner) => fast_eval_val(terms, stored, proposed, bindings, inner, scratch),
        ExprKind::Positive(inner) => {
            fast_eval_val(terms, stored, proposed, bindings, inner, scratch)
        }
        ExprKind::Neg(inner) => {
            let Some(v) = fast_eval_val(terms, stored, proposed, bindings, inner, scratch) else {
                return None;
            };
            Some(arith_neg(
                v,
                Buf {
                    row: scratch,
                    lits: &q.lits,
                    agg: b"",
                },
            ))
        }
        ExprKind::Not(inner) => {
            let Some(v) = fast_eval_val(terms, stored, proposed, bindings, inner, scratch) else {
                return None;
            };
            let tr = truth(
                v,
                Buf {
                    row: scratch,
                    lits: &q.lits,
                    agg: b"",
                },
            );
            Some(match tr {
                Tri::True => Val::Int(0),
                Tri::False => Val::Int(1),
                Tri::Unknown => Val::Null,
            })
        }
        ExprKind::IsNull(x) => {
            let Some(v) = fast_eval_val(terms, stored, proposed, bindings, x.operand, scratch)
            else {
                return None;
            };
            Some(truth_int(matches!(v, Val::Null) != x.negated))
        }
        ExprKind::And(l, r) => {
            let Some(lv) = fast_eval_val(terms, stored, proposed, bindings, l, scratch) else {
                return None;
            };
            let a = truth(
                lv,
                Buf {
                    row: scratch,
                    lits: &q.lits,
                    agg: b"",
                },
            );
            if matches!(a, Tri::False) {
                return Some(Val::Int(0));
            }
            let Some(rv) = fast_eval_val(terms, stored, proposed, bindings, r, scratch) else {
                return None;
            };
            let b = truth(
                rv,
                Buf {
                    row: scratch,
                    lits: &q.lits,
                    agg: b"",
                },
            );
            Some(tri_value(and_tri(a, b)))
        }
        ExprKind::Or(l, r) => {
            let Some(lv) = fast_eval_val(terms, stored, proposed, bindings, l, scratch) else {
                return None;
            };
            let a = truth(
                lv,
                Buf {
                    row: scratch,
                    lits: &q.lits,
                    agg: b"",
                },
            );
            if matches!(a, Tri::True) {
                return Some(Val::Int(1));
            }
            let Some(rv) = fast_eval_val(terms, stored, proposed, bindings, r, scratch) else {
                return None;
            };
            let b = truth(
                rv,
                Buf {
                    row: scratch,
                    lits: &q.lits,
                    agg: b"",
                },
            );
            Some(tri_value(or_tri(a, b)))
        }
        ExprKind::Bin(x) => fast_eval_bin(terms, stored, proposed, bindings, x, scratch),
        _ => None,
    }
}
