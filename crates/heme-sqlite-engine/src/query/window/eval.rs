use crate::*;

pub const SIGN_BIT_U64: u64 = 1 << 63;

#[derive(Clone, Copy, Debug)]
pub struct WinRow {
    pub p_off: u32,
    pub p_len: u32,
    pub r_off: u32,
    pub r_len: u32,
    pub v_off: u32,
    pub v_len: u32,
    pub a_off: u32,
    pub a_len: u32,
    pub rowid: i64,
    pub ord: u64,
    pub missing: bool,
}

/// Flat-arena staging buffer holding rows emitted after `WHERE`/`GROUP BY`/`HAVING`
/// until every `OVER` expression in the `SELECT` has been evaluated.
#[derive(Debug)]
pub struct WinBuf {
    pub rows: Vec<WinRow>,
    pub bytes: Bytes,
    pub types: Vec<u64>,
    pub offs: Vec<u64>,
    pub vals: Vec<Val>,
    pub aggs: Vec<Val>,
    pub retained: u64,
    pub peak: u64,
    pub hash_key: SipKey,
}

#[derive(Clone, Copy, Debug)]
pub enum RangeOff {
    None,
    Int(i64),
    Real(f64),
}

#[derive(Clone, Copy, Debug)]
pub enum RangeOp {
    Ge,
    Gt,
    Le,
    Lt,
}

#[inline(always)]
pub fn check_u32_add(cur: u64, add: u64) -> Result<(), Error> {
    let lim = u32::MAX as u64;
    if cur > lim || add > lim - cur {
        return Err(Error::ResourceLimit);
    };
    Ok(())
}

#[inline(always)]
pub fn owned_data_len(v: &OwnedVal) -> u64 {
    match v {
        OwnedVal::Text(s) => s.len() as u64,
        OwnedVal::Blob(b) => b.len() as u64,
        _ => 0,
    }
}

#[inline]
pub fn charge_tracked(retained: &mut u64, bucket: &mut u64, n: u64) -> Result<(), Error> {
    charge(retained, n)?;
    *bucket += n;
    Ok(())
}

pub fn win_rebase_val(
    v: Val,
    buf: Buf<'_>,
    base: u64,
    bytes: &mut Bytes,
    retained: &mut u64,
) -> Result<Val, Error> {
    match v {
        Val::Null | Val::Int(_) | Val::Real(_) | Val::LitText { .. } | Val::LitBlob { .. } => Ok(v),
        Val::Text { .. } | Val::AggText { .. } | Val::JsonText { .. } => {
            let s = val_bytes(v, buf);
            charge(retained, s.len() as u64)?;
            check_u32_add(bytes.len() as u64, s.len() as u64)?;
            let start = bytes.len() as u64;
            bytes.push_bytes(s);
            Ok(Val::Text {
                off: (start - base) as u32,
                len: s.len() as u64 as u32,
            })
        }
        Val::Blob { .. } | Val::AggBlob { .. } => {
            let s = val_bytes(v, buf);
            charge(retained, s.len() as u64)?;
            check_u32_add(bytes.len() as u64, s.len() as u64)?;
            let start = bytes.len() as u64;
            bytes.push_bytes(s);
            Ok(Val::Blob {
                off: (start - base) as u32,
                len: s.len() as u64 as u32,
            })
        }
    }
}

/// Capture one post-filter (or post-`HAVING` group) row into `win`'s flat arenas.
/// Rebased `values` and `aggs` bytes are appended into the row's own `payload` slice
/// so reconstructed `RowView`s never alias `tmp`.
pub fn win_push_row(
    row: &RowView<'_>,
    row_buf: Buf<'_>,
    ordinal: u64,
    win: &mut WinBuf,
) -> Result<(), Error> {
    check_u32_add(win.rows.len() as u64, 1)?;
    let p_off = win.bytes.len() as u64;
    let r_off = win.types.len() as u64;
    let mut r_len: u64 = 0;
    let v_off = win.vals.len() as u64;
    let v_len = row.values.len() as u64;
    let a_off = win.aggs.len() as u64;
    let a_len = row.aggs.len() as u64;
    if v_len == 0 {
        let pn = row.payload.len() as u64;
        let rn = row.types.len() as u64;
        if pn > MAX_RETAINED {
            return Err(Error::ResourceLimit);
        }
        if rn > MAX_RETAINED / 16 {
            return Err(Error::ResourceLimit);
        }
        charge(&mut win.retained, 64 + pn + rn * 16)?;
        check_u32_add(p_off, pn)?;
        check_u32_add(r_off, rn)?;
        win.bytes.push_bytes(row.payload);
        for k in 0..rn {
            win.types.push(row.types[k as usize]);
            win.offs.push(row.offsets[k as usize]);
        }
        r_len = rn;
    } else {
        if v_len > MAX_RETAINED / 24 {
            return Err(Error::ResourceLimit);
        }
        charge(&mut win.retained, 64 + v_len * 24)?;
        check_u32_add(v_off, v_len)?;
        for k in 0..v_len {
            let rv = win_rebase_val(
                row.values[k as usize],
                row_buf,
                p_off,
                &mut win.bytes,
                &mut win.retained,
            )?;
            win.vals.push(rv);
        }
    }
    if a_len > 0 {
        if a_len > MAX_RETAINED / 24 {
            return Err(Error::ResourceLimit);
        }
        charge(&mut win.retained, a_len * 24)?;
        check_u32_add(a_off, a_len)?;
        for k in 0..a_len {
            let av = win_rebase_val(
                row.aggs[k as usize],
                row_buf,
                p_off,
                &mut win.bytes,
                &mut win.retained,
            )?;
            win.aggs.push(av);
        }
    }
    let p_len: u64 = win.bytes.len() as u64 - p_off;
    if p_len > u32::MAX as u64 {
        return Err(Error::ResourceLimit);
    }
    win.rows.push(WinRow {
        p_off: p_off as u32,
        p_len: p_len as u32,
        r_off: r_off as u32,
        r_len: r_len as u32,
        v_off: v_off as u32,
        v_len: v_len as u32,
        a_off: a_off as u32,
        a_len: a_len as u32,
        rowid: row.rowid,
        ord: ordinal,
        missing: row.missing,
    });
    if win.rows.len() as u64 > win.peak {
        win.peak = win.rows.len() as u64;
    };
    Ok(())
}

#[inline(always)]
pub fn win_row_view<'a>(q: &'a Query, t: TableRef<'a>, win: &'a WinBuf, ri: u64) -> RowView<'a> {
    let r = win.rows[ri as usize];
    let po = r.p_off as u64;
    let ro = r.r_off as u64;
    let vo = r.v_off as u64;
    let ao = r.a_off as u64;
    RowView {
        table: t,
        payload: &win.bytes[po as usize..(po + r.p_len as u64) as usize],
        types: &(&win.types)[ro as usize..(ro + r.r_len as u64) as usize],
        offsets: &(&win.offs)[ro as usize..(ro + r.r_len as u64) as usize],
        rowid: r.rowid,
        values: &(&win.vals)[vo as usize..(vo + r.v_len as u64) as usize],
        aggs: &(&win.aggs)[ao as usize..(ao + r.a_len as u64) as usize],
        missing: r.missing,
        sql: q.sql,
        wins: None,
    }
}

#[inline]
pub fn eval_owned_at(
    q: &Query,
    t: TableRef<'_>,
    win: &WinBuf,
    ri: u64,
    e: ExprId,
    tmp: &mut Bytes,
) -> Result<OwnedVal, Error> {
    match q.exprs[e.raw as usize].kind {
        ExprKind::Rowid => {
            let r = win.rows[ri as usize];
            if r.missing {
                Ok(OwnedVal::Null)
            } else {
                Ok(OwnedVal::Int(r.rowid))
            }
        }
        ExprKind::Lit(lv) => match lv {
            Val::Null => Ok(OwnedVal::Null),
            Val::Int(i) => Ok(OwnedVal::Int(i)),
            Val::Real(f) => Ok(OwnedVal::Real(f)),
            _ => Ok(owned_of(
                lv,
                Buf {
                    row: b"",
                    lits: &q.lits,
                    agg: b"",
                },
            )),
        },
        ExprKind::Col(ci) => {
            if ci == ROWID_COL || is_rowid_col(t, ci) {
                let r = win.rows[ri as usize];
                if r.missing {
                    Ok(OwnedVal::Null)
                } else {
                    Ok(OwnedVal::Int(r.rowid))
                }
            } else {
                tmp.clear();
                let row = win_row_view(q, t, win, ri);
                let v = read_col(q, &row, ci, tmp)?;
                match v {
                    Val::Null => Ok(OwnedVal::Null),
                    Val::Int(i) => Ok(OwnedVal::Int(i)),
                    Val::Real(f) => Ok(OwnedVal::Real(f)),
                    _ => Ok(owned_of(v, row.buf(q, tmp))),
                }
            }
        }
        _ => {
            tmp.clear();
            let row = win_row_view(q, t, win, ri);
            let v = eval_expr(q, &row, e, tmp)?;
            match v {
                Val::Null => Ok(OwnedVal::Null),
                Val::Int(i) => Ok(OwnedVal::Int(i)),
                Val::Real(f) => Ok(OwnedVal::Real(f)),
                _ => Ok(owned_of(v, row.buf(q, tmp))),
            }
        }
    }
}

#[inline(always)]
pub fn store_out(
    out: &mut Vec<OwnedVal>,
    idx: u64,
    val: OwnedVal,
    retained: &mut u64,
) -> Result<(), Error> {
    let nbytes = owned_data_len(&val);
    if nbytes > 0 {
        charge(retained, nbytes)?;
    }
    out[idx as usize] = val;
    Ok(())
}

pub fn win_step_agg(
    q: &Query,
    t: TableRef<'_>,
    win: &WinBuf,
    ri: u64,
    spec: AggArg,
    state: &mut AggState,
    aux: &mut AggAux,
    retained: &mut u64,
    aux_ret: &mut u64,
    tmp: &mut Bytes,
) -> Result<(), Error> {
    tmp.clear();
    let row = win_row_view(q, t, win, ri);
    if let Some(fe) = spec.filter
        && !matches!(predicate(q, &row, fe, tmp)?, Tri::True)
    {
        return Ok(());
    }
    let sep = if let Some(se) = spec.separator {
        eval_leaf(q, &row, se, tmp)?
    } else {
        Val::Null
    };
    let v = if let Some(ae) = spec.arg {
        eval_leaf(q, &row, ae, tmp)?
    } else {
        Val::Int(1)
    };
    let coll = if let Some(ae) = spec.arg {
        expr_coll(q, ae)
    } else {
        Collation::Binary
    };
    let before = *retained;
    let _ = add_agg(spec, v, sep, row.buf(q, tmp), coll, state, aux, retained)?;
    if *retained >= before {
        *aux_ret += *retained - before;
        Ok(())
    } else {
        *aux_ret -= before - *retained;
        Ok(())
    }
}

/// True when row `ri` passes `spec.filter` and sets `AggState.real` (non-integer numeric/text/blob)
/// for a sliding `sum()` window frame whose SQLite VDBE cursor sweeps past `ri` before `lo`.
pub fn row_triggers_sticky_real(
    q: &Query,
    t: TableRef<'_>,
    win: &WinBuf,
    ri: u64,
    spec: AggArg,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    tmp.clear();
    let row = win_row_view(q, t, win, ri);
    if let Some(fe) = spec.filter
        && !matches!(predicate(q, &row, fe, tmp)?, Tri::True)
    {
        return Ok(false);
    }
    let Some(ae) = spec.arg else {
        return Ok(false);
    };
    let v = eval_leaf(q, &row, ae, tmp)?;
    if matches!(v, Val::Null) {
        return Ok(false);
    }
    let mut st = AggState {
        count: 0,
        isum: 0,
        sum: 0.0,
        correction: 0.0,
        text_id: 0,
        seen_id: 0,
        best_id: 0,
        best_tag: 0,
        real: false,
        overflow: false,
    };
    add_number(&mut st, v, row.buf(q, tmp));
    Ok(st.real)
}

pub fn win_finish_agg(
    state: AggState,
    func: Aggregate,
    aux: &AggAux,
    tmp: &mut Bytes,
) -> Result<OwnedVal, Error> {
    tmp.clear();
    let v = group_result(state, func, aux, tmp)?;
    Ok(owned_of(
        v,
        Buf {
            row: b"",
            lits: b"",
            agg: tmp,
        },
    ))
}

/// Evaluate row `ri` once for the incremental integer/count sliding-window path.
/// Marks `slide_kind[j]` as `1` (filtered-out or NULL) or `2` (active), and returns
/// `false` when a non-integer numeric/text/blob value requires the exact fallback loop.
pub fn slide_load_row(
    q: &Query,
    t: TableRef<'_>,
    win: &WinBuf,
    ri: u64,
    spec: AggArg,
    j: u64,
    slide_kind: &mut Vec<u8>,
    slide_val: &mut Vec<i64>,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    if slide_kind[j as usize] != 0 {
        return Ok(true);
    }
    tmp.clear();
    let row = win_row_view(q, t, win, ri);
    if let Some(fe) = spec.filter
        && !matches!(predicate(q, &row, fe, tmp)?, Tri::True)
    {
        slide_kind[j as usize] = 1;
        return Ok(true);
    }
    let v = if let Some(ae) = spec.arg {
        eval_leaf(q, &row, ae, tmp)?
    } else {
        Val::Int(1)
    };
    if matches!(v, Val::Null) {
        slide_kind[j as usize] = 1;
        return Ok(true);
    }
    if matches!(spec.func, Aggregate::Count) {
        slide_kind[j as usize] = 2;
        return Ok(true);
    }
    if let Val::Int(iv) = v {
        slide_kind[j as usize] = 2;
        slide_val[j as usize] = iv;
        return Ok(true);
    }
    Ok(false)
}

#[inline]
pub fn expr_is_pure_leaf(q: &Query, e: ExprId) -> bool {
    matches!(
        q.exprs[e.raw as usize].kind,
        ExprKind::Lit(_) | ExprKind::Truth(_) | ExprKind::Rowid
    )
}

/// Evaluate window function arguments across every row `0..n` when the main loop would
/// otherwise skip unpicked, filtered-out, out-of-frame, or non-first rows (matching SQLite,
/// which evaluates every window argument when loading its window sorter/buffer).
pub fn probe_window_args(
    q: &Query,
    t: TableRef<'_>,
    win: &WinBuf,
    w: &WinExpr,
    perm: &[u32],
    whole_part: bool,
    running_prefix: bool,
    tmp: &mut Bytes,
) -> Result<(), Error> {
    let e0: Option<ExprId>;
    let mut e1: Option<ExprId> = None;
    let mut e2: Option<ExprId> = None;
    match w.func {
        WinFunc::Ntile => {
            e0 = w.arg0;
        }
        WinFunc::FirstValue | WinFunc::LastValue => {
            e0 = w.arg0;
        }
        WinFunc::NthValue => {
            e0 = w.arg0;
            e1 = w.arg1;
        }
        WinFunc::Agg => {
            if (whole_part || running_prefix) && w.agg.filter.is_none() {
                return Ok(());
            }
            e0 = w.agg.arg;
            e1 = w.agg.separator;
            e2 = w.agg.filter;
        }
        _ => return Ok(()),
    }
    let c0 = if let Some(e) = e0 {
        !expr_is_pure_leaf(q, e)
    } else {
        false
    };
    let c1 = if let Some(e) = e1 {
        !expr_is_pure_leaf(q, e)
    } else {
        false
    };
    let c2 = if let Some(e) = e2 {
        !expr_is_pure_leaf(q, e)
    } else {
        false
    };
    if !c0 && !c1 && !c2 {
        return Ok(());
    }
    for pos in 0..perm.len() as u64 {
        let row = win_row_view(q, t, win, perm[pos as usize] as u64);
        if c2 && let Some(e) = e2 {
            tmp.clear();
            let _ = eval_leaf(q, &row, e, tmp)?;
        }
        if c0 && let Some(e) = e0 {
            tmp.clear();
            let _ = eval_leaf(q, &row, e, tmp)?;
        }
        if c1 && let Some(e) = e1 {
            tmp.clear();
            let _ = eval_leaf(q, &row, e, tmp)?;
        }
    }
    Ok(())
}

pub fn eval_partition(
    q: &Query,
    t: TableRef<'_>,
    win: &WinBuf,
    w: &WinExpr,
    wi: u64,
    nw: u64,
    frame: WinFrame,
    whole_part: bool,
    running_prefix: bool,
    start_off: RangeOff,
    end_off: RangeOff,
    perm: &[u32],
    ps: u64,
    pe: u64,
    okeys: &[OwnedVal],
    no: u64,
    ord_keys: &[OrderKey],
    ocolls: &[Collation],
    row_grp: &mut Vec<u32>,
    grp_starts: &mut Vec<u32>,
    peer_ret: &mut u64,
    out: &mut Vec<OwnedVal>,
    retained: &mut u64,
    tmp: &mut Bytes,
) -> Result<(), Error> {
    let m: u64 = pe - ps;
    if m == 0 {
        return Ok(());
    }
    let at = w.at as u64;
    // Fast path for `row_number()` (no peer groups needed).
    if matches!(w.func, WinFunc::RowNumber) {
        for pos in 0..m {
            let ri = perm[(ps + pos) as usize] as u64;
            out[(ri * nw + wi) as usize] = OwnedVal::Int((pos + 1) as i64);
        }
        return Ok(());
    }
    // Fast path for whole-partition unexcluded `COUNT(*)`.
    if matches!(w.func, WinFunc::Agg)
        && whole_part
        && matches!(w.agg.func, Aggregate::Count)
        && w.agg.arg.is_none()
        && w.agg.filter.is_none()
    {
        for pos in 0..m {
            let ri = perm[(ps + pos) as usize] as u64;
            out[(ri * nw + wi) as usize] = OwnedVal::Int(m as i64);
        }
        return Ok(());
    }
    // Compute peer groups when ordering is present (when `no == 0`, all rows form one peer group).
    row_grp.clear();
    grp_starts.clear();
    let need_peers = match w.func {
        WinFunc::Rank | WinFunc::DenseRank | WinFunc::PercentRank | WinFunc::CumeDist => true,
        WinFunc::Agg | WinFunc::FirstValue | WinFunc::LastValue | WinFunc::NthValue => {
            !whole_part
                && (no > 0)
                && (matches!(frame.unit, WinFrameUnit::Range | WinFrameUnit::Groups)
                    || matches!(frame.exclude, WinExclude::Group | WinExclude::Ties))
        }
        _ => false,
    };
    if need_peers && no > 0 {
        if m > MAX_RETAINED / 8 {
            return Err(Error::ResourceLimit);
        }
        let want_peer: u64 = (m + m + 1) * 4;
        if want_peer > *peer_ret {
            {
                let n = want_peer - *peer_ret;
                charge_tracked(retained, peer_ret, n)
            }?;
        }
        row_grp.reserve(m as usize);
        grp_starts.push(0);
        row_grp.push(0);
        let mut cur_g: u32 = 0;
        for pos in 1..m {
            let pa: u64 = perm[(ps + pos - 1) as usize] as u64 * no;
            let pb: u64 = perm[(ps + pos) as usize] as u64 * no;
            let same = 'find_1: {
                for k in 0..no {
                    let ok = ord_keys[k as usize];
                    if !matches!(
                        compare_owned_term(
                            ok.nulls,
                            ok.desc,
                            ocolls[k as usize],
                            &okeys[(pa + k) as usize],
                            &okeys[(pb + k) as usize]
                        ),
                        Ordering::Equal
                    ) {
                        break 'find_1 false;
                    }
                }
                true
            };
            if !same {
                cur_g += 1;
                grp_starts.push(pos as u32);
            }
            row_grp.push(cur_g);
        }
        grp_starts.push(m as u32);
    }
    match w.func {
        WinFunc::RowNumber => Ok(()),
        WinFunc::Rank => {
            for pos in 0..m {
                let lo: u64 = if grp_starts.len() > 1 {
                    grp_starts[row_grp[pos as usize] as u64 as usize] as u64
                } else {
                    0
                };
                out[(perm[(ps + pos) as usize] as u64 * nw + wi) as usize] =
                    OwnedVal::Int((lo + 1) as i64);
            }
            Ok(())
        }
        WinFunc::DenseRank => {
            for pos in 0..m {
                let g: u64 = if !row_grp.is_empty() {
                    row_grp[pos as usize] as u64
                } else {
                    0
                };
                out[(perm[(ps + pos) as usize] as u64 * nw + wi) as usize] =
                    OwnedVal::Int((g + 1) as i64);
            }
            Ok(())
        }
        WinFunc::PercentRank => {
            for pos in 0..m {
                let lo: u64 = if grp_starts.len() > 1 {
                    grp_starts[row_grp[pos as usize] as u64 as usize] as u64
                } else {
                    0
                };
                let val = if m <= 1 {
                    0.0
                } else {
                    lo as f64 / (m - 1) as f64
                };
                out[(perm[(ps + pos) as usize] as u64 * nw + wi) as usize] = OwnedVal::Real(val);
            }
            Ok(())
        }
        WinFunc::CumeDist => {
            for pos in 0..m {
                let hi: u64 = if grp_starts.len() > 1 {
                    grp_starts[(row_grp[pos as usize] as u64 + 1) as usize] as u64
                } else {
                    m
                };
                out[(perm[(ps + pos) as usize] as u64 * nw + wi) as usize] =
                    OwnedVal::Real(hi as f64 / m as f64);
            }
            Ok(())
        }
        WinFunc::Ntile => {
            let Some(ae) = w.arg0 else {
                return Err(Error::Corrupt);
            };
            tmp.clear();
            let r0 = win_row_view(q, t, win, perm[ps as usize] as u64);
            let nv = eval_leaf(q, &r0, ae, tmp)?;
            if matches!(nv, Val::Null) {
                return Err(Error::Sql(at));
            }
            let k = integer_value(nv, r0.buf(q, tmp));
            if k <= 0 {
                return Err(Error::Sql(at));
            }
            let ku = k as u64;
            if ku >= m {
                for pos in 0..m {
                    out[(perm[(ps + pos) as usize] as u64 * nw + wi) as usize] =
                        OwnedVal::Int((pos + 1) as i64);
                }
                Ok(())
            } else {
                let q_sz: u64 = m / ku;
                let rem: u64 = m % ku;
                let cut: u64 = rem * (q_sz + 1);
                for pos in 0..m {
                    let b: u64 = if pos < cut {
                        pos / (q_sz + 1) + 1
                    } else {
                        rem + (pos - cut) / q_sz + 1
                    };
                    out[(perm[(ps + pos) as usize] as u64 * nw + wi) as usize] =
                        OwnedVal::Int(b as i64);
                }
                Ok(())
            }
        }
        WinFunc::Lag | WinFunc::Lead => {
            let is_lead = matches!(w.func, WinFunc::Lead);
            let Some(ae) = w.arg0 else {
                return Err(Error::Corrupt);
            };
            if m > MAX_RETAINED / 32 {
                return Err(Error::ResourceLimit);
            }
            let mut vals_ret: u64 = 0;
            charge_tracked(retained, &mut vals_ret, m * 32)?;
            let mut vals = Vec::with_capacity(m as usize);
            for pos in 0..m {
                let ov = eval_owned_at(q, t, win, perm[(ps + pos) as usize] as u64, ae, tmp)?;
                charge_tracked(retained, &mut vals_ret, owned_data_len(&ov))?;
                vals.push(ov);
            }
            for pos in 0..m {
                let ri = perm[(ps + pos) as usize] as u64;
                let off_opt = if let Some(oe) = w.arg1 {
                    tmp.clear();
                    let row = win_row_view(q, t, win, ri);
                    let ov = eval_leaf(q, &row, oe, tmp)?;
                    parse_lag_offset(ov, row.buf(q, tmp))
                } else {
                    Some(1)
                };
                let dflt = if let Some(de) = w.arg2 {
                    eval_owned_at(q, t, win, ri, de, tmp)?
                } else {
                    OwnedVal::Null
                };
                let res = if let Some(off) = off_opt {
                    if let Some(ti) = lag_target(pos, m, off, is_lead) {
                        vals[ti as usize].clone()
                    } else {
                        dflt
                    }
                } else {
                    dflt
                };
                store_out(out, ri * nw + wi, res, retained)?;
            }
            *retained -= vals_ret;
            Ok(())
        }
        WinFunc::Agg => {
            let hash_key = win.hash_key;
            let aspec = w.agg;
            if whole_part {
                let mut st = AggState {
                    count: 0,
                    isum: 0,
                    sum: 0.0,
                    correction: 0.0,
                    text_id: 0,
                    seen_id: 0,
                    best_id: 0,
                    best_tag: 0,
                    real: false,
                    overflow: false,
                };
                let mut aux = AggAux {
                    hash_key,
                    texts: Vec::new(),
                    seen: Vec::new(),
                    bests: Vec::new(),
                    scratch: Bytes::new(),
                };
                let mut aux_ret: u64 = 0;
                for pos in 0..m {
                    win_step_agg(
                        q,
                        t,
                        win,
                        perm[(ps + pos) as usize] as u64,
                        aspec,
                        &mut st,
                        &mut aux,
                        retained,
                        &mut aux_ret,
                        tmp,
                    )?;
                }
                let res = win_finish_agg(st, aspec.func, &aux, tmp)?;
                if aux_ret > 0 {
                    drop(aux);
                    *retained -= aux_ret;
                }
                for pos in 0..m {
                    let ri = perm[(ps + pos) as usize] as u64;
                    store_out(out, ri * nw + wi, res.clone(), retained)?;
                }
                return Ok(());
            }
            if running_prefix {
                let mut st = AggState {
                    count: 0,
                    isum: 0,
                    sum: 0.0,
                    correction: 0.0,
                    text_id: 0,
                    seen_id: 0,
                    best_id: 0,
                    best_tag: 0,
                    real: false,
                    overflow: false,
                };
                let mut aux = AggAux {
                    hash_key,
                    texts: Vec::new(),
                    seen: Vec::new(),
                    bests: Vec::new(),
                    scratch: Bytes::new(),
                };
                if matches!(frame.unit, WinFrameUnit::Rows)
                    && !aspec.distinct
                    && aspec.filter.is_none()
                    && aspec.separator.is_none()
                    && matches!(
                        aspec.func,
                        Aggregate::Count | Aggregate::Sum | Aggregate::Total | Aggregate::Avg
                    )
                {
                    let arg_opt = aspec.arg;
                    let coll = if let Some(ae) = arg_opt {
                        expr_coll(q, ae)
                    } else {
                        Collation::Binary
                    };
                    let is_count = matches!(aspec.func, Aggregate::Count);
                    let mut arg_col: Option<u32> = None;
                    let mut arg_rowid = false;
                    let mut arg_lit = Val::Null;
                    let mut arg_is_lit = false;
                    if let Some(ae) = arg_opt {
                        match q.exprs[ae.raw as usize].kind {
                            ExprKind::Col(ci) => {
                                arg_col = Some(ci);
                            }
                            ExprKind::Rowid => {
                                arg_rowid = true;
                            }
                            ExprKind::Lit(lv) => {
                                arg_lit = lv;
                                arg_is_lit = true;
                            }
                            _ => {}
                        }
                    }
                    let col_rowid = if let Some(ci) = arg_col {
                        ci == ROWID_COL || is_rowid_col(t, ci)
                    } else {
                        false
                    };
                    let simple_direct = col_rowid || arg_rowid;
                    for pos in 0..m {
                        let ri = perm[(ps + pos) as usize] as u64;
                        tmp.clear();
                        let v = if arg_opt.is_none() {
                            Val::Int(1)
                        } else if arg_is_lit {
                            arg_lit
                        } else if simple_direct {
                            let r = win.rows[ri as usize];
                            if r.missing {
                                Val::Null
                            } else {
                                Val::Int(r.rowid)
                            }
                        } else {
                            let row = win_row_view(q, t, win, ri);
                            if let Some(ci) = arg_col {
                                read_col(q, &row, ci, tmp)?
                            } else if let Some(ae) = arg_opt {
                                eval_expr(q, &row, ae, tmp)?
                            } else {
                                Val::Int(1)
                            }
                        };
                        if is_count {
                            if !matches!(v, Val::Null) {
                                st.count += 1;
                            }
                        } else if !matches!(v, Val::Null) {
                            if let Val::Int(iv) = v
                                && !st.real
                            {
                                if let Some(next) = add_i(st.isum, iv) {
                                    st.isum = next;
                                    st.count += 1;
                                } else {
                                    let row = win_row_view(q, t, win, ri);
                                    let _ = add_agg(
                                        aspec,
                                        v,
                                        Val::Null,
                                        row.buf(q, tmp),
                                        coll,
                                        &mut st,
                                        &mut aux,
                                        retained,
                                    )?;
                                }
                            } else {
                                let bb = if simple_direct || arg_is_lit || arg_opt.is_none() {
                                    Buf {
                                        row: b"",
                                        lits: &q.lits,
                                        agg: tmp,
                                    }
                                } else {
                                    let row = win_row_view(q, t, win, ri);
                                    row.buf(q, tmp)
                                };
                                let _ = add_agg(
                                    aspec,
                                    v,
                                    Val::Null,
                                    bb,
                                    coll,
                                    &mut st,
                                    &mut aux,
                                    retained,
                                )?;
                            }
                        }
                        let res = if is_count {
                            OwnedVal::Int(st.count as i64)
                        } else if st.count == 0 {
                            if matches!(aspec.func, Aggregate::Total) {
                                OwnedVal::Real(0.0)
                            } else {
                                OwnedVal::Null
                            }
                        } else if matches!(aspec.func, Aggregate::Sum) && !st.real {
                            if st.overflow {
                                return Err(Error::IntegerOverflow);
                            }
                            OwnedVal::Int(st.isum)
                        } else {
                            let rv = scalar_group_result(st, aspec.func)?;
                            match rv {
                                Val::Null => OwnedVal::Null,
                                Val::Int(i) => OwnedVal::Int(i),
                                Val::Real(f) => OwnedVal::Real(f),
                                _ => owned_of(
                                    rv,
                                    Buf {
                                        row: b"",
                                        lits: b"",
                                        agg: b"",
                                    },
                                ),
                            }
                        };
                        if matches!(res, OwnedVal::Null | OwnedVal::Int(_) | OwnedVal::Real(_)) {
                            out[(ri * nw + wi) as usize] = res;
                        } else {
                            store_out(out, ri * nw + wi, res, retained)?;
                        }
                    }
                    return Ok(());
                }
                let mut aux_ret: u64 = 0;
                if matches!(frame.unit, WinFrameUnit::Rows) {
                    for pos in 0..m {
                        let ri = perm[(ps + pos) as usize] as u64;
                        win_step_agg(
                            q,
                            t,
                            win,
                            ri,
                            aspec,
                            &mut st,
                            &mut aux,
                            retained,
                            &mut aux_ret,
                            tmp,
                        )?;
                        let res = win_finish_agg(st, aspec.func, &aux, tmp)?;
                        store_out(out, ri * nw + wi, res, retained)?;
                    }
                } else if grp_starts.len() > 1 {
                    let ng: u64 = grp_starts.len() as u64 - 1;
                    for g in 0..ng {
                        let gs = grp_starts[g as usize] as u64;
                        let ge = grp_starts[(g + 1) as usize] as u64;
                        for pos in gs..ge {
                            win_step_agg(
                                q,
                                t,
                                win,
                                perm[(ps + pos) as usize] as u64,
                                aspec,
                                &mut st,
                                &mut aux,
                                retained,
                                &mut aux_ret,
                                tmp,
                            )?;
                        }
                        let res = win_finish_agg(st, aspec.func, &aux, tmp)?;
                        for pos in gs..ge {
                            store_out(
                                out,
                                perm[(ps + pos) as usize] as u64 * nw + wi,
                                res.clone(),
                                retained,
                            )?;
                        }
                    }
                } else {
                    for pos in 0..m {
                        win_step_agg(
                            q,
                            t,
                            win,
                            perm[(ps + pos) as usize] as u64,
                            aspec,
                            &mut st,
                            &mut aux,
                            retained,
                            &mut aux_ret,
                            tmp,
                        )?;
                    }
                    let res = win_finish_agg(st, aspec.func, &aux, tmp)?;
                    if aux_ret > 0 {
                        drop(aux);
                        *retained -= aux_ret;
                        aux_ret = 0;
                    }
                    for pos in 0..m {
                        store_out(
                            out,
                            perm[(ps + pos) as usize] as u64 * nw + wi,
                            res.clone(),
                            retained,
                        )?;
                    }
                }
                *retained -= aux_ret;
                return Ok(());
            }
            let use_range_off = matches!(frame.unit, WinFrameUnit::Range)
                && grp_starts.len() > 1
                && no == 1
                && (matches!(
                    frame.start.kind,
                    WinBoundKind::Preceding | WinBoundKind::Following
                ) || matches!(
                    frame.end.kind,
                    WinBoundKind::Preceding | WinBoundKind::Following
                ));
            let desc0 = if no == 1 { ord_keys[0].desc } else { false };
            let nulls0 = if no == 1 {
                ord_keys[0].nulls
            } else {
                NullPlacement::Native
            };
            let coll0 = if no == 1 {
                ocolls[0]
            } else {
                Collation::Binary
            };
            let mut sg: u64 = 0;
            let mut eg: u64 = 0;
            let mut last_cg = u64::MAX;
            let mut aux = AggAux {
                hash_key,
                texts: Vec::new(),
                seen: Vec::new(),
                bests: Vec::new(),
                scratch: Bytes::new(),
            };
            let mut aux_ret: u64 = 0;
            // Explicit EXCLUDE NO OTHERS disables SQLite's sumInverse path (recomputes each frame).
            let can_slide = !aspec.distinct
                && (matches!(frame.exclude, WinExclude::Omitted)
                    || (matches!(frame.exclude, WinExclude::NoOthers)
                        && !matches!(aspec.func, Aggregate::Sum)))
                && matches!(
                    aspec.func,
                    Aggregate::Count | Aggregate::Sum | Aggregate::Total | Aggregate::Avg
                )
                && m >= 2;
            let need_val = can_slide && !matches!(aspec.func, Aggregate::Count);
            let mut slide_kind: Vec<u8> = Vec::new();
            let mut slide_val: Vec<i64> = Vec::new();
            let mut slide_ret: u64 = 0;
            let mut fast_ok = false;
            if can_slide {
                let fits_mul = if need_val {
                    m <= MAX_RETAINED / 9
                } else {
                    m <= MAX_RETAINED
                };
                if fits_mul {
                    let slide_need: u64 = if need_val { m + m * 8 } else { m };
                    if *retained <= MAX_RETAINED && slide_need <= MAX_RETAINED - *retained {
                        charge_tracked(retained, &mut slide_ret, slide_need)?;
                        slide_kind = vec![0; m as usize];
                        if need_val {
                            slide_val = vec![0; m as usize];
                        }
                        fast_ok = true;
                    }
                }
            }
            let mut cur_lo: u64 = 0;
            let mut cur_hi: u64 = 0;
            let mut cnt: u64 = 0;
            let mut sum_i: i64 = 0;
            // Match SQLite's sticky SumCtx.approx per partition (only when EXCLUDE is omitted;
            // explicit EXCLUDE NO OTHERS recomputes each frame in SQLite 3.54.0).
            let track_sticky_real = !aspec.distinct
                && matches!(frame.exclude, WinExclude::Omitted)
                && matches!(aspec.func, Aggregate::Sum);
            let mut sticky_real = false;
            let mut swept_hi: u64 = 0;
            let reuse_peer = matches!(frame.unit, WinFrameUnit::Range | WinFrameUnit::Groups)
                && matches!(frame.exclude, WinExclude::Omitted | WinExclude::NoOthers)
                && grp_starts.len() > 1;
            let mut prev_res_g = u64::MAX;
            let mut prev_res = OwnedVal::Null;
            let mut prev_res_ret: u64 = 0;
            let mono_prefix = matches!(frame.start.kind, WinBoundKind::UnboundedPreceding)
                && matches!(frame.exclude, WinExclude::Omitted | WinExclude::NoOthers);
            let mut pf_hi: u64 = 0;
            let mut pf_last_hi = u64::MAX;
            let mut pf_last_res = OwnedVal::Null;
            let mut pf_st = AggState {
                count: 0,
                isum: 0,
                sum: 0.0,
                correction: 0.0,
                text_id: 0,
                seen_id: 0,
                best_id: 0,
                best_tag: 0,
                real: false,
                overflow: false,
            };
            let ng: u64 = if grp_starts.len() > 1 {
                grp_starts.len() as u64 - 1
            } else {
                1
            };
            let gs_v = grp_starts;
            for pos in 0..m {
                let g: u64 = if !row_grp.is_empty() {
                    row_grp[pos as usize] as u64
                } else {
                    0
                };
                let peer_lo: u64 = if gs_v.len() > 1 {
                    gs_v[g as usize] as u64
                } else {
                    0
                };
                let peer_hi: u64 = if gs_v.len() > 1 {
                    gs_v[(g + 1) as usize] as u64
                } else {
                    m
                };
                if reuse_peer && g == prev_res_g {
                    let out_idx: u64 = perm[(ps + pos) as usize] as u64 * nw + wi;
                    if pos + 1 < peer_hi {
                        store_out(out, out_idx, prev_res.clone(), retained)?;
                    } else {
                        let moved = std::mem::replace(&mut prev_res, OwnedVal::Null);
                        *retained -= prev_res_ret;
                        prev_res_ret = 0;
                        prev_res_g = u64::MAX;
                        store_out(out, out_idx, moved, retained)?;
                    }
                    continue;
                }
                let (lo, hi) = if use_range_off {
                    if g != last_cg {
                        range_advance_groups(
                            frame, start_off, end_off, g, ng, gs_v, okeys, ps, perm, desc0, nulls0,
                            coll0, &mut sg, &mut eg,
                        );
                        last_cg = g;
                    }
                    if sg < eg {
                        (gs_v[sg as usize] as u64, gs_v[eg as usize] as u64)
                    } else {
                        (0, 0)
                    }
                } else {
                    frame_bounds_non_range_off(
                        frame, start_off, end_off, m, pos, g, ng, peer_lo, peer_hi, gs_v,
                    )
                };
                if track_sticky_real && !sticky_real && lo < hi {
                    while swept_hi < lo {
                        if row_triggers_sticky_real(
                            q,
                            t,
                            win,
                            perm[(ps + swept_hi) as usize] as u64,
                            aspec,
                            tmp,
                        )? {
                            sticky_real = true;
                            break;
                        }
                        swept_hi += 1;
                    }
                    if sticky_real && fast_ok {
                        fast_ok = false;
                        slide_kind = Vec::new();
                        slide_val = Vec::new();
                        *retained -= slide_ret;
                        slide_ret = 0;
                    }
                    if hi > swept_hi {
                        swept_hi = hi;
                    }
                }
                let mut res = OwnedVal::Null;
                if fast_ok {
                    if lo >= hi {
                        let v = scalar_group_result(
                            AggState {
                                count: 0,
                                isum: 0,
                                sum: 0.0,
                                correction: 0.0,
                                text_id: 0,
                                seen_id: 0,
                                best_id: 0,
                                best_tag: 0,
                                real: false,
                                overflow: false,
                            },
                            aspec.func,
                        )?;
                        res = owned_of(
                            v,
                            Buf {
                                row: b"",
                                lits: b"",
                                agg: b"",
                            },
                        );
                    } else {
                        if lo >= cur_hi {
                            cur_lo = lo;
                            cur_hi = lo;
                            cnt = 0;
                            sum_i = 0;
                        } else if lo < cur_lo || hi < cur_hi {
                            fast_ok = false;
                        } else {
                            while cur_lo < lo {
                                if slide_kind[cur_lo as usize] == 2 {
                                    cnt -= 1;
                                    if need_val {
                                        if let Some(next) = sub_i(sum_i, slide_val[cur_lo as usize])
                                        {
                                            sum_i = next;
                                        } else {
                                            fast_ok = false;
                                            break;
                                        }
                                    }
                                }
                                cur_lo += 1;
                            }
                        }
                        while fast_ok && cur_hi < hi {
                            if slide_kind[cur_hi as usize] == 0
                                && !slide_load_row(
                                    q,
                                    t,
                                    win,
                                    perm[(ps + cur_hi) as usize] as u64,
                                    aspec,
                                    cur_hi,
                                    &mut slide_kind,
                                    &mut slide_val,
                                    tmp,
                                )?
                            {
                                fast_ok = false;
                                break;
                            }
                            if slide_kind[cur_hi as usize] == 2 {
                                cnt += 1;
                                if need_val {
                                    if let Some(next) = add_i(sum_i, slide_val[cur_hi as usize]) {
                                        sum_i = next;
                                    } else {
                                        fast_ok = false;
                                        break;
                                    }
                                }
                            }
                            cur_hi += 1;
                        }
                        if fast_ok {
                            let v = scalar_group_result(
                                AggState {
                                    count: cnt,
                                    isum: sum_i,
                                    sum: 0.0,
                                    correction: 0.0,
                                    text_id: 0,
                                    seen_id: 0,
                                    best_id: 0,
                                    best_tag: 0,
                                    real: false,
                                    overflow: false,
                                },
                                aspec.func,
                            )?;
                            res = owned_of(
                                v,
                                Buf {
                                    row: b"",
                                    lits: b"",
                                    agg: b"",
                                },
                            );
                        } else {
                            slide_kind = Vec::new();
                            slide_val = Vec::new();
                            *retained -= slide_ret;
                            slide_ret = 0;
                        }
                    }
                }
                if !fast_ok {
                    if mono_prefix && lo == 0 && hi >= pf_hi {
                        if sticky_real {
                            pf_st.real = true;
                        }
                        while pf_hi < hi {
                            win_step_agg(
                                q,
                                t,
                                win,
                                perm[(ps + pf_hi) as usize] as u64,
                                aspec,
                                &mut pf_st,
                                &mut aux,
                                retained,
                                &mut aux_ret,
                                tmp,
                            )?;
                            pf_hi += 1;
                        }
                        if hi == pf_last_hi {
                            res = pf_last_res.clone();
                        } else {
                            pf_last_res = OwnedVal::Null;
                            let v = win_finish_agg(pf_st, aspec.func, &aux, tmp)?;
                            if !matches!(v, OwnedVal::Text(_) | OwnedVal::Blob(_)) {
                                pf_last_res = v.clone();
                                pf_last_hi = hi;
                            } else {
                                pf_last_hi = u64::MAX;
                            }
                            res = v;
                        }
                        if track_sticky_real && pf_st.real {
                            sticky_real = true;
                        }
                    } else {
                        pf_st = AggState {
                            count: 0,
                            isum: 0,
                            sum: 0.0,
                            correction: 0.0,
                            text_id: 0,
                            seen_id: 0,
                            best_id: 0,
                            best_tag: 0,
                            real: false,
                            overflow: false,
                        };
                        pf_hi = 0;
                        pf_last_hi = u64::MAX;
                        pf_last_res = OwnedVal::Null;
                        let mut st = AggState {
                            count: 0,
                            isum: 0,
                            sum: 0.0,
                            correction: 0.0,
                            text_id: 0,
                            seen_id: 0,
                            best_id: 0,
                            best_tag: 0,
                            real: false,
                            overflow: false,
                        };
                        if sticky_real {
                            st.real = true;
                        }
                        if aux_ret > 0 {
                            aux = AggAux {
                                hash_key,
                                texts: Vec::new(),
                                seen: Vec::new(),
                                bests: Vec::new(),
                                scratch: Bytes::new(),
                            };
                            *retained -= aux_ret;
                            aux_ret = 0;
                        } else {
                            aux.texts.clear();
                            aux.bests.clear();
                        }
                        for j in lo..hi {
                            if !frame_excluded(frame.exclude, pos, peer_lo, peer_hi, j) {
                                win_step_agg(
                                    q,
                                    t,
                                    win,
                                    perm[(ps + j) as usize] as u64,
                                    aspec,
                                    &mut st,
                                    &mut aux,
                                    retained,
                                    &mut aux_ret,
                                    tmp,
                                )?;
                            }
                        }
                        res = win_finish_agg(st, aspec.func, &aux, tmp)?;
                        if track_sticky_real && st.real {
                            sticky_real = true;
                        }
                        if aux_ret > 0 {
                            aux = AggAux {
                                hash_key,
                                texts: Vec::new(),
                                seen: Vec::new(),
                                bests: Vec::new(),
                                scratch: Bytes::new(),
                            };
                            *retained -= aux_ret;
                            aux_ret = 0;
                        }
                    }
                }
                if reuse_peer && pos + 1 < peer_hi {
                    let pr_bytes = owned_data_len(&res);
                    if pr_bytes > 0 {
                        charge_tracked(retained, &mut prev_res_ret, pr_bytes)?;
                    }
                    prev_res = res.clone();
                    prev_res_g = g;
                }
                store_out(
                    out,
                    perm[(ps + pos) as usize] as u64 * nw + wi,
                    res,
                    retained,
                )?;
            }
            *retained -= aux_ret + slide_ret + prev_res_ret;
            Ok(())
        }
        WinFunc::FirstValue | WinFunc::LastValue | WinFunc::NthValue => {
            let Some(ae) = w.arg0 else {
                return Err(Error::Corrupt);
            };
            let use_range_off = matches!(frame.unit, WinFrameUnit::Range)
                && grp_starts.len() > 1
                && no == 1
                && (matches!(
                    frame.start.kind,
                    WinBoundKind::Preceding | WinBoundKind::Following
                ) || matches!(
                    frame.end.kind,
                    WinBoundKind::Preceding | WinBoundKind::Following
                ));
            let desc0 = if no == 1 { ord_keys[0].desc } else { false };
            let nulls0 = if no == 1 {
                ord_keys[0].nulls
            } else {
                NullPlacement::Native
            };
            let coll0 = if no == 1 {
                ocolls[0]
            } else {
                Collation::Binary
            };
            let mut sg: u64 = 0;
            let mut eg: u64 = 0;
            let mut last_cg = u64::MAX;
            let ng: u64 = if grp_starts.len() > 1 {
                grp_starts.len() as u64 - 1
            } else {
                1
            };
            let gs_v = grp_starts;
            for pos in 0..m {
                let g: u64 = if !row_grp.is_empty() {
                    row_grp[pos as usize] as u64
                } else {
                    0
                };
                let peer_lo: u64 = if gs_v.len() > 1 {
                    gs_v[g as usize] as u64
                } else {
                    0
                };
                let peer_hi: u64 = if gs_v.len() > 1 {
                    gs_v[(g + 1) as usize] as u64
                } else {
                    m
                };
                let (lo, hi) = if use_range_off {
                    if g != last_cg {
                        range_advance_groups(
                            frame, start_off, end_off, g, ng, gs_v, okeys, ps, perm, desc0, nulls0,
                            coll0, &mut sg, &mut eg,
                        );
                        last_cg = g;
                    }
                    if sg < eg {
                        (gs_v[sg as usize] as u64, gs_v[eg as usize] as u64)
                    } else {
                        (0, 0)
                    }
                } else {
                    frame_bounds_non_range_off(
                        frame, start_off, end_off, m, pos, g, ng, peer_lo, peer_hi, gs_v,
                    )
                };
                let picked = match w.func {
                    WinFunc::FirstValue => {
                        first_non_excluded(lo, hi, frame.exclude, pos, peer_lo, peer_hi)
                    }
                    WinFunc::LastValue => {
                        last_non_excluded(lo, hi, frame.exclude, pos, peer_lo, peer_hi)
                    }
                    WinFunc::NthValue => {
                        let Some(ne) = w.arg1 else {
                            return Err(Error::Corrupt);
                        };
                        tmp.clear();
                        let row = win_row_view(q, t, win, perm[(ps + pos) as usize] as u64);
                        let nv = eval_leaf(q, &row, ne, tmp)?;
                        let want: i64 = parse_win_pos_int(nv, row.buf(q, tmp), at)?;
                        nth_non_excluded(
                            lo,
                            hi,
                            frame.exclude,
                            pos,
                            peer_lo,
                            peer_hi,
                            (want - 1) as u64,
                        )
                    }
                    _ => None,
                };
                let res = if let Some(pj) = picked {
                    eval_owned_at(q, t, win, perm[(ps + pj) as usize] as u64, ae, tmp)?
                } else {
                    OwnedVal::Null
                };
                store_out(
                    out,
                    perm[(ps + pos) as usize] as u64 * nw + wi,
                    res,
                    retained,
                )?;
            }
            Ok(())
        }
    }
}

/// Stably sort `perm` by ascending `exprs` (used to feed `GROUP BY` groups into the window
/// pipeline in SQLite's grouped order without locking the final output order to `GROUP BY`).
pub fn sort_perm_by_exprs(
    q: &Query,
    t: TableRef<'_>,
    win: &WinBuf,
    exprs: &[ExprId],
    perm: &mut Vec<u32>,
    retained: &mut u64,
    tmp: &mut Bytes,
) -> Result<(), Error> {
    let n = perm.len() as u64;
    let ne = exprs.len() as u64;
    if n < 2 || ne == 0 {
        return Ok(());
    }
    if n > MAX_RETAINED / 32 || ne > MAX_RETAINED / (n * 32) {
        return Err(Error::ResourceLimit);
    }
    let mut key_ret: u64 = 0;
    charge_tracked(retained, &mut key_ret, n * ne * 32)?;
    let mut colls = Vec::with_capacity(ne as usize);
    for k in 0..ne {
        colls.push(expr_coll(q, exprs[k as usize]));
    }
    let mut keys = Vec::with_capacity((n * ne) as usize);
    for ri in 0..n {
        for k in 0..ne {
            let ov = eval_owned_at(q, t, win, ri, exprs[k as usize], tmp)?;
            charge_tracked(retained, &mut key_ret, owned_data_len(&ov))?;
            keys.push(ov);
        }
    }
    let kv = &keys;
    let cv = &colls;
    perm.sort_by(|&a, &b| {
        let ia = a as u64;
        let ib = b as u64;
        for k in 0..ne {
            let c = compare_owned_term(
                NullPlacement::First,
                false,
                cv[k as usize],
                &kv[(ia * ne + k) as usize],
                &kv[(ib * ne + k) as usize],
            );
            if !matches!(c, Ordering::Equal) {
                return c;
            }
        }
        ia.cmp(&ib)
    });
    *retained -= key_ret;
    Ok(())
}

/// Reusable partition/order key buffers shared across consecutive matching windows.
#[derive(Debug)]
pub struct WinSortCache {
    pub valid: bool,
    pub prev_wi: u64,
    pub pcolls: Vec<Collation>,
    pub ocolls: Vec<Collation>,
    pub pkeys: Vec<OwnedVal>,
    pub okeys: Vec<OwnedVal>,
    pub key_ret: u64,
}

pub fn win_sort_cache_clear(sc: &mut WinSortCache, retained: &mut u64) {
    if sc.key_ret > 0 {
        *retained -= sc.key_ret;
        sc.key_ret = 0;
    }
    sc.valid = false;
    sc.prev_wi = 0;
    sc.pcolls = Vec::new();
    sc.ocolls = Vec::new();
    sc.pkeys = Vec::new();
    sc.okeys = Vec::new();
}

pub fn win_lit_same(lits: &[u8], a: Val, b: Val) -> bool {
    let buf = Buf {
        row: b"",
        lits,
        agg: b"",
    };
    match a {
        Val::Null => matches!(b, Val::Null),
        Val::Int(x) => match b {
            Val::Int(y) => x == y,
            _ => false,
        },
        Val::Real(x) => match b {
            Val::Real(y) => x.to_bits() == y.to_bits(),
            _ => false,
        },
        Val::LitText { .. } => match b {
            Val::LitText { .. } => bytes_eq(val_bytes(a, buf), val_bytes(b, buf)),
            _ => false,
        },
        Val::LitBlob { .. } => match b {
            Val::LitBlob { .. } => bytes_eq(val_bytes(a, buf), val_bytes(b, buf)),
            _ => false,
        },
        _ => false,
    }
}

pub fn win_expr_same_pure(q: &Query, a: ExprId, b: ExprId) -> bool {
    if a.raw as u64 >= q.exprs.len() as u64 || b.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    if expr_coll(q, a) != expr_coll(q, b) {
        return false;
    }
    let na = q.exprs[a.raw as usize];
    let nb = q.exprs[b.raw as usize];
    let bad_hint: u8 = EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN | EXPR_HINT_EMPTY_IN_SUB;
    if na.from_outer
        || nb.from_outer
        || (na.hint & bad_hint) != 0
        || (nb.hint & bad_hint) != 0
        || find_sub_by_target(q, a).is_some()
        || find_sub_by_target(q, b).is_some()
    {
        return false;
    }
    match na.kind {
        ExprKind::Col(ca) => match nb.kind {
            ExprKind::Col(cb) => ca == cb,
            _ => false,
        },
        ExprKind::Rowid => matches!(nb.kind, ExprKind::Rowid),
        ExprKind::Truth(ta) => match nb.kind {
            ExprKind::Truth(tb) => ta == tb,
            _ => false,
        },
        ExprKind::Lit(va) => match nb.kind {
            ExprKind::Lit(vb) => win_lit_same(&q.lits, va, vb),
            _ => false,
        },
        _ => false,
    }
}

pub fn win_spec_same_order(q: &Query, wi_a: u64, wi_b: u64) -> bool {
    let sa = &q.windows[wi_a as usize].spec;
    let sb = &q.windows[wi_b as usize].spec;
    let np = sa.part_count as u64;
    let no = sa.ord_count as u64;
    if np != sb.part_count as u64 || no != sb.ord_count as u64 {
        return false;
    }
    let pa = sa.part_first as u64;
    let pb = sb.part_first as u64;
    for k in 0..np {
        if !win_expr_same_pure(
            q,
            q.win_parts[(pa + k) as usize],
            q.win_parts[(pb + k) as usize],
        ) {
            return false;
        }
    }
    let oa = sa.ord_first as u64;
    let ob = sb.ord_first as u64;
    for k in 0..no {
        let ka = q.win_orders[(oa + k) as usize];
        let kb = q.win_orders[(ob + k) as usize];
        if ka.desc != kb.desc || ka.nulls != kb.nulls || !win_expr_same_pure(q, ka.expr, kb.expr) {
            return false;
        }
    }
    true
}

/// Order-preserving sort entry for up to three non-null integer partition and
/// order keys. `position` is the row's prior index in `perm`, so every entry is
/// distinct and `sort_unstable` preserves the prior order of tied rows in `perm` without a
/// capturing comparator closure or a `prev_pos` lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct IntKey {
    pub first: u64,
    pub second: u64,
    pub third: u64,
    pub position: u32,
    pub row: u32,
}

pub const WINDOW_INT_SORT_KEY_LIMIT: u64 = 3;

/// Sorts `perm` stably when every partition and order key is `.Int` and
/// `part_count + order_slice.len() <= WINDOW_INT_SORT_KEY_LIMIT`. Returns
/// `false` without modifying `perm` or allocating when any key is not `.Int`,
/// or when the scratch buffer would exceed `MAX_RETAINED` (so callers fall
/// back to the smaller `prev_pos` sort without tightening `ResourceLimit`).
#[inline(never)]
pub fn sort_window_int_keys(
    perm: &mut Vec<u32>,
    part_keys: &[OwnedVal],
    part_count: u64,
    order_keys: &[OwnedVal],
    order_slice: &[OrderKey],
    retained: &mut u64,
) -> bool {
    let order_count = order_slice.len() as u64;
    if part_count > WINDOW_INT_SORT_KEY_LIMIT
        || order_count > WINDOW_INT_SORT_KEY_LIMIT - part_count
    {
        return false;
    }
    let count = perm.len() as u64;
    let key_bytes = std::mem::size_of::<IntKey>() as u64;
    if count > MAX_RETAINED / key_bytes {
        return false;
    }
    let scratch_bytes = count * key_bytes;
    if charge(retained, scratch_bytes).is_err() {
        return false;
    }
    let result = (|| {
        for value in part_keys.iter() {
            if !matches!(value, OwnedVal::Int(_)) {
                return false;
            }
        }
        for value in order_keys.iter() {
            if !matches!(value, OwnedVal::Int(_)) {
                return false;
            }
        }
        let mut entries = Vec::with_capacity(count as usize);
        for position in 0..count {
            let row = perm[position as usize];
            let row_index = row as u64;
            let mut packed: [u64; 3] = [0, 0, 0];
            for k in 0..part_count {
                let OwnedVal::Int(value) = &part_keys[(row_index * part_count + k) as usize] else {
                    return false;
                };
                packed[k as usize] = encode_int_sort_key(*value, false);
            }
            for k in 0..order_count {
                let OwnedVal::Int(value) = &order_keys[(row_index * order_count + k) as usize]
                else {
                    return false;
                };
                packed[(part_count + k) as usize] =
                    encode_int_sort_key(*value, order_slice[k as usize].desc);
            }
            entries.push(IntKey {
                first: packed[0],
                second: packed[1],
                third: packed[2],
                position: position as u32,
                row,
            });
        }
        entries.sort_unstable();
        for position in 0..count {
            perm[position as usize] = entries[position as usize].row;
        }
        true
    })();
    *retained -= scratch_bytes;
    result
}

pub fn eval_one_window(
    q: &Query,
    t: TableRef<'_>,
    win: &WinBuf,
    wi: u64,
    nw: u64,
    keep_for_next: bool,
    perm: &mut Vec<u32>,
    sc: &mut WinSortCache,
    out: &mut Vec<OwnedVal>,
    retained: &mut u64,
    tmp: &mut Bytes,
) -> Result<(), Error> {
    let n = win.rows.len() as u64;
    let w = &q.windows[wi as usize];
    let spec = &w.spec;
    let np = spec.part_count as u64;
    let no = spec.ord_count as u64;
    let at = w.at as u64;
    let frame = match spec.frame {
        Some(f) => f,
        None => WinFrame {
            unit: WinFrameUnit::Range,
            start: WinBound {
                kind: WinBoundKind::UnboundedPreceding,
                expr: None,
            },
            end: WinBound {
                kind: if no > 0 {
                    WinBoundKind::CurrentRow
                } else {
                    WinBoundKind::UnboundedFollowing
                },
                expr: None,
            },
            exclude: WinExclude::Omitted,
        },
    };
    let whole_part = matches!(frame.start.kind, WinBoundKind::UnboundedPreceding)
        && matches!(frame.end.kind, WinBoundKind::UnboundedFollowing)
        && matches!(frame.exclude, WinExclude::Omitted | WinExclude::NoOthers);
    let running_prefix = !whole_part
        && matches!(frame.start.kind, WinBoundKind::UnboundedPreceding)
        && matches!(frame.end.kind, WinBoundKind::CurrentRow)
        && matches!(frame.exclude, WinExclude::Omitted | WinExclude::NoOthers);
    probe_window_args(q, t, win, w, perm, whole_part, running_prefix, tmp)?;
    let uses_frame = matches!(
        w.func,
        WinFunc::Agg | WinFunc::FirstValue | WinFunc::LastValue | WinFunc::NthValue
    );
    let start_off = if uses_frame {
        eval_frame_offset(q, t, frame.unit, frame.start, at, tmp)?
    } else {
        RangeOff::None
    };
    let end_off = if uses_frame {
        eval_frame_offset(q, t, frame.unit, frame.end, at, tmp)?
    } else {
        RangeOff::None
    };
    let mut row_grp: Vec<u32> = Vec::new();
    let mut grp_starts: Vec<u32> = Vec::new();
    let mut peer_ret: u64 = 0;
    if np == 0 && no == 0 {
        win_sort_cache_clear(sc, retained);
        eval_partition(
            q,
            t,
            win,
            w,
            wi,
            nw,
            frame,
            whole_part,
            running_prefix,
            start_off,
            end_off,
            perm,
            0,
            n,
            &[],
            0,
            &[],
            &[],
            &mut row_grp,
            &mut grp_starts,
            &mut peer_ret,
            out,
            retained,
            tmp,
        )?;
        *retained -= peer_ret;
        return Ok(());
    }
    let reused = sc.valid && win_spec_same_order(q, sc.prev_wi, wi);
    if !reused {
        win_sort_cache_clear(sc, retained);
        sc.pcolls = Vec::with_capacity(np as usize);
        for k in 0..np {
            sc.pcolls.push(expr_coll(
                q,
                q.win_parts[(spec.part_first as u64 + k) as usize],
            ));
        }
        sc.ocolls = Vec::with_capacity(no as usize);
        for k in 0..no {
            sc.ocolls.push(expr_coll(
                q,
                q.win_orders[(spec.ord_first as u64 + k) as usize].expr,
            ));
        }
        if np > 0 {
            if n > MAX_RETAINED / 32 || np > MAX_RETAINED / (n * 32) {
                return Err(Error::ResourceLimit);
            }
            charge_tracked(retained, &mut sc.key_ret, n * np * 32)?;
            sc.pkeys.reserve((n * np) as usize);
            for ri in 0..n {
                for k in 0..np {
                    let ov = eval_owned_at(
                        q,
                        t,
                        win,
                        ri,
                        q.win_parts[(spec.part_first as u64 + k) as usize],
                        tmp,
                    )?;
                    let nk = owned_data_len(&ov);
                    if nk > 0 {
                        charge_tracked(retained, &mut sc.key_ret, nk)?;
                    }
                    sc.pkeys.push(ov);
                }
            }
        }
        if no > 0 {
            if n > MAX_RETAINED / 32 || no > MAX_RETAINED / (n * 32) {
                return Err(Error::ResourceLimit);
            }
            charge_tracked(retained, &mut sc.key_ret, n * no * 32)?;
            sc.okeys.reserve((n * no) as usize);
            if no == 1 {
                let oe = q.win_orders[spec.ord_first as u64 as usize].expr;
                for ri in 0..n {
                    let ov = eval_owned_at(q, t, win, ri, oe, tmp)?;
                    let nk = owned_data_len(&ov);
                    if nk > 0 {
                        charge_tracked(retained, &mut sc.key_ret, nk)?;
                    }
                    sc.okeys.push(ov);
                }
            } else {
                for ri in 0..n {
                    for k in 0..no {
                        let ov = eval_owned_at(
                            q,
                            t,
                            win,
                            ri,
                            q.win_orders[(spec.ord_first as u64 + k) as usize].expr,
                            tmp,
                        )?;
                        let nk = owned_data_len(&ov);
                        if nk > 0 {
                            charge_tracked(retained, &mut sc.key_ret, nk)?;
                        }
                        sc.okeys.push(ov);
                    }
                }
            }
        }
        if n > 1 {
            let ord_slice = &(&q.win_orders)
                [spec.ord_first as u64 as usize..(spec.ord_first as u64 + no) as usize];
            let pk_v = &sc.pkeys;
            let ok_v = &sc.okeys;
            let pc_v = &sc.pcolls;
            let oc_v = &sc.ocolls;
            // True when adjacent rows are already ordered; a stable sort is then a no-op.
            let mut already_sorted = true;
            let mut check_pos: u64 = 1;
            while check_pos < n && already_sorted {
                let ia = perm[(check_pos - 1) as usize] as u64;
                let ib = perm[check_pos as usize] as u64;
                let mut decided = false;
                let mut k: u64 = 0;
                while k < np && !decided {
                    let c = compare_owned_term(
                        NullPlacement::First,
                        false,
                        pc_v[k as usize],
                        &pk_v[(ia * np + k) as usize],
                        &pk_v[(ib * np + k) as usize],
                    );
                    if !matches!(c, Ordering::Equal) {
                        if matches!(c, Ordering::Greater) {
                            already_sorted = false;
                        }
                        decided = true;
                    }
                    k += 1;
                }
                k = 0;
                while k < no && !decided {
                    let ok = ord_slice[k as usize];
                    let xv = &ok_v[(ia * no + k) as usize];
                    let yv = &ok_v[(ib * no + k) as usize];
                    let c = if let OwnedVal::Int(xi) = xv
                        && let OwnedVal::Int(yi) = yv
                    {
                        if ok.desc {
                            (*yi).cmp(xi)
                        } else {
                            (*xi).cmp(yi)
                        }
                    } else {
                        compare_owned_term(ok.nulls, ok.desc, oc_v[k as usize], xv, yv)
                    };
                    if !matches!(c, Ordering::Equal) {
                        if matches!(c, Ordering::Greater) {
                            already_sorted = false;
                        }
                        decided = true;
                    }
                    k += 1;
                }
                check_pos += 1;
            }
            if !already_sorted && !sort_window_int_keys(perm, pk_v, np, ok_v, ord_slice, retained) {
                charge(retained, n * 4)?;
                let mut prev_pos = vec![0; n as usize];
                for pos in 0..n {
                    prev_pos[perm[pos as usize] as u64 as usize] = pos as u32;
                }
                let pp_v = &prev_pos;
                perm.sort_by(|&a, &b| {
                    let ia = a as u64;
                    let ib = b as u64;
                    for k in 0..np {
                        let c = compare_owned_term(
                            NullPlacement::First,
                            false,
                            pc_v[k as usize],
                            &pk_v[(ia * np + k) as usize],
                            &pk_v[(ib * np + k) as usize],
                        );
                        if !matches!(c, Ordering::Equal) {
                            return c;
                        }
                    }
                    for k in 0..no {
                        let ok = ord_slice[k as usize];
                        let c = compare_owned_term(
                            ok.nulls,
                            ok.desc,
                            oc_v[k as usize],
                            &ok_v[(ia * no + k) as usize],
                            &ok_v[(ib * no + k) as usize],
                        );
                        if !matches!(c, Ordering::Equal) {
                            return c;
                        }
                    }
                    pp_v[ia as usize].cmp(&pp_v[ib as usize])
                });
                *retained -= n * 4;
            }
        }
    }
    {
        let ord_slice =
            &(&q.win_orders)[spec.ord_first as u64 as usize..(spec.ord_first as u64 + no) as usize];
        let pk_v = &sc.pkeys;
        let ok_v = &sc.okeys;
        let pc_v = &sc.pcolls;
        let oc_v = &sc.ocolls;
        if np == 0 {
            eval_partition(
                q,
                t,
                win,
                w,
                wi,
                nw,
                frame,
                whole_part,
                running_prefix,
                start_off,
                end_off,
                perm,
                0,
                n,
                ok_v,
                no,
                ord_slice,
                oc_v,
                &mut row_grp,
                &mut grp_starts,
                &mut peer_ret,
                out,
                retained,
                tmp,
            )?;
        } else {
            let mut ps: u64 = 0;
            while ps < n {
                let mut pe: u64 = ps + 1;
                let base_a: u64 = perm[ps as usize] as u64 * np;
                while pe < n {
                    let base_b: u64 = perm[pe as usize] as u64 * np;
                    let same = 'find_2: {
                        for k in 0..np {
                            if !matches!(
                                compare_owned_term(
                                    NullPlacement::First,
                                    false,
                                    pc_v[k as usize],
                                    &pk_v[(base_a + k) as usize],
                                    &pk_v[(base_b + k) as usize]
                                ),
                                Ordering::Equal
                            ) {
                                break 'find_2 false;
                            }
                        }
                        true
                    };
                    if !same {
                        break;
                    }
                    pe += 1;
                }
                eval_partition(
                    q,
                    t,
                    win,
                    w,
                    wi,
                    nw,
                    frame,
                    whole_part,
                    running_prefix,
                    start_off,
                    end_off,
                    perm,
                    ps,
                    pe,
                    ok_v,
                    no,
                    ord_slice,
                    oc_v,
                    &mut row_grp,
                    &mut grp_starts,
                    &mut peer_ret,
                    out,
                    retained,
                    tmp,
                )?;
                ps = pe;
            }
        }
    }
    *retained -= peer_ret;
    if keep_for_next {
        sc.valid = true;
        sc.prev_wi = wi;
        Ok(())
    } else {
        win_sort_cache_clear(sc, retained);
        Ok(())
    }
}

/// Evaluate every window function over the staged rows in SQLite's right-to-left pipeline
/// order, then emit each row with its computed `wins` slice into `project` (which runs
/// `DISTINCT` and outer `ORDER BY` heap pruning). Every live allocation shares
/// `results.retained` against `MAX_RETAINED`.
pub fn finish_windows(
    q: &Query,
    t: TableRef<'_>,
    tmp: &mut Bytes,
    results: &mut Results,
) -> Result<(), Error> {
    let hash_key = results.win.hash_key;
    let win = std::mem::replace(
        &mut results.win,
        WinBuf {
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
    );
    let n = win.rows.len() as u64;
    let nw = q.windows.len() as u64;
    if n == 0 || nw == 0 {
        return Ok(());
    }
    if n > MAX_RETAINED / 32 || nw > MAX_RETAINED / (n * 32) {
        return Err(Error::ResourceLimit);
    }
    let mut retained = results.retained;
    let mut fixed_ret: u64 = 0;
    {
        let n = win.retained;
        charge_tracked(&mut retained, &mut fixed_ret, n)
    }?;
    charge_tracked(&mut retained, &mut fixed_ret, n * 4)?;
    charge_tracked(&mut retained, &mut fixed_ret, n * nw * 32)?;
    let mut out = vec![OwnedVal::Null; (n * nw) as usize];
    let mut perm = Vec::with_capacity(n as usize);
    for i in 0..n {
        perm.push(i as u32);
    }
    if !q.group_by.is_empty() && n > 1 {
        sort_perm_by_exprs(q, t, &win, &q.group_by, &mut perm, &mut retained, tmp)?;
    }
    let mut sc = WinSortCache {
        valid: false,
        prev_wi: 0,
        pcolls: Vec::new(),
        ocolls: Vec::new(),
        pkeys: Vec::new(),
        okeys: Vec::new(),
        key_ret: 0,
    };
    for step in 0..nw {
        let wi: u64 = nw - 1 - step;
        let keep_for_next = step + 1 < nw && win_spec_same_order(q, wi, wi - 1);
        eval_one_window(
            q,
            t,
            &win,
            wi,
            nw,
            keep_for_next,
            &mut perm,
            &mut sc,
            &mut out,
            &mut retained,
            tmp,
        )?;
    }
    results.retained = retained;
    let mut emit_start: u64 = 0;
    let mut emit_end = n;
    if q.order.is_empty() && !q.distinct && !q.defer_key_err {
        emit_start = q.offset.min(n);
        if let Some(lim) = q.limit {
            emit_end = emit_start + lim.min(n - emit_start);
        }
        results.skipped += emit_start;
        for pos in 0..emit_start {
            let base: u64 = perm[pos as usize] as u64 * nw;
            for wi in 0..nw {
                let ov = std::mem::replace(&mut out[(base + wi) as usize], OwnedVal::Null);
                results.retained -= owned_data_len(&ov);
            }
        }
        for pos in emit_end..n {
            let base: u64 = perm[pos as usize] as u64 * nw;
            for wi in 0..nw {
                let ov = std::mem::replace(&mut out[(base + wi) as usize], OwnedVal::Null);
                results.retained -= owned_data_len(&ov);
            }
        }
    }
    let mut wsyms = Vec::with_capacity(nw as usize);
    for pos in emit_start..emit_end {
        let ri = perm[pos as usize] as u64;
        tmp.clear();
        wsyms.clear();
        let base: u64 = ri * nw;
        for wi in 0..nw {
            let ov = std::mem::replace(&mut out[(base + wi) as usize], OwnedVal::Null);
            let nb = owned_data_len(&ov);
            let wv = match &ov {
                OwnedVal::Null => Val::Null,
                OwnedVal::Int(i) => Val::Int(*i),
                OwnedVal::Real(f) => Val::Real(*f),
                _ => lend_owned(&ov, BytesIn::Computed, tmp)?,
            };
            wsyms.push(wv);
            results.retained -= nb;
        }
        let mut row = win_row_view(q, t, &win, ri);
        row.wins = Some(&wsyms);
        project(q, &row, pos, tmp, results)?;
    }
    results.retained -= fixed_ret;
    if win.peak > results.peak {
        results.peak = win.peak;
    };
    Ok(())
}
