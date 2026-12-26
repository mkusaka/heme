use crate::*;

// ---- VACUUM MAIN -----------------------------------------------------------
/// The compact address frontier: the next destination, the old committed
/// extent and the highest address taken. Each emitted page is written with
/// Overwrite (preserving page-1 headers and reserved trailers); a genuine
/// extension is claimed in address order with Extend first.
#[derive(Clone, Copy, Debug)]
pub struct BkSpace {
    pub next: u64,
    pub old: u64,
    pub high: u64,
}

pub fn bk_claim(p: &mut Pager, s: &mut BkSpace) -> Result<PageId, Error> {
    let g = p.pool.geometry;
    let at = s.next;
    let id = page_id(g, at, MAX_DB_PAGES)?;
    s.next = next_page(g, at);
    if at > s.high {
        s.high = at;
    }
    if at > s.old {
        let permit = permit_page(p, id, WriteCause::Extend)?;
        let w = writable(p, permit)?;
        patch_page(p, w, Patch::Fill(0, 0, 0))?;
    }
    Ok(id)
}

/// One committed source tree read in order. Private destination writes leave
/// the committed snapshot intact, so the cursor stays valid while p.snap.id
/// and p.schema_epoch match, reseeding only if either changes.
#[derive(Debug)]
pub struct BkSource {
    pub cursor: Cursor,
    pub snap: Epoch,
    pub started: bool,
    pub rowid: i64,
    pub key: Bytes,
    pub leaf: Option<Node>,
    pub ticket: Option<Ticket>,
    pub slot: u32,
}

/// One pulled row: a local payload span [lo, hi) of either the still-resident
/// committed frame in `s.ticket` or the detached copy in `Decode.aux`, or bytes
/// the caller's row buffer owns (overflow and index records). Consumed before
/// any pool mutation or subsequent pull.
#[derive(Clone, Copy, Debug)]
pub enum BkRow {
    Local(i64, u64, u64),
    Owned(i64),
}

/// Consume one cell of the current committed leaf, borrowing the pooled frame
/// when `s.ticket` is set (already revalidated by `bk_pull`) and detaching to
/// `d.aux` only after eviction.
pub fn bk_table_row(
    p: &mut Pager,
    s: &mut BkSource,
    n: Node,
    d: &Decode,
    out: &mut Bytes,
) -> Result<BkRow, Error> {
    let Some(pos) = s.cursor.here else {
        return Err(Error::Corrupt);
    };
    let (id, data) = {
        let page = if let Some(tk) = s.ticket {
            page_view(p, tk)?
        } else {
            &d.aux
        };
        let (cell, payload) = tr_cell_at(page, pos.page, p.pool.geometry, n, s.slot)?;
        let Some(data) = payload else {
            return Err(Error::Corrupt);
        };
        let Some(id) = cell.rowid else {
            return Err(Error::Corrupt);
        };
        if data.first.is_none() {
            let start = data.off as u64;
            if start > page.len() as u64 || data.total > page.len() as u64 - start {
                return Err(Error::Corrupt);
            }
            s.rowid = id;
            s.slot += 1;
            return Ok(BkRow::Local(id, start, start + data.total));
        }
        (id, data)
    };
    s.rowid = id;
    s.slot += 1;
    load_payload(p, VisibilityAt::Committed, data, out)?;
    Ok(BkRow::Owned(id))
}

pub fn bk_pull(
    p: &mut Pager,
    spec: &TreeSpec,
    s: &mut BkSource,
    d: &mut Decode,
    out: &mut Bytes,
) -> Result<Option<BkRow>, Error> {
    if let Some(n) = s.leaf
        && s.slot < n.count
    {
        if let Some(tk) = s.ticket
            && require_current(&p.pool, tk).is_err()
        {
            if s.snap != p.snap.id || s.cursor.schema != p.schema_epoch {
                s.leaf = None;
                s.ticket = None;
            } else {
                // Evicted while emitting destination pages: re-fetch once and detach
                // into d.aux so a tiny pool cannot thrash on the rest of this leaf.
                let Some(pos) = s.cursor.here else {
                    return Err(Error::Corrupt);
                };
                let fresh = fetch(p, pos.page, VisibilityAt::Committed, ReadHint::Scan)?;
                d.aux.clear();
                d.aux.extend_from_slice(page_view(p, fresh)?);
                s.ticket = None;
            }
        }
        if let Some(cur) = s.leaf {
            return Ok(Some(bk_table_row(p, s, cur, d, out)?));
        }
    }
    s.leaf = None;
    s.ticket = None;
    let table = node_table_tree(spec.kind);
    let at = if !s.started {
        s.started = true;
        first(p, spec, &mut s.cursor)?
    } else if s.snap == p.snap.id
        && s.cursor.schema == p.schema_epoch
        && matches!(s.cursor.at, VisibilityAt::Committed)
    {
        s.cursor.revision = p.mutation;
        advance(p, spec, &mut s.cursor, d)?
    } else {
        s.cursor = open_cursor(p, spec, VisibilityAt::Committed, Direction::Asc);
        s.snap = p.snap.id;
        let terms = spec.order.len() as u64 as u32;
        let key = if table {
            Key::Rowid(s.rowid)
        } else {
            Key::Record(&s.key, terms)
        };
        seek(p, spec, &mut s.cursor, key, BoundKind::Upper, d)?
    };
    let Some(pos) = at else {
        return Ok(None);
    };
    if table {
        let t = fetch(p, pos.page, VisibilityAt::Committed, ReadHint::Scan)?;
        let n = tr_head(page_view(p, t)?, pos.page, p.pool.geometry, spec)?;
        if !matches!(n.kind, NodeKind::TableLeaf) || pos.slot.raw >= n.count {
            return Err(Error::Corrupt);
        }
        s.leaf = Some(n);
        s.ticket = Some(t);
        s.slot = pos.slot.raw;
        // Park the cursor at the end. After the leaf drains, advance or
        // reseek from the last consumed rowid if a write intervened.
        let last = tr_last(&s.cursor)?;
        s.cursor.path[last as usize].child = n.count - 1;
        let _ = tr_set(&mut s.cursor, p, pos.page, n.count - 1, 0);
        return Ok(Some(bk_table_row(p, s, n, d, out)?));
    }
    let data = payload_at(p, spec, &s.cursor, pos)?;
    load_payload(p, VisibilityAt::Committed, data, out)?;
    s.key.clear();
    s.key.extend_from_slice(out);
    Ok(Some(BkRow::Owned(s.rowid)))
}

pub fn bk_feed_row(
    b: &mut Builder,
    p: &Pager,
    s: &BkSource,
    d: &Decode,
    row: &Bytes,
    got: BkRow,
) -> Result<Demand, Error> {
    match got {
        BkRow::Local(id, lo, hi) => {
            let page = if let Some(tk) = s.ticket {
                page_view(p, tk)?
            } else {
                &d.aux
            };
            feed(b, Feed::Cell(id, &page[lo as usize..hi as usize]))
        }
        BkRow::Owned(id) => feed(b, Feed::Cell(id, row)),
    }
}

pub const BK_WIN_BYTES: u64 = 1_048_576;

pub const BK_MAX_DEPTH: u64 = 64;

/// Bounded sequential read window over a named `.Main` file during VACUUM.
/// Avoids populating the buffer pool with source tail pages that are read once
/// and immediately truncated after commit.
#[derive(Debug)]
pub struct BkWin {
    pub enabled: bool,
    pub buf: Bytes,
    pub start: u64,
    pub count: u64,
    pub last_miss: u64,
    pub main_pages: u64,
    pub cap_pages: u64,
    pub size: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum BkPage {
    Pool(Ticket),
    Win(u64),
}

#[derive(Clone, Copy, Debug)]
pub struct BkBranch {
    pub page: u32,
    pub next: u32,
    pub count: u32,
    pub first: u32,
    pub content: u32,
    pub right: u32,
}

#[derive(Clone, Copy, Debug)]
pub enum BkLeafStep {
    Done,
    Flush,
    Overflow(i64, u64, u64, u32),
}

pub fn bk_win_new(p: &Pager, old: u64) -> BkWin {
    let size = p.pool.geometry.size;
    let enabled = matches!(p.snap.base, Base::Main)
        && matches!(p.lease.scope, LeaseScope::Named)
        && p.files.main.is_some()
        && p.pool.ceiling as u64 > 16
        && old >= 2;
    let main_pages = if enabled {
        old.min(p.snap.main_bytes / size)
    } else {
        0
    };
    let cap_pages = if enabled && main_pages >= 2 {
        (BK_WIN_BYTES / size).min(main_pages).max(1)
    } else {
        0
    };
    BkWin {
        enabled: enabled && cap_pages >= 2,
        buf: Bytes::new(),
        start: 0,
        count: 0,
        last_miss: 0,
        main_pages,
        cap_pages,
        size,
    }
}

/// Read one committed page: pool hit, then active sequential window, refilling
/// the window only on contiguous misses so isolated interior jumps stay 1-page.
pub fn bk_win_fetch(p: &mut Pager, id: PageId, win: &mut BkWin) -> Result<BkPage, Error> {
    let pg = id.raw as u64;
    if win.enabled && pg <= win.main_pages {
        if let Some(t) = resident(
            &p.pool,
            Tag {
                page: id,
                version: VersionKey::Main(p.snap.main_epoch),
            },
        ) {
            return Ok(BkPage::Pool(t));
        }
        if pg >= win.start && pg < win.start + win.count {
            return Ok(BkPage::Win((pg - win.start) * win.size));
        }
        let seq = (win.count != 0 && pg == win.start + win.count)
            || (win.last_miss != 0 && pg == win.last_miss + 1);
        if seq {
            let lock = lock_page(p.pool.geometry);
            let mut end = (pg + win.cap_pages).min(win.main_pages + 1);
            if pg < lock && end > lock {
                end = lock;
            }
            let span = end - pg;
            if span >= 2 {
                let len = span * win.size;
                if len > u64::MAX - p.bytes_read {
                    return Err(Error::ResourceLimit);
                }
                let Some(main) = p.files.main else {
                    return Err(Error::Io);
                };
                {
                    let at = (pg - 1) * win.size;
                    read_slot(main, at, len, &mut win.buf)
                }?;
                check_read_lease(p)?;
                p.bytes_read += len;
                win.start = pg;
                win.count = span;
                win.last_miss = 0;
                return Ok(BkPage::Win(0));
            }
        }
        win.last_miss = pg;
    }
    Ok(BkPage::Pool(fetch(
        p,
        id,
        VisibilityAt::Committed,
        ReadHint::Scan,
    )?))
}

/// Bulk-warm committed preimages `1..=want` into the pool before `seal` and
/// `arm_undo`, skipping if they would push live frames past the pool ceiling.
/// Without this, `seal` fetches each overwritten page's committed preimage
/// individually in reverse dirty-list order.
pub fn bk_warm_main(p: &mut Pager, want: u64, buf: &mut Bytes) -> Result<(), Error> {
    if !matches!(p.snap.base, Base::Main) || !matches!(p.lease.scope, LeaseScope::Named) || want < 4
    {
        return Ok(());
    }
    let Some(main) = p.files.main else {
        return Ok(());
    };
    let g = p.pool.geometry;
    let size = g.size;
    let limit = want.min(extent_pages(p.snap.head).min(p.snap.main_bytes / size));
    if limit < 4 {
        return Ok(());
    }
    let used = p.pool.frames.len() as u64 - p.pool.free;
    if used + limit + 8 > p.pool.ceiling as u64 {
        return Ok(());
    }
    let chunk = (BK_WIN_BYTES / size).max(1);
    let lock = lock_page(g);
    let epoch = p.snap.main_epoch;
    let mut pg = 1u64;
    while pg <= limit {
        if pg == lock {
            pg += 1;
            continue;
        }
        if resident(
            &p.pool,
            Tag {
                page: PageId { raw: pg as u32 },
                version: VersionKey::Main(epoch),
            },
        )
        .is_some()
        {
            pg += 1;
            continue;
        }
        let mut end = pg + 1;
        let stop = (limit + 1).min(pg + chunk);
        while end < stop && end != lock {
            if resident(
                &p.pool,
                Tag {
                    page: PageId { raw: end as u32 },
                    version: VersionKey::Main(epoch),
                },
            )
            .is_some()
            {
                break;
            }
            end += 1;
        }
        let span = end - pg;
        let len = span * size;
        if len > u64::MAX - p.bytes_read {
            return Err(Error::ResourceLimit);
        }
        read_slot(main, (pg - 1) * size, len, buf)?;
        check_read_lease(p)?;
        p.bytes_read += len;
        for k in 0..span {
            let slot = reserve_frame(p)?;
            let stamp = tick(&mut p.clock)?;
            let tag = Tag {
                page: PageId {
                    raw: (pg + k) as u32,
                },
                version: VersionKey::Main(epoch),
            };
            let _ = load_bytes(
                &mut p.pool,
                slot,
                tag,
                stamp,
                &buf[(k * size) as usize..((k + 1) * size) as usize],
            )?;
        }
        pg = end;
    }
    Ok(())
}

pub fn bk_drain(
    p: &mut Pager,
    b: &mut Builder,
    space: &mut BkSpace,
    first: Demand,
) -> Result<(), Error> {
    let mut d = first;
    loop {
        d = match d {
            Demand::More | Demand::Done => return Ok(()),
            Demand::Allocate(_) => feed(b, Feed::Address(bk_claim(p, space)?))?,
            Demand::Emit(id) => {
                overwrite_usable(p, id, pending_page(b))?;
                feed(b, Feed::Written)?
            }
        };
    }
}

/// Destination-leaf packing cursor and monotonic rowid tracker for `bk_rebuild_table`.
/// `has_prev` and `last_rowid` persist across leaf flushes so `last_rowid` serves
/// both as the monotonic-order bound and as the flushed leaf's divider key.
#[derive(Clone, Copy, Debug)]
pub struct BkLeafCursor {
    pub count: u64,
    pub top: u64,
    pub has_prev: bool,
    pub last_rowid: i64,
}

impl BkLeafCursor {
    /// Whether one more cell of `cell_sz` bytes and its 2-byte pointer fit in the
    /// remaining gap below `lc.top`. Caller guarantees `lc.count <= (MAX_PAGE_SIZE - 8) / 2`
    /// and `cell_sz <= MAX_PAGE_SIZE`.
    #[inline(always)]
    pub fn fits(self, cell_sz: u64) -> bool {
        8u64.wrapping_add(self.count.wrapping_add(1).wrapping_mul(2))
            .wrapping_add(cell_sz)
            <= self.top
    }
}

#[inline(always)]
pub fn bk_cell_size(raw_len: u64) -> u64 {
    if raw_len < 4 { 4 } else { raw_len }
}

/// Copy one cell of `raw_len` bytes from `src[off..]` into `dst[top..]`,
/// zero-padding up to `cell_sz`, and write its cell pointer at slot `count`.
/// Caller guarantees `cell_sz >= 4`, `raw_len <= cell_sz`,
/// `off + raw_len <= src.len()`, `top + cell_sz <= dst.len() <= MAX_PAGE_SIZE`
/// (so `top <= 65532` fits in `u16`), and `8 + (count + 1) * 2 <= top`.
#[inline(always)]
pub fn bk_leaf_put(
    dst: &mut [u8],
    count: u64,
    top: u64,
    src: &[u8],
    off: u64,
    raw_len: u64,
    cell_sz: u64,
) {
    let _ = copy_into(
        &mut dst[top as usize..top.wrapping_add(raw_len) as usize],
        &src[off as usize..off.wrapping_add(raw_len) as usize],
    );
    let mut k = raw_len;
    while k < cell_sz {
        dst[top.wrapping_add(k) as usize] = 0;
        k = k.wrapping_add(1);
    }
    store_u16_be(dst, 8u64.wrapping_add(2u64.wrapping_mul(count)), top as u16);
}

/// Copy local cells from one source `TableLeaf` slice directly into the
/// destination leaf's mutable byte slice, stopping at leaf end, destination
/// flush, or the first overflow cell. Kept out of line so `bk_rebuild_table`'s
/// owned-buffer drop paths stay outside the per-cell loop. Copies `slot` and
/// `lc` into locals for register promotion across the loop and writes them back
/// on normal exit; on error the caller exits via `?` and discards them.
#[inline(never)]
pub fn bk_copy_leaf_cells(
    page: &[u8],
    dst: &mut [u8],
    g: Geometry,
    pg_id: PageId,
    first: u64,
    content: u64,
    ncount: u32,
    slot: &mut u32,
    lc: &mut BkLeafCursor,
) -> Result<BkLeafStep, Error> {
    let u = page.len() as u64;
    let end = ncount as u64;
    if u < MIN_USABLE_SIZE
        || u > MAX_PAGE_SIZE
        || (dst.len() as u64) < u
        || dst.len() as u64 > MAX_PAGE_SIZE
        || first > u
        || content > u
        || end > u.wrapping_sub(first) / 2
        || lc.top > u
        || lc.count > u.wrapping_sub(8) / 2
    {
        return Err(Error::Corrupt);
    }
    let max_local = u.wrapping_sub(35);
    let mut s = *slot as u64;
    let mut st = *lc;
    let mut out: BkLeafStep = BkLeafStep::Done;
    while s < end {
        let off = load_u16_be(page, first.wrapping_add(2u64.wrapping_mul(s))) as u64;
        if off < content || off >= u {
            return Err(Error::Corrupt);
        }
        let (mut total, mut key_u, mut body) = (0u64, 0u64, 0u64);
        if !fast_short_leaf_cell(page, u, off, &mut total, &mut key_u, &mut body) {
            let (t, at) = varint(page, off)?;
            if t == 0 || t > 2_147_483_647 {
                return Err(Error::Corrupt);
            }
            let (k, next) = varint(page, at)?;
            total = t;
            key_u = k;
            body = next;
        }
        let rowid = key_u as i64;
        if st.has_prev && rowid <= st.last_rowid {
            return Err(Error::Corrupt);
        }
        if total <= max_local {
            if total > u.wrapping_sub(body) {
                return Err(Error::Corrupt);
            }
            let raw_len = body.wrapping_add(total).wrapping_sub(off);
            let cell_sz = bk_cell_size(raw_len);
            if !st.fits(cell_sz) {
                if st.count == 0 {
                    return Err(Error::Corrupt);
                }
                out = BkLeafStep::Flush;
                break;
            }
            st.top = st.top.wrapping_sub(cell_sz);
            bk_leaf_put(dst, st.count, st.top, page, off, raw_len, cell_sz);
            st.count = st.count.wrapping_add(1);
            st.has_prev = true;
            st.last_rowid = rowid;
            s = s.wrapping_add(1);
        } else {
            let local = local_payload_size(PayloadKind::Table, total, u);
            if local >= total || local.wrapping_add(4) > u.wrapping_sub(body) {
                return Err(Error::Corrupt);
            }
            let first_ov = node_page_ref(g, pg_id, be32(page, body.wrapping_add(local))?)?;
            out = BkLeafStep::Overflow(rowid, body, total, first_ov.raw);
            break;
        }
    }
    *slot = s as u32;
    *lc = st;
    Ok(out)
}

pub fn bk_leaf_finish(cur: &mut Bytes, count: u64, top: u64) {
    cur[0] = PAGE_LEAF_TABLE;
    store_u16_le(cur, 1, 0);
    store_u16_be(cur, 3, count as u16);
    store_u16_be(cur, 5, (if top == 65536 { 0u64 } else { top }) as u16);
    cur[7] = 0;
    let mut z = 8 + 2 * count;
    while z + 8 <= top {
        store_u64_le(cur, z, 0);
        z += 8;
    }
    while z < top {
        cur[z as usize] = 0;
        z += 1;
    }
}

pub fn bk_emit_leaf(
    p: &mut Pager,
    space: &mut BkSpace,
    b: &mut Builder,
    cur: &mut Bytes,
    u: u64,
    count: u64,
    top: u64,
    last: i64,
    branch_cap: u64,
) -> Result<(), Error> {
    bk_leaf_finish(cur, count, top);
    let leaf_id = bk_claim(p, space)?;
    overwrite_usable(p, leaf_id, &cur[..u as usize])?;
    b.bk_div.clear();
    put_varint(&mut b.bk_div, last as u64);
    bk_add(
        &mut b.levels[0],
        NodeKind::TableBranch,
        &b.bk_div,
        Some(leaf_id),
        Some(last),
    )?;
    if b.levels[0].used > 2 * branch_cap {
        b.bk_phase = BkPhase::Flush;
        let step = bk_step(b)?;
        bk_drain(p, b, space, step)?;
    };
    Ok(())
}

/// Stream one committed rowid-table tree (root >= 2) directly into packed
/// `TableLeaf` pages, copying local cells once without `Neighborhood` staging
/// or re-encoding, and reusing `Builder` only for the `TableBranch` levels.
pub fn bk_rebuild_table(
    p: &mut Pager,
    spec: &TreeSpec,
    space: &mut BkSpace,
    win: &mut BkWin,
) -> Result<u64, Error> {
    let g = p.pool.geometry;
    let size = g.size;
    let u = g.usable;
    let branch_cap = node_capacity(NodeKind::TableBranch, u, NodeSite::Child)?;
    let old = space.old;
    let root = bk_claim(p, space)?;
    let mut b = builder(root, PayloadKind::Table, g);
    b.kind = NodeKind::TableBranch;
    let mut cur = vec![0; u as usize];
    let mut lc = BkLeafCursor {
        top: u,
        count: 0,
        has_prev: false,
        last_rowid: 0,
    };
    let mut emitted = 0u64;
    let mut row = Bytes::new();
    let mut ov_buf = Bytes::new();
    let mut stack: Vec<BkBranch> = Vec::new();
    let mut visited = 0u64;
    let mut next_pg: Option<PageId> = Some(spec.root);
    loop {
        if let Some(pg_id) = next_pg {
            next_pg = None;
            if visited >= old {
                return Err(Error::Corrupt);
            }
            visited += 1;
            let loc = bk_win_fetch(p, pg_id, win)?;
            let n = {
                let page = match loc {
                    BkPage::Pool(tk) => slot_bytes(&p.pool, tk.slot),
                    BkPage::Win(off) => &win.buf[off as usize..(off + size) as usize],
                };
                tr_head(page, pg_id, g, spec)?
            };
            if matches!(n.kind, NodeKind::TableBranch) {
                let Some(right) = n.right else {
                    return Err(Error::Corrupt);
                };
                if stack.len() as u64 >= BK_MAX_DEPTH {
                    return Err(Error::Corrupt);
                }
                stack.push(BkBranch {
                    page: pg_id.raw,
                    next: 0,
                    count: n.count,
                    first: n.first,
                    content: n.content,
                    right: right.raw,
                });
                continue;
            }
            if !matches!(n.kind, NodeKind::TableLeaf) {
                return Err(Error::Corrupt);
            }
            let mut slot = 0u32;
            let first = n.first as u64;
            let content = n.content as u64;
            let ncount = n.count;
            let mut leaf_loc = loc;
            while slot < ncount {
                let step = {
                    let raw_page = match leaf_loc {
                        BkPage::Pool(tk) => slot_bytes(&p.pool, tk.slot),
                        BkPage::Win(off) => &win.buf[off as usize..(off + size) as usize],
                    };
                    let dst = &mut cur[..u as usize];
                    bk_copy_leaf_cells(
                        &raw_page[..u as usize],
                        dst,
                        g,
                        pg_id,
                        first,
                        content,
                        ncount,
                        &mut slot,
                        &mut lc,
                    )?
                };
                match step {
                    BkLeafStep::Done => break,
                    BkLeafStep::Flush => {
                        bk_emit_leaf(
                            p,
                            space,
                            &mut b,
                            &mut cur,
                            u,
                            lc.count,
                            lc.top,
                            lc.last_rowid,
                            branch_cap,
                        )?;
                        emitted += 1;
                        lc.count = 0;
                        lc.top = u;
                        if matches!(leaf_loc, BkPage::Pool(_)) {
                            leaf_loc = bk_win_fetch(p, pg_id, win)?;
                        }
                    }
                    BkLeafStep::Overflow(rowid, body, total, first_ov) => {
                        let local = local_payload_size(PayloadKind::Table, total, u);
                        let data = Payload {
                            page: pg_id,
                            off: body as u32,
                            total,
                            local: local as u32,
                            first: Some(PageId { raw: first_ov }),
                        };
                        load_payload(p, VisibilityAt::Committed, data, &mut row)?;
                        let cap = u - 4;
                        let tail = row.len() as u64 - local;
                        let need = (tail + cap - 1) / cap;
                        let first_new = bk_claim(p, space)?;
                        let mut ov_cur = first_new;
                        for i in 0..need {
                            let from = local + i * cap;
                            let take = cap.min(row.len() as u64 - from);
                            let ov_next = if i + 1 < need {
                                Some(bk_claim(p, space)?)
                            } else {
                                None
                            };
                            let link: u32 = match ov_next {
                                Some(nx) => nx.raw,
                                None => 0,
                            };
                            ov_buf.clear();
                            ov_buf.resize(u as usize, 0);
                            store_u32_be(&mut ov_buf, 0, link);
                            copy_bytes(&mut ov_buf, 4, &row, from, take);
                            overwrite_usable(p, ov_cur, &ov_buf)?;
                            if let Some(nx) = ov_next {
                                ov_cur = nx;
                            }
                        }
                        cell_body(
                            NodeKind::TableLeaf,
                            Some(rowid),
                            &row,
                            Some(first_new),
                            u,
                            &mut ov_buf,
                        )?;
                        if row.capacity() > 65_536 {
                            row = Bytes::new();
                        }
                        let raw_len = ov_buf.len() as u64;
                        let cell_sz = bk_cell_size(raw_len);
                        if cell_sz > u {
                            return Err(Error::Corrupt);
                        }
                        if lc.count > 0 && !lc.fits(cell_sz) {
                            bk_emit_leaf(
                                p,
                                space,
                                &mut b,
                                &mut cur,
                                u,
                                lc.count,
                                lc.top,
                                lc.last_rowid,
                                branch_cap,
                            )?;
                            emitted += 1;
                            lc.count = 0;
                            lc.top = u;
                        }
                        if !lc.fits(cell_sz) {
                            return Err(Error::Corrupt);
                        }
                        lc.top -= cell_sz;
                        {
                            let dst = &mut cur[..u as usize];
                            bk_leaf_put(dst, lc.count, lc.top, &ov_buf, 0, raw_len, cell_sz);
                        }
                        lc.count += 1;
                        lc.has_prev = true;
                        lc.last_rowid = rowid;
                        slot += 1;
                        if matches!(leaf_loc, BkPage::Pool(_)) && slot < ncount {
                            leaf_loc = bk_win_fetch(p, pg_id, win)?;
                        }
                    }
                }
            }
        }
        if stack.is_empty() {
            break;
        }
        let top_i = stack.len() as u64 - 1;
        let f = stack[top_i as usize];
        if f.next < f.count {
            let b_id = PageId { raw: f.page };
            let loc = bk_win_fetch(p, b_id, win)?;
            let child = {
                let page = match loc {
                    BkPage::Pool(tk) => slot_bytes(&p.pool, tk.slot),
                    BkPage::Win(off) => &win.buf[off as usize..(off + size) as usize],
                };
                let ptr = f.first as u64 + 2 * f.next as u64;
                let off = ((page[ptr as usize] as u64) << 8) | page[(ptr + 1) as usize] as u64;
                if off < f.content as u64 || off + 4 > u {
                    return Err(Error::Corrupt);
                }
                let cid = node_page_ref(g, b_id, be32(page, off)?)?;
                page_id(g, cid.raw as u64, old)?
            };
            stack[top_i as usize].next += 1;
            next_pg = Some(child);
        } else {
            let right_id = page_id(g, f.right as u64, old)?;
            let _ = stack.pop().ok_or(NotFound).ok();
            next_pg = Some(right_id);
        }
    }
    if emitted == 0 {
        bk_leaf_finish(&mut cur, lc.count, lc.top);
        overwrite_usable(p, root, &cur[..u as usize])?;
        return Ok(root.raw as u64);
    }
    if lc.count == 0 {
        return Err(Error::Corrupt);
    }
    bk_leaf_finish(&mut cur, lc.count, lc.top);
    let last_id = bk_claim(p, space)?;
    overwrite_usable(p, last_id, &cur[..u as usize])?;
    b.levels[0].left.right = Some(last_id);
    let done = feed(&mut b, Feed::Finish)?;
    bk_drain(p, &mut b, space, done)?;
    Ok(root.raw as u64)
}

/// Stream one committed tree into a fresh root at the frontier.
pub fn bk_rebuild(p: &mut Pager, spec: &TreeSpec, space: &mut BkSpace) -> Result<u64, Error> {
    let root = bk_claim(p, space)?;
    let mut src = BkSource {
        cursor: open_cursor(p, spec, VisibilityAt::Committed, Direction::Asc),
        snap: p.snap.id,
        started: false,
        rowid: 0,
        leaf: None,
        ticket: None,
        slot: 0,
        key: Bytes::new(),
    };
    let mut d = decode_new();
    let mut row = Bytes::new();
    let mut b = builder(root, bk_payload_kind(spec), p.pool.geometry);
    let mut demand: Demand = Demand::More;
    loop {
        demand = match demand {
            Demand::More => match bk_pull(p, spec, &mut src, &mut d, &mut row)? {
                Some(r) => bk_feed_row(&mut b, p, &src, &d, &row, r)?,
                None => feed(&mut b, Feed::Finish)?,
            },
            Demand::Allocate(_) => feed(&mut b, Feed::Address(bk_claim(p, space)?))?,
            Demand::Emit(id) => {
                overwrite_usable(p, id, pending_page(&b))?;
                feed(&mut b, Feed::Written)?
            }
            Demand::Done => return Ok(root.raw as u64),
        };
    }
}

/// The sqlite_schema rows (rowid, values) of the committed catalog: bounded
/// by the schema itself.
pub fn bk_schema_rows(
    p: &mut Pager,
    spec: &TreeSpec,
    ids: &mut Vec<i64>,
    rows: &mut Vec<Vec<OwnedVal>>,
) -> Result<(), Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Committed, Direction::Asc);
    let mut d = decode_new();
    let mut at = first(p, spec, &mut c)?;
    while let Some(pos) = at {
        let data = payload_at(p, spec, &c, pos)?;
        load_payload(p, VisibilityAt::Committed, data, &mut d.bytes)?;
        ids.push(place_rowid(p, spec, &c, pos)?);
        rec_fill(&d.bytes, 5, &mut d.left)?;
        let mut vals: Vec<OwnedVal> = Vec::new();
        for i in 0..5u64 {
            let bytes = &d.bytes;
            let v = match rec_val(bytes, &d.left, i)? {
                Val::Null => OwnedVal::Null,
                Val::Int(x) => OwnedVal::Int(x),
                Val::Real(x) => OwnedVal::Real(x),
                Val::Text { off, len } => OwnedVal::Text(
                    bytes[off as u64 as usize..(off as u64 + len as u64) as usize].to_vec(),
                ),
                Val::Blob { off, len } => OwnedVal::Blob(
                    bytes[off as u64 as usize..(off as u64 + len as u64) as usize].to_vec(),
                ),
                _ => return Err(Error::Corrupt),
            };
            vals.push(v);
        }
        rows.push(vals);
        at = advance(p, spec, &mut c, &mut d)?;
    }
    Ok(())
}

/// The relocated rootpage of a schema row: every positive root must be one of
/// the catalog's trees.
pub fn bk_relocate(old: i64, cat: &Catalog, roots: &[u64]) -> Result<i64, Error> {
    if old == 0 {
        return Ok(0);
    }
    if old < 0 {
        return Err(Error::Corrupt);
    }
    for ti in 1..cat.trees.len() as u64 {
        if cat.trees[ti as usize].root.raw as u64 == old as u64 {
            return Ok(roots[ti as usize] as i64);
        }
    }
    Err(Error::Unsupported)
}

pub fn bk_compact(p: &mut Pager, cat: &Catalog, settings: Settings) -> Result<(), Error> {
    let mut ids: Vec<i64> = Vec::new();
    let mut rows: Vec<Vec<OwnedVal>> = Vec::new();
    bk_schema_rows(p, &cat.trees[0], &mut ids, &mut rows)?;
    begin(p, Transaction::Explicit)?;
    // A virtual (never written) database gets its real page 1 first.
    materialize_first(p)?;
    let old = page_count(p);
    let mut space = BkSpace {
        next: 2,
        old,
        high: 1,
    };
    let mut win = bk_win_new(p, old);
    let result: Result<_, Error> = (|| {
        let mut roots: Vec<u64> = vec![1];
        for ti in 1..cat.trees.len() as u64 {
            let spec = &cat.trees[ti as usize];
            let next_root = if node_table_tree(spec.kind) && spec.root.raw >= 2 {
                bk_rebuild_table(p, spec, &mut space, &mut win)?
            } else {
                bk_rebuild(p, spec, &mut space)?
            };
            roots.push(next_root);
        }
        let mut b = builder(pg_of(1)?, PayloadKind::Table, p.pool.geometry);
        let mut row = Bytes::new();
        let mut j = 0u64;
        let mut input: Feed<'_> = Feed::Finish;
        loop {
            if j < rows.len() as u64 && matches!(input, Feed::Finish) {
                match &rows[j as usize][3] {
                    OwnedVal::Int(old) => {
                        rows[j as usize][3] = OwnedVal::Int(bk_relocate(*old, cat, &roots)?);
                    }
                    OwnedVal::Null => {}
                    _ => return Err(Error::Corrupt),
                }
                put_record(&rows[j as usize], ids[j as usize], &[], &mut row)?;
                input = Feed::Cell(ids[j as usize], &row);
                j += 1;
            }
            match feed(&mut b, input)? {
                Demand::More => {
                    input = Feed::Finish;
                }
                Demand::Allocate(_) => {
                    input = Feed::Address(bk_claim(p, &mut space)?);
                }
                Demand::Emit(id) => {
                    overwrite_usable(p, id, pending_page(&b))?;
                    input = Feed::Written;
                }
                Demand::Done => break,
            }
        }
        set_extent(p, space.high)?;
        let mut h = header(p);
        h.freelist_trunk = 0;
        h.freelist_pages = 0;
        h.schema_cookie = h.schema_cookie.wrapping_add(1);
        edit_header(p, h)?;
        if win.enabled {
            let q = UJ_SECTOR_BYTES / p.pool.geometry.size;
            let aligned = ((space.high + q - 1) / q) * q;
            bk_warm_main(p, old.min(aligned), &mut win.buf)?;
            win.buf.clear();
            if !matches!(p.snap.base, Base::Wal(_))
                && matches!(p.lease.scope, LeaseScope::Named)
                && p.io.batch.capacity() < win.buf.capacity()
            {
                p.io.batch = win.buf;
            }
        }
        let mut quiet = settings;
        quiet.threshold = 0;
        match seal(p)? {
            Some(batch) => publish(p, batch, quiet)?,
            None => return Err(Error::Corrupt),
        }
        p.io.batch = Bytes::new();
        if matches!(p.snap.base, Base::Wal(_)) {
            // The compacted database is already durably published; a contended or
            // failed post-commit checkpoint must never turn VACUUM into an error.
            let _ = match 'try_1: {
                let _ = match checkpoint(p, Checkpoint::Truncate) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(e) => {
                    let _ = e;
                    false
                }
            };
        };
        Ok(())
    })();
    if result.is_err() {
        p.io.batch = Bytes::new();
    }
    result
}

pub fn pg_of(n: u32) -> Result<PageId, Error> {
    if n == 0 {
        return Err(Error::Corrupt);
    }
    Ok(PageId { raw: n })
}

/// VACUUM MAIN, exclusive and outside a transaction: rebuild every tree from
/// Committed into a fresh compact address space (lock page skipped), Overwrite
/// for each emitted page, relocate roots with their catalog rows, empty the
/// freelist, bump the schema cookie once, publish, and in WAL mode
/// checkpoint(.Truncate) once. Rollback mode never checkpoints.
pub fn compact_main(
    p: &mut Pager,
    cat: &Catalog,
    settings: Settings,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let _ = tmp;
    let _ = work.affected;
    let can_write = matches!(p.lease.access, Access::Exclusive)
        || (matches!(p.lease.access, Access::SharedWriter) && p.tx_write_lock);
    if in_transaction(p) || !matches!(p.phase, Phase::Snapshot) || !can_write {
        return Err(Error::Transaction);
    }
    if cat.trees.is_empty()
        || !matches!(cat.trees[0].kind, TreeKind::Schema)
        || cat.trees[0].root.raw != 1
    {
        return Err(Error::Corrupt);
    }
    // Catalog ids are valid only at the epoch they were read.
    if cat.epoch != p.schema_epoch {
        return Err(Error::Corrupt);
    }
    check_lease(p)?;
    let ran = bk_compact(p, cat, settings);
    match ran {
        Ok(_) => Ok(()),
        Err(e) => {
            if in_transaction(p) && !matches!(p.phase, Phase::Poisoned) {
                let _ = abort(p).ok();
            }
            Err(e)
        }
    }
}
