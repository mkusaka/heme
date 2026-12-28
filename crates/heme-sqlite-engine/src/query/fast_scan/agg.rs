use crate::*;

// ---- aggregate scans -----------------------------------------------------------
/// An aggregate whose integer inputs step in registers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FastAggOp {
    CountStar,
    CountCol,
    Sum,
    Total,
    Avg,
    Min,
    Max,
}

/// Unary scalar wrapped directly around a local column in `fast_agg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FastUnaryOp {
    None,
    Length,
    Octets,
    Abs,
}

pub const NO_ARITH: u32 = u32::MAX;

pub const ASCII_SWAR_LO: u64 = 0x0101_0101_0101_0101;

pub const ASCII_SWAR_HI: u64 = 0x8080_8080_8080_8080;

#[derive(Clone, Copy, Debug)]
pub struct FastAggTerm {
    pub op: FastAggOp,
    pub col: LocalCol,
    pub affinity: Affinity,
    pub coll: Collation,
    pub unary: FastUnaryOp,
}

#[derive(Clone, Copy, Debug)]
pub enum FastAggMode {
    Ungrouped,
    Grouped(LocalCol),
}

/// One table, at most one integer-or-NULL group key, bare-column, unary scalar
/// (`length`, `octet_length`, `abs`) or simple arithmetic aggregates, and a
/// local aggregate filter.
#[derive(Debug)]
pub struct FastAggPlan {
    pub mode: FastAggMode,
    pub terms: Vec<FastAggTerm>,
    pub ariths: Vec<LocalArith>,
    pub term_arith: Vec<u32>,
    pub filter: AggFilter,
    pub need: u64,
    pub has_unary: bool,
    pub sample_minmax: i32,
}

#[inline]
pub fn unary_scalar(u: FastUnaryOp) -> Scalar {
    match u {
        FastUnaryOp::Length => Scalar::Length,
        FastUnaryOp::Octets => Scalar::Octets,
        FastUnaryOp::Abs => Scalar::Abs,
        FastUnaryOp::None => Scalar::Abs,
    }
}

/// A single-argument `length(col)`, `octet_length(col)`, or `abs(col)` over a
/// bare local column or rowid, through alias wrappers.
pub fn local_unary(
    q: &Query,
    t: TableRef<'_>,
    e: ExprId,
) -> Option<(FastUnaryOp, LocalCol, Affinity)> {
    let ExprKind::Call(c) = q.exprs[gs_target(q, e).raw as usize].kind else {
        return None;
    };
    if c.count != 1 || c.first as u64 >= q.args.len() as u64 {
        return None;
    }
    let op = match c.func {
        Scalar::Length => FastUnaryOp::Length,
        Scalar::Octets => FastUnaryOp::Octets,
        Scalar::Abs => FastUnaryOp::Abs,
        _ => return None,
    };
    let (col, affinity) = local_expr(q, t, q.args[c.first as u64 as usize])?;
    Some((op, col, affinity))
}

/// Non-zero iff `w` contains `0x00` or a byte `>= 0x80`.
#[inline]
pub fn swar_non_ascii_or_nul(w: u64) -> u64 {
    (w.wrapping_sub(ASCII_SWAR_LO) | w) & ASCII_SWAR_HI
}

/// Cold fallback for UTF-8 `TEXT` containing `0x00` or bytes `>= 0x80`, matching
/// `eval_unary(.Length)` exactly (including `utf8_step` on malformed bytes).
#[cold]
pub fn text_len_nul_slow(raw: &[u8]) -> i64 {
    let mut count: i64 = 0;
    let mut at: u64 = 0;
    while at < raw.len() as u64 && raw[at as usize] != 0 {
        at = utf8_step(raw, at);
        count += 1;
    }
    count
}

/// Character length of UTF-8 `TEXT` up to the first `0x00`, identical to
/// `eval_unary(.Length)`. Returns `raw.len` when every byte is in `0x01..=0x7f`.
#[inline]
pub fn text_len_fast(raw: &[u8]) -> i64 {
    let n = raw.len() as u64;
    if n >= 32 {
        let v1 = U8x32::splat(1);
        let v80 = U8x32::splat(0x80);
        let mut bad = U8x32::splat(0);
        let limit = n.wrapping_sub(32);
        let mut i = 0u64;
        while i <= limit {
            let v = U8x32::load(raw, i);
            bad = bad | (v - v1) | v;
            i = i.wrapping_add(32);
        }
        if i < n {
            let v = U8x32::load(raw, n.wrapping_sub(32));
            bad = bad | (v - v1) | v;
        }
        if bad.ge_lanes(v80).bitmask() == 0 {
            return n as i64;
        }
        return text_len_nul_slow(raw);
    }
    if n >= 16 {
        let v1 = U8x16::splat(1);
        let v80 = U8x16::splat(0x80);
        let a = U8x16::load(raw, 0);
        let b = U8x16::load(raw, n.wrapping_sub(16));
        let bad = (a - v1) | a | (b - v1) | b;
        if bad.ge_lanes(v80).bitmask() == 0 {
            return n as i64;
        }
        return text_len_nul_slow(raw);
    }
    if n >= 8 {
        let w0 = load_u64_le(raw, 0);
        let w1 = load_u64_le(raw, n.wrapping_sub(8));
        if (swar_non_ascii_or_nul(w0) | swar_non_ascii_or_nul(w1)) == 0 {
            return n as i64;
        }
        return text_len_nul_slow(raw);
    }
    let mut bad = 0u64;
    for i in 0..n {
        let b = raw[i as usize] as u64;
        bad = bad | b.wrapping_sub(1) | b;
    }
    if (bad & 0x80) == 0 {
        return n as i64;
    }
    text_len_nul_slow(raw)
}

/// Evaluate a unary scalar directly into an integer or NULL without allocating.
/// Returns `.Other` for numeric formatting, `REAL` affinity `abs`, `abs(i64::MIN)`,
/// or stored `NaN` so `fold_terms` delegates directly to `eval_unary`.
#[inline(always)]
pub fn eval_unary_fast(
    unary: FastUnaryOp,
    col: LocalCol,
    affinity: Affinity,
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
) -> LocalNum {
    match unary {
        FastUnaryOp::Length => {
            let LocalCol::Field(i) = col else {
                return LocalNum::Other;
            };
            if i >= f.count || i >= LOCAL_FIELDS {
                return LocalNum::Null;
            }
            let serial = f.types[i as usize];
            if serial == 0 {
                return LocalNum::Null;
            }
            if serial >= 12 {
                let width = (serial - 12) >> 1u64;
                if (serial & 1) == 0 {
                    return LocalNum::Int(width as i64);
                }
                let off = f.offs[i as usize];
                return LocalNum::Int(text_len_fast(
                    &payload[off as usize..(off + width) as usize],
                ));
            }
            LocalNum::Other
        }
        FastUnaryOp::Octets => {
            let LocalCol::Field(i) = col else {
                return LocalNum::Other;
            };
            if i >= f.count || i >= LOCAL_FIELDS {
                return LocalNum::Null;
            }
            let serial = f.types[i as usize];
            if serial == 0 {
                return LocalNum::Null;
            }
            if serial >= 12 {
                return LocalNum::Int(((serial - 12) >> 1u64) as i64);
            }
            LocalNum::Other
        }
        FastUnaryOp::Abs => match f.num(payload, rowid, col) {
            LocalNum::Null => LocalNum::Null,
            LocalNum::Int(v) => {
                if matches!(affinity, Affinity::Real) || v == i64::MIN {
                    LocalNum::Other
                } else {
                    LocalNum::Int(if v < 0 { 0i64.wrapping_sub(v) } else { v })
                }
            }
            LocalNum::Other => LocalNum::Other,
        },
        FastUnaryOp::None => LocalNum::Other,
    }
}

/// A finished aggregate, a shape this scan does not serve (another
/// specialization may), or a row met mid-scan that only the general executor
/// can serve, which therefore runs next.
#[derive(Clone, Copy, Debug)]
pub enum FastAggRun {
    Done(Outcome),
    Ineligible,
    BailToGeneric,
}

pub fn fast_agg_plan(q: &Query, t: TableRef<'_>) -> Option<FastAggPlan> {
    if !q.has_agg || has_win_syntax(q) || t.root == 0 || t.without_rowid {
        return None;
    }
    if q.group_by.len() > 1
        || q.having.is_some()
        || !q.arms.is_empty()
        || q.sources.len() != 1
        || !q.value_rows.is_empty()
    {
        return None;
    }
    if matches!(q.sources[0].hint, IndexHint::Force(_)) {
        return None;
    }
    let Some(filter) = agg_filter(q, t, q.filter) else {
        return None;
    };
    let need = filter.need;
    let mut plan = FastAggPlan {
        mode: FastAggMode::Ungrouped,
        terms: Vec::new(),
        filter,
        need,
        ariths: Vec::new(),
        term_arith: Vec::new(),
        has_unary: false,
        sample_minmax: -1,
    };
    let mut has_minmax = false;
    if q.group_by.len() == 1 {
        // A REAL column reads integer keys back as REAL; leave those to grouping.
        let Some((col, affinity)) = local_expr(q, t, q.group_by[0]) else {
            return None;
        };
        if matches!(affinity, Affinity::Real) {
            return None;
        }
        plan.mode = FastAggMode::Grouped(col);
        plan.need = plan.need.max(col.need());
    }
    for &spec in q.agg_args.iter() {
        if spec.distinct || spec.filter.is_some() || spec.separator.is_some() {
            return None;
        }
        let op = match spec.func {
            Aggregate::Count => {
                if spec.arg.is_none() {
                    FastAggOp::CountStar
                } else {
                    FastAggOp::CountCol
                }
            }
            Aggregate::Sum => FastAggOp::Sum,
            Aggregate::Total => FastAggOp::Total,
            Aggregate::Avg => FastAggOp::Avg,
            Aggregate::Min => FastAggOp::Min,
            Aggregate::Max => FastAggOp::Max,
            Aggregate::Concat => return None,
        };
        if matches!(op, FastAggOp::Min | FastAggOp::Max) {
            has_minmax = true;
        }
        let mut term = FastAggTerm {
            op,
            col: LocalCol::Rowid,
            affinity: Affinity::Integer,
            coll: Collation::Binary,
            unary: FastUnaryOp::None,
        };
        let mut arith_idx = NO_ARITH;
        if let Some(e) = spec.arg {
            if let Some((col, affinity)) = local_expr(q, t, e) {
                term = FastAggTerm {
                    op,
                    col,
                    affinity,
                    coll: expr_coll(q, e),
                    unary: FastUnaryOp::None,
                };
                plan.need = plan.need.max(col.need());
            } else if let Some((unary, col, affinity)) = local_unary(q, t, e) {
                term = FastAggTerm {
                    op,
                    col,
                    affinity,
                    coll: expr_coll(q, e),
                    unary,
                };
                plan.has_unary = true;
                plan.need = plan.need.max(col.need());
            } else if let Some((la, aneed)) = local_arith(q, t, e) {
                arith_idx = plan.ariths.len() as u64 as u32;
                plan.ariths.push(la);
                term = FastAggTerm {
                    op,
                    col: LocalCol::Rowid,
                    affinity: Affinity::None,
                    coll: expr_coll(q, e),
                    unary: FastUnaryOp::None,
                };
                plan.need = plan.need.max(aneed);
            } else {
                return None;
            }
        } else if !matches!(op, FastAggOp::CountStar) {
            return None;
        }
        if arith_idx != NO_ARITH && plan.term_arith.is_empty() {
            plan.term_arith = vec![NO_ARITH; plan.terms.len()];
        }
        if arith_idx != NO_ARITH || !plan.term_arith.is_empty() {
            plan.term_arith.push(arith_idx);
        }
        plan.terms.push(term);
    }
    // Generic `emit_group` replaces a group's retained sample when a later row wins
    // the last MIN/MAX (growing or shrinking `buckets.retained`). Decline sampled
    // grouped unary MIN/MAX queries so baseline retention limits and error order match.
    if matches!(plan.mode, FastAggMode::Grouped(_))
        && q.needs_sample
        && plan.has_unary
        && has_minmax
    {
        return None;
    }
    if q.needs_sample && has_minmax {
        for a in 0..plan.terms.len() as u64 {
            if matches!(plan.terms[a as usize].op, FastAggOp::Min | FastAggOp::Max) {
                plan.sample_minmax = a as i32;
            }
        }
    }
    // Bounded walks validate pooled leaves upfront via `seek_layout` and skip
    // `scan_point` on cold windows, changing error semantics vs canonical scans.
    let bounded = plan.filter.base.range.lo != i64::MIN || plan.filter.base.range.hi != i64::MAX;
    if plan.has_unary && bounded {
        return None;
    }
    for c in q.cols.iter() {
        if !fast_agg_output(q, t, c.expr, plan.mode) {
            return None;
        }
    }
    for &o in q.order.iter() {
        if !fast_agg_output(q, t, o.expr, plan.mode) {
            return None;
        }
    }
    Some(plan)
}

/// An output reads an aggregate or the group key. Any other column would come
/// from a sampled row, which only the general executor chooses.
pub fn fast_agg_output(q: &Query, t: TableRef<'_>, e: ExprId, mode: FastAggMode) -> bool {
    if matches!(q.exprs[gs_target(q, e).raw as usize].kind, ExprKind::Agg(_)) {
        return true;
    }
    let FastAggMode::Grouped(key) = mode else {
        return false;
    };
    matches!(local_expr(q, t, e), Some((col, _)) if col == key)
}

/// Step an integer input in registers. `false` leaves the state untouched for
/// `add_agg`, which owns overflow and mixed storage classes.
#[inline]
pub fn int_step(op: FastAggOp, i: i64, a: &mut AggState) -> bool {
    match op {
        FastAggOp::CountStar | FastAggOp::CountCol => {}
        FastAggOp::Sum | FastAggOp::Total | FastAggOp::Avg => {
            if !exact_term(a, i) {
                return false;
            }
        }
        FastAggOp::Min | FastAggOp::Max => {
            if a.best_tag == BEST_NONE {
                a.best_tag = BEST_INT;
                a.isum = i;
            } else if a.best_tag == BEST_INT {
                if (matches!(op, FastAggOp::Min) && i < a.isum)
                    || (matches!(op, FastAggOp::Max) && i > a.isum)
                {
                    a.isum = i;
                }
            } else {
                return false;
            }
        }
    }
    a.count += 1;
    true
}

/// An ungrouped aggregate's integer state in registers: exactly the `count`,
/// `isum` and integer `best` its fresh `AggState` would hold.
#[derive(Clone, Copy, Debug)]
pub struct IntAcc {
    pub count: u64,
    pub isum: i64,
    pub best: Option<i64>,
}

impl IntAcc {
    /// `int_step` on registers.
    #[inline]
    pub fn step(&mut self, op: FastAggOp, i: i64) -> bool {
        match op {
            FastAggOp::CountStar | FastAggOp::CountCol => {}
            FastAggOp::Sum | FastAggOp::Total | FastAggOp::Avg => {
                let Some(next) = add_i(self.isum, i) else {
                    return false;
                };
                self.isum = next;
            }
            FastAggOp::Min | FastAggOp::Max => match self.best {
                Some(b) => {
                    if (matches!(op, FastAggOp::Min) && i < b)
                        || (matches!(op, FastAggOp::Max) && i > b)
                    {
                        self.best = Some(i);
                    }
                }
                None => {
                    self.best = Some(i);
                }
            },
        }
        self.count += 1;
        true
    }
}

/// Step the row's bare-column terms in registers, in order. Returns the first
/// term registers cannot hold, which `fold_terms` takes from there.
/// Reads fields directly from `terms[a]` to avoid copying the 32-byte struct via
/// `%ymm` (which would trigger a 32-to-1-byte store-forwarding stall and `vzeroupper`).
#[inline]
pub fn hold_terms(
    terms: &[FastAggTerm],
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    regs: &mut [IntAcc; 8],
) -> u64 {
    let n = (terms.len() as u64).min(8);
    for a in 0..n {
        let op = terms[a as usize].op;
        if matches!(op, FastAggOp::CountStar) {
            regs[a as usize].count += 1;
            continue;
        }
        let num = f.num(payload, rowid, terms[a as usize].col);
        if matches!(num, LocalNum::Null) {
            continue;
        }
        if let LocalNum::Int(i) = num
            && !matches!(terms[a as usize].affinity, Affinity::Real)
            && regs[a as usize].step(op, i)
        {
            continue;
        }
        return a;
    }
    terms.len() as u64
}

/// Variant of `hold_terms` when at least one term is a `LocalArith` expression.
#[inline]
pub fn hold_terms_arith(
    plan: &FastAggPlan,
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    regs: &mut [IntAcc; 8],
) -> u64 {
    let terms = &plan.terms;
    let n = (terms.len() as u64).min(8);
    for a in 0..n {
        let op = terms[a as usize].op;
        if matches!(op, FastAggOp::CountStar) {
            regs[a as usize].count += 1;
            continue;
        }
        let ai = plan.term_arith[a as usize];
        let num = if ai == NO_ARITH {
            f.num(payload, rowid, terms[a as usize].col)
        } else {
            plan.ariths[ai as usize].eval_int(f, payload, rowid)
        };
        if matches!(num, LocalNum::Null) {
            continue;
        }
        if let LocalNum::Int(i) = num
            && !matches!(terms[a as usize].affinity, Affinity::Real)
            && regs[a as usize].step(op, i)
        {
            continue;
        }
        return a;
    }
    terms.len() as u64
}

/// Variant of `hold_terms` when at least one term wraps a local column in a unary
/// scalar (`length`, `octet_length`, `abs`), optionally alongside `LocalArith` terms.
#[inline]
pub fn hold_terms_unary(
    plan: &FastAggPlan,
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    regs: &mut [IntAcc; 8],
) -> u64 {
    let terms = &plan.terms;
    let n = (terms.len() as u64).min(8);
    let has_arith = !plan.term_arith.is_empty();
    for a in 0..n {
        let op = terms[a as usize].op;
        if matches!(op, FastAggOp::CountStar) {
            regs[a as usize].count += 1;
            continue;
        }
        let unary = terms[a as usize].unary;
        let num = if !matches!(unary, FastUnaryOp::None) {
            eval_unary_fast(
                unary,
                terms[a as usize].col,
                terms[a as usize].affinity,
                f,
                payload,
                rowid,
            )
        } else if has_arith && plan.term_arith[a as usize] != NO_ARITH {
            plan.ariths[plan.term_arith[a as usize] as usize].eval_int(f, payload, rowid)
        } else {
            let raw = f.num(payload, rowid, terms[a as usize].col);
            if matches!(raw, LocalNum::Int(_))
                && matches!(terms[a as usize].affinity, Affinity::Real)
            {
                LocalNum::Other
            } else {
                raw
            }
        };
        if matches!(num, LocalNum::Null) {
            continue;
        }
        if let LocalNum::Int(i) = num
            && regs[a as usize].step(op, i)
        {
            continue;
        }
        return a;
    }
    terms.len() as u64
}

/// Flush ungrouped register accumulators into group 0 and fold `from..` of the row.
#[cold]
pub fn fast_agg_spill(
    q: &Query,
    plan: &FastAggPlan,
    from: u64,
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    regs: [IntAcc; 8],
    buckets: &mut Buckets,
) -> Result<(), Error> {
    release_terms(regs, plan.terms.len() as u64, &mut buckets.groups[0]);
    let mut dummy = false;
    fold_terms(
        q,
        plan,
        from,
        f,
        payload,
        rowid,
        0,
        &mut buckets.groups[0].aggs,
        &mut buckets.aux,
        &mut buckets.retained,
        &mut dummy,
    )
}

/// Hand the registers to the still-fresh states they stand for.
pub fn release_terms(regs: [IntAcc; 8], n: u64, g: &mut Group) {
    for a in 0..n {
        g.aggs[a as usize].count = regs[a as usize].count;
        g.aggs[a as usize].isum = regs[a as usize].isum;
        if let Some(b) = regs[a as usize].best {
            g.aggs[a as usize].best_tag = BEST_INT;
            g.aggs[a as usize].isum = b;
        }
    }
}

/// Fold terms `from..` of the current row into `aggs[base..]`.
#[inline]
pub fn fold_terms(
    q: &Query,
    plan: &FastAggPlan,
    from: u64,
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    base: u64,
    aggs: &mut Vec<AggState>,
    aux: &mut AggAux,
    retained: &mut u64,
    replace_sample: &mut bool,
) -> Result<(), Error> {
    let buf = Buf {
        row: payload,
        lits: &q.lits,
        agg: b"",
    };
    let has_arith = !plan.term_arith.is_empty();
    for a in from..plan.terms.len() as u64 {
        let slot = base + a;
        let term = plan.terms[a as usize];
        let track = plan.sample_minmax >= 0 && a as i32 == plan.sample_minmax;
        if matches!(term.op, FastAggOp::CountStar) {
            aggs[slot as usize].count += 1;
            continue;
        }
        if !matches!(term.unary, FastUnaryOp::None) {
            let num = eval_unary_fast(term.unary, term.col, term.affinity, f, payload, rowid);
            if matches!(num, LocalNum::Null) {
                if track && aggs[slot as usize].best_tag == BEST_NONE {
                    *replace_sample = true;
                }
                continue;
            }
            let prev_tag = if track {
                aggs[slot as usize].best_tag
            } else {
                BEST_NONE
            };
            let prev_val = if track { aggs[slot as usize].isum } else { 0 };
            if let LocalNum::Int(i) = num
                && int_step(term.op, i, &mut aggs[slot as usize])
            {
                if track
                    && (aggs[slot as usize].best_tag != prev_tag
                        || aggs[slot as usize].isum != prev_val)
                {
                    *replace_sample = true;
                }
                continue;
            }
            let v = if let LocalNum::Int(i) = num {
                Val::Int(i)
            } else {
                let arg = f.val(payload, rowid, term.col, term.affinity)?;
                let mut scratch = Bytes::new();
                eval_unary(unary_scalar(term.unary), arg, buf, &mut scratch)?
            };
            let won = add_agg(
                q.agg_args[a as usize],
                v,
                Val::Null,
                buf,
                term.coll,
                &mut aggs[slot as usize],
                aux,
                retained,
            )?;
            if track && won {
                *replace_sample = true;
            }
            continue;
        }
        if has_arith && plan.term_arith[a as usize] != NO_ARITH {
            let la = plan.ariths[plan.term_arith[a as usize] as usize];
            if !aggs[slot as usize].real {
                let num = la.eval_int(f, payload, rowid);
                if matches!(num, LocalNum::Null) {
                    if track && aggs[slot as usize].best_tag == BEST_NONE {
                        *replace_sample = true;
                    }
                    continue;
                }
                let prev_tag = if track {
                    aggs[slot as usize].best_tag
                } else {
                    BEST_NONE
                };
                let prev_val = if track { aggs[slot as usize].isum } else { 0 };
                if let LocalNum::Int(i) = num
                    && int_step(term.op, i, &mut aggs[slot as usize])
                {
                    if track
                        && (aggs[slot as usize].best_tag != prev_tag
                            || aggs[slot as usize].isum != prev_val)
                    {
                        *replace_sample = true;
                    }
                    continue;
                }
            }
            let v = la.eval_val(f, payload, rowid, buf)?;
            let won = add_agg(
                q.agg_args[a as usize],
                v,
                Val::Null,
                buf,
                term.coll,
                &mut aggs[slot as usize],
                aux,
                retained,
            )?;
            if track && won {
                *replace_sample = true;
            }
            continue;
        }
        let num = f.num(payload, rowid, term.col);
        if matches!(num, LocalNum::Null) {
            if track && aggs[slot as usize].best_tag == BEST_NONE {
                *replace_sample = true;
            }
            continue;
        }
        let prev_tag = if track {
            aggs[slot as usize].best_tag
        } else {
            BEST_NONE
        };
        let prev_val = if track { aggs[slot as usize].isum } else { 0 };
        if let LocalNum::Int(i) = num
            && !matches!(term.affinity, Affinity::Real)
            && int_step(term.op, i, &mut aggs[slot as usize])
        {
            if track
                && (aggs[slot as usize].best_tag != prev_tag
                    || aggs[slot as usize].isum != prev_val)
            {
                *replace_sample = true;
            }
            continue;
        }
        let v = f.val(payload, rowid, term.col, term.affinity)?;
        let won = add_agg(
            q.agg_args[a as usize],
            v,
            Val::Null,
            buf,
            term.coll,
            &mut aggs[slot as usize],
            aux,
            retained,
        )?;
        if track && won {
            *replace_sample = true;
        }
    }
    Ok(())
}

/// A group's first row, or a later row winning the last MIN/MAX: its rowid and,
/// when an output reads one, its sample.
pub fn first_row(
    q: &Query,
    t: TableRef<'_>,
    payload: &[u8],
    rowid: i64,
    sample: &mut Rec,
    gi: u64,
    buckets: &mut Buckets,
) -> Result<(), Error> {
    buckets.groups[gi as usize].rowid = rowid;
    buckets.groups[gi as usize].missing = false;
    if !q.needs_sample {
        return Ok(());
    }
    rec_fill(payload, q.need, sample)?;
    let row = RowView {
        table: t,
        payload,
        rowid,
        types: &sample.types,
        offsets: &sample.offs,
        aggs: &[],
        values: &[],
        sql: q.sql,
        wins: None,
        missing: false,
    };
    save_sample(&row, gi, buckets)
}

/// Fold one local row into its group, exactly as `emit_group` would. While
/// `held`, an ungrouped scan's fresh states step in `regs` instead.
pub fn fast_agg_row(
    q: &Query,
    t: TableRef<'_>,
    plan: &FastAggPlan,
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    held: &mut bool,
    regs: &mut [IntAcc; 8],
    hits: &mut Vec<GsEntry>,
    sample: &mut Rec,
    buckets: &mut Buckets,
) -> Result<ScanOutcome, Error> {
    let gi: u64 = match plan.mode {
        FastAggMode::Ungrouped => {
            if !buckets.groups.is_empty() {
                0
            } else {
                buckets.key.clear();
                group_for_key(q, buckets)?
            }
        }
        FastAggMode::Grouped(col) => {
            let key = match f.num(payload, rowid, col) {
                LocalNum::Int(i) => Val::Int(i),
                LocalNum::Null => Val::Null,
                LocalNum::Other => return Ok(ScanOutcome::Bail),
            };
            let Some(k) = gs_key(key) else {
                return Ok(ScanOutcome::Bail);
            };
            gs_group(
                q,
                k,
                key,
                Buf {
                    row: payload,
                    lits: &q.lits,
                    agg: b"",
                },
                hits,
                buckets,
            )?
        }
    };
    let from = if *held {
        if !plan.has_unary && plan.term_arith.is_empty() {
            hold_terms(&plan.terms, f, payload, rowid, regs)
        } else if plan.has_unary {
            hold_terms_unary(plan, f, payload, rowid, regs)
        } else {
            hold_terms_arith(plan, f, payload, rowid, regs)
        }
    } else {
        0
    };
    let mut need_sample = buckets.groups[gi as usize].missing;
    if from < plan.terms.len() as u64 {
        if *held {
            release_terms(*regs, plan.terms.len() as u64, &mut buckets.groups[0]);
        }
        *held = false;
        if matches!(plan.mode, FastAggMode::Ungrouped) {
            fold_terms(
                q,
                plan,
                from,
                f,
                payload,
                rowid,
                0,
                &mut buckets.groups[0].aggs,
                &mut buckets.aux,
                &mut buckets.retained,
                &mut need_sample,
            )?;
        } else {
            fold_terms(
                q,
                plan,
                from,
                f,
                payload,
                rowid,
                gi * plan.terms.len() as u64,
                &mut buckets.aggs,
                &mut buckets.aux,
                &mut buckets.retained,
                &mut need_sample,
            )?;
        }
    }
    if need_sample {
        first_row(q, t, payload, rowid, sample, gi, buckets)?;
    }
    Ok(ScanOutcome::Done)
}

/// The first cell of a proven leaf whose rowid is at least `lo`.
pub fn leaf_floor(page: &[u8], h: PageLayout, s: SeekLayout, lo: i64) -> Result<u64, Error> {
    if h.count == 0 || lo <= s.low {
        return Ok(0);
    }
    if lo > s.high {
        return Ok(h.count);
    }
    // Strictly ascending rowids that span exactly `count` values are dense.
    if (s.high as u64).wrapping_sub(s.low as u64) == h.count - 1 {
        return Ok((lo as u64).wrapping_sub(s.low as u64));
    }
    let mut a = 0u64;
    let mut b = h.count;
    while a < b {
        let mid = (a + b) / 2;
        if table_leaf_cell(page, h.cell(page, mid)?, page.len() as u64)?.rowid < lo {
            a = mid + 1;
        } else {
            b = mid;
        }
    }
    Ok(a)
}

// ---- inline integer leaf scan for ungrouped aggregate scans -------------------
pub const FAST_AGG_MAX_PREDS: u64 = 4;

pub const FAST_AGG_MAX_TERMS: u64 = 8;

#[derive(Clone, Copy, Debug)]
pub struct FastAggPreds {
    pub rhs: [i64; 4],
    pub slot: [u8; 4],
    pub op: [u8; 4],
    pub len: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct FastAggTerms {
    pub slot: [u8; 8],
    pub op: [u8; 8],
    pub len: u8,
    pub need: u8,
}

pub fn fast_agg_slot(col: LocalCol) -> Option<u8> {
    match col {
        LocalCol::Rowid => Some(RANGE_ROWID),
        LocalCol::Field(si) => {
            if si < 8 {
                Some(si as u8)
            } else {
                None
            }
        }
    }
}

/// Pack the inline leaf-scan shape when it can execute every row without the
/// general filter or per-row field decode.
pub fn pack_fast_agg_int(plan: &FastAggPlan) -> (bool, FastAggPreds, FastAggTerms) {
    let n_terms = plan.terms.len() as u64;
    if !matches!(plan.mode, FastAggMode::Ungrouped)
        || plan.has_unary
        || !plan.term_arith.is_empty()
        || plan.need > 8
        || n_terms < 1
        || n_terms > FAST_AGG_MAX_TERMS
    {
        return (
            false,
            FastAggPreds {
                rhs: [0; 4],
                slot: [0; 4],
                op: [0; 4],
                len: 0,
            },
            FastAggTerms {
                slot: [0; 8],
                op: [0; 8],
                len: 0,
                need: 0,
            },
        );
    }
    let n_preds = plan.filter.base.preds.len() as u64;
    if !plan.filter.base.sets.is_empty()
        || !plan.filter.likes.is_empty()
        || !plan.filter.arith.is_empty()
        || n_preds > FAST_AGG_MAX_PREDS
    {
        return (
            false,
            FastAggPreds {
                rhs: [0; 4],
                slot: [0; 4],
                op: [0; 4],
                len: 0,
            },
            FastAggTerms {
                slot: [0; 8],
                op: [0; 8],
                len: 0,
                need: 0,
            },
        );
    }
    let mut fp = FastAggPreds {
        rhs: [0; 4],
        slot: [0; 4],
        op: [0; 4],
        len: 0,
    };
    for k in 0..n_preds {
        let pr = plan.filter.base.preds[k as usize];
        let Some(slot) = fast_agg_slot(pr.col()) else {
            return (
                false,
                FastAggPreds {
                    rhs: [0; 4],
                    slot: [0; 4],
                    op: [0; 4],
                    len: 0,
                },
                FastAggTerms {
                    slot: [0; 8],
                    op: [0; 8],
                    len: 0,
                    need: 0,
                },
            );
        };
        if slot != RANGE_ROWID && slot as u64 >= plan.need {
            return (
                false,
                FastAggPreds {
                    rhs: [0; 4],
                    slot: [0; 4],
                    op: [0; 4],
                    len: 0,
                },
                FastAggTerms {
                    slot: [0; 8],
                    op: [0; 8],
                    len: 0,
                    need: 0,
                },
            );
        }
        let op: u8 = match pr {
            IntPred::Cmp { op, .. } => match op {
                IntCmp::Eq => 0,
                IntCmp::Ne => 1,
                IntCmp::Lt => 2,
                IntCmp::Le => 3,
                IntCmp::Gt => 4,
                IntCmp::Ge => 5,
            },
            IntPred::IsNull(_) => 6,
            IntPred::IsNotNull(_) => 7,
        };
        let rhs: i64 = match pr {
            IntPred::Cmp { rhs, .. } => rhs,
            IntPred::IsNull(_) => 0,
            IntPred::IsNotNull(_) => 0,
        };
        fp.slot[k as usize] = slot;
        fp.op[k as usize] = op;
        fp.rhs[k as usize] = rhs;
    }
    fp.len = n_preds as u8;
    let mut ft = FastAggTerms {
        slot: [0; 8],
        op: [0; 8],
        len: 0,
        need: 0,
    };
    for k in 0..n_terms {
        let tm = plan.terms[k as usize];
        if !matches!(tm.op, FastAggOp::CountStar) && matches!(tm.affinity, Affinity::Real) {
            return (
                false,
                FastAggPreds {
                    rhs: [0; 4],
                    slot: [0; 4],
                    op: [0; 4],
                    len: 0,
                },
                FastAggTerms {
                    slot: [0; 8],
                    op: [0; 8],
                    len: 0,
                    need: 0,
                },
            );
        }
        let slot: u8 = if matches!(tm.op, FastAggOp::CountStar) {
            RANGE_ROWID
        } else {
            let Some(s) = fast_agg_slot(tm.col) else {
                return (
                    false,
                    FastAggPreds {
                        rhs: [0; 4],
                        slot: [0; 4],
                        op: [0; 4],
                        len: 0,
                    },
                    FastAggTerms {
                        slot: [0; 8],
                        op: [0; 8],
                        len: 0,
                        need: 0,
                    },
                );
            };
            s
        };
        if slot != RANGE_ROWID && slot as u64 >= plan.need {
            return (
                false,
                FastAggPreds {
                    rhs: [0; 4],
                    slot: [0; 4],
                    op: [0; 4],
                    len: 0,
                },
                FastAggTerms {
                    slot: [0; 8],
                    op: [0; 8],
                    len: 0,
                    need: 0,
                },
            );
        }
        ft.slot[k as usize] = slot;
        ft.op[k as usize] = match tm.op {
            FastAggOp::CountStar => 0,
            FastAggOp::CountCol => 1,
            FastAggOp::Sum => 2,
            FastAggOp::Total => 3,
            FastAggOp::Avg => 4,
            FastAggOp::Min => 5,
            FastAggOp::Max => 6,
        };
    }
    ft.len = n_terms as u8;
    ft.need = plan.need as u8;
    (true, fp, ft)
}

#[inline(always)]
pub fn fast_int_cmp(op: u8, v: i64, rhs: i64) -> bool {
    if op == 0 {
        v == rhs
    } else if op == 1 {
        v != rhs
    } else if op == 2 {
        v < rhs
    } else if op == 3 {
        v <= rhs
    } else if op == 4 {
        v > rhs
    } else {
        v >= rhs
    }
}

/// 8-slot direct-mapped cache of proven short (`hdr_len <= 8`, `total < 128`)
/// record header shapes shared across leaves of one `fast_agg_collect_with_key`
/// scan. Callers keep `need` constant for the lifetime of one cache.
#[derive(Debug)]
pub struct FastAggHdrCache {
    pub keys: [u64; 8],
    pub types: [u64; 8],
    pub offs: [u64; 8],
    pub total: [u64; 8],
}

#[cold]
pub fn fast_agg_hdr_miss(
    page: &[u8],
    body: u64,
    total: u64,
    need: u64,
    hc: &mut FastAggHdrCache,
) -> Option<(u64, u64)> {
    let mut hdr = PackedHdr8 {
        hdr_len: 0,
        types: 0,
        offs: 0,
        at: 0,
        boff: 0,
        fcount: 0,
    };
    if !fast_pack_hdr8(page, body, total, need, &mut hdr) {
        return None;
    }
    if hdr.fcount < need {
        return None;
    }
    let types = hdr.types;
    let offs = hdr.offs;
    if hdr.hdr_len <= 8
        && total < 128
        && (page.len() as u64).wrapping_sub(body) >= 8
        && hdr_tail_matches(page, body, total, hdr.hdr_len, hdr.at, hdr.boff)
    {
        let key = hdr_cache_key(load_u64_le(page, body));
        if key != 0 {
            let ci = hdr_cache_slot(key);
            hc.keys[ci as usize] = key;
            hc.types[ci as usize] = types;
            hc.offs[ci as usize] = offs;
            hc.total[ci as usize] = total;
        }
    }
    Some((types, offs))
}

/// Starting accumulator bound for one leaf scan: `end - start <= 32,768`
/// (`MAX_PAGE_SIZE / 2`), so adding up to `2^15` values with `|v| <= 2^47`
/// (serial types `1..=5`, `8`, `9`, or rowids in `0..2^47`) stays inside
/// `[-3 * 2^61, 3 * 2^61]`, strictly within signed `i64`.
pub const FAST_AGG_SAFE_SUM_LIM: i64 = 1 << 61;

pub const FAST_AGG_SAFE_ROWID_LIM: u64 = 1 << 47;

/// Returns true when the wrapped sum `nxt = cur + v` overflowed signed `i64`.
#[inline(always)]
pub fn fast_agg_add_overflows(cur: i64, v: i64, nxt: i64) -> bool {
    ((cur ^ nxt) & (v ^ nxt)) < 0
}

/// Reverts already-applied column terms `0..applied` for a row that bailed on
/// column term `applied` (non-integer value or `i64` overflow).
#[cold]
pub fn fast_agg_undo_cols(
    page: &[u8],
    u: u64,
    body: u64,
    types: u64,
    offs: u64,
    col_sh: [u8; 8],
    col_op: [u8; 8],
    applied: u64,
    col_sums: &mut [i64; 8],
    col_nulls: &mut [u64; 8],
) {
    for k in 0..applied {
        let sh = col_sh[k as usize] as u64;
        let st = (types.wrapping_shr(sh as u32) & 0xff) as u8;
        if st == 0 {
            col_nulls[k as usize] = col_nulls[k as usize].wrapping_sub(1);
            continue;
        }
        if col_op[k as usize] > 1 {
            col_sums[k as usize] = col_sums[k as usize].wrapping_sub(fast_page_int_short(
                page,
                u,
                body.wrapping_add(offs.wrapping_shr(sh as u32) & 0xff),
                st,
            ));
        }
    }
}

/// Probes the 8-slot `hc` cache for a nonzero `hdr_cache_key` and `total`.
#[inline(always)]
pub fn fast_agg_hdr_probe(hc: &FastAggHdrCache, key: u64, total: u64) -> Option<(u64, u64)> {
    let ci = hdr_cache_slot(key);
    if hc.keys[ci as usize] == key && hc.total[ci as usize] == total {
        return Some((hc.types[ci as usize], hc.offs[ci as usize]));
    }
    None
}

/// Single-pass leaf scan for unbounded, unfiltered, `COUNT`/`SUM`/`TOTAL`/`AVG`
/// (`op <= 4`) scans. Applies `COUNT(*)` and `COUNT(rowid)` once at leaf end,
/// folds `SUM`/`TOTAL`/`AVG(rowid)` into one scalar delta, loops only over
/// column terms (counting NULLs instead of non-NULLs), and skips per-row
/// overflow checks on `|v| <= 2^47` values when starting accumulators lie in
/// `[-FAST_AGG_SAFE_SUM_LIM, FAST_AGG_SAFE_SUM_LIM]` (staying in
/// `[-3 * 2^61, 3 * 2^61]` across the leaf) until a serial-6 sum or rowid
/// outside `0..2^47` switches that group to checked adds. Reverts a bailed
/// row via `fast_agg_undo_cols`. Caller guarantees `ung_ready` and `op <= 4`.
#[inline(never)]
pub fn fast_agg_leaf_sums(
    page: &[u8],
    first: u64,
    content: u64,
    start: u64,
    end: u64,
    ft: FastAggTerms,
    hc: &mut FastAggHdrCache,
    has_last: &mut bool,
    last_id: &mut i64,
    regs: &mut [IntAcc; 8],
) -> u64 {
    let u = page.len() as u64;
    let need = ft.need as u64;
    let n_terms = ft.len as u64;
    if start >= end
        || u < MIN_USABLE_SIZE
        || u > MAX_PAGE_SIZE
        || first > u
        || content > u
        || end > u.wrapping_sub(first) >> 1
        || n_terms > FAST_AGG_MAX_TERMS
    {
        return start;
    }
    let mut col_sh = [0u8; 8];
    let mut col_op = [0u8; 8];
    let mut col_reg = [0u8; 8];
    let mut col_sums = [0i64; 8];
    let mut col_nulls = [0u64; 8];
    let mut n_col = 0u64;
    let mut col_safe = true;
    let mut has_rid_sum = false;
    let mut rid_safe = true;
    let mut rid_min = i64::MAX;
    let mut rid_max = i64::MIN;
    for ti in 0..n_terms {
        let op = ft.op[ti as usize];
        if op == 0 {
            continue;
        }
        let sl = ft.slot[ti as usize];
        if sl == RANGE_ROWID {
            if op > 1 {
                let s0 = regs[ti as usize].isum;
                has_rid_sum = true;
                if s0 < rid_min {
                    rid_min = s0;
                }
                if s0 > rid_max {
                    rid_max = s0;
                }
                if s0 < FAST_AGG_SAFE_SUM_LIM.wrapping_neg() || s0 > FAST_AGG_SAFE_SUM_LIM {
                    rid_safe = false;
                }
            }
            continue;
        }
        col_sh[n_col as usize] = ((sl as u64 & 7) << 3) as u8;
        col_op[n_col as usize] = op;
        col_reg[n_col as usize] = ti as u8;
        if op > 1 {
            let s0 = regs[ti as usize].isum;
            col_sums[n_col as usize] = s0;
            if s0 < FAST_AGG_SAFE_SUM_LIM.wrapping_neg() || s0 > FAST_AGG_SAFE_SUM_LIM {
                col_safe = false;
            }
        }
        n_col = n_col.wrapping_add(1);
    }
    // `rid_delta` accumulates accepted rowids modulo 2^64. Every rowid-sum
    // register `s0` satisfies `rid_min <= s0 <= rid_max`, and each accepted row
    // keeps both endpoints inside `i64`, so `s0 + rid_delta` (wrapping) is exact
    // even when `rid_delta` itself wraps (for example `s0 = MIN`, `+10`, `+MAX`).
    let mut rid_delta = 0i64;
    let mut seen_last = *has_last;
    let mut prev_id = *last_id;
    let (mut last_key, mut last_total, mut last_types, mut last_offs) = (0u64, 0u64, 0u64, 0u64);
    let mut ptr = first.wrapping_add(start << 1);
    let mut i = start;
    while i < end {
        let off = load_u16_be(page, ptr) as u64;
        if off < content {
            break;
        }
        let mut total = 0u64;
        let mut raw_id = 0u64;
        let mut body = 0u64;
        if !fast_short_leaf_cell(page, u, off, &mut total, &mut raw_id, &mut body) {
            break;
        }
        let rowid = raw_id as i64;
        if seen_last && rowid <= prev_id {
            break;
        }
        let mut next_rid_safe = rid_safe;
        if has_rid_sum && (!rid_safe || raw_id >= FAST_AGG_SAFE_ROWID_LIM) {
            let cur_min = rid_min.wrapping_add(rid_delta);
            let cur_max = rid_max.wrapping_add(rid_delta);
            if fast_agg_add_overflows(cur_min, rowid, cur_min.wrapping_add(rowid))
                || fast_agg_add_overflows(cur_max, rowid, cur_max.wrapping_add(rowid))
            {
                break;
            }
            next_rid_safe = false;
        }
        let mut types = 0u64;
        let mut offs = 0u64;
        if need > 0 {
            let mut hit = false;
            if u.wrapping_sub(body) >= 8 {
                let key = hdr_cache_key(load_u64_le(page, body));
                if key != 0 {
                    if key == last_key && total == last_total {
                        types = last_types;
                        offs = last_offs;
                        hit = true;
                    } else if let Some((ct, co)) = fast_agg_hdr_probe(hc, key, total) {
                        types = ct;
                        offs = co;
                        last_key = key;
                        last_total = total;
                        last_types = ct;
                        last_offs = co;
                        hit = true;
                    }
                }
            }
            if !hit {
                let Some((mt, mo)) = fast_agg_hdr_miss(page, body, total, need, hc) else {
                    break;
                };
                types = mt;
                offs = mo;
            }
        }
        let mut bailed = false;
        let mut k = 0u64;
        while k < n_col {
            let sh = col_sh[k as usize] as u64;
            let st = (types.wrapping_shr(sh as u32) & 0xff) as u8;
            if st == 0 {
                col_nulls[k as usize] = col_nulls[k as usize].wrapping_add(1);
                k = k.wrapping_add(1);
                continue;
            }
            if st <= 5 {
                if col_op[k as usize] > 1 {
                    let v = fast_page_int_short(
                        page,
                        u,
                        body.wrapping_add(offs.wrapping_shr(sh as u32) & 0xff),
                        st,
                    );
                    if col_safe {
                        col_sums[k as usize] = col_sums[k as usize].wrapping_add(v);
                    } else {
                        let cur = col_sums[k as usize];
                        let nxt = cur.wrapping_add(v);
                        if fast_agg_add_overflows(cur, v, nxt) {
                            bailed = true;
                            break;
                        }
                        col_sums[k as usize] = nxt;
                    }
                }
            } else if st == 8 || st == 9 {
                if col_op[k as usize] > 1 && st == 9 {
                    if col_safe {
                        col_sums[k as usize] = col_sums[k as usize].wrapping_add(1);
                    } else {
                        let cur = col_sums[k as usize];
                        if cur == i64::MAX {
                            bailed = true;
                            break;
                        }
                        col_sums[k as usize] = cur.wrapping_add(1);
                    }
                }
            } else if st == 6 {
                if col_op[k as usize] > 1 {
                    let v = fast_page_int_short(
                        page,
                        u,
                        body.wrapping_add(offs.wrapping_shr(sh as u32) & 0xff),
                        st,
                    );
                    let cur = col_sums[k as usize];
                    let nxt = cur.wrapping_add(v);
                    if fast_agg_add_overflows(cur, v, nxt) {
                        bailed = true;
                        break;
                    }
                    col_sums[k as usize] = nxt;
                    // An 8-byte integer can move `col_sums[k]` outside the safe
                    // bound, so check overflow on all later additions in this leaf.
                    col_safe = false;
                }
            } else {
                bailed = true;
                break;
            }
            k = k.wrapping_add(1);
        }
        if bailed {
            fast_agg_undo_cols(
                page,
                u,
                body,
                types,
                offs,
                col_sh,
                col_op,
                k,
                &mut col_sums,
                &mut col_nulls,
            );
            break;
        }
        if has_rid_sum {
            rid_delta = rid_delta.wrapping_add(rowid);
            rid_safe = next_rid_safe;
        }
        seen_last = true;
        prev_id = rowid;
        ptr = ptr.wrapping_add(2);
        i = i.wrapping_add(1);
    }
    let done = i.wrapping_sub(start);
    if done != 0 {
        for ti in 0..n_terms {
            let op = ft.op[ti as usize];
            if op == 0 {
                regs[ti as usize].count = regs[ti as usize].count.wrapping_add(done);
            } else if ft.slot[ti as usize] == RANGE_ROWID {
                if op > 1 {
                    regs[ti as usize].isum = regs[ti as usize].isum.wrapping_add(rid_delta);
                }
                regs[ti as usize].count = regs[ti as usize].count.wrapping_add(done);
            }
        }
        for k in 0..n_col {
            let ti = col_reg[k as usize] as u64;
            if col_op[k as usize] > 1 {
                regs[ti as usize].isum = col_sums[k as usize];
            }
            regs[ti as usize].count = regs[ti as usize]
                .count
                .wrapping_add(done.wrapping_sub(col_nulls[k as usize]));
        }
    }
    *has_last = seen_last;
    *last_id = prev_id;
    i
}

/// Decode and fold cells `start..` of one table leaf directly, stopping at the
/// first row the general loop must handle (keeping `has_last`/`last_id` and
/// `regs` untouched for it) or at the end of the leaf. Caller keeps `ft.need`
/// constant across calls sharing `hc`.
#[inline]
pub fn fast_agg_leaf_int(
    page: &[u8],
    first: u64,
    content: u64,
    start: u64,
    end: u64,
    bounded: bool,
    lo: i64,
    hi: i64,
    ung_ready: bool,
    fp: FastAggPreds,
    ft: FastAggTerms,
    hc: &mut FastAggHdrCache,
    has_last: &mut bool,
    last_id: &mut i64,
    regs: &mut [IntAcc; 8],
) -> u64 {
    let n_terms = ft.len as u64;
    if !bounded && fp.len == 0 && n_terms <= FAST_AGG_MAX_TERMS {
        if !ung_ready {
            return start;
        }
        let only_sums = 'find_1: {
            for ti in 0..n_terms {
                if ft.op[ti as usize] > 4 {
                    break 'find_1 false;
                }
            }
            true
        };
        if only_sums {
            return fast_agg_leaf_sums(
                page, first, content, start, end, ft, hc, has_last, last_id, regs,
            );
        }
    }
    fast_agg_leaf_general(
        page, first, content, start, end, bounded, lo, hi, ung_ready, fp, ft, hc, has_last,
        last_id, regs,
    )
}

#[inline(never)]
pub fn fast_agg_leaf_general(
    page: &[u8],
    first: u64,
    content: u64,
    start: u64,
    end: u64,
    bounded: bool,
    lo: i64,
    hi: i64,
    ung_ready: bool,
    fp: FastAggPreds,
    ft: FastAggTerms,
    hc: &mut FastAggHdrCache,
    has_last: &mut bool,
    last_id: &mut i64,
    regs: &mut [IntAcc; 8],
) -> u64 {
    let u = page.len() as u64;
    if start >= end
        || u < MIN_USABLE_SIZE
        || u > MAX_PAGE_SIZE
        || first > u
        || content > u
        || end > u.wrapping_sub(first) >> 1
    {
        return start;
    }
    let need = ft.need as u64;
    let n_preds = fp.len as u64;
    let n_terms = ft.len as u64;
    if n_preds > fp.slot.len() as u64 || n_terms > ft.slot.len() as u64 {
        return start;
    }
    let mut ptr = first.wrapping_add(start << 1);
    let mut staged = [0i64; 8];
    let mut i = start;
    while i < end {
        let off = load_u16_be(page, ptr) as u64;
        if off < content {
            break;
        }
        let mut total = 0u64;
        let mut raw_id = 0u64;
        let mut body = 0u64;
        if !fast_short_leaf_cell(page, u, off, &mut total, &mut raw_id, &mut body) {
            break;
        }
        let rowid = raw_id as i64;
        if *has_last && rowid <= *last_id {
            break;
        }
        if bounded && (rowid < lo || rowid > hi) {
            *has_last = true;
            *last_id = rowid;
            ptr = ptr.wrapping_add(2);
            i = i.wrapping_add(1);
            continue;
        }
        let mut types = 0u64;
        let mut offs = 0u64;
        if need > 0 {
            let mut hit = false;
            if total < 128 && u.wrapping_sub(body) >= 8 {
                let key = hdr_cache_key(load_u64_le(page, body));
                if key != 0
                    && let Some((ct, co)) = fast_agg_hdr_probe(hc, key, total)
                {
                    types = ct;
                    offs = co;
                    hit = true;
                }
            }
            if !hit {
                let Some((mt, mo)) = fast_agg_hdr_miss(page, body, total, need, hc) else {
                    break;
                };
                types = mt;
                offs = mo;
            }
        }
        let mut matched = true;
        let mut bail = false;
        let mut pi = 0u64;
        while pi < n_preds {
            let sl = fp.slot[pi as usize];
            let op = fp.op[pi as usize];
            if sl == RANGE_ROWID {
                if op >= 6 {
                    if op == 6 {
                        matched = false;
                        break;
                    }
                } else {
                    let v = rowid;
                    let rhs = fp.rhs[pi as usize];
                    if !fast_int_cmp(op, v, rhs) {
                        matched = false;
                        break;
                    }
                }
            } else {
                let sh = (sl as u64 & 7) << 3;
                let st = (types.wrapping_shr(sh as u32) & 0xff) as u8;
                if op >= 6 {
                    if st == 0 {
                        if op == 7 {
                            matched = false;
                            break;
                        }
                    } else {
                        if st == 7 {
                            bail = true;
                            break;
                        }
                        if op == 6 {
                            matched = false;
                            break;
                        }
                    }
                } else {
                    if st == 0 {
                        matched = false;
                        break;
                    }
                    if st == 7 || st > 9 {
                        bail = true;
                        break;
                    }
                    let foff = offs.wrapping_shr(sh as u32) & 0xff;
                    let v = fast_page_int_short(page, u, body.wrapping_add(foff), st);
                    let rhs = fp.rhs[pi as usize];
                    if !fast_int_cmp(op, v, rhs) {
                        matched = false;
                        break;
                    }
                }
            }
            pi = pi.wrapping_add(1);
        }
        if bail {
            break;
        }
        if !matched {
            *has_last = true;
            *last_id = rowid;
            ptr = ptr.wrapping_add(2);
            i = i.wrapping_add(1);
            continue;
        }
        if !ung_ready {
            break;
        }
        let mut skip_mask = 0u64;
        let mut t_bail = false;
        let mut ti = 0u64;
        while ti < n_terms {
            let op = ft.op[ti as usize];
            if op == 0 {
                ti = ti.wrapping_add(1);
                continue;
            }
            let sl = ft.slot[ti as usize];
            let mut v = rowid;
            if sl != RANGE_ROWID {
                let sh = (sl as u64 & 7) << 3;
                let st = (types.wrapping_shr(sh as u32) & 0xff) as u8;
                if st == 0 {
                    skip_mask |= 1u64.wrapping_shl(ti as u32);
                    ti = ti.wrapping_add(1);
                    continue;
                }
                if st == 7 || st > 9 {
                    t_bail = true;
                    break;
                }
                if op == 1 {
                    ti = ti.wrapping_add(1);
                    continue;
                }
                let foff = offs.wrapping_shr(sh as u32) & 0xff;
                v = fast_page_int_short(page, u, body.wrapping_add(foff), st);
            } else if op == 1 {
                ti = ti.wrapping_add(1);
                continue;
            }
            if op <= 4 {
                let cur = regs[ti as usize].isum;
                let nxt = cur.wrapping_add(v);
                if fast_agg_add_overflows(cur, v, nxt) {
                    t_bail = true;
                    break;
                }
                staged[ti as usize] = nxt;
            } else {
                staged[ti as usize] = v;
            }
            ti = ti.wrapping_add(1);
        }
        if t_bail {
            break;
        }
        ti = 0;
        while ti < n_terms {
            if (skip_mask & 1u64.wrapping_shl(ti as u32)) == 0 {
                let op = ft.op[ti as usize];
                if op <= 1 {
                    regs[ti as usize].count = regs[ti as usize].count.wrapping_add(1);
                } else if op <= 4 {
                    regs[ti as usize].isum = staged[ti as usize];
                    regs[ti as usize].count = regs[ti as usize].count.wrapping_add(1);
                } else {
                    let v = staged[ti as usize];
                    if op == 5 {
                        match regs[ti as usize].best {
                            Some(b) => {
                                if v < b {
                                    regs[ti as usize].best = Some(v);
                                }
                            }
                            None => {
                                regs[ti as usize].best = Some(v);
                            }
                        }
                    } else {
                        match regs[ti as usize].best {
                            Some(b) => {
                                if v > b {
                                    regs[ti as usize].best = Some(v);
                                }
                            }
                            None => {
                                regs[ti as usize].best = Some(v);
                            }
                        }
                    }
                    regs[ti as usize].count = regs[ti as usize].count.wrapping_add(1);
                }
            }
            ti = ti.wrapping_add(1);
        }
        *has_last = true;
        *last_id = rowid;
        ptr = ptr.wrapping_add(2);
        i = i.wrapping_add(1);
    }
    i
}

/// One borrowed walk over the range. `.None`: a row the scan cannot serve,
/// including any overflowing row, which the general loader would read in full.
pub fn fast_agg_collect_with_key(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    plan: &FastAggPlan,
    hash_key: SipKey,
) -> Result<Option<Buckets>, Error> {
    let mut buckets = new_buckets_with_key(hash_key);
    let mut hits = if matches!(plan.mode, FastAggMode::Grouped(_)) {
        vec![GsEntry::Empty; (1u64 << GS_CACHE_BITS) as usize]
    } else {
        Vec::new()
    };
    let mut sample = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    let mut scratch = Bytes::new();
    let mut f = LocalFields::empty();
    let mut regs = [IntAcc {
        count: 0,
        isum: 0,
        best: None,
    }; 8];
    let n_terms = plan.terms.len() as u64;
    let mut held =
        matches!(plan.mode, FastAggMode::Ungrouped) && n_terms <= 8 && plan.sample_minmax < 0;
    let mut ung_ready = false;
    let has_unary = plan.has_unary;
    let has_arith = !plan.term_arith.is_empty();
    let filtered = plan.filter.active;
    let mut fast_like = false;
    let mut fl_col = 0u64;
    let mut fl_neg = false;
    let (mut fl_f, mut fl_fm, mut fl_l, mut fl_lm) = (0u8, 0u8, 0u8, 0u8);
    let (mut fl_no, mut fl_nl) = (0u64, 0u64);
    if filtered
        && plan.filter.base.preds.is_empty()
        && plan.filter.base.sets.is_empty()
        && plan.filter.arith.is_empty()
        && plan.filter.likes.len() == 1
    {
        let lp = plan.filter.likes[0];
        if let LocalCol::Field(lf) = lp.col
            && lp.mode == LIKE_FAST_CONTAINS
            && lp.needle_len >= 1
            && lf < 8
            && plan.need <= lf + 1
        {
            fast_like = true;
            fl_col = lf;
            fl_neg = lp.negated;
            fl_f = lp.f;
            fl_fm = lp.f_mask;
            fl_l = lp.l;
            fl_lm = lp.l_mask;
            fl_no = lp.needle_off as u64;
            fl_nl = lp.needle_len as u64;
        }
    }
    let lits_v = &q.lits;
    let range = plan.filter.base.range;
    if range.lo == range.hi {
        let mut pagebuf = Bytes::new();
        let hit = seek_cell(p, t.root, range.lo, &mut pagebuf)?;
        let Some(h) = hit else {
            return Ok(Some(buckets));
        };
        if h.cell.local != h.cell.total {
            return Ok(None);
        }
        let payload =
            &pagebuf[h.cell.payload_off as usize..(h.cell.payload_off + h.cell.local) as usize];
        if plan.need > 0 {
            f.read(payload, plan.need)?;
        }
        if plan.filter.active {
            match plan
                .filter
                .test(q, &f, payload, h.cell.rowid, &mut scratch)?
            {
                Some(true) => {}
                Some(false) => return Ok(Some(buckets)),
                None => return Ok(None),
            }
        }
        let step = match fast_agg_row(
            q,
            t,
            plan,
            &f,
            payload,
            h.cell.rowid,
            &mut held,
            &mut regs,
            &mut hits,
            &mut sample,
            &mut buckets,
        ) {
            Ok(v) => v,
            Err(e) => {
                if matches!(e, Error::ResourceLimit) {
                    return Ok(None);
                }
                return Err(e);
            }
        };
        if matches!(step, ScanOutcome::Bail) {
            return Ok(None);
        }
        if held && !buckets.groups.is_empty() {
            release_terms(regs, plan.terms.len() as u64, &mut buckets.groups[0]);
        }
        return Ok(Some(buckets));
    }
    let mut c = TableCursor::open(p, t.root, false);
    c.range = plan.filter.base.range;
    let bounded = c.range.lo != i64::MIN || c.range.hi != i64::MAX;
    let (fast_int, f_preds, f_terms) = if held && !fast_like {
        pack_fast_agg_int(plan)
    } else {
        (
            false,
            FastAggPreds {
                rhs: [0; 4],
                slot: [0; 4],
                op: [0; 4],
                len: 0,
            },
            FastAggTerms {
                slot: [0; 8],
                op: [0; 8],
                len: 0,
                need: 0,
            },
        )
    };
    let mut f_hc = FastAggHdrCache {
        keys: [0; 8],
        types: [0; 8],
        offs: [0; 8],
        total: [0; 8],
    };
    while let Some(leaf) = next_leaf(&mut c, p)? {
        // A pooled leaf's proven layout has checked every cell's order and
        // extent, so a bounded walk reads only the cells inside its range.
        let proven = match leaf.page {
            ScanPage::Pooled(at) => {
                if bounded {
                    Some(seek_layout(&mut p.pool, at)?)
                } else {
                    None
                }
            }
            ScanPage::Window(_) => None,
        };
        let page = leaf.view(p)?;
        let n = leaf.layout.count;
        let (start, end) = match proven {
            Some(s) => (
                leaf_floor(page, leaf.layout, s, c.range.lo)?,
                if c.range.hi == i64::MAX {
                    n
                } else {
                    leaf_floor(page, leaf.layout, s, c.range.hi + 1)?
                },
            ),
            None => (0, n),
        };
        // seek_layout proves intra-leaf order only; enforce cross-leaf monotonicity
        // even when start..end skips the leading or trailing cells of a pooled leaf.
        if let Some(s) = proven
            && n > 0
            && let Some(prev) = c.last
            && s.low <= prev
        {
            return Err(Error::Corrupt);
        }
        let mut i = start;
        while i < end {
            if fast_int && held {
                let (mut hl, mut li) = match c.last {
                    Some(v) => (true, v),
                    None => (false, 0),
                };
                let ni = fast_agg_leaf_int(
                    page,
                    leaf.layout.first,
                    leaf.layout.content,
                    i,
                    end,
                    bounded,
                    c.range.lo,
                    c.range.hi,
                    ung_ready,
                    f_preds,
                    f_terms,
                    &mut f_hc,
                    &mut hl,
                    &mut li,
                    &mut regs,
                );
                if hl {
                    c.last = Some(li);
                }
                i = ni;
                if i >= end {
                    break;
                }
            }
            let row_idx = i;
            i += 1;
            let (rowid, payload) = match c.local_cell(page, leaf.layout, row_idx)? {
                ScanCell::Row(rowid, payload) => (rowid, payload),
                ScanCell::Skip => continue,
                ScanCell::Spilled => return Ok(None),
            };
            let mut like_ok = false;
            if fast_like {
                let pn = payload.len() as u64;
                let h = if pn >= 2 && pn <= MAX_PAGE_SIZE {
                    payload[0] as u64
                } else {
                    0
                };
                if h >= 2 && h < 0x80 && h <= pn {
                    let (mut body, mut k, mut ok) = (h, 0u64, true);
                    let mut at = 1u64;
                    while k < fl_col && at < h {
                        let sb = payload[at as usize];
                        if sb >= 0x80 || sb == 10 || sb == 11 {
                            ok = false;
                            break;
                        }
                        let w = fast_serial_len(sb);
                        if w > pn - body {
                            ok = false;
                            break;
                        }
                        body += w;
                        at += 1;
                        k += 1;
                    }
                    if ok && k == fl_col && at < h {
                        let b0 = payload[at as usize] as u64;
                        let (st, next_at) = if b0 < 0x80 {
                            (b0, at + 1)
                        } else if at + 1 < h && payload[(at + 1) as usize] < 0x80 {
                            (
                                ((b0 & 0x7f) << 7) | payload[(at + 1) as usize] as u64,
                                at + 2,
                            )
                        } else {
                            (0, 0)
                        };
                        if next_at != 0 && st >= 12 {
                            let w = (st - 12) >> 1;
                            if w <= pn - body && (next_at < h || body + w == pn) {
                                let matched = like_contains_ci_nul(
                                    &payload[body as usize..(body + w) as usize],
                                    &lits_v[fl_no as usize..(fl_no + fl_nl) as usize],
                                    fl_f,
                                    fl_fm,
                                    fl_l,
                                    fl_lm,
                                );
                                if matched == fl_neg {
                                    continue;
                                }
                                like_ok = true;
                            }
                        }
                    }
                }
            }
            if plan.need > 0 {
                f.read(payload, plan.need)?;
            }
            if filtered && !like_ok {
                match plan.filter.test(q, &f, payload, rowid, &mut scratch)? {
                    Some(true) => {}
                    Some(false) => continue,
                    None => return Ok(None),
                }
            }
            if ung_ready {
                let from = if !has_unary && !has_arith {
                    hold_terms(&plan.terms, &f, payload, rowid, &mut regs)
                } else if has_unary {
                    hold_terms_unary(plan, &f, payload, rowid, &mut regs)
                } else {
                    hold_terms_arith(plan, &f, payload, rowid, &mut regs)
                };
                if from < n_terms {
                    held = false;
                    ung_ready = false;
                    // Only row/spill retention calls bail to generic on `ResourceLimit`;
                    // pager-originated `ResourceLimit` errors must propagate directly.
                    if let Err(e) =
                        fast_agg_spill(q, plan, from, &f, payload, rowid, regs, &mut buckets)
                    {
                        if matches!(e, Error::ResourceLimit) {
                            return Ok(None);
                        }
                        return Err(e);
                    }
                }
                continue;
            }
            let step = match fast_agg_row(
                q,
                t,
                plan,
                &f,
                payload,
                rowid,
                &mut held,
                &mut regs,
                &mut hits,
                &mut sample,
                &mut buckets,
            ) {
                Ok(v) => v,
                Err(e) => {
                    if matches!(e, Error::ResourceLimit) {
                        return Ok(None);
                    }
                    return Err(e);
                }
            };
            if matches!(step, ScanOutcome::Bail) {
                return Ok(None);
            }
            if held {
                ung_ready = true;
            }
        }
        if let Some(s) = proven
            && n > 0
        {
            c.last = Some(s.high);
        }
    }
    if held && !buckets.groups.is_empty() {
        release_terms(regs, plan.terms.len() as u64, &mut buckets.groups[0]);
    }
    Ok(Some(buckets))
}

/// Keyed entry is `fast_agg_with_key`; passes the all-zero `SipKey`.
pub fn fast_agg(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    mode: Run<'_>,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<FastAggRun, Error> {
    fast_agg_with_key(p, q, t, mode, default_hash_key(), rel, out)
}

/// The aggregate fast path's entry. A late `.BailToGeneric` skips every other
/// specialization, so no statement is scanned more than twice.
pub fn fast_agg_with_key(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    mode: Run<'_>,
    hash_key: SipKey,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<FastAggRun, Error> {
    let Some(plan) = fast_agg_plan(q, t) else {
        return Ok(FastAggRun::Ineligible);
    };
    let collected = fast_agg_collect_with_key(p, q, t, &plan, hash_key)?;
    let Some(buckets) = collected else {
        return Ok(FastAggRun::BailToGeneric);
    };
    let access = plan.filter.base.access();
    let results = Results {
        rows: Vec::new(),
        distinct: SecureMap::with_key(hash_key),
        cap: topk_cap(q),
        win: WinBuf {
            hash_key,
            rows: Vec::new(),
            bytes: Bytes::new(),
            types: Vec::new(),
            offs: Vec::new(),
            vals: Vec::new(),
            aggs: Vec::new(),
            retained: 0,
            peak: 0,
        },
        row_errs: Vec::new(),
        poison_errs: Vec::new(),
        retained: 0,
        skipped: 0,
        peak: 0,
        key_buf: Bytes::new(),
        alias_ready: 0,
        alias_all: false,
        order_aliases: Vec::new(),
        order_colls: Vec::new(),
        col_mult: Vec::new(),
    };
    let acc = Acc {
        results,
        buckets,
        header: mode.header,
        tmp: Bytes::new(),
        num: Bytes::new(),
        overflow: OverflowReader {
            next: 0,
            head: 0,
            through: 0,
            jumps: Vec::new(),
            run: 0,
            pos: 0,
            end: 0,
            total: 0,
            page: Bytes::new(),
        },
        seen: 0,
        visible: 0,
        stopped: false,
        tvf_retained: 0,
        tvf_cache: Vec::new(),
    };
    Ok(FastAggRun::Done(finish(q, t, access, mode, acc, rel, out)?))
}
