use crate::*;

pub fn parse_win_nonneg_int(v: Val, buf: Buf<'_>, at: u64) -> Result<i64, Error> {
    if let Val::Int(i) = v {
        if i >= 0 {
            return Ok(i);
        }
        return Err(Error::Sql(at));
    }
    if let Val::Real(f) = v {
        if let Some(i) = real_as_exact_int(f)
            && i >= 0
        {
            return Ok(i);
        }
        return Err(Error::Sql(at));
    }
    if is_text(v)
        && let Some(p) = parse_numeric(val_bytes(v, buf), true)
    {
        if let Val::Int(i) = p
            && i >= 0
        {
            return Ok(i);
        }
        if let Val::Real(f) = p
            && let Some(i) = real_as_exact_int(f)
            && i >= 0
        {
            return Ok(i);
        }
    }
    Err(Error::Sql(at))
}

pub fn parse_win_pos_int(v: Val, buf: Buf<'_>, at: u64) -> Result<i64, Error> {
    let i: i64 = parse_win_nonneg_int(v, buf, at)?;
    if i <= 0 {
        return Err(Error::Sql(at));
    }
    Ok(i)
}

pub fn parse_win_nonneg_num(v: Val, buf: Buf<'_>, at: u64) -> Result<RangeOff, Error> {
    if let Val::Int(i) = v {
        if i >= 0 {
            return Ok(RangeOff::Int(i));
        }
        return Err(Error::Sql(at));
    }
    if let Val::Real(f) = v {
        if !f.is_nan() && f >= 0.0 {
            return Ok(RangeOff::Real(f));
        }
        return Err(Error::Sql(at));
    }
    if is_text(v)
        && let Some(p) = parse_numeric(val_bytes(v, buf), true)
    {
        if let Val::Int(i) = p
            && i >= 0
        {
            return Ok(RangeOff::Int(i));
        }
        if let Val::Real(f) = p
            && !f.is_nan()
            && f >= 0.0
        {
            return Ok(RangeOff::Real(f));
        }
    }
    Err(Error::Sql(at))
}

/// Matches SQLite's `sqlite3ExprIsConstant` for window frame offsets: literals,
/// bound parameters, and pure operators/CASE/CAST/scalar-IN are accepted; columns,
/// function calls (including `LIKE`, `GLOB`, `->`/`->>`), subqueries, and non-empty
/// row-value `IN` lists are rejected.
pub fn is_const_frame_offset(q: &Query, e: ExprId, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    let node = q.exprs[e.raw as usize];
    if node.from_outer
        || (node.hint & (EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN | EXPR_HINT_EMPTY_IN_SUB)) != 0
        || find_sub_by_target(q, e).is_some()
    {
        return false;
    }
    let next: u32 = depth + 1;
    match node.kind {
        ExprKind::Lit(_) | ExprKind::Truth(_) => true,
        ExprKind::Neg(x) | ExprKind::Not(x) | ExprKind::Positive(x) => {
            is_const_frame_offset(q, x, next)
        }
        ExprKind::IsNull(x) => is_const_frame_offset(q, x.operand, next),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            is_const_frame_offset(q, a, next) && is_const_frame_offset(q, b, next)
        }
        ExprKind::Bin(x) => {
            x.op != OP_ARROW
                && x.op != OP_ARROW2
                && is_const_frame_offset(q, x.lhs, next)
                && is_const_frame_offset(q, x.rhs, next)
        }
        ExprKind::Between(x) => {
            is_const_frame_offset(q, x.operand, next)
                && is_const_frame_offset(q, x.lo, next)
                && is_const_frame_offset(q, x.hi, next)
        }
        ExprKind::InList(x) => {
            if !is_const_frame_offset(q, x.operand, next) {
                return false;
            }
            for k in 0..x.count as u64 {
                if !is_const_frame_offset(q, q.args[(x.first as u64 + k) as usize], next) {
                    return false;
                }
            }
            true
        }
        ExprKind::SetTest(x) => {
            if x.id as u64 >= q.sets.len() as u64 {
                return false;
            }
            let ok_kind = match x.kind {
                TestKind::RowListCmp(_) | TestKind::RowListBetween(_) | TestKind::RowCase(_) => {
                    true
                }
                TestKind::RowListIn(_, rows) => rows == 0,
                _ => false,
            };
            if !ok_kind {
                return false;
            }
            let set = &q.sets[x.id as usize];
            let n = row_test_args(set, x.kind);
            let base = set.probe_first as u64;
            for k in 0..n {
                if !is_const_frame_offset(q, q.args[(base + k) as usize], next) {
                    return false;
                }
            }
            true
        }
        ExprKind::Call(c) => {
            if !matches!(
                c.func,
                Scalar::Cast(_) | Scalar::SearchedCase | Scalar::SimpleCase | Scalar::BitNot
            ) {
                return false;
            }
            for k in 0..c.count as u64 {
                if !is_const_frame_offset(q, q.args[(c.first as u64 + k) as usize], next) {
                    return false;
                }
            }
            true
        }
        _ => false,
    }
}

pub fn eval_frame_offset(
    q: &Query,
    t: TableRef<'_>,
    unit: WinFrameUnit,
    b: WinBound,
    at: u64,
    tmp: &mut Bytes,
) -> Result<RangeOff, Error> {
    let Some(e) = b.expr else {
        return Ok(RangeOff::None);
    };
    // SQLite emits NULL for non-constant frame offsets and rejects them on the first row
    // without evaluating the expression (so non-constant overflow reports a syntax/offset error).
    if !is_const_frame_offset(q, e, 0) {
        return Err(Error::Sql(at));
    }
    tmp.clear();
    let empty = RowView {
        table: t,
        payload: b"",
        types: &[],
        offsets: &[],
        rowid: 0,
        values: &[],
        aggs: &[],
        missing: true,
        sql: q.sql,
        wins: None,
    };
    let v = eval_expr(q, &empty, e, tmp)?;
    let buf = empty.buf(q, tmp);
    if matches!(unit, WinFrameUnit::Range) {
        parse_win_nonneg_num(v, buf, at)
    } else {
        Ok(RangeOff::Int(parse_win_nonneg_int(v, buf, at)?))
    }
}

pub fn parse_lag_offset(v: Val, buf: Buf<'_>) -> Option<i64> {
    if matches!(v, Val::Null) {
        return None;
    }
    if let Val::Int(i) = v {
        return Some(i);
    }
    if let Val::Real(f) = v {
        return real_as_exact_int(f);
    }
    match text_to_num(val_bytes(v, buf)) {
        Val::Int(i) => Some(i),
        Val::Real(f) => real_as_exact_int(f),
        _ => None,
    }
}

pub fn lag_target(pos: u64, m: u64, off: i64, is_lead: bool) -> Option<u64> {
    let step: u64 = if off >= 0 {
        off as u64
    } else if off == i64::MIN {
        SIGN_BIT_U64
    } else {
        (0 - off) as u64
    };
    let forward = (is_lead && off >= 0) || (!is_lead && off < 0);
    if forward {
        if step < m - pos {
            Some(pos + step)
        } else {
            None
        }
    } else {
        if step <= pos { Some(pos - step) } else { None }
    }
}

#[inline]
pub fn eval_range_op(c: Ordering, op: RangeOp) -> bool {
    match op {
        RangeOp::Ge => !matches!(c, Ordering::Less),
        RangeOp::Gt => matches!(c, Ordering::Greater),
        RangeOp::Le => !matches!(c, Ordering::Greater),
        RangeOp::Lt => matches!(c, Ordering::Less),
    }
}

#[inline]
pub fn owned_add_sub_off(a: &OwnedVal, off: RangeOff, is_sub: bool) -> OwnedVal {
    let va = match a {
        OwnedVal::Int(i) => Val::Int(*i),
        OwnedVal::Real(f) => number_result(*f),
        _ => return OwnedVal::Null,
    };
    let vo = match off {
        RangeOff::Int(i) => Val::Int(i),
        RangeOff::Real(f) => Val::Real(f),
        RangeOff::None => Val::Int(0),
    };
    let empty = Buf {
        row: b"",
        lits: b"",
        agg: b"",
    };
    match arith(if is_sub { OP_SUB } else { OP_ADD }, va, vo, empty) {
        Val::Int(i) => OwnedVal::Int(i),
        Val::Real(f) => OwnedVal::Real(f),
        _ => OwnedVal::Null,
    }
}

/// Exact translation of SQLite's `windowCodeRangeTest`: adds (ASC) or subtracts (DESC)
/// `off` using SQLite's `OP_Add`/`OP_Subtract` overflow-to-REAL and `NaN -> NULL` rules
/// (skipping arithmetic for `TEXT`/`BLOB`), then compares with `SQLITE_NULLEQ`.
pub fn range_test(
    a: &OwnedVal,
    b: &OwnedVal,
    off: RangeOff,
    desc: bool,
    op: RangeOp,
    non_native_nulls: bool,
    coll: Collation,
) -> bool {
    let a_null = owned_is_null(a);
    let b_null = owned_is_null(b);
    if non_native_nulls && (a_null || b_null) {
        let c = if a_null && b_null {
            Ordering::Equal
        } else if a_null {
            Ordering::Greater
        } else {
            Ordering::Less
        };
        return eval_range_op(c, op);
    }
    if matches!(a, OwnedVal::Text(_) | OwnedVal::Blob(_)) {
        return eval_range_op(
            compare_owned_term(NullPlacement::First, false, coll, a, b),
            op,
        );
    }
    let has_guard = (matches!(op, RangeOp::Ge) && !desc) || (matches!(op, RangeOp::Le) && desc);
    if has_guard
        && !a_null
        && !b_null
        && eval_range_op(
            compare_owned_term(NullPlacement::First, false, coll, a, b),
            op,
        )
    {
        return true;
    }
    let lhs = owned_add_sub_off(a, off, desc);
    eval_range_op(
        compare_owned_term(NullPlacement::First, false, coll, &lhs, b),
        op,
    )
}

/// Advance monotonic SQLite `RANGE` group cursors `(sg, eg)` for peer group `cg` in `0..ng`.
pub fn range_advance_groups(
    frame: WinFrame,
    start_off: RangeOff,
    end_off: RangeOff,
    cg: u64,
    ng: u64,
    grp_starts: &[u32],
    okeys: &[OwnedVal],
    ps: u64,
    perm: &[u32],
    desc: bool,
    nulls: NullPlacement,
    coll: Collation,
    sg: &mut u64,
    eg: &mut u64,
) {
    let non_native_nulls = (desc && matches!(nulls, NullPlacement::First))
        || (!desc && matches!(nulls, NullPlacement::Last));
    let cv = &okeys[perm[(ps + grp_starts[cg as usize] as u64) as usize] as u64 as usize];
    match frame.end.kind {
        WinBoundKind::UnboundedFollowing => {
            *eg = ng;
        }
        WinBoundKind::UnboundedPreceding => {
            *eg = 0;
        }
        WinBoundKind::CurrentRow => {
            *eg = cg + 1;
        }
        WinBoundKind::Following => {
            let op = if desc { RangeOp::Le } else { RangeOp::Ge };
            while *eg < ng
                && range_test(
                    cv,
                    &okeys[perm[(ps + grp_starts[*eg as usize] as u64) as usize] as u64 as usize],
                    end_off,
                    desc,
                    op,
                    non_native_nulls,
                    coll,
                )
            {
                *eg += 1;
            }
        }
        WinBoundKind::Preceding => {
            let op = if desc { RangeOp::Lt } else { RangeOp::Gt };
            let cap: u64 = cg + 1;
            while *eg < cap
                && !range_test(
                    &okeys[perm[(ps + grp_starts[*eg as usize] as u64) as usize] as u64 as usize],
                    cv,
                    end_off,
                    desc,
                    op,
                    non_native_nulls,
                    coll,
                )
            {
                *eg += 1;
            }
        }
    }
    match frame.start.kind {
        WinBoundKind::UnboundedPreceding => {
            *sg = 0;
        }
        WinBoundKind::UnboundedFollowing => {
            *sg = ng;
        }
        WinBoundKind::CurrentRow => {
            *sg = cg;
        }
        WinBoundKind::Preceding => {
            let op = if desc { RangeOp::Le } else { RangeOp::Ge };
            while *sg < *eg
                && !range_test(
                    &okeys[perm[(ps + grp_starts[*sg as usize] as u64) as usize] as u64 as usize],
                    cv,
                    start_off,
                    desc,
                    op,
                    non_native_nulls,
                    coll,
                )
            {
                *sg += 1;
            }
        }
        WinBoundKind::Following => {
            let op = if desc { RangeOp::Ge } else { RangeOp::Le };
            while *sg < *eg
                && !range_test(
                    cv,
                    &okeys[perm[(ps + grp_starts[*sg as usize] as u64) as usize] as u64 as usize],
                    start_off,
                    desc,
                    op,
                    non_native_nulls,
                    coll,
                )
            {
                *sg += 1;
            }
        }
    }
}

pub fn frame_bounds_non_range_off(
    frame: WinFrame,
    start_off: RangeOff,
    end_off: RangeOff,
    m: u64,
    pos: u64,
    g: u64,
    ng: u64,
    peer_lo: u64,
    peer_hi: u64,
    grp_starts: &[u32],
) -> (u64, u64) {
    let lo: u64 = match frame.unit {
        WinFrameUnit::Rows => match frame.start.kind {
            WinBoundKind::UnboundedPreceding => 0,
            WinBoundKind::CurrentRow => pos,
            WinBoundKind::Preceding => {
                let k: u64 = match start_off {
                    RangeOff::Int(i) => i as u64,
                    _ => 0,
                };
                if k >= pos { 0 } else { pos - k }
            }
            WinBoundKind::Following => {
                let k: u64 = match start_off {
                    RangeOff::Int(i) => i as u64,
                    _ => 0,
                };
                if k >= m - pos { m } else { pos + k }
            }
            WinBoundKind::UnboundedFollowing => m,
        },
        WinFrameUnit::Groups => match frame.start.kind {
            WinBoundKind::UnboundedPreceding => 0,
            WinBoundKind::CurrentRow => peer_lo,
            WinBoundKind::Preceding => {
                let k: u64 = match start_off {
                    RangeOff::Int(i) => i as u64,
                    _ => 0,
                };
                if k >= g {
                    0
                } else {
                    grp_starts[(g - k) as usize] as u64
                }
            }
            WinBoundKind::Following => {
                let k: u64 = match start_off {
                    RangeOff::Int(i) => i as u64,
                    _ => 0,
                };
                if k >= ng - g {
                    m
                } else if grp_starts.len() > 1 {
                    grp_starts[(g + k) as usize] as u64
                } else {
                    peer_lo
                }
            }
            WinBoundKind::UnboundedFollowing => m,
        },
        WinFrameUnit::Range => match frame.start.kind {
            WinBoundKind::UnboundedPreceding => 0,
            WinBoundKind::CurrentRow => peer_lo,
            WinBoundKind::UnboundedFollowing => m,
            WinBoundKind::Preceding | WinBoundKind::Following => peer_lo,
        },
    };
    let hi: u64 = match frame.unit {
        WinFrameUnit::Rows => match frame.end.kind {
            WinBoundKind::UnboundedFollowing => m,
            WinBoundKind::CurrentRow => pos + 1,
            WinBoundKind::Preceding => {
                let k: u64 = match end_off {
                    RangeOff::Int(i) => i as u64,
                    _ => 0,
                };
                if k > pos { 0 } else { pos + 1 - k }
            }
            WinBoundKind::Following => {
                let k: u64 = match end_off {
                    RangeOff::Int(i) => i as u64,
                    _ => 0,
                };
                if k >= m - pos - 1 { m } else { pos + 1 + k }
            }
            WinBoundKind::UnboundedPreceding => 0,
        },
        WinFrameUnit::Groups => match frame.end.kind {
            WinBoundKind::UnboundedFollowing => m,
            WinBoundKind::CurrentRow => peer_hi,
            WinBoundKind::Preceding => {
                let k: u64 = match end_off {
                    RangeOff::Int(i) => i as u64,
                    _ => 0,
                };
                if k > g {
                    0
                } else if grp_starts.len() > 1 {
                    grp_starts[(g + 1 - k) as usize] as u64
                } else {
                    peer_hi
                }
            }
            WinBoundKind::Following => {
                let k: u64 = match end_off {
                    RangeOff::Int(i) => i as u64,
                    _ => 0,
                };
                if k >= ng - 1 - g {
                    m
                } else {
                    grp_starts[(g + 1 + k) as usize] as u64
                }
            }
            WinBoundKind::UnboundedPreceding => 0,
        },
        WinFrameUnit::Range => match frame.end.kind {
            WinBoundKind::UnboundedFollowing => m,
            WinBoundKind::CurrentRow => peer_hi,
            WinBoundKind::UnboundedPreceding => 0,
            WinBoundKind::Preceding | WinBoundKind::Following => peer_hi,
        },
    };
    if lo > hi { (0, 0) } else { (lo, hi) }
}

#[inline]
pub fn frame_excluded(ex: WinExclude, pos: u64, peer_lo: u64, peer_hi: u64, j: u64) -> bool {
    match ex {
        WinExclude::Omitted | WinExclude::NoOthers => false,
        WinExclude::CurrentRow => j == pos,
        WinExclude::Group => j >= peer_lo && j < peer_hi,
        WinExclude::Ties => j >= peer_lo && j < peer_hi && j != pos,
    }
}

/// Return the `want`-th (0-based) index in `[lo, hi)` not excluded by `ex`, in O(1).
pub fn nth_non_excluded(
    lo: u64,
    hi: u64,
    ex: WinExclude,
    pos: u64,
    peer_lo: u64,
    peer_hi: u64,
    want: u64,
) -> Option<u64> {
    if lo >= hi {
        return None;
    }
    match ex {
        WinExclude::Omitted | WinExclude::NoOthers => {
            if want < hi - lo {
                Some(lo + want)
            } else {
                None
            }
        }
        WinExclude::CurrentRow => {
            if pos < lo || pos >= hi {
                return if want < hi - lo {
                    Some(lo + want)
                } else {
                    None
                };
            }
            let left: u64 = pos - lo;
            if want < left {
                return Some(lo + want);
            }
            let rem: u64 = want - left;
            if rem < hi - (pos + 1) {
                Some(pos + 1 + rem)
            } else {
                None
            }
        }
        WinExclude::Group => {
            let e_lo = lo.max(peer_lo);
            let e_hi = hi.min(peer_hi);
            if e_lo >= e_hi {
                return if want < hi - lo {
                    Some(lo + want)
                } else {
                    None
                };
            }
            let left: u64 = e_lo - lo;
            if want < left {
                return Some(lo + want);
            }
            let rem: u64 = want - left;
            if rem < hi - e_hi {
                Some(e_hi + rem)
            } else {
                None
            }
        }
        WinExclude::Ties => {
            // Up to three kept segments: [lo, a), [pos, pos+1) if in [lo, hi), [b, hi).
            let a = hi.min(lo.max(peer_lo));
            let b = lo.max(hi.min(peer_hi));
            let s0: u64 = a - lo;
            if want < s0 {
                return Some(lo + want);
            }
            let mut rem: u64 = want - s0;
            if pos >= a && pos < b {
                if rem == 0 {
                    return Some(pos);
                }
                rem -= 1;
            }
            if rem < hi - b { Some(b + rem) } else { None }
        }
    }
}

pub fn first_non_excluded(
    lo: u64,
    hi: u64,
    ex: WinExclude,
    pos: u64,
    peer_lo: u64,
    peer_hi: u64,
) -> Option<u64> {
    nth_non_excluded(lo, hi, ex, pos, peer_lo, peer_hi, 0)
}

pub fn last_non_excluded(
    lo: u64,
    hi: u64,
    ex: WinExclude,
    pos: u64,
    peer_lo: u64,
    peer_hi: u64,
) -> Option<u64> {
    if lo >= hi {
        return None;
    }
    match ex {
        WinExclude::Omitted | WinExclude::NoOthers => Some(hi - 1),
        WinExclude::CurrentRow => {
            let j: u64 = hi - 1;
            if j == pos {
                if j > lo { Some(j - 1) } else { None }
            } else {
                Some(j)
            }
        }
        WinExclude::Group => {
            let e_lo = lo.max(peer_lo);
            let e_hi = hi.min(peer_hi);
            if e_lo >= e_hi {
                return Some(hi - 1);
            }
            if hi > e_hi {
                return Some(hi - 1);
            }
            if e_lo > lo { Some(e_lo - 1) } else { None }
        }
        WinExclude::Ties => {
            let a = hi.min(lo.max(peer_lo));
            let b = lo.max(hi.min(peer_hi));
            if hi > b {
                return Some(hi - 1);
            }
            if pos >= a && pos < b {
                return Some(pos);
            }
            if a > lo { Some(a - 1) } else { None }
        }
    }
}
