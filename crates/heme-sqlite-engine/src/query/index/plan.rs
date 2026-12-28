use crate::*;

pub fn matches_eq_col(
    q: &Query,
    t: TableRef<'_>,
    key: IndexKey,
    aff: Affinity,
    target: Val,
    e: ExprId,
) -> bool {
    if matches!(key.coll, Collation::Unknown) || matches!(target, Val::Null) {
        return false;
    }
    let ExprKind::CmpCol(x) = q.exprs[e.raw as usize].kind else {
        return false;
    };
    if x.op != CMP_EQ || x.col != key.column || x.coll != key.coll || x.aff != aff {
        return false;
    }
    if matches!(x.lit, Val::Null) || x.col as u64 >= t.cols.len() as u64 {
        return false;
    }
    let col = &t.cols[x.col as usize];
    if col.generated_virtual || col.slot < 0 || col.affinity != aff {
        return false;
    }
    same_lit_exact(&q.lits, x.lit, target)
}

/// Whether conjunct `e` is an exact non-NULL equality key proved by `ix`.
pub fn exact_index_eq(q: &Query, t: TableRef<'_>, ix: &IndexPlan, e: ExprId) -> bool {
    match ix.access {
        IndexAccess::All => false,
        IndexAccess::Bounded(key, aff, bounds) => {
            bounds.equal
                && matches!(bounds.lo, Some(edge) if matches_eq_col(q, t, key, aff, edge.value, e))
        }
        IndexAccess::Composite(s) => {
            for j in 0..s.eq_count as u64 {
                if let BoundVal::Lit(ev) = s.eq_vals[j as usize]
                    && matches_eq_col(q, t, s.eq_keys[j as usize], s.eq_affs[j as usize], ev, e)
                {
                    return true;
                }
            }
            false
        }
    }
}

#[inline]
pub fn apply_desc(ord: Ordering, desc: bool) -> Ordering {
    if desc { flip_ord(ord) } else { ord }
}

#[inline]
pub fn access_cols(access: &IndexAccess) -> u64 {
    match access {
        IndexAccess::All => 0,
        IndexAccess::Bounded(_, _, _) => 1,
        IndexAccess::Composite(s) => s.eq_count as u64 + (if s.has_range { 1 } else { 0 }),
    }
}

#[cold]
pub fn access_col_order_slow(
    payload: &[u8],
    serial: u64,
    off: u64,
    col: u64,
    access: &IndexAccess,
    lits: &[u8],
) -> Result<Ordering, Error> {
    let buf = Buf {
        row: payload,
        lits,
        agg: b"",
    };
    match access {
        IndexAccess::All => Ok(Ordering::Equal),
        IndexAccess::Bounded(key, aff, bounds) => {
            let v = real_affinity(val_from_serial(payload, serial, off)?, *aff);
            if matches!(v, Val::Null) {
                return Ok(apply_desc(Ordering::Less, key.desc));
            }
            if let Some(e) = bounds.lo {
                let ord = compare(v, *aff, e.value, Affinity::None, key.coll, buf)
                    .unwrap_or(Ordering::Less);
                if bounds.equal {
                    return Ok(apply_desc(ord, key.desc));
                }
                if matches!(ord, Ordering::Less) || (matches!(ord, Ordering::Equal) && !e.inclusive)
                {
                    return Ok(apply_desc(Ordering::Less, key.desc));
                }
            }
            if let Some(e) = bounds.hi {
                let ord = compare(v, *aff, e.value, Affinity::None, key.coll, buf)
                    .unwrap_or(Ordering::Greater);
                if matches!(ord, Ordering::Greater)
                    || (matches!(ord, Ordering::Equal) && !e.inclusive)
                {
                    return Ok(apply_desc(Ordering::Greater, key.desc));
                }
            }
            Ok(Ordering::Equal)
        }
        IndexAccess::Composite(s) => {
            if col < s.eq_count as u64 {
                let key = s.eq_keys[col as usize];
                let aff = s.eq_affs[col as usize];
                let v = real_affinity(val_from_serial(payload, serial, off)?, aff);
                let cmp = if matches!(v, Val::Null) {
                    Ordering::Less
                } else {
                    cmp_val_bound(
                        v,
                        aff,
                        s.eq_vals[col as usize],
                        key.coll,
                        buf,
                        Ordering::Less,
                    )
                };
                Ok(apply_desc(cmp, key.desc))
            } else {
                let v = real_affinity(val_from_serial(payload, serial, off)?, s.range_aff);
                let cmp = interval_order(
                    v,
                    s.range_aff,
                    s.range_key.coll,
                    s.range_lo,
                    s.range_hi,
                    false,
                    buf,
                );
                Ok(apply_desc(cmp, s.range_key.desc))
            }
        }
    }
}

#[derive(Debug)]
pub struct KeyBoundSpec {
    pub key: IndexKey,
    pub aff: Affinity,
    pub lo: Option<KeyEdge>,
    pub hi: Option<KeyEdge>,
    pub equal: bool,
}

#[inline]
pub fn wrap_val_edge(e: Option<Edge>) -> Option<KeyEdge> {
    match e {
        Some(be) => Some(KeyEdge {
            value: BoundVal::Lit(be.value),
            inclusive: be.inclusive,
        }),
        None => None,
    }
}

#[inline]
pub fn cmp_key_edges(
    payload: &[u8],
    serial: u64,
    off: u64,
    spec: &KeyBoundSpec,
    lits: &[u8],
) -> Option<Ordering> {
    let desc = spec.key.desc;
    if serial == 0 {
        return Some(apply_desc(Ordering::Less, desc));
    }
    if spec.equal {
        let Some(e) = spec.lo else {
            return None;
        };
        if let BoundVal::Lit(Val::Int(ei)) = e.value {
            if !matches!(spec.aff, Affinity::Real) && serial_is_int(serial) {
                return Some(apply_desc(
                    read_int_fast(payload, off, serial as u8).cmp(&ei),
                    desc,
                ));
            }
        } else if let BoundVal::Lit(Val::LitText { off: eo, len: el }) = e.value
            && !numeric_affinity(spec.aff)
            && serial_is_text(serial)
        {
            let w = (serial - 13) >> 1;
            let st = eo as u64;
            return Some(apply_desc(
                cmp_text_fast(
                    &payload[off as usize..(off + w) as usize],
                    &lits[st as usize..(st + el as u64) as usize],
                    coll_tag(spec.key.coll),
                ),
                desc,
            ));
        }
        return None;
    }
    if !matches!(spec.aff, Affinity::Real) && serial_is_int(serial) {
        let vi = read_int_fast(payload, off, serial as u8);
        let mut ok = true;
        if let Some(e) = spec.lo {
            if let BoundVal::Lit(Val::Int(ei)) = e.value {
                let o = vi.cmp(&ei);
                if matches!(o, Ordering::Less) || (matches!(o, Ordering::Equal) && !e.inclusive) {
                    return Some(apply_desc(Ordering::Less, desc));
                }
            } else {
                ok = false;
            }
        }
        if ok && let Some(e) = spec.hi {
            if let BoundVal::Lit(Val::Int(ei)) = e.value {
                let o = vi.cmp(&ei);
                if matches!(o, Ordering::Greater) || (matches!(o, Ordering::Equal) && !e.inclusive)
                {
                    return Some(apply_desc(Ordering::Greater, desc));
                }
            } else {
                ok = false;
            }
        }
        if ok {
            return Some(Ordering::Equal);
        }
    } else if !numeric_affinity(spec.aff) && serial_is_text(serial) {
        let ct = coll_tag(spec.key.coll);
        let w = (serial - 13) >> 1;
        let va = &payload[off as usize..(off + w) as usize];
        let mut ok = true;
        if let Some(e) = spec.lo {
            if let Some(o) = cmp_text_bound(va, e.value, ct, lits) {
                if matches!(o, Ordering::Less) || (matches!(o, Ordering::Equal) && !e.inclusive) {
                    return Some(apply_desc(Ordering::Less, desc));
                }
            } else if matches!(e.value, BoundVal::BlobByte(_)) {
                return Some(apply_desc(Ordering::Less, desc));
            } else {
                ok = false;
            }
        }
        if ok && let Some(e) = spec.hi {
            if let Some(o) = cmp_text_bound(va, e.value, ct, lits) {
                if matches!(o, Ordering::Greater) || (matches!(o, Ordering::Equal) && !e.inclusive)
                {
                    return Some(apply_desc(Ordering::Greater, desc));
                }
            } else if !matches!(e.value, BoundVal::BlobByte(_)) {
                ok = false;
            }
        }
        if ok {
            return Some(Ordering::Equal);
        }
    }
    None
}

/// One key column's place against `access`, in *physical* order, from its validated
/// serial type and payload offset. Each helper inspects only the arm and scalar
/// fields it needs, passing `access` unchanged to [[access_col_order_slow]] on
/// non-int/non-text paths so neither `CompositeSpec` nor `Bounds` is copied.
#[inline]
pub fn access_col_order(
    payload: &[u8],
    serial: u64,
    off: u64,
    col: u64,
    access: &IndexAccess,
    lits: &[u8],
) -> Result<Ordering, Error> {
    match access {
        IndexAccess::All => Ok(Ordering::Equal),
        IndexAccess::Bounded(key, aff, bounds) => {
            let lo = wrap_val_edge(bounds.lo);
            let hi = if bounds.equal {
                lo
            } else {
                wrap_val_edge(bounds.hi)
            };
            let spec = KeyBoundSpec {
                key: *key,
                aff: *aff,
                lo,
                hi,
                equal: bounds.equal,
            };
            match cmp_key_edges(payload, serial, off, &spec, lits) {
                Some(o) => Ok(o),
                None => access_col_order_slow(payload, serial, off, 0, access, lits),
            }
        }
        IndexAccess::Composite(s) => {
            if col < s.eq_count as u64 {
                if col >= MAX_INDEX_EQ {
                    return access_col_order_slow(payload, serial, off, col, access, lits);
                }
                let edge = KeyEdge {
                    value: s.eq_vals[col as usize],
                    inclusive: true,
                };
                let spec = KeyBoundSpec {
                    key: s.eq_keys[col as usize],
                    aff: s.eq_affs[col as usize],
                    lo: Some(edge),
                    hi: Some(edge),
                    equal: true,
                };
                return Ok(match cmp_key_edges(payload, serial, off, &spec, lits) {
                    Some(o) => o,
                    None => access_col_order_slow(payload, serial, off, col, access, lits)?,
                });
            }
            let spec = KeyBoundSpec {
                key: s.range_key,
                aff: s.range_aff,
                lo: s.range_lo,
                hi: s.range_hi,
                equal: false,
            };
            match cmp_key_edges(payload, serial, off, &spec, lits) {
                Some(o) => Ok(o),
                None => access_col_order_slow(payload, serial, off, col, access, lits),
            }
        }
    }
}

/// Checks a clustered `WITHOUT ROWID` record or its assembled header-plus-prefix
/// against `plan`, validating serial widths against logical length `total`.
pub fn clustered_order_prefix(
    payload: &[u8],
    total: u64,
    plan: &IndexPlan,
    lits: &[u8],
) -> Result<Ordering, Error> {
    let plen = payload.len() as u64;
    if plan.arity == 1 && plen >= 2 {
        let hb = payload[0];
        if hb >= 2 && hb < 0x80 {
            let hlen = hb as u64;
            if hlen <= plen
                && hlen <= total
                && let IndexAccess::Bounded(key, aff, bounds) = plan.access
                && bounds.equal
                && let Some(e) = bounds.lo
            {
                let st = payload[1];
                if let Val::LitText { off: eo, len: el } = e.value {
                    if !numeric_affinity(aff) && st >= 13 && (st & 1) == 1 && st < 0x80 {
                        let w = ((st - 13) >> 1) as u64;
                        let rem = total - hlen;
                        if w <= rem && w <= plen - hlen && (hlen != 2 || w == rem) {
                            let so = eo as u64;
                            return Ok(apply_desc(
                                cmp_text_fast(
                                    &payload[hlen as usize..(hlen + w) as usize],
                                    &lits[so as usize..(so + el as u64) as usize],
                                    coll_tag(key.coll),
                                ),
                                key.desc,
                            ));
                        }
                    }
                } else if let Val::Int(ei) = e.value
                    && !matches!(aff, Affinity::Real)
                    && st >= 1
                    && st <= 9
                    && st != 7
                {
                    let w = int_w(st);
                    let rem = total - hlen;
                    if w <= rem && w <= plen - hlen && (hlen != 2 || w == rem) {
                        return Ok(apply_desc(
                            read_int_fast(payload, hlen, st).cmp(&ei),
                            key.desc,
                        ));
                    }
                }
            }
        }
    }
    clustered_order_prefix_slow(payload, total, plan, lits)
}

#[cold]
pub fn clustered_order_prefix_slow(
    payload: &[u8],
    total: u64,
    plan: &IndexPlan,
    lits: &[u8],
) -> Result<Ordering, Error> {
    let need = access_cols(&plan.access);
    let want = need.max(plan.arity);
    let mut sc = SerialCursor::open(payload, total)?;
    let hdr = &payload[..sc.len as usize];
    let mut count = 0u64;
    let mut ord = Ordering::Equal;
    while sc.at < sc.len && count < want {
        let off = sc.body;
        let (serial, w) = sc.field(hdr)?;
        if count < need && matches!(ord, Ordering::Equal) {
            if off > payload.len() as u64 || w > payload.len() as u64 - off {
                return Err(Error::Corrupt);
            }
            ord = access_col_order(payload, serial, off, count, &plan.access, lits)?;
        }
        count += 1;
    }
    sc.finish()?;
    if count < plan.arity {
        return Err(Error::Corrupt);
    }
    Ok(ord)
}

/// Checks a complete clustered `WITHOUT ROWID` record against `plan` without
/// filling a `Rec` vector or demanding trailing non-key columns.
pub fn clustered_order(payload: &[u8], plan: &IndexPlan, lits: &[u8]) -> Result<Ordering, Error> {
    clustered_order_prefix(payload, payload.len() as u64, plan, lits)
}

/// Integer target of a non-`Real`-affinity equality `Bounds`, shared by
/// `index_entry` and `scan_index_leaf_batch`.
#[inline(always)]
pub fn bounded_int_eq(aff: Affinity, bounds: Bounds) -> Option<i64> {
    if !matches!(aff, Affinity::Real)
        && bounds.equal
        && let Some(e) = bounds.lo
        && let Val::Int(ei) = e.value
    {
        return Some(ei);
    }
    None
}

/// Decode one *complete* index record. Interior dividers are records, too, and
/// both page kinds carry the same key list and table-specific locator.
pub fn index_entry(
    payload: &[u8],
    plan: &IndexPlan,
    lits: &[u8],
    rec: &mut Rec,
) -> Result<(Ordering, Option<i64>), Error> {
    if matches!(plan.tail, IndexTail::Rowid) {
        let plen = payload.len() as u64;
        if plan.arity == 2 && plen >= 4 && payload[0] == 4 {
            let t0 = payload[1];
            let t1 = payload[2];
            let t2 = payload[3];
            if t0 >= 1
                && t0 <= 9
                && t0 != 7
                && t1 >= 1
                && t1 <= 9
                && t1 != 7
                && t2 >= 1
                && t2 <= 9
                && t2 != 7
            {
                let w0 = int_w(t0);
                let w1 = int_w(t1);
                let w2 = int_w(t2);
                if 4 + w0 + w1 + w2 == plen
                    && let IndexAccess::Composite(s) = plan.access
                    && s.like_byte == 0
                    && s.eq_count >= 1
                    && !matches!(s.eq_affs[0], Affinity::Real)
                    && let BoundVal::Lit(Val::Int(eq0)) = s.eq_vals[0]
                {
                    let rid = read_int_fast(payload, 4 + w0 + w1, t2);
                    let v0 = read_int_fast(payload, 4, t0);
                    let o0 = apply_desc(v0.cmp(&eq0), s.eq_keys[0].desc);
                    if !matches!(o0, Ordering::Equal) {
                        return Ok((o0, Some(rid)));
                    }
                    if s.eq_count == 1 {
                        if !s.has_range {
                            return Ok((Ordering::Equal, Some(rid)));
                        }
                        if !matches!(s.range_aff, Affinity::Real) {
                            let v1 = read_int_fast(payload, 4 + w0, t1);
                            let desc1 = s.range_key.desc;
                            let mut ok = true;
                            if let Some(e) = s.range_lo {
                                if let BoundVal::Lit(Val::Int(lo)) = e.value {
                                    let o = v1.cmp(&lo);
                                    if matches!(o, Ordering::Less)
                                        || (matches!(o, Ordering::Equal) && !e.inclusive)
                                    {
                                        return Ok((apply_desc(Ordering::Less, desc1), Some(rid)));
                                    }
                                } else {
                                    ok = false;
                                }
                            }
                            if ok && let Some(e) = s.range_hi {
                                if let BoundVal::Lit(Val::Int(hi)) = e.value {
                                    let o = v1.cmp(&hi);
                                    if matches!(o, Ordering::Greater)
                                        || (matches!(o, Ordering::Equal) && !e.inclusive)
                                    {
                                        return Ok((
                                            apply_desc(Ordering::Greater, desc1),
                                            Some(rid),
                                        ));
                                    }
                                } else {
                                    ok = false;
                                }
                            }
                            if ok {
                                return Ok((Ordering::Equal, Some(rid)));
                            }
                        }
                    } else if s.eq_count == 2
                        && !s.has_range
                        && !matches!(s.eq_affs[1], Affinity::Real)
                        && let BoundVal::Lit(Val::Int(eq1)) = s.eq_vals[1]
                    {
                        let v1 = read_int_fast(payload, 4 + w0, t1);
                        return Ok((apply_desc(v1.cmp(&eq1), s.eq_keys[1].desc), Some(rid)));
                    }
                }
            }
        } else if plan.arity == 1 && plen >= 3 && payload[0] == 3 {
            let t0 = payload[1];
            let t1 = payload[2];
            if t1 >= 1 && t1 <= 9 && t1 != 7 {
                let w1 = int_w(t1);
                if let IndexAccess::Bounded(key, aff, bounds) = plan.access {
                    if t0 >= 1 && t0 <= 9 && t0 != 7 && !matches!(aff, Affinity::Real) {
                        let w0 = int_w(t0);
                        if 3 + w0 + w1 == plen {
                            let v0 = read_int_fast(payload, 3, t0);
                            let rid = read_int_fast(payload, 3 + w0, t1);
                            let desc = key.desc;
                            if bounds.equal {
                                if let Some(ei) = bounded_int_eq(aff, bounds) {
                                    return Ok((apply_desc(v0.cmp(&ei), desc), Some(rid)));
                                }
                            } else {
                                let mut ok = true;
                                if let Some(e) = bounds.lo {
                                    if let Val::Int(lo) = e.value {
                                        let o = v0.cmp(&lo);
                                        if matches!(o, Ordering::Less)
                                            || (matches!(o, Ordering::Equal) && !e.inclusive)
                                        {
                                            return Ok((
                                                apply_desc(Ordering::Less, desc),
                                                Some(rid),
                                            ));
                                        }
                                    } else {
                                        ok = false;
                                    }
                                }
                                if ok && let Some(e) = bounds.hi {
                                    if let Val::Int(hi) = e.value {
                                        let o = v0.cmp(&hi);
                                        if matches!(o, Ordering::Greater)
                                            || (matches!(o, Ordering::Equal) && !e.inclusive)
                                        {
                                            return Ok((
                                                apply_desc(Ordering::Greater, desc),
                                                Some(rid),
                                            ));
                                        }
                                    } else {
                                        ok = false;
                                    }
                                }
                                if ok {
                                    return Ok((Ordering::Equal, Some(rid)));
                                }
                            }
                        }
                    } else if t0 >= 13
                        && (t0 & 1) == 1
                        && t0 < 0x80
                        && !numeric_affinity(aff)
                        && bounds.equal
                        && let Some(e) = bounds.lo
                        && let Val::LitText { off: eo, len: el } = e.value
                    {
                        let w0 = ((t0 - 13) >> 1) as u64;
                        if 3 + w0 + w1 == plen {
                            let so = eo as u64;
                            let rid = read_int_fast(payload, 3 + w0, t1);
                            return Ok((
                                apply_desc(
                                    cmp_text_fast(
                                        &payload[3..(3 + w0) as usize],
                                        &lits[so as usize..(so + el as u64) as usize],
                                        coll_tag(key.coll),
                                    ),
                                    key.desc,
                                ),
                                Some(rid),
                            ));
                        }
                    }
                }
            }
        }
    }
    index_entry_slow(payload, plan, lits, rec)
}

#[cold]
pub fn index_entry_slow(
    payload: &[u8],
    plan: &IndexPlan,
    lits: &[u8],
    rec: &mut Rec,
) -> Result<(Ordering, Option<i64>), Error> {
    if matches!(plan.tail, IndexTail::Rowid) {
        let fields = plan.arity + 1;
        let need = access_cols(&plan.access);
        let mut sc = SerialCursor::open(payload, payload.len() as u64)?;
        let hdr = &payload[..sc.len as usize];
        let mut tr = 0u64;
        let mut or = 0u64;
        let mut ord = Ordering::Equal;
        let mut count = 0u64;
        while sc.at < sc.len && count < fields {
            let off = sc.body;
            let (serial, _) = sc.field(hdr)?;
            if count < need && matches!(ord, Ordering::Equal) {
                ord = access_col_order(payload, serial, off, count, &plan.access, lits)?;
            }
            if count == plan.arity {
                tr = serial;
                or = off;
            }
            count += 1;
        }
        sc.finish()?;
        if count != fields || sc.at != sc.len || !serial_is_int(tr) {
            return Err(Error::Corrupt);
        }
        return Ok((ord, Some(read_int_fast(payload, or, tr as u8))));
    }
    if matches!(plan.tail, IndexTail::Clustered(_)) {
        return Ok((clustered_order(payload, plan, lits)?, None));
    }
    let fields = plan.arity;
    rec_fill(payload, fields + 1, rec)?;
    if rec.types.len() as u64 != fields {
        return Err(Error::Corrupt);
    }
    let need = access_cols(&plan.access);
    if (rec.types.len() as u64) < need {
        return Err(Error::Corrupt);
    }
    let mut k = 0u64;
    while k < need {
        let ord = access_col_order(
            payload,
            rec.types[k as usize],
            rec.offs[k as usize],
            k,
            &plan.access,
            lits,
        )?;
        if !matches!(ord, Ordering::Equal) {
            return Ok((ord, None));
        }
        k += 1;
    }
    Ok((Ordering::Equal, None))
}

/// Walk the first `cols` serial types in `payload` and return the byte offset
/// immediately after the last of them, validating against logical `total`.
pub fn key_prefix_end(payload: &[u8], total: u64, cols: u64) -> Result<u64, Error> {
    let mut sc = SerialCursor::open(payload, total)?;
    let hdr = &payload[..sc.len as usize];
    let mut k: u64 = 0;
    while sc.at < sc.len && k < cols {
        let _ = sc.field(hdr)?;
        k += 1;
    }
    sc.finish()?;
    Ok(sc.body)
}

/// Return the byte length of the record header plus its first `cols` fields
/// when all of those bytes fit inside the local payload `head`, or `.None`
/// when the header or any required key field extends into overflow pages.
pub fn local_key_prefix_len(head: &[u8], total: u64, cols: u64) -> Result<Option<u64>, Error> {
    let Ok((hdr_len, first)) = varint(head, 0) else {
        return Ok(None);
    };
    if hdr_len < first || hdr_len > total || hdr_len > 98_307 {
        return Err(Error::Corrupt);
    }
    if hdr_len > head.len() as u64 {
        return Ok(None);
    }
    let need: u64 = key_prefix_end(head, total, cols)?;
    if need > head.len() as u64 {
        return Ok(None);
    }
    Ok(Some(need))
}

/// Assemble only the record header plus the first `cols` fields of an index or
/// clustered record into `out`, skipping trailing non-key overflow pages.
pub fn assemble_key_prefix(
    p: &mut Pager,
    page: &[u8],
    payload_off: u64,
    total: u64,
    local: u64,
    cols: u64,
    out: &mut Bytes,
) -> Result<(), Error> {
    if local > total || total > reachable_pages(p) * usable(p) || !span_ok(page, payload_off, local)
    {
        return Err(Error::Corrupt);
    }
    let head = &page[payload_off as usize..(payload_off + local) as usize];
    if let Some(need) = local_key_prefix_len(head, total, cols)? {
        if need > MAX_BUFFERED_RECORD {
            return Err(Error::Unsupported);
        }
        out.clear();
        out.push_bytes(&head[..need as usize]);
        return Ok(());
    }
    let hdr_len: u64 = if let Ok((h, first)) = varint(head, 0) {
        if h < first || h > total || h > 98_307 {
            return Err(Error::Corrupt);
        }
        h
    } else {
        let probe = total.min(MAX_VARINT_LEN);
        assemble_upto(p, page, payload_off, total, local, probe, out)?;
        let (h, first) = varint(out, 0)?;
        if h < first || h > total || h > 98_307 {
            return Err(Error::Corrupt);
        }
        h
    };
    let need: u64 = if hdr_len <= local {
        key_prefix_end(head, total, cols)?
    } else {
        assemble_upto(p, page, payload_off, total, local, hdr_len, out)?;
        key_prefix_end(out, total, cols)?
    };
    if hdr_len <= local || need > out.len() as u64 {
        assemble_upto(p, page, payload_off, total, local, need, out)?;
    };
    Ok(())
}

/// `index_entry` on a copied page, assembling an overflowing record (and every
/// WITHOUT ROWID secondary record, whose locator the caller reads from `tmp`).
pub fn index_at(
    p: &mut Pager,
    h: PageLayout,
    page: &[u8],
    i: u64,
    plan: &IndexPlan,
    lits: &[u8],
    tmp: &mut Bytes,
    rec: &mut Rec,
) -> Result<(Ordering, Option<i64>), Error> {
    let cell = index_cell(page, h, i)?;
    if cell.local == cell.total && !matches!(plan.tail, IndexTail::Primary(_)) {
        return index_entry(
            &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize],
            plan,
            lits,
            rec,
        );
    }
    if matches!(plan.tail, IndexTail::Clustered(_)) {
        assemble_key_prefix(
            p,
            page,
            cell.payload_off,
            cell.total,
            cell.local,
            access_cols(&plan.access),
            tmp,
        )?;
        return Ok((clustered_order_prefix(tmp, cell.total, plan, lits)?, None));
    }
    assemble_upto(
        p,
        page,
        cell.payload_off,
        cell.total,
        cell.local,
        cell.total,
        tmp,
    )?;
    index_entry(tmp, plan, lits, rec)
}

/// Compares only the bounded leading key columns when their bytes are on the page,
/// so binary search skips trailing fields and overflow assembly. `.None` means the
/// record header or a needed key column spans an overflow page.
pub fn index_cmp_local(
    h: PageLayout,
    page: &[u8],
    i: u64,
    access: &IndexAccess,
    lits: &[u8],
) -> Result<Option<Ordering>, Error> {
    let need = access_cols(access);
    if need == 0 {
        return Ok(Some(Ordering::Equal));
    }
    let cell = index_cell(page, h, i)?;
    let poff = cell.payload_off;
    let plen = cell.local;
    if poff > page.len() as u64 || plen > page.len() as u64 - poff {
        return Err(Error::Corrupt);
    }
    if plen == cell.total && plen >= 2 && need == 1 {
        let hb = page[poff as usize];
        if hb >= 2 && hb < 0x80 && (hb as u64) <= plen {
            let st = page[(poff + 1) as usize];
            if st < 0x80 && st != 10 && st != 11 {
                let hlen = hb as u64;
                let w: u64 = if st >= 12 {
                    ((st - 12) >> 1) as u64
                } else if st == 0 {
                    0
                } else if st == 7 {
                    8
                } else {
                    int_w(st)
                };
                let rem = plen - hlen;
                if w <= rem && (hlen != 2 || w == rem) {
                    return Ok(Some(access_col_order(
                        &page[poff as usize..(poff + plen) as usize],
                        st as u64,
                        hlen,
                        0,
                        access,
                        lits,
                    )?));
                }
            }
        }
    }
    let head = &page[poff as usize..(poff + plen) as usize];
    let total = if cell.local < cell.total {
        let Ok(hdr) = record_header_len(head) else {
            return Ok(None);
        };
        if hdr > head.len() as u64 {
            return Ok(None);
        }
        cell.total
    } else {
        head.len() as u64
    };
    let mut sc = SerialCursor::open(head, total)?;
    let hdr = &head[..sc.len as usize];
    let mut k = 0u64;
    while k < need {
        if sc.at >= sc.len {
            return Err(Error::Corrupt);
        }
        let off = sc.body;
        let (serial, w) = sc.field(hdr)?;
        if cell.local < cell.total && (off > head.len() as u64 || w > head.len() as u64 - off) {
            return Ok(None);
        }
        let ord = access_col_order(head, serial, off, k, access, lits)?;
        if !matches!(ord, Ordering::Equal) {
            sc.finish()?;
            return Ok(Some(ord));
        }
        k += 1;
    }
    sc.finish()?;
    Ok(Some(Ordering::Equal))
}

/// Every interior index divider is also a record. The stack alternates
/// child, record, child, ... , rightmost child. Borrowed scans keep a pool
/// ticket without copying the page; owned scans (`borrowed == false`) copy
/// `bytes` lazily before yielding an entry from that frame.
#[derive(Debug)]
pub struct IndexFrame {
    pub pgno: u32,
    pub ticket: Option<Ticket>,
    pub bytes: Bytes,
    pub layout: PageLayout,
    pub at: u64,
    pub child_next: bool,
}

pub const SF_DESC: u8 = 1;

pub const SF_HAS_LO: u8 = 2;

pub const SF_LO_INC: u8 = 4;

pub const SF_HAS_HI: u8 = 8;

pub const SF_HI_INC: u8 = 16;

pub const SF_HAS_RANGE: u8 = 32;

pub const SF_RNG_DESC: u8 = 64;

pub const PF_DESC: u8 = 1;

pub const PF_ROWID1: u8 = 2;

#[derive(Debug)]
pub struct IndexCursor {
    pub frames: Vec<IndexFrame>,
    pub spare: Bytes,
    pub next_page: Option<u32>,
    pub remaining: u64,
    pub has_seek: bool,
    pub seek_mode: u8,
    pub seek_flags: u8,
    pub seek_unique: bool,
    pub seek_aff: Affinity,
    pub seek_rng_aff: Affinity,
    pub seek_tail: IndexTail,
    pub seek_root: u32,
    pub seek_arity: u64,
    pub seek_eq: i64,
    pub seek_lo: i64,
    pub seek_hi: i64,
    pub seek_t_off: u32,
    pub seek_t_len: u32,
    pub seek_col0: u32,
    pub seek_rng_col: u32,
    pub seek_plan: Vec<IndexPlan>,
    pub scratch: Bytes,
    pub rec: Rec,
    pub borrowed: bool,
    pub phase: u8,
    pub no_shortcut: bool,
    pub exhausted: bool,
    pub exhaust_depth: u64,
    pub exhaust_pgno: u32,
    pub exhaust_at: u64,
}

#[cold]
pub fn store_seek_plan_general(c: &mut IndexCursor, pl: &IndexPlan) {
    c.seek_mode = 0;
    if c.seek_plan.is_empty() {
        c.seek_plan.push(*pl);
    } else {
        c.seek_plan[0] = *pl;
    }
}

#[inline]
pub fn store_seek_plan(c: &mut IndexCursor, pl: &IndexPlan) {
    c.has_seek = true;
    c.seek_tail = pl.tail;
    c.seek_root = pl.root;
    c.seek_arity = pl.arity;
    c.seek_unique = pl.unique_eq;
    if !c.seek_plan.is_empty() {
        c.seek_plan.clear();
    }
    match pl.access {
        IndexAccess::All => {
            c.seek_mode = 0;
        }
        IndexAccess::Bounded(key, aff, bounds) => {
            let mut fl: u8 = if key.desc { SF_DESC } else { 0 };
            if bounds.equal {
                if let Some(e) = bounds.lo {
                    if let Val::LitText { off, len } = e.value {
                        let kct = coll_tag(key.coll);
                        if !numeric_affinity(aff) && (kct == 0 || kct == 1) {
                            c.seek_mode = if kct == 0 { 1 } else { 2 };
                            c.seek_flags = fl;
                            c.seek_aff = aff;
                            c.seek_t_off = off;
                            c.seek_t_len = len;
                            c.seek_col0 = key.column;
                            return;
                        }
                    } else if let Val::Int(v) = e.value
                        && !matches!(aff, Affinity::Real)
                        && matches!(key.coll, Collation::Binary)
                    {
                        c.seek_mode = 3;
                        c.seek_flags = fl;
                        c.seek_aff = aff;
                        c.seek_eq = v;
                        c.seek_col0 = key.column;
                        return;
                    }
                }
            } else if !matches!(aff, Affinity::Real) && matches!(key.coll, Collation::Binary) {
                let mut ok = true;
                let mut lv = 0i64;
                let mut hv = 0i64;
                if let Some(e) = bounds.lo {
                    if let Val::Int(v) = e.value {
                        fl |= SF_HAS_LO;
                        if e.inclusive {
                            fl |= SF_LO_INC;
                        }
                        lv = v;
                    } else {
                        ok = false;
                    }
                }
                if ok && let Some(e) = bounds.hi {
                    if let Val::Int(v) = e.value {
                        fl |= SF_HAS_HI;
                        if e.inclusive {
                            fl |= SF_HI_INC;
                        }
                        hv = v;
                    } else {
                        ok = false;
                    }
                }
                if ok {
                    c.seek_mode = 4;
                    c.seek_flags = fl;
                    c.seek_aff = aff;
                    c.seek_lo = lv;
                    c.seek_hi = hv;
                    c.seek_col0 = key.column;
                    return;
                }
            }
            store_seek_plan_general(c, pl);
        }
        IndexAccess::Composite(s) => {
            if s.like_byte == 0
                && s.eq_count == 1
                && !matches!(s.eq_affs[0], Affinity::Real)
                && matches!(s.eq_keys[0].coll, Collation::Binary)
                && let BoundVal::Lit(Val::Int(v0)) = s.eq_vals[0]
            {
                let mut fl: u8 = if s.eq_keys[0].desc { SF_DESC } else { 0 };
                if !s.has_range {
                    c.seek_mode = 5;
                    c.seek_flags = fl;
                    c.seek_aff = s.eq_affs[0];
                    c.seek_rng_aff = Affinity::None;
                    c.seek_eq = v0;
                    c.seek_col0 = s.eq_keys[0].column;
                    c.seek_rng_col = 0;
                    return;
                }
                if !matches!(s.range_aff, Affinity::Real)
                    && matches!(s.range_key.coll, Collation::Binary)
                {
                    fl |= SF_HAS_RANGE;
                    if s.range_key.desc {
                        fl |= SF_RNG_DESC;
                    }
                    let mut ok = true;
                    let mut lv = 0i64;
                    let mut hv = 0i64;
                    if let Some(e) = s.range_lo {
                        if let BoundVal::Lit(Val::Int(v)) = e.value {
                            fl |= SF_HAS_LO;
                            if e.inclusive {
                                fl |= SF_LO_INC;
                            }
                            lv = v;
                        } else {
                            ok = false;
                        }
                    }
                    if ok && let Some(e) = s.range_hi {
                        if let BoundVal::Lit(Val::Int(v)) = e.value {
                            fl |= SF_HAS_HI;
                            if e.inclusive {
                                fl |= SF_HI_INC;
                            }
                            hv = v;
                        } else {
                            ok = false;
                        }
                    }
                    if ok {
                        c.seek_mode = 5;
                        c.seek_flags = fl;
                        c.seek_aff = s.eq_affs[0];
                        c.seek_rng_aff = s.range_aff;
                        c.seek_eq = v0;
                        c.seek_lo = lv;
                        c.seek_hi = hv;
                        c.seek_col0 = s.eq_keys[0].column;
                        c.seek_rng_col = s.range_key.column;
                        return;
                    }
                }
            }
            store_seek_plan_general(c, pl);
        }
    }
}

#[cold]
pub fn rebuild_seek_plan(c: &IndexCursor) -> IndexPlan {
    let m = c.seek_mode;
    let fl = c.seek_flags;
    let desc = (fl & SF_DESC) != 0;
    let access = if m == 1 || m == 2 {
        let coll = if m == 1 {
            Collation::Binary
        } else {
            Collation::NoCase
        };
        let edge = Edge {
            value: Val::LitText {
                off: c.seek_t_off,
                len: c.seek_t_len,
            },
            inclusive: true,
        };
        IndexAccess::Bounded(
            IndexKey {
                column: c.seek_col0,
                coll,
                desc,
            },
            c.seek_aff,
            Bounds {
                lo: Some(edge),
                hi: Some(edge),
                equal: true,
            },
        )
    } else if m == 3 {
        let edge = Edge {
            value: Val::Int(c.seek_eq),
            inclusive: true,
        };
        IndexAccess::Bounded(
            IndexKey {
                column: c.seek_col0,
                coll: Collation::Binary,
                desc,
            },
            c.seek_aff,
            Bounds {
                lo: Some(edge),
                hi: Some(edge),
                equal: true,
            },
        )
    } else if m == 4 {
        let lo = if (fl & SF_HAS_LO) != 0 {
            Some(Edge {
                value: Val::Int(c.seek_lo),
                inclusive: (fl & SF_LO_INC) != 0,
            })
        } else {
            None
        };
        let hi = if (fl & SF_HAS_HI) != 0 {
            Some(Edge {
                value: Val::Int(c.seek_hi),
                inclusive: (fl & SF_HI_INC) != 0,
            })
        } else {
            None
        };
        IndexAccess::Bounded(
            IndexKey {
                column: c.seek_col0,
                coll: Collation::Binary,
                desc,
            },
            c.seek_aff,
            Bounds {
                lo,
                hi,
                equal: false,
            },
        )
    } else if m == 5 {
        let mut sp = CompositeSpec {
            eq_count: 1,
            has_range: (fl & SF_HAS_RANGE) != 0,
            like_byte: 0,
            eq_keys: [EMPTY_INDEX_KEY; 4],
            eq_affs: [Affinity::None; 4],
            eq_vals: [BoundVal::Lit(Val::Null); 4],
            range_key: EMPTY_INDEX_KEY,
            range_aff: Affinity::None,
            range_lo: None,
            range_hi: None,
        };
        sp.eq_keys[0] = IndexKey {
            column: c.seek_col0,
            coll: Collation::Binary,
            desc,
        };
        sp.eq_affs[0] = c.seek_aff;
        sp.eq_vals[0] = BoundVal::Lit(Val::Int(c.seek_eq));
        if sp.has_range {
            sp.range_key = IndexKey {
                column: c.seek_rng_col,
                coll: Collation::Binary,
                desc: (fl & SF_RNG_DESC) != 0,
            };
            sp.range_aff = c.seek_rng_aff;
            if (fl & SF_HAS_LO) != 0 {
                sp.range_lo = Some(KeyEdge {
                    value: BoundVal::Lit(Val::Int(c.seek_lo)),
                    inclusive: (fl & SF_LO_INC) != 0,
                });
            }
            if (fl & SF_HAS_HI) != 0 {
                sp.range_hi = Some(KeyEdge {
                    value: BoundVal::Lit(Val::Int(c.seek_hi)),
                    inclusive: (fl & SF_HI_INC) != 0,
                });
            }
        }
        IndexAccess::Composite(sp)
    } else if !c.seek_plan.is_empty() {
        return c.seek_plan[0];
    } else {
        IndexAccess::All
    };
    IndexPlan {
        tail: c.seek_tail,
        root: c.seek_root,
        unique_eq: c.seek_unique,
        arity: c.seek_arity,
        access,
        all_stripped: false,
    }
}

impl IndexCursor {
    pub fn open(p: &Pager, root: u32, seek: Option<IndexPlan>) -> IndexCursor {
        let mut c = IndexCursor {
            frames: Vec::new(),
            spare: Bytes::new(),
            next_page: Some(root),
            remaining: reachable_pages(p),
            scratch: Bytes::new(),
            rec: Rec {
                types: Vec::new(),
                offs: Vec::new(),
                body: 0,
            },
            borrowed: false,
            phase: 0,
            no_shortcut: false,
            has_seek: false,
            seek_mode: 0,
            seek_flags: 0,
            seek_unique: false,
            seek_aff: Affinity::None,
            seek_rng_aff: Affinity::None,
            seek_tail: IndexTail::Rowid,
            seek_root: 0,
            seek_arity: 0,
            seek_eq: 0,
            seek_lo: 0,
            seek_hi: 0,
            seek_t_off: 0,
            seek_t_len: 0,
            seek_col0: 0,
            seek_rng_col: 0,
            seek_plan: Vec::new(),
            exhausted: false,
            exhaust_depth: 0,
            exhaust_pgno: 0,
            exhaust_at: 0,
        };
        if let Some(pl) = seek {
            store_seek_plan(&mut c, &pl);
        }
        c
    }
}

impl IndexCursor {
    pub fn open_borrowed(p: &Pager, root: u32, seek: Option<IndexPlan>) -> IndexCursor {
        let mut c = IndexCursor::open(p, root, seek);
        c.borrowed = true;
        c
    }
}

#[cold]
pub fn release_frames_owned(c: &mut IndexCursor) {
    while !c.frames.is_empty() {
        if let Some(frame) = c.frames.pop().ok_or(NotFound {}).ok()
            && frame.bytes.capacity() > 0
        {
            c.spare = frame.bytes;
        }
    }
}

#[cold]
pub fn pop_frame_owned(c: &mut IndexCursor) -> Result<(), Error> {
    let Some(frame) = c.frames.pop().ok_or(NotFound {}).ok() else {
        return Err(Error::Corrupt);
    };
    if frame.bytes.capacity() > 0 {
        c.spare = frame.bytes;
    };
    Ok(())
}

#[inline]
pub fn release_frames(c: &mut IndexCursor) {
    let n = c.frames.len() as u64;
    for i in 0..n {
        if c.frames[i as usize].bytes.capacity() > 0 {
            release_frames_owned(c);
            return;
        }
    }
    c.frames.clear();
}

impl IndexCursor {
    /// Releases all pinned frames while retaining buffer capacity for reuse.
    pub fn park(&mut self) {
        if !self.frames.is_empty() {
            release_frames(self);
        }
        self.next_page = None;
        self.has_seek = false;
        self.seek_mode = 0;
        self.seek_unique = false;
        if !self.seek_plan.is_empty() {
            self.seek_plan.clear();
        }
        self.remaining = 0;
        self.phase = 0;
        self.no_shortcut = false;
        self.exhausted = false;
        if !self.scratch.is_empty() {
            self.scratch.clear();
        }
        if !self.rec.types.is_empty() {
            self.rec.types.clear();
        }
        if !self.rec.offs.is_empty() {
            self.rec.offs.clear();
        }
    }
}

impl IndexCursor {
    pub fn reopen(
        &mut self,
        p: &Pager,
        root: u32,
        seek: Option<IndexPlan>,
        borrowed: bool,
        phase: u8,
    ) {
        if !self.frames.is_empty() {
            release_frames(self);
        }
        if !self.scratch.is_empty() {
            self.scratch.clear();
        }
        if !self.rec.types.is_empty() {
            self.rec.types.clear();
        }
        if !self.rec.offs.is_empty() {
            self.rec.offs.clear();
        }
        self.next_page = Some(root);
        self.remaining = reachable_pages(p);
        if let Some(pl) = seek {
            store_seek_plan(self, &pl);
        } else {
            self.has_seek = false;
            self.seek_mode = 0;
            self.seek_unique = false;
            if !self.seek_plan.is_empty() {
                self.seek_plan.clear();
            }
        }
        self.borrowed = borrowed;
        self.phase = phase;
        self.no_shortcut = false;
        self.exhausted = false;
    }
}

impl IndexCursor {
    /// Resets the traversal budget for a new mutation epoch when the parked path
    /// stayed unchanged, since pages freed behind the cursor may be reused ahead.
    pub fn refresh_budget(&mut self, p: &Pager) {
        self.remaining = reachable_pages(p);
    }
}

impl IndexCursor {
    pub fn advance_phase(&mut self, p: &Pager, plan: &IndexPlan) -> bool {
        if self.phase != 0 || !has_second_phase(plan) {
            return false;
        }
        let borrowed = self.borrowed;
        let no_shortcut = self.no_shortcut;
        self.reopen(
            p,
            plan.root,
            Some(plan_for_phase_like(plan, 1)),
            borrowed,
            1,
        );
        self.no_shortcut = no_shortcut;
        true
    }
}

#[cold]
pub fn ensure_ticket_slow(
    p: &mut Pager,
    frame: &mut IndexFrame,
    hint: ReadHint,
) -> Result<Ticket, Error> {
    let t = fetch(p, PageId { raw: frame.pgno }, VisibilityAt::Current, hint)?;
    frame.ticket = Some(t);
    Ok(t)
}

#[inline(always)]
pub fn ensure_ticket(
    p: &mut Pager,
    frame: &mut IndexFrame,
    hint: ReadHint,
) -> Result<Ticket, Error> {
    if let Some(t) = frame.ticket {
        let slot = t.slot.raw as u64;
        if slot < p.pool.frames.len() as u64
            && let Some(f) = p.pool.frames[slot as usize]
            && f.incarnation.raw == t.incarnation.raw
            && f.content.raw == t.content.raw
            && f.tag.page.raw == t.tag.page.raw
            && version_eq(f.tag.version, t.tag.version)
        {
            return Ok(t);
        }
    }
    ensure_ticket_slow(p, frame, hint)
}

/// Copies a frame's page into the cursor's spare buffer.
pub fn take_page(p: &Pager, t: Ticket, spare: &mut Bytes) -> Result<Bytes, Error> {
    let mut bytes = std::mem::take(spare);
    bytes.clear();
    bytes.push_bytes(page_view(p, t)?);
    Ok(bytes)
}

#[cold]
pub fn index_page_layout_slow(page: &[u8]) -> Result<PageLayout, Error> {
    let h = page_layout(page, 0)?;
    if h.kind != PAGE_INTERIOR_INDEX && h.kind != PAGE_LEAF_INDEX {
        return Err(Error::Corrupt);
    }
    Ok(h)
}

#[inline(always)]
pub fn index_page_layout(page: &[u8]) -> Result<PageLayout, Error> {
    let u = page.len() as u64;
    if u >= MIN_USABLE_SIZE && u <= MAX_PAGE_SIZE {
        let w = load_u64_be(page, 0);
        let kind = (w >> 56) as u8;
        if (kind == PAGE_LEAF_INDEX || kind == PAGE_INTERIOR_INDEX) && (w & 0xff) <= 60 {
            let first: u64 = if kind == PAGE_INTERIOR_INDEX { 12 } else { 8 };
            let count = (w >> 24) & 0xffff;
            let start = (w >> 8) & 0xffff;
            let content: u64 = if start == 0 { MAX_PAGE_SIZE } else { start };
            if content <= u
                && first.wrapping_add(count << 1) <= content
                && (count << 2) <= u.wrapping_sub(content)
            {
                let mut fb = (w >> 40) & 0xffff;
                if fb == 0 {
                    return Ok(PageLayout {
                        kind,
                        first,
                        count,
                        content,
                    });
                }
                let (mut min_fb, mut fb_ok) = (content, true);
                while fb != 0 {
                    if fb < min_fb || fb.wrapping_add(4) > u {
                        fb_ok = false;
                        break;
                    }
                    let fw = load_u32_be(page, fb) as u64;
                    let sz = fw & 0xffff;
                    if sz < 4 || fb.wrapping_add(sz) > u {
                        fb_ok = false;
                        break;
                    }
                    min_fb = fb.wrapping_add(sz);
                    fb = fw >> 16;
                }
                if fb_ok {
                    return Ok(PageLayout {
                        kind,
                        first,
                        count,
                        content,
                    });
                }
            }
        }
    }
    index_page_layout_slow(page)
}

#[cold]
pub fn seek_fetch_miss(p: &mut Pager, pgno: u32) -> Result<Ticket, Error> {
    fetch(
        p,
        PageId { raw: pgno },
        VisibilityAt::Current,
        ReadHint::Seek,
    )
}

#[inline(always)]
pub fn seek_memo_gen_fast(p: &mut Pager) -> u64 {
    if p.edits.heads.count == 0 && matches!(p.phase, Phase::Snapshot) && p.edits.live.is_none() {
        let k = p.memo.key;
        if k.base == 2
            && matches!(p.snap.base, Base::Main)
            && k.snap.raw == p.snap.id.raw
            && k.main.raw == p.snap.main_epoch.raw
            && k.main_bytes == p.snap.main_bytes
        {
            let ext = extent_pages(p.snap.head);
            if k.extent == ext && k.visible == ext {
                return p.memo.gen_;
            }
        }
    }
    memo_gen(p)
}

#[inline(always)]
pub fn seek_fetch_ticket(p: &mut Pager, cur: u32, gen_: u64) -> Result<Ticket, Error> {
    if gen_ != 0 {
        let n = p.memo.pages.len() as u64;
        if n != 0 {
            let m = p.memo.pages[(cur as u64 & (n - 1)) as usize];
            if m.gen_ == gen_ && m.page == cur {
                let slot = m.slot as u64;
                if slot < p.pool.frames.len() as u64
                    && let Some(f) = p.pool.frames[slot as usize]
                    && f.incarnation.raw == m.incarnation.raw
                    && f.tag.page.raw == cur
                    && !matches!(f.tag.version, VersionKey::Private(_))
                {
                    count_request(p)?;
                    if frame_needs_touch(f.heat, ReadHint::Seek) {
                        touch_frame_slow(&mut p.pool, FrameId { raw: m.slot }, ReadHint::Seek);
                    }
                    return Ok(ticket_for(FrameId { raw: m.slot }, f));
                }
            }
        }
    }
    seek_fetch_miss(p, cur)
}

#[cold]
pub fn descend_spill(
    c: &mut IndexCursor,
    p: &mut Pager,
    t: Ticket,
    h: PageLayout,
    u: u64,
    at: &mut u64,
    hi: u64,
    lits: &[u8],
) -> Result<Bytes, Error> {
    let bytes = take_page(p, t, &mut c.spare)?;
    let plan = rebuild_seek_plan(c);
    let mut lo = *at;
    let mut end = hi;
    while lo < end {
        let mid: u64 = (lo + end) / 2;
        let (ord, _) = index_at(
            p,
            h,
            &bytes[..u as usize],
            mid,
            &plan,
            lits,
            &mut c.scratch,
            &mut c.rec,
        )?;
        if matches!(ord, Ordering::Less) {
            lo = mid + 1;
        } else {
            end = mid;
        }
    }
    *at = lo;
    Ok(bytes)
}

/// A bounded seek binary-searches each page on the borrowed frame by its leading
/// keys; the first probe whose key overflows copies the page and assembles.
pub fn descend(c: &mut IndexCursor, p: &mut Pager, pgno: u32, lits: &[u8]) -> Result<(), Error> {
    if c.frames.len() as u64 >= MAX_BTREE_DEPTH || c.remaining == 0 || pgno < 2 {
        return Err(Error::Corrupt);
    }
    if pgno as u64 > page_count(p) {
        return Err(Error::Truncated);
    }
    c.remaining -= 1;
    let hint = if c.has_seek {
        ReadHint::Seek
    } else {
        ReadHint::Scan
    };
    let t = fetch(p, PageId { raw: pgno }, VisibilityAt::Current, hint)?;
    let u = usable(p);
    let h = index_page_layout(&page_view(p, t)?[..u as usize])?;
    let branch = h.kind == PAGE_INTERIOR_INDEX;
    let mut bytes = Bytes::new();
    let mut at: u64 = 0;
    let mut hi = h.count;
    if c.has_seek && (c.seek_mode != 0 || !c.seek_plan.is_empty()) {
        let mut spill = false;
        let plan = rebuild_seek_plan(c);
        if !matches!(plan.access, IndexAccess::All) {
            {
                let page = &slot_bytes(&p.pool, t.slot)[..u as usize];
                while at < hi {
                    let mid: u64 = (at + hi) / 2;
                    let Some(ord) = index_cmp_local(h, page, mid, &plan.access, lits)? else {
                        spill = true;
                        break;
                    };
                    if matches!(ord, Ordering::Less) {
                        at = mid + 1;
                    } else {
                        hi = mid;
                    }
                }
            }
            if spill {
                bytes = descend_spill(c, p, t, h, u, &mut at, hi, lits)?;
            }
        }
    }
    c.frames.push(IndexFrame {
        pgno,
        ticket: Some(t),
        bytes,
        layout: h,
        at,
        child_next: branch,
    });
    c.next_page = None;
    Ok(())
}

// Packed page-search result: `lo | (hi << 16) | (tag << 32)`.
// Tags: 0 = Eq, 1 = Gt, 2 = End, 3 = Spill, 4 = Fallback, 5 = Unknown.
// Packed page meta: `count | (content << 16) | (first << 36) | (flags << 44)`.
#[inline(always)]
pub fn pack_meta(h: PageLayout, flags: u8) -> u64 {
    h.count | (h.content << 16) | (h.first << 36) | ((flags as u64) << 44)
}

#[inline(always)]
pub fn pack_res(lo: u64, hi: u64, tag: u64) -> u64 {
    lo | (hi << 16) | (tag << 32)
}

#[inline(always)]
pub fn max_local_1b(u: u64) -> u64 {
    if u >= 620 {
        127
    } else if u >= 120 {
        (u.wrapping_sub(12).wrapping_mul(64) / 255).wrapping_sub(23)
    } else {
        0
    }
}

#[inline(always)]
pub fn cmp_page_bin_short(
    page: &[u8],
    voff: u64,
    w: u64,
    target: &[u8],
    t0: u64,
    t_tail: u64,
) -> Ordering {
    let t_len = target.len() as u64;
    let n: u64 = if w < t_len { w } else { t_len };
    if n >= 8 {
        let xa = load_u64_be(page, voff);
        if xa != t0 {
            return if xa < t0 {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        if n <= 16 {
            let tail_off = n - 8;
            let ta = load_u64_be(page, voff + tail_off);
            let tb = if n == t_len {
                t_tail
            } else {
                load_u64_be(target, tail_off)
            };
            if ta != tb {
                return if ta < tb {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            return w.cmp(&t_len);
        }
        if n <= 24 {
            let ya = load_u64_be(page, voff + 8);
            let yb = load_u64_be(target, 8);
            if ya != yb {
                return if ya < yb {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            let tail_off = n - 8;
            let ta = load_u64_be(page, voff + tail_off);
            let tb = if n == t_len {
                t_tail
            } else {
                load_u64_be(target, tail_off)
            };
            if ta != tb {
                return if ta < tb {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            return w.cmp(&t_len);
        }
        return bytes_cmp_after8(&page[voff as usize..(voff + w) as usize], target);
    }
    if n >= 4 {
        let xa = load_u32_be(page, voff);
        let xb = load_u32_be(target, 0);
        if xa != xb {
            return if xa < xb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let tail_off = n - 4;
        let ta = load_u32_be(page, voff + tail_off);
        let tb = load_u32_be(target, tail_off);
        if ta != tb {
            return if ta < tb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        return w.cmp(&t_len);
    }
    let mut i: u64 = 0;
    while i < n {
        let x = page[(voff + i) as usize];
        let y = target[i as usize];
        if x != y {
            return x.cmp(&y);
        }
        i += 1;
    }
    w.cmp(&t_len)
}
