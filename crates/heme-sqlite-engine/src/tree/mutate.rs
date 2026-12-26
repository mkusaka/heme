use crate::*;

#[inline]
pub fn tr_cell_local(
    kind: NodeKind,
    rowid: Option<i64>,
    total: u64,
    usable: u64,
) -> Result<u64, Error> {
    if total == 0 || total > 2_147_483_647 || matches!(kind, NodeKind::TableBranch) {
        return Err(Error::Corrupt);
    }
    if matches!(kind, NodeKind::TableLeaf) && rowid.is_none() {
        return Err(Error::Corrupt);
    }
    let pk = if matches!(kind, NodeKind::TableLeaf) {
        PayloadKind::Table
    } else {
        PayloadKind::Index
    };
    Ok(local_payload_size(pk, total, usable))
}

#[inline]
pub fn tr_cell_body_local(
    kind: NodeKind,
    rowid: Option<i64>,
    payload: &[u8],
    local: u64,
    first: Option<PageId>,
    out: &mut Bytes,
) -> Result<(), Error> {
    out.clear();
    put_varint(out, payload.len() as u64);
    if matches!(kind, NodeKind::TableLeaf) {
        let Some(r) = rowid else {
            return Err(Error::Corrupt);
        };
        put_varint(out, r as u64);
    }
    out.extend_from_slice(&payload[..local as usize]);
    if local < payload.len() as u64 {
        let Some(f) = first else {
            return Err(Error::Corrupt);
        };
        push_be32(out, f.raw);
    } else if first.is_some() {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// The canonical cell body (no child prefix) for one payload: its length, the rowid on a
/// table leaf, the local prefix and, when it overflows, the first overflow link.
pub fn cell_body(
    kind: NodeKind,
    rowid: Option<i64>,
    payload: &[u8],
    first: Option<PageId>,
    usable: u64,
    out: &mut Bytes,
) -> Result<(), Error> {
    out.clear();
    let local = tr_cell_local(kind, rowid, payload.len() as u64, usable)?;
    tr_cell_body_local(kind, rowid, payload, local, first, out)
}

/// Write the overflow tail of payload (if any) and its cell body into out.
pub fn tr_stage(
    p: &mut Pager,
    spec: &TreeSpec,
    kind: NodeKind,
    rowid: Option<i64>,
    payload: &[u8],
    out: &mut Bytes,
) -> Result<Option<Chain>, Error> {
    let usable = p.pool.geometry.usable;
    let local = tr_cell_local(kind, rowid, payload.len() as u64, usable)?;
    if local == payload.len() as u64 {
        tr_cell_body_local(kind, rowid, payload, local, None, out)?;
        return Ok(None);
    }
    let chain = write_chain(p, spec, &payload[local as usize..payload.len()])?;
    let staged = tr_cell_body_local(kind, rowid, payload, local, Some(chain.first), out);
    match staged {
        Ok(_) => {}
        Err(e) => {
            abort_chain(p, chain);
            return Err(e);
        }
    }
    Ok(Some(chain))
}

/// Retire the overflow chain of the cell at (id, slot), if it has one.
pub fn tr_retire(
    p: &mut Pager,
    spec: &TreeSpec,
    id: PageId,
    n: Node,
    slot: u32,
) -> Result<(), Error> {
    let (_, data) = tr_cell(p, VisibilityAt::Current, id, n, slot)?;
    let Some(d) = data else {
        return Ok(());
    };
    let pos = Place {
        page: id,
        slot: CellId { raw: slot },
        side: Side::At,
        height: 0,
        revision: p.mutation,
    };
    match take_chain(p, spec, pos, d)? {
        Some(chain) => free_chain(p, chain),
        None => Ok(()),
    }
}

pub fn tr_leaf_kind(spec: &TreeSpec) -> NodeKind {
    if node_table_tree(spec.kind) {
        NodeKind::TableLeaf
    } else {
        NodeKind::IndexLeaf
    }
}

/// A statement-local proof of the largest rowid and its leaf. Rebuild
/// the path after every split or ordinary edit; never retain a page view.
#[derive(Clone, Copy, Debug)]
pub struct RightEdge {
    pub page: PageId,
    pub initial: u32,
    pub count: u32,
    pub last: Option<i64>,
    pub revision: Epoch,
    pub ticket: Option<Ticket>,
}

pub fn tr_right(
    p: &mut Pager,
    spec: &TreeSpec,
    image: &mut Bytes,
    tmp: &mut TreeWork,
) -> Result<RightEdge, Error> {
    tr_right_mode(p, spec, image, tmp, true)
}

/// Descend to the rightmost leaf while copying only its 8-byte B-tree header
/// (unless it is page 1) so `tr_append_now`'s clean bump avoids a 4 KiB copy.
pub fn tr_right_lazy(
    p: &mut Pager,
    spec: &TreeSpec,
    image: &mut Bytes,
    tmp: &mut TreeWork,
) -> Result<RightEdge, Error> {
    tr_right_mode(p, spec, image, tmp, false)
}

pub fn tr_right_mode(
    p: &mut Pager,
    spec: &TreeSpec,
    image: &mut Bytes,
    tmp: &mut TreeWork,
    copy_image: bool,
) -> Result<RightEdge, Error> {
    require_edit(p)?;
    if !matches!(spec.kind, TreeKind::Rowids(_)) || spec.root.raw < 2 {
        return Err(Error::Corrupt);
    }
    tmp.path.clear();
    tmp.pending_replace = None;
    let mut id = spec.root;
    loop {
        if tmp.path.len() as u64 >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        let n = tr_node(p, spec, VisibilityAt::Current, id)?;
        tmp.path.push(Step {
            page: id,
            child: n.count,
        });
        if matches!(n.kind, NodeKind::TableLeaf) {
            let mut last: Option<i64> = None;
            if n.count != 0 {
                let (cell, _) = tr_cell(p, VisibilityAt::Current, id, n, n.count - 1)?;
                if cell.rowid.is_none() {
                    return Err(Error::Corrupt);
                }
                last = cell.rowid;
            }
            let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
            image.clear();
            let pv = page_view(p, t)?;
            let take = if copy_image || id.raw == 1 {
                p.pool.geometry.usable
            } else {
                8
            };
            if (pv.len() as u64) < take {
                return Err(Error::Corrupt);
            }
            image.extend_from_slice(&pv[..take as usize]);
            return Ok(RightEdge {
                page: id,
                initial: n.count,
                count: n.count,
                last,
                revision: p.mutation,
                ticket: Some(t),
            });
        }
        let Some(right) = n.right else {
            return Err(Error::Corrupt);
        };
        id = right;
    }
}

/// Only the VALUES loop sees an unfinished image. Install it before
/// another lookup, split, ordinary edit, or successful statement end.
pub fn tr_flush_right(p: &mut Pager, edge: RightEdge, image: &Bytes) -> Result<(), Error> {
    if edge.revision != p.mutation {
        return Err(Error::Corrupt);
    }
    if edge.initial == edge.count {
        return Ok(());
    }
    bk_write(p, edge.page, WriteCause::Existing, image)
}

/// Cold path of `tr_append_now_in_place` for page-1 or fragmented rightmost leaves.
#[cold]
pub fn tr_append_now_slow(
    p: &mut Pager,
    edge: &mut RightEdge,
    id: i64,
    payload: &[u8],
    usable: u64,
    count: u32,
    image: &mut Bytes,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    if (image.len() as u64) < usable {
        let tk = match edge.ticket {
            Some(t) => {
                if tr_ticket_live(p, t, edge.page) {
                    t
                } else {
                    fetch(p, edge.page, VisibilityAt::Current, ReadHint::Seek)?
                }
            }
            None => fetch(p, edge.page, VisibilityAt::Current, ReadHint::Seek)?,
        };
        let pv = page_view(p, tk)?;
        if (pv.len() as u64) < usable {
            return Err(Error::Corrupt);
        }
        image.clear();
        image.extend_from_slice(&pv[..usable as usize]);
    }
    cell_body(
        NodeKind::TableLeaf,
        Some(id),
        payload,
        None,
        usable,
        &mut tmp.cell,
    )?;
    if !ne_insert_image(
        image,
        0,
        usable,
        NodeKind::TableLeaf,
        edge.count as u64,
        &tmp.cell,
    )? {
        return Ok(false);
    }
    let result: Result<_, Error> = (|| {
        bk_write(p, edge.page, WriteCause::Existing, image)?;
        edge.initial = count;
        edge.count = count;
        edge.last = Some(id);
        edge.revision = p.mutation;
        edge.ticket = None;
        Ok(true)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Append one local cell at the right edge and install the leaf at once.
/// A full leaf returns .None with nothing written (the caller reloads image
/// via tr_right before splitting). Clean bumps write directly to the slab and
/// update only image's header and pointer; fragmented leaves keep image exact.
#[inline(always)]
pub fn tr_stamp_private(p: &mut Pager, id: PageId) -> Result<Epoch, Error> {
    let _ = tick(&mut p.clock)?;
    let stamp = tick(&mut p.clock)?;
    seq_cache_touch(&mut p.edits.seq, id);
    Ok(stamp)
}

/// Cold slab-edit path when `at` cannot be patched directly in a claimed
/// private slot; reuses `ticket` via `writable_known` when pinned.
#[cold]
pub fn tr_edit_slow(
    p: &mut Pager,
    at: PageId,
    ticket: Option<Ticket>,
    op: SlabOp,
    data: &[u8],
) -> Result<Ticket, Error> {
    tr_maybe_materialize(p)?;
    let permit = permit_page(p, at, WriteCause::Existing)?;
    let before_heads = p.edits.heads.count;
    let count_changes = at.raw != 1
        && p.edits.levels.len() == 1
        && matches!(
            op,
            SlabOp::Append(..) | SlabOp::Remove(..) | SlabOp::InsertGap(..)
        );
    let w = match ticket {
        Some(t) => writable_known(p, permit, t)?,
        None => writable(p, permit)?,
    };
    let wv = w.version;
    let out = edit_slab_page(p, w, at, op, data)?;
    if count_changes && p.edits.heads.count == before_heads + 1 {
        set_proven_changed(p, at, wv);
    }
    Ok(out)
}

pub fn tr_append_now_in_place(
    p: &mut Pager,
    edge: &mut RightEdge,
    id: i64,
    payload: &[u8],
    image: &mut Bytes,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    if edge.revision != p.mutation || matches!(edge.last, Some(k) if id <= k) {
        return Err(Error::Corrupt);
    }
    let usable = p.pool.geometry.usable;
    let total = payload.len() as u64;
    let ilen = image.len() as u64;
    let have_full = ilen >= usable;
    if usable < 35
        || usable > MAX_PAGE_SIZE
        || edge.count > 32768
        || total == 0
        || total > usable.wrapping_sub(35)
        || (!have_full && ilen != 8)
    {
        return Err(Error::Corrupt);
    }
    let cell_len = cell_src_len(CellSrc::Leaf(id), payload);
    let nbyte = cell_len.max(4);
    let gap = 8u64.wrapping_add(2u64.wrapping_mul(edge.count as u64));
    // 8-byte leaf header: bytes 1..=2 = freeblock head, 5..=6 = content top, 7 = fragmented bytes.
    let hdr8 = load_u64_be(image, 0);
    let raw_top = (hdr8 >> 8) & 0xffff;
    let top = if raw_top != 0 {
        raw_top
    } else if usable == MAX_PAGE_SIZE {
        MAX_PAGE_SIZE
    } else {
        return Err(Error::Corrupt);
    };
    if top > usable {
        return Err(Error::Corrupt);
    }
    let count = edge.count.wrapping_add(1);
    if edge.page.raw != 1 && (hdr8 & 0x00ff_ff00_0000_00ff) == 0 {
        if nbyte > top || gap.wrapping_add(2) > top.wrapping_sub(nbyte) {
            return Ok(false);
        }
        let at = top.wrapping_sub(nbyte);
        let result: Result<_, Error> = (|| {
            let count_u64 = count as u64;
            let next_t = if let Some(t) = edge.ticket {
                let fast_s = private_known_slot(p, edge.page, t);
                if fast_s >= 0 {
                    let sidx = fast_s as u64;
                    let stamp = tr_stamp_private(p, edge.page)?;
                    slab_append_leaf_sized(
                        &mut p.pool.slabs[sidx as usize],
                        0,
                        0,
                        usable,
                        at,
                        gap,
                        count_u64,
                        id,
                        payload,
                        cell_len,
                        nbyte,
                    )?;
                    commit_private_slot(p, sidx, t, stamp)?
                } else {
                    tr_edit_slow(
                        p,
                        edge.page,
                        Some(t),
                        SlabOp::Append(at, gap, count_u64, id),
                        payload,
                    )?
                }
            } else {
                tr_edit_slow(
                    p,
                    edge.page,
                    None,
                    SlabOp::Append(at, gap, count_u64, id),
                    payload,
                )?
            };
            let hdr = ((count_u64 << 16) | at) as u32;
            if have_full {
                store_u16_be(image, gap, at as u16);
            }
            store_u32_be(image, 3, hdr);
            edge.initial = count;
            edge.count = count;
            edge.last = Some(id);
            edge.revision = next_t.content;
            edge.ticket = Some(next_t);
            Ok(true)
        })();
        if result.is_err() {
            p.phase = Phase::Poisoned;
        }
        return result;
    }
    tr_append_now_slow(p, edge, id, payload, usable, count, image, tmp)
}

#[inline]
pub fn tr_append_now(
    p: &mut Pager,
    edge: RightEdge,
    id: i64,
    payload: &[u8],
    image: &mut Bytes,
    tmp: &mut TreeWork,
) -> Result<Option<RightEdge>, Error> {
    let mut cur = edge;
    if tr_append_now_in_place(p, &mut cur, id, payload, image, tmp)? {
        Ok(Some(cur))
    } else {
        Ok(None)
    }
}

/// Only local cells reach this path. On a full rightmost child the old
/// leaf stays in place: promote its maximum and grow a fresh right child.
pub fn tr_append(
    p: &mut Pager,
    spec: &TreeSpec,
    edge: RightEdge,
    id: i64,
    payload: &[u8],
    image: &mut Bytes,
    tmp: &mut TreeWork,
) -> Result<Option<RightEdge>, Error> {
    if edge.revision != p.mutation || matches!(edge.last, Some(k) if id <= k) {
        return Err(Error::Corrupt);
    }
    cell_body(
        NodeKind::TableLeaf,
        Some(id),
        payload,
        None,
        p.pool.geometry.usable,
        &mut tmp.cell,
    )?;
    let result: Result<_, Error> = (|| {
        if ne_insert_image(
            image,
            0,
            p.pool.geometry.usable,
            NodeKind::TableLeaf,
            edge.count as u64,
            &tmp.cell,
        )? {
            return Ok(Some(RightEdge {
                page: edge.page,
                initial: edge.initial,
                count: edge.count + 1,
                last: Some(id),
                revision: p.mutation,
                ticket: edge.ticket,
            }));
        }
        tr_flush_right(p, edge, image)?;
        // While the whole tree fits a single sibling neighborhood, keep
        // distributing the initial root split across it. This avoids
        // stranding a half-empty first leaf when the right edge takes off.
        let depth = tmp.path.len() as u64 - 1;
        if depth == 0 || (depth == 1 && tmp.path[0].child < 3) {
            tr_add_group(p, spec, edge.page, edge.count, Some(id), tmp)?;
            balance(p, spec, depth as u32, None, tmp)?;
        } else {
            bl_grow_right(p, spec, edge, id, tmp)?;
        }
        Ok(None)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

#[derive(Clone, Copy, Debug)]
pub enum LandedCell {
    Miss,
    Hit,
    RowidCell {
        has_overflow: bool,
        begin: u32,
        end: u32,
    },
}

/// Epoch-stamped landing hint carried from a single probe directly into
/// `change_cell_at` while `TreeWork.path` holds the matching route.
#[derive(Debug)]
pub struct ChangeHint {
    pub tree: TreeId,
    pub root: PageId,
    pub is_rowid: bool,
    pub landed: LandedCell,
    pub rowid: i64,
    pub page: PageId,
    pub slot: u32,
    pub depth: u32,
    pub node: Node,
    pub ticket: Ticket,
    pub mutation: Epoch,
    pub schema: Epoch,
    pub snap: Epoch,
    pub lease: Epoch,
    pub levels: u64,
}

#[inline]
pub fn tr_rowid_miss_hint(
    p: &Pager,
    spec: &TreeSpec,
    rowid: i64,
    node: Node,
    ticket: Ticket,
    path: &[Step],
) -> Option<ChangeHint> {
    if !p.fast_paths || path.is_empty() || !matches!(node.kind, NodeKind::TableLeaf) {
        return None;
    }
    let depth = path.len() as u64 - 1;
    let top = path[depth as usize];
    Some(ChangeHint {
        tree: spec.id,
        root: spec.root,
        is_rowid: true,
        landed: LandedCell::Miss,
        rowid,
        page: top.page,
        slot: top.child,
        depth: depth as u32,
        node,
        ticket,
        mutation: p.mutation,
        schema: p.schema_epoch,
        snap: p.snap.id,
        lease: p.lease.id,
        levels: p.edits.levels.len() as u64,
    })
}

#[inline]
pub fn tr_rowid_hit_hint(
    p: &Pager,
    spec: &TreeSpec,
    rowid: i64,
    node: Node,
    ticket: Ticket,
    data: Payload,
    cell: LocalCell,
    path: &[Step],
) -> Option<ChangeHint> {
    if !p.fast_paths || path.is_empty() {
        return None;
    }
    let depth = path.len() as u64 - 1;
    let top = path[depth as usize];
    Some(ChangeHint {
        tree: spec.id,
        root: spec.root,
        is_rowid: true,
        landed: LandedCell::RowidCell {
            has_overflow: data.first.is_some(),
            begin: cell.begin,
            end: cell.end,
        },
        rowid,
        page: top.page,
        slot: top.child,
        depth: depth as u32,
        node,
        ticket,
        mutation: p.mutation,
        schema: p.schema_epoch,
        snap: p.snap.id,
        lease: p.lease.id,
        levels: p.edits.levels.len() as u64,
    })
}

#[inline]
pub fn tr_record_hint_of(
    p: &Pager,
    spec: &TreeSpec,
    hit: bool,
    node: Node,
    ticket: Ticket,
    path: &[Step],
) -> Option<ChangeHint> {
    if !p.fast_paths || path.is_empty() || (!hit && !tr_leaf(node.kind)) {
        return None;
    }
    let depth = path.len() as u64 - 1;
    let top = path[depth as usize];
    Some(ChangeHint {
        tree: spec.id,
        root: spec.root,
        is_rowid: false,
        landed: if hit {
            LandedCell::Hit
        } else {
            LandedCell::Miss
        },
        rowid: 0,
        page: top.page,
        slot: top.child,
        depth: depth as u32,
        node,
        ticket,
        mutation: p.mutation,
        schema: p.schema_epoch,
        snap: p.snap.id,
        lease: p.lease.id,
        levels: p.edits.levels.len() as u64,
    })
}

#[inline]
pub fn tr_ticket_live(p: &Pager, t: Ticket, page: PageId) -> bool {
    let s = t.slot.raw as u64;
    if s >= p.pool.frames.len() as u64 {
        return false;
    }
    let Some(f) = p.pool.frames[s as usize] else {
        return false;
    };
    f.incarnation.raw == t.incarnation.raw
        && f.content.raw == t.content.raw
        && f.tag.page.raw == page.raw
        && tr_tag_eq(f.tag, t.tag)
}

#[inline]
pub fn tr_hint_ok(p: &Pager, spec: &TreeSpec, key: Key<'_>, h: &ChangeHint, path: &[Step]) -> bool {
    if !p.fast_paths || h.tree != spec.id || h.root != spec.root {
        return false;
    }
    if h.mutation != p.mutation
        || h.schema != p.schema_epoch
        || h.snap != p.snap.id
        || h.lease != p.lease.id
        || h.levels != p.edits.levels.len() as u64
    {
        return false;
    }
    match h.landed {
        LandedCell::Miss => {
            if !tr_leaf(h.node.kind) || h.slot > h.node.count {
                return false;
            }
        }
        LandedCell::Hit => {
            if h.slot >= h.node.count {
                return false;
            }
        }
        LandedCell::RowidCell { begin, end, .. } => {
            if !h.is_rowid || h.slot >= h.node.count || end < begin {
                return false;
            }
        }
    }
    let depth = h.depth as u64;
    if path.len() as u64 != depth + 1 || path[0].page != spec.root {
        return false;
    }
    let top = path[depth as usize];
    if top.page != h.page || top.child != h.slot {
        return false;
    }
    match key {
        Key::Rowid(r) => h.is_rowid && h.rowid == r,
        Key::Record(_, _) => !h.is_rowid,
    }
}

/// Add, remove or replace one cell by its full physical key. Presence is proved
/// first: Add of a present key, Remove or Replace of an absent one is Corrupt.
pub fn change_cell(
    p: &mut Pager,
    spec: &TreeSpec,
    change: Change<'_>,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    require_edit(p)?;
    tmp.pending_replace = None;
    let key = match change {
        Change::Add(k, _) => k,
        Change::Remove(k) => k,
        Change::Replace(k, _) => k,
    };
    tr_key_fits(spec, key)?;
    if let Key::Record(_, terms) = key
        && terms as u64 != spec.order.len() as u64
    {
        return Err(Error::Corrupt);
    }
    let (landed, ln, lt) = match key {
        Key::Rowid(r) => {
            let (found, n, t) = tr_rowid_hit(p, spec, r, &mut tmp.path)?;
            match found {
                Some((d, c)) => (
                    LandedCell::RowidCell {
                        has_overflow: d.first.is_some(),
                        begin: c.begin,
                        end: c.end,
                    },
                    n,
                    t,
                ),
                None => (LandedCell::Miss, n, t),
            }
        }
        Key::Record(right, terms) => {
            let (h, n, t) = tr_find_record(p, spec, right, terms, tmp)?;
            (if h { LandedCell::Hit } else { LandedCell::Miss }, n, t)
        }
    };
    change_cell_landed(p, spec, change, key, landed, ln, lt, tmp)
}

/// `change_cell` reusing an epoch-validated landing hint when `tmp.path` and the
/// pager epochs still match; falls back to a full descent otherwise.
pub fn change_cell_at(
    p: &mut Pager,
    spec: &TreeSpec,
    change: Change<'_>,
    h: &ChangeHint,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    require_edit(p)?;
    tmp.pending_replace = None;
    let key = match change {
        Change::Add(k, _) => k,
        Change::Remove(k) => k,
        Change::Replace(k, _) => k,
    };
    tr_key_fits(spec, key)?;
    if let Key::Record(_, terms) = key
        && terms as u64 != spec.order.len() as u64
    {
        return Err(Error::Corrupt);
    }
    if tr_hint_ok(p, spec, key, h, &tmp.path) {
        let live_t = if tr_ticket_live(p, h.ticket, h.page) {
            h.ticket
        } else {
            fetch(p, h.page, VisibilityAt::Current, ReadHint::Seek)?
        };
        change_cell_landed(p, spec, change, key, h.landed, h.node, live_t, tmp)?;
        return Ok(());
    }
    change_cell(p, spec, change, tmp)
}

pub fn change_cell_landed(
    p: &mut Pager,
    spec: &TreeSpec,
    change: Change<'_>,
    key: Key<'_>,
    landed: LandedCell,
    ln: Node,
    lt: Ticket,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let rowid = match key {
        Key::Rowid(r) => Some(r),
        Key::Record(_, _) => None,
    };
    let hit = !matches!(landed, LandedCell::Miss);
    // A failure after the first page, chain or freelist edit is close-only.
    let mut editing = false;
    let result: Result<_, Error> = (|| {
        let depth = tmp.path.len() as u64 - 1;
        let at = tmp.path[depth as usize].page;
        let slot = tmp.path[depth as usize].child;
        match change {
            Change::Add(_, payload) => {
                if hit {
                    return Err(Error::Corrupt);
                }
                if p.fast_paths
                    && let Some(r) = rowid
                    && matches!(ln.kind, NodeKind::TableLeaf)
                {
                    let usable = p.pool.geometry.usable;
                    if usable >= 35
                        && !payload.is_empty()
                        && payload.len() <= 2_147_483_647
                        && (payload.len() as u64) <= usable - 35
                    {
                        editing = true;
                        if tr_local_leaf(
                            p,
                            spec,
                            at,
                            lt,
                            ln,
                            LocalEdit::Insert(slot),
                            r,
                            payload,
                            tmp,
                        )? {
                            return Ok(());
                        }
                        cell_body(
                            NodeKind::TableLeaf,
                            Some(r),
                            payload,
                            None,
                            usable,
                            &mut tmp.cell,
                        )?;
                        tr_add_group(p, spec, at, slot, Some(r), tmp)?;
                        balance(p, spec, depth as u32, None, tmp)?;
                        return Ok(());
                    }
                }
                if p.fast_paths && rowid.is_none() && matches!(ln.kind, NodeKind::IndexLeaf) {
                    let max_local = tr_index_max_local(p.pool.geometry);
                    if !payload.is_empty() && (payload.len() as u64) <= max_local {
                        editing = true;
                        if tr_local_index_add(p, spec, at, lt, ln, slot, payload, tmp)? {
                            return Ok(());
                        }
                        tr_add_group(p, spec, at, slot, None, tmp)?;
                        balance(p, spec, depth as u32, None, tmp)?;
                        return Ok(());
                    }
                }
                let kind = tr_leaf_kind(spec);
                // tr_stage aborts its own chain; editing starts once it is staged.
                let staged = tr_stage(p, spec, kind, rowid, payload, &mut tmp.cell)?;
                editing = true;
                let local = if staged.is_none() {
                    tr_local_node(p, spec, at, lt, ln, LocalEdit::Insert(slot), tmp)
                } else {
                    tr_local(p, spec, at, LocalEdit::Insert(slot), tmp)
                };
                let (done, staged) = tr_or_abort(p, staged, local)?;
                if done {
                    tr_finish(p, staged, at, slot)?;
                    return Ok(());
                }
                let ready = tr_add_group(p, spec, at, slot, rowid, tmp);
                let (_, staged) = tr_or_abort(p, staged, ready)?;
                balance(p, spec, depth as u32, staged, tmp)
            }
            Change::Remove(_) => {
                if !hit {
                    return Err(Error::Corrupt);
                }
                let pinned = match landed {
                    LandedCell::RowidCell {
                        has_overflow,
                        begin,
                        end,
                    } => {
                        if !has_overflow {
                            Some((lt, ln, Some((begin, end))))
                        } else {
                            None
                        }
                    }
                    _ => Some((lt, ln, None)),
                };
                tr_remove_hit(p, spec, pinned, tmp)
            }
            Change::Replace(_, payload) => {
                if !hit {
                    return Err(Error::Corrupt);
                }
                if matches!(ln.kind, NodeKind::TableBranch) {
                    return Err(Error::Corrupt);
                }
                if p.fast_paths
                    && let Some(r) = rowid
                    && matches!(ln.kind, NodeKind::TableLeaf)
                    && let LandedCell::RowidCell {
                        has_overflow,
                        begin,
                        end,
                    } = landed
                    && !has_overflow
                {
                    let usable = p.pool.geometry.usable;
                    if usable >= 35
                        && !payload.is_empty()
                        && payload.len() <= 2_147_483_647
                        && (payload.len() as u64) <= usable - 35
                    {
                        editing = true;
                        let mut next_t: Option<Ticket> = None;
                        if tr_local_leaf_swap(
                            p,
                            spec,
                            at,
                            lt,
                            ln,
                            slot,
                            begin as u64,
                            (end - begin) as u64,
                            r,
                            payload,
                            tmp,
                            &mut next_t,
                        )? {
                            return Ok(());
                        }
                        cell_body(
                            NodeKind::TableLeaf,
                            Some(r),
                            payload,
                            None,
                            usable,
                            &mut tmp.cell,
                        )?;
                        tr_regroup(p, spec, at, slot, Some(r), tmp)?;
                        balance(p, spec, depth as u32, None, tmp)?;
                        return Ok(());
                    }
                }
                let kind = if tr_leaf(ln.kind) {
                    ln.kind
                } else {
                    NodeKind::IndexLeaf
                };
                let staged = tr_stage(p, spec, kind, rowid, payload, &mut tmp.cell)?;
                editing = true;
                if tr_leaf(ln.kind) {
                    let local = if staged.is_none() {
                        tr_replace_local_at(p, spec, at, lt, ln, slot, tmp)
                    } else {
                        tr_replace_local(p, spec, at, ln, slot, tmp)
                    };
                    let (done, staged) = tr_or_abort(p, staged, local)?;
                    if done {
                        tr_finish(p, staged, at, slot)?;
                        return Ok(());
                    }
                    let ready = tr_regroup(p, spec, at, slot, rowid, tmp);
                    let (_, staged) = tr_or_abort(p, staged, ready)?;
                    balance(p, spec, depth as u32, staged, tmp)?;
                    return Ok(());
                }
                let ready = tr_replace_group(p, spec, at, ln, slot, rowid, tmp);
                let (_, staged) = tr_or_abort(p, staged, ready)?;
                balance(p, spec, depth as u32, staged, tmp)
            }
        }
    })();
    if result.is_err() && editing {
        p.phase = Phase::Poisoned;
    }
    result
}

pub fn tr_or_abort<T>(
    p: &mut Pager,
    staged: Option<Chain>,
    res: Result<T, Error>,
) -> Result<(T, Option<Chain>), Error> {
    match res {
        Ok(v) => Ok((v, staged)),
        Err(e) => {
            tr_abort(p, staged);
            Err(e)
        }
    }
}

/// Remove the present cell tr_find left at the end of tmp.path.
pub fn tr_remove_hit(
    p: &mut Pager,
    spec: &TreeSpec,
    pinned: Option<(Ticket, Node, Option<(u32, u32)>)>,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    // A failure after the first page, chain or freelist edit is close-only.
    let mut editing = false;
    let result: Result<_, Error> = (|| {
        let depth = tmp.path.len() as u64 - 1;
        let at = tmp.path[depth as usize].page;
        let slot = tmp.path[depth as usize].child;
        let mut cached_cell: Option<(Ticket, u32, bool)> = None;
        if p.fast_paths
            && let Some((lt, ln, span_opt)) = pinned
            && tr_leaf(ln.kind)
            && ln.count > 1
        {
            // Any validation failure falls through to the slow path so error codes
            // and the post-begin_layout poison boundary match fast_paths = false.
            let fast_plan: Result<Option<FreePlan>, Error> = 'try_1: {
                let g = p.pool.geometry;
                let low = page_header_off(at.raw);
                let u = g.usable;
                let page = match page_view(p, lt) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                if low + 8 > u || u > page.len() as u64 {
                    break 'try_1 Err(Error::Corrupt);
                }
                let head = load_u16_be(page, low + 1) as u64;
                if head != 0 && head <= ln.content as u64 {
                    break 'try_1 Err(Error::Corrupt);
                }
                Ok(if at != spec.root || head == 0 {
                    let cell_opt = match span_opt {
                        Some(sp) => Some(sp),
                        None => {
                            let (cell, data) = match tr_cell_at(page, at, g, ln, slot) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            };
                            let has_ovf = match data {
                                Some(d) => d.first.is_some(),
                                None => false,
                            };
                            if cell.end >= cell.begin {
                                cached_cell = Some((lt, cell.end - cell.begin, has_ovf));
                            }
                            if !has_ovf {
                                Some((cell.begin, cell.end))
                            } else {
                                None
                            }
                        }
                    };
                    match cell_opt {
                        None => None,
                        Some((begin, end)) => {
                            if end < begin {
                                break 'try_1 Err(Error::Corrupt);
                            }
                            let stored = (end - begin) as u64;
                            let mut new_free: Option<u32> = None;
                            let cand = match slab_check_remove_counted(
                                page,
                                at,
                                g,
                                spec,
                                ln,
                                slot,
                                begin as u64,
                                stored,
                                None,
                                &mut new_free,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            };
                            if let Some(fp) = cand
                                && let Some(nf) = new_free
                            {
                                let gap = low + ne_width(ln.kind) + 2 * ln.count as u64;
                                if (nf as u64) <= (u - gap) + stored + 2 {
                                    Some(fp)
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        }
                    }
                } else {
                    None
                })
            };
            if let Ok(Some(fp)) = fast_plan {
                editing = true;
                let _ = tr_remove_slab_next(p, at, lt, ln, slot, fp)?;
                return Ok(());
            }
        }
        // Only delete needs exact free space. Count freeblocks and
        // fragments, leaving the already-proved cells alone.
        let t = fetch(p, at, VisibilityAt::Current, ReadHint::Seek)?;
        let n = begin_layout(page_view(p, t)?, at, p.pool.geometry, spec, &mut tmp.check)?.node;
        editing = true;
        if !tr_leaf(n.kind) {
            tr_remove_branch(p, spec, depth, tmp)?;
            return Ok(());
        }
        let (cell_len, has_ovf) = match cached_cell {
            Some((lt, len, ovf))
                if t.slot == lt.slot
                    && t.tag == lt.tag
                    && t.incarnation == lt.incarnation
                    && t.content == lt.content =>
            {
                (len as u64, ovf)
            }
            _ => {
                let (cell, data) = tr_cell_view(p, t, at, n, slot)?;
                let ovf = match data {
                    Some(d) => d.first.is_some(),
                    None => false,
                };
                ((cell.end - cell.begin) as u64, ovf)
            }
        };
        let quiet = tr_delete_quiet(
            spec,
            at,
            n.free_bytes as u64,
            cell_len,
            p.pool.geometry.usable,
        );
        if has_ovf {
            tr_retire(p, spec, at, n, slot)?;
        }
        if quiet {
            tmp.cell.clear();
            let ok = if has_ovf {
                tr_local(p, spec, at, LocalEdit::Remove(slot), tmp)?
            } else {
                tr_local_node(p, spec, at, t, n, LocalEdit::Remove(slot), tmp)?
            };
            if ok {
                return Ok(());
            }
        }
        tr_drop_group(p, spec, at, slot, tmp)?;
        balance(p, spec, depth as u32, None, tmp)
    })();
    if result.is_err() && editing {
        p.phase = Phase::Poisoned;
    }
    result
}

/// SQLite balances a leaf after a delete only when it ends more than two
/// thirds free; the root never redistributes. free is the leaf's nFree
/// before it drops a cell of stored bytes.
#[inline]
pub fn tr_delete_quiet(spec: &TreeSpec, at: PageId, free: u64, stored: u64, usable: u64) -> bool {
    at == spec.root || (free + stored + 2) * 3 <= usable * 2
}

#[inline]
pub fn tr_remove_exact_in(
    p: &mut Pager,
    tbl: Option<&Table>,
    spec: &TreeSpec,
    bytes: &[u8],
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    require_edit(p)?;
    tmp.pending_replace = None;
    let terms = spec.order.len() as u64 as u32;
    tr_key_fits(spec, Key::Record(bytes, terms))?;
    if node_table_tree(spec.kind) {
        return Err(Error::Corrupt);
    }
    let (hit, n, t) = tr_find_record(p, spec, bytes, terms, tmp)?;
    if !hit {
        return Err(Error::Corrupt);
    }
    let depth = tmp.path.len() as u64 - 1;
    let at = tmp.path[depth as usize].page;
    let slot = tmp.path[depth as usize].child;
    let (cell, data) = tr_cell_view(p, t, at, n, slot)?;
    let Some(d) = data else {
        return Err(Error::Corrupt);
    };
    let ok = if d.first.is_none() {
        let page = page_view(p, t)?;
        let off = d.off as u64;
        let len = d.local as u64;
        if off > page.len() as u64 || len > page.len() as u64 - off {
            return Err(Error::Corrupt);
        }
        let actual = &page[off as usize..(off + len) as usize];
        mu_bytes(actual, bytes)
            || matches!(tbl, Some(tv) if matches!(spec.kind, TreeKind::Secondary(_)) && mu_certify_entry_eq(tv, spec, bytes, actual, &mut tmp.decode.left, &mut tmp.decode.right)?)
    } else {
        load_payload(p, VisibilityAt::Current, d, &mut tmp.decode.bytes)?;
        mu_bytes(&tmp.decode.bytes, bytes)
            || matches!(tbl, Some(tv) if matches!(spec.kind, TreeKind::Secondary(_)) && mu_certify_entry_eq(tv, spec, bytes, &tmp.decode.bytes, &mut tmp.decode.left, &mut tmp.decode.right)?)
    };
    if !ok {
        return Err(Error::Corrupt);
    }
    let pinned = if d.first.is_none() {
        Some((t, n, Some((cell.begin, cell.end))))
    } else {
        None
    };
    tr_remove_hit(p, spec, pinned, tmp)
}

/// Remove an index entry whose stored record is byte-identical to bytes.
/// Compares local hits directly against the pinned page and falls back to
/// `load_payload` only when the matching cell overflows; a missing entry or
/// collation-equal stranger is Corrupt, never removed.
pub fn remove_exact(
    p: &mut Pager,
    spec: &TreeSpec,
    bytes: &[u8],
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    tr_remove_exact_in(p, None, spec, bytes, tmp)
}

/// Remove a secondary-index entry matching `bytes` byte-for-byte, falling back
/// to `mu_certify_entry_eq` for canonical compact integral-`REAL` encodings.
pub fn remove_certified(
    p: &mut Pager,
    tbl: &Table,
    spec: &TreeSpec,
    bytes: &[u8],
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    tr_remove_exact_in(p, Some(tbl), spec, bytes, tmp)
}

/// Interior index delete. Keep the hit's route, follow its left child and
/// rightmost links to the donor leaf, save the donor's local record as the
/// pending divider and take its chain once; retire only the hit's chain. The
/// donor leaf then repairs bottom-up through the hit's depth.
pub fn tr_remove_branch(
    p: &mut Pager,
    spec: &TreeSpec,
    depth: u64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let hit_page = tmp.path[depth as usize].page;
    let slot = tmp.path[depth as usize].child;
    let hn = tr_node(p, spec, VisibilityAt::Current, hit_page)?;
    let mut id = tr_child(p, VisibilityAt::Current, hit_page, hn, slot)?;
    loop {
        if tmp.path.len() as u64 >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        let n = tr_node(p, spec, VisibilityAt::Current, id)?;
        if tr_leaf(n.kind) {
            if n.count == 0 {
                return Err(Error::Corrupt);
            }
            tmp.path.push(Step {
                page: id,
                child: n.count - 1,
            });
            break;
        }
        tmp.path.push(Step {
            page: id,
            child: n.count,
        });
        id = tr_child(p, VisibilityAt::Current, id, n, n.count)?;
    }
    let leaf_depth = tmp.path.len() as u64 - 1;
    let donor = tmp.path[leaf_depth as usize];
    let ln = tr_node(p, spec, VisibilityAt::Current, donor.page)?;
    let (dcell, ddata) = tr_cell(p, VisibilityAt::Current, donor.page, ln, donor.child)?;
    let Some(dd) = ddata else {
        return Err(Error::Corrupt);
    };
    tmp.divider.clear();
    let t = fetch(p, donor.page, VisibilityAt::Current, ReadHint::Seek)?;
    tr_divider(p, t, dcell, ddata, &mut tmp.divider)?;
    let span = Span {
        off: 0,
        len: tmp.divider.len() as u64 as u32,
    };
    let dpos = Place {
        page: donor.page,
        slot: CellId { raw: donor.child },
        side: Side::At,
        height: 0,
        revision: p.mutation,
    };
    let transfer = take_chain(p, spec, dpos, dd)?;
    let ready = tr_donor_group(p, spec, hit_page, hn, slot, donor, tmp);
    match ready {
        Ok(_) => {}
        Err(e) => {
            tr_abort(p, transfer);
            return Err(e);
        }
    }
    tmp.pending_replace = Some(PendingDivider {
        depth: depth as u32,
        slot: CellId { raw: slot },
        span,
    });
    balance(p, spec, leaf_depth as u32, transfer, tmp)
}

pub fn tr_divider(
    p: &Pager,
    t: Ticket,
    cell: LocalCell,
    data: Option<Payload>,
    out: &mut Bytes,
) -> Result<(), Error> {
    let page = page_view(p, t)?;
    let (start, stop) = tr_body(page, cell, data)?;
    out.extend_from_slice(&page[start as usize..stop as usize]);
    Ok(())
}

/// Abort an edit already under way: consume any staged chain and pin the
/// pager close-only even when nothing was staged (a retired chain may already
/// sit on the freelist).
pub fn tr_abort(p: &mut Pager, staged: Option<Chain>) {
    match staged {
        Some(chain) => abort_chain(p, chain),
        None => {}
    }
    p.phase = Phase::Poisoned;
}

pub fn tr_add_group(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    slot: u32,
    rowid: Option<i64>,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    nb_clear(&mut tmp.group);
    let _ = nb_load(p, spec, at, &mut tmp.group, &mut tmp.check)?;
    nb_insert(&mut tmp.group, slot as u64, &tmp.cell, None, rowid)
}

pub fn tr_drop_group(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    slot: u32,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    nb_clear(&mut tmp.group);
    let _ = nb_load(p, spec, at, &mut tmp.group, &mut tmp.check)?;
    nb_remove(&mut tmp.group, slot as u64)
}

/// The local fast path: plan one edit of the checked leaf at with the staged
/// cell and apply it as a single program through the write barrier. false
/// leaves the page untouched so the caller balances instead.
pub fn tr_local(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    edit: LocalEdit,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let t = fetch(p, at, VisibilityAt::Current, ReadHint::Seek)?;
    tr_local_at(p, spec, at, t, edit, tmp)
}

/// tr_local on a leaf whose ticket the caller fetched with no edit since.
pub fn tr_local_at(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    edit: LocalEdit,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let n = tr_view_head(p, t, at, spec)?;
    tr_local_node(p, spec, at, t, n, edit, tmp)
}

#[inline]
pub fn tr_remove_slab_next(
    p: &mut Pager,
    at: PageId,
    t: Ticket,
    n: Node,
    slot: u32,
    fp: FreePlan,
) -> Result<Ticket, Error> {
    if at.raw != 1 {
        let fast_s = private_known_slot(p, at, t);
        if fast_s >= 0 {
            let result: Result<_, Error> = (|| {
                let sidx = fast_s as u64;
                let stamp = tr_stamp_private(p, at)?;
                let usable = p.pool.geometry.usable;
                slab_remove(
                    &mut p.pool.slabs[sidx as usize],
                    0,
                    0,
                    usable,
                    ne_width(n.kind),
                    n.count as u64,
                    slot as u64,
                    fp,
                )?;
                commit_private_slot(p, sidx, t, stamp)
            })();
            if result.is_err() {
                p.phase = Phase::Poisoned;
            }
            return result;
        }
    }
    tr_edit_slow(p, at, Some(t), SlabOp::Remove(n, slot, fp), b"")
}

/// Apply a `.Fallback` defragmentation edit: full repack directly into `tmp.out.bytes`
/// followed by a single `Patch.Replace` (no `sk_plan`, no `malloc`, no `ne_diff`),
/// delegating <=2-freeblock fast slides to `tr_plan_patch`.
pub fn tr_defrag_patch(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    edit: LocalEdit,
    src: CellSrc,
    data: &[u8],
    tmp: &mut TreeWork,
    out_ticket: &mut Option<Ticket>,
) -> Result<bool, Error> {
    *out_ticket = None;
    let g = p.pool.geometry;
    let dp = plan_defrag_image(
        page_view(p, t)?,
        at,
        g,
        n,
        edit,
        src,
        data,
        &mut tmp.out.bytes,
    )?;
    match dp {
        DefragPlan::NoRoom => Ok(false),
        DefragPlan::Packed => {
            let low = page_header_off(at.raw) as u32;
            tr_maybe_materialize(p)?;
            let permit = permit_page(p, at, WriteCause::Existing)?;
            let w = writable_known(p, permit, t)?;
            let (ws, wt, wi) = (w.frame.slot, w.frame.tag, w.frame.incarnation);
            patch_page(p, w, Patch::Replace(low, &tmp.out.bytes))?;
            *out_ticket = tr_ticket_after_patch(p, ws, wt, wi);
            Ok(true)
        }
        DefragPlan::Slide => {
            if let CellSrc::Leaf(rowid) = src {
                cell_body(
                    NodeKind::TableLeaf,
                    Some(rowid),
                    data,
                    None,
                    g.usable,
                    &mut tmp.cell,
                )?;
            }
            tr_plan_patch(p, spec, at, t, n, edit, tmp)
        }
    }
}

#[inline]
pub fn tr_apply_check(
    p: &mut Pager,
    at: PageId,
    t: Ticket,
    n: Node,
    edit: LocalEdit,
    src: CellSrc,
    data: &[u8],
    check: SlabCheck,
    out_ticket: &mut Option<Ticket>,
) -> Result<Option<bool>, Error> {
    *out_ticket = None;
    match check {
        SlabCheck::Noop => {
            *out_ticket = Some(t);
            Ok(Some(true))
        }
        SlabCheck::Reject => Ok(Some(false)),
        SlabCheck::DirectGap(pos, cell_len) => {
            let LocalEdit::Insert(slot) = edit else {
                return Err(Error::Corrupt);
            };
            tr_maybe_materialize(p)?;
            let permit = permit_page(p, at, WriteCause::Existing)?;
            let w = writable_known(p, permit, t)?;
            *out_ticket = Some(edit_slab_page(
                p,
                w,
                at,
                SlabOp::InsertGap(
                    pos,
                    ne_width(n.kind),
                    n.count as u64,
                    slot as u64,
                    cell_len,
                    src,
                ),
                data,
            )?);
            Ok(Some(true))
        }
        SlabCheck::Direct(begin, same_span, fp) => {
            if let LocalEdit::Remove(slot) = edit {
                *out_ticket = Some(tr_remove_slab_next(p, at, t, n, slot, fp)?);
                return Ok(Some(true));
            }
            tr_maybe_materialize(p)?;
            let permit = permit_page(p, at, WriteCause::Existing)?;
            let w = writable_known(p, permit, t)?;
            *out_ticket = Some(edit_slab_page(
                p,
                w,
                at,
                SlabOp::Local(n, edit, begin, same_span, fp, src),
                data,
            )?);
            Ok(Some(true))
        }
        SlabCheck::Fallback => Ok(None),
    }
}

pub fn tr_plan_patch(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    edit: LocalEdit,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let fits = plan_node(
        page_view(p, t)?,
        at,
        p.pool.geometry,
        spec,
        n,
        edit,
        &tmp.cell,
        &mut tmp.out,
    )?;
    if !fits {
        return Ok(false);
    }
    if tmp.out.ops.is_empty() {
        return Ok(true);
    }
    tr_maybe_materialize(p)?;
    let permit = permit_page(p, at, WriteCause::Existing)?;
    let w = writable_known(p, permit, t)?;
    patch_page(p, w, Patch::Program(&tmp.out.ops, &tmp.out.bytes))?;
    Ok(true)
}

/// `tr_local_node` variant that reports the updated frame ticket in `out_ticket`
/// and routes Insert/Swap defragmentation through `tr_defrag_patch`.
pub fn tr_local_node_next(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    edit: LocalEdit,
    tmp: &mut TreeWork,
    out_ticket: &mut Option<Ticket>,
) -> Result<bool, Error> {
    *out_ticket = None;
    let check = {
        require_edit(p)?;
        slab_check_edit(
            page_view(p, t)?,
            at,
            p.pool.geometry,
            spec,
            n,
            edit,
            CellSrc::Raw,
            &tmp.cell,
        )?
    };
    if let Some(done) = tr_apply_check(
        p,
        at,
        t,
        n,
        edit,
        CellSrc::Raw,
        &tmp.cell,
        check,
        out_ticket,
    )? {
        return Ok(done);
    }
    if !matches!(edit, LocalEdit::Remove(_)) {
        let dp = plan_defrag_image(
            page_view(p, t)?,
            at,
            p.pool.geometry,
            n,
            edit,
            CellSrc::Raw,
            &tmp.cell,
            &mut tmp.out.bytes,
        )?;
        match dp {
            DefragPlan::NoRoom => return Ok(false),
            DefragPlan::Packed => {
                let low = page_header_off(at.raw) as u32;
                tr_maybe_materialize(p)?;
                let permit = permit_page(p, at, WriteCause::Existing)?;
                let w = writable_known(p, permit, t)?;
                let (ws, wt, wi) = (w.frame.slot, w.frame.tag, w.frame.incarnation);
                patch_page(p, w, Patch::Replace(low, &tmp.out.bytes))?;
                *out_ticket = tr_ticket_after_patch(p, ws, wt, wi);
                return Ok(true);
            }
            DefragPlan::Slide => {}
        }
    }
    tr_plan_patch(p, spec, at, t, n, edit, tmp)
}

/// tr_local_at with the already-parsed leaf header. Applies directly on the
/// slab whenever slab_check_edit proves no defragmentation is needed.
pub fn tr_local_node(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    edit: LocalEdit,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let mut next_t: Option<Ticket> = None;
    tr_local_node_next(p, spec, at, t, n, edit, tmp, &mut next_t)
}

/// Cold path of `tr_local_leaf_next` when the leaf has freeblocks, is not an Insert, or needs defrag.
pub fn tr_local_leaf_slow(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    edit: LocalEdit,
    rowid: i64,
    payload: &[u8],
    tmp: &mut TreeWork,
    out_ticket: &mut Option<Ticket>,
) -> Result<bool, Error> {
    *out_ticket = None;
    let check = {
        require_edit(p)?;
        slab_check_edit(
            page_view(p, t)?,
            at,
            p.pool.geometry,
            spec,
            n,
            edit,
            CellSrc::Leaf(rowid),
            payload,
        )?
    };
    if let Some(done) = tr_apply_check(
        p,
        at,
        t,
        n,
        edit,
        CellSrc::Leaf(rowid),
        payload,
        check,
        out_ticket,
    )? {
        return Ok(done);
    }
    tr_defrag_patch(
        p,
        spec,
        at,
        t,
        n,
        edit,
        CellSrc::Leaf(rowid),
        payload,
        tmp,
        out_ticket,
    )
}

/// tr_local_leaf returning the refreshed ticket in `out_ticket` on a direct edit.
#[inline]
pub fn tr_local_leaf_next(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    edit: LocalEdit,
    rowid: i64,
    payload: &[u8],
    tmp: &mut TreeWork,
    out_ticket: &mut Option<Ticket>,
) -> Result<bool, Error> {
    *out_ticket = None;
    let usable = p.pool.geometry.usable;
    if !matches!(n.kind, NodeKind::TableLeaf)
        || usable < 35
        || payload.is_empty()
        || payload.len() > 2_147_483_647
        || payload.len() as u64 > usable - 35
    {
        return Err(Error::Corrupt);
    }
    if let LocalEdit::Insert(slot) = edit {
        if slot > n.count {
            return Err(Error::Corrupt);
        }
        let low = page_header_off(at.raw);
        let count = n.count as u64;
        let content = n.content as u64;
        let cell_len =
            varint_len(payload.len() as u64) + varint_len(rowid as u64) + payload.len() as u64;
        let nbyte = cell_len.max(4u64);
        let (head, frags) = {
            require_edit(p)?;
            let page = slot_bytes(&p.pool, t.slot);
            if low + 8 > usable || usable > page.len() as u64 {
                return Err(Error::Corrupt);
            }
            (load_u16_be(page, low + 1) as u64, page[(low + 7) as usize])
        };
        if head == 0 {
            let gap = low + 8 + 2 * count;
            if content <= usable && nbyte <= content && gap + 2 <= content - nbyte {
                let pos = content - nbyte;
                let fs = private_known_slot(p, at, t);
                if fs >= 0 {
                    let result: Result<_, Error> = (|| {
                        let sidx = fs as u64;
                        let stamp = tr_stamp_private(p, at)?;
                        slab_insert_gap(
                            &mut p.pool.slabs[sidx as usize],
                            0,
                            low,
                            usable,
                            pos,
                            8,
                            count,
                            slot as u64,
                            cell_len,
                            CellSrc::Leaf(rowid),
                            payload,
                        )?;
                        *out_ticket = Some(commit_private_slot(p, sidx, t, stamp)?);
                        Ok(())
                    })();
                    if result.is_err() {
                        p.phase = Phase::Poisoned;
                    }
                    result?;
                } else {
                    *out_ticket = Some(tr_edit_slow(
                        p,
                        at,
                        Some(t),
                        SlabOp::InsertGap(
                            pos,
                            8,
                            count,
                            slot as u64,
                            cell_len,
                            CellSrc::Leaf(rowid),
                        ),
                        payload,
                    )?);
                }
                return Ok(true);
            }
            if frags == 0 {
                return Ok(false);
            }
        }
    }
    tr_local_leaf_slow(p, spec, at, t, n, edit, rowid, payload, tmp, out_ticket)
}

/// tr_local_node for a wholly local table-leaf payload: writes varints and
/// payload straight onto the slab without staging tmp.cell unless defrag runs.
#[inline]
pub fn tr_local_leaf(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    edit: LocalEdit,
    rowid: i64,
    payload: &[u8],
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let mut next_t: Option<Ticket> = None;
    tr_local_leaf_next(p, spec, at, t, n, edit, rowid, payload, tmp, &mut next_t)
}

/// Maximum wholly local payload size on an index/WITHOUT ROWID B-tree page.
#[inline(always)]
pub fn tr_index_max_local(g: Geometry) -> u64 {
    if valid_geometry(g) {
        (g.usable - 12) * 64 / 255 - 23
    } else {
        0
    }
}

/// Fast local insert into an `IndexLeaf` for a wholly local payload, writing the
/// refreshed frame ticket into `out_ticket` when the edit stayed local.
#[inline]
pub fn tr_local_index_add_next(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    slot: u32,
    payload: &[u8],
    tmp: &mut TreeWork,
    out_ticket: &mut Option<Ticket>,
) -> Result<bool, Error> {
    *out_ticket = None;
    let usable = p.pool.geometry.usable;
    let max_local = tr_index_max_local(p.pool.geometry);
    if !matches!(n.kind, NodeKind::IndexLeaf)
        || payload.is_empty()
        || payload.len() as u64 > max_local
        || slot > n.count
    {
        return Err(Error::Corrupt);
    }
    let cell_len = varint_len(payload.len() as u64) + payload.len() as u64;
    let nbyte = cell_len.max(4u64);
    let low = page_header_off(at.raw);
    let count = n.count as u64;
    let content = n.content as u64;
    let (head, frags) = {
        require_edit(p)?;
        let page = slot_bytes(&p.pool, t.slot);
        if low + 8 > usable || usable > page.len() as u64 {
            return Err(Error::Corrupt);
        }
        (load_u16_be(page, low + 1) as u64, page[(low + 7) as usize])
    };
    if head == 0 {
        let gap = low + 8 + 2 * count;
        if content <= usable && nbyte <= content && gap + 2 <= content - nbyte && count < 0xffff {
            let pos = content - nbyte;
            let fs = private_known_slot(p, at, t);
            if fs >= 0 {
                let result: Result<_, Error> = (|| {
                    let sidx = fs as u64;
                    let stamp = tr_stamp_private(p, at)?;
                    slab_insert_gap(
                        &mut p.pool.slabs[sidx as usize],
                        0,
                        low,
                        usable,
                        pos,
                        8,
                        count,
                        slot as u64,
                        cell_len,
                        CellSrc::Index,
                        payload,
                    )?;
                    *out_ticket = Some(commit_private_slot(p, sidx, t, stamp)?);
                    Ok(())
                })();
                if result.is_err() {
                    p.phase = Phase::Poisoned;
                }
                result?;
            } else {
                *out_ticket = Some(tr_edit_slow(
                    p,
                    at,
                    Some(t),
                    SlabOp::InsertGap(pos, 8, count, slot as u64, cell_len, CellSrc::Index),
                    payload,
                )?);
            }
            return Ok(true);
        }
    }
    tr_cell_body_local(
        NodeKind::IndexLeaf,
        None,
        payload,
        payload.len() as u64,
        None,
        &mut tmp.cell,
    )?;
    if head == 0 && frags == 0 {
        return Ok(false);
    }
    tr_local_node_next(p, spec, at, t, n, LocalEdit::Insert(slot), tmp, out_ticket)
}

/// Fast local insert into an `IndexLeaf` for a wholly local payload. Stages the
/// cell body in `tmp.cell` so a `false` return goes straight to `tr_add_group`.
#[inline]
pub fn tr_local_index_add(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    slot: u32,
    payload: &[u8],
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let mut next_t: Option<Ticket> = None;
    tr_local_index_add_next(p, spec, at, t, n, slot, payload, tmp, &mut next_t)
}

/// tr_local_leaf for a Swap whose wholly local cell extent `[begin, begin + old_len)`
/// is already known from `tr_rowid_lookup`. Updates `out_ticket` on local edit.
#[inline]
pub fn tr_local_leaf_swap(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    slot: u32,
    begin: u64,
    old_len: u64,
    rowid: i64,
    payload: &[u8],
    tmp: &mut TreeWork,
    out_ticket: &mut Option<Ticket>,
) -> Result<bool, Error> {
    *out_ticket = None;
    let g = p.pool.geometry;
    let usable = g.usable;
    if !matches!(n.kind, NodeKind::TableLeaf)
        || usable < 35
        || payload.is_empty()
        || payload.len() > 2_147_483_647
        || payload.len() as u64 > usable - 35
        || slot >= n.count
    {
        return Err(Error::Corrupt);
    }
    let low = page_header_off(at.raw);
    let cell_len =
        varint_len(payload.len() as u64) + varint_len(rowid as u64) + payload.len() as u64;
    let mut fp = empty_free_plan();
    let kind = {
        require_edit(p)?;
        let page = slot_bytes(&p.pool, t.slot);
        if low + 8 > usable || usable > page.len() as u64 {
            return Err(Error::Corrupt);
        }
        slab_check_swap_into(
            page,
            low,
            usable,
            8,
            n.count as u64,
            n.content as u64,
            begin,
            old_len,
            CellSrc::Leaf(rowid),
            payload,
            cell_len,
            &mut fp,
        )?
    };
    if kind == SWAP_DIRECT || kind == SWAP_SAME {
        let same = kind == SWAP_SAME;
        let fs = private_known_slot(p, at, t);
        if fs >= 0 {
            let result: Result<_, Error> = (|| {
                let sidx = fs as u64;
                let stamp = tr_stamp_private(p, at)?;
                if same {
                    // slab_check_swap_into and the usable <= page.len check above
                    // already proved begin >= low + 8 and begin + cell_len <= usable <= slab.len().
                    slab_write_cell(
                        &mut p.pool.slabs[sidx as usize],
                        0,
                        begin,
                        CellSrc::Leaf(rowid),
                        payload,
                        cell_len,
                    );
                } else {
                    let nbyte = cell_len.max(4u64);
                    let count = n.count as u64;
                    if !free_plan_ok(fp, low, usable, p.pool.slabs[sidx as usize].len() as u64, 0) {
                        return Err(Error::Corrupt);
                    }
                    let left = count - 1;
                    let pos = if count != 1 && fp.alloc_kind != plan_alloc_tag(PlanAlloc::Walk) {
                        slab_free_and_alloc(
                            &mut p.pool.slabs[sidx as usize],
                            0,
                            low,
                            usable,
                            8,
                            left,
                            nbyte,
                            fp,
                        )?
                    } else {
                        slab_apply_free(&mut p.pool.slabs[sidx as usize], 0, low, fp);
                        if count == 1 {
                            slab_reset_empty(&mut p.pool.slabs[sidx as usize], 0, low, usable);
                        }
                        slab_alloc_proved(
                            &mut p.pool.slabs[sidx as usize],
                            0,
                            low,
                            usable,
                            8,
                            left,
                            nbyte,
                        )?
                    };
                    if pos < low + 8 || nbyte > usable || pos > usable - nbyte {
                        return Err(Error::Corrupt);
                    }
                    slab_write_cell(
                        &mut p.pool.slabs[sidx as usize],
                        0,
                        pos,
                        CellSrc::Leaf(rowid),
                        payload,
                        cell_len,
                    );
                    store_u16_be(
                        &mut p.pool.slabs[sidx as usize],
                        ne_slot(low, 8, slot as u64),
                        pos as u16,
                    );
                    if count == 1 {
                        store_u16_be(&mut p.pool.slabs[sidx as usize], low + 3, 1);
                    }
                }
                *out_ticket = Some(commit_private_slot(p, sidx, t, stamp)?);
                Ok(())
            })();
            if result.is_err() {
                p.phase = Phase::Poisoned;
            }
            result?;
        } else {
            *out_ticket = Some(tr_edit_slow(
                p,
                at,
                Some(t),
                SlabOp::Local(
                    n,
                    LocalEdit::Swap(slot),
                    begin,
                    same,
                    fp,
                    CellSrc::Leaf(rowid),
                ),
                payload,
            )?);
        }
        return Ok(true);
    }
    if kind == SWAP_NOOP {
        *out_ticket = Some(t);
        return Ok(true);
    }
    if kind == SWAP_REJECT {
        return Ok(false);
    }
    tr_defrag_patch(
        p,
        spec,
        at,
        t,
        n,
        LocalEdit::Swap(slot),
        CellSrc::Leaf(rowid),
        payload,
        tmp,
        out_ticket,
    )
}

/// Replace a leaf cell in place using an already-fetched ticket when the old cell is local.
pub fn tr_replace_local_at(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    t: Ticket,
    n: Node,
    slot: u32,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let (_, data) = tr_cell_view(p, t, at, n, slot)?;
    if let Some(d) = data
        && d.first.is_some()
    {
        return tr_replace_local(p, spec, at, n, slot, tmp);
    }
    tr_local_node(p, spec, at, t, n, LocalEdit::Swap(slot), tmp)
}

/// Replace a leaf cell in place: retire its old chain, then swap locally.
pub fn tr_replace_local(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    n: Node,
    slot: u32,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    tr_retire(p, spec, at, n, slot)?;
    tr_local(p, spec, at, LocalEdit::Swap(slot), tmp)
}

/// The slow replacement path after the old chain is already retired.
pub fn tr_regroup(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    slot: u32,
    rowid: Option<i64>,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    nb_clear(&mut tmp.group);
    let _ = nb_load(p, spec, at, &mut tmp.group, &mut tmp.check)?;
    nb_replace(&mut tmp.group, slot as u64, &tmp.cell, None, rowid)
}

/// A staged chain's final owner is the leaf cell installed at (at, slot).
pub fn tr_finish(p: &mut Pager, staged: Option<Chain>, at: PageId, slot: u32) -> Result<(), Error> {
    match staged {
        Some(chain) => finish_chain(p, chain, at, slot),
        None => Ok(()),
    }
}

pub fn tr_replace_group(
    p: &mut Pager,
    spec: &TreeSpec,
    at: PageId,
    n: Node,
    slot: u32,
    rowid: Option<i64>,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let (cell, _) = tr_cell(p, VisibilityAt::Current, at, n, slot)?;
    tr_retire(p, spec, at, n, slot)?;
    nb_clear(&mut tmp.group);
    let _ = nb_load(p, spec, at, &mut tmp.group, &mut tmp.check)?;
    nb_replace(&mut tmp.group, slot as u64, &tmp.cell, cell.left, rowid)
}

pub fn tr_donor_group(
    p: &mut Pager,
    spec: &TreeSpec,
    hit_page: PageId,
    hn: Node,
    slot: u32,
    donor: Step,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    tr_retire(p, spec, hit_page, hn, slot)?;
    nb_clear(&mut tmp.group);
    let _ = nb_load(p, spec, donor.page, &mut tmp.group, &mut tmp.check)?;
    nb_remove(&mut tmp.group, donor.child as u64)
}
