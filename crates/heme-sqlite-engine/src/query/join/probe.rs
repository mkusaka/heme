use crate::*;

pub fn build_lookup_rows_with_keys(
    keys: &[JoinKey],
    rel: &Relation,
    keep: &[u64],
    use_keep: bool,
    hash_key: SipKey,
    retained: &mut u64,
) -> Result<Lookup, Error> {
    let mut owned_keys = Vec::with_capacity(keys.len());
    for &k in keys.iter() {
        owned_keys.push(k);
    }
    let key_has_real = vec![false; keys.len()];
    let mut index = Lookup {
        keys: owned_keys,
        positions: SecureMap::with_key(hash_key),
        runs: Vec::new(),
        key_has_real,
    };
    let mut bytes = Bytes::new();
    let mut scratch = Bytes::new();
    let mut max_key_seen: u64 = 0;
    let count: u64 = if use_keep {
        keep.len() as u64
    } else {
        rel.rows.len() as u64
    };
    for pos in 0..count {
        let at: u64 = if use_keep { keep[pos as usize] } else { pos };
        let has_null = 'find_1: {
            for ki in 0..keys.len() as u64 {
                if owned_is_null(&rel.rows[at as usize].vals[keys[ki as usize].right as usize]) {
                    break 'find_1 true;
                }
            }
            false
        };
        if has_null {
            continue;
        }
        let headroom: u64 = if *retained >= MAX_RETAINED {
            0
        } else {
            MAX_RETAINED - *retained
        };
        let new_cap: u64 = if headroom > 112 { headroom - 112 } else { 0 };
        let key_cap = max_key_seen.max(new_cap);
        bytes.clear();
        for ki in 0..keys.len() as u64 {
            let k = keys[ki as usize];
            let v = &rel.rows[at as usize].vals[k.right as usize];
            if matches!(v, OwnedVal::Real(_)) {
                index.key_has_real[ki as usize] = true;
            }
            let data = match v {
                OwnedVal::Text(s) => s,
                OwnedVal::Blob(b) => b,
                _ => &b""[..],
            };
            append_join_bytes_capped(
                k,
                owned_ref(v, 0, BytesIn::Row),
                Buf {
                    row: data,
                    lits: b"",
                    agg: b"",
                },
                key_cap,
                &mut scratch,
                &mut bytes,
            )?;
        }
        if let Some(slot) = index
            .positions
            .index_of_slice_opt(&bytes)
            .ok_or(NotFound {})
            .ok()
        {
            charge(retained, 16)?;
            let id = index.positions.values[slot as usize];
            index.runs[id as usize].push(at);
        } else {
            charge(retained, bytes.len() as u64 + 112)?;
            if bytes.len() as u64 > max_key_seen {
                max_key_seen = bytes.len() as u64;
            }
            {
                let v = index.runs.len() as u64;
                index.positions.insert(own_bytes(&bytes), v)
            };
            index.runs.push(vec![at]);
        }
    }
    Ok(index)
}

pub fn build_lookup_with_key(
    k: JoinKey,
    rel: &Relation,
    hash_key: SipKey,
    retained: &mut u64,
) -> Result<Lookup, Error> {
    let ks: Vec<JoinKey> = vec![k];
    build_lookup_rows_with_keys(&ks, rel, &[], false, hash_key, retained)
}

#[derive(Clone, Copy, Debug)]
pub enum ProbeOn {
    None,
    KeepAll,
    Strip(ExprId),
}

pub fn probe_residual_many(q: &Query, on: ProbeOn, skipped: &[ExprId]) -> Residual {
    match on {
        ProbeOn::None => Residual::None,
        ProbeOn::KeepAll => Residual::All,
        ProbeOn::Strip(root) => strip_on_many(q, root, skipped),
    }
}

pub fn collect_stripped_on_exprs(
    keys: &[JoinKey],
    on_flags: &[bool],
    stripped_idxs: &[u64],
) -> Vec<ExprId> {
    let mut out = Vec::with_capacity(stripped_idxs.len());
    for &j in stripped_idxs.iter() {
        if on_flags.is_empty() || on_flags[j as usize] {
            out.push(keys[j as usize].matched);
        }
    }
    out
}

pub fn build_probe_with_keys(
    q: &Query,
    keys: &[JoinKey],
    on_flags: &[bool],
    rel: &Relation,
    keep: &[u64],
    use_keep: bool,
    on: ProbeOn,
    hash_key: SipKey,
    retained: &mut u64,
) -> Result<(JoinStep, Vec<u64>), Error> {
    if keys.len() == 1 {
        let k = keys[0];
        if let Some(ilookup) =
            build_int_lookup_rows_with_key(k, rel, keep, use_keep, hash_key, retained)
        {
            let stripped = if k.can_strip { vec![0] } else { Vec::new() };
            let on_exprs = collect_stripped_on_exprs(keys, on_flags, &stripped);
            let res = probe_residual_many(q, on, &on_exprs);
            return Ok((JoinStep::ProbeInt(ilookup, res), stripped));
        }
    } else if keys.len() == 2 {
        let k0 = keys[0];
        let k1 = keys[1];
        if let Some(ilookup2) =
            build_int2_lookup_rows(k0, k1, rel, keep, use_keep, hash_key, retained)
        {
            let mut stripped: Vec<u64> = Vec::new();
            if k0.can_strip {
                stripped.push(0);
            }
            if k1.can_strip {
                stripped.push(1);
            }
            let on_exprs = collect_stripped_on_exprs(keys, on_flags, &stripped);
            let res = probe_residual_many(q, on, &on_exprs);
            return Ok((JoinStep::ProbeInt2(ilookup2, res), stripped));
        }
    }
    let lookup = build_lookup_rows_with_keys(keys, rel, keep, use_keep, hash_key, retained)?;
    let mut stripped: Vec<u64> = Vec::new();
    for j in 0..keys.len() as u64 {
        let k = keys[j as usize];
        if k.can_strip && matches!(k.mode, KeyCoercion::Direct) && !lookup.key_has_real[j as usize]
        {
            stripped.push(j);
        }
    }
    let on_exprs = collect_stripped_on_exprs(keys, on_flags, &stripped);
    let res = probe_residual_many(q, on, &on_exprs);
    Ok((JoinStep::Probe(lookup, res), stripped))
}

#[derive(Debug)]
pub struct Tuple {
    pub values: Vec<Val>,
    pub bytes: Bytes,
    pub key: Bytes,
    pub key_peak: u64,
    pub steps: u64,
    pub sql: SqlState,
    pub fast: bool,
    pub skip_filter: bool,
    pub tvf_guard_end: u64,
    pub guard_skipped: bool,
    pub pending_inner_res: Residual,
    pub memo_gen: u64,
    pub usable: u64,
    pub max_pg: u64,
    pub reachable: u64,
    pub direct_cols: Vec<u32>,
}

pub fn tuple_view<'a>(tuple: &'a Tuple, t: TableRef<'a>, empty: &'a [u64]) -> RowView<'a> {
    RowView {
        table: t,
        payload: &tuple.bytes,
        types: empty,
        offsets: empty,
        rowid: 0,
        values: &tuple.values,
        aggs: &(&tuple.values)[..0],
        sql: tuple.sql,
        wins: None,
        missing: false,
    }
}

#[inline(always)]
pub fn cmp_i64_op(op: u8, a: i64, b: i64) -> bool {
    if op == CMP_EQ {
        a == b
    } else if op == CMP_NE {
        a != b
    } else if op == CMP_LT {
        a < b
    } else if op == CMP_LE {
        a <= b
    } else if op == CMP_GT {
        a > b
    } else {
        a >= b
    }
}

#[inline]
pub fn eval_pred_fast(
    q: &Query,
    t: TableRef<'_>,
    e: ExprId,
    tuple: &Tuple,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    if tuple.fast && t.rowid_alias.is_none() {
        let bound = (tuple.values.len() as u64).min(t.cols.len() as u64);
        match q.exprs[e.raw as usize].kind {
            ExprKind::Bin(bn) if bn.op >= CMP_EQ && bn.op <= CMP_GE => {
                let lk = q.exprs[bn.lhs.raw as usize].kind;
                let rk = q.exprs[bn.rhs.raw as usize].kind;
                if let ExprKind::Col(a) = lk
                    && a != ROWID_COL
                    && (a as u64) < bound
                    && let Val::Int(va) = tuple.values[a as usize]
                {
                    if let ExprKind::Col(b) = rk
                        && b != ROWID_COL
                        && (b as u64) < bound
                        && let Val::Int(vb) = tuple.values[b as usize]
                    {
                        return Ok(cmp_i64_op(bn.op, va, vb));
                    }
                    if let ExprKind::Lit(Val::Int(vb)) = rk {
                        return Ok(cmp_i64_op(bn.op, va, vb));
                    }
                } else if let ExprKind::Col(b) = rk
                    && b != ROWID_COL
                    && (b as u64) < bound
                    && let Val::Int(vb) = tuple.values[b as usize]
                    && let ExprKind::Lit(Val::Int(va)) = lk
                {
                    return Ok(cmp_i64_op(bn.op, va, vb));
                }
            }
            ExprKind::CmpCol(x) if x.op >= CMP_EQ && x.op <= CMP_GE => {
                if let Val::Int(vb) = x.lit
                    && x.col != ROWID_COL
                    && (x.col as u64) < bound
                    && let Val::Int(va) = tuple.values[x.col as usize]
                {
                    return Ok(cmp_i64_op(x.op, va, vb));
                }
            }
            ExprKind::Between(bt) if !bt.negated => {
                if let ExprKind::Col(a) = q.exprs[bt.operand.raw as usize].kind
                    && a != ROWID_COL
                    && (a as u64) < bound
                    && let Val::Int(va) = tuple.values[a as usize]
                    && let ExprKind::Lit(Val::Int(lv)) = q.exprs[bt.lo.raw as usize].kind
                    && let ExprKind::Lit(Val::Int(hv)) = q.exprs[bt.hi.raw as usize].kind
                {
                    return Ok(va >= lv && va <= hv);
                }
            }
            _ => {}
        }
    }
    tmp.clear();
    Ok(matches!(
        predicate(q, &tuple_view(tuple, t, &[]), e, tmp)?,
        Tri::True
    ))
}

#[inline]
pub fn eval_filters(
    q: &Query,
    t: TableRef<'_>,
    filters: &[ExprId],
    tuple: &Tuple,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    for &e in filters.iter() {
        if !eval_pred_fast(q, t, e, tuple, tmp)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[inline]
pub fn eval_residual(
    q: &Query,
    t: TableRef<'_>,
    source: u64,
    res: Residual,
    tuple: &Tuple,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    match res {
        Residual::None => Ok(true),
        Residual::One(e) => eval_pred_fast(q, t, e, tuple, tmp),
        Residual::All => {
            if let Some(e) = q.sources[source as usize].on {
                return eval_pred_fast(q, t, e, tuple, tmp);
            }
            Ok(true)
        }
    }
}

pub fn load_fields_into_tuple(
    src: TableRef<'_>,
    sscan: &SourceScan,
    payload: &[u8],
    rowid: i64,
    rec: &Rec,
    start: u64,
    tuple: &mut Tuple,
    cell_tmp: &mut Bytes,
) -> Result<(), Error> {
    let row = RowView {
        table: src,
        payload,
        rowid,
        types: &rec.types,
        offsets: &rec.offs,
        aggs: &[],
        values: &[],
        sql: sscan.scan.sql,
        wins: None,
        missing: false,
    };
    let rowid_off: u64 = if sscan.has_rowid { 1 } else { 0 };
    if sscan.has_rowid && sscan.need_rowid {
        tuple.values[start as usize] = Val::Int(rowid);
    }
    for &col in sscan.demanded.iter() {
        cell_tmp.clear();
        let v = read_col(&sscan.scan, &row, col, cell_tmp)?;
        let dst: u64 = start + rowid_off + col as u64;
        if class_rank(v) < 2 {
            tuple.values[dst as usize] = v;
            continue;
        }
        let buf = Buf {
            row: payload,
            lits: &sscan.scan.lits,
            agg: cell_tmp,
        };
        let data = val_bytes(v, buf);
        let at = tuple.bytes.len() as u64;
        if at + data.len() as u64 > MAX_BUFFERED_RECORD {
            return Err(Error::ResourceLimit);
        }
        tuple.bytes.push_bytes(data);
        tuple.values[dst as usize] = byte_value(
            is_text(v),
            at as u32,
            data.len() as u64 as u32,
            BytesIn::Row,
        );
    }
    Ok(())
}

#[inline]
pub fn clear_packed_tuple(packed_locals: &[u32], start: u64, bytes: u64, tuple: &mut Tuple) {
    for &loc in packed_locals.iter() {
        tuple.values[(start + loc as u64) as usize] = Val::Null;
    }
    tuple.bytes.truncate(bytes as usize);
}

/// Decodes demanded fields of a local 1-byte-header SQLite record directly into
/// `tuple` without filling `Rec` offset vectors. Returns `false` (leaving
/// `tuple.bytes` truncated back) for short records, reals, multi-byte serial
/// types, or headers requiring full `record_prefix` validation.
#[inline]
pub fn load_local_fast(
    payload: &[u8],
    rowid: i64,
    sscan: &SourceScan,
    start: u64,
    tuple: &mut Tuple,
) -> Result<bool, Error> {
    let need = sscan.fast_need as u64;
    if need == 0 {
        if sscan.has_rowid && sscan.need_rowid {
            tuple.values[start as usize] = Val::Int(rowid);
        }
        for i in 0..sscan.fast_count as u64 {
            tuple.values[start.wrapping_add(sscan.fast_dst[i as usize] as u64) as usize] =
                Val::Int(rowid);
        }
        return Ok(true);
    }
    if payload.is_empty() {
        return Ok(false);
    }
    let hb = payload[0];
    if hb == 0 || hb >= 0x80 {
        return Ok(false);
    }
    let hlen = hb as u64;
    if payload.len() > 65535 || hlen > payload.len() as u64 || hlen <= need {
        return Ok(false);
    }
    let mut stypes = [0; 8];
    let mut offs = [0; 8];
    let mut body = hlen;
    for k in 0..need {
        let st = payload[1u64.wrapping_add(k) as usize];
        if st >= 0x80 || st == 10 || st == 11 {
            return Ok(false);
        }
        let w = fast_serial_len(st);
        if w > (payload.len() as u64).wrapping_sub(body) {
            return Ok(false);
        }
        stypes[k as usize] = st;
        offs[k as usize] = body as u16;
        body = body.wrapping_add(w);
    }
    if 1u64.wrapping_add(need) == hlen && body != payload.len() as u64 {
        return Ok(false);
    }
    let mark = tuple.bytes.len() as u64;
    if sscan.has_rowid && sscan.need_rowid {
        tuple.values[start as usize] = Val::Int(rowid);
    }
    for i in 0..sscan.fast_count as u64 {
        let dst: u64 = start.wrapping_add(sscan.fast_dst[i as usize] as u64);
        let slot = sscan.fast_slot[i as usize];
        if slot == 0xff {
            tuple.values[dst as usize] = Val::Int(rowid);
            continue;
        }
        let st = stypes[slot as u64 as usize];
        let off = offs[slot as u64 as usize] as u64;
        if st == 0 {
            tuple.values[dst as usize] = Val::Null;
        } else if st <= 9 {
            if st == 7 {
                tuple.bytes.truncate(mark as usize);
                return Ok(false);
            }
            let iv = read_int_fast(payload, off, st);
            tuple.values[dst as usize] = if sscan.fast_real[i as usize] {
                Val::Real(iv as f64)
            } else {
                Val::Int(iv)
            };
        } else {
            let w = (st.wrapping_sub(12) >> 1u8) as u64;
            let at = tuple.bytes.len() as u64;
            if w > MAX_BUFFERED_RECORD || at > MAX_BUFFERED_RECORD.wrapping_sub(w) {
                return Err(Error::ResourceLimit);
            }
            tuple
                .bytes
                .push_bytes(&payload[off as usize..off.wrapping_add(w) as usize]);
            tuple.values[dst as usize] =
                byte_value((st & 1) == 1, at as u32, w as u32, BytesIn::Row);
        }
    }
    Ok(true)
}

#[inline(always)]
pub fn slot_still_valid(pool: &BufferPool, slot: u32, pgno: u32, inc: u64, content: u64) -> bool {
    let s = slot as u64;
    if s >= pool.frames.len() as u64 {
        return false;
    }
    if let Some(f) = pool.frames[s as usize] {
        return f.incarnation.raw == inc
            && f.content.raw == content
            && f.tag.page.raw == pgno
            && !matches!(f.tag.version, VersionKey::Private(_));
    }
    false
}

#[inline(always)]
pub fn memo_slot_fast(p: &mut Pager, cur: u32, gen_: u64) -> Result<u32, Error> {
    if p.memo.gen_ == gen_ {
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
                    return Ok(m.slot);
                }
            }
        }
    }
    Ok(EMPTY_SLOT)
}

#[cold]
pub fn fetch_table_layout_cold(p: &mut Pager, cur: u32, gen_: u64) -> Result<u32, Error> {
    let tk = seek_fetch_ticket(p, cur, gen_)?;
    let _ = seek_layout(&mut p.pool, tk)?;
    Ok(tk.slot.raw)
}

#[inline(always)]
pub fn init_tuple_snap(p: &mut Pager, tuple: &mut Tuple) {
    if p.fast_paths {
        let gen_ = seek_memo_gen_fast(p);
        if gen_ != 0 && matches!(p.phase, Phase::Snapshot) {
            tuple.memo_gen = gen_;
            tuple.usable = usable(p);
            tuple.max_pg = page_count(p);
            tuple.reachable = reachable_pages(p);
            return;
        }
    }
    tuple.memo_gen = 0;
}

#[inline]
pub fn table_leaf_cell_fast(page: &[u8], h: PageLayout, i: u64) -> Option<TableCell> {
    let u = page.len() as u64;
    if u < 256
        || h.content > u
        || h.first > h.content
        || i >= h.count
        || i >= (h.content.wrapping_sub(h.first) >> 1)
    {
        return None;
    }
    let off = load_u16_be(page, h.first.wrapping_add(i << 1)) as u64;
    if off < h.content || off.wrapping_add(3) > u {
        return None;
    }
    let b0 = page[off as usize];
    if b0 == 0 || b0 >= 0x80 {
        return None;
    }
    let total = b0 as u64;
    let r0 = page[off.wrapping_add(1) as usize];
    let rowid: i64;
    let body: u64;
    if r0 < 0x80 {
        rowid = r0 as i64;
        body = off.wrapping_add(2);
    } else {
        let r1 = page[off.wrapping_add(2) as usize];
        if r1 < 0x80 {
            rowid = ((((r0 & 0x7f) as u64) << 7) | r1 as u64) as i64;
            body = off.wrapping_add(3);
        } else if off.wrapping_add(4) <= u && page[off.wrapping_add(3) as usize] < 0x80 {
            rowid = ((((r0 & 0x7f) as u64) << 14)
                | (((r1 & 0x7f) as u64) << 7)
                | page[off.wrapping_add(3) as usize] as u64) as i64;
            body = off.wrapping_add(4);
        } else {
            return None;
        }
    }
    if total > u.wrapping_sub(body) {
        return None;
    }
    Some(TableCell {
        rowid,
        payload_off: body,
        total,
        local: total,
    })
}

/// Resolves the table leaf frame for `target`, populating `ps.leaf_*` and
/// returning its pool slot index (or `EMPTY_SLOT` to fall back).
pub fn seek_rowid_leaf_fast(
    p: &mut Pager,
    root: u32,
    target: i64,
    gen_: u64,
    max_pg: u64,
    u: u64,
    ps: &mut ProbeState,
) -> Result<u32, Error> {
    if ps.leaf_gen == gen_
        && ps.leaf_root == root
        && ps.leaf_layout.header.count > 0
        && target >= ps.leaf_layout.low
        && target <= ps.leaf_layout.high
        && target >= ps.leaf_bounds.lo
        && target <= ps.leaf_bounds.hi
        && p.memo.gen_ == gen_
        && slot_still_valid(
            &p.pool,
            ps.leaf_slot,
            ps.leaf_pgno,
            ps.leaf_inc,
            ps.leaf_content,
        )
    {
        count_request(p)?;
        return Ok(ps.leaf_slot);
    }
    let mut bounds = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    let mut strict = true;
    let mut root_budget: u64 = 1;
    let mut sub_budget: u64 = 1;
    let mut pend: u64 = 0;
    let mut cur = root;
    let mut start_depth: u64 = 0;
    if ps.root_gen == gen_
        && ps.root_pgno == root
        && p.memo.gen_ == gen_
        && slot_still_valid(&p.pool, ps.root_slot, root, ps.root_inc, ps.root_content)
    {
        count_request(p)?;
        if ps.root_layout.header.kind == PAGE_LEAF_TABLE {
            if ps.root_layout.header.count == 0 {
                ps.leaf_gen = 0;
                ps.leaf_layout = ps.root_layout;
                ps.leaf_bounds = RowRange {
                    lo: i64::MIN,
                    hi: i64::MAX,
                };
                ps.leaf_strict_bounds = true;
                ps.leaf_root_budget = 1;
                ps.leaf_sub_budget = 1;
                ps.leaf_depth = 0;
                return Ok(ps.root_slot);
            }
            ps.leaf_gen = gen_;
            ps.leaf_root = root;
            ps.leaf_pgno = root;
            ps.leaf_slot = ps.root_slot;
            ps.leaf_inc = ps.root_inc;
            ps.leaf_content = ps.root_content;
            ps.leaf_layout = ps.root_layout;
            ps.leaf_bounds = RowRange {
                lo: i64::MIN,
                hi: i64::MAX,
            };
            ps.leaf_strict_bounds = true;
            ps.leaf_root_budget = 1;
            ps.leaf_sub_budget = 1;
            ps.leaf_depth = 0;
            return Ok(ps.root_slot);
        }
        let rh = ps.root_layout.header;
        root_budget = rh.count + 2;
        if rh.count == 0 || ps.root_layout.high == i64::MAX {
            strict = false;
        } else {
            pend = rh.count;
        }
        let next: u32 = {
            let page = &p.pool.slabs[ps.root_slot as u64 as usize][..u as usize];
            table_child(page, ps.root_layout, target, &mut bounds)?
        };
        if next < 2 {
            return Ok(EMPTY_SLOT);
        }
        if next == root {
            strict = false;
        }
        cur = next;
        start_depth = 1;
    }
    for depth in start_depth..MAX_BTREE_DEPTH {
        if cur < 2 || cur as u64 > max_pg {
            return Ok(EMPTY_SLOT);
        }
        let mut slot: u32 = memo_slot_fast(p, cur, gen_)?;
        if slot == EMPTY_SLOT {
            slot = fetch_table_layout_cold(p, cur, gen_)?;
        }
        let mut s = SeekLayout {
            header: PageLayout {
                kind: 0,
                first: 0,
                count: 0,
                content: 0,
            },
            low: 0,
            high: 0,
        };
        let mut inc: u64 = 0;
        let mut content: u64 = 0;
        let mut have_layout = false;
        if let Some(f) = p.pool.frames[slot as u64 as usize]
            && let LayoutProof::Table(epoch, layout) = f.layout
            && epoch.raw == f.content.raw
        {
            s = layout;
            inc = f.incarnation.raw;
            content = f.content.raw;
            have_layout = true;
        }
        if !have_layout {
            slot = fetch_table_layout_cold(p, cur, gen_)?;
            if let Some(f) = p.pool.frames[slot as u64 as usize]
                && let LayoutProof::Table(epoch, layout) = f.layout
                && epoch.raw == f.content.raw
            {
                s = layout;
                inc = f.incarnation.raw;
                content = f.content.raw;
                have_layout = true;
            }
            if !have_layout {
                return Ok(EMPTY_SLOT);
            }
        }
        let h = s.header;
        if depth == 0 && p.memo.gen_ == gen_ {
            ps.root_gen = gen_;
            ps.root_pgno = root;
            ps.root_slot = slot;
            ps.root_inc = inc;
            ps.root_content = content;
            ps.root_layout = s;
        }
        if h.kind == PAGE_LEAF_TABLE {
            if h.count == 0 {
                if depth != 0 {
                    return Ok(EMPTY_SLOT);
                }
                ps.leaf_gen = 0;
                ps.leaf_layout = s;
                ps.leaf_bounds = RowRange {
                    lo: i64::MIN,
                    hi: i64::MAX,
                };
                ps.leaf_strict_bounds = true;
                ps.leaf_root_budget = 1;
                ps.leaf_sub_budget = 1;
                ps.leaf_depth = 0;
                return Ok(slot);
            }
            let leaf_need: u64 = depth + 1;
            if leaf_need > sub_budget {
                sub_budget = leaf_need;
            }
            ps.leaf_gen = if p.memo.gen_ == gen_ { gen_ } else { 0 };
            ps.leaf_root = root;
            ps.leaf_pgno = cur;
            ps.leaf_slot = slot;
            ps.leaf_inc = inc;
            ps.leaf_content = content;
            ps.leaf_layout = s;
            ps.leaf_bounds = bounds;
            ps.leaf_strict_bounds = strict;
            ps.leaf_root_budget = root_budget;
            ps.leaf_sub_budget = sub_budget;
            ps.leaf_depth = depth;
            return Ok(slot);
        }
        if h.kind != PAGE_INTERIOR_TABLE {
            return Ok(EMPTY_SLOT);
        }
        if depth == 0 {
            root_budget = h.count + 2;
        } else {
            let need: u64 = depth + 2 + h.count + pend;
            if need > sub_budget {
                sub_budget = need;
            }
        }
        if h.count == 0 || s.low < bounds.lo || s.high >= bounds.hi {
            strict = false;
        } else {
            pend += h.count;
        }
        let next: u32 = {
            let page = &p.pool.slabs[slot as u64 as usize][..u as usize];
            table_child(page, s, target, &mut bounds)?
        };
        if next < 2 {
            return Ok(EMPTY_SLOT);
        }
        if next == cur {
            strict = false;
        }
        cur = next;
    }
    Ok(EMPTY_SLOT)
}

#[inline]
pub fn decode_rowid_from_leaf(
    page: &[u8],
    s: SeekLayout,
    target: i64,
    sscan: &SourceScan,
    start: u64,
    tuple: &mut Tuple,
) -> Result<i8, Error> {
    let h = s.header;
    if h.count == 0 || target < s.low || target > s.high {
        return Ok(0);
    }
    if (s.high as u64).wrapping_sub(s.low as u64) == h.count - 1 {
        let i = (target as u64).wrapping_sub(s.low as u64);
        if let Some(c) = table_leaf_cell_fast(page, h, i)
            && c.rowid == target
        {
            let payload = &page[c.payload_off as usize..(c.payload_off + c.local) as usize];
            return Ok(if load_local_fast(payload, target, sscan, start, tuple)? {
                1
            } else {
                -1
            });
        }
        return Ok(-1);
    }
    let Some(c) = leaf_hit(page, s, target)? else {
        return Ok(0);
    };
    if c.local != c.total {
        return Ok(-1);
    }
    let payload = &page[c.payload_off as usize..(c.payload_off + c.local) as usize];
    if load_local_fast(payload, target, sscan, start, tuple)? {
        Ok(1)
    } else {
        Ok(-1)
    }
}

#[inline]
pub fn load_rowid_fast(
    p: &mut Pager,
    table: &Table,
    sscan: &SourceScan,
    rowid: i64,
    start: u64,
    must_exist: bool,
    ps: &mut ProbeState,
    tuple: &mut Tuple,
) -> Result<bool, Error> {
    let gen_ = tuple.memo_gen;
    if gen_ != 0 && p.memo.gen_ == gen_ && sscan.fast_load && !table.without_rowid {
        let slot: u32 =
            seek_rowid_leaf_fast(p, table.root, rowid, gen_, tuple.max_pg, tuple.usable, ps)?;
        if slot != EMPTY_SLOT {
            let r: i8 = {
                let page = &p.pool.slabs[slot as u64 as usize][..tuple.usable as usize];
                decode_rowid_from_leaf(page, ps.leaf_layout, rowid, sscan, start, tuple)?
            };
            if r == 1 {
                return Ok(true);
            }
            if r == 0 {
                if must_exist {
                    return Err(Error::Corrupt);
                }
                return Ok(false);
            }
        }
    }
    ps.cpage.pgno = 0;
    load_rowid_into_tuple(
        p,
        table,
        sscan,
        rowid,
        start,
        must_exist,
        &mut ps.buf,
        tuple,
        &mut ps.cell_tmp,
    )
}

pub fn load_rowid_into_tuple(
    p: &mut Pager,
    table: &Table,
    sscan: &SourceScan,
    rowid: i64,
    start: u64,
    must_exist: bool,
    b: &mut ScanBuffers,
    tuple: &mut Tuple,
    cell_tmp: &mut Bytes,
) -> Result<bool, Error> {
    let try_fast = p.fast_paths && sscan.fast_load;
    let overflow = {
        match seek_local_rowid(p, table.root, rowid)? {
            LocalRow::Missing => {
                if must_exist {
                    return Err(Error::Corrupt);
                }
                return Ok(false);
            }
            LocalRow::Local(payload) => {
                if try_fast && load_local_fast(payload, rowid, sscan, start, tuple)? {
                    return Ok(true);
                }
                if sscan.scan.need > 0 {
                    rec_fill(payload, sscan.scan.need, &mut b.rec)?;
                }
                load_fields_into_tuple(
                    table_ref_of(table),
                    sscan,
                    payload,
                    rowid,
                    &b.rec,
                    start,
                    tuple,
                    cell_tmp,
                )?;
                return Ok(true);
            }
            LocalRow::Overflow(hit) => {
                b.page.clear();
                b.page.push_bytes(page_view(p, hit.ticket)?);
                Some(hit.cell)
            }
        }
    };
    let Some(cell) = overflow else {
        return Ok(false);
    };
    let page = &b.page[..usable(p) as usize];
    let tail = load_row(p, page, cell, &sscan.scan, &mut b.rec, &mut b.bytes)?;
    let payload = row_payload(page, cell, tail, &b.bytes);
    load_fields_into_tuple(
        table_ref_of(table),
        sscan,
        payload,
        cell.rowid,
        &b.rec,
        start,
        tuple,
        cell_tmp,
    )?;
    Ok(true)
}

pub fn load_cell_into_tuple(
    p: &mut Pager,
    table: &Table,
    sscan: &SourceScan,
    cell: TableCell,
    start: u64,
    b: &mut ScanBuffers,
    tuple: &mut Tuple,
    cell_tmp: &mut Bytes,
) -> Result<(), Error> {
    let page = &b.page[..usable(p) as usize];
    let tail = load_row(p, page, cell, &sscan.scan, &mut b.rec, &mut b.bytes)?;
    let payload = row_payload(page, cell, tail, &b.bytes);
    load_fields_into_tuple(
        table_ref_of(table),
        sscan,
        payload,
        cell.rowid,
        &b.rec,
        start,
        tuple,
        cell_tmp,
    )
}

#[derive(Debug)]
pub struct MatOut {
    pub rows: Vec<OutRow>,
    pub retained: u64,
    pub added: u64,
    pub filtered: bool,
}

pub fn new_admit_row(sscan: &SourceScan) -> Result<OutRow, Error> {
    let vals = if sscan.pack {
        if !sscan.packed_locals.is_empty() {
            Vec::with_capacity(sscan.packed_locals.len())
        } else {
            Vec::new()
        }
    } else {
        vec![OwnedVal::Null; sscan.width as usize]
    };
    let mut out = OutRow {
        vals,
        keys: Vec::new(),
        ord: 0,
        bytes: STORED_ROW_BYTES,
        col0_json: false,
    };
    if !sscan.pack {
        charge(&mut out.bytes, STORED_SLOT_BYTES * sscan.width)?;
    }
    Ok(out)
}

pub fn push_admit_row(out: OutRow, m: &mut MatOut) -> Result<(), Error> {
    charge(&mut m.retained, out.bytes)?;
    m.added += out.bytes;
    m.rows.push(out);
    Ok(())
}

pub fn admit_payload(
    q: &Query,
    t: TableRef<'_>,
    src: TableRef<'_>,
    sscan: &SourceScan,
    payload: &[u8],
    rowid: i64,
    rec: &Rec,
    start: u64,
    filters: &[ExprId],
    tuple: &mut Tuple,
    cell_tmp: &mut Bytes,
    tmp: &mut Bytes,
    m: &mut MatOut,
) -> Result<(), Error> {
    let slot_cost: u64 = if sscan.pack { STORED_SLOT_BYTES } else { 0 };
    if !filters.is_empty() {
        tuple.bytes.clear();
        match load_fields_into_tuple(src, sscan, payload, rowid, rec, start, tuple, cell_tmp) {
            Ok(_) => {
                let ok = eval_filters(q, t, filters, tuple, tmp)?;
                if !ok {
                    clear_packed_tuple(&sscan.packed_locals, start, 0, tuple);
                    return Ok(());
                }
                let buf = Buf {
                    row: &tuple.bytes,
                    lits: b"",
                    agg: b"",
                };
                let mut out = new_admit_row(sscan)?;
                for &loc in sscan.packed_locals.iter() {
                    let v = tuple.values[(start + loc as u64) as usize];
                    charge(&mut out.bytes, slot_cost + val_bytes(v, buf).len() as u64)?;
                    if sscan.pack {
                        out.vals.push(owned_of(v, buf));
                    } else {
                        out.vals[loc as usize] = owned_of(v, buf);
                    }
                }
                clear_packed_tuple(&sscan.packed_locals, start, 0, tuple);
                push_admit_row(out, m)?;
                return Ok(());
            }
            Err(Error::ResourceLimit) => {
                // Match un-pushed filtering when a single row's demanded fields
                // exceed MAX_BUFFERED_RECORD: defer the filter to join time.
                clear_packed_tuple(&sscan.packed_locals, start, 0, tuple);
                m.filtered = false;
            }
            Err(e) => return Err(e),
        }
    }
    let row = RowView {
        table: src,
        payload,
        rowid,
        types: &rec.types,
        offsets: &rec.offs,
        aggs: &[],
        values: &[],
        sql: sscan.scan.sql,
        wins: None,
        missing: false,
    };
    let buf = Buf {
        row: payload,
        lits: &sscan.scan.lits,
        agg: b"",
    };
    let mut out = new_admit_row(sscan)?;
    let rowid_off: u64 = if sscan.has_rowid { 1 } else { 0 };
    if sscan.has_rowid && sscan.need_rowid {
        charge(&mut out.bytes, slot_cost)?;
        if sscan.pack {
            out.vals.push(OwnedVal::Int(rowid));
        } else {
            out.vals[0] = OwnedVal::Int(rowid);
        }
    }
    for &col in sscan.demanded.iter() {
        cell_tmp.clear();
        let v = read_col(&sscan.scan, &row, col, cell_tmp)?;
        let vbuf = if src.cols[col as usize].generated_virtual {
            Buf {
                row: payload,
                lits: &sscan.scan.lits,
                agg: cell_tmp,
            }
        } else {
            buf
        };
        charge(&mut out.bytes, slot_cost + val_bytes(v, vbuf).len() as u64)?;
        if sscan.pack {
            out.vals.push(owned_of(v, vbuf));
        } else {
            out.vals[(rowid_off + col as u64) as usize] = owned_of(v, vbuf);
        }
    }
    push_admit_row(out, m)
}

pub fn admit_copied_cell(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    table: &Table,
    sscan: &SourceScan,
    cell: TableCell,
    start: u64,
    filters: &[ExprId],
    b: &mut ScanBuffers,
    tuple: &mut Tuple,
    cell_tmp: &mut Bytes,
    tmp: &mut Bytes,
    m: &mut MatOut,
) -> Result<(), Error> {
    let page = &b.page[..usable(p) as usize];
    let tail = load_row(p, page, cell, &sscan.scan, &mut b.rec, &mut b.bytes)?;
    let payload = row_payload(page, cell, tail, &b.bytes);
    admit_payload(
        q,
        t,
        table_ref_of(table),
        sscan,
        payload,
        cell.rowid,
        &b.rec,
        start,
        filters,
        tuple,
        cell_tmp,
        tmp,
        m,
    )
}

pub fn admit_rowid(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    table: &Table,
    sscan: &SourceScan,
    rowid: i64,
    must_exist: bool,
    start: u64,
    filters: &[ExprId],
    b: &mut ScanBuffers,
    tuple: &mut Tuple,
    cell_tmp: &mut Bytes,
    tmp: &mut Bytes,
    m: &mut MatOut,
) -> Result<(), Error> {
    let overflow = {
        match seek_local_rowid(p, table.root, rowid)? {
            LocalRow::Missing => {
                if must_exist {
                    return Err(Error::Corrupt);
                }
                return Ok(());
            }
            LocalRow::Local(payload) => {
                if sscan.scan.need > 0 {
                    rec_fill(payload, sscan.scan.need, &mut b.rec)?;
                }
                admit_payload(
                    q,
                    t,
                    table_ref_of(table),
                    sscan,
                    payload,
                    rowid,
                    &b.rec,
                    start,
                    filters,
                    tuple,
                    cell_tmp,
                    tmp,
                    m,
                )?;
                return Ok(());
            }
            LocalRow::Overflow(hit) => {
                b.page.clear();
                b.page.push_bytes(page_view(p, hit.ticket)?);
                Some(hit.cell)
            }
        }
    };
    if let Some(cell) = overflow {
        admit_copied_cell(
            p, q, t, table, sscan, cell, start, filters, b, tuple, cell_tmp, tmp, m,
        )?;
    };
    Ok(())
}

/// Copies the current frame of a clustered `IndexCursor` into `b.page` when
/// entry `j` matches `plan`, returning `(ord, cell)`. Reuses the cached copy
/// in `b.page` while `cpage` still matches the frame's live pool ticket,
/// pager snapshot/mutation epochs, and usable page size.
pub fn load_clustered_entry(
    p: &mut Pager,
    ic: &mut IndexCursor,
    j: u64,
    plan: Option<IndexPlan>,
    lits: &[u8],
    b: &mut ScanBuffers,
    cpage: &mut ClusteredPageCache,
) -> Result<(Ordering, Option<TableCell>), Error> {
    let top: u64 = ic.frames.len() as u64 - 1;
    let h = ic.frames[top as usize].layout;
    let u = usable(p);
    if let Some(ix) = plan {
        let mut mut_target: Vec<OwnedVal> = Vec::new();
        let (ord, _) = ic.entry(p, j, &ix, lits, &[], &mut mut_target)?;
        if !matches!(ord, Ordering::Equal) {
            return Ok((ord, None));
        }
    }
    if ic.frames[top as usize].bytes.is_empty() {
        let hint = if plan.is_some() {
            ReadHint::Seek
        } else {
            ReadHint::Scan
        };
        let tk = ensure_ticket(p, &mut ic.frames[top as usize], hint)?;
        let hit = cpage.pgno != 0
            && cpage.pgno == tk.tag.page.raw
            && cpage.usable == u
            && b.page.len() as u64 == u
            && cpage.slot == tk.slot.raw
            && cpage.inc == tk.incarnation.raw
            && cpage.content == tk.content.raw
            && version_eq(cpage.version, tk.tag.version)
            && cpage.mutation == p.mutation.raw
            && cpage.schema_epoch == p.schema_epoch.raw
            && cpage.snap_id == p.snap.id.raw
            && cpage.lease_id == p.lease.id.raw;
        if hit {
            if matches!(p.phase, Phase::Opening) || matches!(p.phase, Phase::Poisoned) {
                return Err(Error::Corrupt);
            }
        } else {
            cpage.pgno = 0;
            b.page.clear();
            b.page.push_bytes(&page_view(p, tk)?[..u as usize]);
            *cpage = ClusteredPageCache {
                pgno: tk.tag.page.raw,
                slot: tk.slot.raw,
                usable: u,
                inc: tk.incarnation.raw,
                content: tk.content.raw,
                mutation: p.mutation.raw,
                schema_epoch: p.schema_epoch.raw,
                snap_id: p.snap.id.raw,
                lease_id: p.lease.id.raw,
                version: tk.tag.version,
            };
        }
    } else {
        cpage.pgno = 0;
        b.page.clear();
        b.page
            .push_bytes(&ic.frames[top as usize].bytes[..u as usize]);
    }
    let cell = index_cell(&b.page[..u as usize], h, j)?;
    Ok((
        Ordering::Equal,
        Some(TableCell {
            rowid: 0,
            payload_off: cell.payload_off,
            total: cell.total,
            local: cell.local,
        }),
    ))
}

pub fn load_clustered_local(
    p: &mut Pager,
    ic: &mut IndexCursor,
    j: u64,
    plan: Option<IndexPlan>,
    lits: &[u8],
    table: &Table,
    sscan: &SourceScan,
    start: u64,
    b: &mut ScanBuffers,
    cpage: &mut ClusteredPageCache,
    tuple: &mut Tuple,
    cell_tmp: &mut Bytes,
) -> Result<Ordering, Error> {
    let (ord, found) = load_clustered_entry(p, ic, j, plan, lits, b, cpage)?;
    if matches!(ord, Ordering::Equal)
        && let Some(cell) = found
    {
        load_cell_into_tuple(p, table, sscan, cell, start, b, tuple, cell_tmp)?;
    }
    Ok(ord)
}

#[derive(Clone, Copy, Debug)]
pub enum IndexHit {
    Rowid(i64),
    Clustered(u64),
    PrimaryCell(TableCell),
}

pub fn next_index_hit(
    p: &mut Pager,
    ic: &mut IndexCursor,
    plan: &IndexPlan,
    lits: &[u8],
    table: &Table,
    primary: &Vec<IndexKey>,
    slots: &[u64],
    target: &mut Vec<OwnedVal>,
    b: &mut ScanBuffers,
) -> Result<Option<IndexHit>, Error> {
    let Some(j) = ic.next(p, lits)? else {
        return Ok(None);
    };
    match plan.tail {
        IndexTail::Rowid => {
            let (ord, rowid) = ic.entry(p, j, plan, lits, &[], target)?;
            if matches!(ord, Ordering::Greater) {
                return Ok(None);
            }
            if matches!(ord, Ordering::Less) {
                return Err(Error::Corrupt);
            }
            let Some(id) = rowid else {
                return Err(Error::Corrupt);
            };
            Ok(Some(IndexHit::Rowid(id)))
        }
        IndexTail::Clustered(_) => Ok(Some(IndexHit::Clustered(j))),
        IndexTail::Primary(_) => {
            let (ord, _) = ic.entry(p, j, plan, lits, slots, target)?;
            if matches!(ord, Ordering::Greater) {
                return Ok(None);
            }
            if matches!(ord, Ordering::Less) {
                return Err(Error::Corrupt);
            }
            let cell = primary_hit(p, table_ref_of(table), primary, target, b)?;
            Ok(Some(IndexHit::PrimaryCell(cell)))
        }
    }
}

pub fn step_index_to_tuple(
    p: &mut Pager,
    ic: &mut IndexCursor,
    plan: &IndexPlan,
    lits: &[u8],
    table: &Table,
    sscan: &SourceScan,
    start: u64,
    primary: &Vec<IndexKey>,
    slots: &[u64],
    target: &mut Vec<OwnedVal>,
    b: &mut ScanBuffers,
    cpage: &mut ClusteredPageCache,
    tuple: &mut Tuple,
    cell_tmp: &mut Bytes,
) -> Result<bool, Error> {
    if matches!(plan.tail, IndexTail::Primary(_)) {
        cpage.pgno = 0;
    }
    let Some(hit) = next_index_hit(p, ic, plan, lits, table, primary, slots, target, b)? else {
        return Ok(false);
    };
    match hit {
        IndexHit::Rowid(id) => {
            cpage.pgno = 0;
            let _ = load_rowid_into_tuple(p, table, sscan, id, start, true, b, tuple, cell_tmp)?;
        }
        IndexHit::Clustered(j) => {
            let ord = load_clustered_local(
                p,
                ic,
                j,
                Some(*plan),
                lits,
                table,
                sscan,
                start,
                b,
                cpage,
                tuple,
                cell_tmp,
            )?;
            if matches!(ord, Ordering::Greater) {
                return Ok(false);
            }
            if matches!(ord, Ordering::Less) {
                return Err(Error::Corrupt);
            }
        }
        IndexHit::PrimaryCell(cell) => {
            cpage.pgno = 0;
            load_cell_into_tuple(p, table, sscan, cell, start, b, tuple, cell_tmp)?;
        }
    }
    Ok(true)
}

pub fn materialize_join_source(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    table_idx: u64,
    start: u64,
    sscan: &SourceScan,
    access: &SourceAccess,
    filters: &[ExprId],
    retained: &mut u64,
    tuple: &mut Tuple,
    tmp: &mut Bytes,
) -> Result<(Relation, u64, bool), Error> {
    let table = &schema.tables[table_idx as usize];
    let mut rel = table_description(table, !table.without_rowid);
    if matches!(access, SourceAccess::Empty) {
        return Ok((rel, 0, true));
    }
    let mut b = scan_buffers(p);
    let mut cell_tmp = Bytes::new();
    let mut m = MatOut {
        rows: Vec::new(),
        retained: *retained,
        added: 0,
        filtered: true,
    };
    match access {
        SourceAccess::Empty | SourceAccess::Materialized(_) => {}
        SourceAccess::RowidPoint(target) => {
            admit_rowid(
                p,
                q,
                t,
                table,
                sscan,
                *target,
                false,
                start,
                filters,
                &mut b,
                tuple,
                &mut cell_tmp,
                tmp,
                &mut m,
            )?;
        }
        SourceAccess::RowidRange(range) => {
            scan_rowid_materialize(
                p,
                q,
                t,
                table,
                sscan,
                *range,
                start,
                filters,
                &mut b,
                tuple,
                &mut cell_tmp,
                tmp,
                &mut m,
            )?;
        }
        SourceAccess::FullTable => {
            if table.without_rowid {
                let mut cpage = ClusteredPageCache {
                    pgno: 0,
                    slot: 0,
                    usable: 0,
                    inc: 0,
                    content: 0,
                    mutation: 0,
                    schema_epoch: 0,
                    snap_id: 0,
                    lease_id: 0,
                    version: VersionKey::Virtual(Epoch { raw: 0 }),
                };
                let mut ic = IndexCursor::open_borrowed(p, table.root, None);
                while let Some(j) = ic.next(p, b"")? {
                    let (_, found) =
                        load_clustered_entry(p, &mut ic, j, None, b"", &mut b, &mut cpage)?;
                    if let Some(cell) = found {
                        admit_copied_cell(
                            p,
                            q,
                            t,
                            table,
                            sscan,
                            cell,
                            start,
                            filters,
                            &mut b,
                            tuple,
                            &mut cell_tmp,
                            tmp,
                            &mut m,
                        )?;
                    }
                }
            } else {
                scan_rowid_materialize(
                    p,
                    q,
                    t,
                    table,
                    sscan,
                    RowRange {
                        lo: i64::MIN,
                        hi: i64::MAX,
                    },
                    start,
                    filters,
                    &mut b,
                    tuple,
                    &mut cell_tmp,
                    tmp,
                    &mut m,
                )?;
            }
        }
        SourceAccess::IndexScan(plan, unique_eq, _) => {
            let lits = &q.lits;
            let (primary, slots) = index_primary_locator(schema, table, plan.tail)?;
            let mut target: Vec<OwnedVal> = Vec::new();
            let mut cpage = ClusteredPageCache {
                pgno: 0,
                slot: 0,
                usable: 0,
                inc: 0,
                content: 0,
                mutation: 0,
                schema_epoch: 0,
                snap_id: 0,
                lease_id: 0,
                version: VersionKey::Virtual(Epoch { raw: 0 }),
            };
            let mut ic = IndexCursor::open_borrowed(p, plan.root, Some(*plan));
            while let Some(hit) = next_index_hit(
                p,
                &mut ic,
                plan,
                lits,
                table,
                &primary,
                &slots,
                &mut target,
                &mut b,
            )? {
                match hit {
                    IndexHit::Rowid(id) => {
                        cpage.pgno = 0;
                        admit_rowid(
                            p,
                            q,
                            t,
                            table,
                            sscan,
                            id,
                            true,
                            start,
                            filters,
                            &mut b,
                            tuple,
                            &mut cell_tmp,
                            tmp,
                            &mut m,
                        )?;
                    }
                    IndexHit::Clustered(j) => {
                        let (ord, found) = load_clustered_entry(
                            p,
                            &mut ic,
                            j,
                            Some(*plan),
                            lits,
                            &mut b,
                            &mut cpage,
                        )?;
                        if matches!(ord, Ordering::Greater) {
                            break;
                        }
                        if matches!(ord, Ordering::Less) {
                            return Err(Error::Corrupt);
                        }
                        if let Some(cell) = found {
                            admit_copied_cell(
                                p,
                                q,
                                t,
                                table,
                                sscan,
                                cell,
                                start,
                                filters,
                                &mut b,
                                tuple,
                                &mut cell_tmp,
                                tmp,
                                &mut m,
                            )?;
                        }
                    }
                    IndexHit::PrimaryCell(cell) => {
                        cpage.pgno = 0;
                        admit_copied_cell(
                            p,
                            q,
                            t,
                            table,
                            sscan,
                            cell,
                            start,
                            filters,
                            &mut b,
                            tuple,
                            &mut cell_tmp,
                            tmp,
                            &mut m,
                        )?;
                    }
                }
                if *unique_eq {
                    break;
                }
            }
        }
    }
    let MatOut {
        rows: out_rows,
        retained: new_ret,
        added,
        filtered,
    } = m;
    *retained = new_ret;
    rel.rows = out_rows;
    rel.retained = added;
    Ok((rel, added, filtered))
}

pub fn scan_rowid_materialize(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    table: &Table,
    sscan: &SourceScan,
    range: RowRange,
    start: u64,
    filters: &[ExprId],
    b: &mut ScanBuffers,
    tuple: &mut Tuple,
    cell_tmp: &mut Bytes,
    tmp: &mut Bytes,
    m: &mut MatOut,
) -> Result<(), Error> {
    let mut c = TableCursor::open(p, table.root, false);
    c.range = range;
    let src = table_ref_of(table);
    let u = usable(p);
    while let Some(leaf) = next_leaf(&mut c, p)? {
        let count = leaf.layout.count;
        let mut spill_at = count;
        let spill_cell = {
            let page = leaf.view(p)?;
            let mut found: Option<TableCell> = None;
            for i in 0..count {
                match c.local_cell(page, leaf.layout, i)? {
                    ScanCell::Skip => {}
                    ScanCell::Row(rowid, payload) => {
                        if sscan.scan.need > 0 {
                            rec_fill(payload, sscan.scan.need, &mut b.rec)?;
                        }
                        admit_payload(
                            q, t, src, sscan, payload, rowid, &b.rec, start, filters, tuple,
                            cell_tmp, tmp, m,
                        )?;
                    }
                    ScanCell::Spilled => {
                        let cell =
                            table_leaf_cell(page, leaf.layout.cell(page, i)?, page.len() as u64)?;
                        b.page.clear();
                        b.page.push_bytes(page);
                        spill_at = i;
                        found = Some(cell);
                        break;
                    }
                }
            }
            found
        };
        if let Some(first_cell) = spill_cell {
            admit_copied_cell(
                p, q, t, table, sscan, first_cell, start, filters, b, tuple, cell_tmp, tmp, m,
            )?;
            for i in (spill_at + 1)..count {
                let page = &b.page[..u as usize];
                let cell = c.cell(page, leaf.layout, i)?;
                if cell.rowid < range.lo {
                    continue;
                }
                if cell.rowid > range.hi {
                    return Ok(());
                }
                admit_copied_cell(
                    p, q, t, table, sscan, cell, start, filters, b, tuple, cell_tmp, tmp, m,
                )?;
            }
        }
    }
    Ok(())
}

pub fn filter_source(
    q: &Query,
    t: TableRef<'_>,
    rel: &Relation,
    start: u64,
    width: u64,
    filters: &[ExprId],
    retained: &mut u64,
    tuple: &mut Tuple,
    tmp: &mut Bytes,
) -> Result<Kept, Error> {
    let mut keep: Vec<u64> = Vec::new();
    let saved = *retained;
    for at in 0..rel.rows.len() as u64 {
        tuple.bytes.clear();
        let vals = &rel.rows[at as usize].vals;
        let lent = 'find_2: {
            for j in 0..width {
                if let Some(v) = lend_owned(&vals[j as usize], BytesIn::Row, &mut tuple.bytes).ok()
                {
                    tuple.values[(start + j) as usize] = v;
                } else {
                    for r in 0..j {
                        tuple.values[(start + r) as usize] = Val::Null;
                    }
                    break 'find_2 false;
                }
            }
            true
        };
        if !lent {
            *retained = saved;
            tuple.bytes.clear();
            return Ok(Kept {
                active: false,
                applied: false,
                rows: Vec::new(),
            });
        }
        let ok = eval_filters(q, t, filters, tuple, tmp)?;
        for j in 0..width {
            tuple.values[(start + j) as usize] = Val::Null;
        }
        if ok {
            if charge(retained, 8).is_err() {
                *retained = saved;
                tuple.bytes.clear();
                return Ok(Kept {
                    active: false,
                    applied: false,
                    rows: Vec::new(),
                });
            }
            keep.push(at);
        }
    }
    tuple.bytes.clear();
    if keep.len() == rel.rows.len() {
        *retained = saved;
        return Ok(Kept {
            active: false,
            applied: true,
            rows: Vec::new(),
        });
    }
    Ok(Kept {
        active: true,
        applied: true,
        rows: keep,
    })
}

#[inline]
pub fn join_step(tuple: &mut Tuple) -> Result<(), Error> {
    tuple.steps += 1;
    if tuple.steps > 25_000_000 {
        return Err(Error::ResourceLimit);
    };
    Ok(())
}

#[inline]
pub fn lend_join_val(v: &OwnedVal, data: &mut Bytes) -> Result<Val, Error> {
    match v {
        OwnedVal::Null => Ok(Val::Null),
        OwnedVal::Int(x) => Ok(Val::Int(*x)),
        _ => lend_owned(v, BytesIn::Row, data),
    }
}

#[inline]
pub fn probe_int_val(key: JoinKey, tuple: &Tuple) -> Option<i64> {
    let v = tuple.values[key.left as usize];
    if let Val::Int(n) = v {
        return Some(n);
    }
    int_probe_key(
        v,
        matches!(key.mode, KeyCoercion::Number),
        Buf {
            row: &tuple.bytes,
            lits: b"",
            agg: b"",
        },
    )
}

#[inline]
pub fn emit_join_row(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    tuple: &Tuple,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    if tuple.fast
        && !tuple.direct_cols.is_empty()
        && (q.filter.is_none() || tuple.skip_filter)
        && !q.has_agg
        && !has_win(q)
        && !q.stream
        && q.order.is_empty()
        && !q.distinct
        && acc.results.cap == 0
    {
        acc.seen += 1;
        if acc.seen <= q.skip_proj {
            acc.results.skipped += 1;
        } else {
            let ncols = tuple.direct_cols.len() as u64;
            let mut vals = Vec::with_capacity(ncols as usize);
            let mut data: u64 = 0;
            let mut row_bytes: u64 = 80;
            for &ci in tuple.direct_cols.iter() {
                let v = tuple.values[ci as usize];
                match v {
                    Val::Int(x) => {
                        charge(&mut row_bytes, 32)?;
                        vals.push(OwnedVal::Int(x));
                    }
                    Val::Null => {
                        charge(&mut row_bytes, 32)?;
                        vals.push(OwnedVal::Null);
                    }
                    Val::Real(f) => {
                        charge(&mut row_bytes, 32)?;
                        vals.push(OwnedVal::Real(f));
                    }
                    _ => {
                        let buf = Buf {
                            row: &tuple.bytes,
                            lits: &q.lits,
                            agg: b"",
                        };
                        let n = val_bytes(v, buf).len() as u64;
                        account_proj_mult(q.stepped, n, 1, &mut data, &mut row_bytes)?;
                        vals.push(owned_of(v, buf));
                    }
                }
            }
            charge(&mut acc.results.retained, row_bytes)?;
            acc.results.rows.push(OutRow {
                vals,
                keys: Vec::new(),
                ord: acc.seen,
                bytes: row_bytes,
                col0_json: false,
            });
            let rn = acc.results.rows.len() as u64;
            if rn > acc.results.peak {
                acc.results.peak = rn;
            }
        }
        if let Some(n) = q.limit {
            let cap: u64 = if n > u64::MAX - q.offset {
                u64::MAX
            } else {
                q.offset + n
            };
            if acc.results.rows.len() as u64 + acc.results.skipped >= cap {
                acc.stopped = true;
            }
        }
        return Ok(());
    }
    emit(p, q, &tuple_view(tuple, t, &[]), no_tail(), acc, out)
}

pub fn join_try_loaded(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    k: u64,
    res: Residual,
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<bool, Error> {
    let sp = &steps[k as usize];
    // For a guarded intermediate INNER JOIN step, defer its ON residual into `join_next(..., k + 1)`
    // so Pass 3 evaluates level-`k` WHERE before level-`k` INNER ON (and Pass 3b in reverse order),
    // pinning passing nondeterministic ON terms once before the final residual check.
    // LEFT JOINs stay here so match detection and NULL-padding are untouched.
    if !matches!(res, Residual::None)
        && k >= 1
        && k < tuple.tvf_guard_end
        && k + 1 < steps.len() as u64
        && sp.source == k
        && steps[(k + 1) as usize].source == k + 1
        && matches!(q.sources[sp.source as usize].join, JoinKind::Inner)
        && sp.on_filters.is_empty()
        && sp.post_filters.is_empty()
    {
        let saved_res = tuple.pending_inner_res;
        tuple.pending_inner_res = res;
        let result: Result<_, Error> = (|| {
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
            Ok(true)
        })();
        tuple.pending_inner_res = saved_res;
        return result;
    }
    let accept = eval_residual(q, t, sp.source, res, tuple, &mut acc.tmp)?
        && eval_filters(q, t, &sp.on_filters, tuple, &mut acc.tmp)?;
    if accept && eval_filters(q, t, &sp.post_filters, tuple, &mut acc.tmp)? {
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
    Ok(accept)
}

#[inline]
pub fn join_try_row(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    schema: &Schema,
    env: &Scope<'_>,
    ids: &[u64],
    scans: &[SourceScan],
    steps: &[StepPlan],
    k: u64,
    rel: &Relation,
    at: u64,
    bytes: u64,
    res: Residual,
    tuple: &mut Tuple,
    probes: &mut Vec<ProbeState>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<bool, Error> {
    join_step(tuple)?;
    let sp = &steps[k as usize];
    let vals = &rel.rows[at as usize].vals;
    if sp.packed {
        for j in 0..sp.packed_locals.len() as u64 {
            tuple.values[(sp.start + sp.packed_locals[j as usize] as u64) as usize] =
                lend_join_val(&vals[j as usize], &mut tuple.bytes)?;
        }
        let accept = join_try_loaded(
            p, q, t, schema, env, ids, scans, steps, k, res, tuple, probes, acc, out,
        )?;
        clear_packed_tuple(&sp.packed_locals, sp.start, bytes, tuple);
        return Ok(accept);
    }
    for j in 0..sp.width {
        tuple.values[(sp.start + j) as usize] = lend_join_val(&vals[j as usize], &mut tuple.bytes)?;
    }
    let accept = join_try_loaded(
        p, q, t, schema, env, ids, scans, steps, k, res, tuple, probes, acc, out,
    )?;
    for j in 0..sp.width {
        tuple.values[(sp.start + j) as usize] = Val::Null;
    }
    tuple.bytes.truncate(bytes as usize);
    Ok(accept)
}
