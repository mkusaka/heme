use crate::*;

/// Statically monomorphized layout accessors for inline-prefix MSD radix sorting,
/// shared by `sort_results` (`OutRow` slices) and `topk` (flat `OrderRows`).
pub trait RadixSortOrder {
    fn chunk40_0(&self, idx: u64, coll: Collation, depth: u64) -> (u64, u64);
    fn cmp_term0_body(&self, ai: u64, bi: u64, pa: u64, pb: u64) -> Result<Ordering, Error>;
    fn cmp_tail(&self, a: IntSortSlot, b: IntSortSlot) -> Result<Ordering, Error>;
    fn cmp_tie(&self, a: IntSortSlot, b: IntSortSlot) -> Ordering;
}

/// Sorts with a comparison that may fail, and gives back its first error.
fn sort_unstable_or<T>(
    v: &mut [T],
    mut cmp: impl FnMut(&T, &T) -> Result<Ordering, Error>,
) -> Result<(), Error> {
    let mut failed = None;
    v.sort_unstable_by(|a, b| match cmp(a, b) {
        Ok(ord) => ord,
        Err(e) => {
            failed.get_or_insert(e);
            Ordering::Equal
        }
    });
    failed.map_or(Ok(()), Err)
}

#[inline]
pub fn compare_radix_slots<C: RadixSortOrder>(
    ctx: &C,
    desc0: bool,
    single: bool,
    a: IntSortSlot,
    b: IntSortSlot,
) -> Result<Ordering, Error> {
    if a.null_rank != b.null_rank {
        return Ok(a.null_rank.cmp(&b.null_rank));
    }
    if a.sort_key != b.sort_key {
        return Ok(a.sort_key.cmp(&b.sort_key));
    }
    if a.null_rank != 0 && a.null_rank != 4 {
        let pa = if desc0 {
            a.sort_key ^ u64::MAX
        } else {
            a.sort_key
        };
        let pb = if desc0 {
            b.sort_key ^ u64::MAX
        } else {
            b.sort_key
        };
        let ord = ctx.cmp_term0_body(a.idx as u64, b.idx as u64, pa, pb)?;
        if !matches!(ord, Ordering::Equal) {
            return Ok(ord);
        }
    }
    if !single {
        return ctx.cmp_tail(a, b);
    }
    Ok(ctx.cmp_tie(a, b))
}

/// Whether every entry in `packed[lo..hi]` equals `packed[lo]` on term 0.
pub fn run_all_eq_term0<C: RadixSortOrder>(
    ctx: &C,
    desc0: bool,
    meta: &[IntSortSlot],
    packed: &[u64],
    lo: u64,
    hi: u64,
) -> Result<bool, Error> {
    let i0 = packed[lo as usize] & PACK_IDX_MASK;
    let s0 = meta[i0 as usize];
    let ilast = packed[(hi - 1) as usize] & PACK_IDX_MASK;
    if meta[ilast as usize].sort_key != s0.sort_key {
        return Ok(false);
    }
    if s0.null_rank == 0 || s0.null_rank == 4 {
        return Ok(true);
    }
    let p_raw = if desc0 {
        s0.sort_key ^ u64::MAX
    } else {
        s0.sort_key
    };
    for i in (lo + 1)..hi {
        let ii = packed[i as usize] & PACK_IDX_MASK;
        if meta[ii as usize].sort_key != s0.sort_key {
            return Ok(false);
        }
        if !matches!(ctx.cmp_term0_body(i0, ii, p_raw, p_raw)?, Ordering::Equal) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn sort_packed_run<C: RadixSortOrder>(
    ctx: &C,
    desc0: bool,
    single: bool,
    ords_nd: bool,
    meta: &[IntSortSlot],
    packed: &mut Vec<u64>,
    lo: u64,
    hi: u64,
) -> Result<(), Error> {
    let len = hi - lo;
    if len <= 1 {
        return Ok(());
    }
    if len == 2 {
        let sa = meta[(packed[lo as usize] & PACK_IDX_MASK) as usize];
        let sb = meta[(packed[(lo + 1) as usize] & PACK_IDX_MASK) as usize];
        if matches!(
            compare_radix_slots(ctx, desc0, single, sb, sa)?,
            Ordering::Less
        ) {
            packed.swap(lo as usize, (lo + 1) as usize);
        }
        return Ok(());
    }
    if run_all_eq_term0(ctx, desc0, meta, packed, lo, hi)? {
        // Equal-bucket runs already have strictly ascending `idx` from radix sort.
        if single && ords_nd {
            return Ok(());
        }
        let run = &mut packed[lo as usize..hi as usize];
        if single {
            if len <= RUN_INSERT_MAX {
                for i in 1..len {
                    let cur = run[i as usize];
                    let sc = meta[(cur & PACK_IDX_MASK) as usize];
                    let mut j = i;
                    while j > 0
                        && matches!(
                            ctx.cmp_tie(sc, meta[(run[(j - 1) as usize] & PACK_IDX_MASK) as usize]),
                            Ordering::Less
                        )
                    {
                        run[j as usize] = run[(j - 1) as usize];
                        j -= 1;
                    }
                    run[j as usize] = cur;
                }
                return Ok(());
            }
            run.sort_unstable_by(|&pa, &pb| {
                ctx.cmp_tie(
                    meta[(pa & PACK_IDX_MASK) as usize],
                    meta[(pb & PACK_IDX_MASK) as usize],
                )
            });
            return Ok(());
        }
        if len <= RUN_INSERT_MAX {
            for i in 1..len {
                let cur = run[i as usize];
                let sc = meta[(cur & PACK_IDX_MASK) as usize];
                let mut j = i;
                while j > 0
                    && matches!(
                        ctx.cmp_tail(sc, meta[(run[(j - 1) as usize] & PACK_IDX_MASK) as usize])?,
                        Ordering::Less
                    )
                {
                    run[j as usize] = run[(j - 1) as usize];
                    j -= 1;
                }
                run[j as usize] = cur;
            }
            return Ok(());
        }
        return sort_unstable_or(run, |&pa, &pb| {
            ctx.cmp_tail(
                meta[(pa & PACK_IDX_MASK) as usize],
                meta[(pb & PACK_IDX_MASK) as usize],
            )
        });
    }
    let run = &mut packed[lo as usize..hi as usize];
    if len <= RUN_INSERT_MAX {
        for i in 1..len {
            let cur = run[i as usize];
            let sc = meta[(cur & PACK_IDX_MASK) as usize];
            let mut j = i;
            while j > 0
                && matches!(
                    compare_radix_slots(
                        ctx,
                        desc0,
                        single,
                        sc,
                        meta[(run[(j - 1) as usize] & PACK_IDX_MASK) as usize]
                    )?,
                    Ordering::Less
                )
            {
                run[j as usize] = run[(j - 1) as usize];
                j -= 1;
            }
            run[j as usize] = cur;
        }
        return Ok(());
    }
    sort_unstable_or(run, |&pa, &pb| {
        compare_radix_slots(
            ctx,
            desc0,
            single,
            meta[(pa & PACK_IDX_MASK) as usize],
            meta[(pb & PACK_IDX_MASK) as usize],
        )
    })
}

pub fn refine_bytes_run<C: RadixSortOrder>(
    ctx: &C,
    desc0: bool,
    coll0: Collation,
    single: bool,
    ords_nd: bool,
    is_text: bool,
    meta: &[IntSortSlot],
    packed: &mut Vec<u64>,
    lo0: u64,
    hi0: u64,
) -> Result<(), Error> {
    let mut s_lo = [0; 128];
    let mut s_hi = [0; 128];
    let mut s_depth = [0; 128];
    s_lo[0] = lo0;
    s_hi[0] = hi0;
    s_depth[0] = 5;
    let mut sp = 1u64;
    let eff_coll = if is_text { coll0 } else { Collation::Binary };
    let nocase = matches!(eff_coll, Collation::NoCase);
    while sp > 0 {
        sp -= 1;
        let lo = s_lo[sp as usize];
        let hi = s_hi[sp as usize];
        let mut depth = s_depth[sp as usize];
        let mut did_split = false;
        while depth <= MSD_MAX_DEPTH {
            let mut lo_b = u64::MAX;
            let mut hi_b = 0u64;
            let mut max_len = 0u64;
            for i in lo..hi {
                let idx = packed[i as usize] & PACK_IDX_MASK;
                let (chunk, elen) = ctx.chunk40_0(idx, eff_coll, depth);
                let key = if desc0 { chunk ^ CHUNK40_MASK } else { chunk };
                if key < lo_b {
                    lo_b = key;
                }
                if key > hi_b {
                    hi_b = key;
                }
                if elen > max_len {
                    max_len = elen;
                }
                packed[i as usize] = (key << PACK_IDX_BITS) | idx;
            }
            if lo_b == hi_b {
                let raw = if desc0 { lo_b ^ CHUNK40_MASK } else { lo_b };
                if max_len <= depth + 5 || (nocase && chunk40_has_zero(raw)) {
                    break;
                }
                depth += 5;
                continue;
            }
            let slice = &mut packed[lo as usize..hi as usize];
            sort_u64(slice);
            let mut rlo = lo;
            while rlo < hi {
                let rhi = next_packed_run(packed, rlo, hi);
                let rlen = rhi - rlo;
                if rlen > 1 {
                    let b = packed[rlo as usize] >> PACK_IDX_BITS;
                    let raw = if desc0 { b ^ CHUNK40_MASK } else { b };
                    let ended = nocase && chunk40_has_zero(raw);
                    if rlen >= MSD_RADIX_MIN
                        && depth + 5 <= MSD_MAX_DEPTH
                        && !ended
                        && sp < MSD_STACK_CAP
                    {
                        s_lo[sp as usize] = rlo;
                        s_hi[sp as usize] = rhi;
                        s_depth[sp as usize] = depth + 5;
                        sp += 1;
                    } else {
                        sort_packed_run(ctx, desc0, single, ords_nd, meta, packed, rlo, rhi)?;
                    }
                }
                rlo = rhi;
            }
            did_split = true;
            break;
        }
        if !did_split {
            sort_packed_run(ctx, desc0, single, ords_nd, meta, packed, lo, hi)?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct RadixSortOptions {
    pub desc0: bool,
    pub coll0: Collation,
    pub single: bool,
    pub ords_nd: bool,
}

/// Stably sort `entries` by inline-prefix MSD radix sort over term 0, refining
/// equal-bucket runs through `ctx`. Returns false when already sorted.
pub fn sort_radix_entries<C: RadixSortOrder>(
    ctx: &C,
    opts: RadixSortOptions,
    entries: &mut Vec<IntSortSlot>,
) -> Result<bool, Error> {
    let desc0 = opts.desc0;
    let coll0 = opts.coll0;
    let single = opts.single;
    let ords_nd = opts.ords_nd;
    let n = entries.len() as u64;
    let sorted = 'find_1: {
        for i in 1..n {
            if matches!(
                compare_radix_slots(
                    ctx,
                    desc0,
                    single,
                    entries[i as usize],
                    entries[(i - 1) as usize]
                )?,
                Ordering::Less
            ) {
                break 'find_1 false;
            }
        }
        true
    };
    if sorted {
        return Ok(false);
    }
    if n <= 1 << PACK_IDX_BITS {
        let mut packed = pack_radix_slots(entries);
        let meta: &[IntSortSlot] = &*entries;
        let mut lo = 0u64;
        while lo < n {
            let hi = next_packed_run(&packed, lo, n);
            let len = hi - lo;
            if len > 1 {
                let rank = packed[lo as usize] >> PACK_RANK_SHIFT;
                if !(single && ords_nd && (rank == 0 || rank == 4)) {
                    let is_text = rank == 2;
                    let raw0 = (if desc0 {
                        meta[(packed[lo as usize] & PACK_IDX_MASK) as usize].sort_key ^ u64::MAX
                    } else {
                        meta[(packed[lo as usize] & PACK_IDX_MASK) as usize].sort_key
                    }) >> 24;
                    if len >= MSD_RADIX_MIN
                        && rank_is_bytes(rank, desc0)
                        && !(is_text
                            && matches!(coll0, Collation::NoCase)
                            && chunk40_has_zero(raw0))
                    {
                        refine_bytes_run(
                            ctx,
                            desc0,
                            coll0,
                            single,
                            ords_nd,
                            is_text,
                            meta,
                            &mut packed,
                            lo,
                            hi,
                        )?;
                    } else {
                        sort_packed_run(ctx, desc0, single, ords_nd, meta, &mut packed, lo, hi)?;
                    }
                }
            }
            lo = hi;
        }
        scatter_packed_slots(&packed, &mut *entries);
    } else {
        sort_unstable_or(entries, |&a, &b| {
            compare_radix_slots(ctx, desc0, single, a, b)
        })?;
    }
    Ok(true)
}

#[derive(Debug)]
pub struct RowSortOrder<'a> {
    pub order: &'a [OrderKey],
    pub view: &'a [OutRow],
    pub aliases: &'a [i64],
    pub colls: &'a [Collation],
    pub o0: OrderKey,
    pub coll0: Collation,
    pub alias0: i64,
}

impl RadixSortOrder for RowSortOrder<'_> {
    #[inline]
    fn chunk40_0(&self, idx: u64, coll: Collation, depth: u64) -> (u64, u64) {
        row_chunk40_0(&self.view[idx as usize], self.alias0, coll, depth)
    }
    #[inline]
    fn cmp_term0_body(&self, ai: u64, bi: u64, pa: u64, pb: u64) -> Result<Ordering, Error> {
        Ok(compare_out_prefix_0(
            self.o0,
            self.coll0,
            &self.view[ai as usize],
            &self.view[bi as usize],
            self.alias0,
            pa,
            pb,
        ))
    }
    #[inline]
    fn cmp_tail(&self, a: IntSortSlot, b: IntSortSlot) -> Result<Ordering, Error> {
        let ai = a.idx as u64;
        let bi = b.idx as u64;
        for ti in 1..self.order.len() as u64 {
            let ord = compare_out_term_at(
                self.order[ti as usize],
                self.colls[ti as usize],
                &self.view[ai as usize],
                &self.view[bi as usize],
                ti,
                self.aliases[ti as usize],
            );
            if !matches!(ord, Ordering::Equal) {
                return Ok(ord);
            }
        }
        if a.ord != b.ord {
            return Ok(a.ord.cmp(&b.ord));
        }
        Ok(a.idx.cmp(&b.idx))
    }
    #[inline]
    fn cmp_tie(&self, a: IntSortSlot, b: IntSortSlot) -> Ordering {
        if a.ord != b.ord {
            return a.ord.cmp(&b.ord);
        }
        a.idx.cmp(&b.idx)
    }
}

/// Permute `rows` in place by chasing cycles of `slots[i].idx`.
pub fn permute_rows(rows: &mut Vec<OutRow>, slots: &mut Vec<IntSortSlot>) {
    let n = slots.len() as u64;
    for i in 0..n {
        if slots[i as usize].idx as u64 != i {
            let mut cur = i;
            loop {
                let next = slots[cur as usize].idx as u64;
                slots[cur as usize].idx = cur as u32;
                if next == i {
                    break;
                }
                rows.swap(cur as usize, next as usize);
                cur = next;
            }
        }
    }
}

/// Stably sort `rows` by `slots`, one per row in row order, and permute
/// `rows` in place by chasing cycles.
pub fn sort_by_slots(rows: &mut Vec<OutRow>, slots: &mut Vec<IntSortSlot>) {
    if !sort_slots(slots) {
        return;
    }
    permute_rows(rows, slots);
}

/// Stably sorts `rows` according to `q.order` and `OutRow.ord` tie-breaking.
/// Single-column BINARY `ORDER BY` whose keys are all `INTEGER` or `NULL`
/// uses `sort_by_slots`; other orders up to `u32::MAX` rows use inline-prefix
/// radix sorting over term 0 before permuting `rows` in place.
pub fn sort_results(q: &Query, rows: &mut Vec<OutRow>) -> Result<(), Error> {
    let n = rows.len() as u64;
    if n < 2 || q.order.is_empty() {
        return Ok(());
    }
    let o0 = q.order[0];
    let coll0 = expr_coll(q, o0.expr);
    if n <= u32::MAX as u64 && !matches!(coll0, Collation::Unknown) {
        let alias0: i64 = match order_alias_col(q, 0) {
            Some(j) => j as i64,
            None => -1,
        };
        if q.order.len() == 1 && matches!(coll0, Collation::Binary) {
            let mut entries = Vec::with_capacity(n as usize);
            for i in 0..n {
                let Some(key) = row_int_key0(&rows[i as usize], alias0) else {
                    break;
                };
                entries.push(int_slot(o0, key, rows[i as usize].ord, i));
            }
            if entries.len() as u64 == n {
                sort_by_slots(rows, &mut entries);
                return Ok(());
            }
        }
        let single = q.order.len() == 1;
        let mut aliases: Vec<i64> = Vec::new();
        let mut colls: Vec<Collation> = Vec::new();
        if !single {
            resolve_order_terms(q, &mut aliases, &mut colls);
        }
        let mut entries = Vec::with_capacity(n as usize);
        let mut ords_nd = true;
        for i in 0..n {
            if i > 0 && rows[i as usize].ord < rows[(i - 1) as usize].ord {
                ords_nd = false;
            }
            entries.push(row_owned_slot0(o0, coll0, &rows[i as usize], alias0, i));
        }
        let ctx = RowSortOrder {
            order: &q.order,
            view: rows,
            aliases: &aliases,
            colls: &colls,
            o0,
            coll0,
            alias0,
        };
        let opts = RadixSortOptions {
            desc0: o0.desc,
            coll0,
            single,
            ords_nd,
        };
        let moved = sort_radix_entries(&ctx, opts, &mut entries)?;
        if moved {
            permute_rows(rows, &mut entries);
        }
        return Ok(());
    }
    let mut aliases: Vec<i64> = Vec::new();
    let mut colls: Vec<Collation> = Vec::new();
    resolve_order_terms(q, &mut aliases, &mut colls);
    let order_v = &q.order;
    let aliases_v = &aliases;
    let colls_v = &colls;
    sort_rows_by(rows, |a: &OutRow, b: &OutRow| {
        order_cmp_cached(order_v, aliases_v, colls_v, a, b)
    });
    Ok(())
}

pub fn topk_cap(q: &Query) -> u64 {
    if q.order.is_empty() {
        return 0;
    }
    let Some(k) = q.limit else {
        return 0;
    };
    k + q.offset
}

/// An owned result row with no borrowed sort keys: the ordered fast path already
/// decided the order from unboxed keys, so only the projection values are retained.
pub fn bare_row() -> OutRow {
    OutRow {
        vals: Vec::new(),
        keys: Vec::new(),
        ord: 0,
        bytes: 80,
        col0_json: false,
    }
}

/// Account for one projected column of payload length `n`: enforce
/// `MAX_BUFFERED_RECORD` once when stepped, and charge `mult * (32 + n)`
/// (`mult >= 1`) against `MAX_RETAINED` to cover aliased ORDER BY slots.
#[inline]
pub fn account_proj_mult(
    stepped: bool,
    n: u64,
    mult: u64,
    data: &mut u64,
    row_bytes: &mut u64,
) -> Result<(), Error> {
    if stepped && n > MAX_BUFFERED_RECORD - *data {
        return Err(Error::ResourceLimit);
    }
    *data += n;
    let unit: u64 = 32 + n;
    if mult == 1 {
        charge(row_bytes, unit)
    } else {
        if unit > (MAX_RETAINED - *row_bytes) / mult {
            return Err(Error::ResourceLimit);
        }
        *row_bytes += unit * mult;
        Ok(())
    }
}

/// Evaluate one projected expression and apply standard projection accounting.
#[inline]
pub fn eval_proj_col(
    q: &Query,
    row: &RowView<'_>,
    expr: ExprId,
    tmp: &mut Bytes,
    mult: u64,
    data: &mut u64,
    row_bytes: &mut u64,
) -> Result<(Val, u64), Error> {
    let v = eval_expr(q, row, expr, tmp)?;
    let n = val_bytes(v, row.buf(q, tmp)).len() as u64;
    account_proj_mult(q.stepped, n, mult, data, row_bytes)?;
    Ok((v, n))
}

#[inline]
pub fn cmp_admit(q: &Query, r: &Results, a: &OutRow, b: &OutRow) -> Ordering {
    if r.alias_ready != 0 {
        order_cmp_cached(&q.order, &r.order_aliases, &r.order_colls, a, b)
    } else {
        order_cmp(q, a, b)
    }
}

/// Max-heap: the least desirable admitted row is always at position zero.
/// Both replacement and insertion take at most log2(limit + offset) swaps.
pub fn admit(q: &Query, r: &mut Results, row: OutRow) -> Result<(), Error> {
    let n = r.rows.len() as u64;
    if r.cap == 0 || n < r.cap {
        charge(&mut r.retained, row.bytes)?;
        r.rows.push(row);
        if n + 1 > r.peak {
            r.peak = n + 1;
        }
        if r.cap == 0 {
            return Ok(());
        }
        let mut child = n;
        while child != 0 {
            let parent: u64 = (child - 1) / 2;
            if !matches!(
                cmp_admit(q, r, &r.rows[parent as usize], &r.rows[child as usize]),
                Ordering::Less
            ) {
                break;
            }
            r.rows.swap(parent as usize, child as usize);
            child = parent;
        }
        return Ok(());
    }
    let next: u64 = r.retained - r.rows[0].bytes;
    if row.bytes > MAX_RETAINED - next {
        return Err(Error::ResourceLimit);
    }
    r.retained = next + row.bytes;
    r.rows[0] = row;
    let mut at: u64 = 0;
    while at * 2 + 1 < n {
        let mut child: u64 = at * 2 + 1;
        if child + 1 < n
            && matches!(
                cmp_admit(q, r, &r.rows[child as usize], &r.rows[(child + 1) as usize]),
                Ordering::Less
            )
        {
            child += 1;
        }
        if !matches!(
            cmp_admit(q, r, &r.rows[at as usize], &r.rows[child as usize]),
            Ordering::Less
        ) {
            break;
        }
        r.rows.swap(at as usize, child as usize);
        at = child;
    }
    Ok(())
}

#[inline]
pub fn order_term_cmp_coll(
    o: OrderKey,
    coll: Collation,
    x: Val,
    xbuf: Buf<'_>,
    y: &OwnedVal,
) -> Ordering {
    if let Val::Int(xi) = x
        && let OwnedVal::Int(yi) = y
    {
        return apply_dir(o.desc, xi.cmp(yi));
    }
    if let Some(ord) = order_nulls(
        o.nulls,
        o.desc,
        if val_is_null(x) {
            if owned_is_null(y) {
                NullPair::Both
            } else {
                NullPair::Left
            }
        } else if owned_is_null(y) {
            NullPair::Right
        } else {
            NullPair::Neither
        },
    ) {
        return ord;
    }
    apply_dir(o.desc, compare_val_owned(x, xbuf, y, coll))
}

#[inline]
pub fn beats_heap_top(
    q: &Query,
    r: &Results,
    row: &RowView<'_>,
    ordinal: u64,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    let worst = &r.rows[0];
    let has_keys = !worst.keys.is_empty();
    for i in 0..q.order.len() as u64 {
        let o = q.order[i as usize];
        let v = eval_expr(q, row, o.expr, tmp)?;
        let xbuf = row.buf(q, tmp);
        let coll = r.order_colls[i as usize];
        let ord = if has_keys {
            order_term_cmp_coll(o, coll, v, xbuf, &worst.keys[i as usize])
        } else {
            let a = r.order_aliases[i as usize];
            if a >= 0 {
                order_term_cmp_coll(o, coll, v, xbuf, &worst.vals[a as u64 as usize])
            } else {
                order_term_cmp_coll(o, coll, v, xbuf, &OwnedVal::Null)
            }
        };
        if matches!(ord, Ordering::Less) {
            return Ok(true);
        }
        if matches!(ord, Ordering::Greater) {
            return Ok(false);
        }
    }
    Ok(ordinal < worst.ord)
}

pub fn record_poison_err(
    errs: &mut Vec<KeyErr>,
    retained: &mut u64,
    key: OwnedVal,
    err: Error,
) -> Result<(), Error> {
    charge(retained, 48 + binding_bytes(&key))?;
    errs.push(KeyErr { key, err });
    Ok(())
}

pub fn record_proj_err(
    r: &mut Results,
    ncols: u64,
    ordinal: u64,
    key: OwnedVal,
    kbytes: u64,
    err: Error,
    poison: bool,
    skippable: bool,
) -> Result<(), Error> {
    if poison {
        record_poison_err(&mut r.poison_errs, &mut r.retained, key, err)?;
        return Ok(());
    }
    let mut bytes: u64 = 80;
    charge(&mut bytes, ncols * 32 + kbytes)?;
    let mut vals = Vec::with_capacity(ncols as usize);
    for _ in 0..(ncols - 1) {
        vals.push(OwnedVal::Null);
    }
    vals.push(key);
    charge(&mut r.retained, bytes + 24)?;
    r.row_errs.push(RowErr {
        ord: ordinal,
        err,
        skippable,
    });
    r.rows.push(OutRow {
        vals,
        keys: Vec::new(),
        ord: ordinal,
        bytes,
        col0_json: false,
    });
    if r.rows.len() as u64 > r.peak {
        r.peak = r.rows.len() as u64;
    };
    Ok(())
}

/// Admit one row for a decorrelated scalar subquery, deferring runtime errors
/// against the correlation key in the trailing projection column.
pub fn project_deferred(
    q: &Query,
    row: &RowView<'_>,
    ordinal: u64,
    tmp: &mut Bytes,
    r: &mut Results,
) -> Result<(), Error> {
    let tmp_mark = tmp.len() as u64;
    let ncols = q.cols.len() as u64;
    if ncols == 0 {
        return Err(Error::Corrupt);
    }
    let key_idx: u64 = ncols - 1;
    let kv = eval_expr(q, row, q.cols[key_idx as usize].expr, tmp)?;
    if val_is_null(kv) {
        tmp.truncate(tmp_mark as usize);
        return Ok(());
    }
    let kbuf = row.buf(q, tmp);
    let kbytes = val_bytes(kv, kbuf).len() as u64;
    let key_owned = owned_of(kv, kbuf);
    tmp.truncate(tmp_mark as usize);
    let poison_mode = !q.order.is_empty() || q.has_agg;
    if !q.has_agg
        && let Some(fe) = q.defer_filter
    {
        let fres = predicate(q, row, fe, tmp);
        tmp.truncate(tmp_mark as usize);
        match fres {
            Ok(Tri::True) => {}
            Ok(_) => return Ok(()),
            Err(err) => {
                if !is_deferrable_sub_err(err) {
                    return Err(err);
                }
                record_proj_err(
                    r,
                    ncols,
                    ordinal,
                    key_owned,
                    kbytes,
                    err,
                    poison_mode,
                    false,
                )?;
                return Ok(());
            }
        }
    }
    let alias_all = r.alias_all;
    let mut out = OutRow {
        vals: Vec::with_capacity(ncols as usize),
        keys: if alias_all {
            Vec::new()
        } else {
            Vec::with_capacity(q.order.len())
        },
        bytes: 80,
        ord: ordinal,
        col0_json: false,
    };
    if !alias_all {
        for &term in q.order.iter() {
            let ores = eval_expr(q, row, term.expr, tmp);
            let v = match ores {
                Ok(v) => v,
                Err(err) => {
                    tmp.truncate(tmp_mark as usize);
                    if !is_deferrable_sub_err(err) {
                        return Err(err);
                    }
                    record_proj_err(r, ncols, ordinal, key_owned, kbytes, err, true, false)?;
                    return Ok(());
                }
            };
            let buf = row.buf(q, tmp);
            charge(&mut out.bytes, 32 + val_bytes(v, buf).len() as u64)?;
            out.keys.push(owned_of(v, buf));
        }
    }
    if q.distinct {
        r.key_buf.clear();
    }
    let mut data: u64 = 0;
    for j in 0..key_idx {
        let ce = q.cols[j as usize].expr;
        let mult: u64 = if alias_all { r.col_mult[j as usize] } else { 1 };
        let pres = eval_proj_col(q, row, ce, tmp, mult, &mut data, &mut out.bytes);
        let v = match pres {
            Ok(pair) => pair.0,
            Err(err) => {
                tmp.truncate(tmp_mark as usize);
                if !is_deferrable_sub_err(err) {
                    return Err(err);
                }
                record_proj_err(
                    r,
                    ncols,
                    ordinal,
                    key_owned,
                    kbytes,
                    err,
                    poison_mode,
                    !poison_mode,
                )?;
                return Ok(());
            }
        };
        let buf = row.buf(q, tmp);
        if q.distinct {
            append_key(v, buf, expr_coll(q, ce), &mut r.key_buf);
        }
        if j == 0 && preserves_col0_json(q, row.table, ce, v) {
            out.col0_json = true;
        }
        out.vals.push(owned_of(v, buf));
    }
    let kmult: u64 = if alias_all {
        r.col_mult[key_idx as usize]
    } else {
        1
    };
    account_proj_mult(q.stepped, kbytes, kmult, &mut data, &mut out.bytes)?;
    if q.distinct {
        let key_slice = match &key_owned {
            OwnedVal::Text(s) => s,
            OwnedVal::Blob(s) => s,
            _ => &b""[..],
        };
        append_key(
            owned_ref(&key_owned, 0, BytesIn::Literals),
            Buf {
                row: b"",
                lits: key_slice,
                agg: b"",
            },
            expr_coll(q, q.cols[key_idx as usize].expr),
            &mut r.key_buf,
        );
    }
    out.vals.push(key_owned);
    tmp.truncate(tmp_mark as usize);
    if q.distinct {
        if r.distinct
            .index_of_slice_opt(&r.key_buf)
            .ok_or(NotFound {})
            .ok()
            .is_some()
        {
            return Ok(());
        }
        {
            let n = r.key_buf.len() as u64 + 64;
            charge(&mut r.retained, n)
        }?;
        {
            let k = own_bytes(&r.key_buf);
            r.distinct.insert(k, 1)
        };
    }
    admit(q, r, out)
}

/// One admission path for scan rows, groups and subquery results. Compare keys
/// before copying wide projections. Equal keys retain input order even for DESC.
pub fn project(
    q: &Query,
    row: &RowView<'_>,
    ordinal: u64,
    tmp: &mut Bytes,
    r: &mut Results,
) -> Result<(), Error> {
    if r.alias_ready == 0 {
        ensure_order_aliases(q, row.table, r);
    }
    if q.defer_key_err {
        project_deferred(q, row, ordinal, tmp, r)?;
        return Ok(());
    }
    let tmp_mark = tmp.len() as u64;
    if !q.distinct && r.cap > 0 && r.rows.len() as u64 == r.cap {
        if !beats_heap_top(q, r, row, ordinal, tmp)? {
            return Ok(());
        }
        tmp.truncate(tmp_mark as usize);
    }
    let alias_all = r.alias_all;
    let mut out = OutRow {
        vals: Vec::new(),
        keys: if alias_all {
            Vec::new()
        } else {
            Vec::with_capacity(q.order.len())
        },
        bytes: 80,
        ord: ordinal,
        col0_json: false,
    };
    let mut loses = false;
    if alias_all {
        // Aliased ORDER BY terms are charged from their projected column values
        // below without re-evaluating them. DISTINCT owns the first representative
        // even if its sort key loses the heap comparison.
        if q.distinct && r.cap > 0 && r.rows.len() as u64 == r.cap {
            loses = !beats_heap_top(q, r, row, ordinal, tmp)?;
            tmp.truncate(tmp_mark as usize);
        }
    } else {
        for &term in q.order.iter() {
            let v = eval_expr(q, row, term.expr, tmp)?;
            let buf = row.buf(q, tmp);
            charge(&mut out.bytes, 32 + val_bytes(v, buf).len() as u64)?;
            out.keys.push(owned_of(v, buf));
        }
        loses = r.cap > 0
            && r.rows.len() as u64 == r.cap
            && !matches!(cmp_admit(q, r, &out, &r.rows[0]), Ordering::Less);
    }
    if loses && !q.distinct {
        return Ok(());
    }
    if !loses {
        // Every retained row has this array, and `reserve` would make room for four values.
        out.vals.reserve_exact(q.cols.len());
    }
    if q.distinct {
        r.key_buf.clear();
    }
    let mut data = 0u64;
    for j in 0..q.cols.len() as u64 {
        let ce = q.cols[j as usize].expr;
        let mult = if alias_all { r.col_mult[j as usize] } else { 1 };
        let (v, _) = eval_proj_col(q, row, ce, tmp, mult, &mut data, &mut out.bytes)?;
        let buf = row.buf(q, tmp);
        if q.distinct {
            append_key(v, buf, expr_coll(q, ce), &mut r.key_buf);
        }
        if !loses {
            if j == 0 && preserves_col0_json(q, row.table, ce, v) {
                out.col0_json = true;
            }
            out.vals.push(owned_of(v, buf));
        }
    }
    if q.distinct {
        if r.distinct
            .index_of_slice_opt(&r.key_buf)
            .ok_or(NotFound {})
            .ok()
            .is_some()
        {
            return Ok(());
        }
        {
            let n = r.key_buf.len() as u64 + 64;
            charge(&mut r.retained, n)
        }?;
        {
            let k = own_bytes(&r.key_buf);
            r.distinct.insert(k, 1)
        };
    }
    if !loses {
        admit(q, r, out)?;
    };
    Ok(())
}
