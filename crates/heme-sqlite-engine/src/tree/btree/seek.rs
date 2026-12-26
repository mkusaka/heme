use crate::*;

#[cold]
pub fn verify_seek_page_slow(
    page: &[u8],
    id: PageId,
    g: Geometry,
    tmp: &mut LayoutScratch,
) -> Result<SeekLayout, Error> {
    Ok(verify_seek_page_slow_local(page, id, g, tmp)?.0)
}

#[cold]
pub fn verify_seek_page_slow_local(
    page: &[u8],
    id: PageId,
    g: Geometry,
    tmp: &mut LayoutScratch,
) -> Result<(SeekLayout, bool), Error> {
    // Root status only affects empty pages. Check that again on every descent.
    let spec = TreeSpec {
        id: TreeId { raw: 0 },
        root: id,
        kind: TreeKind::Schema,
        slots: Vec::new(),
        order: Vec::new(),
        unique: UniquePrefix::None,
        partial: None,
    };
    let mut pass = begin_layout(page, id, g, &spec, tmp)?;
    let bytes = &page[..g.usable as usize];
    let mut low = 0i64;
    let mut high = 0i64;
    let mut local = LocalLeaf {
        rowid: 0,
        body: 0,
        total: 0,
    };
    // A read checks every owned extent. Exact accounting of unused space
    // is a writer admission invariant; a branch may have unclaimed slack.
    let is_branch = matches!(pass.node.kind, NodeKind::TableBranch);
    let mut all_local = !is_branch;
    let lock_pg = lock_page(g) as u32;
    let u = g.usable;
    while pass.next < pass.node.count as u64 {
        let key = if is_branch {
            let off = load_u16_be(bytes, pass.node.first as u64 + 2 * pass.next) as u64;
            if off < pass.node.content as u64 || off + 5 > u {
                return Err(Error::Corrupt);
            }
            let ch = load_u32_be(bytes, off);
            if ch <= 1 || ch == id.raw || ch == lock_pg || ch as u64 > MAX_DB_PAGES {
                return Err(Error::Corrupt);
            }
            let (rk, end) = page_varint(bytes, off + 4);
            if end == 0 || end > u || end - off > pass.remaining {
                return Err(Error::Corrupt);
            }
            layout_claim(tmp, &mut pass, off, end, u)?;
            pass.next += 1;
            pass.remaining -= end - off;
            rk as i64
        } else if layout_local(bytes, tmp, &mut pass, &mut local)? {
            local.rowid
        } else {
            all_local = false;
            let Some((cell, _)) = layout_next(bytes, id, g, tmp, &mut pass)? else {
                return Err(Error::Corrupt);
            };
            let Some(k) = cell.rowid else {
                return Err(Error::Corrupt);
            };
            k
        };
        if pass.next == 1 {
            low = key;
        } else if key <= high {
            return Err(Error::Corrupt);
        }
        high = key;
    }
    let n = pass.node;
    if matches!(n.kind, NodeKind::TableLeaf) && pass.remaining != 0 {
        return Err(Error::Corrupt);
    }
    let header = PageLayout {
        kind: bytes[page_header_off(id.raw) as usize],
        first: n.first as u64,
        count: n.count as u64,
        content: n.content as u64,
    };
    Ok((SeekLayout { header, low, high }, all_local))
}

pub fn verify_seek_page(
    page: &[u8],
    id: PageId,
    g: Geometry,
    tmp: &mut LayoutScratch,
) -> Result<SeekLayout, Error> {
    Ok(verify_seek_page_local(page, id, g, tmp)?.0)
}

pub fn verify_seek_page_local(
    page: &[u8],
    id: PageId,
    g: Geometry,
    tmp: &mut LayoutScratch,
) -> Result<(SeekLayout, bool), Error> {
    if let Some(fast) = verify_seek_table_fast(page, id, g) {
        // `verify_seek_leaf_fast` only accepts wholly local cells (`1 <= total <= u - 35`).
        return Ok((fast, fast.header.kind == PAGE_LEAF_TABLE));
    }
    verify_seek_page_slow_local(page, id, g, tmp)
}

#[inline(always)]
pub fn proven_cell_key(
    page: &[u8],
    kind: u8,
    first: u64,
    content: u64,
    slot: u64,
) -> Result<i64, Error> {
    let ptr = first.wrapping_add(slot << 1);
    let plen = page.len() as u64;
    let off = if plen >= 2 && ptr <= plen - 2 {
        load_u16_be(page, ptr) as u64
    } else {
        return Err(Error::Corrupt);
    };
    if off < content || off >= plen {
        return Err(Error::Corrupt);
    }
    if kind == PAGE_LEAF_TABLE {
        let (_, key_at) = page_varint(page, off);
        if key_at == 0 {
            return Err(Error::Corrupt);
        }
        let (key, body) = page_varint(page, key_at);
        if body == 0 {
            return Err(Error::Corrupt);
        }
        Ok(key as i64)
    } else {
        if plen - off < 4 {
            return Err(Error::Corrupt);
        }
        let (key, end) = page_varint(page, off.wrapping_add(4));
        if end == 0 {
            return Err(Error::Corrupt);
        }
        Ok(key as i64)
    }
}

/// Reconstruct `SeekLayout` from a page certified in the active proven bitmap:
/// parses only the header and the first and last cell rowids.
pub fn read_proven_seek_layout(page: &[u8], id: PageId, g: Geometry) -> Result<SeekLayout, Error> {
    let _ = page_id(g, id.raw as u64, MAX_DB_PAGES)?;
    let u = g.usable;
    if u > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    let bytes = &page[..u as usize];
    let hdr = page_header_off(id.raw);
    if !span_ok(bytes, hdr, 8) {
        return Err(Error::Corrupt);
    }
    let kind = bytes[hdr as usize];
    if kind != PAGE_LEAF_TABLE && kind != PAGE_INTERIOR_TABLE {
        return Err(Error::Corrupt);
    }
    let hdr_len = if kind == PAGE_INTERIOR_TABLE {
        12u64
    } else {
        8
    };
    if !span_ok(bytes, hdr, hdr_len) {
        return Err(Error::Corrupt);
    }
    let first = hdr + hdr_len;
    let count = load_u16_be(bytes, hdr + 3) as u64;
    let start = load_u16_be(bytes, hdr + 5) as u64;
    let content = if start == 0 {
        if u != MAX_PAGE_SIZE {
            return Err(Error::Corrupt);
        }
        MAX_PAGE_SIZE
    } else {
        start
    };
    if content > u || first > content || count * 2 > content - first || count * 4 > u - content {
        return Err(Error::Corrupt);
    }
    if count == 0 {
        if kind == PAGE_INTERIOR_TABLE && id.raw != 1 {
            return Err(Error::Corrupt);
        }
        return Ok(SeekLayout {
            header: PageLayout {
                kind,
                first,
                count,
                content,
            },
            low: 0,
            high: 0,
        });
    }
    let low = proven_cell_key(bytes, kind, first, content, 0)?;
    let high = if count == 1 {
        low
    } else {
        proven_cell_key(bytes, kind, first, content, count - 1)?
    };
    if count > 1 && high <= low {
        return Err(Error::Corrupt);
    }
    Ok(SeekLayout {
        header: PageLayout {
            kind,
            first,
            count,
            content,
        },
        low,
        high,
    })
}

pub fn verify_and_remember_seek(
    pool: &mut BufferPool,
    t: Ticket,
) -> Result<(SeekLayout, bool), Error> {
    let page = &pool.slabs[t.slot.raw as usize][..pool.geometry.usable as usize];
    let (fresh, all_local) = {
        let g = pool.geometry;
        verify_seek_page_local(page, t.tag.page, g, &mut pool.scratch)
    }?;
    remember_layout(pool, t.tag, fresh);
    Ok((fresh, all_local))
}

// A committed tag names immutable bytes, so its first full proof also
// serves every later reload of that tag. A private frame proves itself.
#[cold]
pub fn cache_seek_layout(pool: &mut BufferPool, t: Ticket) -> Result<SeekLayout, Error> {
    require_current(pool, t)?;
    let Some(frame) = pool.frames[t.slot.raw as usize] else {
        return Err(Error::Corrupt);
    };
    let (layout, all_local) = if proven_page(pool, t.tag) {
        let page = &pool.slabs[t.slot.raw as usize][..pool.geometry.usable as usize];
        (
            read_proven_seek_layout(page, t.tag.page, pool.geometry)?,
            false,
        )
    } else {
        match proven_layout(pool, t.tag) {
            Some(known) => (known, false),
            None => verify_and_remember_seek(pool, t)?,
        }
    };
    let mut f = frame;
    f.layout = LayoutProof::Table(t.content, layout);
    f.layout_local = all_local;
    pool.frames[t.slot.raw as usize] = Some(f);
    Ok(layout)
}

/// Cached table seek layout for `t` when already verified for its current
/// contents; returns `.None` without running `verify_seek_page`.
#[inline(always)]
pub fn cached_seek_layout(pool: &BufferPool, t: Ticket) -> Option<SeekLayout> {
    if t.slot.raw as u64 >= pool.frames.len() as u64 {
        return None;
    }
    let Some(f) = pool.frames[t.slot.raw as usize] else {
        return None;
    };
    if f.tag != t.tag || f.incarnation != t.incarnation {
        return None;
    }
    if let LayoutProof::Table(epoch, layout) = f.layout
        && epoch == t.content
    {
        return Some(layout);
    }
    None
}

#[inline(always)]
pub fn seek_layout(pool: &mut BufferPool, t: Ticket) -> Result<SeekLayout, Error> {
    if let Some(layout) = cached_seek_layout(pool, t) {
        return Ok(layout);
    }
    cache_seek_layout(pool, t)
}

/// Fast scalar check for a dense leaf (caller guarantees `count > 0` and
/// `low <= target <= high`) with 1-byte payload length and 1..3-byte rowid
/// varint. Returns `(body << 32) | len` (nonzero since `len != 0`), or `0` to
/// delegate to `leaf_hit`.
#[inline(always)]
pub fn leaf_dense_span(
    page: &[u8],
    first: u64,
    count: u64,
    content: u64,
    low: i64,
    high: i64,
    target: i64,
) -> u64 {
    let u = page.len() as u64;
    if (high as u64).wrapping_sub(low as u64) == count.wrapping_sub(1)
        && u >= 162
        && u <= MAX_PAGE_SIZE
        && count <= MAX_PAGE_SIZE
        && first <= content
        && content <= u
        && (count << 1u64) <= content.wrapping_sub(first)
    {
        let i = (target as u64).wrapping_sub(low as u64);
        let off = load_u16_be(page, first.wrapping_add(i << 1u64)) as u64;
        if off >= content && off <= u.wrapping_sub(4) {
            let wb = load_u32_be(page, off);
            if wb.wrapping_sub(0x0100_0000) < 0x7f00_0000 && (wb & 0x0080_8080) != 0x0080_8080 {
                let b0 = (wb >> 24u32) as u64;
                let c1 = (wb >> 23u32) & 1;
                let c2 = c1 & ((wb >> 15u32) & 1);
                let body = off.wrapping_add(2).wrapping_add(c1.wrapping_add(c2) as u64);
                if b0 <= u.wrapping_sub(body) {
                    return (body << 32u64) | b0;
                }
            }
        }
    }
    0
}

#[inline]
pub fn leaf_hit(page: &[u8], s: SeekLayout, target: i64) -> Result<Option<TableCell>, Error> {
    let h = s.header;
    if h.count == 0 || target < s.low || target > s.high {
        return Ok(None);
    }
    if (s.high as u64).wrapping_sub(s.low as u64) == h.count.wrapping_sub(1) {
        return Ok(Some(table_leaf_cell(
            page,
            h.cell(page, (target as u64).wrapping_sub(s.low as u64))?,
            page.len() as u64,
        )?));
    }
    let first = h.first;
    let content = h.content;
    let mut hi = h.count;
    let plen = page.len() as u64;
    if content > plen
        || hi > MAX_PAGE_SIZE
        || first > content
        || (hi << 1u64) > content.wrapping_sub(first)
    {
        return Err(Error::Corrupt);
    }
    let lim4 = if plen >= 4 { plen.wrapping_sub(4) } else { 0 };
    let mut lo = 0u64;
    while lo < hi {
        let mid = lo.wrapping_add(hi) >> 1u64;
        let off = load_u16_be(page, first.wrapping_add(mid << 1u64)) as u64;
        if off < content || off >= plen {
            return Err(Error::Corrupt);
        }
        let (mut total, mut body, mut rowid) = (0u64, 0u64, 0i64);
        if off <= lim4 && plen >= 4 {
            let wb = load_u32_be(page, off);
            if (wb & 0x8000_0000) == 0 && (wb & 0x0080_8080) != 0x0080_8080 {
                total = (wb >> 24u32) as u64;
                if (wb & 0x0080_8080) == 0x0080_8000 {
                    rowid = decode_be_varint3(wb & 0x00ff_ffff);
                    body = off.wrapping_add(4);
                } else if (wb & 0x0080_8000) == 0x0080_0000 {
                    rowid = decode_be_varint2((wb >> 8u32) & 0xffff);
                    body = off.wrapping_add(3);
                } else {
                    rowid = ((wb >> 16u32) & 0x7f) as u64 as i64;
                    body = off.wrapping_add(2);
                }
            }
        }
        if body == 0 {
            let (tv, at) = page_varint(page, off);
            if at == 0 {
                return Err(Error::Truncated);
            }
            let (kv, bv) = page_varint(page, at);
            if bv == 0 {
                return Err(Error::Truncated);
            }
            total = tv;
            rowid = kv as i64;
            body = bv;
        }
        if rowid == target {
            if total != 0 && total < 128 && plen >= 162 && total <= plen.wrapping_sub(body) {
                return Ok(Some(TableCell {
                    rowid,
                    payload_off: body,
                    total,
                    local: total,
                }));
            }
            let local = local_extent(page, body, total, plen, PayloadKind::Table)?;
            return Ok(Some(TableCell {
                rowid,
                payload_off: body,
                total,
                local,
            }));
        }
        if rowid < target {
            lo = mid.wrapping_add(1);
        } else {
            hi = mid;
        }
    }
    Ok(None)
}

// A read-only descent in a plain main snapshot has one origin for every
// in-range page. All other snapshots, faults and bad coordinates go through
// fetch, including WAL frontiers, recovery and private writer versions.
#[inline]
pub fn main_seek_limit(p: &Pager) -> u64 {
    if !matches!(p.phase, Phase::Snapshot) || p.edits.live.is_some() || p.edits.heads.count != 0 {
        return 0;
    }
    match p.snap.base {
        Base::Main => {}
        Base::Wal(w) => {
            if w.committed.frames != 0 {
                return 0;
            }
        }
        _ => return 0,
    }
    let g = p.pool.geometry;
    if !valid_geometry(g) {
        return 0;
    }
    extent_pages(p.snap.head).min(p.snap.main_bytes >> g.size.trailing_zeros() as u64)
}

/// A landing frame and whether it was already resident. A fill has already
/// warmed its frame, so only a hit is touched again, once, by its page kind.
#[inline]
pub fn seek_frame(p: &mut Pager, pgno: u32, limit: u64) -> Result<(Ticket, bool), Error> {
    let id = PageId { raw: pgno };
    if pgno != 0
        && (pgno as u64) <= limit
        && pgno != 0xffff_ffff
        && !is_lock_page(p.pool.geometry, pgno as u64)
    {
        let tag = Tag {
            page: id,
            version: VersionKey::Main(p.snap.main_epoch),
        };
        count_request(p)?;
        if let Some(t) = resident(&p.pool, tag) {
            return Ok((t, true));
        }
        // The limit already proves what resolve would: this page's only
        // origin is the main file at the snapshot's epoch.
        return Ok((
            fill_resolved(p, tag, VisibilityAt::Current, ReadHint::Seek)?,
            false,
        ));
    }
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    let tag = resolve_tag(p, id, VisibilityAt::Current)?;
    count_request(p)?;
    if let Some(t) = resident(&p.pool, tag) {
        return Ok((t, true));
    }
    Ok((
        fill_resolved(p, tag, VisibilityAt::Current, ReadHint::Seek)?,
        false,
    ))
}

#[inline(always)]
pub fn charge_requests(p: &mut Pager, count: u64) -> bool {
    if p.requests > u64::MAX.wrapping_sub(count) {
        return false;
    }
    p.requests = p.requests.wrapping_add(count);
    true
}

#[inline]
pub fn count_request(p: &mut Pager) -> Result<(), Error> {
    if !charge_requests(p, 1) {
        return Err(Error::ResourceLimit);
    };
    Ok(())
}

/// A resident main-file page inside the plain snapshot's limit, without a read.
#[inline]
pub fn main_resident(p: &Pager, pgno: u32, limit: u64) -> Option<Ticket> {
    if pgno == 0
        || pgno as u64 > limit
        || pgno == 0xffff_ffff
        || is_lock_page(p.pool.geometry, pgno as u64)
    {
        return None;
    }
    resident(
        &p.pool,
        Tag {
            page: PageId { raw: pgno },
            version: VersionKey::Main(p.snap.main_epoch),
        },
    )
}

#[inline(always)]
pub fn interior_key_word(w: u32) -> i64 {
    if (w & 0x8080_8000) == 0x8080_0000 {
        return decode_be_varint3(w >> 8u32);
    }
    if (w & 0x8080_0000) == 0x8000_0000 {
        return decode_be_varint2(w >> 16u32);
    }
    if (w & 0x8000_0000) == 0 {
        return (w >> 24u32) as u64 as i64;
    }
    if (w & 0x0000_0080) == 0 {
        return ((((w >> 24u32) & 0x7f) << 21u32)
            | (((w >> 16u32) & 0x7f) << 14u32)
            | (((w >> 8u32) & 0x7f) << 7u32)
            | (w & 0x7f)) as u64 as i64;
    }
    -1
}

#[inline(always)]
pub fn interior_key_short(page: &[u8], at: u64, u: u64) -> i64 {
    if u < 8 || u > page.len() as u64 || at > u.wrapping_sub(8) {
        return -1;
    }
    interior_key_word(load_u32_be(page, at.wrapping_add(4)))
}

// Use interpolation only as a hint. Both neighbouring separators must confirm
// the child; unevenly spaced keys narrow into binary search. Returns `>= 2`
// (updating `bounds`), `0` (fallback, `bounds` untouched), or `1` (`Corrupt`).
pub fn table_child_fast(
    page: &[u8],
    hpack: u64,
    low: i64,
    high: i64,
    target: i64,
    bounds: &mut RowRange,
) -> u32 {
    let (first, count, content, u) = (
        hpack & 0xffff,
        (hpack >> 16u64) & 0xffff,
        hpack >> 32u64,
        page.len() as u64,
    );
    if first < 12
        || u < 16
        || content > u
        || first > content
        || (count << 1u64) > content.wrapping_sub(first)
    {
        return 0;
    }
    let (mut b_lo, mut b_hi) = (bounds.lo, bounds.hi);
    if count == 0 || target > high {
        let ch = load_u32_be(page, first.wrapping_sub(4));
        if ch < 2 {
            return 0;
        }
        if count != 0 && high >= b_lo {
            bounds.lo = high.wrapping_add(1);
        }
        return ch;
    }
    if target <= low {
        let off = load_u16_be(page, first) as u64;
        if off < content || off > u.wrapping_sub(4) {
            return 1;
        }
        let ch = load_u32_be(page, off);
        if ch < 2 {
            return 0;
        }
        if low < b_hi {
            bounds.hi = low;
        }
        return ch;
    }
    let width = (high as u64).wrapping_sub(low as u64);
    if low >= b_lo {
        b_lo = low.wrapping_add(1);
    }
    let (mut lo, mut hi, u8) = (1u64, count, u.wrapping_sub(8));
    let mut mid = 0u64; // Assigned on loop-entry paths; avoids keeping (lo + hi) >> 1 live across hits.
    if count >= 2 && width.wrapping_sub(1) <= 0xffff_fffe {
        let i = 1u64.wrapping_add(
            (target as u64)
                .wrapping_sub(low as u64)
                .wrapping_sub(1)
                .wrapping_mul(count.wrapping_sub(1))
                / width,
        );
        let pair = load_u32_be(page, first.wrapping_add(i.wrapping_sub(1) << 1u64));
        let at = (pair & 0xffff) as u64;
        if at < content {
            return 1;
        }
        if at > u8 {
            return 0;
        }
        let qr = load_u64_be(page, at);
        let right = interior_key_word(qr as u32);
        if right < 0 {
            return 0;
        }
        if right >= target {
            if right < b_hi {
                b_hi = right;
            }
            let left_at = (pair >> 16u32) as u64;
            if left_at < content {
                return 1;
            }
            if left_at > u8 {
                return 0;
            }
            let ql = load_u64_be(page, left_at);
            let left = interior_key_word(ql as u32);
            if left < 0 {
                return 0;
            }
            if left < target {
                let ch = (qr >> 32u64) as u32;
                if ch < 2 {
                    return 0;
                }
                if left >= b_lo {
                    b_lo = left.wrapping_add(1);
                }
                bounds.lo = b_lo;
                bounds.hi = b_hi;
                return ch;
            }
            if left < b_hi {
                b_hi = left;
            }
            hi = i.wrapping_sub(1);
            if hi > 1 {
                let prev_at =
                    load_u16_be(page, first.wrapping_add(hi.wrapping_sub(1) << 1u64)) as u64;
                if prev_at < content {
                    return 1;
                }
                if prev_at > u8 {
                    return 0;
                }
                let prev = interior_key_word(load_u32_be(page, prev_at.wrapping_add(4)));
                if prev < 0 {
                    return 0;
                }
                if prev < target {
                    let ch = (ql >> 32u64) as u32;
                    if ch < 2 {
                        return 0;
                    }
                    if prev >= b_lo {
                        b_lo = prev.wrapping_add(1);
                    }
                    bounds.lo = b_lo;
                    bounds.hi = b_hi;
                    return ch;
                }
                if prev < b_hi {
                    b_hi = prev;
                }
                hi = hi.wrapping_sub(1);
                // Probe near the edge when target is within two local separator spans;
                // hi - 2 (and lo + 1 below) leaves one slot on the near side when it brackets.
                let gap = (prev as u64).wrapping_sub(target as u64);
                let near = left > prev && gap <= ((left as u64).wrapping_sub(prev as u64) << 1u64);
                mid = if near && hi.wrapping_sub(lo) > 4 {
                    hi.wrapping_sub(2)
                } else {
                    lo.wrapping_add(hi) >> 1u64
                };
            }
        } else {
            if right >= b_lo {
                b_lo = right.wrapping_add(1);
            }
            lo = i.wrapping_add(1);
            if lo < hi {
                let nxt_at = load_u16_be(page, first.wrapping_add(lo << 1u64)) as u64;
                if nxt_at < content {
                    return 1;
                }
                if nxt_at > u8 {
                    return 0;
                }
                let qn = load_u64_be(page, nxt_at);
                let nxt = interior_key_word(qn as u32);
                if nxt < 0 {
                    return 0;
                }
                if nxt >= target {
                    let ch = (qn >> 32u64) as u32;
                    if ch < 2 {
                        return 0;
                    }
                    if nxt < b_hi {
                        b_hi = nxt;
                    }
                    bounds.lo = b_lo;
                    bounds.hi = b_hi;
                    return ch;
                }
                if nxt >= b_lo {
                    b_lo = nxt.wrapping_add(1);
                }
                lo = lo.wrapping_add(1);
                let gap = (target as u64).wrapping_sub(nxt as u64);
                let near = nxt > right && gap <= ((nxt as u64).wrapping_sub(right as u64) << 1u64);
                mid = if near && hi.wrapping_sub(lo) > 4 {
                    lo.wrapping_add(1)
                } else {
                    lo.wrapping_add(hi) >> 1u64
                };
            }
        }
    } else {
        mid = lo.wrapping_add(hi) >> 1u64;
    }
    while lo < hi {
        let off = load_u16_be(page, first.wrapping_add(mid << 1u64)) as u64;
        if off < content {
            return 1;
        }
        if off > u8 {
            return 0;
        }
        let key = interior_key_word(load_u32_be(page, off.wrapping_add(4)));
        if key < 0 {
            return 0;
        }
        if key < target {
            if key >= b_lo {
                b_lo = key.wrapping_add(1);
            }
            lo = mid.wrapping_add(1);
        } else {
            if key < b_hi {
                b_hi = key;
            }
            hi = mid;
        }
        mid = lo.wrapping_add(hi) >> 1u64;
    }
    let ch = if lo < count {
        let off = load_u16_be(page, first.wrapping_add(lo << 1u64)) as u64;
        if off < content || off > u.wrapping_sub(4) {
            return 1;
        }
        load_u32_be(page, off)
    } else {
        load_u32_be(page, first.wrapping_sub(4))
    };
    if ch < 2 {
        return 0;
    }
    bounds.lo = b_lo;
    bounds.hi = b_hi;
    ch
}

#[cold]
pub fn table_child_fallback(
    page: &[u8],
    h: PageLayout,
    low: i64,
    high: i64,
    target: i64,
    bounds: &mut RowRange,
) -> Result<u32, Error> {
    if h.first < 12 {
        return Err(Error::Corrupt);
    }
    let hdr = h.first - 12;
    if h.count == 0 || target > high {
        if h.count != 0 && high >= bounds.lo {
            bounds.lo = high.wrapping_add(1);
        }
        return page_right_child(page, hdr);
    }
    if target <= low {
        if low < bounds.hi {
            bounds.hi = low;
        }
        return be32(page, h.cell(page, 0)?);
    }
    if low >= bounds.lo {
        bounds.lo = low.wrapping_add(1);
    }
    seek_child_range(page, h, hdr, target, 1, h.count, bounds)
}

#[cold]
pub fn table_child_slow(
    p: &Pager,
    sidx: u64,
    u: u64,
    first: u64,
    count: u64,
    content: u64,
    low: i64,
    high: i64,
    target: i64,
    bounds: &mut RowRange,
) -> Result<u32, Error> {
    let next = table_child_fallback(
        &p.pool.slabs[sidx as usize][..u as usize],
        PageLayout {
            kind: PAGE_INTERIOR_TABLE,
            first,
            count,
            content,
        },
        low,
        high,
        target,
        bounds,
    )?;
    if next < 2 {
        return Err(Error::Corrupt);
    }
    Ok(next)
}

#[inline]
pub fn table_child(
    page: &[u8],
    s: SeekLayout,
    target: i64,
    bounds: &mut RowRange,
) -> Result<u32, Error> {
    let h = s.header;
    if (h.first | h.count) <= 0xffff && h.content <= 0x1_0000 {
        let fast = table_child_fast(
            page,
            h.first | (h.count << 16u64) | (h.content << 32u64),
            s.low,
            s.high,
            target,
            bounds,
        );
        if fast >= 2 {
            return Ok(fast);
        }
        if fast == 1 {
            return Err(Error::Corrupt);
        }
    }
    table_child_fallback(page, h, s.low, s.high, target, bounds)
}

#[derive(Clone, Copy, Debug)]
pub enum Descent {
    Leaf(Option<TableCell>),
    Child(u32),
}

/// One level of a rowid seek on a frame the caller just resolved.
#[inline]
pub fn seek_level(
    p: &mut Pager,
    t: Ticket,
    hit: bool,
    depth: u64,
    target: i64,
    bounds: &mut RowRange,
) -> Result<Descent, Error> {
    let s = seek_layout(&mut p.pool, t)?;
    let h = s.header;
    if h.count == 0 && depth != 0 {
        return Err(Error::Corrupt);
    }
    // Nothing can evict the just-resolved slot before this borrow.
    let page = &p.pool.slabs[t.slot.raw as usize][..p.pool.geometry.usable as usize];
    if h.kind == PAGE_LEAF_TABLE {
        let found = leaf_hit(page, s, target)?;
        if hit {
            touch_frame(&mut p.pool, t.slot, ReadHint::Seek);
        }
        return Ok(Descent::Leaf(found));
    }
    let child = table_child(page, s, target, bounds)?;
    if child < 2 {
        return Err(Error::Corrupt);
    }
    touch_frame(&mut p.pool, t.slot, ReadHint::Branch);
    Ok(Descent::Child(child))
}

/// The remembered leaf, when this key lies in its interval. A hit costs
/// one request, like the landing level of a full descent.
#[inline]
pub fn memo_landing(
    p: &mut Pager,
    gen_: u64,
    root: u32,
    target: i64,
) -> Result<Option<(Ticket, Option<TableCell>)>, Error> {
    let Some(t) = leaf_memo(p, gen_, root, target) else {
        return Ok(None);
    };
    count_request(p)?;
    let mut unused = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    let Descent::Leaf(found) = seek_level(p, t, true, 0, target, &mut unused)? else {
        return Ok(None);
    };
    Ok(Some((t, found)))
}

#[derive(Clone, Copy, Debug)]
pub enum SeekMode {
    MemoOnly,
    Resident,
}

/// Resolve a frame without I/O via the seek memo (and `main_resident` in
/// `Resident` mode), charging one request on hit.
#[inline]
pub fn seek_cached_frame(
    p: &mut Pager,
    pgno: u32,
    gen_: u64,
    limit: u64,
    mode: SeekMode,
) -> Result<Option<Ticket>, Error> {
    let t = match memo_frame(p, pgno, gen_) {
        Some(known) => known,
        None => {
            if matches!(mode, SeekMode::MemoOnly) {
                return Ok(None);
            }
            let Some(found) = main_resident(p, pgno, limit) else {
                return Ok(None);
            };
            memo_note(p, gen_, found);
            found
        }
    };
    count_request(p)?;
    Ok(Some(t))
}

#[inline]
pub fn seek_step(
    p: &mut Pager,
    gen_: u64,
    root: u32,
    t: Ticket,
    hit: bool,
    depth: u64,
    target: i64,
    bounds: &mut RowRange,
) -> Result<Descent, Error> {
    let step = seek_level(p, t, hit, depth, target, bounds)?;
    if matches!(step, Descent::Leaf(_)) {
        note_leaf(p, gen_, root, t, *bounds);
    }
    Ok(step)
}

pub fn seek_landing(
    p: &mut Pager,
    root: u32,
    target: i64,
) -> Result<(Ticket, Option<TableCell>, &[u8]), Error> {
    let gen_ = memo_gen(p);
    if let Some((t, found)) = memo_landing(p, gen_, root, target)? {
        return Ok((t, found, slot_bytes(&p.pool, t.slot)));
    }
    let limit = main_seek_limit(p);
    let mut bounds = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    let mut pgno = root;
    for depth in 0..MAX_BTREE_DEPTH {
        let (t, hit) = match seek_cached_frame(p, pgno, gen_, limit, SeekMode::MemoOnly)? {
            Some(known) => (known, true),
            None => {
                let got = seek_frame(p, pgno, limit)?;
                memo_note(p, gen_, got.0);
                got
            }
        };
        match seek_step(p, gen_, root, t, hit, depth, target, &mut bounds)? {
            Descent::Leaf(found) => return Ok((t, found, slot_bytes(&p.pool, t.slot))),
            Descent::Child(next) => {
                pgno = next;
            }
        }
    }
    Err(Error::Corrupt)
}

#[cold]
pub fn seek_resident_slot_miss(
    p: &mut Pager,
    pgno: u32,
    gen_: u64,
    limit: u64,
) -> Result<Option<(u32, SeekLayout, Epoch)>, Error> {
    let Some(t) = seek_cached_frame(p, pgno, gen_, limit, SeekMode::Resident)? else {
        return Ok(None);
    };
    let sl = seek_layout(&mut p.pool, t)?;
    let hint = if sl.header.kind == PAGE_LEAF_TABLE {
        ReadHint::Seek
    } else {
        ReadHint::Branch
    };
    touch_frame(&mut p.pool, t.slot, hint);
    Ok(Some((t.slot.raw, sl, t.incarnation)))
}

#[derive(Clone, Copy, Debug)]
pub struct MemoTableHit {
    pub slot: u32,
    pub incarnation: Epoch,
    pub heat: Heat,
    pub layout: SeekLayout,
}

/// Probe `p.memo.pages` for a current, non-private, table-layout-proven frame
/// holding `pgno` under `gen`. Caller guarantees `p.memo.pages.len() > 0` and
/// `mask == p.memo.pages.len() - 1`.
#[inline(always)]
pub fn memo_table_probe(p: &Pager, pgno: u32, gen_: u64, mask: u64) -> Option<MemoTableHit> {
    let m = p.memo.pages[(pgno as u64 & mask) as usize];
    let sidx = m.slot as u64;
    if m.gen_ == gen_
        && m.page == pgno
        && sidx < p.pool.frames.len() as u64
        && let Some(f) = p.pool.frames[sidx as usize]
        && f.incarnation.raw == m.incarnation.raw
        && f.tag.page.raw == pgno
        && !matches!(f.tag.version, VersionKey::Private(_))
        && let LayoutProof::Table(epoch, sl) = f.layout
        && epoch.raw == f.content.raw
    {
        return Some(MemoTableHit {
            slot: m.slot,
            incarnation: m.incarnation,
            heat: f.heat,
            layout: sl,
        });
    }
    None
}

/// Caller invariant: `gen != 0` and `!(p.phase is .Poisoned)`.
#[inline(always)]
pub fn seek_resident_slot(
    p: &mut Pager,
    pgno: u32,
    gen_: u64,
    limit: u64,
) -> Result<Option<(u32, SeekLayout, Epoch)>, Error> {
    let n = p.memo.pages.len() as u64;
    if n != 0
        && let Some(hit) = memo_table_probe(p, pgno, gen_, n - 1)
    {
        count_request(p)?;
        let hint = if hit.layout.header.kind == PAGE_LEAF_TABLE {
            ReadHint::Seek
        } else {
            ReadHint::Branch
        };
        if frame_needs_touch(hit.heat, hint) {
            touch_frame_slow(&mut p.pool, FrameId { raw: hit.slot }, hint);
        }
        return Ok(Some((hit.slot, hit.layout, hit.incarnation)));
    }
    seek_resident_slot_miss(p, pgno, gen_, limit)
}

/// Caller invariant: `slot.to_u64() < p.pool.slabs.len()`.
#[inline(always)]
pub fn landed_row_slot(
    p: &Pager,
    slot: u32,
    pgno: u32,
    inc: Epoch,
    found: Option<TableCell>,
) -> Result<LocalRow<'_>, Error> {
    let Some(cell) = found else {
        return Ok(LocalRow::Missing);
    };
    let page = &p.pool.slabs[slot as u64 as usize][..p.pool.geometry.usable as usize];
    if cell.local != cell.total {
        let Some(t) = memo_ticket(&p.pool, slot, pgno, inc) else {
            return Err(Error::Corrupt);
        };
        return Ok(LocalRow::Overflow(BorrowedRow { ticket: t, cell }));
    }
    if !span_ok(page, cell.payload_off, cell.total) {
        return Err(Error::Corrupt);
    }
    Ok(LocalRow::Local(
        &page[cell.payload_off as usize..(cell.payload_off + cell.total) as usize],
    ))
}

#[cold]
pub fn leaf_land_slow(
    p: &Pager,
    slot: u32,
    pgno: u32,
    inc: Epoch,
    sl: SeekLayout,
    target: i64,
) -> Result<LocalRow<'_>, Error> {
    let page = &p.pool.slabs[slot as u64 as usize][..p.pool.geometry.usable as usize];
    let Some(cell) = leaf_hit(page, sl, target)? else {
        return Ok(LocalRow::Missing);
    };
    if cell.local != cell.total {
        let Some(t) = memo_ticket(&p.pool, slot, pgno, inc) else {
            return Err(Error::Corrupt);
        };
        return Ok(LocalRow::Overflow(BorrowedRow { ticket: t, cell }));
    }
    if !span_ok(page, cell.payload_off, cell.total) {
        return Err(Error::Corrupt);
    }
    Ok(LocalRow::Local(
        &page[cell.payload_off as usize..(cell.payload_off + cell.total) as usize],
    ))
}

#[inline(always)]
pub fn step_child_fast(
    p: &Pager,
    slot: u32,
    u: u64,
    first: u64,
    count: u64,
    content: u64,
    low: i64,
    high: i64,
    target: i64,
    bounds: &mut RowRange,
) -> Result<u32, Error> {
    let hpack = if (first | count) <= 0xffff && content <= 0x1_0000 {
        first | (count << 16u64) | (content << 32u64)
    } else {
        0
    };
    let next = table_child_fast(
        &slot_bytes(&p.pool, FrameId { raw: slot })[..u as usize],
        hpack,
        low,
        high,
        target,
        bounds,
    );
    if next >= 2 {
        return Ok(next);
    }
    if next == 1 {
        return Err(Error::Corrupt);
    }
    table_child_slow(
        p,
        slot as u64,
        u,
        first,
        count,
        content,
        low,
        high,
        target,
        bounds,
    )
}

#[cold]
pub fn seek_resident_from(
    p: &mut Pager,
    root: u32,
    gen_: u64,
    start_pgno: u32,
    start_depth: u64,
    target: i64,
    start_bounds: RowRange,
) -> Result<Option<LocalRow<'_>>, Error> {
    let (limit, u, mut bounds, mut pgno) = (
        main_seek_limit(p),
        p.pool.geometry.usable,
        start_bounds,
        start_pgno,
    );
    for depth in start_depth..MAX_BTREE_DEPTH {
        let got = if depth == start_depth {
            seek_resident_slot_miss(p, pgno, gen_, limit)?
        } else {
            seek_resident_slot(p, pgno, gen_, limit)?
        };
        let Some((slot, sl, inc)) = got else {
            return Ok(None);
        };
        if sl.header.count == 0 && depth != 0 {
            return Err(Error::Corrupt);
        }
        let page = &p.pool.slabs[slot as u64 as usize][..u as usize];
        if sl.header.kind == PAGE_LEAF_TABLE {
            p.memo.leaf = LeafMemo {
                gen_,
                root,
                page: pgno,
                slot,
                incarnation: inc,
                low: bounds.lo,
                high: bounds.hi,
            };
            return Ok(Some(landed_row_slot(
                p,
                slot,
                pgno,
                inc,
                leaf_hit(page, sl, target)?,
            )?));
        }
        let next = table_child(page, sl, target, &mut bounds)?;
        if next < 2 {
            return Err(Error::Corrupt);
        }
        pgno = next;
    }
    Err(Error::Corrupt)
}

#[cold]
pub fn seek_local_from(
    p: &mut Pager,
    root: u32,
    gen_: u64,
    start_pgno: u32,
    start_depth: u64,
    target: i64,
    start_bounds: RowRange,
) -> Result<LocalRow<'_>, Error> {
    let (limit, _u, mut bounds, mut pgno) = (
        main_seek_limit(p),
        p.pool.geometry.usable,
        start_bounds,
        start_pgno,
    );
    for depth in start_depth..MAX_BTREE_DEPTH {
        let (t, hit) = if depth != start_depth
            && let Some(known) = seek_cached_frame(p, pgno, gen_, limit, SeekMode::MemoOnly)?
        {
            (known, true)
        } else {
            let got = seek_frame(p, pgno, limit)?;
            memo_note(p, gen_, got.0);
            got
        };
        match seek_step(p, gen_, root, t, hit, depth, target, &mut bounds)? {
            Descent::Leaf(found) => return landed_row(p, t, found),
            Descent::Child(next) => {
                pgno = next;
            }
        }
    }
    Err(Error::Corrupt)
}

#[derive(Clone, Copy, Debug)]
pub struct MemoSeek {
    pub pgno: u32,
    pub depth: u64,
    pub bounds: RowRange,
}

#[inline(always)]
pub fn seek_memo_rowid<'a>(
    p: &'a mut Pager,
    root: u32,
    gen_: u64,
    target: i64,
    st: &mut MemoSeek,
) -> Result<Option<LocalRow<'a>>, Error> {
    let u = p.pool.geometry.usable;
    if st.depth == 0 {
        let lm = p.memo.leaf;
        if lm.gen_ == gen_
            && lm.root == root
            && target >= lm.low
            && target <= lm.high
            && (lm.slot as u64) < p.pool.frames.len() as u64
        {
            let lslot = lm.slot as u64;
            if let Some(f) = p.pool.frames[lslot as usize]
                && f.incarnation.raw == lm.incarnation.raw
                && f.tag.page.raw == lm.page
                && !matches!(f.tag.version, VersionKey::Private(_))
                && let LayoutProof::Table(epoch, sl) = f.layout
                && epoch.raw == f.content.raw
                && sl.header.kind == PAGE_LEAF_TABLE
            {
                let (first, count, content, low, high) = (
                    sl.header.first,
                    sl.header.count,
                    sl.header.content,
                    sl.low,
                    sl.high,
                );
                let (lslot_u32, lpage, linc, heat) = (lm.slot, lm.page, lm.incarnation, f.heat);
                count_request(p)?;
                if frame_needs_touch(heat, ReadHint::Seek) {
                    touch_frame_slow(&mut p.pool, FrameId { raw: lslot_u32 }, ReadHint::Seek);
                }
                if count == 0 || target < low || target > high {
                    return Ok(Some(LocalRow::Missing));
                }
                let page = &slot_bytes(&p.pool, FrameId { raw: lslot_u32 })[..u as usize];
                let span = leaf_dense_span(page, first, count, content, low, high, target);
                if span != 0 {
                    let b = span >> 32u64;
                    return Ok(Some(LocalRow::Local(
                        &page[b as usize..(b + (span & 0xffff_ffff)) as usize],
                    )));
                }
                return Ok(Some(leaf_land_slow(
                    p,
                    lslot_u32,
                    lpage,
                    linc,
                    SeekLayout {
                        header: PageLayout {
                            kind: PAGE_LEAF_TABLE,
                            first,
                            count,
                            content,
                        },
                        low,
                        high,
                    },
                    target,
                )?));
            }
        }
    }
    let n = p.memo.pages.len() as u64;
    if n == 0 {
        return Ok(None);
    }
    let mask = n - 1;
    while st.depth < MAX_BTREE_DEPTH {
        let pgno = st.pgno;
        if let Some(hit) = memo_table_probe(p, pgno, gen_, mask) {
            let (kind, first, count, content, low, high) = (
                hit.layout.header.kind,
                hit.layout.header.first,
                hit.layout.header.count,
                hit.layout.header.content,
                hit.layout.low,
                hit.layout.high,
            );
            let (mslot, minc, heat) = (hit.slot, hit.incarnation, hit.heat);
            count_request(p)?;
            if count == 0 && st.depth != 0 {
                return Err(Error::Corrupt);
            }
            if kind == PAGE_LEAF_TABLE {
                if frame_needs_touch(heat, ReadHint::Seek) {
                    touch_frame_slow(&mut p.pool, FrameId { raw: mslot }, ReadHint::Seek);
                }
                let lsl = SeekLayout {
                    header: PageLayout {
                        kind,
                        first,
                        count,
                        content,
                    },
                    low,
                    high,
                };
                p.memo.leaf = LeafMemo {
                    gen_,
                    root,
                    page: pgno,
                    slot: mslot,
                    incarnation: minc,
                    low: st.bounds.lo,
                    high: st.bounds.hi,
                };
                if count == 0 || target < low || target > high {
                    return Ok(Some(LocalRow::Missing));
                }
                let page = &slot_bytes(&p.pool, FrameId { raw: mslot })[..u as usize];
                let span = leaf_dense_span(page, first, count, content, low, high, target);
                if span != 0 {
                    let b = span >> 32u64;
                    return Ok(Some(LocalRow::Local(
                        &page[b as usize..(b + (span & 0xffff_ffff)) as usize],
                    )));
                }
                return Ok(Some(leaf_land_slow(p, mslot, pgno, minc, lsl, target)?));
            }
            if frame_needs_touch(heat, ReadHint::Branch) {
                touch_frame_slow(&mut p.pool, FrameId { raw: mslot }, ReadHint::Branch);
            }
            st.pgno = step_child_fast(
                p,
                mslot,
                u,
                first,
                count,
                content,
                low,
                high,
                target,
                &mut st.bounds,
            )?;
            st.depth += 1;
        } else {
            return Ok(None);
        }
    }
    Err(Error::Corrupt)
}

#[cold]
pub fn leaf_local_span_slow(page: &[u8], sl: SeekLayout, target: i64) -> u64 {
    let Ok(Some(cell)) = leaf_hit(page, sl, target) else {
        return 0;
    };
    if cell.local != cell.total || cell.total == 0 || !span_ok(page, cell.payload_off, cell.total) {
        return 0;
    }
    (cell.payload_off << 32) | cell.total
}

/// Packed `(payload_off << 32) | total` for a local row in a table leaf, or `0`.
#[inline(always)]
pub fn leaf_local_span(page: &[u8], sl: SeekLayout, target: i64) -> u64 {
    let h = sl.header;
    if h.count == 0 || target < sl.low || target > sl.high {
        return 0;
    }
    let span = leaf_dense_span(page, h.first, h.count, h.content, sl.low, sl.high, target);
    if span != 0 {
        span
    } else {
        leaf_local_span_slow(page, sl, target)
    }
}

pub const EMPTY_SEEK_LAYOUT: SeekLayout = SeekLayout {
    header: PageLayout {
        kind: 0,
        first: 0,
        count: 0,
        content: 0,
    },
    low: 0,
    high: 0,
};

/// Batch-local memo of the deepest resident interior table page visited below
/// `root` during a no-eviction batch (`depth == 0` means empty). `lo..=hi` is
/// the ancestor divider interval that routes directly to `slot`. `slot` holds
/// `.Branch` heat when recorded (already `.Branch` or promoted via
/// `touch_frame_slow`), and no other branch is promoted between recording this
/// hint and reusing it: every interior visit below `root` overwrites (or clears,
/// on an empty-page miss) the hint right after any `.Branch` promotion, and
/// leaf `.Seek` touches cannot demote `.Branch`. On 4+ level trees, skipped
/// intermediate ancestors are not re-touched on a hit, matching `root`.
#[derive(Debug)]
pub struct SeekBranchHint {
    pub slot: u32,
    pub depth: u32,
    pub lo: i64,
    pub hi: i64,
    pub sl: SeekLayout,
}

/// Landing leaf metadata filled by `seek_resident_rowid_from_root`; fields are
/// valid only after a nonzero return.
#[derive(Debug)]
pub struct SeekLeafHit {
    pub slot: u32,
    pub pgno: u32,
    pub inc: Epoch,
    pub lo: i64,
    pub hi: i64,
    pub sl: SeekLayout,
}

/// Resident-only rowid seek starting from an already-validated root frame (or
/// a batch-local `branch` hint whose ancestor interval contains `target`).
/// Returns `(payload_off << 32) | total` (nonzero) for a local row and fills
/// `out` with the landing leaf metadata, or `0` on miss, overflow,
/// non-resident page, or error (caller restores `seek_mark` on `0`). Caller
/// guarantees `gen == memo_gen(p)`, `root_slot` is in bounds and holds `root`
/// with `root_sl`, and no frame eviction happens during the batch.
#[inline(never)]
pub fn seek_resident_rowid_from_root(
    p: &mut Pager,
    root: u32,
    gen_: u64,
    limit: u64,
    root_slot: u32,
    root_inc: Epoch,
    root_sl: SeekLayout,
    target: i64,
    branch: &mut SeekBranchHint,
    out: &mut SeekLeafHit,
) -> u64 {
    let u = p.pool.geometry.usable;
    let mut bounds = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    let (mut pgno, start_depth) = if branch.depth != 0 && target >= branch.lo && target <= branch.hi
    {
        let charge = (branch.depth as u64).wrapping_add(1);
        if !charge_requests(p, charge) {
            return 0;
        }
        bounds = RowRange {
            lo: branch.lo,
            hi: branch.hi,
        };
        let bh = branch.sl.header;
        let Ok(first_pg) = step_child_fast(
            p,
            branch.slot,
            u,
            bh.first,
            bh.count,
            bh.content,
            branch.sl.low,
            branch.sl.high,
            target,
            &mut bounds,
        ) else {
            return 0;
        };
        (first_pg, charge)
    } else {
        if !charge_requests(p, 1) {
            return 0;
        }
        let rh = root_sl.header;
        if rh.kind == PAGE_LEAF_TABLE {
            let rpage = &slot_bytes(&p.pool, FrameId { raw: root_slot })[..u as usize];
            let res = leaf_local_span(rpage, root_sl, target);
            if res != 0 {
                out.slot = root_slot;
                out.pgno = root;
                out.inc = root_inc;
                out.sl = root_sl;
                out.lo = bounds.lo;
                out.hi = bounds.hi;
            }
            return res;
        }
        let Ok(first_pg) = step_child_fast(
            p,
            root_slot,
            u,
            rh.first,
            rh.count,
            rh.content,
            root_sl.low,
            root_sl.high,
            target,
            &mut bounds,
        ) else {
            return 0;
        };
        (first_pg, 1)
    };
    let n = p.memo.pages.len() as u64;
    let mask = if n != 0 { n.wrapping_sub(1) } else { 0 };
    for depth in start_depth..MAX_BTREE_DEPTH {
        if n != 0
            && let Some(mh) = memo_table_probe(p, pgno, gen_, mask)
        {
            let (mslot, minc, heat, lsl) = (mh.slot, mh.incarnation, mh.heat, mh.layout);
            let h = lsl.header;
            if !charge_requests(p, 1) {
                return 0;
            }
            if h.count == 0 {
                return 0;
            }
            if h.kind == PAGE_LEAF_TABLE {
                if frame_needs_touch(heat, ReadHint::Seek) {
                    touch_frame_slow(&mut p.pool, FrameId { raw: mslot }, ReadHint::Seek);
                }
                let page = &slot_bytes(&p.pool, FrameId { raw: mslot })[..u as usize];
                let res = leaf_local_span(page, lsl, target);
                if res != 0 {
                    out.slot = mslot;
                    out.pgno = pgno;
                    out.inc = minc;
                    out.sl = lsl;
                    out.lo = bounds.lo;
                    out.hi = bounds.hi;
                }
                return res;
            }
            if frame_needs_touch(heat, ReadHint::Branch) {
                touch_frame_slow(&mut p.pool, FrameId { raw: mslot }, ReadHint::Branch);
            }
            *branch = SeekBranchHint {
                slot: mslot,
                depth: depth as u32,
                lo: bounds.lo,
                hi: bounds.hi,
                sl: lsl,
            };
            let Ok(next) = step_child_fast(
                p,
                mslot,
                u,
                h.first,
                h.count,
                h.content,
                lsl.low,
                lsl.high,
                target,
                &mut bounds,
            ) else {
                return 0;
            };
            pgno = next;
            continue;
        }
        let Ok(Some((slot, sl, inc))) = seek_resident_slot_miss(p, pgno, gen_, limit) else {
            return 0;
        };
        if sl.header.count == 0 {
            branch.depth = 0;
            return 0;
        }
        if sl.header.kind == PAGE_LEAF_TABLE {
            let page = &slot_bytes(&p.pool, FrameId { raw: slot })[..u as usize];
            let res = leaf_local_span(page, sl, target);
            if res != 0 {
                out.slot = slot;
                out.pgno = pgno;
                out.inc = inc;
                out.sl = sl;
                out.lo = bounds.lo;
                out.hi = bounds.hi;
            }
            return res;
        }
        *branch = SeekBranchHint {
            slot,
            depth: depth as u32,
            lo: bounds.lo,
            hi: bounds.hi,
            sl,
        };
        let Ok(next) = step_child_fast(
            p,
            slot,
            u,
            sl.header.first,
            sl.header.count,
            sl.header.content,
            sl.low,
            sl.high,
            target,
            &mut bounds,
        ) else {
            return 0;
        };
        pgno = next;
    }
    0
}

/// A seek that never reads a file. None means some page on the path is not
/// resident (or the snapshot has no memo-proven origin), and the caller
/// repeats the seek on the path that may read.
#[inline(always)]
pub fn seek_resident_rowid(
    p: &mut Pager,
    root: u32,
    target: i64,
) -> Result<Option<LocalRow<'_>>, Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Ok(None);
    }
    let gen_ = memo_gen(p);
    if gen_ == 0 {
        return Ok(None);
    }
    let mut st = MemoSeek {
        pgno: root,
        depth: 0,
        bounds: RowRange {
            lo: i64::MIN,
            hi: i64::MAX,
        },
    };
    let memo: *mut Pager = p;
    // SAFETY: `memo` is `p` itself. A returned row leaves the function at once and
    // keeps the only borrow; otherwise the reborrow is dead before `p` is used
    // again. The borrow checker cannot yet accept this conditional return.
    if let Some(row) = seek_memo_rowid(unsafe { &mut *memo }, root, gen_, target, &mut st)? {
        return Ok(Some(row));
    }
    seek_resident_from(p, root, gen_, st.pgno, st.depth, target, st.bounds)
}

/// Consume Local before any pager mutation. For Overflow the caller copies
/// the ticket's page and resumes the ordinary load_row / pull_record path.
#[derive(Clone, Copy, Debug)]
pub enum LocalRow<'a> {
    Missing,
    Local(&'a [u8]),
    Overflow(BorrowedRow),
}

/// The row a landing found, on either seek path.
#[inline]
pub fn landed_row(p: &Pager, t: Ticket, found: Option<TableCell>) -> Result<LocalRow<'_>, Error> {
    let Some(cell) = found else {
        return Ok(LocalRow::Missing);
    };
    if cell.local != cell.total {
        return Ok(LocalRow::Overflow(BorrowedRow { ticket: t, cell }));
    }
    let page = slot_bytes(&p.pool, t.slot);
    if !span_ok(page, cell.payload_off, cell.total) {
        return Err(Error::Corrupt);
    }
    Ok(LocalRow::Local(
        &page[cell.payload_off as usize..(cell.payload_off + cell.total) as usize],
    ))
}

pub fn seek_local_rowid(p: &mut Pager, root: u32, target: i64) -> Result<LocalRow<'_>, Error> {
    let gen_ = memo_gen(p);
    if gen_ == 0 {
        return seek_local_from(
            p,
            root,
            0,
            root,
            0,
            target,
            RowRange {
                lo: i64::MIN,
                hi: i64::MAX,
            },
        );
    }
    let mut st = MemoSeek {
        pgno: root,
        depth: 0,
        bounds: RowRange {
            lo: i64::MIN,
            hi: i64::MAX,
        },
    };
    let memo: *mut Pager = p;
    // SAFETY: `memo` is `p` itself. A returned row leaves the function at once and
    // keeps the only borrow; otherwise the reborrow is dead before `p` is used
    // again. The borrow checker cannot yet accept this conditional return.
    if let Some(row) = seek_memo_rowid(unsafe { &mut *memo }, root, gen_, target, &mut st)? {
        return Ok(row);
    }
    seek_local_from(p, root, gen_, st.pgno, st.depth, target, st.bounds)
}

pub fn seek_borrowed_rowid(
    p: &mut Pager,
    root: u32,
    target: i64,
) -> Result<Option<BorrowedRow>, Error> {
    let (ticket, found, _) = seek_landing(p, root, target)?;
    let Some(cell) = found else {
        return Ok(None);
    };
    Ok(Some(BorrowedRow { ticket, cell }))
}

/// None means overflow. Copy out the landing page before calling load_row,
/// which may evict it while walking the chain.
#[inline]
pub fn local_record(p: &Pager, hit: BorrowedRow) -> Result<Option<&[u8]>, Error> {
    let page = page_view(p, hit.ticket)?;
    let c = hit.cell;
    if c.local != c.total {
        return Ok(None);
    }
    if !span_ok(page, c.payload_off, c.total) {
        return Err(Error::Corrupt);
    }
    Ok(Some(
        &page[c.payload_off as usize..(c.payload_off + c.total) as usize],
    ))
}

/// Retained callers own the complete landing page, even on a miss.
pub fn seek_cell(
    p: &mut Pager,
    root: u32,
    target: i64,
    pagebuf: &mut Bytes,
) -> Result<Option<SeekHit>, Error> {
    let (ticket, found, page) = seek_landing(p, root, target)?;
    pagebuf.clear();
    pagebuf.extend_from_slice(page);
    let Some(cell) = found else {
        return Ok(None);
    };
    Ok(Some(SeekHit {
        cell,
        pgno: ticket.tag.page.raw,
    }))
}
