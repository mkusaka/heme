pub mod seek;
pub use seek::*;

use crate::*;

// B-tree pages: the four page kinds, cell pointer arrays, table leaf/index leaf cells,
// interior cells, and the local/overflow payload split. Every accessor is bounds-checked
// and every traversal is depth- and page-bounded, so a corrupt tree fails `Corrupt`
// instead of hanging, recursing without end, or reading out of bounds.
/// Buffered records and the schema each have a byte budget. Bare columns stream.
pub const MAX_BUFFERED_RECORD: u64 = 67_108_864;

pub const PAGE_INTERIOR_INDEX: u8 = 0x02;

pub const PAGE_INTERIOR_TABLE: u8 = 0x05;

pub const PAGE_LEAF_INDEX: u8 = 0x0a;

pub const PAGE_LEAF_TABLE: u8 = 0x0d;

/// The deepest tree the format can produce: a 281 TB database is under ten levels.
/// A tree deeper than this is a corrupt page cycle, not a real database.
pub const MAX_BTREE_DEPTH: u64 = 32;

/// One page to visit and its depth below the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PgNode {
    pub pgno: u32,
    pub depth: u64,
}

/// Bytes of a page header: 8 for a leaf, 12 for an interior page.
pub fn page_hdr_len(t: u8) -> u64 {
    if t == PAGE_INTERIOR_TABLE || t == PAGE_INTERIOR_INDEX {
        12
    } else {
        8
    }
}

/// The page kind byte at `hdr` (100 on page 1).
pub fn page_type(page: &[u8], hdr: u64) -> Result<u8, Error> {
    if !span_ok(page, hdr, 1) {
        return Err(Error::Corrupt);
    }
    Ok(page[hdr as usize])
}

/// The pointer array and the cell content area are disjoint, even on page 1.
/// Callers pass just the usable prefix (never the reserved trailer).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageLayout {
    pub kind: u8,
    pub first: u64,
    pub count: u64,
    pub content: u64,
}

/// Decodes and validates the `(count, content)` tail of a big-endian 8-byte
/// B-tree page header against `first` and the usable page length. SQLite
/// encodes a 65,536-byte content start as 0, cell payloads occupy at least four
/// bytes (including padding), and fragmented free bytes may not exceed
/// `MAX_FRAG_BYTES`.
#[inline(always)]
pub fn decode_page_header_span(raw: u64, first: u64, page_len: u64) -> Option<(u64, u64)> {
    let count = (raw >> 24) & 0xffff;
    let start = (raw >> 8) & 0xffff;
    let content = if start == 0 { MAX_PAGE_SIZE } else { start };
    let frags = raw & 0xff;
    if frags > MAX_FRAG_BYTES
        || content > page_len
        || first > content
        || (count << 1) > content.wrapping_sub(first)
        || (count << 2) > page_len.wrapping_sub(content)
    {
        return None;
    }
    Some((count, content))
}

/// Cell count of a freeblock-free table leaf page whose 8-byte header starts at
/// offset 0 inside `page[..usable_len]`. Returns `.None` for non-leaf/index
/// pages, pages with a non-zero first freeblock, or any header rejected by
/// `decode_page_header_span`, so callers fall back to `page_layout`.
#[inline(always)]
pub fn page_leaf_count_fast(page: &[u8], usable_len: u64) -> Option<u64> {
    if usable_len < 8 || (page.len() as u64) < usable_len {
        return None;
    }
    let raw = load_u64_be(page, 0);
    // Top 24 bits hold (kind: u8, first_freeblock: u16).
    if (raw >> 40) != ((PAGE_LEAF_TABLE as u64) << 16) {
        return None;
    }
    let Some((count, _)) = decode_page_header_span(raw, 8, usable_len) else {
        return None;
    };
    Some(count)
}

#[inline]
pub fn page_layout(page: &[u8], hdr: u64) -> Result<PageLayout, Error> {
    if !span_ok(page, hdr, 8) {
        return Err(Error::Corrupt);
    }
    let raw = load_u64_be(page, hdr);
    let kind = (raw >> 56) as u8;
    if kind != PAGE_LEAF_TABLE
        && kind != PAGE_INTERIOR_TABLE
        && kind != PAGE_LEAF_INDEX
        && kind != PAGE_INTERIOR_INDEX
    {
        return Err(Error::Corrupt);
    }
    let first = hdr + page_hdr_len(kind);
    let Some((count, content)) = decode_page_header_span(raw, first, page.len() as u64) else {
        return Err(Error::Corrupt);
    };
    // Freeblocks ascend by address and must fit completely within the usable cell area.
    let block = (raw >> 40) & 0xffff;
    if block != 0 {
        check_freeblocks(page, block, content)?;
    }
    Ok(PageLayout {
        kind,
        first,
        count,
        content,
    })
}

#[cold]
pub fn check_freeblocks(page: &[u8], start: u64, content: u64) -> Result<(), Error> {
    let (mut block, mut minimum) = (start, content);
    while block != 0 {
        if block < minimum || block + 4 > page.len() as u64 {
            return Err(Error::Corrupt);
        }
        let size = be16(page, block + 2)? as u64;
        if size < 4 || block + size > page.len() as u64 {
            return Err(Error::Corrupt);
        }
        minimum = block + size;
        block = be16(page, block)? as u64;
    }
    Ok(())
}

impl PageLayout {
    #[inline(always)]
    pub fn cell_offset(self, page: &[u8], i: u64) -> Option<u64> {
        let len = page.len() as u64;
        if i >= self.count || self.first > len || i >= len.wrapping_sub(self.first) >> 1 {
            return None;
        }
        let off = load_u16_be(page, self.first.wrapping_add(i << 1)) as u64;
        if off < self.content || off >= len {
            return None;
        }
        Some(off)
    }
}

impl PageLayout {
    #[inline]
    pub fn cell(self, page: &[u8], i: u64) -> Result<u64, Error> {
        let Some(off) = self.cell_offset(page, i) else {
            return Err(Error::Corrupt);
        };
        Ok(off)
    }
}

/// Child page number at `idx` (`0..=h.count`, where `h.count` selects the
/// right-most child) of an interior page whose usable prefix is `page` and
/// whose 12-byte header starts at `hdr`. Checks the index, cell offset, and
/// readable byte span, returning `.None` when any of those fail (matching
/// `page_right_child` and `PageLayout.cell` plus `interior_table_child`);
/// callers validate the resulting page number.
#[inline(always)]
pub fn page_interior_child(h: PageLayout, page: &[u8], hdr: u64, idx: u64) -> Option<u32> {
    let len = page.len() as u64;
    if len < 12 {
        return None;
    }
    if idx == h.count {
        if hdr > len.wrapping_sub(12) {
            return None;
        }
        return Some(load_u32_be(page, hdr.wrapping_add(8)));
    }
    let Some(off) = h.cell_offset(page, idx) else {
        return None;
    };
    if off > len.wrapping_sub(4) {
        return None;
    }
    Some(load_u32_be(page, off))
}

pub fn page_ncells(page: &[u8], hdr: u64) -> Result<u64, Error> {
    let h = page_layout(page, hdr)?;
    Ok(h.count)
}

pub fn page_cell_off(page: &[u8], hdr: u64, i: u64) -> Result<u64, Error> {
    let h = page_layout(page, hdr)?;
    h.cell(page, i)
}

/// The right-most child pointer of an interior page.
#[inline]
pub fn page_right_child(page: &[u8], hdr: u64) -> Result<u32, Error> {
    be32(page, hdr + 8)
}

/// A table-leaf cell: its rowid and payload placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableCell {
    pub rowid: i64,
    pub payload_off: u64,
    pub total: u64,
    pub local: u64,
}

/// Where a row's payload bytes are once its cell overflows: `local` bytes sit on the
/// leaf page, the rest is a chain of overflow pages nobody has read yet. `avail` is how
/// many payload bytes a query actually pulled into memory, so a projection that needs
/// more can be written straight from the chain instead of being materialized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowTail {
    pub over: bool,
    pub first: u32,
    pub local: u64,
    pub total: u64,
    pub avail: u64,
}

#[cold]
pub fn table_leaf_cell_slow(page: &[u8], off: u64, usable: u64) -> Result<TableCell, Error> {
    let (total, key) = page_varint(page, off);
    if key == 0 {
        return Err(Error::Truncated);
    }
    let (rowid, body) = page_varint(page, key);
    if body == 0 {
        return Err(Error::Truncated);
    }
    let local: u64 = local_extent(page, body, total, usable, PayloadKind::Table)?;
    Ok(TableCell {
        rowid: rowid as i64,
        payload_off: body,
        total,
        local,
    })
}

/// Decodes a table leaf cell at `off`: varint payload length, varint rowid, payload.
#[inline]
pub fn table_leaf_cell(page: &[u8], off: u64, usable: u64) -> Result<TableCell, Error> {
    if usable <= page.len() as u64 && usable >= 162 && off <= usable.wrapping_sub(4) {
        let wb = load_u32_be(page, off);
        let b0 = (wb >> 24u32) as u64;
        if b0 != 0 && (wb & 0x8000_0000) == 0 {
            let max_local = usable.wrapping_sub(35);
            let (body, rowid) = if (wb & 0x0080_0000) == 0 {
                (off.wrapping_add(2), ((wb >> 16u32) & 0x7f) as u64 as i64)
            } else if (wb & 0x0000_8000) == 0 {
                (
                    off.wrapping_add(3),
                    decode_be_varint2((wb >> 8u32) & 0xffff),
                )
            } else if (wb & 0x0000_0080) == 0 {
                (off.wrapping_add(4), decode_be_varint3(wb & 0x00ff_ffff))
            } else {
                (0, 0)
            };
            if body != 0 && b0 <= max_local && b0 <= usable.wrapping_sub(body) {
                return Ok(TableCell {
                    rowid,
                    payload_off: body,
                    total: b0,
                    local: b0,
                });
            }
        }
    }
    table_leaf_cell_slow(page, off, usable)
}

/// One local table record has been decoded in full. Reuse its geometry
/// only while the descending cell pointers, varint widths, payload lengths
/// and every byte of the record header agree. Values remain per-row.
#[derive(Clone, Copy, Debug)]
pub struct PackedShape {
    pub stride: u64,
    pub prefix: u64,
    pub mask: u32,
    pub expect: u32,
    pub keep: u64,
    pub header: u64,
}

pub fn packed_shape(
    page: &[u8],
    off: u64,
    body: u64,
    size: u64,
    shape: u64,
) -> Option<PackedShape> {
    if size < 8 || size >= 128 || body <= off || shape == 0 || page[off as usize] as u64 != size {
        return None;
    }
    let prefix = body - off;
    if prefix < 2 || prefix > 4 {
        return None;
    }
    // The length byte and all the rowid continuation bits, terminator included.
    let mask = (0x8080_8080u32 >> ((4 - prefix) * 8) as u32) | 255;
    let expect = ((mask >> 8) & 0x00ff_ff00) | size as u32;
    let header = shape & 0x0000_ffff_ffff_ffff;
    let keep = u64::MAX >> (64 - (header & 255) * 8);
    Some(PackedShape {
        stride: size + prefix,
        prefix,
        mask,
        expect,
        keep,
        header,
    })
}

/// The caller bounds the whole run by both the pointer array and the
/// start of cell content. A mismatch leaves this cell to the full decoder.
#[inline]
pub fn packed_key(s: PackedShape, page: &[u8], pos: u64, off: u64, last: i64) -> Option<i64> {
    if load_u16_be(page, pos) as u64 != off {
        return None;
    }
    let w = load_u32_le(page, off);
    if w & s.mask != s.expect {
        return None;
    }
    let mut id = (w >> 8) & 127;
    if s.prefix >= 3 {
        id = (id << 7) | ((w >> 16) & 127);
    }
    if s.prefix == 4 {
        id = (id << 7) | (w >> 24);
    }
    if (id as i64) <= last || load_u64_le(page, off + s.prefix) & s.keep != s.header {
        return None;
    }
    Some(id as i64)
}

/// An index-leaf or index-interior cell: its payload placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexCell {
    pub payload_off: u64,
    pub total: u64,
    pub local: u64,
}

/// Both index page kinds keep much less on-page than a rowid table does (§1.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadKind {
    Table,
    Index,
}

#[inline]
pub fn local_payload_size(kind: PayloadKind, total: u64, usable: u64) -> u64 {
    if usable < MIN_USABLE_SIZE || usable > MAX_PAGE_SIZE {
        return total;
    }
    let x: u64 = match kind {
        PayloadKind::Table => usable - 35,
        PayloadKind::Index => (usable - 12) * 64 / 255 - 23,
    };
    if total <= x {
        return total;
    }
    let m: u64 = (usable - 12) * 32 / 255 - 23;
    let k: u64 = m + (total - m) % (usable - 4);
    if k <= x { k } else { m }
}

/// Check the whole local extent, including the overflow link, before lending a span.
#[inline]
pub fn local_extent(
    page: &[u8],
    start: u64,
    total: u64,
    usable: u64,
    kind: PayloadKind,
) -> Result<u64, Error> {
    if total == 0 || total > 2_147_483_647 || usable > page.len() as u64 || start > usable {
        return Err(Error::Corrupt);
    }
    let local = local_payload_size(kind, total, usable);
    let trailer: u64 = if local < total { 4 } else { 0 };
    if local + trailer > usable - start {
        return Err(Error::Corrupt);
    }
    Ok(local)
}

#[inline]
pub fn index_record(page: &[u8], off: u64, usable: u64) -> Result<IndexCell, Error> {
    let (total, start) = varint(page, off)?;
    let local: u64 = local_extent(page, start, total, usable, PayloadKind::Index)?;
    Ok(IndexCell {
        payload_off: start,
        total,
        local,
    })
}

#[inline]
pub fn index_leaf_cell(page: &[u8], off: u64, usable: u64) -> Result<IndexCell, Error> {
    index_record(page, off, usable)
}

pub fn index_interior_cell(page: &[u8], off: u64, usable: u64) -> Result<IndexCell, Error> {
    if !span_ok(page, off, 4) {
        return Err(Error::Corrupt);
    }
    index_record(page, off + 4, usable)
}

/// Interior table cell: 4-byte left child then the varint key.
#[inline]
pub fn interior_table_child(page: &[u8], off: u64) -> Result<u32, Error> {
    be32(page, off)
}

/// Interior table cell key: the largest rowid in that child subtree.
#[inline]
pub fn interior_table_key(page: &[u8], off: u64) -> Result<i64, Error> {
    if !span_ok(page, off, 4) {
        return Err(Error::Corrupt);
    }
    let (raw, end) = page_varint(page, off.wrapping_add(4));
    if end == 0 {
        return Err(Error::Truncated);
    }
    Ok(raw as i64)
}

/// Inclusive rowid interval. Its upper bound is never computed as MAX + 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowRange {
    pub lo: i64,
    pub hi: i64,
}

pub fn first_divider(h: PageLayout, page: &[u8], target: i64) -> Result<u64, Error> {
    let mut bounds = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    divider_in(h, page, target, &mut bounds)
}

#[inline]
pub fn divider_range(
    h: PageLayout,
    page: &[u8],
    target: i64,
    start: u64,
    stop: u64,
    bounds: &mut RowRange,
) -> Result<u64, Error> {
    let first = h.first;
    let content = h.content;
    let count = h.count;
    let plen = page.len() as u64;
    if content > plen
        || count > MAX_PAGE_SIZE
        || first > content
        || (count << 1u64) > content.wrapping_sub(first)
    {
        return Err(Error::Corrupt);
    }
    if start > stop || stop > count {
        return Err(Error::Corrupt);
    }
    let mut lo = start;
    let mut hi = stop;
    let mut b_lo = bounds.lo;
    let mut b_hi = bounds.hi;
    let lim4: u64 = if plen >= 4 { plen.wrapping_sub(4) } else { 0 };
    while lo < hi {
        let mid: u64 = lo.wrapping_add(hi) >> 1u64;
        let off = load_u16_be(page, first.wrapping_add(mid << 1u64)) as u64;
        if off < content || off > lim4 {
            return Err(Error::Corrupt);
        }
        let fast_k = interior_key_short(page, off, plen);
        let key: i64 = if fast_k >= 0 {
            fast_k
        } else {
            let (raw, end) = page_varint(page, off.wrapping_add(4));
            if end == 0 {
                return Err(Error::Truncated);
            }
            raw as i64
        };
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
    }
    bounds.lo = b_lo;
    bounds.hi = b_hi;
    Ok(lo)
}

#[inline]
pub fn divider_in(
    h: PageLayout,
    page: &[u8],
    target: i64,
    bounds: &mut RowRange,
) -> Result<u64, Error> {
    divider_range(h, page, target, 0, h.count, bounds)
}

/// One bounded table walk for schema collection, COUNT and SELECT. A cursor owns page
/// numbers only. The caller lends a page buffer, valid until its next call.
#[derive(Debug)]
pub struct TableCursor {
    pub pending: Vec<PgNode>,
    pub remaining: u64,
    pub reverse: bool,
    pub range: RowRange,
    pub last: Option<i64>,
}

impl TableCursor {
    pub fn open(p: &Pager, root: u32, reverse: bool) -> TableCursor {
        TableCursor {
            pending: vec![PgNode {
                pgno: root,
                depth: 0,
            }],
            remaining: reachable_pages(p),
            reverse,
            range: RowRange {
                lo: i64::MIN,
                hi: i64::MAX,
            },
            last: None,
        }
    }
}

impl TableCursor {
    pub fn next(&mut self, p: &mut Pager, buf: &mut Bytes) -> Result<Option<PageLayout>, Error> {
        while let Some(node) = self.pending.pop().ok_or(NotFound {}).ok() {
            self.visit(node)?;
            page_into(p, node.pgno, buf)?;
            let page = &buf[..usable(p) as usize];
            let h = page_layout(page, page_header_off(node.pgno))?;
            if h.kind == PAGE_LEAF_TABLE {
                return Ok(Some(h));
            }
            self.expand(page, node, h)?;
        }
        Ok(None)
    }
}

impl TableCursor {
    /// Spend one page of the walk's budget on `node`.
    #[inline]
    pub fn visit(&mut self, node: PgNode) -> Result<(), Error> {
        if self.remaining == 0 || node.depth > MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        self.remaining -= 1;
        Ok(())
    }
}

impl TableCursor {
    /// Queue the children of interior page `h` whose subtrees can hold rowids in
    /// the walk's range, the next one to visit last.
    pub fn expand(&mut self, page: &[u8], node: PgNode, h: PageLayout) -> Result<(), Error> {
        let hdr = page_header_off(node.pgno);
        if h.kind != PAGE_INTERIOR_TABLE || h.count + 1 + self.pending.len() as u64 > self.remaining
        {
            return Err(Error::Corrupt);
        }
        let first: u64 = if self.range.lo == i64::MIN {
            0
        } else {
            first_divider(h, page, self.range.lo)?
        };
        let last: u64 = if self.range.hi == i64::MAX {
            h.count
        } else {
            first_divider(h, page, self.range.hi)?
        };
        if first > last {
            return Err(Error::Corrupt);
        }
        for k in 0..(last - first + 1) {
            let i: u64 = if self.reverse { first + k } else { last - k };
            let child: u32 = if i == h.count {
                page_right_child(page, hdr)?
            } else {
                interior_table_child(page, h.cell(page, i)?)?
            };
            if child < 2 || child == node.pgno {
                return Err(Error::Corrupt);
            }
            self.pending.push(PgNode {
                pgno: child,
                depth: node.depth + 1,
            });
        }
        Ok(())
    }
}

impl TableCursor {
    /// Cell pointers need not be in address order. Rowids must be strictly
    /// monotone, even across a leaf boundary. Reject repeated cells and subtrees.
    #[inline(always)]
    pub fn cell(&mut self, page: &[u8], h: PageLayout, i: u64) -> Result<TableCell, Error> {
        let cell = table_leaf_cell(page, h.cell(page, i)?, page.len() as u64)?;
        if let Some(previous) = self.last
            && (cell.rowid == previous || (cell.rowid < previous) != self.reverse)
        {
            return Err(Error::Corrupt);
        }
        self.last = Some(cell.rowid);
        Ok(cell)
    }
}

/// A decoded record header: serial types and body offsets for the columns we asked for.
#[derive(Debug)]
pub struct Rec {
    pub types: Vec<u64>,
    pub offs: Vec<u64>,
    pub body: u64,
}

/// Fills a record header for the first `need` columns.
pub fn rec_fill(payload: &[u8], need: u64, rec: &mut Rec) -> Result<(), Error> {
    rec.body = record_scan(payload, need, &mut rec.types, &mut rec.offs)?;
    Ok(())
}

/// One column of a parsed record as a `Val`.
pub fn rec_val(payload: &[u8], rec: &Rec, i: u64) -> Result<Val, Error> {
    if i >= rec.types.len() as u64 {
        return Ok(Val::Null);
    }
    val_from_serial(payload, rec.types[i as usize], rec.offs[i as usize])
}

/// One rowid seek's landing: the leaf page stays in `pagebuf`, and the cell says where
/// its payload lives, so the caller reads only the prefix it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeekHit {
    pub cell: TableCell,
    pub pgno: u32,
}

pub fn seek_child_range(
    page: &[u8],
    h: PageLayout,
    hdr: u64,
    target: i64,
    start: u64,
    stop: u64,
    bounds: &mut RowRange,
) -> Result<u32, Error> {
    let lo = divider_range(h, page, target, start, stop, bounds)?;
    let child = if lo < h.count {
        interior_table_child(page, h.cell(page, lo)?)?
    } else {
        page_right_child(page, hdr)?
    };
    if child < 2 {
        return Err(Error::Corrupt);
    }
    Ok(child)
}

/// A coordinate, never a pointer. Re-borrow through local_record or page_view
/// before use: eviction, retagging and writes retire the ticket.
#[derive(Clone, Copy, Debug)]
pub struct BorrowedRow {
    pub ticket: Ticket,
    pub cell: TableCell,
}

/// Strict order plus the endpoint distance proves whether a leaf is dense.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeekLayout {
    pub header: PageLayout,
    pub low: i64,
    pub high: i64,
}

/// Decode a single table-leaf cell header for rare 4-byte rowid, 2-byte
/// payload length, or 1-byte padded payload cases, verifying `end == top`.
/// Returns the non-negative rowid or `-1` to fall back to the slow path.
#[cold]
pub fn verify_seek_leaf_wide(page: &[u8], off: u64, top: u64, max_local: u64) -> i64 {
    let plen = page.len() as u64;
    if top > plen || top > MAX_PAGE_SIZE || off >= top || max_local > MAX_PAGE_SIZE {
        return -1;
    }
    let avail = top.wrapping_sub(off);
    if avail < 4 {
        return -1;
    }
    let w = load_u32_le(page, off);
    let b0 = (w & 0xff) as u64;
    let total: u64;
    let rkey: u64;
    let body: u64;
    if b0 != 0 && b0 < 0x80 {
        total = b0;
        if total > max_local {
            return -1;
        }
        let r0 = ((w >> 8u32) & 0xff) as u64;
        if r0 < 0x80 {
            rkey = r0;
            body = off.wrapping_add(2);
        } else {
            let r1 = ((w >> 16u32) & 0xff) as u64;
            if r1 < 0x80 {
                rkey = ((r0 & 0x7f) << 7u64) | r1;
                body = off.wrapping_add(3);
            } else {
                let r2 = (w >> 24u32) as u64;
                if r2 < 0x80 {
                    rkey = ((r0 & 0x7f) << 14u64) | ((r1 & 0x7f) << 7u64) | r2;
                    body = off.wrapping_add(4);
                } else {
                    if avail < 5 {
                        return -1;
                    }
                    let r3 = page[off.wrapping_add(4) as usize] as u64;
                    if r3 >= 0x80 {
                        return -1;
                    }
                    rkey = ((r0 & 0x7f) << 21u64)
                        | ((r1 & 0x7f) << 14u64)
                        | ((r2 & 0x7f) << 7u64)
                        | r3;
                    body = off.wrapping_add(5);
                }
            }
        }
    } else if b0 >= 0x80 {
        let b1 = ((w >> 8u32) & 0xff) as u64;
        if b1 >= 0x80 {
            return -1;
        }
        total = ((b0 & 0x7f) << 7u64) | b1;
        if total == 0 || total > max_local {
            return -1;
        }
        let r0 = ((w >> 16u32) & 0xff) as u64;
        if r0 < 0x80 {
            rkey = r0;
            body = off.wrapping_add(3);
        } else {
            let r1 = (w >> 24u32) as u64;
            if r1 < 0x80 {
                rkey = ((r0 & 0x7f) << 7u64) | r1;
                body = off.wrapping_add(4);
            } else {
                if avail < 5 {
                    return -1;
                }
                let r2 = page[off.wrapping_add(4) as usize] as u64;
                if r2 < 0x80 {
                    rkey = ((r0 & 0x7f) << 14u64) | ((r1 & 0x7f) << 7u64) | r2;
                    body = off.wrapping_add(5);
                } else {
                    if avail < 6 {
                        return -1;
                    }
                    let r3 = page[off.wrapping_add(5) as usize] as u64;
                    if r3 >= 0x80 {
                        return -1;
                    }
                    rkey = ((r0 & 0x7f) << 21u64)
                        | ((r1 & 0x7f) << 14u64)
                        | ((r2 & 0x7f) << 7u64)
                        | r3;
                    body = off.wrapping_add(6);
                }
            }
        }
    } else {
        return -1;
    }
    let stop = body.wrapping_add(total);
    let min_end = off.wrapping_add(4);
    let end = if stop < min_end { min_end } else { stop };
    if end != top {
        return -1;
    }
    rkey as i64
}

/// Tight loop for verifying a non-empty, freeblock-free, descending-contiguous
/// table leaf with 1-byte payload lengths and 1..3-byte rowids (delegating rare
/// wide headers to `verify_seek_leaf_wide`).
#[inline(always)]
pub fn decode_be_varint3(rk: u32) -> i64 {
    ((((rk >> 16u32) & 0x7f) << 14u32) | (((rk >> 8u32) & 0x7f) << 7u32) | (rk & 0x7f)) as u64
        as i64
}

#[inline(always)]
pub fn decode_be_varint2(rk: u32) -> i64 {
    ((((rk >> 8u32) & 0x7f) << 7u32) | (rk & 0x7f)) as u64 as i64
}

pub fn verify_leaf_dense_3b(
    p: &[u8],
    ptr_in: u64,
    ptr_end: u64,
    top_in: u64,
    rk_in: u32,
    target_top: u64,
) -> (u64, u64, u32) {
    let u = p.len() as u64;
    if u < 4 || ptr_end > u || top_in > u {
        return (ptr_in, top_in, rk_in);
    }
    if ptr_end < 8 || ptr_in > ptr_end.wrapping_sub(8) {
        return (ptr_in, top_in, rk_in);
    }
    let u4 = u.wrapping_sub(4);
    let ptr_lim = ptr_end.wrapping_sub(8);
    let mut ptr = ptr_in;
    let mut top = top_in;
    let mut b1 = rk_in.swap_bytes().wrapping_add(0x00ff_fffc);
    while ptr <= ptr_lim {
        if (b1 >> 24u32) > 0x7c {
            let off = load_u16_be(p, ptr) as u64;
            let d = top.wrapping_sub(off);
            if off < target_top || off > u4 || d.wrapping_sub(5) > 126 {
                break;
            }
            let wb = load_u32_be(p, off);
            if (wb & 0xff80_8080) != (((d.wrapping_sub(4) as u32) << 24u32) | 0x0080_8000) {
                break;
            }
            let rk = wb & 0x00ff_ffff;
            if rk <= b1.wrapping_sub(0x00ff_fffc).swap_bytes() {
                break;
            }
            b1 = rk.swap_bytes().wrapping_add(0x00ff_fffc);
            top = off;
            ptr = ptr.wrapping_add(2);
            continue;
        }
        let q = load_u64_be(p, ptr);
        let (o1, o2, o3, o4) = (
            q >> 48u64,
            (q >> 32u64) & 0xffff,
            (q >> 16u64) & 0xffff,
            q & 0xffff,
        );
        let (d1, d2, d3, d4) = (
            top.wrapping_sub(o1),
            o1.wrapping_sub(o2),
            o2.wrapping_sub(o3),
            o3.wrapping_sub(o4),
        );
        if o4 < target_top
            || (d1.wrapping_sub(5) | d2.wrapping_sub(5) | d3.wrapping_sub(5) | d4.wrapping_sub(5))
                > 126
            || o1 > u4
            || o2 > u4
            || o3 > u4
            || o4 > u4
        {
            break;
        }
        let bad = (load_u32_le(p, o1).wrapping_sub(d1 as u32) ^ b1)
            | (load_u32_le(p, o2).wrapping_sub(d2 as u32) ^ b1.wrapping_add(0x0100_0000))
            | (load_u32_le(p, o3).wrapping_sub(d3 as u32) ^ b1.wrapping_add(0x0200_0000))
            | (load_u32_le(p, o4).wrapping_sub(d4 as u32) ^ b1.wrapping_add(0x0300_0000));
        if bad != 0 {
            break;
        }
        b1 = b1.wrapping_add(0x0400_0000);
        top = o4;
        ptr = ptr.wrapping_add(8);
    }
    (ptr, top, b1.wrapping_sub(0x00ff_fffc).swap_bytes())
}

#[inline(always)]
pub fn verify_leaf_varint_run(
    p: &[u8],
    ptr_range: (u64, u64),
    top_in: u64,
    rk_in: u32,
    target_top: u64,
    is_3b: bool,
) -> Option<(u64, u64, u32)> {
    let (mut ptr, ptr_end) = ptr_range;
    let mut top = top_in;
    let mut prev_rk = rk_in;
    let hdr: u64 = if is_3b { 4 } else { 3 };
    let min_d: u64 = hdr.wrapping_add(1);
    let w_mask: u32 = if is_3b { 0xff80_8080 } else { 0xff80_8000 };
    let tag: u32 = if is_3b { 0x0080_8000 } else { 0x0080_0000 };
    let rk_mask: u32 = if is_3b { 0x00ff_ffff } else { 0x00ff_ff00 };
    let tail_mask: u32 = w_mask & 0x80ff_ffff;
    while ptr < ptr_end && ptr_end.wrapping_sub(ptr) >= 8 {
        let q = load_u64_be(p, ptr);
        let o1 = (q >> 48u64) & 0xffff;
        let o2 = (q >> 32u64) & 0xffff;
        let o3 = (q >> 16u64) & 0xffff;
        let o4 = q & 0xffff;
        let d1 = top.wrapping_sub(o1);
        if d1.wrapping_sub(min_d) > 126 {
            if o1 < target_top || o1.wrapping_add(min_d) > top {
                return None;
            }
            break;
        }
        let w1 = load_u32_be(p, o1);
        if (w1 & w_mask) != (((d1.wrapping_sub(hdr) as u32) << 24u32) | tag) {
            if o1 < target_top {
                return None;
            }
            break;
        }
        let r1 = w1 & rk_mask;
        if r1 <= prev_rk {
            return None;
        }
        let d2 = o1.wrapping_sub(o2);
        if d2.wrapping_sub(min_d) > 126 {
            if o2 < target_top || o2.wrapping_add(min_d) > o1 {
                return None;
            }
            prev_rk = r1;
            top = o1;
            ptr = ptr.wrapping_add(2);
            break;
        }
        let w2 = load_u32_be(p, o2);
        if (w2 & w_mask) != (((d2.wrapping_sub(hdr) as u32) << 24u32) | tag) {
            if o2 < target_top {
                return None;
            }
            prev_rk = r1;
            top = o1;
            ptr = ptr.wrapping_add(2);
            break;
        }
        let r2 = w2 & rk_mask;
        if r2 <= r1 {
            return None;
        }
        let d3 = o2.wrapping_sub(o3);
        if d3.wrapping_sub(min_d) > 126 {
            if o3 < target_top || o3.wrapping_add(min_d) > o2 {
                return None;
            }
            prev_rk = r2;
            top = o2;
            ptr = ptr.wrapping_add(4);
            break;
        }
        let w3 = load_u32_be(p, o3);
        if (w3 & w_mask) != (((d3.wrapping_sub(hdr) as u32) << 24u32) | tag) {
            if o3 < target_top {
                return None;
            }
            prev_rk = r2;
            top = o2;
            ptr = ptr.wrapping_add(4);
            break;
        }
        let r3 = w3 & rk_mask;
        if r3 <= r2 {
            return None;
        }
        let d4 = o3.wrapping_sub(o4);
        if d4.wrapping_sub(min_d) > 126 {
            if o4 < target_top || o4.wrapping_add(min_d) > o3 {
                return None;
            }
            prev_rk = r3;
            top = o3;
            ptr = ptr.wrapping_add(6);
            break;
        }
        let w4 = load_u32_be(p, o4);
        if (w4 & w_mask) != (((d4.wrapping_sub(hdr) as u32) << 24u32) | tag) {
            if o4 < target_top {
                return None;
            }
            prev_rk = r3;
            top = o3;
            ptr = ptr.wrapping_add(6);
            break;
        }
        let r4 = w4 & rk_mask;
        if r4 <= r3 || o4 < target_top {
            return None;
        }
        prev_rk = r4;
        top = o4;
        ptr = ptr.wrapping_add(8);
    }
    while ptr < ptr_end {
        let off = load_u16_be(p, ptr) as u64;
        if off < target_top || off > top.wrapping_sub(4) {
            return None;
        }
        let wb = load_u32_be(p, off);
        if (wb & tail_mask) != tag {
            break;
        }
        let b0 = (wb >> 24u32) as u64;
        let rk = wb & rk_mask;
        if b0 == 0 || off.wrapping_add(hdr).wrapping_add(b0) != top || rk <= prev_rk {
            return None;
        }
        prev_rk = rk;
        top = off;
        ptr = ptr.wrapping_add(2);
    }
    Some((ptr, top, prev_rk))
}

pub fn verify_seek_leaf_fast(
    page: &[u8],
    u: u64,
    first: u64,
    count: u64,
    content: u64,
    target_top: u64,
) -> Option<SeekLayout> {
    let plen = page.len() as u64;
    if u < MIN_USABLE_SIZE
        || u > MAX_PAGE_SIZE
        || u > plen
        || count == 0
        || count > 32768
        || content < 8
        || content > u
        || first > content
        || (count << 1u64) > content.wrapping_sub(first)
        || target_top < content
        || target_top > u
        || (count << 2u64) > u.wrapping_sub(content)
    {
        return None;
    }
    let p = &page[..u as usize];
    let off0 = load_u16_be(p, first) as u64;
    if off0 < target_top || off0 > u.wrapping_sub(4) {
        return None;
    }
    let mut top = u;
    let mut ptr = first.wrapping_add(2);
    let ptr_end = first.wrapping_add(count << 1u64);
    let wb0 = load_u32_be(p, off0);
    let hb0 = wb0 & 0x8080_8080;
    let b0_0 = (wb0 >> 24u32) as u64;
    let low: i64;
    let mut high: i64;
    if hb0 == 0x0080_8000 {
        if b0_0 == 0 || off0.wrapping_add(4).wrapping_add(b0_0) != top {
            return None;
        }
        let mut prev_rk = wb0 & 0x00ff_ffff;
        low = decode_be_varint3(prev_rk);
        top = off0;
        if ptr < ptr_end && ptr_end.wrapping_sub(ptr) >= 8 {
            let (np, nt, nr) = verify_leaf_dense_3b(p, ptr, ptr_end, top, prev_rk, target_top);
            ptr = np;
            top = nt;
            prev_rk = nr;
        }
        let (np, nt, nr) =
            verify_leaf_varint_run(p, (ptr, ptr_end), top, prev_rk, target_top, true)?;
        ptr = np;
        top = nt;
        prev_rk = nr;
        high = decode_be_varint3(prev_rk);
        if ptr == ptr_end {
            if top != target_top {
                return None;
            }
            return Some(SeekLayout {
                header: PageLayout {
                    kind: PAGE_LEAF_TABLE,
                    first,
                    count,
                    content,
                },
                low,
                high,
            });
        }
    } else if (wb0 & 0x8080_8000) == 0x0080_0000 {
        if b0_0 == 0 || off0.wrapping_add(3).wrapping_add(b0_0) != top {
            return None;
        }
        let mut prev_rk = wb0 & 0x00ff_ff00;
        low = decode_be_varint2(prev_rk >> 8u32);
        top = off0;
        let (np, nt, nr) =
            verify_leaf_varint_run(p, (ptr, ptr_end), top, prev_rk, target_top, false)?;
        ptr = np;
        top = nt;
        prev_rk = nr >> 8u32;
        high = decode_be_varint2(prev_rk);
        if ptr == ptr_end {
            if top != target_top {
                return None;
            }
            return Some(SeekLayout {
                header: PageLayout {
                    kind: PAGE_LEAF_TABLE,
                    first,
                    count,
                    content,
                },
                low,
                high,
            });
        }
    } else {
        let max_local = u.wrapping_sub(35);
        if (wb0 & 0x8080_0000) == 0 && b0_0 >= 2 {
            if off0.wrapping_add(2).wrapping_add(b0_0) != top {
                return None;
            }
            low = ((wb0 >> 16u32) & 0x7f) as u64 as i64;
        } else {
            let k0 = verify_seek_leaf_wide(p, off0, top, max_local);
            if k0 < 0 {
                return None;
            }
            low = k0;
        }
        high = low;
        top = off0;
    }
    let max_local = u.wrapping_sub(35);
    while ptr < ptr_end {
        let off = load_u16_be(p, ptr) as u64;
        if off < target_top || off > top.wrapping_sub(4) {
            return None;
        }
        let wb = load_u32_be(p, off);
        let b0 = (wb >> 24u32) as u64;
        let key: i64;
        if (wb & 0x8080_8080) == 0x0080_8000 {
            if b0 == 0 || off.wrapping_add(4).wrapping_add(b0) != top {
                return None;
            }
            key = decode_be_varint3(wb & 0x00ff_ffff);
        } else if (wb & 0x8080_8000) == 0x0080_0000 {
            if b0 == 0 || off.wrapping_add(3).wrapping_add(b0) != top {
                return None;
            }
            key = decode_be_varint2((wb >> 8u32) & 0x0000_ffff);
        } else if (wb & 0x8080_0000) == 0 && b0 >= 2 {
            if off.wrapping_add(2).wrapping_add(b0) != top {
                return None;
            }
            key = ((wb >> 16u32) & 0x7f) as u64 as i64;
        } else {
            key = verify_seek_leaf_wide(p, off, top, max_local);
        }
        if key <= high {
            return None;
        }
        high = key;
        top = off;
        ptr = ptr.wrapping_add(2);
    }
    if top != target_top {
        return None;
    }
    Some(SeekLayout {
        header: PageLayout {
            kind: PAGE_LEAF_TABLE,
            first,
            count,
            content,
        },
        low,
        high,
    })
}

/// Fast exact verification for non-empty, freeblock-free, descending-contiguous
/// table leaf and interior pages with wholly local cells and 1..4-byte rowid
/// varints. Returns `.None` for any other shape or error so `verify_seek_page_slow`
/// runs the full bitmap walk and preserves exact error reporting.
pub fn verify_seek_table_fast(page: &[u8], id: PageId, g: Geometry) -> Option<SeekLayout> {
    if !valid_geometry(g) {
        return None;
    }
    let raw = id.raw as u64;
    if raw == 0 || raw > MAX_DB_PAGES || is_lock_page(g, raw) {
        return None;
    }
    let u = g.usable;
    if u < MIN_USABLE_SIZE || u > MAX_PAGE_SIZE || u > page.len() as u64 {
        return None;
    }
    let hdr = if id.raw == 1 { 100u64 } else { 0 };
    if u.wrapping_sub(hdr) < 8 {
        return None;
    }
    let kind = page[hdr as usize];
    if load_u16_be(page, hdr.wrapping_add(1)) != 0 {
        return None;
    }
    let count = load_u16_be(page, hdr.wrapping_add(3)) as u64;
    if count == 0 || count > 32768 {
        return None;
    }
    let start = load_u16_be(page, hdr.wrapping_add(5)) as u64;
    let content = if start == 0 {
        if u != MAX_PAGE_SIZE {
            return None;
        }
        MAX_PAGE_SIZE
    } else {
        start
    };
    let frag = page[hdr.wrapping_add(7) as usize] as u64;
    if frag > 60 || content > u || frag > u.wrapping_sub(content) {
        return None;
    }
    let target_top = content.wrapping_add(frag);
    if kind == PAGE_LEAF_TABLE {
        let first = hdr.wrapping_add(8);
        if first > content
            || (count << 1u64) > content.wrapping_sub(first)
            || (count << 2u64) > u.wrapping_sub(content)
        {
            return None;
        }
        return verify_seek_leaf_fast(page, u, first, count, content, target_top);
    }
    if kind == PAGE_INTERIOR_TABLE {
        if u.wrapping_sub(hdr) < 12 {
            return None;
        }
        let first = hdr.wrapping_add(12);
        if first > content
            || (count << 1) > content.wrapping_sub(first)
            || (count << 2) > u.wrapping_sub(content)
        {
            return None;
        }
        let lock_pg = lock_page(g);
        let rc = load_u32_be(page, hdr.wrapping_add(8));
        if rc <= 1 || rc == id.raw || rc as u64 > MAX_DB_PAGES || rc as u64 == lock_pg {
            return None;
        }
        let mut top = u;
        let mut low = 0i64;
        let mut high = 0i64;
        let mut ptr = first;
        let mut i = 0u64;
        while i < count {
            let off = load_u16_be(page, ptr) as u64;
            if off < target_top || off >= top || top.wrapping_sub(off) < 5 {
                return None;
            }
            let ch = load_u32_be(page, off);
            if ch <= 1 || ch == id.raw || ch as u64 > MAX_DB_PAGES || ch as u64 == lock_pg {
                return None;
            }
            let rem = top.wrapping_sub(off).wrapping_sub(4);
            let r0 = page[off.wrapping_add(4) as usize] as u64;
            let rkey: u64;
            let end: u64;
            if r0 < 0x80 {
                rkey = r0;
                end = off.wrapping_add(5);
            } else if rem >= 2 {
                let r1 = page[off.wrapping_add(5) as usize] as u64;
                if r1 < 0x80 {
                    rkey = ((r0 & 0x7f) << 7) | r1;
                    end = off.wrapping_add(6);
                } else if rem >= 3 {
                    let r2 = page[off.wrapping_add(6) as usize] as u64;
                    if r2 < 0x80 {
                        rkey = ((r0 & 0x7f) << 14) | ((r1 & 0x7f) << 7) | r2;
                        end = off.wrapping_add(7);
                    } else if rem >= 4 {
                        let r3 = page[off.wrapping_add(7) as usize] as u64;
                        if r3 >= 0x80 {
                            return None;
                        }
                        rkey = ((r0 & 0x7f) << 21) | ((r1 & 0x7f) << 14) | ((r2 & 0x7f) << 7) | r3;
                        end = off.wrapping_add(8);
                    } else {
                        return None;
                    }
                } else {
                    return None;
                }
            } else {
                return None;
            }
            if end != top {
                return None;
            }
            let key = rkey as i64;
            if i == 0 {
                low = key;
            } else if key <= high {
                return None;
            }
            high = key;
            top = off;
            ptr = ptr.wrapping_add(2);
            i = i.wrapping_add(1);
        }
        return Some(SeekLayout {
            header: PageLayout {
                kind,
                first,
                count,
                content,
            },
            low,
            high,
        });
    }
    None
}
