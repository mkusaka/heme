use crate::*;

// ---- mutation ----------------------------------------------------------------
/// One frame per level. Rowid comparisons never follow overflow, so
/// the branch decision and exact landing can use the same borrowed page.
pub fn tr_rowid_path(
    p: &mut Pager,
    spec: &TreeSpec,
    target: i64,
    path: &mut Vec<Step>,
) -> Result<Option<Payload>, Error> {
    let (hit, _, _) = tr_rowid_hit(p, spec, target, path)?;
    match hit {
        Some((data, _)) => Ok(Some(data)),
        None => Ok(None),
    }
}

/// Checked table-node header (`TableLeaf` or `TableBranch`) for `tr_rowid_hit` / `tr_rowid_lookup`.
#[inline]
pub fn tr_table_head(page: &[u8], id: PageId, g: Geometry, spec: &TreeSpec) -> Result<Node, Error> {
    let u = g.usable;
    if u > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    let h = if id.raw == 1 { DB_HEADER_LEN } else { 0 };
    if h + 8 > u {
        return Err(Error::Corrupt);
    }
    let mark = page[h as usize];
    let (kind, first) = if mark == PAGE_LEAF_TABLE {
        (NodeKind::TableLeaf, h + 8)
    } else if mark == PAGE_INTERIOR_TABLE {
        (NodeKind::TableBranch, h + 12)
    } else {
        return Err(Error::Corrupt);
    };
    let count = load_u16_be(page, h + 3) as u64;
    let start = load_u16_be(page, h + 5) as u64;
    let content = if start == 0 {
        if u != MAX_PAGE_SIZE {
            return Err(Error::Corrupt);
        }
        MAX_PAGE_SIZE
    } else {
        start
    };
    if content > u || first + count * 2 > content || count * 4 > u - content {
        return Err(Error::Corrupt);
    }
    let block = load_u16_be(page, h + 1) as u64;
    if page[(h + 7) as usize] > 60 || (block != 0 && (block <= content || block + 4 > u)) {
        return Err(Error::Corrupt);
    }
    if count == 0 {
        let site = if spec.root == id {
            NodeSite::Root(id)
        } else {
            NodeSite::Child
        };
        if !count_ok(site, kind, 0)
            || (matches!(kind, NodeKind::TableBranch) && !matches!(spec.kind, TreeKind::Schema))
        {
            return Err(Error::Corrupt);
        }
    }
    let right = if matches!(kind, NodeKind::TableLeaf) {
        None
    } else {
        if h + 12 > u {
            return Err(Error::Corrupt);
        }
        Some(node_page_ref(g, id, load_u32_be(page, h + 8))?)
    };
    Ok(Node {
        kind,
        first: first as u32,
        count: count as u32,
        content: content as u32,
        right,
        free_bytes: 0,
    })
}

/// Out-of-line landing cell check for `tr_rowid_hit` when a leaf cell overflows or is malformed.
pub fn tr_leaf_cell_slow(
    bytes: &[u8],
    id: PageId,
    g: Geometry,
    n: Node,
    i: u32,
    target: i64,
) -> Result<Option<(Payload, LocalCell)>, Error> {
    let (cell, data) = tr_cell_fast(bytes, id, g, n, i)?;
    match cell.rowid {
        Some(r) => {
            if r != target {
                return Ok(None);
            }
        }
        None => return Ok(None),
    }
    let Some(payload) = data else {
        return Err(Error::Corrupt);
    };
    Ok(Some((payload, cell)))
}

#[inline]
pub fn tr_maybe_materialize(p: &mut Pager) -> Result<(), Error> {
    if let Some(lv) = p.edits.live
        && matches!(lv.extent, Extent::Virtual)
    {
        materialize_first(p)?;
    };
    Ok(())
}

/// Cold path when the editing epoch changes or `tmp.lc_entries` is uninitialized.
pub fn tr_lc_sync_slow(p: &Pager, tmp: &mut TreeWork) {
    if tmp.lc_gen == u32::MAX {
        tmp.lc_entries.clear();
        tmp.lc_fb.clear();
        tmp.lc_gen = 1;
    } else {
        tmp.lc_gen += 1;
    }
    tmp.rt_gen = 0;
    tmp.rt2_gen = 0;
    tmp.ir_gen = 0;
    tmp.lc_snap = p.snap.id;
    tmp.lc_lease = p.lease.id;
    tmp.lc_schema = p.schema_epoch;
    tmp.lc_levels = p.edits.levels.len() as u64;
    tmp.lc_mutation = p.mutation;
}

/// Ensure `tmp.lc_entries` is scoped to the current editing mutation epoch.
#[inline]
pub fn tr_lc_sync(p: &Pager, tmp: &mut TreeWork) {
    if tmp.lc_gen != 0
        && tmp.lc_mutation == p.mutation
        && tmp.lc_snap == p.snap.id
        && tmp.lc_lease == p.lease.id
        && tmp.lc_schema == p.schema_epoch
        && tmp.lc_levels == p.edits.levels.len() as u64
        && tmp.lc_entries.len() as u64 == LC_SLOTS
    {
        return;
    }
    tr_lc_sync_slow(p, tmp);
}

/// Cold path on a `LeafCache` miss: fetches `id` and records its slot/version stamps.
pub fn tr_lc_miss(p: &mut Pager, id: PageId, idx: u64, tmp: &mut TreeWork) -> Result<u32, Error> {
    let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
    if !p.fast_paths {
        return Ok(t.slot.raw);
    }
    if tmp.lc_entries.is_empty() {
        let blank = LeafCache {
            page: 0,
            gen_: 0,
            slot: 0,
            free_bytes: LC_NO_FREE,
            incarnation: 0,
            content: 0,
        };
        tmp.lc_entries.reserve(LC_SLOTS as usize);
        for _ in 0..LC_SLOTS {
            tmp.lc_entries.push(blank);
        }
    }
    tmp.lc_entries[idx as usize] = LeafCache {
        page: id.raw,
        gen_: tmp.lc_gen,
        slot: t.slot.raw,
        free_bytes: LC_NO_FREE,
        incarnation: t.incarnation.raw,
        content: t.content.raw,
    };
    Ok(t.slot.raw)
}

/// Fetch `id`'s validated frame slot through `tmp`'s editing-epoch cache without copying `Ticket`.
/// Sets `out_free` to the exact free-byte count when cached, or `LC_NO_FREE` otherwise.
#[inline]
pub fn tr_lc_slot(
    p: &mut Pager,
    id: PageId,
    tmp: &mut TreeWork,
    out_free: &mut u32,
) -> Result<u32, Error> {
    *out_free = LC_NO_FREE;
    let idx = (id.raw & LC_MASK) as u64;
    if p.fast_paths && tmp.lc_gen != 0 && tmp.lc_entries.len() as u64 == LC_SLOTS {
        let e = tmp.lc_entries[idx as usize];
        if e.gen_ == tmp.lc_gen && e.page == id.raw {
            let sraw = e.slot;
            if (sraw as u64) < p.pool.frames.len() as u64
                && let Some(f) = p.pool.frames[sraw as usize]
                && f.incarnation.raw == e.incarnation
                && f.content.raw == e.content
                && f.tag.page.raw == id.raw
            {
                count_request(p)?;
                if frame_needs_touch(f.heat, ReadHint::Seek) {
                    touch_frame_slow(&mut p.pool, FrameId { raw: sraw }, ReadHint::Seek);
                }
                *out_free = if e.free_bytes == LC_NO_FREE {
                    LC_NO_FREE
                } else {
                    e.free_bytes & LC_FREE_MASK
                };
                return Ok(sraw);
            }
        }
    }
    tr_lc_miss(p, id, idx, tmp)
}

/// Record the new ticket (and optional exact free-byte count) after a local edit of `leaf`.
#[inline]
pub fn tr_lc_update(
    tmp: &mut TreeWork,
    leaf: PageId,
    ticket: Ticket,
    free_valid: bool,
    free_bytes: u32,
    mutation: Epoch,
) {
    if tmp.lc_entries.len() as u64 == LC_SLOTS && tmp.lc_gen != 0 {
        let idx = (leaf.raw & LC_MASK) as u64;
        let fb = if free_valid {
            free_bytes & LC_FREE_MASK
        } else {
            LC_NO_FREE
        };
        tmp.lc_entries[idx as usize] = LeafCache {
            page: leaf.raw,
            gen_: tmp.lc_gen,
            slot: ticket.slot.raw,
            free_bytes: fb,
            incarnation: ticket.incarnation.raw,
            content: ticket.content.raw,
        };
        if leaf.raw == tmp.rt_root && tmp.rt_content != ticket.content.raw {
            tmp.rt_gen = 0;
        }
        if leaf.raw == tmp.rt2_root && tmp.rt2_content != ticket.content.raw {
            tmp.rt2_gen = 0;
        }
        if leaf.raw == tmp.ir_root && tmp.ir_content != ticket.content.raw {
            tmp.ir_gen = 0;
        }
        tmp.lc_mutation = mutation;
    }
}

/// Invalidate just `leaf`'s cache slot while advancing the epoch after a local edit.
#[inline]
pub fn tr_lc_drop(tmp: &mut TreeWork, leaf: PageId, mutation: Epoch) {
    if tmp.lc_entries.len() as u64 == LC_SLOTS && tmp.lc_gen != 0 {
        let idx = (leaf.raw & LC_MASK) as u64;
        if tmp.lc_entries[idx as usize].page == leaf.raw {
            tmp.lc_entries[idx as usize].gen_ = 0;
        }
        if leaf.raw == tmp.rt_root {
            tmp.rt_gen = 0;
        }
        if leaf.raw == tmp.rt2_root {
            tmp.rt2_gen = 0;
        }
        if leaf.raw == tmp.ir_root {
            tmp.ir_gen = 0;
        }
        tmp.lc_mutation = mutation;
    }
}

/// Return the read-only 16-lane freeblock-offset hint slice for `leaf` when its
/// `LeafCache` entry matches the current generation and carries `LC_HAS_FB`, else empty.
/// Caller must have just validated `leaf`'s frame `(incarnation, content)` via `tr_lc_slot`.
#[inline(always)]
pub fn tr_lc_fb_view(tmp: &TreeWork, leaf: PageId) -> &[u16] {
    let idx = (leaf.raw & LC_MASK) as u64;
    if tmp.lc_gen != 0
        && tmp.lc_entries.len() as u64 == LC_SLOTS
        && tmp.lc_fb.len() as u64 == LC_SLOTS * LC_FB_LANES
    {
        let e = tmp.lc_entries[idx as usize];
        if e.gen_ == tmp.lc_gen
            && e.page == leaf.raw
            && (e.free_bytes & LC_HAS_FB) != 0
            && e.free_bytes != LC_NO_FREE
        {
            let base = idx * LC_FB_LANES;
            return &(&tmp.lc_fb)[base as usize..(base + LC_FB_LANES) as usize];
        }
    }
    &(&tmp.lc_fb)[..0]
}

/// Copy pre-remove 16-lane hints from a cold full walk, advance them past `fp`
/// via `fb_hint16_after_remove`, and tag `lc_entries[idx].free_bytes` with `LC_HAS_FB`.
#[cold]
pub fn tr_lc_fb_seed(tmp: &mut TreeWork, leaf: PageId, seed: [u16; 16], usable: u64, fp: FreePlan) {
    if tmp.lc_entries.len() as u64 != LC_SLOTS || tmp.lc_gen == 0 {
        return;
    }
    let idx = (leaf.raw & LC_MASK) as u64;
    let e = tmp.lc_entries[idx as usize];
    if e.gen_ != tmp.lc_gen || e.page != leaf.raw || e.free_bytes == LC_NO_FREE {
        return;
    }
    if tmp.lc_fb.is_empty() {
        tmp.lc_fb = vec![0; (LC_SLOTS * LC_FB_LANES) as usize];
    }
    let base = idx * LC_FB_LANES;
    for b in 0u64..LC_FB_LANES {
        tmp.lc_fb[(base + b) as usize] = seed[b as usize];
    }
    let slice = &mut tmp.lc_fb[base as usize..(base + LC_FB_LANES) as usize];
    fb_hint16_after_remove(slice, usable, fp);
    tmp.lc_entries[idx as usize].free_bytes = e.free_bytes | LC_HAS_FB;
}

/// Update `leaf`'s already-valid 16-lane freeblock-offset hints in place after
/// `slab_remove` applied `fp` (only touching lanes in the affected offset range).
/// Caller must have observed `LC_HAS_FB` on `leaf` immediately before `tr_lc_update` cleared it.
#[inline]
pub fn tr_lc_fb_apply(
    tmp: &mut TreeWork,
    leaf: PageId,
    usable: u64,
    count: u64,
    fp: FreePlan,
    link: u32,
) {
    if count <= 1
        || tmp.lc_entries.len() as u64 != LC_SLOTS
        || tmp.lc_gen == 0
        || tmp.lc_fb.len() as u64 != LC_SLOTS.wrapping_mul(LC_FB_LANES)
    {
        return;
    }
    let idx = (leaf.raw & LC_MASK) as u64;
    let e = tmp.lc_entries[idx as usize];
    if e.gen_ != tmp.lc_gen || e.page != leaf.raw || e.free_bytes == LC_NO_FREE {
        return;
    }
    let base = idx.wrapping_mul(LC_FB_LANES);
    let slice = &mut tmp.lc_fb[base as usize..base.wrapping_add(LC_FB_LANES) as usize];
    if link != 0 {
        fb_hint16_record(slice, usable, link as u64);
    }
    fb_hint16_after_remove(slice, usable, fp);
    tmp.lc_entries[idx as usize].free_bytes = e.free_bytes | LC_HAS_FB;
}

/// Construct a `Ticket` from an already-validated live frame slot.
#[inline(always)]
pub fn tr_slot_ticket(pool: &BufferPool, slot: u32) -> Result<Ticket, Error> {
    let Some(f) = pool.frames[slot as usize] else {
        return Err(Error::Corrupt);
    };
    Ok(ticket_for(FrameId { raw: slot }, f))
}

/// Cold fill of `tmp`'s flat root-branch separator cache (only on proven `.Key` probes).
/// Leaves `rt_gen = 0` on any anomaly so the regular descent reports the exact error.
pub fn tr_rt_fill(
    p: &Pager,
    id: PageId,
    slot: u32,
    g: Geometry,
    n: Node,
    gen_: u32,
    tmp: &mut TreeWork,
) {
    if gen_ == 0 || n.count == 0 || n.count > RT_MAX_KEYS {
        return;
    }
    let Some(right) = n.right else {
        return;
    };
    let Some(f) = p.pool.frames[slot as usize] else {
        return;
    };
    if f.tag.page.raw != id.raw {
        return;
    }
    let (inc, content) = (f.incarnation.raw, f.content.raw);
    let page = slot_bytes(&p.pool, FrameId { raw: slot });
    let u = g.usable;
    if u > page.len() as u64 {
        return;
    }
    let bytes = &page[..u as usize];
    let (first, cstart, count) = (n.first as u64, n.content as u64, n.count as u64);
    if first + count * 2 > cstart || cstart > u {
        return;
    }
    tmp.rt_gen = 0;
    tmp.rt_keys.clear();
    tmp.rt_kids.clear();
    let mut prev = 0i64;
    for k in 0..count {
        let at = first + 2 * k;
        let off = ((bytes[at as usize] as u64) << 8) | bytes[(at + 1) as usize] as u64;
        if off < cstart || off + 4 > u {
            tmp.rt_keys.clear();
            tmp.rt_kids.clear();
            return;
        }
        let raw_child = load_u32_be(bytes, off);
        let Ok(pid) = node_page_ref(g, id, raw_child) else {
            tmp.rt_keys.clear();
            tmp.rt_kids.clear();
            return;
        };
        let child = pid.raw;
        let (raw_key, end) = page_varint(bytes, off + 4);
        if end == 0 {
            tmp.rt_keys.clear();
            tmp.rt_kids.clear();
            return;
        }
        let key = raw_key as i64;
        if k != 0 && key <= prev {
            tmp.rt_keys.clear();
            tmp.rt_kids.clear();
            return;
        }
        prev = key;
        tmp.rt_keys.push(key);
        tmp.rt_kids.push(child);
    }
    tmp.rt_root = id.raw;
    tmp.rt_slot = slot;
    tmp.rt_right = right.raw;
    tmp.rt_inc = inc;
    tmp.rt_content = content;
    tmp.rt_gen = gen_;
}

/// First slot in strictly increasing `keys` whose value is `>= target`, or `keys.len`.
#[inline]
pub fn tr_rt_search(keys: &[i64], target: i64) -> u32 {
    let n = keys.len() as u64;
    if n == 0 {
        return 0;
    }
    let low = keys[0];
    if target <= low {
        return 0;
    }
    let high = keys[n.wrapping_sub(1) as usize];
    if target > high {
        return n as u32;
    }
    let (mut lo, mut hi) = (1u64, n.wrapping_sub(1));
    if n >= 8 && high > low {
        let width = (high as u64).wrapping_sub(low as u64);
        if width > 0 && width <= 0xffff_ffff && n <= 0xffff_ffff {
            let delta = (target as u64).wrapping_sub(low as u64);
            let i =
                1u64.wrapping_add(delta.wrapping_sub(1).wrapping_mul(n.wrapping_sub(1)) / width);
            if i >= 1 && i < n {
                if keys[i as usize] < target {
                    lo = i.wrapping_add(1);
                } else if keys[i.wrapping_sub(1) as usize] < target {
                    return i as u32;
                } else {
                    hi = i.wrapping_sub(1);
                }
            }
        }
    }
    while lo < hi {
        let mid = lo.wrapping_add(hi.wrapping_sub(lo) >> 1);
        if keys[mid as usize] < target {
            lo = mid.wrapping_add(1);
        } else {
            hi = mid;
        }
    }
    lo as u32
}

pub const IR_MAX_BYTES: u64 = 16384;

#[inline]
pub fn tr_ir_prefix8(s: &[u8]) -> u64 {
    let n = s.len() as u64;
    if n >= 8 {
        return load_u64_be(s, 0);
    }
    let mut v = 0u64;
    let mut i = 0u64;
    while i < n {
        v |= (s[i as usize] as u64).wrapping_shl(56u64.wrapping_sub(i << 3u64) as u32);
        i = i.wrapping_add(1);
    }
    v
}

#[cold]
pub fn tr_ir_fill_leaf1(
    p: &Pager,
    id: PageId,
    slot: u32,
    g: Geometry,
    n: Node,
    max_local: u64,
    lock_pg: u32,
    flags: u8,
    gen_: u32,
    is_text: bool,
    tmp: &mut TreeWork,
) {
    if gen_ == 0 || n.count == 0 || n.count > RT_MAX_KEYS || (flags != 0 && flags != 2) {
        return;
    }
    let Some(right) = n.right else {
        return;
    };
    let Some(f) = p.pool.frames[slot as usize] else {
        return;
    };
    if f.tag.page.raw != id.raw {
        return;
    }
    let (inc, content) = (f.incarnation.raw, f.content.raw);
    let page = slot_bytes(&p.pool, FrameId { raw: slot });
    let u = g.usable;
    if u > page.len() as u64 {
        return;
    }
    let bytes = &page[..u as usize];
    let (first, cstart, count) = (n.first as u64, n.content as u64, n.count as u64);
    if first + count * 2 > cstart || cstart > u {
        return;
    }
    tmp.ir_gen = 0;
    tmp.ir_keys.clear();
    tmp.ir_kids.clear();
    if is_text {
        tmp.ir_offs.clear();
        tmp.ir_bytes.clear();
        tmp.ir_offs.push(0);
    }
    let desc = flags == 2;
    let mut prev = 0i64;
    let (mut prev_off, mut prev_len) = (0u64, 0u64);
    let ok = 'find_1: {
        for k in 0..count {
            let off = load_u16_be(bytes, first + 2 * k) as u64;
            if off < cstart || off + 5 > u {
                break 'find_1 false;
            }
            let ch = load_u32_be(bytes, off);
            if ch <= 1 || ch == id.raw || ch == lock_pg || ch as u64 > MAX_DB_PAGES {
                break 'find_1 false;
            }
            let (total, body) = if bytes[(off + 4) as usize] < 0x80 {
                (bytes[(off + 4) as usize] as u64, off + 5)
            } else {
                page_varint(bytes, off + 4)
            };
            if body == 0 || body > u || total < 2 || total > max_local || total > u - body {
                break 'find_1 false;
            }
            let hb = bytes[body as usize];
            if hb < 2 || hb >= 0x80 || hb as u64 > total {
                break 'find_1 false;
            }
            let hlen = hb as u64;
            let s0 = bytes[(body + 1) as usize] as u64;
            if !is_text {
                if s0 == 0 || s0 > 9 || s0 == 7 {
                    break 'find_1 false;
                }
                let w0 = serial_width_1b(s0 as u8);
                if w0 > total - hlen || !kp_tail_fast(bytes, body, hlen, hlen + w0, total) {
                    break 'find_1 false;
                }
                let key = page_int_inline(bytes, body + hlen, s0 as u8, w0);
                if k != 0 && ((desc && key >= prev) || (!desc && key <= prev)) {
                    break 'find_1 false;
                }
                prev = key;
                tmp.ir_keys.push(key);
            } else {
                if s0 < 13 || s0 >= 0x80 || (s0 & 1) == 0 {
                    break 'find_1 false;
                }
                let w0 = (s0 - 13) >> 1;
                if w0 > total - hlen || !kp_tail_fast(bytes, body, hlen, hlen + w0, total) {
                    break 'find_1 false;
                }
                let cur = &bytes[(body + hlen) as usize..(body + hlen + w0) as usize];
                if k != 0 {
                    let ord = cmp_bytes(
                        cur,
                        &bytes[prev_off as usize..(prev_off + prev_len) as usize],
                    );
                    if if desc {
                        !matches!(ord, Ordering::Less)
                    } else {
                        !matches!(ord, Ordering::Greater)
                    } {
                        break 'find_1 false;
                    }
                }
                if w0 > IR_MAX_BYTES - tmp.ir_bytes.len() as u64 {
                    break 'find_1 false;
                }
                tmp.ir_keys.push(tr_ir_prefix8(cur) as i64);
                if w0 != 0 {
                    let dst = tmp.ir_bytes.len() as u64;
                    tmp.ir_bytes.resize((dst + w0) as usize, 0);
                    copy_bytes(&mut tmp.ir_bytes, dst, cur, 0, w0);
                }
                tmp.ir_offs.push(tmp.ir_bytes.len() as u64 as u32);
                prev_off = body + hlen;
                prev_len = w0;
            }
            tmp.ir_kids.push(ch);
        }
        true
    };
    if !ok {
        tmp.ir_keys.clear();
        tmp.ir_kids.clear();
        return;
    }
    tmp.ir_root = id.raw;
    tmp.ir_slot = slot;
    tmp.ir_right = right.raw;
    tmp.ir_inc = inc;
    tmp.ir_content = content;
    tmp.ir_flags = flags;
    tmp.ir_kind = if is_text { 2 } else { 1 };
    tmp.ir_gen = gen_;
}

#[cold]
pub fn tr_ir_fill_int1(
    p: &Pager,
    id: PageId,
    slot: u32,
    g: Geometry,
    n: Node,
    max_local: u64,
    lock_pg: u32,
    flags: u8,
    gen_: u32,
    tmp: &mut TreeWork,
) {
    tr_ir_fill_leaf1(
        p, id, slot, g, n, max_local, lock_pg, flags, gen_, false, tmp,
    );
}

#[cold]
pub fn tr_ir_fill_text1(
    p: &Pager,
    id: PageId,
    slot: u32,
    g: Geometry,
    n: Node,
    max_local: u64,
    lock_pg: u32,
    flags: u8,
    gen_: u32,
    tmp: &mut TreeWork,
) {
    tr_ir_fill_leaf1(
        p, id, slot, g, n, max_local, lock_pg, flags, gen_, true, tmp,
    );
}

/// Resolve the refreshed ticket for `(slot, tag, inc)` immediately after `patch_page`.
#[inline]
pub fn tr_ticket_after_patch(p: &Pager, slot: FrameId, tag: Tag, inc: Epoch) -> Option<Ticket> {
    if slot.raw as u64 >= p.pool.frames.len() as u64 {
        return None;
    }
    let Some(f) = p.pool.frames[slot.raw as usize] else {
        return None;
    };
    if f.incarnation.raw == inc.raw && tr_tag_eq(f.tag, tag) {
        Some(ticket_for(slot, f))
    } else {
        None
    }
}

/// Cold fetch path for `tr_rowid_hit` when the hoisted editing memo misses.
pub fn tr_hit_fetch_miss(
    p: &mut Pager,
    id: PageId,
    memo_gen: &mut u64,
    memo_mask: &mut u64,
    memo_ext: &mut u64,
) -> Result<u32, Error> {
    let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
    let n = p.memo.pages.len() as u64;
    if p.fast_paths
        && matches!(p.phase, Phase::Editing)
        && p.edits.heads.count != 0
        && p.memo.edit_gen != 0
        && n != 0
        && p.memo.edit_snap.raw == p.snap.id.raw
    {
        if let Some(live) = p.edits.live {
            *memo_gen = p.memo.edit_gen;
            *memo_mask = n - 1;
            *memo_ext = extent_pages(live);
        } else {
            *memo_gen = 0;
        }
    } else {
        *memo_gen = 0;
    }
    Ok(t.slot.raw)
}

/// Validate pool geometry, table tree kind and root page id before rowid descent.
#[inline]
pub fn tr_table_geometry(p: &Pager, spec: &TreeSpec) -> Result<Geometry, Error> {
    let ps = p.pool.geometry.size;
    let u = p.pool.geometry.usable;
    if ps < MIN_PAGE_SIZE
        || ps > MAX_PAGE_SIZE
        || (ps & (ps - 1)) != 0
        || u < MIN_USABLE_SIZE
        || u > ps
        || ps - u > 255
        || !node_table_tree(spec.kind)
    {
        return Err(Error::Corrupt);
    }
    let g = Geometry {
        size: ps,
        usable: u,
    };
    let _ = page_id(g, spec.root.raw as u64, MAX_DB_PAGES)?;
    Ok(g)
}

#[inline]
pub fn tr_cell_off(bytes: &[u8], n: Node, i: u32, u: u64) -> Result<u64, Error> {
    let off = load_u16_be(bytes, n.first as u64 + 2 * i as u64) as u64;
    if off < n.content as u64 || off >= u {
        return Err(Error::Corrupt);
    }
    Ok(off)
}

#[inline]
pub fn tr_branch_child(
    bytes: &[u8],
    id: PageId,
    g: Geometry,
    off: u64,
    probe: Probe,
) -> Result<PageId, Error> {
    if off + 4 > g.usable {
        return Err(Error::Corrupt);
    }
    if matches!(probe, Probe::Cell) {
        let (_, next) = page_varint(bytes, off + 4);
        if next == 0 {
            return Err(Error::Corrupt);
        }
    }
    node_page_ref(g, id, load_u32_be(bytes, off))
}

#[inline]
pub fn tr_land_leaf(
    bytes: &[u8],
    id: PageId,
    g: Geometry,
    n: Node,
    i: u32,
    off: u64,
    max_local: u64,
    target: i64,
) -> Result<Option<(Payload, LocalCell)>, Error> {
    let (total, p1) = page_varint(bytes, off);
    if p1 != 0 && total != 0 && total <= max_local {
        let (key, body) = page_varint(bytes, p1);
        if body != 0 {
            let stop = body + total;
            let end = if off + 4 > stop { off + 4 } else { stop };
            if end <= g.usable {
                let rowid = key as i64;
                if rowid != target {
                    return Ok(None);
                }
                let payload = Payload {
                    page: id,
                    off: body as u32,
                    total,
                    local: total as u32,
                    first: None,
                };
                let cell = LocalCell {
                    begin: off as u32,
                    end: end as u32,
                    left: None,
                    rowid: Some(rowid),
                };
                return Ok(Some((payload, cell)));
            }
        }
    }
    tr_leaf_cell_slow(bytes, id, g, n, i, target)
}

/// Snapshot the hoisted editing-memo lookup parameters when active.
#[inline]
pub fn tr_memo_params(p: &Pager) -> (u64, u64, u64) {
    if p.fast_paths
        && matches!(p.phase, Phase::Editing)
        && p.edits.heads.count != 0
        && p.memo.edit_gen != 0
        && p.memo.edit_snap.raw == p.snap.id.raw
    {
        let n = p.memo.pages.len() as u64;
        if n != 0
            && let Some(live) = p.edits.live
        {
            return (p.memo.edit_gen, n - 1, extent_pages(live));
        }
    }
    (0, 0, 0)
}

/// Resolve `id`'s frame slot via the hoisted editing memo, falling back to `fetch`.
#[inline]
pub fn tr_memo_slot(
    p: &mut Pager,
    id: PageId,
    memo_gen: &mut u64,
    memo_mask: &mut u64,
    memo_ext: &mut u64,
) -> Result<u32, Error> {
    let pr = id.raw;
    if *memo_gen != 0 && pr != 0 && (pr as u64) <= *memo_ext {
        let m = p.memo.pages[(pr as u64 & *memo_mask) as usize];
        if m.gen_ == *memo_gen && m.page == pr {
            let ms = m.slot;
            if (ms as u64) < p.pool.frames.len() as u64
                && let Some(f) = p.pool.frames[ms as usize]
                && f.incarnation.raw == m.incarnation.raw
                && f.tag.page.raw == pr
            {
                count_request(p)?;
                if frame_needs_touch(f.heat, ReadHint::Seek) {
                    touch_frame_slow(&mut p.pool, FrameId { raw: ms }, ReadHint::Seek);
                }
                return Ok(ms);
            }
        }
    }
    tr_hit_fetch_miss(p, id, memo_gen, memo_mask, memo_ext)
}

/// Largest rowid in a table tree without allocating a cursor or overwriting `TreeWork.path`.
/// Returns `.None` when the root leaf is empty.
pub fn tr_max_rowid(p: &mut Pager, spec: &TreeSpec) -> Result<Option<i64>, Error> {
    let g = tr_table_geometry(p, spec)?;
    let u = g.usable;
    let probe = tr_probe(p);
    let mut id = spec.root;
    let mut depth = 0u64;
    let (mut memo_gen, mut memo_mask, mut memo_ext) = tr_memo_params(p);
    loop {
        if depth >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        depth += 1;
        let slot = tr_memo_slot(p, id, &mut memo_gen, &mut memo_mask, &mut memo_ext)?;
        let page = slot_bytes(&p.pool, FrameId { raw: slot });
        let n = tr_table_head(page, id, g, spec)?;
        if matches!(n.kind, NodeKind::TableBranch) {
            let Some(right) = n.right else {
                return Err(Error::Corrupt);
            };
            id = right;
            continue;
        }
        if n.count == 0 {
            if depth != 1 {
                return Err(Error::Corrupt);
            }
            return Ok(None);
        }
        let bytes = &page[..u as usize];
        let last = n.count - 1;
        if matches!(probe, Probe::Key) {
            let mut ok = true;
            let k = tr_leaf_key(bytes, n.first as u64, n.content as u64, last, &mut ok);
            if ok {
                return Ok(Some(k));
            }
            return Err(Error::Corrupt);
        }
        let (cell, _) = tr_cell_fast(bytes, id, g, n, last)?;
        let Some(r) = cell.rowid else {
            return Err(Error::Corrupt);
        };
        return Ok(Some(r));
    }
}

/// Whether `spec.order[0..terms]` addresses sequential physical record fields `0..terms`.
#[inline]
pub fn tr_order_is_prefix(spec: &TreeSpec, terms: u32) -> bool {
    let n = terms as u64;
    if n == 0 || n > spec.order.len() as u64 || n > spec.slots.len() as u64 {
        return false;
    }
    for i in 0..n {
        if spec.order[i as usize].field as u64 != i {
            return false;
        }
    }
    true
}

/// tr_rowid_path that also returns the landing cell, leaf header and ticket,
/// live until the pager next changes.
#[inline]
pub fn tr_rowid_hit(
    p: &mut Pager,
    spec: &TreeSpec,
    target: i64,
    path: &mut Vec<Step>,
) -> Result<(Option<(Payload, LocalCell)>, Node, Ticket), Error> {
    if !path.is_empty() {
        path.clear();
    }
    let mut id = spec.root;
    let g = tr_table_geometry(p, spec)?;
    let u = g.usable;
    let max_local = u - 35;
    let probe = tr_probe(p);
    let (mut memo_gen, mut memo_mask, mut memo_ext) = tr_memo_params(p);
    loop {
        if path.len() as u64 >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        let slot = tr_memo_slot(p, id, &mut memo_gen, &mut memo_mask, &mut memo_ext)?;
        let page = slot_bytes(&p.pool, FrameId { raw: slot });
        let n = tr_table_head(page, id, g, spec)?;
        let i = tr_rowid_slot(page, id, g, n, target, false, probe)?;
        path.push(Step { page: id, child: i });
        if i == n.count {
            let Some(right) = n.right else {
                return Ok((None, n, tr_slot_ticket(&p.pool, slot)?));
            };
            id = right;
            continue;
        }
        let bytes = &page[..u as usize];
        let off = tr_cell_off(bytes, n, i, u)?;
        if matches!(n.kind, NodeKind::TableBranch) {
            id = tr_branch_child(bytes, id, g, off, probe)?;
            continue;
        }
        let landed = tr_land_leaf(bytes, id, g, n, i, off, max_local, target)?;
        return Ok((landed, n, tr_slot_ticket(&p.pool, slot)?));
    }
}

/// Advance one cached root-branch step when `tmp` holds a live separator cache.
/// Pushes the taken branch onto `tmp.path` and returns the child page, or `id`
/// unchanged on any cache miss.
#[inline]
pub fn tr_rt_step(
    p: &mut Pager,
    id: PageId,
    target: i64,
    probe: Probe,
    tmp: &mut TreeWork,
) -> Result<PageId, Error> {
    if p.fast_paths
        && matches!(probe, Probe::Key)
        && tmp.rt_gen != 0
        && tmp.rt_gen == tmp.lc_gen
        && tmp.rt_root == id.raw
    {
        let rs = tmp.rt_slot;
        if (rs as u64) < p.pool.frames.len() as u64
            && let Some(rf) = p.pool.frames[rs as usize]
            && rf.incarnation.raw == tmp.rt_inc
            && rf.content.raw == tmp.rt_content
            && rf.tag.page.raw == id.raw
        {
            count_request(p)?;
            if frame_needs_touch(rf.heat, ReadHint::Seek) {
                touch_frame_slow(&mut p.pool, FrameId { raw: rs }, ReadHint::Seek);
            }
            let ci = tr_rt_search(&tmp.rt_keys, target);
            tmp.path.push(Step {
                page: id,
                child: ci,
            });
            let next_raw = if ci as u64 == tmp.rt_keys.len() as u64 {
                tmp.rt_right
            } else {
                tmp.rt_kids[ci as usize]
            };
            return Ok(PageId { raw: next_raw });
        }
    }
    Ok(id)
}

/// Fill `tmp`'s root-branch cache when a root-level table branch is small enough.
#[inline]
pub fn tr_rt_maybe_fill(
    p: &Pager,
    id: PageId,
    slot: u32,
    g: Geometry,
    n: Node,
    depth: u32,
    probe: Probe,
    tmp: &mut TreeWork,
) {
    if p.fast_paths
        && depth == 0
        && matches!(probe, Probe::Key)
        && matches!(n.kind, NodeKind::TableBranch)
        && n.count <= RT_MAX_KEYS
    {
        {
            let gen_ = tmp.lc_gen;
            tr_rt_fill(p, id, slot, g, n, gen_, tmp)
        };
    }
}

/// Cached rowid lookup into `out` for fast_update / fast_delete, returning the landing ticket.
/// Caller must hold an open `.Editing` transaction.
pub fn tr_rowid_lookup(
    p: &mut Pager,
    spec: &TreeSpec,
    target: i64,
    tmp: &mut TreeWork,
    out: &mut RowidHit,
) -> Result<Option<Ticket>, Error> {
    if !tmp.path.is_empty() {
        tmp.path.clear();
    }
    let g = tr_table_geometry(p, spec)?;
    let u = g.usable;
    if p.fast_paths {
        tr_lc_sync(p, tmp);
    }
    let max_local = u - 35;
    let probe = tr_probe(p);
    let mut id = tr_rt_step(p, spec.root, target, probe, tmp)?;
    let mut free_bytes = LC_NO_FREE;
    loop {
        if tmp.path.len() as u64 >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        let slot = tr_lc_slot(p, id, tmp, &mut free_bytes)?;
        let page = slot_bytes(&p.pool, FrameId { raw: slot });
        let n = tr_table_head(page, id, g, spec)?;
        let i = tr_rowid_slot(page, id, g, n, target, false, probe)?;
        let depth = tmp.path.len() as u64 as u32;
        tmp.path.push(Step { page: id, child: i });
        if i == n.count {
            let Some(right) = n.right else {
                return Ok(None);
            };
            tr_rt_maybe_fill(p, id, slot, g, n, depth, probe, tmp);
            id = right;
            continue;
        }
        let bytes = &page[..u as usize];
        let off = tr_cell_off(bytes, n, i, u)?;
        if matches!(n.kind, NodeKind::TableBranch) {
            let cid = tr_branch_child(bytes, id, g, off, probe)?;
            tr_rt_maybe_fill(p, id, slot, g, n, depth, probe, tmp);
            id = cid;
            continue;
        }
        let Some((payload, cell)) = tr_land_leaf(bytes, id, g, n, i, off, max_local, target)?
        else {
            return Ok(None);
        };
        let hf = free_bytes != LC_NO_FREE;
        out.has_overflow = payload.first.is_some();
        out.has_free = hf;
        out.free_bytes = if hf { free_bytes } else { 0 };
        out.off = payload.off;
        out.total = payload.total;
        out.begin = cell.begin;
        out.end = cell.end;
        out.leaf = id;
        out.slot = i;
        out.depth = depth;
        out.node = n;
        return Ok(Some(tr_slot_ticket(&p.pool, slot)?));
    }
}

/// Cached `tr_rowid_hit` reusing `tmp`'s editing-epoch leaf and root-branch caches.
/// Caller must hold an open `.Editing` transaction and call `tr_lc_update`/`tr_lc_drop`
/// after any local edit that preserves other cached pages.
pub fn tr_rowid_hit_cached(
    p: &mut Pager,
    spec: &TreeSpec,
    target: i64,
    tmp: &mut TreeWork,
) -> Result<(Option<(Payload, LocalCell)>, Node, Ticket), Error> {
    if !tmp.path.is_empty() {
        tmp.path.clear();
    }
    let g = tr_table_geometry(p, spec)?;
    let u = g.usable;
    let max_local = u - 35;
    let probe = tr_probe(p);
    let mut id = if p.fast_paths {
        tr_lc_sync(p, tmp);
        tr_rt_step(p, spec.root, target, probe, tmp)?
    } else {
        spec.root
    };
    let mut free_bytes = LC_NO_FREE;
    loop {
        if tmp.path.len() as u64 >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        let slot = tr_lc_slot(p, id, tmp, &mut free_bytes)?;
        let page = slot_bytes(&p.pool, FrameId { raw: slot });
        let n = tr_table_head(page, id, g, spec)?;
        let i = tr_rowid_slot(page, id, g, n, target, false, probe)?;
        let depth = tmp.path.len() as u64 as u32;
        tmp.path.push(Step { page: id, child: i });
        if i == n.count {
            let Some(right) = n.right else {
                return Ok((None, n, tr_slot_ticket(&p.pool, slot)?));
            };
            tr_rt_maybe_fill(p, id, slot, g, n, depth, probe, tmp);
            id = right;
            continue;
        }
        let bytes = &page[..u as usize];
        let off = tr_cell_off(bytes, n, i, u)?;
        if matches!(n.kind, NodeKind::TableBranch) {
            let cid = tr_branch_child(bytes, id, g, off, probe)?;
            tr_rt_maybe_fill(p, id, slot, g, n, depth, probe, tmp);
            id = cid;
            continue;
        }
        let landed = tr_land_leaf(bytes, id, g, n, i, off, max_local, target)?;
        return Ok((landed, n, tr_slot_ticket(&p.pool, slot)?));
    }
}

/// Descend for a full physical record key, returning whether the landing slot
/// matched plus the landing node header and validated ticket (live until the
/// pager next mutates). An index-format hit may stop at a branch.
pub fn tr_find_record(
    p: &mut Pager,
    spec: &TreeSpec,
    right: &[u8],
    terms: u32,
    tmp: &mut TreeWork,
) -> Result<(bool, Node, Ticket), Error> {
    let probe = key_probe_new(spec, right, terms);
    let g = p.pool.geometry;
    let u = g.usable;
    let geom_ok = valid_geometry(g);
    let max_local = if geom_ok { (u - 12) * 64 / 255 - 23 } else { 0 };
    let lock_pg = if geom_ok { lock_page(g) as u32 } else { 0 };
    tmp.path.clear();
    let mut id = spec.root;
    loop {
        if tmp.path.len() as u64 >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        let mut t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
        let mut lo = 0u32;
        let mut hi: u32;
        let mut eq_slot = NO_FRAME;
        let mut done = false;
        let mut next_id = PageId { raw: 0 };
        let n = {
            let page = page_view(p, t)?;
            let nd = tr_index_head(page, id, g, spec)?;
            hi = nd.count;
            if geom_ok
                && probe.valid
                && id.raw != 0
                && (id.raw as u64) <= MAX_DB_PAGES
                && id.raw != lock_pg
            {
                let bytes = &page[..u as usize];
                let sk = if matches!(nd.kind, NodeKind::IndexBranch) {
                    SlotKind::Branch
                } else {
                    SlotKind::Leaf
                };
                done = tr_record_slot(
                    bytes,
                    id.raw,
                    lock_pg,
                    nd.first as u64,
                    nd.content as u64,
                    nd.count,
                    sk,
                    max_local,
                    &probe,
                    right,
                    false,
                    &mut lo,
                    &mut hi,
                    &mut eq_slot,
                );
                if done && matches!(nd.kind, NodeKind::IndexBranch) && eq_slot != lo {
                    next_id = tr_index_child_fast(bytes, id, g, nd, lo, max_local, lock_pg)?;
                }
            }
            nd
        };
        if done {
            let hit = eq_slot == lo;
            tmp.path.push(Step {
                page: id,
                child: lo,
            });
            if tr_leaf(n.kind) || hit {
                return Ok((hit, n, t));
            }
            id = next_id;
            continue;
        }
        let (i, hit) = tr_search_record_slow(
            p,
            spec,
            VisibilityAt::Current,
            id,
            &mut t,
            n,
            &probe,
            right,
            terms,
            false,
            &mut lo,
            &mut hi,
            &mut eq_slot,
            &mut tmp.decode,
        )?;
        tmp.path.push(Step { page: id, child: i });
        if tr_leaf(n.kind) || hit {
            return Ok((hit, n, t));
        }
        id = tr_child_view(p, t, id, n, i)?;
    }
}

/// Descend for a full physical key. tmp.path holds the route; the last step's
/// child is the hit or insertion slot. An index-format hit may stop at a branch.
pub fn tr_find(
    p: &mut Pager,
    spec: &TreeSpec,
    key: Key<'_>,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    match key {
        Key::Rowid(target) => Ok(tr_rowid_path(p, spec, target, &mut tmp.path)?.is_some()),
        Key::Record(right, terms) => Ok(tr_find_record(p, spec, right, terms, tmp)?.0),
    }
}
