use crate::*;

pub fn append_probe_val_capped(
    v: Val,
    row_bytes: &[u8],
    cap: u64,
    key_buf: &mut Bytes,
) -> Result<Option<Val>, Error> {
    match v {
        Val::Null => Ok(None),
        Val::Int(n) => Ok(Some(Val::Int(n))),
        Val::Real(f) => {
            if f.is_nan() {
                Ok(None)
            } else {
                Ok(Some(Val::Real(f)))
            }
        }
        _ => {
            let buf = Buf {
                row: row_bytes,
                lits: b"",
                agg: b"",
            };
            let data = val_bytes(v, buf);
            let off = key_buf.len() as u64;
            if data.len() as u64 > cap || off > cap - data.len() as u64 {
                return Err(Error::ResourceLimit);
            }
            key_buf.push_bytes(data);
            Ok(Some(byte_value(
                is_text(v),
                off as u32,
                data.len() as u64 as u32,
                BytesIn::Literals,
            )))
        }
    }
}

pub fn load_rowid_state(
    p: &mut Pager,
    table: &Table,
    sscan: &SourceScan,
    target: i64,
    start: u64,
    ps: &mut ProbeState,
    tuple: &mut Tuple,
) -> Result<bool, Error> {
    load_rowid_fast(p, table, sscan, target, start, false, ps, tuple)
}

pub fn step_probe_index(
    p: &mut Pager,
    plan: &IndexPlan,
    table: &Table,
    sscan: &SourceScan,
    start: u64,
    primary: &Vec<IndexKey>,
    slots: &[u64],
    ps: &mut ProbeState,
    tuple: &mut Tuple,
) -> Result<bool, Error> {
    step_index_to_tuple(
        p,
        &mut ps.ic,
        plan,
        &ps.key_buf,
        table,
        sscan,
        start,
        primary,
        slots,
        &mut ps.target,
        &mut ps.buf,
        &mut ps.cpage,
        tuple,
        &mut ps.cell_tmp,
    )
}

/// Decode one compact 2-integer `PAGE_LEAF_INDEX` cell (`[len, 3, t0, t1, key, rowid]`)
/// at slot `at`. Caller guarantees `seek_page_valid_bounds(u, first, content, count)`
/// with `u == page.len()` and `at < count`. Because `t0` and `t1` are SQLite integer
/// serial types, `total = 3 + w0 + w1 <= 19 <= max_local_1b(MIN_USABLE_SIZE)` (94),
/// so a matching cell is always a 1-byte-length local record.
#[inline(always)]
pub fn read_arity1_int_cell_at(
    page: &[u8],
    u: u64,
    first: u64,
    content: u64,
    at: u64,
) -> (bool, i64, i64) {
    let off = load_u16_be(page, first.wrapping_add(at << 1)) as u64;
    if off < content || off > u.wrapping_sub(4) {
        return (false, 0, 0);
    }
    let hdr = load_u32_le(page, off);
    let b0 = (hdr & 0xff) as u64;
    let hlen = (hdr >> 8) & 0xff;
    let t0 = ((hdr >> 16) & 0xff) as u8;
    let t1 = ((hdr >> 24) & 0xff) as u8;
    if hlen != 3 || !serial_is_int(t0 as u64) || !serial_is_int(t1 as u64) {
        return (false, 0, 0);
    }
    let w0 = int_w(t0);
    let w1 = int_w(t1);
    let total = 3u64.wrapping_add(w0).wrapping_add(w1);
    let start = off.wrapping_add(1);
    if b0 != total || total > u.wrapping_sub(start) {
        return (false, 0, 0);
    }
    let at0 = start.wrapping_add(3);
    let at1 = at0.wrapping_add(w0);
    if at1 <= u.wrapping_sub(8) {
        (
            true,
            fast_page_int8(page, at0, t0),
            fast_page_int8(page, at1, t1),
        )
    } else {
        (
            true,
            fast_page_int_short(page, u, at0, t0),
            fast_page_int_short(page, u, at1, t1),
        )
    }
}

#[inline]
pub fn read_arity1_int_cell(page: &[u8], h: PageLayout, at: u64) -> (bool, i64, i64) {
    let u = page.len() as u64;
    if !seek_page_valid_bounds(u, h.first, h.content, h.count) || at >= h.count {
        return (false, 0, 0);
    }
    read_arity1_int_cell_at(page, u, h.first, h.content, at)
}

/// Leaf-only branchless unique equality lookup for arity-1 integer-key,
/// integer-rowid index cells with 1-byte payload length and 3-byte header.
/// Returns `1` on hit (writing the trailing rowid to `out_rid`), `0` on a
/// proven in-leaf miss (strictly before `hi < count`), or `-1` to fall back.
pub fn seek_page_int_eq_arity1(
    page: &[u8],
    h: PageLayout,
    desc: bool,
    ei: i64,
    out_rid: &mut i64,
) -> i64 {
    let u = page.len() as u64;
    if u < MIN_USABLE_SIZE || u > MAX_PAGE_SIZE || h.kind != PAGE_LEAF_INDEX || h.count == 0 {
        return -1;
    }
    if h.first < 8
        || h.content > u
        || h.first > h.content
        || h.count > (h.content.wrapping_sub(h.first) >> 1u64)
    {
        return -1;
    }
    let max_local = max_local_1b(u);
    let mut lo = 0u64;
    let mut hi = h.count;
    let mut hi_ord = 2u64;
    while lo < hi {
        let mid = lo.wrapping_add(hi) >> 1u64;
        let off = load_u16_be(page, h.first.wrapping_add(mid << 1u64)) as u64;
        if off < h.content || off > u.wrapping_sub(4) {
            return -1;
        }
        let b0 = page[off as usize];
        if b0 < 3 || b0 >= 0x80 {
            return -1;
        }
        let total = b0 as u64;
        let start = off.wrapping_add(1);
        if total > max_local || total > u.wrapping_sub(start) || page[start as usize] != 3 {
            return -1;
        }
        let t0 = page[start.wrapping_add(1) as usize];
        let t1 = page[start.wrapping_add(2) as usize];
        if t0 < 1 || t0 > 9 || t0 == 7 || t1 < 1 || t1 > 9 || t1 == 7 {
            return -1;
        }
        let w0 = serial_width_1b(t0);
        let w1 = serial_width_1b(t1);
        if 3u64.wrapping_add(w0).wrapping_add(w1) != total {
            return -1;
        }
        let v0 = page_int_inline(page, start.wrapping_add(3), t0, w0);
        let is_eq = v0 == ei;
        let go_right = !is_eq && ((v0 < ei) != desc);
        lo = if go_right { mid.wrapping_add(1) } else { lo };
        hi = if go_right { hi } else { mid };
        hi_ord = if go_right {
            hi_ord
        } else if is_eq {
            0
        } else {
            1
        };
    }
    if hi_ord == 0 {
        if lo >= h.count {
            return -1;
        }
        let off = load_u16_be(page, h.first.wrapping_add(lo << 1u64)) as u64;
        if off < h.content || off > u.wrapping_sub(4) {
            return -1;
        }
        let start = off.wrapping_add(1);
        let t0 = page[start.wrapping_add(1) as usize];
        let t1 = page[start.wrapping_add(2) as usize];
        let w0 = serial_width_1b(t0);
        let w1 = serial_width_1b(t1);
        let roff = start.wrapping_add(3).wrapping_add(w0);
        if t1 < 1 || t1 > 9 || t1 == 7 || roff > u || w1 > u.wrapping_sub(roff) {
            return -1;
        }
        *out_rid = page_int_inline(page, roff, t1, w1);
        return 1;
    }
    if hi_ord == 1 {
        return 0;
    }
    -1
}

/// Descends a single-key rowid-tail secondary index directly on borrowed pool
/// frames without pushing `IndexFrame`s. Returns `0..=8` matching rowids in
/// `out` when the entire matching range is strictly contained on one leaf (or
/// the single match of a unique equality lookup), or `-1` to fall back to
/// `IndexCursor`.
pub fn scan_index_int_leaf_fast(
    p: &mut Pager,
    root: u32,
    mode: IdxScanMode,
    lo_v: i64,
    hi_v: i64,
    tuple: &Tuple,
    out: &mut [i64; 8],
) -> Result<i64, Error> {
    let gen_ = tuple.memo_gen;
    if gen_ == 0 || p.memo.gen_ != gen_ || lo_v > hi_v {
        return Ok(-1);
    }
    let u = tuple.usable;
    if u < MIN_USABLE_SIZE || u > MAX_PAGE_SIZE {
        return Ok(-1);
    }
    let max_pg = tuple.max_pg;
    let mut remaining = tuple.reachable;
    let desc = matches!(mode, IdxScanMode::RangeDesc | IdxScanMode::UniqueEqDesc);
    let unique_eq = matches!(mode, IdxScanMode::UniqueEqAsc | IdxScanMode::UniqueEqDesc);
    let is_eq = lo_v == hi_v;
    let fl: u8 = (if desc { SF_DESC } else { 0 })
        | (if is_eq {
            0
        } else {
            SF_HAS_LO | SF_LO_INC | SF_HAS_HI | SF_HI_INC
        });
    let mut cur = root;
    for _ in 0..MAX_BTREE_DEPTH {
        if remaining == 0 || cur < 2 || cur as u64 > max_pg {
            return Ok(-1);
        }
        remaining = remaining.wrapping_sub(1);
        let mut slot: u32 = memo_slot_fast(p, cur, gen_)?;
        if slot == EMPTY_SLOT {
            slot = seek_fetch_ticket(p, cur, gen_)?.slot.raw;
        }
        let mut step_next: u32 = 0;
        let mut done_res: i64 = -2;
        {
            let page = &p.pool.slabs[slot as u64 as usize][..u as usize];
            let h = index_page_layout(page)?;
            let branch = h.kind == PAGE_INTERIOR_INDEX;
            if !branch && h.kind != PAGE_LEAF_INDEX {
                done_res = -1;
            } else if !branch && is_eq && unique_eq {
                let mut rid = 0i64;
                done_res = seek_page_int_eq_arity1(page, h, desc, lo_v, &mut rid);
                if done_res == 1 {
                    out[0] = rid;
                }
            } else {
                let meta = pack_meta(h, fl);
                let packed: u64 = if is_eq {
                    seek_page_int_eq(page, meta, lo_v)
                } else {
                    seek_page_int_range(page, meta, lo_v, hi_v)
                };
                let at: u64 = packed & 0xffff;
                let tag: u64 = packed >> 32;
                if tag >= 3 {
                    done_res = -1;
                } else if branch {
                    if tag == 0 {
                        done_res = -1;
                    } else {
                        step_next = if at == h.count {
                            page_right_child(page, 0)?
                        } else {
                            be32(page, h.cell(page, at)?)?
                        };
                    }
                } else if tag == 1 {
                    if is_eq {
                        done_res = if valid_rowid_arity1_cell(page, h, at) {
                            0
                        } else {
                            -1
                        };
                    } else {
                        let (ok, v0, _) = read_arity1_int_cell(page, h, at);
                        done_res = if ok && (if desc { v0 < lo_v } else { v0 > hi_v }) {
                            0
                        } else {
                            -1
                        };
                    }
                } else if tag != 0 {
                    done_res = -1;
                } else {
                    let mut count: u64 = 0;
                    let mut j = at;
                    let mut res: i64 = -1;
                    while j < h.count {
                        let (ok, v0, rid) = read_arity1_int_cell(page, h, j);
                        if !ok {
                            break;
                        }
                        if v0 >= lo_v && v0 <= hi_v {
                            if count == INDEX_BATCH_CAP {
                                break;
                            }
                            out[count as usize] = rid;
                            count = count.wrapping_add(1);
                            if unique_eq {
                                res = 1;
                                break;
                            }
                        } else if if desc { v0 < lo_v } else { v0 > hi_v } {
                            res = count as i64;
                            break;
                        } else {
                            break;
                        }
                        j = j.wrapping_add(1);
                    }
                    done_res = res;
                }
            }
        }
        if done_res != -2 {
            return Ok(done_res);
        }
        cur = step_next;
    }
    Ok(-1)
}

pub fn join_probe_rowid(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    k: u64,
    key: JoinKey,
    tidx: u64,
    res: Residual,
    bytes: u64,
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<bool, Error> {
    let Some(target) = probe_int_val(key, tuple) else {
        return Ok(false);
    };
    let sp = &steps[k as usize];
    if !load_rowid_state(
        p,
        &schema.tables[tidx as usize],
        &scans[sp.source as usize],
        target,
        sp.start,
        &mut probes[k as usize],
        tuple,
    )? {
        return Ok(false);
    }
    join_step(tuple)?;
    let matched = if matches!(res, Residual::None)
        && sp.on_filters.is_empty()
        && sp.post_filters.is_empty()
    {
        if k + 1 == steps.len() as u64 {
            emit_join_row(p, q, t, tuple, acc, out)?;
        } else {
            join_next(
                p,
                q,
                t,
                schema,
                env,
                ids,
                scans,
                steps,
                k + 1,
                tuple,
                probes,
                acc,
                out,
            )?;
        }
        true
    } else {
        join_try_loaded(
            p, q, t, schema, env, ids, scans, steps, k, res, tuple, probes, acc, out,
        )?
    };
    clear_packed_tuple(
        &scans[sp.source as usize].packed_locals,
        sp.start,
        bytes,
        tuple,
    );
    Ok(matched)
}

pub fn join_probe_index(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    k: u64,
    ip: &IndexProbe,
    res: Residual,
    bytes: u64,
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<bool, Error> {
    let sp = &steps[k as usize];
    let mut matched = false;
    if tuple.memo_gen != 0
        && ip.eq_count == 1
        && matches!(ip.tail, IndexTail::Rowid)
        && ip.arity == 1
        && !matches!(ip.probe_affs[0], Affinity::Real | Affinity::Text)
        && matches!(ip.index_keys[0].coll, Collation::Binary)
        && let Val::Int(ei) = tuple.values[ip.keys[0].left as usize]
    {
        let mut rowids = [0; 8];
        let smode = match (ip.index_keys[0].desc, ip.unique_single) {
            (false, false) => IdxScanMode::RangeAsc,
            (true, false) => IdxScanMode::RangeDesc,
            (false, true) => IdxScanMode::UniqueEqAsc,
            (true, true) => IdxScanMode::UniqueEqDesc,
        };
        let hit_n: i64 = scan_index_int_leaf_fast(p, ip.root, smode, ei, ei, tuple, &mut rowids)?;
        if hit_n >= 0 {
            if hit_n == 0 {
                return Ok(false);
            }
            let table = &schema.tables[ip.table_idx as usize];
            let sscan = &scans[sp.source as usize];
            let n_hits = hit_n as u64;
            for j in 0..n_hits {
                if acc.stopped {
                    break;
                }
                let _ = load_rowid_fast(
                    p,
                    table,
                    sscan,
                    rowids[j as usize],
                    sp.start,
                    true,
                    &mut probes[k as usize],
                    tuple,
                )?;
                join_step(tuple)?;
                if join_try_loaded(
                    p, q, t, schema, env, ids, scans, steps, k, res, tuple, probes, acc, out,
                )? {
                    matched = true;
                }
                clear_packed_tuple(&sscan.packed_locals, sp.start, bytes, tuple);
            }
            return Ok(matched);
        }
    }
    let eq_n = ip.eq_count as u64;
    let has_miss = 'find_1: {
        for j in 0..eq_n {
            if val_is_null(tuple.values[ip.keys[j as usize].left as usize]) {
                break 'find_1 true;
            }
        }
        false
    };
    if has_miss {
        return Ok(false);
    }
    let mut ps = std::mem::replace(&mut probes[k as usize], empty_probe_state());
    let key_cap = join_probe_cap(env.retained, acc, ps.key_peak);
    ps.key_buf.clear();
    let mut spec = CompositeSpec {
        eq_count: ip.eq_count,
        has_range: false,
        like_byte: 0,
        eq_keys: [EMPTY_INDEX_KEY; 4],
        eq_affs: [Affinity::None; 4],
        eq_vals: [BoundVal::Lit(Val::Null); 4],
        range_key: EMPTY_INDEX_KEY,
        range_aff: Affinity::None,
        range_lo: None,
        range_hi: None,
    };
    let all_ok = 'find_2: {
        for j in 0..eq_n {
            let v = tuple.values[ip.keys[j as usize].left as usize];
            let Some(ev) = append_probe_val_capped(v, &tuple.bytes, key_cap, &mut ps.key_buf)?
            else {
                break 'find_2 false;
            };
            spec.eq_keys[j as usize] = ip.index_keys[j as usize];
            spec.eq_affs[j as usize] = ip.probe_affs[j as usize];
            spec.eq_vals[j as usize] = BoundVal::Lit(ev);
        }
        true
    };
    if ps.key_buf.len() as u64 > ps.key_peak {
        acc.tvf_retained = acc
            .tvf_retained
            .saturating_add(ps.key_buf.len() as u64 - ps.key_peak);
        ps.key_peak = ps.key_buf.len() as u64;
    }
    if all_ok {
        let plan = IndexPlan {
            tail: ip.tail,
            root: ip.root,
            unique_eq: ip.unique_single,
            arity: ip.arity,
            access: pack_access(spec),
            all_stripped: false,
        };
        let table = &schema.tables[ip.table_idx as usize];
        ps.ic.reopen(p, ip.root, Some(plan), true, 0);
        while !acc.stopped
            && step_probe_index(
                p,
                &plan,
                table,
                &scans[sp.source as usize],
                sp.start,
                &ip.primary,
                &ip.slots,
                &mut ps,
                tuple,
            )?
        {
            join_step(tuple)?;
            if join_try_loaded(
                p, q, t, schema, env, ids, scans, steps, k, res, tuple, probes, acc, out,
            )? {
                matched = true;
            }
            clear_packed_tuple(
                &scans[sp.source as usize].packed_locals,
                sp.start,
                bytes,
                tuple,
            );
            if ip.unique_single {
                break;
            }
        }
        ps.ic.park();
    }
    probes[k as usize] = ps;
    Ok(matched)
}

pub fn join_next(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    k: u64,
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    if k == steps.len() as u64 {
        emit_join_row(p, q, t, tuple, acc, out)?;
        return Ok(());
    }
    // `join_try_loaded` is the sole setter of `pending_inner_res` and only sets it when
    // `k` enters the TVF guard path. Clear immediately so deeper calls do not inherit it.
    let pending_res = tuple.pending_inner_res;
    tuple.pending_inner_res = Residual::None;
    if k >= 1 && k <= tuple.tvf_guard_end && steps[k as usize].source == k {
        join_next_guarded(
            p,
            q,
            t,
            schema,
            env,
            ids,
            scans,
            steps,
            k,
            pending_res,
            tuple,
            probes,
            acc,
            out,
        )?;
        return Ok(());
    }
    join_next_step(
        p, q, t, schema, env, ids, scans, steps, k, tuple, probes, acc, out,
    )
}

/// Runs Pass 3 TVF prefix guards under a scoped `defer` before descending into
/// `steps[k]`. Kept out of line (rather than `@cold`, since guarded TVF joins
/// execute it per row) so its unwind-mask TLS updates stay out of `join_next`.
#[inline(never)]
pub fn join_next_guarded(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    k: u64,
    pending_res: Residual,
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    let saved_skipped = tuple.guard_skipped;
    let mut committed_q_bytes: u64 = 0;
    let mut committed_vec_bytes: u64 = 0;
    let mut pinned = new_pinned_guards(q, join_probe_cap(env.retained, acc, 0));
    let result: Result<_, Error> = (|| {
        // Run Pass 3 for prefix level `lvl = k - 1` as soon as that source row is loaded,
        // before descending into `steps[k]`, matching SQLite `where.c`:
        //   Pass 3a: non-split conjuncts at `lvl` (WHERE -> deferred `lvl` INNER ON -> INNER ON for j in k..nsrc, forward).
        //   Pass 3b: decomposed top-level `=`/`IS` RowListCmp components at `lvl`
        //            (INNER ON for j in k..nsrc reverse -> deferred `lvl` INNER ON -> WHERE, reverse conjuncts, forward components).
        // After Pass 3, finish evaluating any deferred `lvl` INNER ON residual (seeing pinned
        // nondeterministic terms as `.Truth(true)` / `1 = 1` so they are never rolled twice, while
        // still enforcing any conjunct skipped by Pass 3). Pins stay live across the entire subtree
        // of `steps[k]` (including LEFT JOIN NULL-padding) and `guard_skipped` carries monotonically
        // down nested frames. Return immediately on rejection so LEFT JOIN does not NULL-pad.
        let lvl: u64 = k - 1;
        let fe_opt = if tuple.skip_filter { None } else { q.filter };
        let prev_on_opt = match pending_res {
            Residual::None => None,
            Residual::One(e) => Some(e),
            Residual::All => q.sources[lvl as usize].on,
        };
        let nsrc = q.sources.len() as u64;
        let mut has_clause = fe_opt.is_some() || prev_on_opt.is_some();
        if !has_clause {
            for j in k..nsrc {
                if matches!(q.sources[j as usize].join, JoinKind::Inner)
                    && q.sources[j as usize].on.is_some()
                {
                    has_clause = true;
                    break;
                }
            }
        }
        if has_clause {
            let mut skipped_prior = saved_skipped;
            if let Some(fe) = fe_opt
                && !eval_tvf_pre_guards(
                    q,
                    t,
                    lvl,
                    fe,
                    tuple,
                    &mut skipped_prior,
                    &mut pinned,
                    &mut acc.tmp,
                )?
            {
                return Ok(());
            }
            if let Some(pon) = prev_on_opt
                && !eval_tvf_pre_guards(
                    q,
                    t,
                    lvl,
                    pon,
                    tuple,
                    &mut skipped_prior,
                    &mut pinned,
                    &mut acc.tmp,
                )?
            {
                return Ok(());
            }
            for j in k..nsrc {
                if matches!(q.sources[j as usize].join, JoinKind::Inner)
                    && let Some(coe) = q.sources[j as usize].on
                    && !eval_tvf_pre_guards(
                        q,
                        t,
                        lvl,
                        coe,
                        tuple,
                        &mut skipped_prior,
                        &mut pinned,
                        &mut acc.tmp,
                    )?
                {
                    return Ok(());
                }
            }
            let mut rj = nsrc;
            while rj > k {
                rj -= 1;
                if matches!(q.sources[rj as usize].join, JoinKind::Inner)
                    && let Some(coe) = q.sources[rj as usize].on
                    && !eval_tvf_row_guards(
                        q,
                        t,
                        lvl,
                        false,
                        coe,
                        tuple,
                        &mut skipped_prior,
                        &mut pinned,
                        &mut acc.tmp,
                    )?
                {
                    return Ok(());
                }
            }
            if let Some(pon) = prev_on_opt
                && !eval_tvf_row_guards(
                    q,
                    t,
                    lvl,
                    false,
                    pon,
                    tuple,
                    &mut skipped_prior,
                    &mut pinned,
                    &mut acc.tmp,
                )?
            {
                return Ok(());
            }
            if let Some(fe) = fe_opt
                && !eval_tvf_row_guards(
                    q,
                    t,
                    lvl,
                    false,
                    fe,
                    tuple,
                    &mut skipped_prior,
                    &mut pinned,
                    &mut acc.tmp,
                )?
            {
                return Ok(());
            }
            if !matches!(pending_res, Residual::None)
                && !eval_residual(q, t, lvl, pending_res, tuple, &mut acc.tmp)?
            {
                return Ok(());
            }
            tuple.guard_skipped = skipped_prior;
            if pinned.q_cap_bytes > 0 {
                acc.tvf_retained = if pinned.q_cap_bytes > u64::MAX - acc.tvf_retained {
                    u64::MAX
                } else {
                    acc.tvf_retained + pinned.q_cap_bytes
                };
                committed_q_bytes = pinned.q_cap_bytes;
            }
            if pinned.vec_charged > 0 {
                let room_v: u64 = u64::MAX - acc.tvf_retained;
                committed_vec_bytes = if pinned.vec_charged > room_v {
                    room_v
                } else {
                    pinned.vec_charged
                };
                acc.tvf_retained += committed_vec_bytes;
            }
        }
        join_next_step(
            p, q, t, schema, env, ids, scans, steps, k, tuple, probes, acc, out,
        )
    })();
    {
        // `Query` backing buffers remain allocated across `truncate` until `plan_and_run_relations`
        // exits, so `q_cap_bytes` stays charged in `acc.tvf_retained`; release only `pinned.exprs`.
        if pinned.q_cap_bytes > committed_q_bytes {
            let rem_q: u64 = pinned.q_cap_bytes - committed_q_bytes;
            acc.tvf_retained = if rem_q > u64::MAX - acc.tvf_retained {
                u64::MAX
            } else {
                acc.tvf_retained + rem_q
            };
        }
        acc.tvf_retained -= committed_vec_bytes;
        restore_pinned_guards(q, &pinned);
        tuple.guard_skipped = saved_skipped;
    }
    result
}

pub fn join_next_step(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    k: u64,
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    let sp = &steps[k as usize];
    let bytes = tuple.bytes.len() as u64;
    let mut matched = false;
    match &sp.step {
        JoinStep::ProbeRowid(key, tidx, res) => {
            matched = join_probe_rowid(
                p, q, t, schema, env, ids, scans, steps, k, *key, *tidx, *res, bytes, tuple,
                probes, acc, out,
            )?;
        }
        JoinStep::ProbeIndex(ip, res) => {
            matched = join_probe_index(
                p, q, t, schema, env, ids, scans, steps, k, ip, *res, bytes, tuple, probes, acc,
                out,
            )?;
        }
        JoinStep::ProbeInt(lookup, res) => {
            if !lookup.head.is_empty() {
                let rel = &env.tables[ids[sp.source as usize] as usize];
                if let Some(target) = probe_int_val(lookup.key, tuple) {
                    let mut cur = lookup.head
                        [(lookup.hash_key.hash13_le(target as u64, 8) & lookup.mask) as usize];
                    while cur != EMPTY_SLOT && !acc.stopped {
                        let pos = cur as u64;
                        cur = lookup.next[pos as usize];
                        if lookup.keys[pos as usize] != target {
                            join_step(tuple)?;
                            continue;
                        }
                        let at: u64 = if !lookup.rows.is_empty() {
                            lookup.rows[pos as usize] as u64
                        } else {
                            pos
                        };
                        if join_try_row(
                            p, q, t, schema, env, ids, scans, steps, k, rel, at, bytes, *res,
                            tuple, probes, acc, out,
                        )? {
                            matched = true;
                        }
                    }
                }
            }
        }
        JoinStep::ProbeInt2(lookup, res) => {
            if !lookup.head.is_empty() {
                let rel = &env.tables[ids[sp.source as usize] as usize];
                if let Some(t0) = probe_int_val(lookup.k0, tuple)
                    && let Some(t1) = probe_int_val(lookup.k1, tuple)
                {
                    let mut cur =
                        lookup.head[(hash_int2(lookup.hash_key, t0, t1) & lookup.mask) as usize];
                    while cur != EMPTY_SLOT && !acc.stopped {
                        let pos = cur as u64;
                        cur = lookup.next[pos as usize];
                        if lookup.keys0[pos as usize] != t0 || lookup.keys1[pos as usize] != t1 {
                            join_step(tuple)?;
                            continue;
                        }
                        let at: u64 = if !lookup.rows.is_empty() {
                            lookup.rows[pos as usize] as u64
                        } else {
                            pos
                        };
                        if join_try_row(
                            p, q, t, schema, env, ids, scans, steps, k, rel, at, bytes, *res,
                            tuple, probes, acc, out,
                        )? {
                            matched = true;
                        }
                    }
                }
            }
        }
        JoinStep::Probe(index, res) => {
            let has_null = 'find_3: {
                for &jk in index.keys.iter() {
                    if val_is_null(tuple.values[jk.left as usize]) {
                        break 'find_3 true;
                    }
                }
                false
            };
            if !has_null {
                let rel = &env.tables[ids[sp.source as usize] as usize];
                let buf = Buf {
                    row: &tuple.bytes,
                    lits: b"",
                    agg: b"",
                };
                let key_cap = join_probe_cap(env.retained, acc, tuple.key_peak);
                tuple.key.clear();
                for &jk in index.keys.iter() {
                    {
                        let v = tuple.values[jk.left as usize];
                        append_join_bytes_capped(jk, v, buf, key_cap, &mut acc.tmp, &mut tuple.key)
                    }?;
                }
                if tuple.key.len() as u64 > tuple.key_peak {
                    acc.tvf_retained = acc
                        .tvf_retained
                        .saturating_add(tuple.key.len() as u64 - tuple.key_peak);
                    tuple.key_peak = tuple.key.len() as u64;
                }
                if let Some(slot) = index
                    .positions
                    .index_of_slice_opt(&tuple.key)
                    .ok_or(NotFound {})
                    .ok()
                {
                    let pos = index.positions.values[slot as usize];
                    let hits = &index.runs[pos as usize];
                    for &at in hits.iter() {
                        if acc.stopped {
                            break;
                        }
                        if join_try_row(
                            p, q, t, schema, env, ids, scans, steps, k, rel, at, bytes, *res,
                            tuple, probes, acc, out,
                        )? {
                            matched = true;
                        }
                    }
                }
            }
        }
        JoinStep::WalkRows(rows, res) => {
            let rel = &env.tables[ids[sp.source as usize] as usize];
            for &at in rows.iter() {
                if acc.stopped {
                    break;
                }
                if join_try_row(
                    p, q, t, schema, env, ids, scans, steps, k, rel, at, bytes, *res, tuple,
                    probes, acc, out,
                )? {
                    matched = true;
                }
            }
        }
        JoinStep::Walk(res) => {
            let rel = &env.tables[ids[sp.source as usize] as usize];
            for at in 0..rel.rows.len() as u64 {
                if acc.stopped {
                    break;
                }
                if join_try_row(
                    p, q, t, schema, env, ids, scans, steps, k, rel, at, bytes, *res, tuple,
                    probes, acc, out,
                )? {
                    matched = true;
                }
            }
        }
        JoinStep::Tvf(kind, args, res) => {
            if !args.is_empty() {
                let is_lat = q.sources[sp.source as usize].tvf_lateral;
                let cached = if !is_lat && sp.source < acc.tvf_cache.len() as u64 {
                    acc.tvf_cache[sp.source as usize].take()
                } else {
                    None
                };
                let from_cache = cached.is_some();
                let trel = match cached {
                    Some(r) => r,
                    None => {
                        let rv = RowView {
                            table: t,
                            payload: &tuple.bytes,
                            types: &[],
                            offsets: &[],
                            values: &tuple.values,
                            aggs: &[],
                            rowid: 0,
                            sql: tuple.sql,
                            wins: None,
                            missing: false,
                        };
                        let mut avals = Vec::with_capacity(args.len());
                        for &ae in args.iter() {
                            acc.tmp.clear();
                            let v = eval_expr(q, &rv, ae, &mut acc.tmp)?;
                            let buf = rv.buf(q, &acc.tmp);
                            avals.push(owned_of(v, buf));
                        }
                        acc.tmp.clear();
                        let tvf_budget = join_probe_cap(env.retained, acc, 0);
                        let r = j_tvf_eval(
                            *kind,
                            &avals,
                            q.sources[sp.source as usize].tvf_need_json,
                            q.sources[sp.source as usize].tvf_need_root,
                            tvf_budget,
                        )?;
                        acc.tvf_retained += r.retained;
                        r
                    }
                };
                let trel_bytes = trel.retained;
                let loop_res = 'try_4: {
                    for at in 0..trel.rows.len() as u64 {
                        if acc.stopped {
                            break;
                        }
                        if match join_try_row(
                            p, q, t, schema, env, ids, scans, steps, k, &trel, at, bytes, *res,
                            tuple, probes, acc, out,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        } {
                            matched = true;
                        }
                    }
                    Ok(())
                };
                if !is_lat {
                    if !from_cache && (acc.tvf_cache.len() as u64) <= sp.source {
                        acc.tvf_cache
                            .reserve((sp.source + 1 - acc.tvf_cache.len() as u64) as usize);
                        for _ in acc.tvf_cache.len() as u64..=sp.source {
                            acc.tvf_cache.push(None);
                        }
                    }
                    acc.tvf_cache[sp.source as usize] = Some(trel);
                } else {
                    acc.tvf_retained -= trel_bytes;
                }
                loop_res?;
            }
        }
    }
    if !acc.stopped && !matched && matches!(q.sources[sp.source as usize].join, JoinKind::Left) {
        // Unplaced slots are already Val.Null after initialization and backtrack.
        if eval_filters(q, t, &sp.post_filters, tuple, &mut acc.tmp)? {
            if k + 1 == steps.len() as u64 {
                emit_join_row(p, q, t, tuple, acc, out)?;
            } else {
                join_next(
                    p,
                    q,
                    t,
                    schema,
                    env,
                    ids,
                    scans,
                    steps,
                    k + 1,
                    tuple,
                    probes,
                    acc,
                    out,
                )?;
            }
        }
    };
    Ok(())
}

pub fn emit_outer_loaded(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    let sp0 = &steps[0];
    if eval_filters(q, t, &sp0.on_filters, tuple, &mut acc.tmp)?
        && eval_filters(q, t, &sp0.post_filters, tuple, &mut acc.tmp)?
    {
        if steps.len() == 1 {
            emit_join_row(p, q, t, tuple, acc, out)?;
        } else {
            join_next(
                p, q, t, schema, env, ids, scans, steps, 1, tuple, probes, acc, out,
            )?;
        }
    };
    Ok(())
}

pub fn scan_rowid_outer(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    table: &Table,
    sscan: &SourceScan,
    range: RowRange,
    emit_lo: i64,
    init_last: Option<i64>,
    start: u64,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    walk: &mut TableCursor,
    b: &mut ScanBuffers,
    cell_tmp: &mut Bytes,
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    walk.pending.clear();
    walk.pending.push(PgNode {
        pgno: table.root,
        depth: 0,
    });
    walk.remaining = reachable_pages(p);
    walk.reverse = false;
    walk.range = range;
    walk.last = init_last;
    b.page.clear();
    b.page.make_room(page_size(p));
    let src = table_ref_of(table);
    let u = usable(p);
    let bounded = range.lo != i64::MIN || range.hi != i64::MAX || emit_lo != i64::MIN;
    let sp0 = &steps[0];
    let direct_next = steps.len() > 1 && sp0.on_filters.is_empty() && sp0.post_filters.is_empty();
    while !acc.stopped {
        let Some(h) = walk.next(p, &mut b.page)? else {
            break;
        };
        for i in 0..h.count {
            if acc.stopped {
                break;
            }
            let page = &b.page[..u as usize];
            let cell = walk.cell(page, h, i)?;
            if bounded {
                if cell.rowid < range.lo || cell.rowid < emit_lo {
                    continue;
                }
                if cell.rowid > range.hi {
                    return Ok(());
                }
            }
            tuple.bytes.clear();
            if cell.local == cell.total {
                let payload =
                    &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
                if !(p.fast_paths
                    && sscan.fast_load
                    && load_local_fast(payload, cell.rowid, sscan, start, tuple)?)
                {
                    if sscan.scan.need > 0 {
                        rec_fill(payload, sscan.scan.need, &mut b.rec)?;
                    }
                    load_fields_into_tuple(
                        src, sscan, payload, cell.rowid, &b.rec, start, tuple, cell_tmp,
                    )?;
                }
            } else {
                load_cell_into_tuple(p, table, sscan, cell, start, b, tuple, cell_tmp)?;
            }
            if direct_next {
                join_next(
                    p, q, t, schema, env, ids, scans, steps, 1, tuple, probes, acc, out,
                )?;
            } else {
                emit_outer_loaded(
                    p, q, t, schema, env, ids, scans, steps, tuple, probes, acc, out,
                )?;
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub enum OuterResume {
    Done,
    At(i64, i64, Option<i64>),
}

/// Zero-copy bounded rowid scan starting at `range.lo` using cached leaf
/// layouts and `leaf_floor` lookup. Returns `.Done` when the entire range is
/// finished (or `acc.stopped`), or `.At(seek_lo, emit_lo, init_last)` to finish
/// via `TableCursor` while preserving cross-leaf ordering checks.
pub fn scan_rowid_outer_fast(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    table: &Table,
    sscan: &SourceScan,
    range: RowRange,
    start: u64,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<OuterResume, Error> {
    let gen_ = tuple.memo_gen;
    if gen_ == 0 {
        return Ok(OuterResume::At(range.lo, range.lo, None));
    }
    let u = tuple.usable;
    let max_pg = tuple.max_pg;
    let reachable = tuple.reachable;
    let sp0 = &steps[0];
    let direct_next = steps.len() > 1 && sp0.on_filters.is_empty() && sp0.post_filters.is_empty();
    let mut cur_lo = range.lo;
    let mut seek_lo = range.lo;
    let mut has_prev = false;
    let mut prev_last: i64 = 0;
    let mut prev_pgno: u32 = 0;
    let mut prev_bounds_hi: i64 = 0;
    let mut prior_visits: u64 = 0;
    while !acc.stopped {
        if prior_visits >= reachable || p.memo.gen_ != gen_ {
            return Ok(OuterResume::At(range.lo, cur_lo, None));
        }
        let mark = seek_mark(p);
        let slot: u32 =
            match seek_rowid_leaf_fast(p, table.root, seek_lo, gen_, max_pg, u, &mut probes[0]) {
                Ok(got) => got,
                Err(Error::Corrupt) | Err(Error::Truncated) | Err(Error::ResourceLimit) => {
                    seek_undo(p, mark);
                    probes[0].leaf_gen = 0;
                    return Ok(OuterResume::At(range.lo, cur_lo, None));
                }
                Err(err) => return Err(err),
            };
        if slot == EMPTY_SLOT {
            return Ok(OuterResume::At(range.lo, cur_lo, None));
        }
        let s = probes[0].leaf_layout;
        let bounds = probes[0].leaf_bounds;
        let strict = probes[0].leaf_strict_bounds;
        let root_budget = probes[0].leaf_root_budget;
        let sub_budget = probes[0].leaf_sub_budget;
        let depth = probes[0].leaf_depth;
        let pgno = probes[0].leaf_pgno;
        let inc = probes[0].leaf_inc;
        let content = probes[0].leaf_content;
        let h = s.header;
        if p.memo.gen_ != gen_ {
            return Ok(OuterResume::At(range.lo, cur_lo, None));
        }
        if h.count == 0 {
            return Ok(OuterResume::Done);
        }
        if !strict
            || s.low < bounds.lo
            || s.high > bounds.hi
            || root_budget > reachable
            || sub_budget > reachable - prior_visits
        {
            return Ok(OuterResume::At(range.lo, cur_lo, None));
        }
        if has_prev {
            if pgno == prev_pgno || s.low <= prev_last || bounds.lo != prev_bounds_hi + 1 {
                return Ok(OuterResume::At(range.lo, cur_lo, None));
            }
            if s.low > range.hi {
                return Ok(OuterResume::Done);
            }
            if cur_lo < s.low {
                cur_lo = s.low;
            }
        } else if cur_lo > s.high {
            if cur_lo >= bounds.lo && (bounds.hi >= range.hi || bounds.hi == i64::MAX) {
                return Ok(OuterResume::Done);
            }
            return Ok(OuterResume::At(range.lo, cur_lo, None));
        } else if cur_lo < s.low {
            if cur_lo >= bounds.lo && range.hi < s.low {
                return Ok(OuterResume::Done);
            }
            return Ok(OuterResume::At(range.lo, cur_lo, None));
        }
        if cur_lo > s.high {
            return Ok(OuterResume::At(range.lo, cur_lo, None));
        }
        let floor: u64 = match 'try_5: {
            let page = &p.pool.slabs[slot as u64 as usize][..u as usize];
            Ok(match leaf_floor(page, h, s, cur_lo) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            })
        } {
            Ok(f) => f,
            Err(Error::Corrupt) | Err(Error::Truncated) => {
                seek_undo(p, mark);
                probes[0].leaf_gen = 0;
                return Ok(OuterResume::At(range.lo, cur_lo, None));
            }
            Err(err) => return Err(err),
        };
        let mut idx = floor;
        while idx < h.count && !acc.stopped {
            let mut status: u8 = 0; // 0=ok, 1=done, 2=fallback(seek), 3=fallback(full)
            let mut got_rowid: i64 = 0;
            {
                if idx > floor && p.memo.gen_ != gen_ {
                    status = 3;
                } else if idx > floor && !slot_still_valid(&p.pool, slot, pgno, inc, content) {
                    status = 2;
                } else {
                    let page = &p.pool.slabs[slot as u64 as usize][..u as usize];
                    match table_leaf_cell_fast(page, h, idx) {
                        None => {
                            status = 2;
                        }
                        Some(cell) => {
                            if cell.rowid > range.hi {
                                status = 1;
                            } else if cell.rowid < cur_lo {
                                status = 3;
                            } else {
                                tuple.bytes.clear();
                                let payload = &page[cell.payload_off as usize
                                    ..(cell.payload_off + cell.local) as usize];
                                if load_local_fast(payload, cell.rowid, sscan, start, tuple)? {
                                    got_rowid = cell.rowid;
                                } else {
                                    status = 2;
                                }
                            }
                        }
                    }
                }
            }
            if status == 1 {
                return Ok(OuterResume::Done);
            }
            if status == 2 {
                if bounds.hi >= range.hi {
                    let init_last = if has_prev { Some(prev_last) } else { None };
                    return Ok(OuterResume::At(cur_lo, cur_lo, init_last));
                }
                return Ok(OuterResume::At(range.lo, cur_lo, None));
            }
            if status == 3 {
                return Ok(OuterResume::At(range.lo, cur_lo, None));
            }
            if direct_next {
                join_next(
                    p, q, t, schema, env, ids, scans, steps, 1, tuple, probes, acc, out,
                )?;
            } else {
                emit_outer_loaded(
                    p, q, t, schema, env, ids, scans, steps, tuple, probes, acc, out,
                )?;
            }
            if got_rowid == range.hi || got_rowid == i64::MAX {
                return Ok(OuterResume::Done);
            }
            cur_lo = got_rowid + 1;
            idx += 1;
        }
        if acc.stopped {
            return Ok(OuterResume::Done);
        }
        if bounds.hi >= range.hi || bounds.hi == i64::MAX {
            return Ok(OuterResume::Done);
        }
        has_prev = true;
        prev_last = s.high;
        prev_pgno = pgno;
        prev_bounds_hi = bounds.hi;
        prior_visits += depth;
        seek_lo = bounds.hi + 1;
    }
    Ok(OuterResume::Done)
}

/// Streams the driving base table (`steps[0]`) without materializing it, using
/// its narrowed rowid or index access and copying only demanded columns into
/// the reusable tuple at `steps[0].start`.
pub fn join_outer(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    table: &Table,
    sscan: &SourceScan,
    access: &SourceAccess,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    walk: &mut TableCursor,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    let mut cur_access = *access;
    if matches!(cur_access, SourceAccess::Empty) {
        return Ok(());
    }
    let mut resume_emit = i64::MIN;
    let mut resume_last: Option<i64> = None;
    let start = steps[0].start;
    // `join_next` indexes `probes` starting at `k = 1`, so slot 0 holds reusable outer cursor scratch.
    let has_ps0 = !probes.is_empty();
    if has_ps0 && p.fast_paths {
        match cur_access {
            SourceAccess::RowidPoint(target) => {
                tuple.bytes.clear();
                if load_rowid_fast(p, table, sscan, target, start, false, &mut probes[0], tuple)? {
                    emit_outer_loaded(
                        p, q, t, schema, env, ids, scans, steps, tuple, probes, acc, out,
                    )?;
                }
                return Ok(());
            }
            SourceAccess::RowidRange(range)
                if sscan.fast_load
                    && !table.without_rowid
                    && range.lo <= range.hi
                    && (range.lo != i64::MIN || range.hi != i64::MAX) =>
            {
                match scan_rowid_outer_fast(
                    p, q, t, schema, table, sscan, range, start, env, ids, scans, steps, tuple,
                    probes, acc, out,
                )? {
                    OuterResume::Done => return Ok(()),
                    OuterResume::At(seek_lo, emit_lo, init_last) => {
                        cur_access = SourceAccess::RowidRange(RowRange {
                            lo: seek_lo,
                            hi: range.hi,
                        });
                        resume_emit = emit_lo;
                        resume_last = init_last;
                    }
                }
            }
            SourceAccess::IndexScan(plan, unique_eq, _)
                if matches!(plan.tail, IndexTail::Rowid) && plan.arity == 1 =>
            {
                if let IndexAccess::Bounded(key, aff, bounds) = plan.access
                    && !matches!(aff, Affinity::Real | Affinity::Text)
                    && matches!(key.coll, Collation::Binary)
                    && let Some(le) = bounds.lo
                    && let Some(he) = bounds.hi
                    && le.inclusive
                    && he.inclusive
                    && let Val::Int(lv) = le.value
                    && let Val::Int(hv) = he.value
                    && lv <= hv
                {
                    let mut rowids = [0; 8];
                    let smode = match (key.desc, unique_eq && lv == hv) {
                        (false, false) => IdxScanMode::RangeAsc,
                        (true, false) => IdxScanMode::RangeDesc,
                        (false, true) => IdxScanMode::UniqueEqAsc,
                        (true, true) => IdxScanMode::UniqueEqDesc,
                    };
                    let hit_n: i64 =
                        scan_index_int_leaf_fast(p, plan.root, smode, lv, hv, tuple, &mut rowids)?;
                    if hit_n >= 0 {
                        let n_hits = hit_n as u64;
                        for j in 0..n_hits {
                            if acc.stopped {
                                break;
                            }
                            tuple.bytes.clear();
                            let _ = load_rowid_fast(
                                p,
                                table,
                                sscan,
                                rowids[j as usize],
                                start,
                                true,
                                &mut probes[0],
                                tuple,
                            )?;
                            emit_outer_loaded(
                                p, q, t, schema, env, ids, scans, steps, tuple, probes, acc, out,
                            )?;
                        }
                        return Ok(());
                    }
                }
            }
            _ => {}
        }
    }
    let mut ps0 = if has_ps0 {
        std::mem::replace(&mut probes[0], empty_probe_state())
    } else {
        empty_probe_state()
    };
    let result: Result<_, Error> = (|| match cur_access {
        SourceAccess::Empty | SourceAccess::Materialized(_) => Ok(()),
        SourceAccess::RowidPoint(target) => {
            tuple.bytes.clear();
            ps0.cpage.pgno = 0;
            if load_rowid_into_tuple(
                p,
                table,
                sscan,
                target,
                start,
                false,
                &mut ps0.buf,
                tuple,
                &mut ps0.cell_tmp,
            )? {
                emit_outer_loaded(
                    p, q, t, schema, env, ids, scans, steps, tuple, probes, acc, out,
                )?;
            };
            Ok(())
        }
        SourceAccess::RowidRange(range) => {
            ps0.cpage.pgno = 0;
            scan_rowid_outer(
                p,
                q,
                t,
                schema,
                table,
                sscan,
                range,
                resume_emit,
                resume_last,
                start,
                env,
                ids,
                scans,
                steps,
                walk,
                &mut ps0.buf,
                &mut ps0.cell_tmp,
                tuple,
                probes,
                acc,
                out,
            )
        }
        SourceAccess::FullTable => {
            if table.without_rowid {
                ps0.ic.reopen(p, table.root, None, true, 0);
                while !acc.stopped {
                    let Some(j) = ps0.ic.next(p, b"")? else {
                        break;
                    };
                    tuple.bytes.clear();
                    let _ = load_clustered_local(
                        p,
                        &mut ps0.ic,
                        j,
                        None,
                        b"",
                        table,
                        sscan,
                        start,
                        &mut ps0.buf,
                        &mut ps0.cpage,
                        tuple,
                        &mut ps0.cell_tmp,
                    )?;
                    emit_outer_loaded(
                        p, q, t, schema, env, ids, scans, steps, tuple, probes, acc, out,
                    )?;
                }
                Ok(())
            } else {
                ps0.cpage.pgno = 0;
                scan_rowid_outer(
                    p,
                    q,
                    t,
                    schema,
                    table,
                    sscan,
                    RowRange {
                        lo: i64::MIN,
                        hi: i64::MAX,
                    },
                    i64::MIN,
                    None,
                    start,
                    env,
                    ids,
                    scans,
                    steps,
                    walk,
                    &mut ps0.buf,
                    &mut ps0.cell_tmp,
                    tuple,
                    probes,
                    acc,
                    out,
                )
            }
        }
        SourceAccess::IndexScan(plan, unique_eq, _) => {
            let (primary, slots) = index_primary_locator(schema, table, plan.tail)?;
            ps0.target.clear();
            ps0.ic.reopen(p, plan.root, Some(plan), true, 0);
            while !acc.stopped {
                tuple.bytes.clear();
                if !step_index_to_tuple(
                    p,
                    &mut ps0.ic,
                    &plan,
                    &q.lits,
                    table,
                    sscan,
                    start,
                    &primary,
                    &slots,
                    &mut ps0.target,
                    &mut ps0.buf,
                    &mut ps0.cpage,
                    tuple,
                    &mut ps0.cell_tmp,
                )? {
                    break;
                }
                emit_outer_loaded(
                    p, q, t, schema, env, ids, scans, steps, tuple, probes, acc, out,
                )?;
                if unique_eq {
                    break;
                }
            }
            Ok(())
        }
    })();
    {
        ps0.ic.park();
        ps0.target.clear();
        ps0.cell_tmp.clear();
        if has_ps0 {
            probes[0] = ps0;
        }
    }
    result
}

pub fn next_outer_est(outer_est: u64, inner_est: u64, step: &JoinStep, is_left: bool) -> u64 {
    let joined: u64 = match step {
        JoinStep::ProbeRowid(_, _, _) => outer_est,
        JoinStep::ProbeIndex(ip, _) => {
            if ip.unique_single {
                outer_est
            } else {
                outer_est.saturating_mul(2).min(outer_est.max(inner_est))
            }
        }
        JoinStep::ProbeInt(_, _) | JoinStep::ProbeInt2(_, _) | JoinStep::Probe(_, _) => {
            outer_est.saturating_mul(2).min(outer_est.max(inner_est))
        }
        JoinStep::Walk(_) | JoinStep::WalkRows(_, _) | JoinStep::Tvf(_, _, _) => {
            outer_est.saturating_mul(inner_est.max(1))
        }
    };
    let out: u64 = if is_left {
        outer_est.max(joined)
    } else {
        joined
    };
    MAX_EST_ROWS.min(out.max(1))
}

#[inline]
pub fn is_secondary_index_step(step: &JoinStep) -> bool {
    match step {
        JoinStep::ProbeIndex(ip, _) => !matches!(ip.tail, IndexTail::Clustered(_)),
        _ => false,
    }
}

pub fn try_build_index_step_many(
    q: &Query,
    schema: &Schema,
    tidx: u64,
    hint: &IndexHint,
    keys: &[JoinKey],
    on_flags: &[bool],
    on: ProbeOn,
    outer_est: u64,
    inner_est: u64,
) -> Result<Option<(JoinStep, Vec<u64>)>, Error> {
    if keys.is_empty() {
        return Ok(None);
    }
    let table = &schema.tables[tidx as usize];
    let Some(pm) = find_best_join_probe(schema, table, hint, keys) else {
        return Ok(None);
    };
    if !should_use_join_probe(pm, keys.len() as u64, outer_est, inner_est) {
        return Ok(None);
    }
    if matches!(pm.target, ProbeTarget::Rowid) {
        let ki = pm.key_idxs[0] as u64;
        let k = keys[ki as usize];
        let stripped = if k.can_strip { vec![ki] } else { Vec::new() };
        let on_exprs = collect_stripped_on_exprs(keys, on_flags, &stripped);
        let res = probe_residual_many(q, on, &on_exprs);
        return Ok(Some((JoinStep::ProbeRowid(k, tidx, res), stripped)));
    }
    let Some(ip) = build_index_probe(schema, tidx, table, keys, pm)? else {
        return Ok(None);
    };
    let mut stripped: Vec<u64> = Vec::new();
    for j in 0..pm.eq_count as u64 {
        let ki = pm.key_idxs[j as usize] as u64;
        let k = keys[ki as usize];
        if k.can_strip && matches!(k.mode, KeyCoercion::Direct) {
            stripped.push(ki);
        }
    }
    let on_exprs = collect_stripped_on_exprs(keys, on_flags, &stripped);
    let res = probe_residual_many(q, on, &on_exprs);
    Ok(Some((JoinStep::ProbeIndex(ip, res), stripped)))
}

pub fn limit_cap_est(q: &Query, est: u64) -> u64 {
    if q.order.is_empty()
        && !q.has_agg
        && !has_win(q)
        && !q.distinct
        && let Some(lim) = q.limit
    {
        let cap = q.offset.saturating_add(lim);
        return est.min(cap.max(1));
    }
    est
}

pub fn collect_single_on(q: &Query, t: TableRef<'_>, n: u64, source: u64, out: &mut Vec<ExprId>) {
    let Some(e) = q.sources[source as usize].on else {
        return;
    };
    let mut raw: Vec<ExprId> = Vec::new();
    flatten_and(q, e, &mut raw);
    for &ce in raw.iter() {
        let mut srcs: Vec<u64> = Vec::new();
        if collect_sources(q, t, n, ce, &mut srcs) && srcs.len() == 1 && srcs[0] == source {
            out.push(ce);
        }
    }
}

pub fn ensure_materialized(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    s: u64,
    start: u64,
    sscan: &SourceScan,
    access: &SourceAccess,
    filters: &[ExprId],
    retained: &mut u64,
    tuple: &mut Tuple,
    tmp: &mut Bytes,
) -> Result<(u64, bool), Error> {
    let id = ids[s as usize];
    let Some(tidx) = env.tables[id as usize].outer else {
        return Ok((env.tables[id as usize].rows.len() as u64, true));
    };
    let (rel, added, filtered) = materialize_join_source(
        p, q, t, schema, tidx, start, sscan, access, filters, retained, tuple, tmp,
    )?;
    let count = rel.rows.len() as u64;
    env.tables[id as usize] = rel;
    env.retained += added;
    Ok((count, filtered))
}

pub fn materialize_src(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    s: u64,
    start: u64,
    sscan: &SourceScan,
    access: &SourceAccess,
    filters: &[ExprId],
    retained: &mut u64,
    tuple: &mut Tuple,
    tmp: &mut Bytes,
) -> Result<(u64, bool, bool, Vec<u32>), Error> {
    let (count, filtered) = ensure_materialized(
        p, q, t, schema, env, ids, s, start, sscan, access, filters, retained, tuple, tmp,
    )?;
    let (packed, packed_locals) = step_packing(sscan);
    Ok((count, filtered, packed, packed_locals))
}

pub fn plan_fixed(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    widths: &[u64],
    scans: &[SourceScan],
    ests: &mut Vec<SourceEstimate>,
    wconj: &[Conjunct],
    all_safe: bool,
    tail_where: TailWhere,
    base_plan: Plan,
    retained: &mut u64,
    tuple: &mut Tuple,
    tmp: &mut Bytes,
) -> Result<(Vec<StepPlan>, Plan, bool), Error> {
    let n = ids.len() as u64;
    if matches!(ests[0].access, SourceAccess::Empty)
        || (env.tables[ids[0] as usize].outer.is_none()
            && env.tables[ids[0] as usize].rows.is_empty())
    {
        return Ok((Vec::new(), base_plan, true));
    }
    let mut placed = vec![false; n as usize];
    let mut steps = Vec::with_capacity(n as usize);
    let mut plan = base_plan;
    let mut outer_est = limit_cap_est(q, ests[0].est_rows);
    for i in 0..n {
        let id = ids[i as usize];
        let is_left = matches!(q.sources[i as usize].join, JoinKind::Left);
        let has_on = q.sources[i as usize].on.is_some();
        let mut stripped_ws: Vec<u64> = Vec::new();
        let mut packed = false;
        let mut packed_locals: Vec<u32> = Vec::new();
        let step = if i == 0 {
            JoinStep::Walk(Residual::All)
        } else if !matches!(q.sources[i as usize].tvf_kind, TvfKind::None) {
            JoinStep::Tvf(
                q.sources[i as usize].tvf_kind,
                q.sources[i as usize].tvf_args.clone(),
                Residual::All,
            )
        } else {
            let tidx = env.tables[id as usize].outer;
            let hint = &q.sources[i as usize].hint;
            let mut step_keys: Vec<JoinKey> = Vec::new();
            let mut step_on_flags: Vec<bool> = Vec::new();
            let mut step_w_cis: Vec<Option<u64>> = Vec::new();
            let mut has_on_key = false;
            if let Some(e) = q.sources[i as usize].on {
                collect_on_keys(q, t, n, i, starts[i as usize], e, all_safe, &mut step_keys);
                for _ in 0..step_keys.len() as u64 {
                    step_on_flags.push(true);
                    step_w_cis.push(None);
                }
                has_on_key = !step_keys.is_empty();
            }
            if matches!(q.sources[i as usize].join, JoinKind::Inner) {
                for ci in 0..wconj.len() as u64 {
                    if wconj[ci as usize].max_src != i {
                        continue;
                    }
                    let Some(k) = equi_key(
                        q,
                        t,
                        i,
                        starts[i as usize],
                        &placed,
                        wconj[ci as usize].expr,
                    ) else {
                        continue;
                    };
                    if push_unique_join_key(k, &mut step_keys) {
                        step_on_flags.push(false);
                        step_w_cis.push(Some(ci));
                    }
                }
            }
            let mut single_exprs: Vec<ExprId> = Vec::new();
            if all_safe && tidx.is_some() {
                // Single-table ON predicates filter only matches for this source,
                // safe for both INNER and LEFT JOIN. Single-table WHERE predicates
                // are pushed only for INNER JOIN so LEFT JOIN NULL padding stays intact.
                collect_single_on(q, t, n, i, &mut single_exprs);
                if matches!(q.sources[i as usize].join, JoinKind::Inner) {
                    for ci in 0..wconj.len() as u64 {
                        if wconj[ci as usize].srcs.len() == 1 && wconj[ci as usize].srcs[0] == i {
                            single_exprs.push(wconj[ci as usize].expr);
                        }
                    }
                }
            }
            if let Some(ti) = tidx
                && !single_exprs.is_empty()
            {
                ests[i as usize] = plan_src_access(
                    p,
                    q,
                    t,
                    schema,
                    ti,
                    hint,
                    starts[i as usize],
                    widths[i as usize],
                    &single_exprs,
                )?;
            }
            if !step_keys.is_empty() {
                let on_mode = if has_on_key {
                    ProbeOn::Strip(q.sources[i as usize].on.unwrap_or(step_keys[0].matched))
                } else if has_on {
                    ProbeOn::KeepAll
                } else {
                    ProbeOn::None
                };
                let idx_step = if let Some(ti) = tidx {
                    try_build_index_step_many(
                        q,
                        schema,
                        ti,
                        hint,
                        &step_keys,
                        &step_on_flags,
                        on_mode,
                        outer_est,
                        ests[i as usize].est_rows,
                    )?
                } else {
                    None
                };
                if let Some((built, stripped)) = idx_step {
                    if !(tail_where == TailWhere::Inline && is_secondary_index_step(&built)) {
                        for &ki in stripped.iter() {
                            if let Some(wci) = step_w_cis[ki as usize] {
                                stripped_ws.push(wci);
                            }
                        }
                    }
                    built
                } else {
                    if tidx.is_some() {
                        let (_, _, pk_flag, pk_locs) = materialize_src(
                            p,
                            q,
                            t,
                            schema,
                            env,
                            ids,
                            i,
                            starts[i as usize],
                            &scans[i as usize],
                            &ests[i as usize].access,
                            &single_exprs,
                            retained,
                            tuple,
                            tmp,
                        )?;
                        packed = pk_flag;
                        packed_locals = pk_locs;
                    }
                    let pkeys = pack_join_keys(&step_keys, packed, &packed_locals)?;
                    let (built, stripped) = build_probe_with_keys(
                        q,
                        &pkeys,
                        &step_on_flags,
                        &env.tables[id as usize],
                        &[],
                        false,
                        on_mode,
                        env.hash_key,
                        retained,
                    )?;
                    for &ki in stripped.iter() {
                        if let Some(wci) = step_w_cis[ki as usize] {
                            stripped_ws.push(wci);
                        }
                    }
                    plan = Plan::HashJoin;
                    built
                }
            } else {
                if tidx.is_some() {
                    let (_, _, pk_flag, pk_locs) = materialize_src(
                        p,
                        q,
                        t,
                        schema,
                        env,
                        ids,
                        i,
                        starts[i as usize],
                        &scans[i as usize],
                        &ests[i as usize].access,
                        &single_exprs,
                        retained,
                        tuple,
                        tmp,
                    )?;
                    packed = pk_flag;
                    packed_locals = pk_locs;
                }
                JoinStep::Walk(Residual::All)
            }
        };
        let mut post: Vec<ExprId> = Vec::new();
        if i + 1 < n || tail_where == TailWhere::Inline {
            for ci in 0..wconj.len() as u64 {
                if wconj[ci as usize].max_src == i && !contains_u64(&stripped_ws, ci) {
                    post.push(wconj[ci as usize].expr);
                }
            }
        }
        if i > 0 {
            outer_est = limit_cap_est(
                q,
                next_outer_est(outer_est, ests[i as usize].est_rows, &step, is_left),
            );
        }
        placed[i as usize] = true;
        steps.push(StepPlan {
            source: i,
            start: starts[i as usize],
            width: widths[i as usize],
            packed,
            packed_locals,
            step,
            on_filters: Vec::new(),
            post_filters: post,
        });
    }
    Ok((steps, plan, false))
}

/// Returns true when placing `s` now would move it ahead of an unplaced source
/// across a CROSS JOIN ordering fence.
pub fn cross_blocked(q: &Query, placed: &[bool], s: u64) -> bool {
    let mut fenced = false;
    let mut j = s;
    while j > 0 {
        if q.sources[j as usize].cross {
            fenced = true;
        }
        j -= 1;
        if fenced && !placed[j as usize] {
            return true;
        }
    }
    false
}

pub fn can_probe_source_zero(
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    ests: &[SourceEstimate],
    conjuncts: &[Conjunct],
    outer_est: u64,
) -> bool {
    let Some(ti) = env.tables[ids[0] as usize].outer else {
        return true;
    };
    let n = ids.len() as u64;
    let mut placed = vec![false; n as usize];
    for u in 1..n {
        if q.sources[u as usize].cross {
            break;
        }
        placed[u as usize] = true;
    }
    let mut keys: Vec<JoinKey> = Vec::new();
    for ci in 0..conjuncts.len() as u64 {
        if conjuncts[ci as usize].assigned {
            continue;
        }
        let Some(k) = equi_key(q, t, 0, starts[0], &placed, conjuncts[ci as usize].expr) else {
            continue;
        };
        let _ = push_unique_join_key(k, &mut keys);
    }
    if keys.is_empty() {
        return false;
    }
    if let Some(pm) = find_best_join_probe(
        schema,
        &schema.tables[ti as usize],
        &q.sources[0].hint,
        &keys,
    ) {
        return should_use_join_probe(pm, keys.len() as u64, outer_est, ests[0].est_rows);
    }
    false
}

pub fn can_probe_neighbor(
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    ests: &[SourceEstimate],
    conjuncts: &[Conjunct],
    s: u64,
) -> bool {
    let n = ids.len() as u64;
    let mut placed = vec![false; n as usize];
    placed[s as usize] = true;
    for u in 0..n {
        if u == s || cross_blocked(q, &placed, u) {
            continue;
        }
        let Some(ti) = env.tables[ids[u as usize] as usize].outer else {
            continue;
        };
        if ests[u as usize].est_rows < MIN_INDEX_PROBE_ROWS {
            continue;
        }
        let mut keys: Vec<JoinKey> = Vec::new();
        for ci in 0..conjuncts.len() as u64 {
            if conjuncts[ci as usize].assigned {
                continue;
            }
            let Some(k) = equi_key(
                q,
                t,
                u,
                starts[u as usize],
                &placed,
                conjuncts[ci as usize].expr,
            ) else {
                continue;
            };
            let _ = push_unique_join_key(k, &mut keys);
        }
        if !keys.is_empty()
            && find_best_join_probe(
                schema,
                &schema.tables[ti as usize],
                &q.sources[u as usize].hint,
                &keys,
            )
            .is_some()
        {
            return true;
        }
    }
    false
}

pub fn choose_first_inner(
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    ests: &[SourceEstimate],
    conjuncts: &[Conjunct],
) -> Option<u64> {
    let n = ids.len() as u64;
    let mut best: Option<u64> = None;
    let mut best_rows = u64::MAX;
    for s in 0..n {
        if s > 0 && q.sources[s as usize].cross {
            break;
        }
        let is_small_selective = ests[s as usize].selective
            || (env.tables[ids[s as usize] as usize].outer.is_none()
                && ests[s as usize].est_rows <= 1);
        if !is_small_selective {
            continue;
        }
        if !can_probe_neighbor(q, t, schema, env, ids, starts, ests, conjuncts, s) {
            continue;
        }
        if s > 0 {
            let s_est = limit_cap_est(q, ests[s as usize].est_rows.max(1));
            if !can_probe_source_zero(q, t, schema, env, ids, starts, ests, conjuncts, s_est) {
                continue;
            }
        }
        if ests[s as usize].est_rows < best_rows {
            best_rows = ests[s as usize].est_rows;
            best = Some(s);
        }
    }
    if best.is_some() {
        return best;
    }
    // Keep source 0 when it is a base table so hash joins stream it without
    // materialization and preserve existing FROM-order tie breaks.
    if env.tables[ids[0] as usize].outer.is_some() {
        return Some(0);
    }
    None
}

pub fn plan_inner(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    widths: &[u64],
    scans: &[SourceScan],
    ests: &mut Vec<SourceEstimate>,
    base_plan: Plan,
    conjuncts: &mut Vec<Conjunct>,
    retained: &mut u64,
    tuple: &mut Tuple,
    tmp: &mut Bytes,
) -> Result<InnerPlan, Error> {
    plan_inner_with(
        p,
        q,
        t,
        schema,
        env,
        ids,
        starts,
        widths,
        scans,
        ests,
        base_plan,
        conjuncts,
        TailWhere::Defer,
        retained,
        tuple,
        tmp,
    )
}

pub fn plan_inner_with(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    starts: &[u64],
    widths: &[u64],
    scans: &[SourceScan],
    ests: &mut Vec<SourceEstimate>,
    base_plan: Plan,
    conjuncts: &mut Vec<Conjunct>,
    tail_where: TailWhere,
    retained: &mut u64,
    tuple: &mut Tuple,
    tmp: &mut Bytes,
) -> Result<InnerPlan, Error> {
    let n = ids.len() as u64;
    let plan = base_plan;
    let mut single_ids_by_src = Vec::with_capacity(n as usize);
    let mut single_exprs_by_src = Vec::with_capacity(n as usize);
    for s in 0..n {
        let mut sids: Vec<u64> = Vec::new();
        let mut sexprs: Vec<ExprId> = Vec::new();
        for ci in 0..conjuncts.len() as u64 {
            if conjuncts[ci as usize].srcs.len() == 1 && conjuncts[ci as usize].srcs[0] == s {
                sids.push(ci);
                sexprs.push(conjuncts[ci as usize].expr);
            }
        }
        single_ids_by_src.push(sids);
        single_exprs_by_src.push(sexprs);
    }
    for s in 0..n {
        if matches!(ests[s as usize].access, SourceAccess::Empty) {
            return Ok(InnerPlan {
                steps: Vec::new(),
                plan,
                empty: true,
            });
        }
        if env.tables[ids[s as usize] as usize].outer.is_none()
            && env.tables[ids[s as usize] as usize].rows.is_empty()
        {
            return Ok(InnerPlan {
                steps: Vec::new(),
                plan,
                empty: true,
            });
        }
    }
    // Resolve unlinked point-rowid predicates eagerly (1 seek) so a missing key
    // short-circuits before scanning any full table.
    for s in 0..n {
        if matches!(ests[s as usize].access, SourceAccess::RowidPoint(_))
            && scans[s as usize].is_base
            && !can_probe_neighbor(q, t, schema, env, ids, starts, ests, conjuncts, s)
        {
            let (count, filtered) = ensure_materialized(
                p,
                q,
                t,
                schema,
                env,
                ids,
                s,
                starts[s as usize],
                &scans[s as usize],
                &ests[s as usize].access,
                &single_exprs_by_src[s as usize],
                retained,
                tuple,
                tmp,
            )?;
            if filtered {
                for &ci in single_ids_by_src[s as usize].iter() {
                    conjuncts[ci as usize].assigned = true;
                }
            }
            if count == 0 {
                return Ok(InnerPlan {
                    steps: Vec::new(),
                    plan,
                    empty: true,
                });
            }
            ests[s as usize] = SourceEstimate {
                access: SourceAccess::Materialized(count),
                table_rows: count,
                est_rows: count,
                selective: count <= 1,
            };
        }
    }
    let mut kept = Vec::with_capacity(n as usize);
    let mut is_packed_mat = vec![false; n as usize];
    for s in 0..n {
        if env.tables[ids[s as usize] as usize].outer.is_none() && scans[s as usize].is_base {
            is_packed_mat[s as usize] = true;
            kept.push(Kept {
                active: false,
                applied: false,
                rows: Vec::new(),
            });
            continue;
        }
        if env.tables[ids[s as usize] as usize].outer.is_none()
            && !single_exprs_by_src[s as usize].is_empty()
        {
            let rel = &env.tables[ids[s as usize] as usize];
            let res = filter_source(
                q,
                t,
                rel,
                starts[s as usize],
                widths[s as usize],
                &single_exprs_by_src[s as usize],
                retained,
                tuple,
                tmp,
            )?;
            if res.applied {
                for &ci in single_ids_by_src[s as usize].iter() {
                    conjuncts[ci as usize].assigned = true;
                }
                let count: u64 = if res.active {
                    res.rows.len() as u64
                } else {
                    rel.rows.len() as u64
                };
                if count == 0 {
                    return Ok(InnerPlan {
                        steps: Vec::new(),
                        plan,
                        empty: true,
                    });
                }
                ests[s as usize].est_rows = count;
            }
            kept.push(res);
        } else {
            kept.push(Kept {
                active: false,
                applied: false,
                rows: Vec::new(),
            });
        }
    }
    if conjuncts.is_empty() {
        let mut steps = Vec::with_capacity(n as usize);
        for s in 0..n {
            let mut packed = false;
            let mut packed_locals: Vec<u32> = Vec::new();
            if s > 0 && env.tables[ids[s as usize] as usize].outer.is_some() {
                let (count, _, pk_flag, pk_locs) = materialize_src(
                    p,
                    q,
                    t,
                    schema,
                    env,
                    ids,
                    s,
                    starts[s as usize],
                    &scans[s as usize],
                    &ests[s as usize].access,
                    &[],
                    retained,
                    tuple,
                    tmp,
                )?;
                if count == 0 {
                    return Ok(InnerPlan {
                        steps: Vec::new(),
                        plan,
                        empty: true,
                    });
                }
                packed = pk_flag;
                packed_locals = pk_locs;
            }
            steps.push(StepPlan {
                source: s,
                start: starts[s as usize],
                width: widths[s as usize],
                packed,
                packed_locals,
                step: JoinStep::Walk(Residual::None),
                on_filters: Vec::new(),
                post_filters: Vec::new(),
            });
        }
        return Ok(InnerPlan {
            steps,
            plan,
            empty: false,
        });
    }
    let mut forced_first = choose_first_inner(q, t, schema, env, ids, starts, ests, conjuncts);
    let mut need_probe_zero = false;
    if let Some(first) = forced_first
        && first > 0
        && env.tables[ids[0] as usize].outer.is_some()
    {
        if order_probes_source_zero(q, t, schema, env, ids, starts, ests, conjuncts, first)? {
            need_probe_zero = true;
        } else {
            forced_first = Some(0);
        }
    }
    if need_probe_zero {
        let saved_env_retained = env.retained;
        let saved_retained = *retained;
        let mut orig_outer = Vec::with_capacity(n as usize);
        let mut saved_est_rows = Vec::with_capacity(n as usize);
        let mut saved_kept = Vec::with_capacity(n as usize);
        for s in 0..n {
            orig_outer.push(env.tables[ids[s as usize] as usize].outer);
            saved_est_rows.push(ests[s as usize].est_rows);
            let rows = if kept[s as usize].active {
                kept[s as usize].rows.clone()
            } else {
                Vec::new()
            };
            saved_kept.push(rows);
        }
        match plan_inner_order(
            p,
            q,
            t,
            schema,
            env,
            ids,
            starts,
            widths,
            scans,
            ests,
            plan,
            conjuncts,
            &single_ids_by_src,
            &single_exprs_by_src,
            &mut kept,
            &is_packed_mat,
            forced_first,
            true,
            tail_where,
            retained,
            tuple,
            tmp,
        )? {
            Some(built) => return Ok(built),
            None => {}
        }
        // Restore any intermediate state mutated before source 0 lost its probe,
        // then replan with source 0 streamed first.
        for s in 0..n {
            if let Some(tidx) = orig_outer[s as usize]
                && env.tables[ids[s as usize] as usize].outer.is_none()
            {
                let table = &schema.tables[tidx as usize];
                let mut rel = table_description(table, !table.without_rowid);
                rel.outer = Some(tidx);
                env.tables[ids[s as usize] as usize] = rel;
            }
            ests[s as usize].est_rows = saved_est_rows[s as usize];
            if kept[s as usize].active {
                kept[s as usize].rows = std::mem::take(&mut saved_kept[s as usize]);
            }
        }
        env.retained = saved_env_retained;
        *retained = saved_retained;
        forced_first = Some(0);
    }
    match plan_inner_order(
        p,
        q,
        t,
        schema,
        env,
        ids,
        starts,
        widths,
        scans,
        ests,
        plan,
        conjuncts,
        &single_ids_by_src,
        &single_exprs_by_src,
        &mut kept,
        &is_packed_mat,
        forced_first,
        false,
        tail_where,
        retained,
        tuple,
        tmp,
    )? {
        Some(built) => Ok(built),
        None => Err(Error::Corrupt),
    }
}
