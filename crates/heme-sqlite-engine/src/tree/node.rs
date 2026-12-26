pub mod edit;
pub use edit::*;

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    TableLeaf,
    TableBranch,
    IndexLeaf,
    IndexBranch,
}

#[derive(Clone, Copy, Debug)]
pub struct Payload {
    pub page: PageId,
    pub off: u32,
    pub total: u64,
    pub local: u32,
    pub first: Option<PageId>,
}

#[derive(Debug)]
pub struct Decode {
    pub left: Rec,
    pub right: Rec,
    pub bytes: Bytes,
    pub aux: Bytes,
}

#[derive(Debug)]
pub struct LayoutScratch {
    pub occupied: Vec<u64>,
    pub starts: Vec<u32>,
    pub ends: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub first: u32,
    pub count: u32,
    pub content: u32,
    pub right: Option<PageId>,
    pub free_bytes: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct LocalCell {
    pub begin: u32,
    pub end: u32,
    pub left: Option<PageId>,
    pub rowid: Option<i64>,
}

#[derive(Clone, Copy, Debug)]
pub enum NodeSite {
    Root(PageId),
    Child,
}

pub fn count_ok(site: NodeSite, kind: NodeKind, count: u32) -> bool {
    if count != 0 {
        return true;
    }
    match site {
        NodeSite::Child => false,
        NodeSite::Root(id) => match kind {
            NodeKind::TableBranch => id.raw == 1,
            NodeKind::IndexBranch => false,
            NodeKind::TableLeaf | NodeKind::IndexLeaf => true,
        },
    }
}

/// The page-type byte as the one node kind it names; there is no fifth page type.
#[inline]
pub fn node_kind(mark: u8) -> Result<NodeKind, Error> {
    if mark == PAGE_LEAF_TABLE {
        return Ok(NodeKind::TableLeaf);
    }
    if mark == PAGE_INTERIOR_TABLE {
        return Ok(NodeKind::TableBranch);
    }
    if mark == PAGE_LEAF_INDEX {
        return Ok(NodeKind::IndexLeaf);
    }
    if mark == PAGE_INTERIOR_INDEX {
        return Ok(NodeKind::IndexBranch);
    }
    Err(Error::Corrupt)
}

/// Schema and rowid trees store table pages. A clustered (WITHOUT ROWID) table and a
/// secondary index both store index pages.
#[inline]
pub fn node_table_tree(kind: TreeKind) -> bool {
    match kind {
        TreeKind::Schema => true,
        TreeKind::Rowids(_) => true,
        TreeKind::Clustered(_) => false,
        TreeKind::Secondary(_) => false,
    }
}

/// A child or first-overflow page coordinate: one-based, inside the protocol bound, off the lock
/// gap, and never the page that names it. Logical extent and single ownership are admission's
/// facts, not a local cell's.
pub fn node_page_ref(g: Geometry, owner: PageId, raw: u32) -> Result<PageId, Error> {
    let child = page_id(g, raw as u64, MAX_DB_PAGES)?;
    if child.raw == 1 || child == owner {
        return Err(Error::Corrupt);
    }
    Ok(child)
}

/// Each checked extent consumes disjoint bits in the reusable occupancy map.
/// Span masks make a 64 KiB payload cost one operation per word, not per byte.
#[inline]
pub fn node_mark_span(bits: &mut Vec<u64>, start: u64, end: u64, usable: u64) -> Result<(), Error> {
    if usable > MAX_PAGE_SIZE || start >= end || end > usable {
        return Err(Error::Corrupt);
    }
    let (mut word, last) = (start >> 6, end.wrapping_sub(1) >> 6);
    let blen = bits.len() as u64;
    if last >= blen {
        return Err(Error::Corrupt);
    }
    let bs = &mut bits[..blen as usize];
    let mut mask = u64::MAX << (start & 63);
    while word < last {
        let cur = bs[word as usize];
        if cur & mask != 0 {
            return Err(Error::Corrupt);
        }
        bs[word as usize] = cur | mask;
        word = word.wrapping_add(1);
        mask = u64::MAX;
    }
    mask &= u64::MAX >> (64u64.wrapping_sub(end & 63) & 63);
    let cl = bs[last as usize];
    if cl & mask != 0 {
        return Err(Error::Corrupt);
    }
    bs[last as usize] = cl | mask;
    Ok(())
}

/// The checked local/overflow split of one payload: the offset just past the cell body and the
/// payload itself. A link exists exactly when the body does not fit, and must name a real page;
/// the chain behind it is admission's.
#[inline]
pub fn node_payload(
    page: &[u8],
    owner: PageId,
    g: Geometry,
    kind: PayloadKind,
    body: u64,
    total: u64,
) -> Result<(u64, Payload), Error> {
    let local: u64 = local_extent(page, body, total, g.usable, kind)?;
    let first = if local < total {
        Some(node_page_ref(g, owner, be32(page, body + local)?)?)
    } else {
        None
    };
    let stop = body + local + (if local < total { 4 } else { 0 });
    Ok((
        stop,
        Payload {
            page: owner,
            off: body as u32,
            total,
            local: local as u32,
            first,
        },
    ))
}

/// Both callers drain the same checked layout pass. Only exhaustion
/// certifies the node. The editor retains extents; writer admission can
/// consume inline records immediately, before any other page is fetched.
#[derive(Clone, Copy, Debug)]
pub struct LayoutPass {
    pub node: Node,
    pub next: u64,
    pub remaining: u64,
    pub max_local: u64,
    pub top: u64,
}

#[cold]
pub fn layout_init_bitmap(tmp: &mut LayoutScratch, u: u64) {
    if u > MAX_PAGE_SIZE {
        return;
    }
    let words = u.wrapping_add(63) >> 6;
    if tmp.occupied.len() as u64 >= words {
        tmp.occupied.truncate(words as usize);
        let bits = &mut tmp.occupied[..words as usize];
        bits.fill(0);
        return;
    }
    if (tmp.occupied.capacity() as u64) < words {
        tmp.occupied = vec![0; words as usize];
        return;
    }
    tmp.occupied.clear();
    tmp.occupied.reserve(words as usize);
    while (tmp.occupied.len() as u64) < words {
        tmp.occupied.push(0);
    }
}

pub fn check_node(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    tmp: &mut LayoutScratch,
) -> Result<Node, Error> {
    let mut pass = begin_layout(page, id, g, spec, tmp)?;
    // Public callers also receive the complete byte ownership map.
    if tmp.occupied.is_empty() {
        layout_init_bitmap(tmp, g.usable);
    }
    pass.top = 0;
    while let Some((cell, _)) = layout_next(page, id, g, tmp, &mut pass)? {
        tmp.starts.push(cell.begin);
        tmp.ends.push(cell.end);
    }
    Ok(pass.node)
}

pub fn begin_layout(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    tmp: &mut LayoutScratch,
) -> Result<LayoutPass, Error> {
    if !valid_geometry(g) {
        return Err(Error::Corrupt);
    }
    let _ = page_id(g, id.raw as u64, MAX_DB_PAGES)?;
    let u = g.usable;
    if u > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    let bytes = &page[..u as usize];
    let h = page_header_off(id.raw);
    let mut node = tr_head(bytes, id, g, spec)?;
    let frag = bytes[h.wrapping_add(7) as usize] as u64;
    let content = node.content as u64;
    tmp.starts.clear();
    tmp.ends.clear();
    let mut block = load_u16_be(bytes, h.wrapping_add(1)) as u64;
    if block != 0 {
        layout_init_bitmap(tmp, u);
    } else {
        tmp.occupied.clear();
    }
    let mut blocked = 0u64;
    while block != 0 {
        // A cell always precedes the first freeblock (freeSpace absorbs a
        // block at the content start; defragmentPage rejects one).
        if block <= content || block.wrapping_add(4) > u {
            return Err(Error::Corrupt);
        }
        let hdr = load_u32_be(bytes, block);
        let next = (hdr >> 16) as u64;
        let size = (hdr & 0xffff) as u64;
        if size < 4 || size > u.wrapping_sub(block) {
            return Err(Error::Corrupt);
        }
        if next != 0 && next < block.wrapping_add(size) {
            return Err(Error::Corrupt);
        }
        node_mark_span(&mut tmp.occupied, block, block.wrapping_add(size), u)?;
        blocked = blocked.wrapping_add(size);
        block = next;
    }
    if blocked.wrapping_add(frag) > u.wrapping_sub(content) {
        return Err(Error::Corrupt);
    }
    let spare =
        content.wrapping_sub((node.first as u64).wrapping_add((node.count as u64).wrapping_mul(2)));
    node.free_bytes = spare.wrapping_add(blocked).wrapping_add(frag) as u32;
    // A leaf payload up to X bytes is wholly local (local_payload_size).
    let max_local: u64 = match node.kind {
        NodeKind::TableLeaf => u.wrapping_sub(35),
        NodeKind::IndexLeaf => (u.wrapping_sub(12).wrapping_mul(64) / 255).wrapping_sub(23),
        NodeKind::TableBranch | NodeKind::IndexBranch => 0,
    };
    Ok(LayoutPass {
        node,
        next: 0,
        remaining: u
            .wrapping_sub(content)
            .wrapping_sub(blocked)
            .wrapping_sub(frag),
        max_local,
        top: if blocked == 0 { u } else { 0 },
    })
}

/// Consecutive descending cells form a single owned suffix. If an
/// offset breaks that run, claim the entire prefix of visited cells
/// before checking the new one. Freeblocks always start in bitmap mode.
#[inline]
pub fn layout_claim(
    tmp: &mut LayoutScratch,
    pass: &mut LayoutPass,
    off: u64,
    end: u64,
    u: u64,
) -> Result<(), Error> {
    if pass.top != 0 {
        if end == pass.top {
            pass.top = off;
            return Ok(());
        }
        if tmp.occupied.is_empty() {
            layout_init_bitmap(tmp, u);
        }
        if pass.top < u {
            node_mark_span(&mut tmp.occupied, pass.top, u, u)?;
        }
        pass.top = 0;
    } else if tmp.occupied.is_empty() {
        layout_init_bitmap(tmp, u);
    }
    node_mark_span(&mut tmp.occupied, off, end, u)
}

#[inline]
pub fn layout_next(
    page: &[u8],
    id: PageId,
    g: Geometry,
    tmp: &mut LayoutScratch,
    pass: &mut LayoutPass,
) -> Result<Option<(LocalCell, Option<Payload>)>, Error> {
    let h = pass.node;
    if pass.next == h.count as u64 {
        // SQLite's law (btreeComputeFreeSpace, integrity_check): the bytes
        // no cell or freeblock covers total exactly the fragment count. Runs
        // of four or more are legal; stock defragmentPage's two-block slide
        // joins a fragment before the first block to one after it.
        if pass.remaining != 0 {
            return Err(Error::Corrupt);
        }
        return Ok(None);
    }
    let off = be16(page, h.first as u64 + 2 * pass.next)? as u64;
    if off < h.content as u64 || off >= g.usable {
        return Err(Error::Corrupt);
    }
    let (cell, payload) = node_cell(&page[..g.usable as usize], id, g, h.kind, off as u32)?;
    let len = cell.end as u64 - off;
    if len > pass.remaining {
        return Err(Error::Corrupt);
    }
    layout_claim(tmp, pass, off, cell.end as u64, g.usable)?;
    pass.next += 1;
    pass.remaining -= len;
    Ok(Some((cell, payload)))
}

/// A wholly local leaf payload: `page[body..(body + total)]`.
#[derive(Clone, Copy, Debug)]
pub struct LocalLeaf {
    pub rowid: i64,
    pub body: u64,
    pub total: u64,
}

/// Out-of-line decoder for 4..9-byte (or truncated) SQLite varints.
pub fn page_varint_slow(page: &[u8], at: u64) -> (u64, u64) {
    let mut v = 0u64;
    let mut i = at;
    while i < page.len() as u64 {
        let c = page[i as usize];
        if i == at + 8 {
            return ((v << 8) | c as u64, i + 1);
        }
        v = (v << 7) | (c & 0x7f) as u64;
        if c < 0x80 {
            return (v, i + 1);
        }
        i += 1;
    }
    (0, 0)
}

/// (value, next) of a varint inside the page; next is 0 past its end.
/// Fast-paths 1..3-byte varints (values < 2,097,152) inline and keeps the loop cold.
#[inline]
pub fn page_varint(page: &[u8], at: u64) -> (u64, u64) {
    if at < page.len() as u64 {
        let b0 = page[at as usize];
        if b0 < 0x80 {
            return (b0 as u64, at.wrapping_add(1));
        }
        if at.wrapping_add(1) < page.len() as u64 {
            let b1 = page[at.wrapping_add(1) as usize];
            let v1 = (((b0 & 0x7f) as u64) << 7) | (b1 & 0x7f) as u64;
            if b1 < 0x80 {
                return (v1, at.wrapping_add(2));
            }
            if at.wrapping_add(2) < page.len() as u64 {
                let b2 = page[at.wrapping_add(2) as usize];
                if b2 < 0x80 {
                    return ((v1 << 7) | b2 as u64, at.wrapping_add(3));
                }
            }
        }
    }
    page_varint_slow(page, at)
}

/// layout_next for the common leaf cell, without building a LocalCell or
/// Payload. `page` is exactly the usable page. Any other shape returns false
/// with the pass untouched; layout_next then checks that cell and reports it.
#[inline]
pub fn layout_local(
    page: &[u8],
    tmp: &mut LayoutScratch,
    pass: &mut LayoutPass,
    out: &mut LocalLeaf,
) -> Result<bool, Error> {
    let h = pass.node;
    let u = page.len() as u64;
    if pass.next >= h.count as u64 || pass.max_local == 0 {
        return Ok(false);
    }
    // begin_layout put the pointer array below content <= usable.
    let at = (h.first as u64).wrapping_add(2u64.wrapping_mul(pass.next));
    let off = load_u16_be(page, at) as u64;
    if off < h.content as u64 || off >= u {
        return Ok(false);
    }
    let (total, key) = page_varint(page, off);
    if key == 0 || total == 0 || total > pass.max_local {
        return Ok(false);
    }
    let (rowid, body) = if matches!(h.kind, NodeKind::TableLeaf) {
        page_varint(page, key)
    } else {
        (0, key)
    };
    if body == 0 {
        return Ok(false);
    }
    let stop = body.wrapping_add(total);
    let end = stop.max(off.wrapping_add(4));
    if end > u || end.wrapping_sub(off) > pass.remaining {
        return Ok(false);
    }
    layout_claim(tmp, pass, off, end, u)?;
    pass.next = pass.next.wrapping_add(1);
    pass.remaining = pass.remaining.wrapping_sub(end.wrapping_sub(off));
    *out = LocalLeaf {
        rowid: rowid as i64,
        body,
        total,
    };
    Ok(true)
}

/// A missing physical page is Truncated. Once the whole usable page (or
/// record header) is in hand, a varint running off its end is malformed.
#[inline]
pub fn layout_error(e: Error) -> Error {
    if matches!(e, Error::Truncated) {
        Error::Corrupt
    } else {
        e
    }
}

#[inline]
pub fn cell_varint(bytes: &[u8], at: u64) -> Result<(u64, u64), Error> {
    varint(bytes, at).map_err(|e| layout_error(e))
}

/// Half-open extent (including minimum padding); no payload on table branches.
pub fn checked_cell(
    page: &[u8],
    id: PageId,
    g: Geometry,
    kind: NodeKind,
    off: u32,
) -> Result<(LocalCell, Option<Payload>), Error> {
    if !valid_geometry(g) {
        return Err(Error::Corrupt);
    }
    let _ = page_id(g, id.raw as u64, MAX_DB_PAGES)?;
    let u = g.usable;
    if u > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    node_cell(&page[..u as usize], id, g, kind, off)
}

/// All offsets are relative to the already bounded usable page.
#[inline]
pub fn node_cell(
    bytes: &[u8],
    id: PageId,
    g: Geometry,
    kind: NodeKind,
    off: u32,
) -> Result<(LocalCell, Option<Payload>), Error> {
    let u = g.usable;
    let begin = off as u64;
    if begin >= u {
        return Err(Error::Corrupt);
    }
    let (left, rowid, payload, stop) = match kind {
        NodeKind::TableBranch => {
            if begin + 4 > u {
                return Err(Error::Corrupt);
            }
            let child = node_page_ref(g, id, be32(bytes, begin)?)?;
            let (key, next) = cell_varint(bytes, begin + 4)?;
            (Some(child), Some(key as i64), None, next)
        }
        NodeKind::TableLeaf => {
            let (total, at) = cell_varint(bytes, begin)?;
            let (key, body) = cell_varint(bytes, at)?;
            let (stop, payload) = node_payload(bytes, id, g, PayloadKind::Table, body, total)?;
            (None, Some(key as i64), Some(payload), stop)
        }
        NodeKind::IndexLeaf => {
            let (total, body) = cell_varint(bytes, begin)?;
            let (stop, payload) = node_payload(bytes, id, g, PayloadKind::Index, body, total)?;
            (None, None, Some(payload), stop)
        }
        NodeKind::IndexBranch => {
            if begin + 4 > u {
                return Err(Error::Corrupt);
            }
            let child = node_page_ref(g, id, be32(bytes, begin)?)?;
            let (total, body) = cell_varint(bytes, begin + 4)?;
            let (stop, payload) = node_payload(bytes, id, g, PayloadKind::Index, body, total)?;
            (Some(child), None, Some(payload), stop)
        }
    };
    // Cells are at least four bytes on disk; the short ones are padded.
    let end: u64 = if stop < begin + 4 { begin + 4 } else { stop };
    if end > u {
        return Err(Error::Corrupt);
    }
    Ok((
        LocalCell {
            begin: off,
            end: end as u32,
            left,
            rowid,
        },
        payload,
    ))
}

#[inline]
pub fn checked_record(prefix: &[u8], total: u64, rec: &mut Rec) -> Result<(), Error> {
    checked_record_inner(prefix, total, rec)
}

pub fn checked_record_inner(prefix: &[u8], total: u64, rec: &mut Rec) -> Result<(), Error> {
    // A header holds one serial per byte at most, so its own length bounds the walk.
    rec.body = record_prefix(
        prefix,
        total,
        prefix.len() as u64,
        &mut rec.types,
        &mut rec.offs,
    )
    .map_err(|e| layout_error(e))?;
    Ok(())
}

/// SQLite caps fragmented free bytes per B-tree page at 60; pageFindSlot only
/// absorbs a 1..3-byte leftover when at most 57 fragment bytes remain.
pub const MAX_FRAG_BYTES: u64 = 60;

pub const MAX_FRAG_FAST: u64 = 57;

// ---- local edit planner --------------------------------------------------------
// Semantics follow SQLite's allocateSpace / pageFindSlot / freeSpace /
// defragmentPage exactly, so every resulting layout is determined.
/// One local edit of a checked node, by directory slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalEdit {
    Insert(u32),
    Remove(u32),
    Swap(u32),
}

// ---- leaf-local node image helpers ---------------------------------------------
//
// A planned image is one page's whole usable region [low, U): the node header
// opens it and every stored offset keeps the page-relative value SQLite wrote.
// The planners reproduce SQLite's dropCell / freeSpace / insertCell /
// allocateSpace / pageFindSlot / defragmentPage on that image, then emit one
// Copy per changed byte run.
/// Header bytes of a node kind: 8 on a leaf, 12 on an interior page.
#[inline]
pub fn ne_width(kind: NodeKind) -> u64 {
    if matches!(kind, NodeKind::TableBranch) || matches!(kind, NodeKind::IndexBranch) {
        12
    } else {
        8
    }
}

/// A big-endian u16 at page-relative offset of a node image.
#[inline]
pub fn ne_u16(img: &Bytes, low: u64, at: u64) -> Result<u64, Error> {
    if at < low || at + 2 > low + img.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok(be16(img, at - low)? as u64)
}

#[inline]
pub fn ne_put16(img: &mut Bytes, low: u64, at: u64, v: u64) -> Result<(), Error> {
    if at < low || at + 2 > low + img.len() as u64 || v > 0xffff {
        return Err(Error::Corrupt);
    }
    store_u16_be(img, at - low, v as u16);
    Ok(())
}

/// Page-relative offset of directory entry i.
#[inline]
pub fn ne_slot(low: u64, width: u64, i: u64) -> u64 {
    low + width + 2 * i
}

#[inline]
pub fn ne_count(img: &Bytes, low: u64) -> Result<u64, Error> {
    ne_u16(img, low, low + 3)
}

/// Fragmented-byte count; the node header opens the image.
#[inline]
pub fn ne_frags(img: &Bytes) -> Result<u64, Error> {
    if img.len() < 8 {
        return Err(Error::Corrupt);
    }
    Ok(img[7] as u64)
}

#[inline]
pub fn ne_put_frags(img: &mut Bytes, v: u64) -> Result<(), Error> {
    if img.len() < 8 || v > MAX_FRAG_BYTES {
        return Err(Error::Corrupt);
    }
    img[7] = v as u8;
    Ok(())
}

#[inline]
pub fn ne_fb_head(img: &Bytes, low: u64) -> Result<u64, Error> {
    ne_u16(img, low, low + 1)
}

/// The bytes of one node under edit at page-relative offsets: a detached
/// image of [low, usable) (`std.bytes.Bytes`, which reads no page; pass b"")
/// or a page plus the writes planned against it so far (`Encoded`). One
/// freeSpace, pageFindSlot and allocateSpace runs over either.
pub trait NodeBytes {
    fn node_u16(&self, page: &[u8], low: u64, usable: u64, at: u64) -> Result<u64, Error>;
    fn node_frags(&self, page: &[u8], low: u64) -> Result<u64, Error>;
    fn node_put16(&mut self, low: u64, usable: u64, at: u64, v: u64) -> Result<(), Error>;
    fn node_put_frags(&mut self, low: u64, v: u64) -> Result<(), Error>;
    fn node_put_cell(&mut self, low: u64, at: u64, cell: &[u8]);
    fn node_shift(&mut self, low: u64, dst: u64, src: u64, n: u64) -> Result<(), Error>;
}

impl NodeBytes for Bytes {
    fn node_u16(&self, _page: &[u8], low: u64, _usable: u64, at: u64) -> Result<u64, Error> {
        ne_u16(self, low, at)
    }
    fn node_frags(&self, _page: &[u8], _low: u64) -> Result<u64, Error> {
        ne_frags(self)
    }
    fn node_put16(&mut self, low: u64, _usable: u64, at: u64, v: u64) -> Result<(), Error> {
        ne_put16(self, low, at, v)
    }
    fn node_put_frags(&mut self, _low: u64, v: u64) -> Result<(), Error> {
        ne_put_frags(self, v)
    }
    fn node_put_cell(&mut self, low: u64, at: u64, cell: &[u8]) {
        ne_place(self, low, at, cell);
    }
    fn node_shift(&mut self, low: u64, dst: u64, src: u64, n: u64) -> Result<(), Error> {
        ne_move(self, low, dst, src, n)
    }
}

/// Mutable NodeBytes directly over one frame's slab at offset `base`.
#[derive(Debug)]
pub struct SlabBytes {
    pub bytes: Bytes,
    pub base: u64,
}

impl NodeBytes for SlabBytes {
    fn node_u16(&self, _page: &[u8], low: u64, usable: u64, at: u64) -> Result<u64, Error> {
        if at < low || at + 2 > usable || self.base + at + 2 > self.bytes.len() as u64 {
            return Err(Error::Corrupt);
        }
        Ok(be16(&self.bytes, self.base + at)? as u64)
    }
    fn node_frags(&self, _page: &[u8], low: u64) -> Result<u64, Error> {
        if self.base + low + 7 >= self.bytes.len() as u64 {
            return Err(Error::Corrupt);
        }
        Ok(self.bytes[(self.base + low + 7) as usize] as u64)
    }
    fn node_put16(&mut self, low: u64, usable: u64, at: u64, v: u64) -> Result<(), Error> {
        if at < low || at + 2 > usable || self.base + at + 2 > self.bytes.len() as u64 || v > 0xffff
        {
            return Err(Error::Corrupt);
        }
        store_u16_be(&mut self.bytes, self.base + at, v as u16);
        Ok(())
    }
    fn node_put_frags(&mut self, low: u64, v: u64) -> Result<(), Error> {
        if self.base + low + 7 >= self.bytes.len() as u64 || v > MAX_FRAG_BYTES {
            return Err(Error::Corrupt);
        }
        self.bytes[(self.base + low + 7) as usize] = v as u8;
        Ok(())
    }
    fn node_put_cell(&mut self, _low: u64, at: u64, cell: &[u8]) {
        copy_bytes(&mut self.bytes, self.base + at, cell, 0, cell.len() as u64);
        for k in cell.len() as u64..4 {
            self.bytes[(self.base + at + k) as usize] = 0;
        }
    }
    fn node_shift(&mut self, _low: u64, dst: u64, src: u64, n: u64) -> Result<(), Error> {
        copy_within(&mut self.bytes, self.base + dst, self.base + src, n);
        Ok(())
    }
}

/// The content start a header word spells; 0 means 65,536 on a full page.
#[inline]
pub fn node_content<S: NodeBytes>(
    io: &S,
    page: &[u8],
    low: u64,
    usable: u64,
) -> Result<u64, Error> {
    let raw = io.node_u16(page, low, usable, low + 5)?;
    if raw != 0 {
        return Ok(raw);
    }
    if usable != MAX_PAGE_SIZE {
        return Err(Error::Corrupt);
    }
    Ok(MAX_PAGE_SIZE)
}

#[inline]
pub fn node_put_content<S: NodeBytes>(
    io: &mut S,
    low: u64,
    usable: u64,
    at: u64,
) -> Result<(), Error> {
    let word: u64 = if at == MAX_PAGE_SIZE { 0 } else { at };
    io.node_put16(low, usable, low + 5, word)
}

/// The stored extent [off, end) of the cell at page-relative off of an image
/// starting at low (minimum-size padding included), and whether its payload
/// is wholly local.
pub fn ne_span(bytes: &[u8], low: u64, off: u64, usable: u64) -> Result<(u64, u64, bool), Error> {
    if off < low || off >= usable || bytes.is_empty() {
        return Err(Error::Corrupt);
    }
    let kind = node_kind(bytes[0])?;
    let at = off - low;
    let (body, total, payload) = match kind {
        NodeKind::TableBranch => {
            let (_, next) = cell_varint(bytes, at + 4)?;
            (next, 0, PayloadKind::Table)
        }
        NodeKind::TableLeaf => {
            let (total, key) = cell_varint(bytes, at)?;
            let (_, body) = cell_varint(bytes, key)?;
            (body, total, PayloadKind::Table)
        }
        NodeKind::IndexLeaf => {
            let (total, body) = cell_varint(bytes, at)?;
            (body, total, PayloadKind::Index)
        }
        NodeKind::IndexBranch => {
            let (total, body) = cell_varint(bytes, at + 4)?;
            (body, total, PayloadKind::Index)
        }
    };
    let local = if matches!(kind, NodeKind::TableBranch) {
        0u64
    } else {
        local_payload_size(payload, total, usable)
    };
    let link: u64 = if local < total { 4 } else { 0 };
    let end = low + body + local + link;
    let least = off + 4;
    let last: u64 = if least > end { least } else { end };
    if last > usable {
        return Err(Error::Corrupt);
    }
    Ok((off, last, local == total))
}

/// overlap-safe move of len bytes inside the image.
pub fn ne_move(img: &mut Bytes, low: u64, dst: u64, src: u64, len: u64) -> Result<(), Error> {
    if len == 0 {
        return Ok(());
    }
    if dst < low
        || src < low
        || dst + len > low + img.len() as u64
        || src + len > low + img.len() as u64
    {
        return Err(Error::Corrupt);
    }
    copy_within(img, dst - low, src - low, len);
    Ok(())
}

/// nFree of a node whose pointer array ends at gap: the gap below the content
/// start, every freeblock and the fragments.
pub fn node_free_bounded<S: NodeBytes>(
    io: &S,
    page: &[u8],
    low: u64,
    usable: u64,
    gap: u64,
    limit: u64,
) -> Result<u64, Error> {
    let content = node_content(io, page, low, usable)?;
    if content < gap {
        return Err(Error::Corrupt);
    }
    let mut total = content - gap + io.node_frags(page, low)?;
    if total >= limit {
        return Ok(total);
    }
    let mut block = io.node_u16(page, low, usable, low + 1)?;
    let mut seen = 0u64;
    while block != 0 {
        total += io.node_u16(page, low, usable, block + 2)?;
        if total >= limit {
            return Ok(total);
        }
        block = io.node_u16(page, low, usable, block)?;
        seen += 1;
        if seen > usable / 4 {
            return Err(Error::Corrupt);
        }
    }
    Ok(total)
}

#[inline]
pub fn node_free<S: NodeBytes>(
    io: &S,
    page: &[u8],
    low: u64,
    usable: u64,
    gap: u64,
) -> Result<u64, Error> {
    node_free_bounded(io, page, low, usable, gap, u64::MAX)
}

#[inline]
pub fn node_free_at_least<S: NodeBytes>(
    io: &S,
    page: &[u8],
    low: u64,
    usable: u64,
    gap: u64,
    limit: u64,
) -> Result<bool, Error> {
    Ok(node_free_bounded(io, page, low, usable, gap, limit)? >= limit)
}

/// SQLite's freeSpace: find the freeblock after start, absorb it when at most
/// three fragment bytes separate them, absorb into the previous block the same
/// way, then either raise the content start or link the new block.
pub fn node_free_space<S: NodeBytes>(
    io: &mut S,
    page: &[u8],
    low: u64,
    usable: u64,
    start: u64,
    len: u64,
) -> Result<(), Error> {
    let mut size = len;
    let mut first = start;
    let mut end = start + len;
    if start < low || end > usable {
        return Err(Error::Corrupt);
    }
    let mut link = low + 1;
    let mut after = 0u64;
    let mut nfrag = 0u64;
    if io.node_u16(page, low, usable, low + 1)? != 0 {
        after = io.node_u16(page, low, usable, link)?;
        while after < first {
            if after <= link {
                if after == 0 {
                    break;
                }
                return Err(Error::Corrupt);
            }
            link = after;
            after = io.node_u16(page, low, usable, link)?;
        }
        if after > usable - 4 {
            return Err(Error::Corrupt);
        }
        if after != 0 && end + 3 >= after {
            if end > after {
                return Err(Error::Corrupt);
            }
            nfrag = after - end;
            end = after + io.node_u16(page, low, usable, after + 2)?;
            if end > usable {
                return Err(Error::Corrupt);
            }
            size = end - first;
            after = io.node_u16(page, low, usable, after)?;
        }
        if link > low + 1 {
            let link_end = link + io.node_u16(page, low, usable, link + 2)?;
            if link_end + 3 >= first {
                if link_end > first {
                    return Err(Error::Corrupt);
                }
                nfrag += first - link_end;
                size = end - link;
                first = link;
            }
        }
        let frags = io.node_frags(page, low)?;
        if nfrag > frags {
            return Err(Error::Corrupt);
        }
        io.node_put_frags(low, frags - nfrag)?;
    }
    let content = node_content(io, page, low, usable)?;
    if first <= content {
        if first < content || link != low + 1 {
            return Err(Error::Corrupt);
        }
        io.node_put16(low, usable, low + 1, after)?;
        node_put_content(io, low, usable, end)?;
        return Ok(());
    }
    io.node_put16(low, usable, link, first)?;
    io.node_put16(low, usable, first, after)?;
    io.node_put16(low, usable, first + 2, size)
}

/// SQLite's dropCell after freeSpace: later pointers shift down one place; the
/// last cell's removal resets the header to an empty page.
pub fn ne_drop_slot(
    img: &mut Bytes,
    low: u64,
    usable: u64,
    width: u64,
    slot: u64,
) -> Result<(), Error> {
    let count = ne_count(img, low)?;
    if slot >= count {
        return Err(Error::Corrupt);
    }
    if count == 1 {
        for k in 1..5u64 {
            img[k as usize] = 0;
        }
        ne_put_frags(img, 0)?;
        node_put_content(img, low, usable, usable)?;
        return Ok(());
    }
    let at = ne_slot(low, width, slot);
    ne_move(img, low, at, at + 2, 2 * (count - 1 - slot))?;
    ne_put16(img, low, low + 3, count - 1)
}

/// Open the directory hole at slot for the cell now stored at at.
pub fn ne_insert_slot(
    img: &mut Bytes,
    low: u64,
    width: u64,
    slot: u64,
    at: u64,
) -> Result<(), Error> {
    let count = ne_count(img, low)?;
    if slot > count {
        return Err(Error::Corrupt);
    }
    let hole = ne_slot(low, width, slot);
    ne_move(img, low, hole + 2, hole, 2 * (count - slot))?;
    ne_put16(img, low, hole, at)?;
    ne_put16(img, low, low + 3, count + 1)
}

/// SQLite's defragmentPage. With at most two freeblocks and at most nmax
/// fragment bytes (fast is true) it slides the cell runs over the blocks and
/// keeps the fragments; otherwise it repacks every cell in directory order
/// from the usable end (cell 0 highest) with zero fragments. Either way the
/// freeblock list empties and [directory end, content) is zeroed.
pub fn ne_defragment(
    img: &mut Bytes,
    low: u64,
    usable: u64,
    fast: bool,
    nmax: u64,
) -> Result<(), Error> {
    let kind = node_kind(img[0])?;
    let width = ne_width(kind);
    let count = ne_count(img, low)?;
    let first = low + width + 2 * count;
    let nfree = node_free(img, b"", low, usable, first)?;
    let mut brk = 0u64;
    let mut slid = false;
    let f1 = ne_fb_head(img, low)?;
    if fast && ne_frags(img)? <= nmax && f1 != 0 {
        if f1 > usable - 4 {
            return Err(Error::Corrupt);
        }
        let f2 = ne_u16(img, low, f1)?;
        if f2 > usable - 4 {
            return Err(Error::Corrupt);
        }
        if f2 == 0 || ne_u16(img, low, f2)? == 0 {
            let mut sz = ne_u16(img, low, f1 + 2)?;
            let mut sz2 = 0u64;
            let top = node_content(img, b"", low, usable)?;
            if top >= f1 {
                return Err(Error::Corrupt);
            }
            if f2 != 0 {
                if f1 + sz > f2 {
                    return Err(Error::Corrupt);
                }
                sz2 = ne_u16(img, low, f2 + 2)?;
                if f2 + sz2 > usable {
                    return Err(Error::Corrupt);
                }
                ne_move(img, low, f1 + sz + sz2, f1 + sz, f2 - (f1 + sz))?;
                sz += sz2;
            } else if f1 + sz > usable {
                return Err(Error::Corrupt);
            }
            brk = top + sz;
            ne_move(img, low, brk, top, f1 - top)?;
            for i in 0..count {
                let at = ne_slot(low, width, i);
                let pc = ne_u16(img, low, at)?;
                if pc < f1 {
                    ne_put16(img, low, at, pc + sz)?;
                } else if pc < f2 {
                    ne_put16(img, low, at, pc + sz2)?;
                }
            }
            slid = true;
        }
    }
    if !slid {
        let start = node_content(img, b"", low, usable)?;
        let mut src = Bytes::new();
        src.extend_from_slice(img);
        brk = usable;
        for i in 0..count {
            let at = ne_slot(low, width, i);
            let pc = ne_u16(&src, low, at)?;
            if pc > usable - 4 {
                return Err(Error::Corrupt);
            }
            let (_, stop, _) = ne_span(&src, low, pc, usable)?;
            let size = stop - pc;
            if size > brk || brk - size < start {
                return Err(Error::Corrupt);
            }
            brk -= size;
            ne_put16(img, low, at, brk)?;
            copy_bytes(img, brk - low, &src, pc - low, size);
        }
        ne_put_frags(img, 0)?;
    }
    if ne_frags(img)? + brk < first || ne_frags(img)? + brk - first != nfree || brk < first {
        return Err(Error::Corrupt);
    }
    node_put_content(img, low, usable, brk)?;
    img[1] = 0;
    img[2] = 0;
    let (mut z, zend) = (first - low, brk - low);
    while z + 8 <= zend {
        store_u64_le(img, z, 0);
        z += 8;
    }
    while z < zend {
        img[z as usize] = 0;
        z += 1;
    }
    Ok(())
}

/// SQLite's pageFindSlot: first fit; a leftover of at least four bytes stays a
/// block and the cell takes its end, a smaller one becomes fragments unless the
/// page already holds more than 57.
pub fn node_find_slot<S: NodeBytes>(
    io: &mut S,
    page: &[u8],
    low: u64,
    usable: u64,
    nbyte: u64,
) -> Result<Option<u64>, Error> {
    if nbyte > usable {
        return Ok(None);
    }
    let max_pc = usable - nbyte;
    let mut link = low + 1;
    let mut pc = io.node_u16(page, low, usable, low + 1)?;
    while pc <= max_pc {
        let size = io.node_u16(page, low, usable, pc + 2)?;
        if size >= nbyte {
            let x = size - nbyte;
            if x < 4 {
                let frags = io.node_frags(page, low)?;
                if frags > MAX_FRAG_FAST {
                    return Ok(None);
                }
                let after = io.node_u16(page, low, usable, pc)?;
                io.node_put16(low, usable, link, after)?;
                io.node_put_frags(low, frags + x)?;
                return Ok(Some(pc));
            }
            if x + pc > max_pc {
                return Err(Error::Corrupt);
            }
            io.node_put16(low, usable, pc + 2, x)?;
            return Ok(Some(pc + x));
        }
        link = pc;
        pc = io.node_u16(page, low, usable, pc)?;
        if pc <= link {
            if pc != 0 {
                return Err(Error::Corrupt);
            }
            return Ok(None);
        }
    }
    if pc + 4 > usable {
        return Err(Error::Corrupt);
    }
    Ok(None)
}

/// allocateSpace's answer short of defragmentPage.
#[derive(Clone, Copy, Debug)]
pub enum NodeFit {
    At(u64),
    NoRoom,
    Defragment(u64),
}

/// SQLite's insertCell space check plus allocateSpace on a node holding count
/// cells: a freeblock slot when the list is nonempty and the pointer still
/// fits, else the gap below the content start. .NoRoom when nFree < nbyte + 2;
/// .Defragment(nFree) when only defragmentPage opens a wide enough gap.
pub fn node_alloc_proved<S: NodeBytes>(
    io: &mut S,
    page: &[u8],
    low: u64,
    usable: u64,
    width: u64,
    count: u64,
    nbyte: u64,
) -> Result<NodeFit, Error> {
    let gap = low + width + 2 * count;
    let top = node_content(io, page, low, usable)?;
    if io.node_u16(page, low, usable, low + 1)? != 0
        && gap + 2 <= top
        && let Some(at) = node_find_slot(io, page, low, usable, nbyte)?
    {
        if at <= gap {
            return Err(Error::Corrupt);
        }
        return Ok(NodeFit::At(at));
    }
    if gap + 2 + nbyte > top {
        return Ok(NodeFit::Defragment(node_free(io, page, low, usable, gap)?));
    }
    let at = top - nbyte;
    node_put_content(io, low, usable, at)?;
    Ok(NodeFit::At(at))
}

pub fn node_alloc<S: NodeBytes>(
    io: &mut S,
    page: &[u8],
    low: u64,
    usable: u64,
    width: u64,
    count: u64,
    nbyte: u64,
) -> Result<NodeFit, Error> {
    let gap = low + width + 2 * count;
    if !node_free_at_least(io, page, low, usable, gap, nbyte + 2)? {
        return Ok(NodeFit::NoRoom);
    }
    node_alloc_proved(io, page, low, usable, width, count, nbyte)
}

/// node_alloc on an image, defragmenting first (fast path up to min(4, spare)
/// fragments) when the gap is short. (false, 0) when nFree < nbyte + 2.
pub fn ne_alloc(
    img: &mut Bytes,
    low: u64,
    usable: u64,
    kind: NodeKind,
    nbyte: u64,
) -> Result<(bool, u64), Error> {
    let width = ne_width(kind);
    let count = ne_count(img, low)?;
    let nfree = match node_alloc(img, b"", low, usable, width, count, nbyte)? {
        NodeFit::At(at) => return Ok((true, at)),
        NodeFit::NoRoom => return Ok((false, 0)),
        NodeFit::Defragment(n) => n,
    };
    let spare = nfree - (2 + nbyte);
    ne_defragment(img, low, usable, true, if spare < 4 { spare } else { 4 })?;
    let top = node_content(img, b"", low, usable)?;
    if low + width + 2 * count + 2 + nbyte > top {
        return Err(Error::Corrupt);
    }
    let at = top - nbyte;
    node_put_content(img, low, usable, at)?;
    Ok((true, at))
}

/// Store a cell at at, zero-padding a body shorter than the 4-byte minimum.
pub fn ne_place(img: &mut Bytes, low: u64, at: u64, cell: &[u8]) {
    copy_bytes(img, at - low, cell, 0, cell.len() as u64);
    for k in cell.len() as u64..4 {
        img[(at - low + k) as usize] = 0;
    }
}

/// Place one complete cell into a detached node image. A shortfall
/// leaves the image untouched, ready to flush before a split.
pub fn ne_insert_image(
    img: &mut Bytes,
    low: u64,
    usable: u64,
    kind: NodeKind,
    slot: u64,
    cell: &[u8],
) -> Result<bool, Error> {
    let (fits, at) = ne_alloc(img, low, usable, kind, (cell.len() as u64).max(4))?;
    if !fits {
        return Ok(false);
    }
    ne_place(img, low, at, cell);
    ne_insert_slot(img, low, ne_width(kind), slot, at)?;
    Ok(true)
}

/// One Copy over the first..last changed byte of an equal-size cell.
pub fn ne_swap(
    page: &[u8],
    low: u64,
    start: u64,
    cell: &[u8],
    out: &mut Encoded,
) -> Result<bool, Error> {
    let mut first = 0u64;
    let mut last = 0u64;
    let mut seen = false;
    for k in 0..cell.len() as u64 {
        let at = start + k;
        if at < low || at >= page.len() as u64 {
            return Err(Error::Corrupt);
        }
        if page[at as usize] != cell[k as usize] {
            if !seen {
                first = k;
                seen = true;
            }
            last = k;
        }
    }
    if !seen {
        return Ok(true);
    }
    out.bytes.extend_from_slice(cell);
    out.ops.push(Op::Copy(
        (start + first) as u32,
        first as u32,
        (last - first + 1) as u32,
    ));
    Ok(true)
}

/// Clear the plan and decline the edit: the caller balances instead.
pub fn ne_reject(out: &mut Encoded) -> bool {
    out.bytes.clear();
    out.offsets.clear();
    out.ops.clear();
    false
}

/// Emit one Copy per changed byte run of the planned image, skipping equal byte runs.
pub fn ne_diff(page: &[u8], low: u64, usable: u64, out: &mut Encoded) {
    let mut k = low;
    while k < usable {
        let img = &out.bytes;
        k += common_prefix_len(
            &img[(k - low) as usize..(usable - low) as usize],
            &page[k as usize..usable as usize],
        );
        if k == usable {
            break;
        }
        let start = k;
        k += 1;
        while k < usable && img[(k - low) as usize] != page[k as usize] {
            k += 1;
        }
        out.ops.push(Op::Copy(
            start as u32,
            (start - low) as u32,
            (k - start) as u32,
        ));
    }
}

/// Plan one local edit of a checked node as a Patch.Program: out.ops with
/// Copy sources in out.bytes, page-relative offsets in [page_header_off(id), U).
/// cell is the complete stored cell (child link first on a branch, no padding)
/// for Insert and Swap; Remove ignores it. Returns false with out cleared when
/// the edited node cannot fit this page, so the caller balances instead.
pub fn plan_edit(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    edit: LocalEdit,
    cell: &[u8],
    tmp: &mut LayoutScratch,
    out: &mut Encoded,
) -> Result<bool, Error> {
    let node = check_node(page, id, g, spec, tmp)?;
    plan_node(page, id, g, spec, node, edit, cell, out)
}

/// Caller owns the layout proof: either check_node above or the closed
/// snapshot and its private edits. Inspect only the slot being replaced.
pub fn plan_node(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    node: Node,
    edit: LocalEdit,
    cell: &[u8],
    out: &mut Encoded,
) -> Result<bool, Error> {
    out.bytes.clear();
    out.offsets.clear();
    out.ops.clear();
    let low = page_header_off(id.raw);
    let usable = g.usable;
    if low >= usable || usable > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    let (slot, adds, drops) = match edit {
        LocalEdit::Insert(s) => {
            if s > node.count {
                return Err(Error::Corrupt);
            }
            (s as u64, true, false)
        }
        LocalEdit::Remove(s) => {
            if s >= node.count {
                return Err(Error::Corrupt);
            }
            (s as u64, false, true)
        }
        LocalEdit::Swap(s) => {
            if s >= node.count {
                return Err(Error::Corrupt);
            }
            (s as u64, true, true)
        }
    };
    if adds && cell.is_empty() {
        return Err(Error::Corrupt);
    }
    if drops && !adds && node.count == 1 {
        // Emptying the node must leave a legal node: only a root leaf, or the
        // schema's page-1 table top, may hold zero cells.
        let site = if spec.root == id {
            NodeSite::Root(id)
        } else {
            NodeSite::Child
        };
        let schema_top =
            !matches!(node.kind, NodeKind::TableBranch) || matches!(spec.kind, TreeKind::Schema);
        if !count_ok(site, node.kind, 0) || !schema_top {
            return Ok(ne_reject(out));
        }
    }
    let width = ne_width(node.kind);
    // An unfragmented directory gap needs no page image or diff. Move
    // the directory tail before installing the new pointer. Keep the
    // allocator's freeblock-first policy on fragmented pages.
    if adds && !drops && be16(page, low + 1)? == 0 {
        let len = (cell.len() as u64).max(4u64);
        let top = node.content as u64;
        let end = node.first as u64 + node.count as u64 * 2;
        if len <= top && end + 2 <= top - len {
            let at = top - len;
            let dst = node.first + 2 * slot as u32;
            out.bytes.resize(4, 0);
            store_u16_be(&mut out.bytes, 0, (node.count + 1) as u16);
            store_u16_be(&mut out.bytes, 2, at as u16);
            out.bytes.extend_from_slice(cell);
            out.bytes.resize((4 + len) as usize, 0);
            if dst < end as u32 {
                out.ops.push(Op::Shift(dst + 2, dst, end as u32 - dst));
            }
            out.ops.push(Op::Copy(dst, 2, 2));
            out.ops.push(Op::Copy((low + 3) as u32, 0, 4));
            out.ops.push(Op::Copy(at as u32, 4, len as u32));
            return Ok(true);
        }
        if page[(low + 7) as usize] == 0 {
            return Ok(false);
        }
    }
    let begin = if drops {
        let at = be16(page, node.first as u64 + 2 * slot)? as u64;
        if at < node.content as u64 || at >= usable {
            return Err(Error::Corrupt);
        }
        at
    } else {
        0
    };
    if adds && drops {
        // SQLite overwrites in place only an equal-size, wholly local cell.
        let (_, end, whole) = ne_span(&page[low as usize..usable as usize], low, begin, usable)?;
        let stored: u64 = if cell.len() < 4 { 4 } else { cell.len() as u64 };
        if whole && stored == end - begin && cell.len() as u64 == stored {
            return ne_swap(page, low, begin, cell, out);
        }
    }
    if let Some(fits) = sk_plan(page, low, usable, width, node, slot, begin, edit, cell, out)? {
        return Ok(fits);
    }
    // Only a defragmenting allocation still needs the whole image.
    out.bytes.clear();
    out.ops.clear();
    out.bytes
        .extend_from_slice(&page[low as usize..usable as usize]);
    if drops {
        let (_, end, _) = ne_span(&page[low as usize..usable as usize], low, begin, usable)?;
        node_free_space(&mut out.bytes, b"", low, usable, begin, end - begin)?;
        ne_drop_slot(&mut out.bytes, low, usable, width, slot)?;
    }
    if adds && !ne_insert_image(&mut out.bytes, low, usable, node.kind, slot, cell)? {
        return Ok(ne_reject(out));
    }
    ne_diff(page, low, usable, out);
    Ok(true)
}

// ---- in-place edit plans ------------------------------------------------------
//
// A Remove, a resized Swap and an Insert into a page with freeblocks read the
// header, pointer and freeblock words from the page itself and record every
// write as one Copy: no page image and no byte diff. A read sees the earlier
// writes of the same plan; the pointer-array Shift comes after the last read.
// node_free_space and node_alloc run here as on an image. An allocation that
// needs defragmentPage builds the full image instead.
/// The byte at a page-relative offset after the planned writes so far.
#[inline]
pub fn sk_byte(page: &[u8], out: &Encoded, at: u64) -> u8 {
    let mut i = out.ops.len() as u64;
    while i > 0 {
        i -= 1;
        if let Op::Copy(dst, src, n) = out.ops[i as usize] {
            let d = dst as u64;
            if at >= d && at < d + n as u64 {
                return out.bytes[(src as u64 + (at - d)) as usize];
            }
        }
    }
    page[at as usize]
}

impl NodeBytes for Encoded {
    fn node_u16(&self, page: &[u8], low: u64, usable: u64, at: u64) -> Result<u64, Error> {
        if at < low || at + 2 > usable {
            return Err(Error::Corrupt);
        }
        Ok(((sk_byte(page, self, at) as u64) << 8) | sk_byte(page, self, at + 1) as u64)
    }
    fn node_frags(&self, page: &[u8], low: u64) -> Result<u64, Error> {
        Ok(sk_byte(page, self, low + 7) as u64)
    }
    fn node_put16(&mut self, low: u64, usable: u64, at: u64, v: u64) -> Result<(), Error> {
        if at < low || at + 2 > usable || v > 0xffff {
            return Err(Error::Corrupt);
        }
        let src = self.bytes.len() as u64;
        self.bytes.push((v >> 8) as u8);
        self.bytes.push((v & 0xff) as u8);
        self.ops.push(Op::Copy(at as u32, src as u32, 2));
        Ok(())
    }
    fn node_put_frags(&mut self, low: u64, v: u64) -> Result<(), Error> {
        if v > MAX_FRAG_BYTES {
            return Err(Error::Corrupt);
        }
        let src = self.bytes.len() as u64;
        self.bytes.push(v as u8);
        self.ops.push(Op::Copy((low + 7) as u32, src as u32, 1));
        Ok(())
    }
    fn node_put_cell(&mut self, _low: u64, at: u64, cell: &[u8]) {
        let src = self.bytes.len() as u64;
        self.bytes.extend_from_slice(cell);
        for _ in cell.len() as u64..4 {
            self.bytes.push(0);
        }
        self.ops.push(Op::Copy(
            at as u32,
            src as u32,
            (cell.len() as u64).max(4u64) as u32,
        ));
    }
    fn node_shift(&mut self, _low: u64, dst: u64, src: u64, n: u64) -> Result<(), Error> {
        self.ops.push(Op::Shift(dst as u32, src as u32, n as u32));
        Ok(())
    }
}

/// Shared drop/alloc/shift engine over any NodeBytes (Encoded or SlabBytes).
pub fn ne_apply<S: NodeBytes>(
    page: &[u8],
    low: u64,
    usable: u64,
    width: u64,
    node: Node,
    slot: u64,
    begin: u64,
    old_len: u64,
    edit: LocalEdit,
    cell: &[u8],
    out: &mut S,
) -> Result<Option<bool>, Error> {
    let adds = !matches!(edit, LocalEdit::Remove(_));
    let drops = !matches!(edit, LocalEdit::Insert(_));
    let count = node.count as u64;
    let mut left = count;
    if drops {
        node_free_space(out, page, low, usable, begin, old_len)?;
        left = count - 1;
        if count == 1 {
            // dropCell of the last cell resets the header to an empty node.
            out.node_put16(low, usable, low + 1, 0)?;
            out.node_put16(low, usable, low + 3, 0)?;
            out.node_put_frags(low, 0)?;
            node_put_content(out, low, usable, usable)?;
        }
    }
    let ptr = ne_slot(low, width, slot);
    if !adds {
        if count > 1 {
            out.node_put16(low, usable, low + 3, left)?;
            let n = 2 * (left - slot);
            if n != 0 {
                out.node_shift(low, ptr, ptr + 2, n)?;
            }
        }
        return Ok(Some(true));
    }
    let nbyte = (cell.len() as u64).max(4u64);
    let at = match node_alloc(out, page, low, usable, width, left, nbyte)? {
        NodeFit::At(a) => a,
        NodeFit::NoRoom => return Ok(Some(false)),
        NodeFit::Defragment(_) => return Ok(None),
    };
    out.node_put_cell(low, at, cell);
    // A Swap keeps every other pointer where it is; an Insert opens a hole.
    if !drops && slot < count {
        out.node_shift(low, ptr + 2, ptr, 2 * (count - slot))?;
    }
    out.node_put16(low, usable, ptr, at)?;
    out.node_put16(low, usable, low + 3, left + 1)?;
    Ok(Some(true))
}

pub fn sk_plan(
    page: &[u8],
    low: u64,
    usable: u64,
    width: u64,
    node: Node,
    slot: u64,
    begin: u64,
    edit: LocalEdit,
    cell: &[u8],
    out: &mut Encoded,
) -> Result<Option<bool>, Error> {
    let old_len = if !matches!(edit, LocalEdit::Insert(_)) {
        ne_span(&page[low as usize..usable as usize], low, begin, usable)?.1 - begin
    } else {
        0
    };
    match ne_apply(
        page, low, usable, width, node, slot, begin, old_len, edit, cell, out,
    )? {
        Some(false) => Ok(Some(ne_reject(out))),
        r => Ok(r),
    }
}

/// Allocation hint encoded in `FreePlan.alloc_kind` to skip a second freeblock walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanAlloc {
    Walk,
    SelfUnlink,
    SelfShrink,
    Gap,
}

#[inline]
pub fn plan_alloc_tag(kind: PlanAlloc) -> u8 {
    match kind {
        PlanAlloc::Walk => 0,
        PlanAlloc::SelfUnlink => 1,
        PlanAlloc::SelfShrink => 2,
        PlanAlloc::Gap => 3,
    }
}

#[inline]
pub fn decode_plan_alloc(raw: u8) -> Result<PlanAlloc, Error> {
    if raw == 0 {
        return Ok(PlanAlloc::Walk);
    }
    if raw == 1 {
        return Ok(PlanAlloc::SelfUnlink);
    }
    if raw == 2 {
        return Ok(PlanAlloc::SelfShrink);
    }
    if raw == 3 {
        return Ok(PlanAlloc::Gap);
    }
    Err(Error::Corrupt)
}

/// Pre-validated freeSpace writes produced by ne_check_free.
/// size == 0 raises content start to `first`; size > 0 links a freeblock there.
#[derive(Clone, Copy, Debug)]
pub struct FreePlan {
    pub link: u32,
    pub first: u32,
    pub after: u32,
    pub size: u32,
    pub frags: u8,
    pub write_frags: bool,
    pub alloc_kind: u8,
}

#[inline]
pub fn empty_free_plan() -> FreePlan {
    FreePlan {
        link: 0,
        first: 0,
        after: 0,
        size: 0,
        frags: 0,
        write_frags: false,
        alloc_kind: 0,
    }
}

/// Whether the slice passed to slab ops is already a full cell or a local leaf payload.
#[derive(Clone, Copy, Debug)]
pub enum CellSrc {
    Raw,
    Leaf(i64),
    Index,
}

#[derive(Clone, Copy, Debug)]
pub enum SlabOp {
    Local(Node, LocalEdit, u64, bool, FreePlan, CellSrc),
    Remove(Node, u32, FreePlan),
    InsertGap(u64, u64, u64, u64, u64, CellSrc),
    Append(u64, u64, u64, i64),
}

#[derive(Clone, Copy, Debug)]
pub enum SlabCheck {
    Direct(u64, bool, FreePlan),
    DirectGap(u64, u64),
    Noop,
    Reject,
    Fallback,
}

#[derive(Clone, Copy, Debug)]
pub struct SlabFree {
    pub top: u64,
    pub nfrag: u64,
    pub merged: u64,
    pub max_fb: u64,
    pub free: u64,
    pub cur: u64,
    pub prev: u64,
    pub seen: u64,
    pub after_kept: bool,
    pub plan: FreePlan,
}

#[inline]
pub fn cell_src_len(src: CellSrc, data: &[u8]) -> u64 {
    match src {
        CellSrc::Raw => data.len() as u64,
        CellSrc::Leaf(rowid) => {
            varint_len(data.len() as u64) + varint_len(rowid as u64) + data.len() as u64
        }
        CellSrc::Index => varint_len(data.len() as u64) + data.len() as u64,
    }
}
