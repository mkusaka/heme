use crate::*;

/// Whether `e` (outside `.Agg` nodes, whose values are already finalized in
/// `row.aggs`) references only table columns present in `cols[0..count]`.
pub fn expr_only_cols(q: &Query, e: ExprId, cols: [u32; 8], count: u64, depth: u32) -> bool {
    if depth >= 64 {
        return false;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(_) | ExprKind::Truth(_) | ExprKind::Agg(_) => true,
        ExprKind::Win(_) => false,
        ExprKind::Col(ci) => key_col_index(cols, count, ci) >= 0,
        ExprKind::CmpCol(x) => key_col_index(cols, count, x.col) >= 0,
        ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            expr_only_cols(q, x, cols, count, depth + 1)
        }
        ExprKind::IsNull(x) => expr_only_cols(q, x.operand, cols, count, depth + 1),
        ExprKind::Bin(x) => {
            expr_only_cols(q, x.lhs, cols, count, depth + 1)
                && expr_only_cols(q, x.rhs, cols, count, depth + 1)
        }
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            expr_only_cols(q, a, cols, count, depth + 1)
                && expr_only_cols(q, b, cols, count, depth + 1)
        }
        ExprKind::Between(x) => {
            expr_only_cols(q, x.operand, cols, count, depth + 1)
                && expr_only_cols(q, x.lo, cols, count, depth + 1)
                && expr_only_cols(q, x.hi, cols, count, depth + 1)
        }
        ExprKind::Like(x) => {
            if !expr_only_cols(q, x.operand, cols, count, depth + 1)
                || !expr_only_cols(q, x.pattern, cols, count, depth + 1)
            {
                return false;
            }
            if let Some(esc) = x.escape {
                expr_only_cols(q, esc, cols, count, depth + 1)
            } else {
                true
            }
        }
        ExprKind::InList(x) => {
            if !expr_only_cols(q, x.operand, cols, count, depth + 1) {
                return false;
            }
            for k in 0..x.count as u64 {
                if !expr_only_cols(
                    q,
                    q.args[(x.first as u64 + k) as usize],
                    cols,
                    count,
                    depth + 1,
                ) {
                    return false;
                }
            }
            true
        }
        ExprKind::Call(x) => {
            for k in 0..x.count as u64 {
                if !expr_only_cols(
                    q,
                    q.args[(x.first as u64 + k) as usize],
                    cols,
                    count,
                    depth + 1,
                ) {
                    return false;
                }
            }
            true
        }
        ExprKind::Rowid
        | ExprKind::Star
        | ExprKind::Name(_)
        | ExprKind::Extension(_)
        | ExprKind::SetTest(_) => false,
    }
}

/// Enable skipping representative-row samples when every projected, `HAVING`, and
/// `ORDER BY` reference outside aggregates belongs to the `GROUP BY` columns:
/// - `ng == 1` (`KEY_ONLY_YES`): one non-numeric, non-virtual `BINARY` column;
///   only runtime `KEY_NULL` / `KEY_TEXT` groups skip `save_sample`.
/// - `2 <= ng <= KEY_ONLY_MAX_COLS` (`KEY_ONLY_MULTI`): bare non-rowid,
///   non-virtual `BINARY` columns with no `MIN`/`MAX` aggregate; groups whose
///   runtime key values contain no `Val.Real` skip `save_sample`.
pub fn init_key_only(q: &Query, t: TableRef<'_>, buckets: &mut Buckets) {
    buckets.key_only = KEY_ONLY_NO;
    let ng = q.group_by.len() as u64;
    if !q.needs_sample || has_win(q) || ng == 0 || ng > KEY_ONLY_MAX_COLS {
        return;
    }
    let mut cols = [0; 8];
    if ng == 1 {
        let g = q.group_by[0];
        if !matches!(expr_coll(q, g), Collation::Binary) {
            return;
        }
        let ExprKind::Col(gc) = q.exprs[gs_target(q, g).raw as usize].kind else {
            return;
        };
        if gc == ROWID_COL || is_rowid_col(t, gc) || gc as u64 >= t.cols.len() as u64 {
            return;
        }
        if t.cols[gc as usize].generated_virtual
            || matches!(
                t.cols[gc as usize].affinity,
                Affinity::Integer | Affinity::Real | Affinity::Numeric
            )
        {
            return;
        }
        cols[0] = gc;
    } else {
        for i in 0..q.agg_args.len() as u64 {
            if matches!(q.agg_args[i as usize].func, Aggregate::Min | Aggregate::Max) {
                return;
            }
        }
        for k in 0..ng {
            let g = q.group_by[k as usize];
            if !matches!(expr_coll(q, g), Collation::Binary) {
                return;
            }
            let ExprKind::Col(gc) = q.exprs[gs_target(q, g).raw as usize].kind else {
                return;
            };
            if gc == ROWID_COL || is_rowid_col(t, gc) || gc as u64 >= t.cols.len() as u64 {
                return;
            }
            if t.cols[gc as usize].generated_virtual {
                return;
            }
            cols[k as usize] = gc;
        }
    }
    for i in 0..q.cols.len() as u64 {
        if !expr_only_cols(q, q.cols[i as usize].expr, cols, ng, 0) {
            return;
        }
    }
    if let Some(e) = q.having
        && !expr_only_cols(q, e, cols, ng, 0)
    {
        return;
    }
    for i in 0..q.order.len() as u64 {
        if !expr_only_cols(q, q.order[i as usize].expr, cols, ng, 0) {
            return;
        }
    }
    buckets.key_cols = cols;
    buckets.key_col_count = ng as u8;
    if ng == 1 {
        buckets.key_col = cols[0];
        buckets.key_only = KEY_ONLY_YES;
    } else {
        buckets.key_only = KEY_ONLY_MULTI;
    }
}

/// Fast single-column BINARY TEXT/NULL key lookup directly from `row.types`/`offsets`.
/// Returns `.None` whenever the row is synthetic, short, or holds another storage class.
#[inline]
pub fn emit_single_text_key(
    q: &Query,
    row: &RowView<'_>,
    buckets: &mut Buckets,
) -> Result<Option<u64>, Error> {
    if row.missing || !row.values.is_empty() {
        return Ok(None);
    }
    let slot_i = row.table.cols[buckets.key_col as usize].slot;
    if slot_i < 0 {
        return Ok(None);
    }
    let slot = slot_i as u64;
    if slot >= row.types.len() as u64 {
        return Ok(None);
    }
    let serial = row.types[slot as usize];
    let off = row.offsets[slot as usize];
    if serial >= 13 && (serial & 1) == 1 {
        let w: u64 = (serial - 13) / 2;
        if off > row.payload.len() as u64
            || w > row.payload.len() as u64 - off
            || off > 4294967295
            || w > 4294967295
        {
            return Ok(None);
        }
        if w <= 55 {
            let mut kbuf = [0; 64];
            kbuf[0] = KEY_TEXT;
            store_u64_le(&mut kbuf, 1, w);
            if w > 0 {
                copy_small_key(&mut kbuf, 9, &row.payload[off as usize..(off + w) as usize]);
            }
            return Ok(Some(group_for_key_slice(
                q,
                &kbuf[..(9 + w) as usize],
                buckets,
            )?));
        }
        if w > MAX_RETAINED || 9 > MAX_RETAINED - w {
            return Err(Error::ResourceLimit);
        }
        buckets.key.clear();
        push_key_bytes(
            KEY_TEXT,
            &row.payload[off as usize..(off + w) as usize],
            &mut buckets.key,
        );
        return Ok(Some(group_for_key_grouped(q, buckets)?));
    }
    if serial == 0 && off <= row.payload.len() as u64 {
        let k1: [u8; 1] = [KEY_NULL];
        return Ok(Some(group_for_key_slice(q, &k1[..1], buckets)?));
    }
    Ok(None)
}

#[inline]
pub fn emit_agg_fast(
    q: &Query,
    row: &RowView<'_>,
    spec: AggArg,
    raw_row: bool,
    tmp: &mut Bytes,
    state: &mut AggState,
    aux: &mut AggAux,
    retained: &mut u64,
) -> Result<bool, Error> {
    let Some(ae) = spec.arg else {
        if matches!(spec.func, Aggregate::Count) {
            state.count += 1;
            return Ok(true);
        }
        return Ok(false);
    };
    if !matches!(
        spec.func,
        Aggregate::Count | Aggregate::Sum | Aggregate::Avg | Aggregate::Total
    ) {
        return Ok(false);
    }
    let target = gs_target(q, ae);
    if raw_row
        && let ExprKind::Col(ci) = q.exprs[target.raw as usize].kind
        && !is_rowid_col(row.table, ci)
        && (ci as u64) < row.table.cols.len() as u64
    {
        let col = &row.table.cols[ci as usize];
        if col.slot >= 0
            && (col.slot as u64) < row.types.len() as u64
            && !matches!(col.affinity, Affinity::Real)
        {
            let slot = col.slot as u64;
            let serial = row.types[slot as usize];
            let off = row.offsets[slot as usize];
            if serial == 0 && off <= row.payload.len() as u64 {
                return Ok(true);
            }
            if serial_is_int(serial) {
                let w = int_width(serial as u8);
                if off <= row.payload.len() as u64 && w <= row.payload.len() as u64 - off {
                    if matches!(spec.func, Aggregate::Count) {
                        state.count += 1;
                        return Ok(true);
                    }
                    if exact_term(state, page_int(row.payload, off, serial as u8)) {
                        state.count += 1;
                        return Ok(true);
                    }
                }
            }
        }
    }
    let v = eval_leaf(q, row, target, tmp)?;
    if matches!(v, Val::Null) {
        return Ok(true);
    }
    if matches!(spec.func, Aggregate::Count) {
        state.count += 1;
        return Ok(true);
    }
    if let Val::Int(iv) = v
        && exact_term(state, iv)
    {
        state.count += 1;
        return Ok(true);
    }
    let _ = add_agg(
        spec,
        v,
        Val::Null,
        row.buf(q, tmp),
        Collation::Binary,
        state,
        aux,
        retained,
    )?;
    Ok(true)
}

pub fn emit_group_aggs(
    q: &Query,
    row: &RowView<'_>,
    gi: u64,
    grouped: bool,
    raw_row: bool,
    tmp: &mut Bytes,
    buckets: &mut Buckets,
    sample: &mut bool,
) -> Result<(), Error> {
    let n_aggs = q.agg_args.len() as u64;
    let base: u64 = gi * n_aggs;
    for i in 0..n_aggs {
        let spec = q.agg_args[i as usize];
        if spec.filter.is_none() && spec.separator.is_none() && !spec.distinct {
            let handled = if grouped {
                emit_agg_fast(
                    q,
                    row,
                    spec,
                    raw_row,
                    tmp,
                    &mut buckets.aggs[(base + i) as usize],
                    &mut buckets.aux,
                    &mut buckets.retained,
                )?
            } else {
                emit_agg_fast(
                    q,
                    row,
                    spec,
                    raw_row,
                    tmp,
                    &mut buckets.groups[0].aggs[i as usize],
                    &mut buckets.aux,
                    &mut buckets.retained,
                )?
            };
            if handled {
                continue;
            }
        }
        if let Some(e) = spec.filter
            && !matches!(predicate(q, row, e, tmp)?, Tri::True)
        {
            continue;
        }
        let sep = if let Some(e) = spec.separator {
            eval_expr(q, row, e, tmp)?
        } else {
            Val::Null
        };
        let v = if let Some(e) = spec.arg {
            eval_expr(q, row, e, tmp)?
        } else {
            Val::Int(1)
        };
        let coll = if let Some(e) = spec.arg {
            expr_coll(q, e)
        } else {
            Collation::Binary
        };
        let won = if grouped {
            add_agg(
                spec,
                v,
                sep,
                row.buf(q, tmp),
                coll,
                &mut buckets.aggs[(base + i) as usize],
                &mut buckets.aux,
                &mut buckets.retained,
            )?
        } else {
            add_agg(
                spec,
                v,
                sep,
                row.buf(q, tmp),
                coll,
                &mut buckets.groups[0].aggs[i as usize],
                &mut buckets.aux,
                &mut buckets.retained,
            )?
        };
        if won && is_last_minmax_agg(q, i) {
            *sample = true;
        }
    }
    Ok(())
}

pub fn emit_group(
    q: &Query,
    row: &RowView<'_>,
    tmp: &mut Bytes,
    buckets: &mut Buckets,
) -> Result<(), Error> {
    if buckets.key_only == KEY_ONLY_UNKNOWN {
        if q.defer_key_err {
            buckets.key_only = KEY_ONLY_NO;
        } else {
            init_key_only(q, row.table, buckets);
        }
    }
    let tmp_mark = tmp.len() as u64;
    let mut defer_key = OwnedVal::Null;
    let has_defer_key = q.defer_key_err && q.group_by.len() == 1;
    if has_defer_key {
        let kv = eval_expr(q, row, q.group_by[0], tmp)?;
        if val_is_null(kv) {
            tmp.truncate(tmp_mark as usize);
            return Ok(());
        }
        defer_key = owned_of(kv, row.buf(q, tmp));
        tmp.truncate(tmp_mark as usize);
        if let Some(fe) = q.defer_filter {
            let fres = predicate(q, row, fe, tmp);
            tmp.truncate(tmp_mark as usize);
            match fres {
                Ok(Tri::True) => {}
                Ok(_) => return Ok(()),
                Err(err) => {
                    if !is_deferrable_sub_err(err) {
                        return Err(err);
                    }
                    record_poison_err(
                        &mut buckets.poison_errs,
                        &mut buckets.retained,
                        defer_key,
                        err,
                    )?;
                    return Ok(());
                }
            }
        }
    }
    let gi: u64;
    let mut all_exact = false;
    let mut single_fast_exact = false;
    if buckets.key_only == KEY_ONLY_YES
        && let Some(id) = emit_single_text_key(q, row, buckets)?
    {
        gi = id;
        single_fast_exact = true;
    } else {
        let (id, ex) = group_index_exact(q, row, tmp, buckets)?;
        gi = id;
        all_exact = ex;
    }
    let grouped = !q.group_by.is_empty();
    let mut sample = buckets.groups[gi as usize].missing;
    let raw_row = !row.missing && row.values.is_empty();
    if has_defer_key {
        let ares = emit_group_aggs(q, row, gi, grouped, raw_row, tmp, buckets, &mut sample);
        if let Err(err) = ares {
            tmp.truncate(tmp_mark as usize);
            if !is_deferrable_sub_err(err) {
                return Err(err);
            }
            record_poison_err(
                &mut buckets.poison_errs,
                &mut buckets.retained,
                defer_key,
                err,
            )?;
            return Ok(());
        }
    } else {
        emit_group_aggs(q, row, gi, grouped, raw_row, tmp, buckets, &mut sample)?;
    }
    if sample {
        buckets.groups[gi as usize].rowid = row.rowid;
        buckets.groups[gi as usize].missing = false;
        if q.needs_sample {
            let exact_key = if buckets.key_only == KEY_ONLY_YES {
                single_fast_exact
                    || (!buckets.key.is_empty()
                        && ((buckets.key[0] == KEY_NULL && buckets.key.len() == 1)
                            || (buckets.key[0] == KEY_TEXT && buckets.key.len() >= 9)))
            } else {
                buckets.key_only == KEY_ONLY_MULTI && all_exact
            };
            if exact_key {
                buckets.groups[gi as usize].sampled = false;
            } else {
                save_sample(row, gi, buckets)?;
                buckets.groups[gi as usize].sampled = true;
            }
        }
    };
    Ok(())
}

pub const GROUP_PACK_BITS: u64 = 24;

pub const GROUP_IDX_MASK: u64 = (1 << GROUP_PACK_BITS) - 1;

#[inline(always)]
pub fn group_key_body<'a>(arena: &'a [u8], offs: &'a [u32], i: u64) -> &'a [u8] {
    &arena[(offs[i as usize] as u64 + 9) as usize..offs[(i + 1) as usize] as u64 as usize]
}

#[inline(always)]
pub fn pack_key5(b: &[u8], d: u64) -> u64 {
    if d.wrapping_add(8) <= b.len() as u64 {
        return load_u64_le(b, d).swap_bytes() >> 24;
    }
    let mut v: u64 = 0;
    for k in 0..5u64 {
        let byte: u64 = if d.wrapping_add(k) < b.len() as u64 {
            b[d.wrapping_add(k) as usize] as u64
        } else {
            0
        };
        v = (v << 8) | byte;
    }
    v
}

pub fn ins_sort_text_run(arena: &[u8], offs: &[u32], packed: &mut Vec<u64>, lo: u64, hi: u64) {
    for i in (lo + 1)..hi {
        let cur = packed[i as usize];
        let cb = group_key_body(arena, offs, cur & GROUP_IDX_MASK);
        let mut j = i;
        while j > lo {
            let prev = packed[(j - 1) as usize];
            if matches!(
                cmp_bytes(cb, group_key_body(arena, offs, prev & GROUP_IDX_MASK)),
                Ordering::Less
            ) {
                packed[j as usize] = prev;
                j -= 1;
            } else {
                break;
            }
        }
        packed[j as usize] = cur;
    }
}

/// MSD radix sort on packed `(40-bit prefix, 24-bit group index)` entries,
/// skipping each run's shared prefix and finishing small runs via insertion sort.
pub fn radix_sort_text_run(
    arena: &[u8],
    offs: &[u32],
    packed: &mut Vec<u64>,
    lo: u64,
    hi: u64,
    d: u64,
    depth: u64,
) {
    if hi - lo <= 1 {
        return;
    }
    if hi - lo <= 32 {
        ins_sort_text_run(arena, offs, packed, lo, hi);
        return;
    }
    if depth >= 64 {
        let sub = &mut packed[lo as usize..hi as usize];
        sub.sort_unstable_by(|&a, &b| {
            cmp_bytes(
                group_key_body(arena, offs, a & GROUP_IDX_MASK),
                group_key_body(arena, offs, b & GROUP_IDX_MASK),
            )
        });
        return;
    }
    let first = group_key_body(arena, offs, packed[lo as usize] & GROUP_IDX_MASK);
    let mut lcp = first.len() as u64;
    for i in (lo + 1)..hi {
        let cur = group_key_body(arena, offs, packed[i as usize] & GROUP_IDX_MASK);
        let lim: u64 = if lcp < cur.len() as u64 {
            lcp
        } else {
            cur.len() as u64
        };
        if lim <= d {
            lcp = d;
            break;
        }
        lcp = d + common_prefix_len(
            &first[d as usize..lim as usize],
            &cur[d as usize..lim as usize],
        );
        if lcp <= d {
            break;
        }
    }
    for i in lo..hi {
        let idx: u64 = packed[i as usize] & GROUP_IDX_MASK;
        packed[i as usize] =
            (pack_key5(group_key_body(arena, offs, idx), lcp) << GROUP_PACK_BITS) | idx;
    }
    let sub = &mut packed[lo as usize..hi as usize];
    sort_u64(sub);
    let mut i = lo;
    while i < hi {
        let tag: u64 = packed[i as usize] >> GROUP_PACK_BITS;
        let mut j: u64 = i + 1;
        while j < hi && (packed[j as usize] >> GROUP_PACK_BITS) == tag {
            j += 1;
        }
        if j - i > 1 {
            let has_more = 'find_1: {
                for k in i..j {
                    if group_key_body(arena, offs, packed[k as usize] & GROUP_IDX_MASK).len() as u64
                        > lcp + 5
                    {
                        break 'find_1 true;
                    }
                }
                false
            };
            if has_more {
                radix_sort_text_run(arena, offs, packed, i, j, lcp + 5, depth + 1);
            } else {
                ins_sort_text_run(arena, offs, packed, i, j);
            }
        }
        i = j;
    }
}

pub fn order_matches_group(q: &Query) -> bool {
    if q.group_by.len() != 1 || q.order.len() != 1 {
        return false;
    }
    let g = q.group_by[0];
    let o = q.order[0].expr;
    if !matches!(expr_coll(q, g), Collation::Binary)
        || !matches!(expr_coll(q, o), Collation::Binary)
    {
        return false;
    }
    if g.raw == o.raw {
        return true;
    }
    let gk = q.exprs[gs_target(q, g).raw as usize].kind;
    let ok = q.exprs[gs_target(q, o).raw as usize].kind;
    match gk {
        ExprKind::Col(a) => match ok {
            ExprKind::Col(b) => a == b,
            _ => false,
        },
        _ => false,
    }
}

/// When a single BINARY TEXT/NULL `GROUP BY` feeds an unbounded matching `ORDER BY`,
/// emit groups in radix-sorted key order so downstream `sort_results` hits its linear
/// already-sorted check instead of sorting materialized `OutRow` records.
pub fn sorted_text_group_order(q: &Query, arena: &[u8], offs: &[u32]) -> Vec<u32> {
    let n = group_offs_len(offs);
    if n < 2 || n >= (1 << GROUP_PACK_BITS) || !order_matches_group(q) {
        return Vec::new();
    }
    let mut packed: Vec<u64> = Vec::new();
    let mut null_id: Option<u32> = None;
    for i in 0..n {
        let ks = offs[i as usize] as u64;
        let ke = offs[(i + 1) as usize] as u64;
        if ks > ke || ke > arena.len() as u64 {
            return Vec::new();
        }
        let kb = &arena[ks as usize..ke as usize];
        if kb.len() == 1 && kb[0] == KEY_NULL {
            if null_id.is_some() {
                return Vec::new();
            }
            null_id = Some(i as u32);
        } else if kb.len() >= 9 && kb[0] == KEY_TEXT {
            if packed.is_empty() {
                packed.reserve(n as usize);
            }
            packed.push(i);
        } else {
            return Vec::new();
        }
    }
    let m = packed.len() as u64;
    if m > 1 {
        radix_sort_text_run(arena, offs, &mut packed, 0, m, 0, 0);
    }
    let o = q.order[0];
    let null_first = match o.nulls {
        NullPlacement::First => true,
        NullPlacement::Last => false,
        NullPlacement::Native => !o.desc,
    };
    let mut out = Vec::with_capacity(n as usize);
    if null_first && let Some(ni) = null_id {
        out.push(ni);
    }
    if o.desc {
        for r in 0..m {
            out.push((packed[(m - 1 - r) as usize] & GROUP_IDX_MASK) as u32);
        }
    } else {
        for r in 0..m {
            out.push((packed[r as usize] & GROUP_IDX_MASK) as u32);
        }
    }
    if !null_first && let Some(ni) = null_id {
        out.push(ni);
    }
    out
}

/// Validate that `arena[ks..ke]` holds exactly `m` packed lossless key entries
/// (`KEY_NULL`, `KEY_INT`, `KEY_TEXT`, `KEY_BLOB`).
pub fn valid_multi_key(arena: &[u8], ks: u64, ke: u64, m: u64) -> bool {
    let mut at = ks;
    for _ in 0..m {
        if at >= ke {
            return false;
        }
        let tag = arena[at as usize];
        if tag == KEY_NULL {
            at += 1;
        } else if tag == KEY_INT {
            if ke - at < 9 {
                return false;
            }
            at += 9;
        } else if tag == KEY_TEXT || tag == KEY_BLOB {
            if ke - at < 9 {
                return false;
            }
            let n = load_u64_le(arena, at + 1);
            at += 9;
            if n > ke - at {
                return false;
            }
            at += n;
        } else {
            return false;
        }
    }
    at == ke
}

/// Decode `m` previously validated lossless key entries starting at `arena[ks]`
/// into `vals[0..m]`. `Text`/`Blob` offsets refer directly to `arena`.
#[inline]
pub fn decode_multi_key(arena: &[u8], ks: u64, m: u64, vals: &mut [Val; 8]) {
    let mut at = ks;
    for k in 0..m {
        let tag = arena[at as usize];
        if tag == KEY_NULL {
            vals[k as usize] = Val::Null;
            at += 1;
        } else if tag == KEY_INT {
            vals[k as usize] =
                Val::Int((load_u64_le(arena, at + 1) ^ 0x8000_0000_0000_0000) as i64);
            at += 9;
        } else {
            let n = load_u64_le(arena, at + 1);
            let off = (at + 9) as u32;
            let len = n as u32;
            vals[k as usize] = if tag == KEY_TEXT {
                Val::Text { off, len }
            } else {
                Val::Blob { off, len }
            };
            at += 9 + n;
        }
    }
}

/// Build direct column descriptors (`-(k + 1)` for group-key slot `k` in
/// `key_cols[0..key_count]`, `>= 0` for `.Agg(ai)`) when every projected column
/// is a bare key or aggregate ref.
pub fn build_fast_group_cols(
    q: &Query,
    key_cols: [u32; 8],
    key_count: u64,
    cols: &mut Vec<i64>,
) -> bool {
    cols.clear();
    cols.reserve(q.cols.len());
    for j in 0..q.cols.len() as u64 {
        match q.exprs[gs_target(q, q.cols[j as usize].expr).raw as usize].kind {
            ExprKind::Col(ci) => {
                let ki = key_col_index(key_cols, key_count, ci);
                if ki < 0 {
                    return false;
                }
                cols.push(-(ki + 1));
            }
            ExprKind::Agg(ai) => {
                if ai as u64 >= q.agg_args.len() as u64 {
                    return false;
                }
                cols.push(ai as i64);
            }
            _ => return false,
        }
    }
    true
}

#[inline]
pub fn push_fast_key_val(
    kv: Val,
    arena: &[u8],
    stepped: bool,
    mult: u64,
    data: &mut u64,
    out: &mut OutRow,
) -> Result<(), Error> {
    match kv {
        Val::Null => {
            account_proj_mult(stepped, 0, mult, data, &mut out.bytes)?;
            out.vals.push(OwnedVal::Null);
            Ok(())
        }
        Val::Int(iv) => {
            account_proj_mult(stepped, 0, mult, data, &mut out.bytes)?;
            out.vals.push(OwnedVal::Int(iv));
            Ok(())
        }
        Val::Text { off, len } => {
            let kn = len as u64;
            let ko = off as u64;
            account_proj_mult(stepped, kn, mult, data, &mut out.bytes)?;
            out.vals.push(OwnedVal::Text(own_bytes(
                &arena[ko as usize..(ko + kn) as usize],
            )));
            Ok(())
        }
        Val::Blob { off, len } => {
            let kn = len as u64;
            let ko = off as u64;
            account_proj_mult(stepped, kn, mult, data, &mut out.bytes)?;
            out.vals.push(OwnedVal::Blob(own_bytes(
                &arena[ko as usize..(ko + kn) as usize],
            )));
            Ok(())
        }
        _ => Err(Error::Corrupt),
    }
}

pub fn finish_groups(
    q: &Query,
    t: TableRef<'_>,
    buckets: &mut Buckets,
    results: &mut Results,
) -> Result<(), Error> {
    if buckets.groups.is_empty() && q.group_by.is_empty() {
        push_group(q, buckets);
    }
    let grouped = !q.group_by.is_empty();
    let n_aggs = q.agg_args.len() as u64;
    let n_groups = buckets.groups.len() as u64;
    let order = if grouped
        && results.cap == 0
        && !q.distinct
        && group_index_len(&buckets.index) == n_groups
    {
        sorted_text_group_order(q, &buckets.index.key_arena, &buckets.index.key_offs)
    } else {
        Vec::new()
    };
    let is_single_key = grouped && n_groups > 0 && buckets.key_only == KEY_ONLY_YES;
    let is_multi_key = grouped && n_groups > 0 && buckets.key_only == KEY_ONLY_MULTI;
    let use_keys = is_single_key || is_multi_key;
    let gc = buckets.key_col;
    let key_cols = buckets.key_cols;
    let key_m = buckets.key_col_count as u64;
    // Release scan-only hash slots before allocating projected output rows.
    // Unsampled key-only groups read encoded keys straight out of `key_arena`.
    let key_arena = if use_keys {
        std::mem::take(&mut buckets.index.key_arena)
    } else {
        buckets.index.key_arena = Bytes::new();
        Bytes::new()
    };
    let key_offs = if use_keys {
        let empty_offs: Vec<u32> = Vec::new();
        std::mem::replace(&mut buckets.index.key_offs, empty_offs)
    } else {
        buckets.index.key_offs = Vec::new();
        Vec::new()
    };
    buckets.index.slots = Vec::new();
    buckets.key = Bytes::new();
    buckets.aux.seen = Vec::new();
    let arena_v = &key_arena;
    let offs_v = &key_offs;
    let mut any_sampled = false;
    if use_keys {
        if offs_v.len() as u64 != n_groups + 1 {
            return Err(Error::Corrupt);
        }
        if is_multi_key && (key_m < 2 || key_m > KEY_ONLY_MAX_COLS) {
            return Err(Error::Corrupt);
        }
        let alen = arena_v.len() as u64;
        for i in 0..n_groups {
            if buckets.groups[i as usize].sampled {
                any_sampled = true;
            } else {
                let ks = offs_v[i as usize] as u64;
                let ke = offs_v[(i + 1) as usize] as u64;
                if ks > ke || ke > alen {
                    return Err(Error::Corrupt);
                }
                if is_multi_key {
                    if !valid_multi_key(arena_v, ks, ke, key_m) {
                        return Err(Error::Corrupt);
                    }
                } else {
                    let kl: u64 = ke - ks;
                    if !((kl == 1 && arena_v[ks as usize] == KEY_NULL)
                        || (kl >= 9 && arena_v[ks as usize] == KEY_TEXT))
                    {
                        return Err(Error::Corrupt);
                    }
                }
            }
        }
    }
    let mut tmp = std::mem::take(&mut buckets.aux.scratch);
    tmp.clear();
    ensure_order_aliases(q, t, results);
    if q.having.is_none() && !q.distinct && n_groups > 0 {
        let want: u64 = if results.cap > 0 {
            n_groups.min(results.cap)
        } else {
            n_groups
        };
        let max_rows: u64 = (MAX_RETAINED - results.retained) / 80;
        let reserve_n = want.min(max_rows);
        if reserve_n > results.rows.len() as u64 {
            results
                .rows
                .reserve((reserve_n - results.rows.len() as u64) as usize);
        }
    }
    let mut fast_cols: Vec<i64> = Vec::new();
    let use_fast = !q.defer_key_err
        && !has_win(q)
        && use_keys
        && !any_sampled
        && results.alias_all
        && results.cap == 0
        && !q.distinct
        && build_fast_group_cols(q, key_cols, key_m, &mut fast_cols);
    let all_scalar_aggs = 'find_2: {
        for a in 0..n_aggs {
            if !matches!(
                q.agg_args[a as usize].func,
                Aggregate::Count | Aggregate::Sum | Aggregate::Avg | Aggregate::Total
            ) {
                break 'find_2 false;
            }
        }
        true
    };
    let fast_scalar = use_fast && all_scalar_aggs && n_aggs <= 8 && q.having.is_none();
    let mut synth_vals = if use_keys && (!use_fast || q.having.is_some()) {
        vec![Val::Null; t.cols.len()]
    } else {
        Vec::new()
    };
    let ncols = q.cols.len() as u64;
    let has_order = order.len() as u64 == n_groups;
    let ord_v = &order;
    let fcols_v = &fast_cols;
    let mut syms = if fast_scalar {
        Vec::new()
    } else {
        Vec::with_capacity(n_aggs as usize)
    };
    let mut kvals = [Val::Null; 8];
    let mut svals = [Val::Null; 8];
    for pos in 0..n_groups {
        let i: u64 = if has_order {
            ord_v[pos as usize] as u64
        } else {
            pos
        };
        let unsampled = use_keys && !buckets.groups[i as usize].sampled;
        let mut key_is_null = false;
        let mut ko_u32: u32 = 0;
        let mut kl: u32 = 0;
        if unsampled {
            let ks = offs_v[i as usize] as u64;
            let ke = offs_v[(i + 1) as usize] as u64;
            if is_multi_key {
                decode_multi_key(arena_v, ks, key_m, &mut kvals);
            } else if ke - ks == 1 {
                key_is_null = true;
            } else {
                ko_u32 = (ks + 9) as u32;
                kl = (ke - ks - 9) as u32;
            }
        }
        if fast_scalar {
            let base: u64 = i * n_aggs;
            for a in 0..n_aggs {
                svals[a as usize] = scalar_group_result(
                    buckets.aggs[(base + a) as usize],
                    q.agg_args[a as usize].func,
                )?;
            }
            let mut out = OutRow {
                vals: Vec::with_capacity(ncols as usize),
                keys: Vec::new(),
                bytes: 80,
                ord: i,
                col0_json: false,
            };
            let mut data: u64 = 0;
            for j in 0..ncols {
                let tag = fcols_v[j as usize];
                let mult = results.col_mult[j as usize];
                if tag < 0 {
                    if is_multi_key {
                        push_fast_key_val(
                            kvals[(-tag - 1) as u64 as usize],
                            arena_v,
                            q.stepped,
                            mult,
                            &mut data,
                            &mut out,
                        )?;
                    } else if key_is_null {
                        account_proj_mult(q.stepped, 0, mult, &mut data, &mut out.bytes)?;
                        out.vals.push(OwnedVal::Null);
                    } else {
                        let kn = kl as u64;
                        let ko = ko_u32 as u64;
                        account_proj_mult(q.stepped, kn, mult, &mut data, &mut out.bytes)?;
                        out.vals.push(OwnedVal::Text(own_bytes(
                            &arena_v[ko as usize..(ko + kn) as usize],
                        )));
                    }
                } else {
                    let v = svals[tag as u64 as usize];
                    account_proj_mult(q.stepped, 0, mult, &mut data, &mut out.bytes)?;
                    out.vals.push(match v {
                        Val::Int(iv) => OwnedVal::Int(iv),
                        Val::Real(fv) => OwnedVal::Real(fv),
                        _ => OwnedVal::Null,
                    });
                }
            }
            charge(&mut results.retained, out.bytes)?;
            results.rows.push(out);
            if results.rows.len() as u64 > results.peak {
                results.peak = results.rows.len() as u64;
            }
            continue;
        }
        if q.defer_key_err && grouped && buckets.groups[i as usize].missing {
            continue;
        }
        tmp.clear();
        syms.clear();
        let mut group_failed = false;
        if grouped {
            let base: u64 = i * n_aggs;
            for a in 0..n_aggs {
                let ares = 'try_3: {
                    Ok(if all_scalar_aggs {
                        match scalar_group_result(
                            buckets.aggs[(base + a) as usize],
                            q.agg_args[a as usize].func,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        }
                    } else {
                        match group_result(
                            buckets.aggs[(base + a) as usize],
                            q.agg_args[a as usize].func,
                            &buckets.aux,
                            &mut tmp,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        }
                    })
                };
                match ares {
                    Ok(v) => syms.push(v),
                    Err(err) => {
                        if !q.defer_key_err || q.group_by.len() != 1 || !is_deferrable_sub_err(err)
                        {
                            return Err(err);
                        }
                        tmp.clear();
                        let ks_off = buckets.groups[i as usize].sample_off as u64;
                        let ks_len = buckets.groups[i as usize].sample_len as u64;
                        let kr_off = buckets.groups[i as usize].rec_off as u64;
                        let kr_len = buckets.groups[i as usize].rec_len as u64;
                        let kv_off = buckets.groups[i as usize].val_off as u64;
                        let kv_len = buckets.groups[i as usize].val_len as u64;
                        let krow = RowView {
                            table: t,
                            payload: &buckets.sample_bytes
                                [ks_off as usize..(ks_off + ks_len) as usize],
                            types: &(&buckets.sample_types)
                                [kr_off as usize..(kr_off + kr_len) as usize],
                            offsets: &(&buckets.sample_offs)
                                [kr_off as usize..(kr_off + kr_len) as usize],
                            rowid: buckets.groups[i as usize].rowid,
                            values: &(&buckets.sample_vals)
                                [kv_off as usize..(kv_off + kv_len) as usize],
                            aggs: &[],
                            missing: false,
                            sql: q.sql,
                            wins: None,
                        };
                        let kv = eval_expr(q, &krow, q.group_by[0], &mut tmp)?;
                        if !val_is_null(kv) {
                            let ko = owned_of(kv, krow.buf(q, &tmp));
                            record_poison_err(
                                &mut results.poison_errs,
                                &mut results.retained,
                                ko,
                                err,
                            )?;
                        }
                        group_failed = true;
                        break;
                    }
                }
            }
        } else {
            for a in 0..n_aggs {
                syms.push(group_result(
                    buckets.groups[i as usize].aggs[a as usize],
                    q.agg_args[a as usize].func,
                    &buckets.aux,
                    &mut tmp,
                )?);
            }
        }
        if group_failed {
            continue;
        }
        if use_fast {
            if let Some(he) = q.having {
                if is_multi_key {
                    for k in 0..key_m {
                        synth_vals[key_cols[k as usize] as u64 as usize] = kvals[k as usize];
                    }
                } else {
                    synth_vals[gc as u64 as usize] = if key_is_null {
                        Val::Null
                    } else {
                        Val::Text {
                            off: ko_u32,
                            len: kl,
                        }
                    };
                }
                let hrow = RowView {
                    table: t,
                    payload: arena_v,
                    types: &[],
                    offsets: &[],
                    rowid: buckets.groups[i as usize].rowid,
                    values: &synth_vals,
                    aggs: &syms,
                    missing: buckets.groups[i as usize].missing,
                    sql: q.sql,
                    wins: None,
                };
                if !matches!(predicate(q, &hrow, he, &mut tmp)?, Tri::True) {
                    continue;
                }
            }
            let mut out = OutRow {
                vals: Vec::with_capacity(ncols as usize),
                keys: Vec::new(),
                bytes: 80,
                ord: i,
                col0_json: false,
            };
            let mut data: u64 = 0;
            let abuf = Buf {
                row: b"",
                lits: &q.lits,
                agg: &tmp,
            };
            for j in 0..ncols {
                let tag = fcols_v[j as usize];
                let mult = results.col_mult[j as usize];
                if tag < 0 {
                    if is_multi_key {
                        push_fast_key_val(
                            kvals[(-tag - 1) as u64 as usize],
                            arena_v,
                            q.stepped,
                            mult,
                            &mut data,
                            &mut out,
                        )?;
                    } else if key_is_null {
                        account_proj_mult(q.stepped, 0, mult, &mut data, &mut out.bytes)?;
                        out.vals.push(OwnedVal::Null);
                    } else {
                        let kn = kl as u64;
                        let ko = ko_u32 as u64;
                        account_proj_mult(q.stepped, kn, mult, &mut data, &mut out.bytes)?;
                        out.vals.push(OwnedVal::Text(own_bytes(
                            &arena_v[ko as usize..(ko + kn) as usize],
                        )));
                    }
                } else {
                    let v = syms[tag as u64 as usize];
                    let vn = val_bytes(v, abuf).len() as u64;
                    account_proj_mult(q.stepped, vn, mult, &mut data, &mut out.bytes)?;
                    out.vals.push(owned_of(v, abuf));
                }
            }
            charge(&mut results.retained, out.bytes)?;
            results.rows.push(out);
            if results.rows.len() as u64 > results.peak {
                results.peak = results.rows.len() as u64;
            }
            continue;
        }
        let row = if unsampled {
            if is_multi_key {
                for k in 0..key_m {
                    synth_vals[key_cols[k as usize] as u64 as usize] = kvals[k as usize];
                }
            } else {
                synth_vals[gc as u64 as usize] = if key_is_null {
                    Val::Null
                } else {
                    Val::Text {
                        off: ko_u32,
                        len: kl,
                    }
                };
            }
            RowView {
                table: t,
                payload: arena_v,
                types: &[],
                offsets: &[],
                rowid: buckets.groups[i as usize].rowid,
                values: &synth_vals,
                aggs: &syms,
                missing: buckets.groups[i as usize].missing,
                sql: q.sql,
                wins: None,
            }
        } else {
            let s_off = buckets.groups[i as usize].sample_off as u64;
            let s_len = buckets.groups[i as usize].sample_len as u64;
            let r_off = buckets.groups[i as usize].rec_off as u64;
            let r_len = buckets.groups[i as usize].rec_len as u64;
            let v_off = buckets.groups[i as usize].val_off as u64;
            let v_len = buckets.groups[i as usize].val_len as u64;
            RowView {
                table: t,
                payload: &buckets.sample_bytes[s_off as usize..(s_off + s_len) as usize],
                types: &(&buckets.sample_types)[r_off as usize..(r_off + r_len) as usize],
                offsets: &(&buckets.sample_offs)[r_off as usize..(r_off + r_len) as usize],
                rowid: buckets.groups[i as usize].rowid,
                values: &(&buckets.sample_vals)[v_off as usize..(v_off + v_len) as usize],
                aggs: &syms,
                missing: buckets.groups[i as usize].missing,
                sql: q.sql,
                wins: None,
            }
        };
        if let Some(e) = q.having
            && !matches!(predicate(q, &row, e, &mut tmp)?, Tri::True)
        {
            continue;
        }
        if has_win(q) {
            win_push_row(&row, row.buf(q, &tmp), i, &mut results.win)?;
        } else {
            project(q, &row, i, &mut tmp, results)?;
        }
    }
    // Release aggregate and sample arenas before `sort_results` and `deliver` run;
    // keep `buckets.groups` length intact for `peak_rows` reporting.
    buckets.aggs = Vec::new();
    buckets.aux.texts = Vec::new();
    buckets.aux.bests = Vec::new();
    buckets.sample_bytes = Bytes::new();
    buckets.sample_types = Vec::new();
    buckets.sample_offs = Vec::new();
    buckets.sample_vals = Vec::new();
    if q.defer_key_err {
        for pe in buckets.poison_errs.iter() {
            charge(&mut results.retained, 48 + binding_bytes(&pe.key))?;
        }
        let empty_errs: Vec<KeyErr> = Vec::new();
        heme_rt::append_move(
            &mut results.poison_errs,
            std::mem::replace(&mut buckets.poison_errs, empty_errs),
        );
    };
    Ok(())
}
