use crate::*;

// A direct local-record GROUP BY for 1..=8 bare columns (or one numeric column
// with a single arithmetic operation against a literal). The scan borrows each
// leaf page via `next_leaf`, decodes leading fields into `LocalFields`, folds
// AND-joined `CmpCol` predicates against the stored serials, looks up each
// group (using a 512-entry register cache for single numeric/rowid/arithmetic
// keys, or `buckets.key` + `group_for_key_grouped` directly for TEXT/BLOB/NULL
// and composite keys), and steps the existing aggregate states. Output is
// handed to `finish_groups`/`finish` unchanged, so grouping, samples, HAVING,
// ORDER BY, LIMIT and rendering keep one implementation.
//
// Every shape this cannot prove falls back to `emit_group` before one byte of output:
// compound/join sources, WITHOUT ROWID, more than 8 GROUP BY terms, expressions
// (including unary `.Call` such as `abs`/`length`), unknown collations, more than
// `LOCAL_FIELDS` needed columns, a virtual or missing (short-record) group/argument
// column, overflowed rows (the generic loader reads the chain even for filtered rows),
// MIN/MAX (their sample can change on a later row), and aggregate FILTER/separator.
/// Keep the most recent group id for each slot. The ordinary group index
/// owns every key: a collision costs a lookup, never a second table walk.
pub const GS_CACHE_BITS: u64 = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gk {
    pub tag: u8,
    pub bits: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum GsEntry {
    Empty,
    Hit(Gk, u64),
}

#[derive(Clone, Copy, Debug)]
pub struct GsArithmetic {
    pub op: u8,
    pub rhs: Val,
}

#[derive(Clone, Copy, Debug)]
pub enum GsStep {
    Count,
    Number,
    General,
}

#[derive(Clone, Copy, Debug)]
pub struct GsFieldArg {
    pub col: u32,
    pub slot: u8,
    pub is_rowid: bool,
    pub is_real_aff: bool,
    pub coll: Collation,
    pub step: GsStep,
}

#[derive(Clone, Copy, Debug)]
pub enum GsArgument {
    Star,
    Field(GsFieldArg),
}

#[derive(Clone, Copy, Debug)]
pub struct GsGroupCol {
    pub col: u32,
    pub slot: u8,
    pub is_rowid: bool,
    pub is_real_aff: bool,
    pub coll: Collation,
}

#[derive(Debug)]
pub struct GsPlan {
    pub filter: Option<ExprId>,
    pub groups: [GsGroupCol; 8],
    pub n_groups: u64,
    pub use_hits: bool,
    pub need: u64,
    pub arithmetic: Option<GsArithmetic>,
    pub arguments: Vec<GsArgument>,
}

/// Peel the alias wrappers binding puts around `GROUP BY 1` and `GROUP BY alias`.
pub fn gs_target(q: &Query, start: ExprId) -> ExprId {
    let mut at = start;
    let mut guard: u64 = 0;
    while guard < 64
        && let ExprKind::Alias(inner) = q.exprs[at.raw as usize].kind
    {
        at = inner;
        guard += 1;
    }
    at
}

/// A stored column or the rowid; `.None` for anything the direct decode cannot read.
pub fn gs_simple_col(q: &Query, t: TableRef<'_>, e: ExprId) -> Option<u32> {
    let kind = q.exprs[gs_target(q, e).raw as usize].kind;
    if matches!(kind, ExprKind::Rowid) {
        return Some(ROWID_COL);
    }
    let ExprKind::Col(ci) = kind else {
        return None;
    };
    if is_rowid_col(t, ci) {
        return Some(ci);
    }
    let idx = ci as u64;
    if idx >= t.cols.len() as u64 {
        return None;
    }
    if t.cols[idx as usize].slot < 0 {
        return None;
    }
    Some(ci)
}

/// A WHERE tree this scan can fold: comparisons against constants, joined by AND.
/// The original predicate is still evaluated value-for-value by `compare`.
pub fn gs_filter_ok(q: &Query, t: TableRef<'_>, e: ExprId, need: &mut u64) -> bool {
    let kind = q.exprs[e.raw as usize].kind;
    if let ExprKind::And(a, b) = kind {
        return gs_filter_ok(q, t, a, need) && gs_filter_ok(q, t, b, need);
    }
    if let ExprKind::CmpCol(x) = kind {
        // Leave rowid intervals to the range cursor.
        if is_rowid_col(t, x.col) {
            return false;
        }
        let idx = x.col as u64;
        if idx >= t.cols.len() as u64 {
            return false;
        }
        let slot_i = t.cols[idx as usize].slot;
        if slot_i < 0 || slot_i as u64 >= LOCAL_FIELDS {
            return false;
        }
        let want: u64 = slot_i as u64 + 1;
        if want > *need {
            *need = want;
        }
        return true;
    }
    false
}

pub fn gs_make_group_col(
    t: TableRef<'_>,
    ci: u32,
    coll: Collation,
    need: &mut u64,
) -> Option<GsGroupCol> {
    if is_rowid_col(t, ci) {
        return Some(GsGroupCol {
            col: ci,
            slot: 0,
            is_rowid: true,
            is_real_aff: false,
            coll,
        });
    }
    let idx = ci as u64;
    if idx >= t.cols.len() as u64 {
        return None;
    }
    let col = &t.cols[idx as usize];
    if col.slot < 0 || col.slot as u64 >= LOCAL_FIELDS {
        return None;
    }
    let slot_u = col.slot as u64;
    if slot_u + 1 > *need {
        *need = slot_u + 1;
    }
    Some(GsGroupCol {
        col: ci,
        slot: slot_u as u8,
        is_rowid: false,
        is_real_aff: matches!(col.affinity, Affinity::Real),
        coll,
    })
}

pub fn gs_plan(q: &Query, t: TableRef<'_>) -> Option<GsPlan> {
    let ng = q.group_by.len() as u64;
    if !q.has_agg || ng == 0 || ng > KEY_ONLY_MAX_COLS {
        return None;
    }
    if !q.arms.is_empty() || q.sources.len() != 1 || !q.value_rows.is_empty() {
        return None;
    }
    if t.root == 0 || t.without_rowid {
        return None;
    }
    let Some(base_need) = fast_scan_need(q) else {
        return None;
    };
    let mut need = base_need;
    let mut groups = [GsGroupCol {
        col: 0,
        slot: 0,
        is_rowid: false,
        is_real_aff: false,
        coll: Collation::Binary,
    }; 8];
    let mut op: Option<GsArithmetic> = None;
    let mut use_hits = false;
    if ng == 1 {
        let g0 = q.group_by[0];
        let coll = expr_coll(q, g0);
        if matches!(coll, Collation::Unknown) {
            return None;
        }
        let mut column = gs_target(q, g0);
        if let ExprKind::Bin(x) = q.exprs[column.raw as usize].kind {
            if q.filter.is_some() {
                return None;
            }
            if x.op < OP_ADD || x.op > OP_MOD {
                return None;
            }
            let ExprKind::Lit(rhs) = q.exprs[gs_target(q, x.rhs).raw as usize].kind else {
                return None;
            };
            if !(is_num(rhs) || matches!(rhs, Val::Null)) {
                return None;
            }
            column = x.lhs;
            op = Some(GsArithmetic { op: x.op, rhs });
        }
        let Some(ci) = gs_simple_col(q, t, column) else {
            return None;
        };
        let Some(gc) = gs_make_group_col(t, ci, coll, &mut need) else {
            return None;
        };
        groups[0] = gc;
        use_hits = op.is_some()
            || gc.is_rowid
            || ((ci as u64) < t.cols.len() as u64
                && matches!(
                    t.cols[ci as usize].affinity,
                    Affinity::Integer | Affinity::Real | Affinity::Numeric
                ));
    } else {
        for k in 0..ng {
            let gk = q.group_by[k as usize];
            let coll = expr_coll(q, gk);
            if matches!(coll, Collation::Unknown) {
                return None;
            }
            let Some(ci) = gs_simple_col(q, t, gk) else {
                return None;
            };
            let Some(gc) = gs_make_group_col(t, ci, coll, &mut need) else {
                return None;
            };
            groups[k as usize] = gc;
        }
    }
    let filter = match q.filter {
        Some(e) => {
            if !gs_filter_ok(q, t, e, &mut need) {
                return None;
            }
            Some(e)
        }
        None => None,
    };
    let mut arguments = Vec::with_capacity(q.agg_args.len());
    for &spec in q.agg_args.iter() {
        if spec.filter.is_some() || spec.separator.is_some() {
            return None;
        }
        if matches!(spec.func, Aggregate::Min | Aggregate::Max) {
            return None;
        }
        if let Some(e) = spec.arg {
            let Some(ci) = gs_simple_col(q, t, e) else {
                return None;
            };
            let step = if spec.distinct {
                GsStep::General
            } else {
                match spec.func {
                    Aggregate::Count => GsStep::Count,
                    Aggregate::Sum | Aggregate::Avg | Aggregate::Total => GsStep::Number,
                    _ => GsStep::General,
                }
            };
            let is_rid = is_rowid_col(t, ci);
            let mut slot_u8: u8 = 0;
            let mut is_real = false;
            if !is_rid {
                let col = &t.cols[ci as usize];
                if col.slot < 0 || col.slot as u64 >= LOCAL_FIELDS {
                    return None;
                }
                let su = col.slot as u64;
                if su + 1 > need {
                    need = su + 1;
                }
                slot_u8 = su as u8;
                is_real = matches!(col.affinity, Affinity::Real);
            }
            arguments.push(GsArgument::Field(GsFieldArg {
                col: ci,
                slot: slot_u8,
                is_rowid: is_rid,
                is_real_aff: is_real,
                coll: expr_coll(q, e),
                step,
            }));
        } else {
            if !matches!(spec.func, Aggregate::Count) || spec.distinct {
                return None;
            }
            arguments.push(GsArgument::Star);
        }
    }
    Some(GsPlan {
        filter,
        groups,
        n_groups: ng,
        use_hits,
        need,
        arithmetic: op,
        arguments,
    })
}

/// One column of the current record as `read_col` would return it.
#[inline]
pub fn gs_value_local(
    head: &[u8],
    rowid: i64,
    t: TableRef<'_>,
    ci: u32,
    f: &LocalFields,
) -> Result<Option<Val>, Error> {
    if is_rowid_col(t, ci) {
        return Ok(Some(Val::Int(rowid)));
    }
    let idx = ci as u64;
    if idx >= t.cols.len() as u64 {
        return Ok(None);
    }
    let col = &t.cols[idx as usize];
    if col.slot < 0 {
        return Ok(None);
    }
    let slot = col.slot as u64;
    if slot >= f.count {
        return Ok(None);
    }
    let v = val_from_serial(head, f.types[slot as usize], f.offs[slot as usize])?;
    Ok(Some(real_affinity(v, col.affinity)))
}

/// Exact numeric identities suffice for hits. On misses `push_key` unifies
/// INTEGERs with equal REALs, including both spellings of zero.
#[inline(always)]
pub fn gs_key(v: Val) -> Option<Gk> {
    match v {
        Val::Null => Some(Gk { tag: 0, bits: 0 }),
        Val::Int(i) => Some(Gk {
            tag: 1,
            bits: i as u64,
        }),
        Val::Real(f) => Some(Gk {
            tag: 2,
            bits: f.to_bits(),
        }),
        _ => None,
    }
}

#[inline]
pub fn gs_group(
    q: &Query,
    k: Gk,
    value: Val,
    buf: Buf<'_>,
    hits: &mut Vec<GsEntry>,
    buckets: &mut Buckets,
) -> Result<u64, Error> {
    let seed = k.bits ^ (k.bits >> 32) ^ k.tag as u64;
    let pos = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_shr(64u64.wrapping_sub(GS_CACHE_BITS) as u32);
    if let GsEntry::Hit(key, id) = hits[pos as usize]
        && key == k
    {
        return Ok(id);
    }
    let id: u64 = if let Val::Int(i) = value {
        let mut k9 = [0; 9];
        k9[0] = KEY_INT;
        store_u64_le(&mut k9, 1, i as u64 ^ 0x8000_0000_0000_0000);
        group_for_key_slice(q, &k9[..9], buckets)?
    } else if matches!(value, Val::Null) {
        let k1: [u8; 1] = [KEY_NULL];
        group_for_key_slice(q, &k1[..1], buckets)?
    } else {
        buckets.key.clear();
        push_key(value, buf, &mut buckets.key);
        group_for_key_grouped(q, buckets)?
    };
    hits[pos as usize] = GsEntry::Hit(k, id);
    Ok(id)
}

/// Fast stack-buffer encoder for exact `rowid` / `NULL` / `INT` / `BINARY TEXT`
/// group keys totaling at most 256 bytes. Returns `>= 0` (encoded byte length;
/// guaranteed lossless, no `Val.Real`), `-1` to fall back to `gs_build_key`, or
/// `-2` when a short record omits a required stored column.
#[inline]
pub fn gs_build_key_fast(
    head: &[u8],
    rowid: i64,
    f: &LocalFields,
    groups: [GsGroupCol; 8],
    ng: u64,
    kbuf: &mut [u8; 256],
) -> i64 {
    let mut pos: u64 = 0;
    for k in 0..ng {
        let gc = groups[k as usize];
        if gc.is_rowid {
            if pos.wrapping_add(9) > 256 {
                return -1;
            }
            kbuf[pos as usize] = KEY_INT;
            store_u64_le(
                kbuf,
                pos.wrapping_add(1),
                rowid as u64 ^ 0x8000_0000_0000_0000,
            );
            pos = pos.wrapping_add(9);
            continue;
        }
        let slot = gc.slot as u64;
        if slot >= f.count {
            return -2;
        }
        let serial = f.types[slot as usize];
        if serial == 0 {
            if pos.wrapping_add(1) > 256 {
                return -1;
            }
            kbuf[pos as usize] = KEY_NULL;
            pos = pos.wrapping_add(1);
        } else if !gc.is_real_aff && serial_is_int(serial) {
            if pos.wrapping_add(9) > 256 {
                return -1;
            }
            kbuf[pos as usize] = KEY_INT;
            let iv = page_int(head, f.offs[slot as usize], serial as u8);
            store_u64_le(kbuf, pos.wrapping_add(1), iv as u64 ^ 0x8000_0000_0000_0000);
            pos = pos.wrapping_add(9);
        } else if matches!(gc.coll, Collation::Binary) && serial >= 13 && (serial & 1) == 1 {
            let w: u64 = serial.wrapping_sub(13) / 2;
            if w > 247 || pos.wrapping_add(9).wrapping_add(w) > 256 {
                return -1;
            }
            let off = f.offs[slot as usize];
            kbuf[pos as usize] = KEY_TEXT;
            store_u64_le(kbuf, pos.wrapping_add(1), w);
            if w > 0 {
                copy_small_key(
                    kbuf,
                    pos.wrapping_add(9),
                    &head[off as usize..off.wrapping_add(w) as usize],
                );
            }
            pos = pos.wrapping_add(9u64.wrapping_add(w));
        } else {
            return -1;
        }
    }
    pos as i64
}

/// Encode `groups[0..ng]` directly from `f` into `key`. Returns `.None` when a
/// short record omits a required stored column (so the caller falls back to the
/// generic path for `DEFAULT` handling), or `.Some(all_exact)` where `all_exact`
/// is true iff no column produced a `Val.Real` after affinity.
pub fn gs_build_key(
    head: &[u8],
    rowid: i64,
    buf: Buf<'_>,
    f: &LocalFields,
    groups: [GsGroupCol; 8],
    ng: u64,
    key: &mut Bytes,
) -> Result<Option<bool>, Error> {
    key.clear();
    let mut all_exact = true;
    for k in 0..ng {
        let gc = groups[k as usize];
        if gc.is_rowid {
            if key.len() as u64 + 9 > MAX_RETAINED {
                return Err(Error::ResourceLimit);
            }
            push_key_int(rowid, key);
            continue;
        }
        let slot = gc.slot as u64;
        if slot >= f.count {
            return Ok(None);
        }
        let serial = f.types[slot as usize];
        let off = f.offs[slot as usize];
        if serial == 0 {
            if key.len() as u64 + 9 > MAX_RETAINED {
                return Err(Error::ResourceLimit);
            }
            key.push_byte(KEY_NULL);
        } else if !gc.is_real_aff && serial_is_int(serial) {
            if key.len() as u64 + 9 > MAX_RETAINED {
                return Err(Error::ResourceLimit);
            }
            push_key_int(page_int(head, off, serial as u8), key);
        } else if serial >= 13 && (serial & 1) == 1 {
            let w: u64 = (serial - 13) / 2;
            if w > MAX_RETAINED || key.len() as u64 + 9 > MAX_RETAINED - w {
                return Err(Error::ResourceLimit);
            }
            let raw = &head[off as usize..(off + w) as usize];
            if matches!(gc.coll, Collation::Binary) {
                push_key_bytes(KEY_TEXT, raw, key);
            } else if matches!(gc.coll, Collation::NoCase) {
                push_key_bytes(KEY_TEXT, raw, key);
                if w > 0 {
                    fold_key_case(w, key);
                }
            } else {
                let n = rtrim_len(raw);
                push_key_bytes(KEY_TEXT, &raw[..n as usize], key);
            }
        } else {
            let v = real_affinity(
                val_from_serial(head, serial, off)?,
                if gc.is_real_aff {
                    Affinity::Real
                } else {
                    Affinity::None
                },
            );
            if matches!(v, Val::Real(_)) {
                all_exact = false;
            }
            let bl = val_bytes(v, buf).len() as u64;
            if bl > MAX_RETAINED || key.len() as u64 + 9 > MAX_RETAINED - bl {
                return Err(Error::ResourceLimit);
            }
            append_key(v, buf, gc.coll, key);
        }
    }
    Ok(Some(all_exact))
}

/// The folded predicate, value-for-value identical to `predicate` over the same row.
pub fn gs_pred(
    q: &Query,
    head: &[u8],
    rowid: i64,
    t: TableRef<'_>,
    f: &LocalFields,
    e: ExprId,
    buf: Buf<'_>,
) -> Result<Option<Tri>, Error> {
    let kind = q.exprs[e.raw as usize].kind;
    if let ExprKind::And(a, b) = kind {
        let left = match gs_pred(q, head, rowid, t, f, a, buf)? {
            Some(x) => x,
            None => return Ok(None),
        };
        if matches!(left, Tri::False) {
            return Ok(Some(Tri::False));
        }
        let right = match gs_pred(q, head, rowid, t, f, b, buf)? {
            Some(x) => x,
            None => return Ok(None),
        };
        return Ok(Some(and_tri(left, right)));
    }
    let ExprKind::CmpCol(x) = kind else {
        return Ok(None);
    };
    let left = match gs_value_local(head, rowid, t, x.col, f)? {
        Some(v) => v,
        None => return Ok(None),
    };
    let ord = compare(left, x.aff, x.lit, Affinity::None, x.coll, buf);
    Ok(Some(truth(cmp_result(x.op, ord), buf)))
}

/// Keyed entry is `group_collect_with_key`; passes the all-zero `SipKey`.
pub fn group_collect(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    plan: &GsPlan,
) -> Result<Option<Buckets>, Error> {
    group_collect_with_key(p, q, t, plan, default_hash_key())
}

/// Scans once and returns the finished bucket list, or `.None` so the caller can run
/// the generic row-at-a-time path from the start.
pub fn group_collect_with_key(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    plan: &GsPlan,
    hash_key: SipKey,
) -> Result<Option<Buckets>, Error> {
    let mut buckets = new_buckets_with_key(hash_key);
    init_key_only(q, t, &mut buckets);
    let is_single_key = buckets.key_only == KEY_ONLY_YES;
    let is_multi_key = buckets.key_only == KEY_ONLY_MULTI;
    let use_hits = plan.use_hits;
    let mut hits = if use_hits {
        vec![GsEntry::Empty; (1u64 << GS_CACHE_BITS) as usize]
    } else {
        Vec::new()
    };
    let mut c = TableCursor::open(p, t.root, false);
    let mut f = LocalFields::empty();
    let need = plan.need;
    let ng = plan.n_groups;
    let groups = plan.groups;
    let args_v = &plan.arguments;
    let n_aggs = args_v.len() as u64;
    let lits = &q.lits;
    let mut kbuf = [0; 256];
    while let Some(leaf) = next_leaf(&mut c, p)? {
        let view = leaf.view(p)?;
        let count = leaf.layout.count;
        for i in 0..count {
            let cell = c.cell(view, leaf.layout, i)?;
            // The generic loader reads an overflow chain before the filter runs; this
            // scan cannot prove the same reads, so a single overflowing row hands the
            // whole query back rather than serve a different failure or answer.
            if cell.local != cell.total {
                return Ok(None);
            }
            let head = &view[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
            if need > 0 {
                f.read(head, need)?;
            }
            let buf = Buf {
                row: head,
                lits,
                agg: b"",
            };
            if let Some(e) = plan.filter {
                match gs_pred(q, head, cell.rowid, t, &f, e, buf)? {
                    Some(tri) => {
                        if !matches!(tri, Tri::True) {
                            continue;
                        }
                    }
                    None => return Ok(None),
                }
            }
            let gi: u64;
            let mut all_exact = false;
            let mut single_exact = false;
            if use_hits {
                let g0 = groups[0];
                let gv = match gs_value_local(head, cell.rowid, t, g0.col, &f)? {
                    Some(v) => v,
                    None => return Ok(None),
                };
                let value = if let Some(x) = plan.arithmetic {
                    arith(x.op, gv, x.rhs, buf)
                } else {
                    gv
                };
                if let Some(k) = gs_key(value) {
                    gi = gs_group(q, k, value, buf, &mut hits, &mut buckets)?;
                } else {
                    if plan.arithmetic.is_some() {
                        return Ok(None);
                    }
                    let bl = val_bytes(value, buf).len() as u64;
                    if bl > MAX_RETAINED || 9 > MAX_RETAINED - bl {
                        return Err(Error::ResourceLimit);
                    }
                    buckets.key.clear();
                    append_key(value, buf, g0.coll, &mut buckets.key);
                    gi = group_for_key_grouped(q, &mut buckets)?;
                }
            } else {
                let klen = gs_build_key_fast(head, cell.rowid, &f, groups, ng, &mut kbuf);
                if klen >= 0 {
                    all_exact = true;
                    let kn = klen as u64;
                    single_exact = is_single_key
                        && kn > 0
                        && ((kbuf[0] == KEY_NULL && kn == 1) || (kbuf[0] == KEY_TEXT && kn >= 9));
                    gi = group_for_key_slice(q, &kbuf[..kn as usize], &mut buckets)?;
                } else if klen == -2 {
                    return Ok(None);
                } else {
                    let Some(ex) =
                        gs_build_key(head, cell.rowid, buf, &f, groups, ng, &mut buckets.key)?
                    else {
                        return Ok(None);
                    };
                    all_exact = ex;
                    if is_single_key {
                        let kl = buckets.key.len() as u64;
                        single_exact = kl > 0
                            && ((buckets.key[0] == KEY_NULL && kl == 1)
                                || (buckets.key[0] == KEY_TEXT && kl >= 9));
                    }
                    gi = group_for_key_grouped(q, &mut buckets)?;
                }
            }
            let base: u64 = gi * n_aggs;
            for a in 0..n_aggs {
                let slot: u64 = base + a;
                let GsArgument::Field(fa) = args_v[a as usize] else {
                    buckets.aggs[slot as usize].count += 1;
                    continue;
                };
                if fa.is_rowid {
                    if matches!(fa.step, GsStep::Count) {
                        buckets.aggs[slot as usize].count += 1;
                        continue;
                    }
                    if matches!(fa.step, GsStep::Number)
                        && exact_term(&mut buckets.aggs[slot as usize], cell.rowid)
                    {
                        buckets.aggs[slot as usize].count += 1;
                        continue;
                    }
                    let _ = add_agg(
                        q.agg_args[a as usize],
                        Val::Int(cell.rowid),
                        Val::Null,
                        buf,
                        fa.coll,
                        &mut buckets.aggs[slot as usize],
                        &mut buckets.aux,
                        &mut buckets.retained,
                    )?;
                    continue;
                }
                let fslot = fa.slot as u64;
                if fslot >= f.count {
                    return Ok(None);
                }
                let serial = f.types[fslot as usize];
                if serial == 0 {
                    continue;
                }
                if matches!(fa.step, GsStep::Count) && serial != 7 {
                    buckets.aggs[slot as usize].count += 1;
                    continue;
                }
                if matches!(fa.step, GsStep::Number)
                    && !fa.is_real_aff
                    && serial_is_int(serial)
                    && exact_term(
                        &mut buckets.aggs[slot as usize],
                        page_int(head, f.offs[fslot as usize], serial as u8),
                    )
                {
                    buckets.aggs[slot as usize].count += 1;
                    continue;
                }
                let v = real_affinity(
                    val_from_serial(head, serial, f.offs[fslot as usize])?,
                    if fa.is_real_aff {
                        Affinity::Real
                    } else {
                        Affinity::None
                    },
                );
                // Only MIN/MAX can use NULL to select a sample, and neither
                // reaches this scan. DISTINCT always uses the ordinary step.
                if matches!(v, Val::Null) {
                    continue;
                }
                if matches!(fa.step, GsStep::Count) {
                    buckets.aggs[slot as usize].count += 1;
                    continue;
                }
                if matches!(fa.step, GsStep::Number)
                    && let Val::Int(iv) = v
                    && exact_term(&mut buckets.aggs[slot as usize], iv)
                {
                    buckets.aggs[slot as usize].count += 1;
                    continue;
                }
                let _ = add_agg(
                    q.agg_args[a as usize],
                    v,
                    Val::Null,
                    buf,
                    fa.coll,
                    &mut buckets.aggs[slot as usize],
                    &mut buckets.aux,
                    &mut buckets.retained,
                )?;
            }
            if buckets.groups[gi as usize].missing {
                buckets.groups[gi as usize].rowid = cell.rowid;
                buckets.groups[gi as usize].missing = false;
                if q.needs_sample {
                    let exact_key = if is_single_key {
                        single_exact
                    } else {
                        is_multi_key && all_exact
                    };
                    if exact_key {
                        buckets.groups[gi as usize].sampled = false;
                    } else {
                        let sn = f.count.min(q.need);
                        let row = RowView {
                            table: t,
                            payload: head,
                            rowid: cell.rowid,
                            types: &f.types[..sn as usize],
                            offsets: &f.offs[..sn as usize],
                            aggs: &[],
                            values: &[],
                            sql: q.sql,
                            wins: None,
                            missing: false,
                        };
                        save_sample(&row, gi, &mut buckets)?;
                        buckets.groups[gi as usize].sampled = true;
                    }
                }
            }
        }
    }
    Ok(Some(buckets))
}

/// The fast path's entry: `.None` means the shape or a row was not provable, so the
/// caller runs the generic aggregate path unchanged.
pub fn group_scan_with_key(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    mode: Run<'_>,
    hash_key: SipKey,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Option<Outcome>, Error> {
    let Some(plan) = gs_plan(q, t) else {
        return Ok(None);
    };
    let collected = group_collect_with_key(p, q, t, &plan, hash_key)?;
    let Some(buckets) = collected else {
        return Ok(None);
    };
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
    let outcome = finish(q, t, Plan::TableScan, mode, acc, rel, out)?;
    Ok(Some(outcome))
}
