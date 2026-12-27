use crate::*;

/// Borrow one cell or one joined tuple. The only values surviving this step are
/// aggregate winners, group samples and admitted result rows. Offsets in computed
/// values refer to the caller's reusable expression scratch, never to a moved view.
#[derive(Clone, Copy, Debug)]
pub struct RowView<'a> {
    pub table: TableRef<'a>,
    pub payload: &'a [u8],
    pub types: &'a [u64],
    pub offsets: &'a [u64],
    pub rowid: i64,
    pub values: &'a [Val],
    pub aggs: &'a [Val],
    pub wins: Option<&'a [Val]>,
    pub missing: bool,
    pub sql: SqlState,
}

impl<'r> RowView<'r> {
    #[inline]
    pub fn buf<'a>(&self, q: &'a Query, scratch: &'a Bytes) -> Buf<'a>
    where
        'r: 'a,
    {
        Buf {
            row: self.payload,
            lits: &q.lits,
            agg: scratch,
        }
    }
}

pub fn read_generated(
    row: &RowView<'_>,
    ci: u32,
    col: &ColSpec,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let mut r = *row;
    r.sql.schema = true;
    if let Some(gens) = row.table.generated {
        for g in gens.iter() {
            if g.col == ci {
                if g.nested {
                    return read_generated_nested(&r, g, col.affinity, tmp);
                }
                let typed = eval_generated(&g.query, &r, col.affinity, tmp)?;
                return lend_owned(&typed, BytesIn::Computed, tmp);
            }
            if g.col > ci {
                break;
            }
        }
    }
    read_generated_unbound(&r, ci, col, tmp)
}

#[inline(never)]
fn read_generated_nested(
    row: &RowView<'_>,
    g: &GenExpr,
    aff: Affinity,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    read_nested(g.col, tmp, |tmp| eval_generated(&g.query, row, aff, tmp))
}

/// Before the table is complete its expressions are bound on each read.
#[cold]
fn read_generated_unbound(
    row: &RowView<'_>,
    ci: u32,
    col: &ColSpec,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    read_nested(ci, tmp, |tmp| {
        let gq = bind_generated_text(row.table, &col.generated_expr)?;
        eval_generated(&gq, row, col.affinity, tmp)
    })
}

#[inline]
pub fn read_col(q: &Query, row: &RowView<'_>, ci: u32, tmp: &mut Bytes) -> Result<Val, Error> {
    if row.missing {
        return Ok(Val::Null);
    }
    if ci == ROWID_COL || is_rowid_col(row.table, ci) {
        return Ok(Val::Int(row.rowid));
    }
    if ci as u64 >= row.table.cols.len() as u64 {
        return Err(Error::Corrupt);
    }
    let col = &row.table.cols[ci as usize];
    if !row.values.is_empty() {
        if ci as u64 >= row.values.len() as u64 {
            return Err(Error::Corrupt);
        }
        let v = row.values[ci as usize];
        if row.wins.is_none()
            && col.is_json_tvf_val
            && let Val::Text { off, len } = v
            && ci as u64 + 2 < row.values.len() as u64
            && matches!(row.values[(ci as u64 + 2) as usize], Val::Null)
        {
            return computed_json(
                &row.payload[off as u64 as usize..(off as u64 + len as u64) as usize],
                tmp,
            );
        }
        return Ok(v);
    }
    if col.generated_virtual {
        return read_generated(row, ci, col, tmp);
    }
    if col.slot < 0 {
        return Err(Error::Unsupported);
    }
    let slot = col.slot as u64;
    if slot >= row.types.len() as u64 {
        if dflt_short_unsupported(&col.dflt) {
            return Err(Error::Unsupported);
        }
        return Ok(col_default(q, ci));
    }
    Ok(real_affinity(
        val_from_serial(
            row.payload,
            row.types[slot as usize],
            row.offsets[slot as usize],
        )?,
        col.affinity,
    ))
}

pub fn truth_int(b: bool) -> Val {
    if b { Val::Int(1) } else { Val::Int(0) }
}

pub fn predicate(q: &Query, row: &RowView<'_>, e: ExprId, tmp: &mut Bytes) -> Result<Tri, Error> {
    let v = eval_expr(q, row, e, tmp)?;
    Ok(truth(v, row.buf(q, tmp)))
}

/// SQLite shifts signed 64-bit integers. Negative counts reverse direction.
/// Counts outside the word size saturate, never mask or overflow on MIN.
pub fn bitwise(op: u8, a: Val, b: Val, buf: Buf<'_>) -> Val {
    if matches!(a, Val::Null) || matches!(b, Val::Null) {
        return Val::Null;
    }
    let left = integer_value(a, buf);
    let right = integer_value(b, buf);
    if op == OP_AND {
        return Val::Int(left & right);
    }
    if op == OP_OR {
        return Val::Int(left | right);
    }
    let down = (op == OP_SHR) != (right < 0);
    if right >= 64 || right <= -64 {
        return Val::Int(if down && left < 0 { -1 } else { 0 });
    }
    let n: i64 = if right < 0 { 0 - right } else { right };
    Val::Int(if down { left >> n } else { left << n })
}

#[inline]
pub fn eval_leaf(q: &Query, row: &RowView<'_>, e: ExprId, tmp: &mut Bytes) -> Result<Val, Error> {
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(v) => {
            if matches!(q.exprs[e.raw as usize].json_lit, JsonLit::Tvf | JsonLit::Fn)
                && !(row.wins.is_some() && q.exprs[e.raw as usize].from_outer)
                && let Val::LitText { off, len } = v
            {
                computed_json(
                    &(&q.lits)[off as u64 as usize..(off as u64 + len as u64) as usize],
                    tmp,
                )
            } else {
                Ok(v)
            }
        }
        ExprKind::Col(ci) => read_col(q, row, ci, tmp),
        ExprKind::Rowid => {
            if row.missing {
                Ok(Val::Null)
            } else {
                Ok(Val::Int(row.rowid))
            }
        }
        _ => eval_expr(q, row, e, tmp),
    }
}

pub fn eval_like_fast(
    q: &Query,
    row: &RowView<'_>,
    x: LikeArg,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let ExprKind::Lit(Val::LitText { off, len }) = q.exprs[x.pattern.raw as usize].kind else {
        return eval_like(q, row, x, tmp);
    };
    let p0 = x.fast_p0 as u64;
    let nlen = x.fast_len as u64;
    let lits = &q.lits;
    let start = off as u64 + p0;
    if p0 > len as u64
        || nlen > len as u64 - p0
        || start > lits.len() as u64
        || nlen > lits.len() as u64 - start
    {
        return eval_like(q, row, x, tmp);
    }
    let a = eval_leaf(q, row, x.operand, tmp)?;
    if matches!(a, Val::Null) {
        return Ok(Val::Null);
    }
    let buf = row.buf(q, tmp);
    let needle = &lits[start as usize..(start + nlen) as usize];
    let hit = if !is_num(a) {
        like_ascii_match_raw(val_bytes(a, buf), needle, x.fast_mode)
    } else if x.fast_mode == LIKE_FAST_ANY {
        true
    } else if let Val::Int(ia) = a {
        let mut sb = [0; 24];
        let slen = write_i64(&mut sb, 0, ia);
        like_ascii_match_raw(&sb[..slen as usize], needle, x.fast_mode)
    } else {
        let mut rendered = Bytes::with_capacity(32);
        push_val(a, buf, &mut rendered);
        like_ascii_match_raw(&rendered, needle, x.fast_mode)
    };
    Ok(truth_int(hit != x.negated))
}

pub fn eval_bin(q: &Query, row: &RowView<'_>, x: ExprBin, tmp: &mut Bytes) -> Result<Val, Error> {
    let a = eval_leaf(q, row, x.lhs, tmp)?;
    let b = eval_leaf(q, row, x.rhs, tmp)?;
    if x.op >= OP_ADD && x.op <= OP_MUL {
        if let Val::Int(ia) = a
            && let Val::Int(ib) = b
        {
            return Ok(arith_int_fast(x.op, ia, ib));
        }
        if matches!(a, Val::Null) || matches!(b, Val::Null) {
            return Ok(Val::Null);
        }
        return Ok(arith(x.op, a, b, row.buf(q, tmp)));
    }
    if x.op == OP_ARROW || x.op == OP_ARROW2 {
        return eval_json_arrow(q, row, x.op, a, b, tmp);
    }
    let buf = row.buf(q, tmp);
    if x.op == OP_DIV || x.op == OP_MOD {
        return Ok(arith(x.op, a, b, buf));
    }
    if x.op == OP_AND || x.op == OP_OR || x.op == OP_SHL || x.op == OP_SHR {
        return Ok(bitwise(x.op, a, b, buf));
    }
    if x.op == OP_CONCAT {
        if matches!(a, Val::Null) || matches!(b, Val::Null) {
            return Ok(Val::Null);
        }
        let mut bytes = Bytes::new();
        push_val(a, buf, &mut bytes);
        push_val(b, buf, &mut bytes);
        return computed(&bytes, true, tmp);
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
            let t = truth(a, buf);
            !matches!(t, Tri::Unknown) && matches!(t, Tri::True) == want
        } else if let Some(o) = ord {
            matches!(o, Ordering::Equal)
        } else {
            matches!(a, Val::Null) && matches!(b, Val::Null)
        };
        return Ok(truth_int(same == (x.op == CMP_IS)));
    }
    Ok(cmp_result(x.op, ord))
}

pub fn expr_truth_literal(q: &Query, e: ExprId) -> Option<bool> {
    let mut cur = e;
    let mut steps: u32 = 0;
    while steps < MAX_EXPR_DEPTH {
        let node = q.exprs[cur.raw as usize];
        if steps > 0 && node.collate.is_some() {
            return None;
        }
        match node.kind {
            ExprKind::Truth(want) => return Some(want),
            ExprKind::Alias(inner) => {
                if (node.hint & EXPR_HINT_STRIP_DECL_COLL) != 0 {
                    return None;
                }
                cur = inner;
            }
            _ => return None,
        }
        steps += 1;
    }
    None
}

pub fn eval_in(q: &Query, row: &RowView<'_>, x: InList, tmp: &mut Bytes) -> Result<Val, Error> {
    if x.count == 0 {
        return Ok(truth_int(x.negated));
    }
    let v = eval_expr(q, row, x.operand, tmp)?;
    let aff = q.facts[x.operand.raw as usize].aff;
    let coll = expr_coll(q, x.operand);
    let mut unknown = false;
    for i in 0..x.count as u64 {
        let item = eval_expr(q, row, q.args[(x.first as u64 + i) as usize], tmp)?;
        match compare(v, aff, item, Affinity::None, coll, row.buf(q, tmp)) {
            None => {
                unknown = true;
            }
            Some(ord) => {
                if matches!(ord, Ordering::Equal) {
                    return Ok(truth_int(!x.negated));
                }
            }
        }
    }
    if unknown {
        Ok(Val::Null)
    } else {
        Ok(truth_int(x.negated))
    }
}

pub fn eval_between(
    q: &Query,
    row: &RowView<'_>,
    x: BetweenArg,
    hint: u8,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    let val = eval_expr(q, row, x.operand, tmp)?;
    let lo = eval_expr(q, row, x.lo, tmp)?;
    let aff = q.facts[x.operand.raw as usize].aff;
    let low = compare(
        val,
        aff,
        lo,
        q.facts[x.lo.raw as usize].aff,
        comparison_coll(q, x.operand, x.lo),
        row.buf(q, tmp),
    );
    let is_true = (hint & EXPR_HINT_BET_TRUE) != 0;
    let is_false = (hint & EXPR_HINT_BET_FALSE) != 0;
    if is_true || is_false {
        if low == Some(Ordering::Less) {
            return Ok(truth_int(x.negated));
        }
        let skip_null = if is_true { !x.negated } else { x.negated };
        if skip_null && low.is_none() {
            return Ok(Val::Null);
        }
    }
    let hi = eval_expr(q, row, x.hi, tmp)?;
    let high = compare(
        val,
        aff,
        hi,
        q.facts[x.hi.raw as usize].aff,
        comparison_coll(q, x.operand, x.hi),
        row.buf(q, tmp),
    );
    if low == Some(Ordering::Less) || high == Some(Ordering::Greater) {
        return Ok(truth_int(x.negated));
    }
    if low.is_none() || high.is_none() {
        return Ok(Val::Null);
    }
    Ok(truth_int(!x.negated))
}

pub fn eval_expr(q: &Query, row: &RowView<'_>, e: ExprId, tmp: &mut Bytes) -> Result<Val, Error> {
    let node_hint = q.exprs[e.raw as usize].hint;
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(v) => {
            if matches!(q.exprs[e.raw as usize].json_lit, JsonLit::Tvf | JsonLit::Fn)
                && !(row.wins.is_some() && q.exprs[e.raw as usize].from_outer)
                && let Val::LitText { off, len } = v
            {
                computed_json(
                    &(&q.lits)[off as u64 as usize..(off as u64 + len as u64) as usize],
                    tmp,
                )
            } else {
                Ok(v)
            }
        }
        ExprKind::Truth(b) => Ok(truth_int(b)),
        ExprKind::Rowid => {
            if row.missing {
                Ok(Val::Null)
            } else {
                Ok(Val::Int(row.rowid))
            }
        }
        ExprKind::Col(ci) => read_col(q, row, ci, tmp),
        ExprKind::Alias(inner) => {
            if (node_hint & EXPR_HINT_SCALAR_SUB) != 0 {
                let mut cur = inner;
                let mut hops: u32 = 0;
                while hops < MAX_EXPR_DEPTH {
                    match q.exprs[cur.raw as usize].kind {
                        ExprKind::Alias(next) => {
                            cur = next;
                            hops += 1;
                        }
                        _ => break,
                    }
                }
                if matches!(
                    q.exprs[cur.raw as usize].json_lit,
                    JsonLit::Tvf | JsonLit::Fn
                ) && let ExprKind::Lit(Val::LitText { off, len }) =
                    q.exprs[cur.raw as usize].kind
                {
                    return computed_json(
                        &(&q.lits)[off as u64 as usize..(off as u64 + len as u64) as usize],
                        tmp,
                    );
                }
            }
            eval_expr(q, row, inner, tmp)
        }
        ExprKind::Positive(inner) => eval_expr(q, row, inner, tmp),
        ExprKind::Neg(inner) => {
            let v = eval_expr(q, row, inner, tmp)?;
            Ok(arith_neg(v, row.buf(q, tmp)))
        }
        ExprKind::Not(inner) => match predicate(q, row, inner, tmp)? {
            Tri::True => Ok(Val::Int(0)),
            Tri::False => Ok(Val::Int(1)),
            Tri::Unknown => Ok(Val::Null),
        },
        ExprKind::CmpCol(x) => {
            let left = read_col(q, row, x.col, tmp)?;
            Ok(cmp_result(
                x.op,
                compare(left, x.aff, x.lit, Affinity::None, x.coll, row.buf(q, tmp)),
            ))
        }
        ExprKind::Bin(x) => eval_bin(q, row, x, tmp),
        ExprKind::And(x, y) => {
            let a = predicate(q, row, x, tmp)?;
            if matches!(a, Tri::False) {
                return Ok(Val::Int(0));
            }
            Ok(tri_value(and_tri(a, predicate(q, row, y, tmp)?)))
        }
        ExprKind::Or(x, y) => {
            let a = predicate(q, row, x, tmp)?;
            if matches!(a, Tri::True) {
                return Ok(Val::Int(1));
            }
            Ok(tri_value(or_tri(a, predicate(q, row, y, tmp)?)))
        }
        ExprKind::IsNull(x) => {
            let v = eval_expr(q, row, x.operand, tmp)?;
            Ok(truth_int(matches!(v, Val::Null) != x.negated))
        }
        ExprKind::Between(x) => eval_between(q, row, x, node_hint, tmp),
        ExprKind::SetTest(x) => eval_set(q, row, x, tmp),
        ExprKind::InList(x) => eval_in(q, row, x, tmp),
        ExprKind::Like(x) => {
            if x.fast_mode != LIKE_FAST_NONE {
                eval_like_fast(q, row, x, tmp)
            } else {
                eval_like(q, row, x, tmp)
            }
        }
        ExprKind::Call(x) => eval_call(q, row, x, tmp),
        ExprKind::Agg(i) => {
            if i as u64 >= row.aggs.len() as u64 {
                return Err(Error::Unsupported);
            }
            Ok(row.aggs[i as usize])
        }
        ExprKind::Win(i) => {
            let Some(ws) = row.wins else {
                return Err(Error::Unsupported);
            };
            if i as u64 >= ws.len() as u64 {
                return Err(Error::Unsupported);
            }
            Ok(ws[i as usize])
        }
        ExprKind::Name(_) | ExprKind::Star => Err(Error::NotFound),
        ExprKind::Extension(_) => Err(Error::Corrupt),
    }
}

/// A REAL column stores integral values as integers but reads them back as REAL.
pub fn real_affinity(v: Val, aff: Affinity) -> Val {
    if matches!(aff, Affinity::Real)
        && let Val::Int(n) = v
    {
        return Val::Real(n as f64);
    }
    v
}

pub fn tri_value(t: Tri) -> Val {
    match t {
        Tri::True => Val::Int(1),
        Tri::False => Val::Int(0),
        Tri::Unknown => Val::Null,
    }
}

pub fn and_tri(a: Tri, b: Tri) -> Tri {
    if matches!(a, Tri::False) || matches!(b, Tri::False) {
        return Tri::False;
    }
    if matches!(a, Tri::Unknown) || matches!(b, Tri::Unknown) {
        return Tri::Unknown;
    }
    Tri::True
}

pub fn or_tri(a: Tri, b: Tri) -> Tri {
    if matches!(a, Tri::True) || matches!(b, Tri::True) {
        return Tri::True;
    }
    if matches!(a, Tri::Unknown) || matches!(b, Tri::Unknown) {
        return Tri::Unknown;
    }
    Tri::False
}

/// Turns a comparison ordering into SQLite's integer truth value.
pub fn cmp_result(op: u8, ord: Option<Ordering>) -> Val {
    match ord {
        None => Val::Null,
        Some(o) => {
            let hit = if op == CMP_EQ {
                matches!(o, Ordering::Equal)
            } else if op == CMP_NE {
                !matches!(o, Ordering::Equal)
            } else if op == CMP_LT {
                matches!(o, Ordering::Less)
            } else if op == CMP_LE {
                !matches!(o, Ordering::Greater)
            } else if op == CMP_GT {
                matches!(o, Ordering::Greater)
            } else if op == CMP_GE {
                !matches!(o, Ordering::Less)
            } else {
                false
            };
            if hit { Val::Int(1) } else { Val::Int(0) }
        }
    }
}
