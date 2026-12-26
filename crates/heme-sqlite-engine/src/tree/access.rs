use crate::*;

// ---- node access -------------------------------------------------------------
#[inline]
pub fn tr_leaf(kind: NodeKind) -> bool {
    matches!(kind, NodeKind::TableLeaf) || matches!(kind, NodeKind::IndexLeaf)
}

/// Header fields of one node checked against its page, tree and site. Cursor reads use
/// this; each cell they dereference is checked by checked_cell.
pub fn tr_head(page: &[u8], id: PageId, g: Geometry, spec: &TreeSpec) -> Result<Node, Error> {
    let u = g.usable;
    if u > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    let h = page_header_off(id.raw);
    if !span_ok(page, h, 8) {
        return Err(Error::Corrupt);
    }
    let mark = page[h as usize];
    let kind = node_kind(mark)?;
    if node_table_tree(spec.kind)
        != (matches!(kind, NodeKind::TableLeaf) || matches!(kind, NodeKind::TableBranch))
    {
        return Err(Error::Corrupt);
    }
    let first = h + page_hdr_len(mark);
    let count = be16(page, h + 3)? as u64;
    let start = be16(page, h + 5)? as u64;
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
    let block = be16(page, h + 1)? as u64;
    if page[(h + 7) as usize] > 60 || (block != 0 && (block <= content || block + 4 > u)) {
        return Err(Error::Corrupt);
    }
    let site = if spec.root == id {
        NodeSite::Root(id)
    } else {
        NodeSite::Child
    };
    if !count_ok(site, kind, count as u32) {
        return Err(Error::Corrupt);
    }
    if count == 0 && matches!(kind, NodeKind::TableBranch) && !matches!(spec.kind, TreeKind::Schema)
    {
        return Err(Error::Corrupt);
    }
    let right = if tr_leaf(kind) {
        None
    } else {
        if !span_ok(page, h, 12) {
            return Err(Error::Corrupt);
        }
        Some(node_page_ref(g, id, be32(page, h + 8)?)?)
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

#[inline]
pub fn tr_cell_at(
    page: &[u8],
    id: PageId,
    g: Geometry,
    n: Node,
    slot: u32,
) -> Result<(LocalCell, Option<Payload>), Error> {
    if slot >= n.count {
        return Err(Error::Corrupt);
    }
    let off = be16(page, n.first as u64 + 2 * slot as u64)? as u64;
    if off < n.content as u64 || off >= g.usable {
        return Err(Error::Corrupt);
    }
    checked_cell(page, id, g, n.kind, off as u32)
}

/// tr_cell_at for callers that already proved valid_geometry(g), page_id(g, id),
/// and n's directory bounds against usable slice `bytes`.
#[inline]
pub fn tr_cell_fast(
    bytes: &[u8],
    id: PageId,
    g: Geometry,
    n: Node,
    slot: u32,
) -> Result<(LocalCell, Option<Payload>), Error> {
    if slot >= n.count {
        return Err(Error::Corrupt);
    }
    let at = n.first as u64 + 2 * slot as u64;
    let off = ((bytes[at as usize] as u64) << 8) | bytes[(at + 1) as usize] as u64;
    if off < n.content as u64 || off >= bytes.len() as u64 {
        return Err(Error::Corrupt);
    }
    node_cell(bytes, id, g, n.kind, off as u32)
}

/// The cell body without a child prefix or padding: [start, stop) in the page.
pub fn tr_body(page: &[u8], cell: LocalCell, data: Option<Payload>) -> Result<(u64, u64), Error> {
    let start = cell.begin as u64 + (if cell.left.is_some() { 4 } else { 0 });
    let stop: u64 = match data {
        Some(d) => d.off as u64 + d.local as u64 + (if d.first.is_some() { 4 } else { 0 }),
        None => {
            let (_, next) = cell_varint(page, start)?;
            next
        }
    };
    if stop < start || stop > cell.end as u64 {
        return Err(Error::Corrupt);
    }
    Ok((start, stop))
}

pub fn tr_view_head(p: &Pager, t: Ticket, id: PageId, spec: &TreeSpec) -> Result<Node, Error> {
    tr_head(page_view(p, t)?, id, p.pool.geometry, spec)
}

pub fn tr_node(
    p: &mut Pager,
    spec: &TreeSpec,
    at: VisibilityAt,
    id: PageId,
) -> Result<Node, Error> {
    let t = fetch(p, id, at, ReadHint::Seek)?;
    tr_view_head(p, t, id, spec)
}

/// Full layout audit for diagnostics and tests.
pub fn tr_checked(
    p: &mut Pager,
    spec: &TreeSpec,
    id: PageId,
    check: &mut LayoutScratch,
) -> Result<Node, Error> {
    let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
    check_node(page_view(p, t)?, id, p.pool.geometry, spec, check)
}

pub fn tr_cell_view(
    p: &Pager,
    t: Ticket,
    id: PageId,
    n: Node,
    slot: u32,
) -> Result<(LocalCell, Option<Payload>), Error> {
    tr_cell_at(page_view(p, t)?, id, p.pool.geometry, n, slot)
}

pub fn tr_cell(
    p: &mut Pager,
    at: VisibilityAt,
    id: PageId,
    n: Node,
    slot: u32,
) -> Result<(LocalCell, Option<Payload>), Error> {
    let t = fetch(p, id, at, ReadHint::Seek)?;
    tr_cell_view(p, t, id, n, slot)
}

/// Child ordinal k of a branch read from an already-fetched ticket.
#[inline]
pub fn tr_child_view(p: &Pager, t: Ticket, id: PageId, n: Node, k: u32) -> Result<PageId, Error> {
    if tr_leaf(n.kind) || k > n.count {
        return Err(Error::Corrupt);
    }
    if k == n.count {
        let Some(r) = n.right else {
            return Err(Error::Corrupt);
        };
        return Ok(r);
    }
    let (cell, _) = tr_cell_view(p, t, id, n, k)?;
    let Some(left) = cell.left else {
        return Err(Error::Corrupt);
    };
    Ok(left)
}

/// Child ordinal k of a branch: the left link of cell k, or the right child at k == count.
pub fn tr_child(
    p: &mut Pager,
    at: VisibilityAt,
    id: PageId,
    n: Node,
    k: u32,
) -> Result<PageId, Error> {
    let t = fetch(p, id, at, ReadHint::Seek)?;
    tr_child_view(p, t, id, n, k)
}

pub fn tr_copy(p: &Pager, t: Ticket, from: u64, len: u64, out: &mut Bytes) -> Result<(), Error> {
    let page = page_view(p, t)?;
    if from > page.len() as u64 || len > page.len() as u64 - from {
        return Err(Error::Corrupt);
    }
    out.extend_from_slice(&page[from as usize..(from + len) as usize]);
    Ok(())
}

/// Copy len bytes at from of one overflow page and return its raw next link.
pub fn tr_copy_link(
    p: &Pager,
    t: Ticket,
    from: u64,
    len: u64,
    out: &mut Bytes,
) -> Result<u32, Error> {
    let page = page_view(p, t)?;
    let u = p.pool.geometry.usable;
    if from < 4 || from > u || len > u - from {
        return Err(Error::Corrupt);
    }
    out.extend_from_slice(&page[from as usize..(from + len) as usize]);
    be32(page, 0)
}

/// The whole payload of one cell, local prefix then its checked chain, into out (cleared).
pub fn load_payload(
    p: &mut Pager,
    at: VisibilityAt,
    data: Payload,
    out: &mut Bytes,
) -> Result<(), Error> {
    if p.stepped && data.total > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    out.clear();
    let mut w = walk_payload(data)?;
    pull_payload(p, at, &mut w, data.total, out)
}

/// Order of the cell at slot against key (Less: cell sorts before key).
pub fn tr_order(
    p: &mut Pager,
    spec: &TreeSpec,
    at: VisibilityAt,
    id: PageId,
    n: Node,
    slot: u32,
    key: Key<'_>,
    tmp: &mut Decode,
) -> Result<Ordering, Error> {
    let (cell, data) = tr_cell(p, at, id, n, slot)?;
    match key {
        Key::Rowid(r) => {
            let Some(k) = cell.rowid else {
                return Err(Error::Corrupt);
            };
            Ok(k.cmp(&r))
        }
        Key::Record(bytes, terms) => {
            let Some(d) = data else {
                return Err(Error::Corrupt);
            };
            load_payload(p, at, d, &mut tmp.bytes)?;
            compare_split(
                spec,
                &tmp.bytes,
                bytes,
                terms,
                &mut tmp.left,
                &mut tmp.right,
            )
        }
    }
}

/// The rowid key of directory entry slot of a table node in the usable page.
#[cold]
pub fn tr_leaf_key_slow(bytes: &[u8], off: u64, ok: &mut bool) -> i64 {
    let key = if bytes[off as usize] < 0x80 {
        off + 1
    } else {
        let (_, next) = page_varint_slow(bytes, off);
        next
    };
    if key == 0 || key >= bytes.len() as u64 {
        *ok = false;
        return 0;
    }
    let (rowid, end) = page_varint(bytes, key);
    if end == 0 {
        *ok = false;
        return 0;
    }
    rowid as i64
}

/// A probe reads only the key varint, as SQLite's binary search does; the
/// landing cell is checked in full (tr_cell_at) before its body or child
/// link is used.
#[inline(always)]
pub fn tr_leaf_key(bytes: &[u8], first: u64, content: u64, slot: u32, ok: &mut bool) -> i64 {
    let u = bytes.len() as u64;
    if u > MAX_PAGE_SIZE || first > u {
        *ok = false;
        return 0;
    }
    let at = first.wrapping_add((slot as u64) << 1);
    if u < 2 || at > u.wrapping_sub(2) {
        *ok = false;
        return 0;
    }
    let off = load_u16_be(bytes, at) as u64;
    if off < content || off >= u {
        *ok = false;
        return 0;
    }
    if off.wrapping_add(4) <= u {
        let w = load_u32_be(bytes, off);
        if (w & 0x8000_0000) == 0 && (w & 0x0080_8080) != 0x0080_8080 {
            let r0 = ((w >> 16) & 0x7f) as u64;
            let r1 = ((w >> 8) & 0x7f) as u64;
            let r2 = (w & 0x7f) as u64;
            let v1 = (r0 << 7) | r1;
            let v2 = (v1 << 7) | r2;
            let v12 = if (w & 0x0000_8000) == 0 { v1 } else { v2 };
            return (if (w & 0x0080_0000) == 0 { r0 } else { v12 }) as i64;
        }
    }
    tr_leaf_key_slow(bytes, off, ok)
}

/// Caller (`tr_slot_ge` via `tr_slot_key`) proves `first + 2 * (slot + 1) <= content <= bytes.len() <= MAX_PAGE_SIZE`.
#[inline]
pub fn tr_branch_key(bytes: &[u8], first: u64, content: u64, slot: u32, ok: &mut bool) -> i64 {
    let at = first.wrapping_add((slot as u64) << 1);
    let off = load_u16_be(bytes, at) as u64;
    if off < content || off.wrapping_add(4) >= bytes.len() as u64 {
        *ok = false;
        return 0;
    }
    let key = off.wrapping_add(4);
    if key.wrapping_add(4) <= bytes.len() as u64 {
        let decoded = interior_key_word(load_u32_be(bytes, key));
        if decoded >= 0 {
            return decoded;
        }
    }
    let (rowid, end) = page_varint(bytes, key);
    if end == 0 {
        *ok = false;
        return 0;
    }
    rowid as i64
}

#[derive(Clone, Copy, Debug)]
pub enum SlotKind {
    Leaf,
    Branch,
}

#[inline(always)]
pub fn tr_slot_key(
    bytes: &[u8],
    first: u64,
    content: u64,
    slot: u32,
    kind: SlotKind,
    ok: &mut bool,
) -> i64 {
    match kind {
        SlotKind::Leaf => tr_leaf_key(bytes, first, content, slot, ok),
        SlotKind::Branch => tr_branch_key(bytes, first, content, slot, ok),
    }
}

/// First slot in a proven `TableLeaf` or `TableBranch` whose rowid is `>= target`, or `count`.
/// Returns `NO_FRAME` (`0xffff_ffff`) on corrupt pointer/varint (single-register return).
#[inline(always)]
pub fn tr_slot_ge(
    bytes: &[u8],
    first: u64,
    content: u64,
    count: u32,
    target: i64,
    kind: SlotKind,
) -> u32 {
    if content > bytes.len() as u64
        || bytes.len() as u64 > MAX_PAGE_SIZE
        || first > content
        || first.wrapping_add((count as u64).wrapping_mul(2)) > content
    {
        return NO_FRAME;
    }
    let mut ok = true;
    let (mut lo, mut hi) = (0u32, count);
    // Deferred to the branches entering the loop so interpolation hits skip the midpoint.
    let mut mid: u32;
    if count >= 8 {
        let low = tr_slot_key(bytes, first, content, 0, kind, &mut ok);
        if !ok {
            return NO_FRAME;
        }
        if target <= low {
            return 0;
        }
        let high = tr_slot_key(bytes, first, content, count.wrapping_sub(1), kind, &mut ok);
        if !ok {
            return NO_FRAME;
        }
        if target > high {
            return count;
        }
        lo = 1;
        hi = count.wrapping_sub(1);
        let width = (high as u64).wrapping_sub(low as u64);
        if high > low && width <= 0xffff_ffff {
            let delta = (target as u64).wrapping_sub(low as u64);
            let i = if matches!(kind, SlotKind::Leaf) && width == (count as u64).wrapping_sub(1) {
                delta as u32
            } else {
                1u64.wrapping_add(
                    delta
                        .wrapping_sub(1)
                        .wrapping_mul((count as u64).wrapping_sub(1))
                        / width,
                ) as u32
            };
            if i >= 1 && i < count {
                let right = tr_slot_key(bytes, first, content, i, kind, &mut ok);
                if !ok {
                    return NO_FRAME;
                }
                if right < target {
                    lo = i.wrapping_add(1);
                    mid = if hi > lo.wrapping_add(8) {
                        lo.wrapping_add(3)
                    } else {
                        lo.wrapping_add(hi.wrapping_sub(lo) >> 1)
                    };
                } else {
                    let left = tr_slot_key(bytes, first, content, i.wrapping_sub(1), kind, &mut ok);
                    if !ok {
                        return NO_FRAME;
                    }
                    if left < target {
                        return i;
                    }
                    hi = i.wrapping_sub(1);
                    mid = if hi > lo.wrapping_add(8) {
                        hi.wrapping_sub(4)
                    } else {
                        lo.wrapping_add(hi.wrapping_sub(lo) >> 1)
                    };
                }
            } else {
                mid = lo.wrapping_add(hi.wrapping_sub(lo) >> 1);
            }
        } else {
            mid = lo.wrapping_add(hi.wrapping_sub(lo) >> 1);
        }
    } else {
        mid = count >> 1;
    }
    while lo < hi {
        let k = tr_slot_key(bytes, first, content, mid, kind, &mut ok);
        if !ok {
            return NO_FRAME;
        }
        if k < target {
            lo = mid.wrapping_add(1);
        } else {
            hi = mid;
        }
        mid = lo.wrapping_add(hi.wrapping_sub(lo) >> 1);
    }
    lo
}

/// First slot in a proven `TableLeaf` whose rowid is `>= target`, or `count`.
/// Returns `NO_FRAME` (`0xffff_ffff`) on corrupt pointer/varint (single-register return).
pub fn tr_leaf_slot_ge(bytes: &[u8], first: u64, content: u64, count: u32, target: i64) -> u32 {
    tr_slot_ge(bytes, first, content, count, target, SlotKind::Leaf)
}

/// First slot in a proven `TableBranch` whose rowid is `>= target`, or `count`.
/// Returns `NO_FRAME` (`0xffff_ffff`) on corrupt pointer/varint (single-register return).
pub fn tr_branch_slot_ge(bytes: &[u8], first: u64, content: u64, count: u32, target: i64) -> u32 {
    tr_slot_ge(bytes, first, content, count, target, SlotKind::Branch)
}

/// How a rowid search reads each probe: Key reads only the key varint and
/// is for an edit of a proven snapshot (vs_proven), whose cells admission
/// already checked; Cell checks every probed cell in full, so a malformed
/// one is Corrupt wherever the search lands.
#[derive(Clone, Copy, Debug)]
pub enum Probe {
    Key,
    Cell,
}

/// Checked binary search when the snapshot is not proven (every probed cell is validated).
pub fn tr_rowid_slot_checked(
    bytes: &[u8],
    id: PageId,
    g: Geometry,
    n: Node,
    target: i64,
    strict: bool,
) -> Result<u32, Error> {
    if !valid_geometry(g) {
        return Err(Error::Corrupt);
    }
    let _ = page_id(g, id.raw as u64, MAX_DB_PAGES)?;
    let (mut lo, mut hi) = (0u32, n.count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let (cell, _) = tr_cell_fast(bytes, id, g, n, mid)?;
        let Some(r) = cell.rowid else {
            return Err(Error::Corrupt);
        };
        if r < target || (strict && r == target) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Ok(lo)
}

/// First slot whose rowid is >= target (> when strict).
#[inline]
pub fn tr_rowid_slot(
    page: &[u8],
    id: PageId,
    g: Geometry,
    n: Node,
    target: i64,
    strict: bool,
    probe: Probe,
) -> Result<u32, Error> {
    let usable = g.usable;
    if usable > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    let (bytes, first, content, count) = (
        &page[..usable as usize],
        n.first as u64,
        n.content as u64,
        n.count,
    );
    if content > usable || first + count as u64 * 2 > content {
        return Err(Error::Corrupt);
    }
    if matches!(probe, Probe::Cell) {
        return tr_rowid_slot_checked(bytes, id, g, n, target, strict);
    }
    let want = if strict {
        if target == i64::MAX {
            return Ok(count);
        }
        target + 1
    } else {
        target
    };
    let r = match n.kind {
        NodeKind::TableLeaf => tr_leaf_slot_ge(bytes, first, content, count, want),
        NodeKind::TableBranch => tr_branch_slot_ge(bytes, first, content, count, want),
        _ => return Err(Error::Corrupt),
    };
    if r == NO_FRAME {
        return Err(Error::Corrupt);
    }
    Ok(r)
}

/// Rowid probes read keys only in an edit of the proven snapshot.
#[inline]
pub fn tr_probe(p: &Pager) -> Probe {
    if matches!(p.phase, Phase::Editing) && vs_proven(p) {
        Probe::Key
    } else {
        Probe::Cell
    }
}

/// Checked index-node header (`IndexLeaf` or `IndexBranch`) matching `tr_head`.
#[inline]
pub fn tr_index_head(page: &[u8], id: PageId, g: Geometry, spec: &TreeSpec) -> Result<Node, Error> {
    let u = g.usable;
    if u < MIN_USABLE_SIZE || u > MAX_PAGE_SIZE || u > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    let h = if id.raw == 1 { DB_HEADER_LEN } else { 0 };
    if h.wrapping_add(8) > u {
        return Err(Error::Corrupt);
    }
    let w = load_u64_be(page, h);
    let mark = (w >> 56) as u8;
    let (kind, first) = if mark == PAGE_LEAF_INDEX {
        (NodeKind::IndexLeaf, h.wrapping_add(8))
    } else if mark == PAGE_INTERIOR_INDEX {
        (NodeKind::IndexBranch, h.wrapping_add(12))
    } else {
        return Err(Error::Corrupt);
    };
    if first > u {
        return Err(Error::Corrupt);
    }
    let (count, start) = ((w >> 24) & 0xffff, (w >> 8) & 0xffff);
    let content = if start == 0 {
        if u != MAX_PAGE_SIZE {
            return Err(Error::Corrupt);
        }
        MAX_PAGE_SIZE
    } else {
        start
    };
    if content > u
        || first.wrapping_add(count << 1) > content
        || (count << 2) > u.wrapping_sub(content)
    {
        return Err(Error::Corrupt);
    }
    let block = (w >> 40) & 0xffff;
    if (w & 0xff) > 60 || (block != 0 && (block <= content || block.wrapping_add(4) > u)) {
        return Err(Error::Corrupt);
    }
    if count == 0 && (spec.root != id || matches!(kind, NodeKind::IndexBranch)) {
        return Err(Error::Corrupt);
    }
    let right = if matches!(kind, NodeKind::IndexLeaf) {
        None
    } else {
        Some(node_page_ref(g, id, load_u32_be(page, h.wrapping_add(8)))?)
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

/// Child ordinal `k` of a proven `IndexBranch` inside usable slice `bytes`, avoiding
/// `node_cell` / `checked_cell` for wholly local separator cells.
#[inline]
pub fn tr_index_child_fast(
    bytes: &[u8],
    id: PageId,
    g: Geometry,
    n: Node,
    k: u32,
    max_local: u64,
    lock_pg: u32,
) -> Result<PageId, Error> {
    if k > n.count {
        return Err(Error::Corrupt);
    }
    if k == n.count {
        let Some(r) = n.right else {
            return Err(Error::Corrupt);
        };
        return Ok(r);
    }
    let u = bytes.len() as u64;
    let off = load_u16_be(bytes, n.first as u64 + 2 * k as u64) as u64;
    if off >= n.content as u64 && off + 4 <= u {
        let ch = load_u32_be(bytes, off);
        if ch > 1 && ch != id.raw && ch != lock_pg && (ch as u64) <= MAX_DB_PAGES {
            let (total, body) = if off + 4 < u && bytes[(off + 4) as usize] < 0x80 {
                (bytes[(off + 4) as usize] as u64, off + 5)
            } else {
                page_varint(bytes, off + 4)
            };
            if body != 0 && body <= u && total != 0 && total <= max_local && total <= u - body {
                return Ok(PageId { raw: ch });
            }
        }
    }
    let (cell, _) = tr_cell_fast(bytes, id, g, n, k)?;
    let Some(left) = cell.left else {
        return Err(Error::Corrupt);
    };
    Ok(left)
}

/// General zero-copy binary search loop for local index cells (handles all collations,
/// multi-byte varints/serials, up to 8 terms, and non-sequential/repeated fields).
pub fn tr_record_slot_gen(
    bytes: &[u8],
    id_raw: u32,
    lock_pg: u32,
    first: u64,
    content: u64,
    _count: u32,
    kind: SlotKind,
    max_local: u64,
    probe: &KeyProbe,
    right: &[u8],
    strict: bool,
    lo: &mut u32,
    hi: &mut u32,
    eq_slot: &mut u32,
) -> bool {
    let u = bytes.len() as u64;
    let branch = matches!(kind, SlotKind::Branch);
    let (mut l, mut h, mut eq) = (*lo, *hi, *eq_slot);
    while l < h {
        let mid = l + ((h - l) >> 1);
        let at = first + 2 * mid as u64;
        let off = ((bytes[at as usize] as u64) << 8) | bytes[(at + 1) as usize] as u64;
        if off < content || off >= u || off + 4 > u {
            break;
        }
        let start = if branch {
            let ch = load_u32_be(bytes, off);
            if ch <= 1 || ch == id_raw || ch == lock_pg || ch as u64 > MAX_DB_PAGES {
                break;
            }
            off + 4
        } else {
            off
        };
        let (total, body) = if start < u && bytes[start as usize] < 0x80 {
            (bytes[start as usize] as u64, start + 1)
        } else {
            page_varint(bytes, start)
        };
        if body == 0 || body > u || total == 0 || total > max_local || total > u - body {
            break;
        }
        let ord = compare_probe_local(probe, &bytes[body as usize..(body + total) as usize], right);
        if ord == KP_FALLBACK {
            break;
        }
        if ord < 0 || (strict && ord == 0) {
            l = mid + 1;
        } else {
            if ord == 0 {
                eq = mid;
            }
            h = mid;
        }
    }
    *lo = l;
    *hi = h;
    *eq_slot = eq;
    l == h
}

/// Pure binary search of an index node (`IndexLeaf` or `IndexBranch`) over a borrowed
/// usable page slice `bytes` against a pre-decoded `probe`. Advances `(lo, hi)` and
/// records `eq_slot` whenever `!strict` observes equality. Returns `false` at the first
/// overflow, malformed, or out-of-fast-path cell so the caller can invoke `tr_order`.
#[inline]
pub fn tr_record_slot(
    bytes: &[u8],
    id_raw: u32,
    lock_pg: u32,
    first: u64,
    content: u64,
    count: u32,
    kind: SlotKind,
    max_local: u64,
    probe: &KeyProbe,
    right: &[u8],
    strict: bool,
    lo: &mut u32,
    hi: &mut u32,
    eq_slot: &mut u32,
) -> bool {
    let u = bytes.len() as u64;
    if u > MAX_PAGE_SIZE
        || count > 32768
        || content > u
        || first > content
        || count as u64 * 2 > content - first
        || *hi > count
        || *lo > *hi
    {
        return false;
    }
    if probe.seq && *lo < *hi {
        let sflag: u8 = if strict { 1 } else { 0 };
        if probe.terms == 1 {
            let rt0 = probe.r_types[0];
            let flags = sflag | ((probe.desc_mask & 1) << 1);
            if probe.colls[0] == 0 && kp_is_text(rt0) {
                let ro0 = probe.r_offs[0] as u64;
                let rw0 = (rt0 - 13) >> 1;
                if kp_slot_text1(
                    bytes,
                    id_raw,
                    lock_pg,
                    first,
                    content,
                    count,
                    kind,
                    max_local,
                    &right[ro0 as usize..(ro0 + rw0) as usize],
                    flags,
                    lo,
                    hi,
                    eq_slot,
                ) {
                    return true;
                }
            } else if kp_is_int(rt0)
                && kp_slot_int1(
                    bytes,
                    id_raw,
                    lock_pg,
                    first,
                    content,
                    count,
                    kind,
                    max_local,
                    probe.r_ints[0],
                    flags,
                    lo,
                    hi,
                    eq_slot,
                )
            {
                return true;
            }
        } else if probe.terms == 2 {
            let rt0 = probe.r_types[0];
            let rt1 = probe.r_types[1];
            let flags = sflag | ((probe.desc_mask & 3) << 1);
            if probe.colls[0] == 0 && kp_is_text(rt0) && kp_is_int(rt1) {
                let ro0 = probe.r_offs[0] as u64;
                let rw0 = (rt0 - 13) >> 1;
                if kp_slot_text_int2(
                    bytes,
                    id_raw,
                    lock_pg,
                    first,
                    content,
                    count,
                    kind,
                    max_local,
                    &right[ro0 as usize..(ro0 + rw0) as usize],
                    probe.r_ints[1],
                    flags,
                    lo,
                    hi,
                    eq_slot,
                ) {
                    return true;
                }
            } else if kp_is_int(rt0)
                && kp_is_int(rt1)
                && kp_slot_int_int2(
                    bytes,
                    id_raw,
                    lock_pg,
                    first,
                    content,
                    count,
                    kind,
                    max_local,
                    probe.r_ints[0],
                    probe.r_ints[1],
                    flags,
                    lo,
                    hi,
                    eq_slot,
                )
            {
                return true;
            }
        }
    }
    tr_record_slot_gen(
        bytes, id_raw, lock_pg, first, content, count, kind, max_local, probe, right, strict, lo,
        hi, eq_slot,
    )
}

/// Cold continuation of an index binary search after hitting an overflow, malformed, or
/// non-fast-path cell at `mid = lo + ((hi - lo) >> 1)`. Refreshes `t` after every
/// `tr_order` so callers retain a valid ticket even under a tiny 4-frame pool.
pub fn tr_search_record_slow(
    p: &mut Pager,
    spec: &TreeSpec,
    at: VisibilityAt,
    id: PageId,
    t: &mut Ticket,
    n: Node,
    probe: &KeyProbe,
    right: &[u8],
    terms: u32,
    strict: bool,
    lo: &mut u32,
    hi: &mut u32,
    eq_slot: &mut u32,
    tmp: &mut Decode,
) -> Result<(u32, bool), Error> {
    let g = p.pool.geometry;
    let u = g.usable;
    let branch = matches!(n.kind, NodeKind::IndexBranch);
    let sk = if branch {
        SlotKind::Branch
    } else {
        SlotKind::Leaf
    };
    let fast_ok = probe.valid
        && (matches!(n.kind, NodeKind::IndexLeaf) || branch)
        && valid_geometry(g)
        && id.raw != 0
        && (id.raw as u64) <= MAX_DB_PAGES
        && !is_lock_page(g, id.raw as u64);
    let max_local = if fast_ok { (u - 12) * 64 / 255 - 23 } else { 0 };
    let lock_pg = if fast_ok { lock_page(g) as u32 } else { 0 };
    while *lo < *hi {
        let mid = *lo + (*hi - *lo) / 2;
        let o = tr_order(p, spec, at, id, n, mid, Key::Record(right, terms), tmp)?;
        if matches!(o, Ordering::Less) || (strict && matches!(o, Ordering::Equal)) {
            *lo = mid + 1;
        } else {
            if matches!(o, Ordering::Equal) {
                *eq_slot = mid;
            }
            *hi = mid;
        }
        // Overflow reads inside `tr_order` may evict `t` under a tiny pool.
        *t = fetch(p, id, at, ReadHint::Seek)?;
        if fast_ok && *lo < *hi {
            let done = {
                let page = page_view(p, *t)?;
                if u <= page.len() as u64 {
                    tr_record_slot(
                        &page[..u as usize],
                        id.raw,
                        lock_pg,
                        n.first as u64,
                        n.content as u64,
                        n.count,
                        sk,
                        max_local,
                        probe,
                        right,
                        strict,
                        lo,
                        hi,
                        eq_slot,
                    )
                } else {
                    false
                }
            };
            if done {
                break;
            }
        }
    }
    Ok((*lo, *eq_slot == *lo))
}

pub fn tr_key_fits(spec: &TreeSpec, key: Key<'_>) -> Result<(), Error> {
    let table = node_table_tree(spec.kind);
    match key {
        Key::Rowid(_) => {
            if !table {
                return Err(Error::Corrupt);
            };
            Ok(())
        }
        Key::Record(_, terms) => {
            if table || terms == 0 || terms as u64 > spec.order.len() as u64 {
                return Err(Error::Corrupt);
            };
            Ok(())
        }
    }
}
