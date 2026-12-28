use crate::*;

pub fn emit_range_row_general(
    fast: FastRange,
    payload: &[u8],
    rowid: i64,
    dst: u64,
    f: &mut LocalFields,
    tags: &mut [u8],
    vals: &mut [u64],
    bytes: &mut [u8],
    byte_cap: u64,
    bp: &mut u64,
) -> u8 {
    let w = fast.count;
    if w > tags.len() as u64
        || dst > (tags.len() as u64).wrapping_sub(w)
        || w > vals.len() as u64
        || dst > (vals.len() as u64).wrapping_sub(w)
        || byte_cap > bytes.len() as u64
        || *bp > byte_cap
    {
        return DRAIN_ROW_BAIL;
    }
    if fast.need > 0 {
        if f.read(payload, fast.need).is_err() {
            return DRAIN_ROW_BAIL;
        }
    } else {
        f.count = 0;
    }
    let saved_bp = *bp;
    let mut cur_bp = *bp;
    let mut row_bytes = 0u64;
    for k in 0..w {
        let out_idx = dst.wrapping_add(k);
        let rf = fast.fields[k as usize];
        if rf.slot == RANGE_ROWID {
            tags[out_idx as usize] = ABI_INTEGER as u8;
            vals[out_idx as usize] = rowid as u64;
            continue;
        }
        let si = rf.slot as u64;
        if si >= f.count {
            tags[out_idx as usize] = ABI_NULL as u8;
            vals[out_idx as usize] = 0;
            continue;
        }
        let t = f.types[si as usize];
        let off = f.offs[si as usize];
        if t == 0 {
            tags[out_idx as usize] = ABI_NULL as u8;
            vals[out_idx as usize] = 0;
        } else if t <= 6 || t == 8 || t == 9 {
            let iv = page_int(payload, off, t as u8);
            if matches!(rf.affinity, Affinity::Real) {
                tags[out_idx as usize] = ABI_FLOAT as u8;
                vals[out_idx as usize] = (iv as f64).to_bits();
            } else {
                tags[out_idx as usize] = ABI_INTEGER as u8;
                vals[out_idx as usize] = iv as u64;
            }
        } else if t == 7 {
            if off > payload.len() as u64 || 8 > (payload.len() as u64).wrapping_sub(off) {
                *bp = saved_bp;
                return DRAIN_ROW_BAIL;
            }
            let bits = load_u64_le(payload, off).swap_bytes();
            if f64::from_bits(bits).is_nan() {
                tags[out_idx as usize] = ABI_NULL as u8;
                vals[out_idx as usize] = 0;
            } else {
                tags[out_idx as usize] = ABI_FLOAT as u8;
                vals[out_idx as usize] = bits;
            }
        } else if t >= 12 {
            let slen = t.wrapping_sub(12) >> 1;
            let tag = if (t & 1) != 0 {
                ABI_TEXT as u8
            } else {
                ABI_BLOB as u8
            };
            if slen == 0 {
                tags[out_idx as usize] = tag;
                vals[out_idx as usize] = 0;
            } else {
                if slen > 0xffff_fffe
                    || off > payload.len() as u64
                    || slen > (payload.len() as u64).wrapping_sub(off)
                {
                    *bp = saved_bp;
                    return DRAIN_ROW_BAIL;
                }
                row_bytes = row_bytes.wrapping_add(slen.wrapping_add(1));
                if slen >= byte_cap.wrapping_sub(cur_bp) {
                    *bp = saved_bp;
                    return if row_bytes > byte_cap {
                        DRAIN_ROW_TOO_BIG
                    } else {
                        DRAIN_ROW_FULL
                    };
                }
                let end_b = cur_bp.wrapping_add(slen);
                copy_bytes_exact(
                    &mut bytes[cur_bp as usize..end_b as usize],
                    &payload[off as usize..off.wrapping_add(slen) as usize],
                );
                bytes[end_b as usize] = 0;
                tags[out_idx as usize] = tag;
                vals[out_idx as usize] = (cur_bp << 32) | slen;
                cur_bp = end_b.wrapping_add(1);
            }
        } else {
            *bp = saved_bp;
            return DRAIN_ROW_BAIL;
        }
    }
    *bp = cur_bp;
    DRAIN_ROW_OK
}

#[inline]
pub fn emit_range_row_fast(
    fast: FastRange,
    page: &[u8],
    u: u64,
    body: u64,
    total: u64,
    rowid: i64,
    dst: u64,
    f: &mut LocalFields,
    tags: &mut [u8],
    vals: &mut [u64],
    bytes: &mut [u8],
    byte_cap: u64,
    bp: &mut u64,
) -> u8 {
    let w = fast.count;
    if total < 128
        && fast.need <= 8
        && w <= 8
        && body < u
        && total <= u.wrapping_sub(body)
        && u <= page.len() as u64
        && dst <= tags.len() as u64
        && w <= (tags.len() as u64).wrapping_sub(dst)
        && dst <= vals.len() as u64
        && w <= (vals.len() as u64).wrapping_sub(dst)
        && byte_cap <= bytes.len() as u64
        && *bp <= byte_cap
    {
        let hdr_b = page[body as usize];
        if hdr_b == 0 {
            return DRAIN_ROW_BAIL;
        }
        if hdr_b < 0x80 {
            let hdr_len = hdr_b as u64;
            if hdr_len > total {
                return DRAIN_ROW_BAIL;
            }
            let mut types = 0u64;
            let mut offs = 0u64;
            let mut at = 1u64;
            let mut boff = hdr_len;
            let mut fcount = 0u64;
            let mut all_short = true;
            let need = fast.need;
            while at < hdr_len && fcount < need {
                let s = page[body.wrapping_add(at) as usize];
                if s >= 0x80 {
                    all_short = false;
                    break;
                }
                if s == 10 || s == 11 {
                    return DRAIN_ROW_BAIL;
                }
                let fw = fast_serial_len(s);
                if fw > total.wrapping_sub(boff) {
                    return DRAIN_ROW_BAIL;
                }
                let sh = fcount << 3;
                offs |= boff.wrapping_shl(sh as u32);
                types |= (s as u64).wrapping_shl(sh as u32);
                boff = boff.wrapping_add(fw);
                at = at.wrapping_add(1);
                fcount = fcount.wrapping_add(1);
            }
            if all_short {
                if at == hdr_len && boff != total {
                    return DRAIN_ROW_BAIL;
                }
                if w == 2
                    && fast.fields[0].slot == RANGE_ROWID
                    && fast.fields[1].slot != RANGE_ROWID
                {
                    let i1 = fast.fields[1].slot as u64;
                    if i1 < fcount {
                        let st1 = (types.wrapping_shr(((i1 & 7) << 3) as u32) & 0xff) as u8;
                        if st1 >= 15 && (st1 & 1) != 0 {
                            let slen = st1.wrapping_sub(12) as u64 >> 1;
                            if slen >= byte_cap.wrapping_sub(*bp) {
                                return if slen.wrapping_add(1) > byte_cap {
                                    DRAIN_ROW_TOO_BIG
                                } else {
                                    DRAIN_ROW_FULL
                                };
                            }
                            let o1 =
                                body.wrapping_add(offs.wrapping_shr(((i1 & 7) << 3) as u32) & 0xff);
                            let end_b = (*bp).wrapping_add(slen);
                            copy_bytes_exact(
                                &mut bytes[*bp as usize..end_b as usize],
                                &page[o1 as usize..o1.wrapping_add(slen) as usize],
                            );
                            bytes[end_b as usize] = 0;
                            tags[dst as usize] = ABI_INTEGER as u8;
                            vals[dst as usize] = rowid as u64;
                            tags[dst.wrapping_add(1) as usize] = ABI_TEXT as u8;
                            vals[dst.wrapping_add(1) as usize] = (*bp << 32) | slen;
                            *bp = end_b.wrapping_add(1);
                            return DRAIN_ROW_OK;
                        }
                        if st1 >= 1
                            && st1 <= 9
                            && st1 != 7
                            && !matches!(fast.fields[1].affinity, Affinity::Real)
                        {
                            let o1 = offs.wrapping_shr(((i1 & 7) << 3) as u32) & 0xff;
                            tags[dst as usize] = ABI_INTEGER as u8;
                            vals[dst as usize] = rowid as u64;
                            tags[dst.wrapping_add(1) as usize] = ABI_INTEGER as u8;
                            vals[dst.wrapping_add(1) as usize] =
                                drain_read_int(page, u, body, total, o1, st1) as u64;
                            return DRAIN_ROW_OK;
                        }
                    }
                }
                if w == 2
                    && fast.fields[0].slot != RANGE_ROWID
                    && fast.fields[1].slot != RANGE_ROWID
                    && !matches!(fast.fields[0].affinity, Affinity::Real)
                    && !matches!(fast.fields[1].affinity, Affinity::Real)
                {
                    let i0 = fast.fields[0].slot as u64;
                    let i1 = fast.fields[1].slot as u64;
                    if i0 < fcount && i1 < fcount {
                        let st0 = (types.wrapping_shr(((i0 & 7) << 3) as u32) & 0xff) as u8;
                        let st1 = (types.wrapping_shr(((i1 & 7) << 3) as u32) & 0xff) as u8;
                        if st0 >= 15 && (st0 & 1) != 0 && st1 >= 1 && st1 <= 9 && st1 != 7 {
                            let slen = st0.wrapping_sub(12) as u64 >> 1;
                            if slen >= byte_cap.wrapping_sub(*bp) {
                                return if slen.wrapping_add(1) > byte_cap {
                                    DRAIN_ROW_TOO_BIG
                                } else {
                                    DRAIN_ROW_FULL
                                };
                            }
                            let o0 =
                                body.wrapping_add(offs.wrapping_shr(((i0 & 7) << 3) as u32) & 0xff);
                            let end_b = (*bp).wrapping_add(slen);
                            copy_bytes_exact(
                                &mut bytes[*bp as usize..end_b as usize],
                                &page[o0 as usize..o0.wrapping_add(slen) as usize],
                            );
                            bytes[end_b as usize] = 0;
                            let o1 = offs.wrapping_shr(((i1 & 7) << 3) as u32) & 0xff;
                            tags[dst as usize] = ABI_TEXT as u8;
                            vals[dst as usize] = (*bp << 32) | slen;
                            tags[dst.wrapping_add(1) as usize] = ABI_INTEGER as u8;
                            vals[dst.wrapping_add(1) as usize] =
                                drain_read_int(page, u, body, total, o1, st1) as u64;
                            *bp = end_b.wrapping_add(1);
                            return DRAIN_ROW_OK;
                        }
                    }
                }
                let saved_bp = *bp;
                let mut cur_bp = *bp;
                let mut row_bytes = 0u64;
                for k in 0..w {
                    let rc = drain_emit_packed_col(
                        fast.fields[k as usize],
                        rowid,
                        page,
                        u,
                        body,
                        total,
                        fcount,
                        types,
                        offs,
                        dst.wrapping_add(k),
                        tags,
                        vals,
                        bytes,
                        byte_cap,
                        &mut cur_bp,
                        &mut row_bytes,
                    );
                    if rc != DRAIN_ROW_OK {
                        *bp = saved_bp;
                        return rc;
                    }
                }
                *bp = cur_bp;
                return DRAIN_ROW_OK;
            }
        }
    }
    emit_range_row_general(
        fast,
        &page[body as usize..body.wrapping_add(total) as usize],
        rowid,
        dst,
        f,
        tags,
        vals,
        bytes,
        byte_cap,
        bp,
    )
}

pub fn drain_range_leaf(
    page: &[u8],
    u: u64,
    leaf: CursorLeaf,
    fast: FastRange,
    lo: i64,
    hi: i64,
    at: &mut u64,
    last: &mut Option<i64>,
    cap: u64,
    n: &mut u64,
    f: &mut LocalFields,
    tags: &mut [u8],
    vals: &mut [u64],
    bytes: &mut [u8],
    byte_cap: u64,
    bp: &mut u64,
    rowids: &mut [i64],
    start_last: &mut Option<i64>,
) -> u8 {
    let w = fast.count;
    if u < MIN_USABLE_SIZE
        || u > page.len() as u64
        || leaf.layout.first > u
        || leaf.layout.content > u
        || leaf.end > leaf.layout.count
        || leaf.end > 32_768
        || cap > rowids.len() as u64
        || w == 0
        || cap > tags.len() as u64 / w
        || cap > vals.len() as u64 / w
        || byte_cap > bytes.len() as u64
        || *bp > byte_cap
    {
        return DRAIN_ROW_BAIL;
    }
    let first = leaf.layout.first;
    let content = leaf.layout.content;
    let end = leaf.end;
    let proven = leaf.proven;
    let max_local = u.wrapping_sub(35);
    let mut cur_at = *at;
    let mut cur_n = *n;
    let mut cur_bp = *bp;
    let mut prev = *last;
    while cur_n < cap && cur_at < end {
        let ptr = first.wrapping_add(cur_at << 1);
        if ptr.wrapping_add(2) > u {
            *at = cur_at;
            *n = cur_n;
            *bp = cur_bp;
            *last = prev;
            return DRAIN_ROW_BAIL;
        }
        let off = ((page[ptr as usize] as u64) << 8) | page[ptr.wrapping_add(1) as usize] as u64;
        if (!proven && off < content) || off >= u {
            *at = cur_at;
            *n = cur_n;
            *bp = cur_bp;
            *last = prev;
            return DRAIN_ROW_BAIL;
        }
        let total: u64;
        let raw_id: u64;
        let body: u64;
        if off.wrapping_add(4) <= u && page[off as usize] > 0 && page[off as usize] < 0x80 {
            total = page[off as usize] as u64;
            let b0 = page[off.wrapping_add(1) as usize];
            if b0 < 0x80 {
                raw_id = b0 as u64;
                body = off.wrapping_add(2);
            } else {
                let b1 = page[off.wrapping_add(2) as usize];
                let v1 = (((b0 & 0x7f) as u64) << 7) | (b1 & 0x7f) as u64;
                if b1 < 0x80 {
                    raw_id = v1;
                    body = off.wrapping_add(3);
                } else {
                    let b2 = page[off.wrapping_add(3) as usize];
                    if b2 < 0x80 {
                        raw_id = (v1 << 7) | b2 as u64;
                        body = off.wrapping_add(4);
                    } else {
                        let (rk, rb) = page_varint(page, off.wrapping_add(1));
                        raw_id = rk;
                        body = rb;
                    }
                }
            }
        } else {
            let (rt, ka) = page_varint(page, off);
            if ka == 0 {
                *at = cur_at;
                *n = cur_n;
                *bp = cur_bp;
                *last = prev;
                return DRAIN_ROW_BAIL;
            }
            let (rk, rb) = page_varint(page, ka);
            total = rt;
            raw_id = rk;
            body = rb;
        }
        if body == 0 || total == 0 || total > max_local || body > u || total > u.wrapping_sub(body)
        {
            *at = cur_at;
            *n = cur_n;
            *bp = cur_bp;
            *last = prev;
            return DRAIN_ROW_BAIL;
        }
        let rowid = raw_id as i64;
        if !proven {
            if let Some(prev_id) = prev
                && rowid <= prev_id
            {
                *at = cur_at;
                *n = cur_n;
                *bp = cur_bp;
                *last = prev;
                return DRAIN_ROW_BAIL;
            }
            if rowid < lo {
                prev = Some(rowid);
                cur_at = cur_at.wrapping_add(1);
                continue;
            }
            if rowid > hi {
                *at = cur_at;
                *n = cur_n;
                *bp = cur_bp;
                *last = prev;
                return DRAIN_ROW_BAIL;
            }
        }
        let rc = emit_range_row_fast(
            fast,
            page,
            u,
            body,
            total,
            rowid,
            cur_n.wrapping_mul(w),
            f,
            tags,
            vals,
            bytes,
            byte_cap,
            &mut cur_bp,
        );
        if rc != DRAIN_ROW_OK {
            *at = cur_at;
            *n = cur_n;
            *bp = cur_bp;
            *last = prev;
            return rc;
        }
        if cur_n == 0 {
            *start_last = prev;
        }
        rowids[cur_n as usize] = rowid;
        prev = Some(rowid);
        cur_n = cur_n.wrapping_add(1);
        cur_at = cur_at.wrapping_add(1);
    }
    *at = cur_at;
    *n = cur_n;
    *bp = cur_bp;
    *last = prev;
    DRAIN_ROW_OK
}

pub fn try_resident_scan_leaf(
    p: &mut Pager,
    pgno: u32,
    u: u64,
    gen_: u64,
    limit: u64,
    walk_last: Option<i64>,
    range: RowRange,
) -> Option<(CursorLeaf, u64)> {
    if pgno == 0
        || pgno == 0xffff_ffff
        || pgno as u64 > page_count(p)
        || is_lock_page(p.pool.geometry, pgno as u64)
        || p.requests == u64::MAX
        || matches!(p.snap.base, Base::Virtual)
    {
        return None;
    }
    let id = PageId { raw: pgno };
    let src = if p.edits.heads.count != 0 {
        None
    } else if let Some(t) = memo_frame(p, pgno, gen_) {
        Some(LeafBytes::Pooled(t))
    } else if (pgno as u64) <= limit {
        let tag = Tag {
            page: id,
            version: VersionKey::Main(p.snap.main_epoch),
        };
        match resident(&p.pool, tag) {
            Some(t) => Some(LeafBytes::Pooled(t)),
            None => {
                if !matches!(p.proof, Proof::Checking) {
                    match p.io.proof_run {
                        Some(run) => match window_span(p, run, tag) {
                            Some(span)
                                if run.stride != 0
                                    && span.off % run.stride == 0
                                    && span.off / run.stride < run.count
                                    && span.len as u64 >= u
                                    && (span.off as u64 + span.len as u64)
                                        <= p.io.read.len() as u64 =>
                            {
                                Some(LeafBytes::Window(pgno, run.stamp, span))
                            }
                            _ => None,
                        },
                        None => None,
                    }
                } else {
                    None
                }
            }
        }
    } else {
        None
    };
    let Some(leaf_src) = src else {
        return None;
    };
    if let LeafBytes::Pooled(tk) = leaf_src
        && matches!(tk.tag.version, VersionKey::Virtual(_) | VersionKey::Hot(..))
    {
        return None;
    }
    let hdr_off = page_header_off(pgno);
    let h_opt = match leaf_src {
        LeafBytes::Pooled(tk) => {
            page_layout(&slot_bytes(&p.pool, tk.slot)[..u as usize], hdr_off).ok()
        }
        LeafBytes::Window(_, _, span) => {
            let so = span.off as u64;
            page_layout(&p.io.read[so as usize..(so + u) as usize], hdr_off).ok()
        }
        LeafBytes::Owned => None,
    };
    let Some(h) = h_opt else {
        return None;
    };
    if h.kind != PAGE_LEAF_TABLE || h.count == 0 {
        return None;
    }
    let mut start = 0u64;
    let mut end = h.count;
    let mut proven = false;
    let mut high = 0i64;
    if let LeafBytes::Pooled(tk) = leaf_src
        && u == p.pool.geometry.usable
    {
        if let Some(s) = cached_seek_layout(&p.pool, tk) {
            if let Some(prev) = walk_last
                && s.low <= prev
            {
                return None;
            }
            let page = &slot_bytes(&p.pool, tk.slot)[..u as usize];
            let bounds_res = 'try_1: {
                let st = if range.lo == i64::MIN {
                    0
                } else {
                    match leaf_floor(page, h, s, range.lo) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }
                };
                let en = if range.hi == i64::MAX {
                    h.count
                } else {
                    match leaf_floor(page, h, s, range.hi + 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }
                };
                Ok((st, en))
            };
            let Ok((st, en)) = bounds_res else {
                return None;
            };
            if st >= en {
                return None;
            }
            start = st;
            end = en;
            proven = true;
            high = s.high;
        } else if range.lo != i64::MIN || range.hi != i64::MAX {
            return None;
        }
    }
    p.requests += 1;
    if let LeafBytes::Pooled(tk) = leaf_src {
        touch_frame(&mut p.pool, tk.slot, ReadHint::Scan);
        if gen_ != 0 {
            memo_note(p, gen_, tk);
        }
    }
    Some((
        CursorLeaf {
            layout: h,
            src: leaf_src,
            end,
            proven,
            high,
        },
        start,
    ))
}

pub fn drain_range_batch(
    db: &mut Database,
    st: &mut Statement,
    fast: FastRange,
    max_rows: u32,
    tags: &mut [u8],
    vals: &mut [u64],
    bytes: &mut [u8],
    out_rows: &mut u32,
    out_bytes: &mut u32,
) -> i32 {
    let w = fast.count;
    if w == 0 || w > LOCAL_FIELDS || st.plan.columns.len() as u64 != w {
        return DRAIN_INELIGIBLE;
    }
    if db.session.frame_owner != st.serial || db.session.frame.len() != 1 {
        return DRAIN_FALLBACK_KEEP;
    }
    let Some(cat) = &db.session.catalog else {
        return DRAIN_FALLBACK_KEEP;
    };
    let cat_epoch = cat.epoch;
    let u = db.session.frame[0].usable;
    if !matches!(db.session.frame[0].resume, ScanResume::Ordered)
        || db.session.frame[0].walk.reverse
        || db.session.frame[0].skip != 0
        || db.session.frame[0].remaining == 0
        || db.session.frame[0].schema_epoch != Some(cat_epoch)
        || db.session.frame[0].mutation != Some(db.session.pager.mutation)
        || u < MIN_USABLE_SIZE
        || u > db.session.pager.pool.geometry.size
        || u > 65_536
        || u != db.session.pager.pool.geometry.usable
    {
        return DRAIN_FALLBACK_KEEP;
    }
    let start_rem = db.session.frame[0].remaining;
    let cap = (max_rows as u64).min(DRAIN_BATCH_MAX).min(start_rem);
    if cap == 0 || cap > tags.len() as u64 / w || cap > vals.len() as u64 / w {
        return DRAIN_FALLBACK_KEEP;
    }
    let byte_cap = (bytes.len() as u64).min(DRAIN_MAX_BYTES.min(db.session.frame[0].cap));
    if db.session.frame[0].cap == 0 || (byte_cap == 0 && !bytes.is_empty()) {
        return DRAIN_FALLBACK_KEEP;
    }
    if (st.rb_rowids.len() as u64) < DRAIN_BATCH_MAX {
        st.rb_rowids = vec![0; DRAIN_BATCH_MAX as usize];
    }
    st.rb_segs.clear();
    st.rb_popped.clear();
    let lo = db.session.frame[0].walk.range.lo;
    let hi = db.session.frame[0].walk.range.hi;
    let gen_ = memo_gen(&mut db.session.pager);
    let limit = main_seek_limit(&db.session.pager);
    let mut n = 0u64;
    let mut bp = 0u64;
    let orig_last = db.session.frame[0].walk.last;
    let start_leaf = match db.session.frame[0].leaf {
        Some(cur) if db.session.frame[0].at < cur.end => Some(cur),
        _ => None,
    };
    let start_at = if start_leaf.is_some() {
        db.session.frame[0].at
    } else {
        0
    };
    let mut start_last = orig_last;
    let mut step_next = false;
    let mut need_bytes = false;
    while n < cap {
        let mut popped = false;
        let pre_leaf_last = db.session.frame[0].walk.last;
        if let Some(cur) = db.session.frame[0].leaf
            && db.session.frame[0].at >= cur.end
        {
            db.session.frame[0].leaf = None;
        }
        let leaf = match db.session.frame[0].leaf {
            Some(cur) => cur,
            None => {
                let plen = db.session.frame[0].walk.pending.len() as u64;
                if plen == 0 || db.session.frame[0].walk.remaining == 0 {
                    step_next = true;
                    break;
                }
                let node = db.session.frame[0].walk.pending[(plen - 1) as usize];
                if node.depth > MAX_BTREE_DEPTH {
                    step_next = true;
                    break;
                }
                let Some((next_leaf_v, next_at)) = ({
                    let walk_last = db.session.frame[0].walk.last;
                    let range = db.session.frame[0].walk.range;
                    try_resident_scan_leaf(
                        &mut db.session.pager,
                        node.pgno,
                        u,
                        gen_,
                        limit,
                        walk_last,
                        range,
                    )
                }) else {
                    step_next = true;
                    break;
                };
                let _ = db.session.frame[0]
                    .walk
                    .pending
                    .pop()
                    .ok_or(NotFound {})
                    .ok();
                db.session.frame[0].walk.remaining -= 1;
                st.rb_popped.push(node);
                popped = true;
                db.session.frame[0].leaf = Some(next_leaf_v);
                db.session.frame[0].at = next_at;
                next_leaf_v
            }
        };
        let seg_start_n = n;
        let f0 = &mut db.session.frame[0];
        let rc = match leaf.src {
            LeafBytes::Pooled(tk) => {
                if ticket_current_fast(&db.session.pager.pool, tk) {
                    drain_range_leaf(
                        &slot_bytes(&db.session.pager.pool, tk.slot)[..u as usize],
                        u,
                        leaf,
                        fast,
                        lo,
                        hi,
                        &mut f0.at,
                        &mut f0.walk.last,
                        cap,
                        &mut n,
                        &mut f0.fields,
                        tags,
                        vals,
                        bytes,
                        byte_cap,
                        &mut bp,
                        &mut st.rb_rowids,
                        &mut start_last,
                    )
                } else {
                    DRAIN_ROW_BAIL
                }
            }
            LeafBytes::Window(_, stamp, span) => match db.session.pager.io.proof_run {
                Some(run)
                    if run.stamp == stamp
                        && span.len as u64 >= u
                        && (span.off as u64 + span.len as u64)
                            <= db.session.pager.io.read.len() as u64 =>
                {
                    let so = span.off as u64;
                    drain_range_leaf(
                        &db.session.pager.io.read[so as usize..(so + u) as usize],
                        u,
                        leaf,
                        fast,
                        lo,
                        hi,
                        &mut f0.at,
                        &mut f0.walk.last,
                        cap,
                        &mut n,
                        &mut f0.fields,
                        tags,
                        vals,
                        bytes,
                        byte_cap,
                        &mut bp,
                        &mut st.rb_rowids,
                        &mut start_last,
                    )
                }
                _ => DRAIN_ROW_BAIL,
            },
            LeafBytes::Owned => {
                if f0.buf.page.len() as u64 >= u {
                    drain_range_leaf(
                        &f0.buf.page[..u as usize],
                        u,
                        leaf,
                        fast,
                        lo,
                        hi,
                        &mut f0.at,
                        &mut f0.walk.last,
                        cap,
                        &mut n,
                        &mut f0.fields,
                        tags,
                        vals,
                        bytes,
                        byte_cap,
                        &mut bp,
                        &mut st.rb_rowids,
                        &mut start_last,
                    )
                } else {
                    DRAIN_ROW_BAIL
                }
            }
        };
        if n > seg_start_n {
            let emitted = n - seg_start_n;
            st.rb_segs.push(RangeLeafSeg {
                leaf,
                first_at: db.session.frame[0].at - emitted,
                start_n: seg_start_n as u32,
                end_n: n as u32,
                pop_count: st.rb_popped.len() as u64,
            });
        }
        if rc == DRAIN_ROW_OK {
            if db.session.frame[0].at >= leaf.end {
                db.session.frame[0].leaf = None;
            }
            continue;
        }
        if popped
            && n == seg_start_n
            && let Some(node) = st.rb_popped.pop().ok_or(NotFound {}).ok()
        {
            db.session.frame[0].walk.pending.push(node);
            db.session.frame[0].walk.remaining += 1;
            if db.session.pager.requests > 0 {
                db.session.pager.requests -= 1;
            }
            db.session.frame[0].leaf = None;
            db.session.frame[0].at = 0;
            db.session.frame[0].walk.last = pre_leaf_last;
        }
        if rc == DRAIN_ROW_FULL {
            step_next = false;
        } else if rc == DRAIN_ROW_TOO_BIG {
            if bytes.is_empty() {
                need_bytes = true;
            } else {
                step_next = true;
            }
        } else {
            step_next = true;
        }
        break;
    }
    if n == 0 {
        return if need_bytes {
            DRAIN_NEED_BYTES
        } else {
            DRAIN_FALLBACK_KEEP
        };
    }
    let next_rem = start_rem - n;
    db.session.frame[0].remaining = next_rem;
    if next_rem == 0 {
        db.session.frame[0].leaf = None;
        db.session.frame[0].resume = ScanResume::End;
        step_next = true;
    }
    st.rb_pos = 0;
    st.rb_len = n as u32;
    st.rb_kind = DrainBufKind::Range;
    st.rb_has_keys = false;
    st.rb_start_rem = start_rem;
    st.rb_start_last = orig_last;
    st.rb_start_leaf = start_leaf;
    st.rb_start_at = start_at;
    st.rb_gate = 1;
    *out_rows = n as u32;
    *out_bytes = bp as u32;
    if step_next {
        DRAIN_RANGE_ROWS_STEP_NEXT
    } else {
        DRAIN_RANGE_ROWS
    }
}

/// Fast scan of one `PAGE_LEAF_INDEX` page for a single-column integer-equality
/// `Rowid`-tail lookup when callers do not need saved key bytes. Stops at the
/// first non-matching integer key (`hit_end = true`) or the first cell outside
/// the compact 2-integer `[3, t0, t1]` encoding (`hit_end = false`, so the
/// caller resumes the general `index_entry` loop at `cur_at`).
#[inline(never)]
pub fn scan_index_leaf_int_eq(
    idx_page: &[u8],
    h: PageLayout,
    start_at: u64,
    eq_val: i64,
    lo: i64,
    hi: i64,
    cap: u64,
    rids: &mut [i64],
    out_ats: &mut [i64],
) -> (u64, u64, bool) {
    let u = idx_page.len() as u64;
    let (first, content, count) = (h.first, h.content, h.count);
    if !seek_page_valid_bounds(u, first, content, count)
        || cap > rids.len() as u64
        || cap > out_ats.len() as u64
    {
        return (0, start_at, false);
    }
    let mut matched = 0u64;
    let mut cur_at = start_at;
    while matched < cap && cur_at < count {
        let (ok, v0, key) = read_arity1_int_cell_at(idx_page, u, first, content, cur_at);
        if !ok {
            break;
        }
        if v0 != eq_val {
            return (matched, cur_at, true);
        }
        cur_at = cur_at.wrapping_add(1);
        if key < lo || key > hi {
            continue;
        }
        rids[matched as usize] = key;
        out_ats[matched as usize] = cur_at as i64;
        matched = matched.wrapping_add(1);
    }
    (matched, cur_at, cur_at >= count)
}

pub fn scan_index_leaf_batch(
    idx_page: &[u8],
    h: PageLayout,
    eff: &IndexPlan,
    lits: &[u8],
    start_at: u64,
    lo: i64,
    hi: i64,
    cap: u64,
    need_keys: bool,
    rec: &mut Rec,
    rids: &mut [i64],
    out_ats: &mut [i64],
    out_kpacks: &mut [i64],
    rb_keys: &mut Bytes,
) -> (u64, bool) {
    let mut matched = 0u64;
    let mut hit_end = false;
    let mut cur_at = start_at;
    if !need_keys
        && h.kind == PAGE_LEAF_INDEX
        && matches!(eff.tail, IndexTail::Rowid)
        && eff.arity == 1
        && let IndexAccess::Bounded(_, aff, bounds) = eff.access
        && let Some(eq_val) = bounded_int_eq(aff, bounds)
    {
        let (m, next_at, done) =
            scan_index_leaf_int_eq(idx_page, h, start_at, eq_val, lo, hi, cap, rids, out_ats);
        if done {
            return (m, true);
        }
        matched = m;
        cur_at = next_at;
    }
    while matched < cap && cur_at < h.count {
        let Ok(cell) = index_cell(idx_page, h, cur_at) else {
            hit_end = true;
            break;
        };
        if cell.local != cell.total
            || cell.payload_off > idx_page.len() as u64
            || cell.local > idx_page.len() as u64 - cell.payload_off
        {
            hit_end = true;
            break;
        }
        let payload =
            &idx_page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
        let Ok((ord, id)) = index_entry(payload, eff, lits, rec) else {
            hit_end = true;
            break;
        };
        if matches!(ord, Ordering::Greater) || matches!(ord, Ordering::Less) {
            hit_end = true;
            break;
        }
        let Some(key) = id else {
            hit_end = true;
            break;
        };
        cur_at += 1;
        if key < lo || key > hi {
            continue;
        }
        rids[matched as usize] = key;
        out_ats[matched as usize] = cur_at as i64;
        if need_keys {
            let koff = rb_keys.len() as u64;
            rb_keys.push_bytes(payload);
            out_kpacks[matched as usize] = ((koff << 32) | payload.len() as u64) as i64;
        }
        matched += 1;
    }
    if cur_at >= h.count {
        hit_end = true;
    }
    (matched, hit_end)
}

#[derive(Debug)]
pub struct IndexLeafCache {
    pub has_last: bool,
    pub dirty: bool,
    pub slot: u32,
    pub pgno: u32,
    pub inc: Epoch,
    pub sl: SeekLayout,
    pub lo: i64,
    pub hi: i64,
    pub blo: i64,
    pub bhi: i64,
}

#[inline]
pub fn index_leaf_cache_init(p: &Pager, gen_: u64, root: u32) -> IndexLeafCache {
    let init_lm = p.memo.leaf;
    if init_lm.gen_ == gen_ && init_lm.root == root {
        let islot = init_lm.slot as u64;
        if islot < p.pool.frames.len() as u64
            && let Some(f) = p.pool.frames[islot as usize]
            && f.incarnation.raw == init_lm.incarnation.raw
            && f.tag.page.raw == init_lm.page
            && !matches!(f.tag.version, VersionKey::Private(_))
            && let LayoutProof::Table(epoch, sl) = f.layout
            && epoch.raw == f.content.raw
            && sl.header.kind == PAGE_LEAF_TABLE
        {
            let eff_lo = if sl.low > init_lm.low {
                sl.low
            } else {
                init_lm.low
            };
            let eff_hi = if sl.high < init_lm.high {
                sl.high
            } else {
                init_lm.high
            };
            if eff_lo <= eff_hi {
                return IndexLeafCache {
                    has_last: true,
                    dirty: false,
                    slot: init_lm.slot,
                    pgno: init_lm.page,
                    inc: init_lm.incarnation,
                    sl,
                    lo: eff_lo,
                    hi: eff_hi,
                    blo: init_lm.low,
                    bhi: init_lm.high,
                };
            }
        }
    }
    IndexLeafCache {
        has_last: false,
        dirty: false,
        slot: 0,
        pgno: 0,
        inc: Epoch { raw: 0 },
        sl: EMPTY_SEEK_LAYOUT,
        lo: 0,
        hi: -1,
        blo: 0,
        bhi: -1,
    }
}

#[inline]
pub fn index_leaf_cache_record(lm: &mut IndexLeafCache, key: i64, hit: &SeekLeafHit) {
    let sl = hit.sl;
    if sl.header.kind == PAGE_LEAF_TABLE {
        let eff_lo = if sl.low > hit.lo { sl.low } else { hit.lo };
        let eff_hi = if sl.high < hit.hi { sl.high } else { hit.hi };
        if eff_lo <= eff_hi && key >= eff_lo && key <= eff_hi {
            *lm = IndexLeafCache {
                has_last: true,
                dirty: true,
                slot: hit.slot,
                pgno: hit.pgno,
                inc: hit.inc,
                sl,
                lo: eff_lo,
                hi: eff_hi,
                blo: hit.lo,
                bhi: hit.hi,
            };
        }
    }
}

#[inline]
pub fn index_leaf_cache_flush(p: &mut Pager, gen_: u64, root: u32, lm: &IndexLeafCache) {
    if lm.dirty {
        p.memo.leaf = LeafMemo {
            gen_,
            root,
            page: lm.pgno,
            slot: lm.slot,
            incarnation: lm.inc,
            low: lm.blo,
            high: lm.bhi,
        };
    }
}

pub fn resume_index_scan_leaf(
    db: &mut Database,
    plan: &SelectPlan,
    top: u64,
    h: PageLayout,
    eff: &IndexPlan,
    u: u64,
    from_at: u64,
    lo: i64,
    hi: i64,
    cap: u64,
    is_borrowed: bool,
    need_keys: bool,
    rids: &mut [i64],
    ats: &mut [i64],
    kpacks: &mut [i64],
    rb_keys: &mut Bytes,
) -> (u64, bool) {
    if is_borrowed {
        let Some(itk) = db.session.frame[0].ordered[0].frames[top as usize].ticket else {
            return (0, true);
        };
        if !ticket_current_fast(&db.session.pager.pool, itk) {
            return (0, true);
        }
        let f0 = &mut db.session.frame[0];
        let lits = if f0.use_bound_lits {
            &f0.bound_lits
        } else {
            &plan.query.lits
        };
        scan_index_leaf_batch(
            &slot_bytes(&db.session.pager.pool, itk.slot)[..u as usize],
            h,
            eff,
            lits,
            from_at,
            lo,
            hi,
            cap,
            need_keys,
            &mut f0.buf.rec,
            rids,
            ats,
            kpacks,
            rb_keys,
        )
    } else {
        if (db.session.frame[0].ordered[0].frames[top as usize]
            .bytes
            .len() as u64)
            < u
        {
            return (0, true);
        }
        let f0 = &mut db.session.frame[0];
        let lits = if f0.use_bound_lits {
            &f0.bound_lits
        } else {
            &plan.query.lits
        };
        scan_index_leaf_batch(
            &f0.ordered[0].frames[top as usize].bytes[..u as usize],
            h,
            eff,
            lits,
            from_at,
            lo,
            hi,
            cap,
            need_keys,
            &mut f0.buf.rec,
            rids,
            ats,
            kpacks,
            rb_keys,
        )
    }
}

#[inline(always)]
pub fn resume_index_fetch_int2(
    p: &mut Pager,
    root: u32,
    gen_: u64,
    limit: u64,
    u: u64,
    root_slot: u32,
    root_inc: Epoch,
    root_sl: SeekLayout,
    key: i64,
    s0: u8,
    s1: u8,
    need: u64,
    lm: &mut IndexLeafCache,
    branch: &mut SeekBranchHint,
    hit: &mut SeekLeafHit,
    hc: &mut Int2HdrCache,
    v0: &mut i64,
    v1: &mut i64,
) -> bool {
    let mark = seek_mark(p);
    if lm.has_last && key >= lm.lo && key <= lm.hi {
        if charge_requests(p, 1) {
            let tpage = &p.pool.slabs[lm.slot as u64 as usize][..u as usize];
            let span = leaf_local_span(tpage, lm.sl, key);
            if span != 0
                && decode_local_int2(
                    tpage,
                    u,
                    span >> 32,
                    span & 0xffff_ffff,
                    key,
                    s0,
                    s1,
                    need,
                    hc,
                    v0,
                    v1,
                )
            {
                return true;
            }
        }
        seek_undo(p, mark);
        return false;
    }
    let span = seek_resident_rowid_from_root(
        p, root, gen_, limit, root_slot, root_inc, root_sl, key, branch, hit,
    );
    if span != 0 {
        let tpage = &slot_bytes(&p.pool, FrameId { raw: hit.slot })[..u as usize];
        if decode_local_int2(
            tpage,
            u,
            span >> 32,
            span & 0xffff_ffff,
            key,
            s0,
            s1,
            need,
            hc,
            v0,
            v1,
        ) {
            index_leaf_cache_record(lm, key, hit);
            return true;
        }
    }
    seek_undo(p, mark);
    false
}

#[derive(Clone, Copy, Debug)]
pub enum IndexLeafPrep {
    Ineligible,
    Fallback,
    Ready {
        u: u64,
        ix: IndexPlan,
        top: u64,
        h: PageLayout,
        start_at: u64,
        start_rem: u64,
    },
}

#[inline]
pub fn prepare_index_leaf(db: &Database, cat_epoch: Epoch) -> IndexLeafPrep {
    let u = db.session.frame[0].usable;
    if !matches!(db.session.frame[0].resume, ScanResume::Index)
        || db.session.frame[0].skip != 0
        || db.session.frame[0].remaining == 0
        || db.session.frame[0].schema_epoch != Some(cat_epoch)
        || db.session.frame[0].mutation != Some(db.session.pager.mutation)
        || u < MIN_USABLE_SIZE
        || u > db.session.pager.pool.geometry.size
        || u > 65_536
        || u != db.session.pager.pool.geometry.usable
    {
        return IndexLeafPrep::Fallback;
    }
    let Some(ix) = db.session.frame[0].source.index else {
        return IndexLeafPrep::Ineligible;
    };
    if !matches!(ix.tail, IndexTail::Rowid) {
        return IndexLeafPrep::Ineligible;
    }
    if db.session.frame[0].ordered.is_empty()
        || db.session.frame[0].ordered[0].next_page.is_some()
        || db.session.frame[0].ordered[0].exhausted
        || db.session.frame[0].ordered[0].frames.is_empty()
    {
        return IndexLeafPrep::Fallback;
    }
    let top = db.session.frame[0].ordered[0].frames.len() as u64 - 1;
    let h = db.session.frame[0].ordered[0].frames[top as usize].layout;
    let start_at = db.session.frame[0].ordered[0].frames[top as usize].at;
    if h.kind != PAGE_LEAF_INDEX
        || db.session.frame[0].ordered[0].frames[top as usize].child_next
        || start_at >= h.count
    {
        return IndexLeafPrep::Fallback;
    }
    let start_rem = db.session.frame[0].remaining;
    IndexLeafPrep::Ready {
        u,
        ix,
        top,
        h,
        start_at,
        start_rem,
    }
}

pub fn resume_index_int2(
    db: &mut Database,
    st: &mut Statement,
    cat_epoch: Epoch,
    plan: &SelectPlan,
) -> bool {
    let fast = plan.range;
    if fast.count != 2
        || fast.need > 8
        || matches!(fast.fields[0].affinity, Affinity::Real)
        || matches!(fast.fields[1].affinity, Affinity::Real)
    {
        return false;
    }
    let IndexLeafPrep::Ready {
        u,
        ix,
        top,
        h,
        start_at,
        start_rem,
    } = prepare_index_leaf(db, cat_epoch)
    else {
        return false;
    };
    let gen_ = memo_gen(&mut db.session.pager);
    if gen_ == 0 {
        return false;
    }
    let is_borrowed = db.session.frame[0].ordered[0].frames[top as usize]
        .bytes
        .is_empty();
    let need_keys = is_borrowed && !matches!(db.session.pager.lease.access, Access::Reader);
    let eff = plan_for_phase(&ix, db.session.frame[0].ordered[0].phase);
    let lo = db.session.frame[0].walk.range.lo;
    let hi = db.session.frame[0].walk.range.hi;
    let rem1 = start_rem - 1;
    let save_row0_key = need_keys && rem1 > 0;
    if save_row0_key {
        st.rb_keys.clear();
    }
    let mut r0 = [0i64; 1];
    let mut a0 = [0i64; 1];
    let mut k0 = [0i64; 1];
    let (m0, hit_end0) = resume_index_scan_leaf(
        db,
        plan,
        top,
        h,
        &eff,
        u,
        start_at,
        lo,
        hi,
        1,
        is_borrowed,
        save_row0_key,
        &mut r0,
        &mut a0,
        &mut k0,
        &mut st.rb_keys,
    );
    if m0 == 0 {
        return false;
    }
    if matches!(db.session.pager.phase, Phase::Poisoned) {
        return false;
    }
    let limit = main_seek_limit(&db.session.pager);
    let root_mark = seek_mark(&db.session.pager);
    let Ok(Some((root_slot, root_sl, root_inc))) =
        seek_resident_slot(&mut db.session.pager, fast.root, gen_, limit)
    else {
        seek_undo(&mut db.session.pager, root_mark);
        return false;
    };
    seek_undo(&mut db.session.pager, root_mark);
    let mut lm = index_leaf_cache_init(&db.session.pager, gen_, fast.root);
    let mut branch = SeekBranchHint {
        slot: 0,
        depth: 0,
        lo: 0,
        hi: -1,
        sl: EMPTY_SEEK_LAYOUT,
    };
    let mut hit = SeekLeafHit {
        slot: 0,
        pgno: 0,
        inc: Epoch { raw: 0 },
        lo: 0,
        hi: -1,
        sl: EMPTY_SEEK_LAYOUT,
    };
    let mut hc = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    let s0 = fast.fields[0].slot;
    let s1 = fast.fields[1].slot;
    let mut first0 = 0i64;
    let mut first1 = 0i64;
    if !resume_index_fetch_int2(
        &mut db.session.pager,
        fast.root,
        gen_,
        limit,
        u,
        root_slot,
        root_inc,
        root_sl,
        r0[0],
        s0,
        s1,
        fast.need,
        &mut lm,
        &mut branch,
        &mut hit,
        &mut hc,
        &mut first0,
        &mut first1,
    ) {
        return false;
    }
    set_owned_int(&mut st.cells[0], first0);
    set_owned_int(&mut st.cells[1], first1);
    let at0 = a0[0] as u64;
    db.session.frame[0].ordered[0].frames[top as usize].at = at0;
    db.session.frame[0].ordered[0].has_seek = false;
    db.session.frame[0].remaining = rem1;
    if rem1 == 0 {
        db.session.frame[0].resume = ScanResume::End;
    } else if save_row0_key {
        let kp0 = k0[0] as u64;
        let off0 = kp0 >> 32;
        let len0 = kp0 & 0xffff_ffff;
        if off0 + len0 <= st.rb_keys.len() as u64 {
            db.session.frame[0].idx_key.clear();
            db.session.frame[0]
                .idx_key
                .push_bytes(&st.rb_keys[off0 as usize..(off0 + len0) as usize]);
        }
    }
    if rem1 > 0 && !hit_end0 && at0 < h.count {
        let bcap = RANGE_BUF_CAP.min(rem1);
        let buf_keys = need_keys && rem1 > 1;
        // Reuse the flushed statement buffers directly (rowids in the upper
        // half of rb_vals, next_at in rb_rowids) to avoid zeroing 3 KiB of
        // stack scratch on every resume.
        if (st.rb_vals.len() as u64) < RANGE_BUF_CAP * 2 {
            st.rb_vals = vec![0; (RANGE_BUF_CAP * 2) as usize];
        }
        if (st.rb_rowids.len() as u64) < RANGE_BUF_CAP {
            st.rb_rowids = vec![0; RANGE_BUF_CAP as usize];
        }
        let matched = if buf_keys {
            st.rb_keys.clear();
            let mut kpacks = [0i64; 128];
            let (raw_m, _) = resume_index_scan_leaf(
                db,
                plan,
                top,
                h,
                &eff,
                u,
                at0,
                lo,
                hi,
                bcap,
                is_borrowed,
                buf_keys,
                &mut st.rb_vals[RANGE_BUF_CAP as usize..(RANGE_BUF_CAP * 2) as usize],
                &mut st.rb_rowids,
                &mut kpacks,
                &mut st.rb_keys,
            );
            let mut ok = 0u64;
            while ok < raw_m {
                let a = st.rb_rowids[ok as usize];
                let kp = kpacks[ok as usize] as u64;
                let koff = kp >> 32;
                let klen = kp & 0xffff_ffff;
                if a < 0 || a as u64 >= 0x1_0000 || koff >= 0x100_0000 || klen > 0x1_ffff {
                    break;
                }
                st.rb_rowids[ok as usize] = (a as u64 | (koff << 16) | (klen << 40)) as i64;
                ok += 1;
            }
            ok
        } else {
            let mut empty_kp: [i64; 0] = [];
            let (raw_m, _) = resume_index_scan_leaf(
                db,
                plan,
                top,
                h,
                &eff,
                u,
                at0,
                lo,
                hi,
                bcap,
                is_borrowed,
                buf_keys,
                &mut st.rb_vals[RANGE_BUF_CAP as usize..(RANGE_BUF_CAP * 2) as usize],
                &mut st.rb_rowids,
                &mut empty_kp,
                &mut st.rb_keys,
            );
            raw_m
        };
        let mut n = 0u64;
        {
            let rv = &mut st.rb_vals[..(RANGE_BUF_CAP * 2) as usize];
            while n < matched {
                // For every n < matched <= RANGE_BUF_CAP, 2*n + 1 <= RANGE_BUF_CAP + n,
                // so reading rv[RANGE_BUF_CAP + n] before writing rv[2*n..=2*n+1]
                // never overwrites an unread rowid.
                let rid = rv[(RANGE_BUF_CAP + n) as usize];
                let mut bv0 = 0i64;
                let mut bv1 = 0i64;
                if !resume_index_fetch_int2(
                    &mut db.session.pager,
                    fast.root,
                    gen_,
                    limit,
                    u,
                    root_slot,
                    root_inc,
                    root_sl,
                    rid,
                    s0,
                    s1,
                    fast.need,
                    &mut lm,
                    &mut branch,
                    &mut hit,
                    &mut hc,
                    &mut bv0,
                    &mut bv1,
                ) {
                    break;
                }
                let base = n << 1;
                rv[base as usize] = bv0;
                rv[(base + 1) as usize] = bv1;
                n += 1;
            }
        }
        if n > 0 {
            st.rb_pos = 0;
            st.rb_len = n as u32;
            st.rb_kind = DrainBufKind::IndexInt2;
            st.rb_has_keys = buf_keys;
            st.rb_start_rem = rem1;
        }
    }
    index_leaf_cache_flush(&mut db.session.pager, gen_, fast.root, &lm);
    true
}

pub fn drain_index_batch(
    db: &mut Database,
    st: &mut Statement,
    plan: &SelectPlan,
    max_rows: u32,
    tags: &mut [u8],
    vals: &mut [u64],
    bytes: &mut [u8],
    out_rows: &mut u32,
    out_bytes: &mut u32,
) -> i32 {
    let fast = plan.range;
    let w = fast.count;
    if w == 0 || w > LOCAL_FIELDS || st.plan.columns.len() as u64 != w {
        return DRAIN_INELIGIBLE;
    }
    if db.session.frame_owner != st.serial || db.session.frame.len() != 1 {
        return DRAIN_FALLBACK_KEEP;
    }
    let Some(cat) = &db.session.catalog else {
        return DRAIN_FALLBACK_KEEP;
    };
    let cat_epoch = cat.epoch;
    let (u, ix, top, h, start_at, start_rem) = match prepare_index_leaf(db, cat_epoch) {
        IndexLeafPrep::Ready {
            u,
            ix,
            top,
            h,
            start_at,
            start_rem,
        } => (u, ix, top, h, start_at, start_rem),
        IndexLeafPrep::Ineligible => return DRAIN_INELIGIBLE,
        IndexLeafPrep::Fallback => return DRAIN_FALLBACK_KEEP,
    };
    let cap = (max_rows as u64).min(DRAIN_BATCH_MAX).min(start_rem);
    if cap == 0 || cap > tags.len() as u64 / w || cap > vals.len() as u64 / w {
        return DRAIN_FALLBACK_KEEP;
    }
    let gen_ = memo_gen(&mut db.session.pager);
    if gen_ == 0 {
        return DRAIN_FALLBACK_KEEP;
    }
    if (st.rb_vals.len() as u64) < DRAIN_BATCH_MAX {
        st.rb_vals = vec![0; DRAIN_BATCH_MAX as usize];
    }
    if (st.rb_rowids.len() as u64) < DRAIN_BATCH_MAX {
        st.rb_rowids = vec![0; DRAIN_BATCH_MAX as usize];
    }
    let is_borrowed = db.session.frame[0].ordered[0].frames[top as usize]
        .bytes
        .is_empty();
    let need_keys = is_borrowed && !matches!(db.session.pager.lease.access, Access::Reader);
    if need_keys {
        st.rb_keys.clear();
    }
    let eff = plan_for_phase(&ix, db.session.frame[0].ordered[0].phase);
    let lo = db.session.frame[0].walk.range.lo;
    let hi = db.session.frame[0].walk.range.hi;
    let mut rids = [0i64; 129];
    let (matched, hit_end) = if is_borrowed {
        let Some(itk) = db.session.frame[0].ordered[0].frames[top as usize].ticket else {
            return DRAIN_FALLBACK_KEEP;
        };
        if !ticket_current_fast(&db.session.pager.pool, itk) {
            return DRAIN_FALLBACK_KEEP;
        }
        let f0 = &mut db.session.frame[0];
        let lits = if f0.use_bound_lits {
            &f0.bound_lits
        } else {
            &plan.query.lits
        };
        scan_index_leaf_batch(
            &slot_bytes(&db.session.pager.pool, itk.slot)[..u as usize],
            h,
            &eff,
            lits,
            start_at,
            lo,
            hi,
            cap,
            need_keys,
            &mut f0.buf.rec,
            &mut rids,
            &mut st.rb_vals,
            &mut st.rb_rowids,
            &mut st.rb_keys,
        )
    } else {
        if (db.session.frame[0].ordered[0].frames[top as usize]
            .bytes
            .len() as u64)
            < u
        {
            return DRAIN_FALLBACK_KEEP;
        }
        let f0 = &mut db.session.frame[0];
        let lits = if f0.use_bound_lits {
            &f0.bound_lits
        } else {
            &plan.query.lits
        };
        scan_index_leaf_batch(
            &f0.ordered[0].frames[top as usize].bytes[..u as usize],
            h,
            &eff,
            lits,
            start_at,
            lo,
            hi,
            cap,
            need_keys,
            &mut f0.buf.rec,
            &mut rids,
            &mut st.rb_vals,
            &mut st.rb_rowids,
            &mut st.rb_keys,
        )
    };
    if matched == 0 {
        return DRAIN_FALLBACK_KEEP;
    }
    let byte_cap = (bytes.len() as u64).min(DRAIN_MAX_BYTES.min(db.session.frame[0].cap));
    if db.session.frame[0].cap == 0 || (byte_cap == 0 && !bytes.is_empty()) {
        return DRAIN_FALLBACK_KEEP;
    }
    if matches!(db.session.pager.phase, Phase::Poisoned) {
        return DRAIN_FALLBACK_KEEP;
    }
    let limit = main_seek_limit(&db.session.pager);
    let root_mark = seek_mark(&db.session.pager);
    let Ok(Some((root_slot, root_sl, root_inc))) =
        seek_resident_slot(&mut db.session.pager, fast.root, gen_, limit)
    else {
        seek_undo(&mut db.session.pager, root_mark);
        return DRAIN_FALLBACK_KEEP;
    };
    // Refund the batch probe; each rowid descent pays for its own root request.
    seek_undo(&mut db.session.pager, root_mark);
    let mut lm = index_leaf_cache_init(&db.session.pager, gen_, fast.root);
    let mut branch = SeekBranchHint {
        slot: 0,
        depth: 0,
        lo: 0,
        hi: -1,
        sl: EMPTY_SEEK_LAYOUT,
    };
    let mut hit = SeekLeafHit {
        slot: 0,
        pgno: 0,
        inc: Epoch { raw: 0 },
        lo: 0,
        hi: -1,
        sl: EMPTY_SEEK_LAYOUT,
    };
    let mut n = 0u64;
    let mut bp = 0u64;
    let mut step_next = hit_end;
    let mut need_bytes = false;
    while n < matched {
        let key = rids[n as usize];
        let mut used_cache = false;
        let mut rc = DRAIN_ROW_BAIL;
        let mark = seek_mark(&db.session.pager);
        if lm.has_last && key >= lm.lo && key <= lm.hi {
            if charge_requests(&mut db.session.pager, 1) {
                used_cache = true;
                let tpage = &db.session.pager.pool.slabs[lm.slot as u64 as usize][..u as usize];
                let span = leaf_local_span(tpage, lm.sl, key);
                rc = if span != 0 {
                    emit_range_row_fast(
                        fast,
                        tpage,
                        u,
                        span >> 32,
                        span & 0xffff_ffff,
                        key,
                        n * w,
                        &mut db.session.frame[0].fields,
                        tags,
                        vals,
                        bytes,
                        byte_cap,
                        &mut bp,
                    )
                } else {
                    DRAIN_ROW_BAIL
                };
            }
        } else {
            let span = seek_resident_rowid_from_root(
                &mut db.session.pager,
                fast.root,
                gen_,
                limit,
                root_slot,
                root_inc,
                root_sl,
                key,
                &mut branch,
                &mut hit,
            );
            rc = if span != 0 {
                let tpage =
                    &slot_bytes(&db.session.pager.pool, FrameId { raw: hit.slot })[..u as usize];
                emit_range_row_fast(
                    fast,
                    tpage,
                    u,
                    span >> 32,
                    span & 0xffff_ffff,
                    key,
                    n * w,
                    &mut db.session.frame[0].fields,
                    tags,
                    vals,
                    bytes,
                    byte_cap,
                    &mut bp,
                )
            } else {
                DRAIN_ROW_BAIL
            };
        }
        if rc != DRAIN_ROW_OK {
            seek_undo(&mut db.session.pager, mark);
            if rc == DRAIN_ROW_FULL {
                step_next = false;
            } else if rc == DRAIN_ROW_TOO_BIG {
                if bytes.is_empty() {
                    need_bytes = true;
                } else {
                    step_next = true;
                }
            } else {
                step_next = true;
            }
            break;
        }
        if !used_cache {
            index_leaf_cache_record(&mut lm, key, &hit);
        }
        n += 1;
    }
    index_leaf_cache_flush(&mut db.session.pager, gen_, fast.root, &lm);
    if n == 0 {
        return if need_bytes {
            DRAIN_NEED_BYTES
        } else {
            DRAIN_FALLBACK_KEEP
        };
    }
    if n == start_rem {
        step_next = true;
    }
    st.rb_pos = 0;
    st.rb_len = n as u32;
    st.rb_kind = DrainBufKind::Index;
    st.rb_has_keys = need_keys;
    st.rb_start_rem = start_rem;
    st.rb_gate = 1;
    *out_rows = n as u32;
    *out_bytes = bp as u32;
    if step_next {
        DRAIN_RANGE_ROWS_STEP_NEXT
    } else {
        DRAIN_RANGE_ROWS
    }
}
