pub mod access;
pub mod balance;
pub mod btree;
pub mod bulk;
pub mod cursor;
pub mod lists;
pub mod lookup;
pub mod mutate;
pub mod node;
pub use access::*;
pub use balance::*;
pub use btree::*;
pub use bulk::*;
pub use cursor::*;
pub use lists::*;
pub use lookup::*;
pub use mutate::*;
pub use node::*;

use crate::*;

// The one tree editor's typed coordinates, cursor and mutation entry. A cursor
// keeps only root-relative steps and a position stamped with the pager's
// mutation epoch; every page is fetched again by PageId before it is read.
// change_cell resolves and proves its target, stages the edited node as a
// logical cell list and hands it to balance (balance.blood), which is the
// only writer of tree pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    At,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundKind {
    Lower,
    Upper,
}

#[derive(Clone, Copy, Debug)]
pub enum Key<'a> {
    Rowid(i64),
    Record(&'a [u8], u32),
}

#[derive(Debug)]
pub enum SavedKey {
    Rowid(i64),
    Record(Bytes, u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub page: PageId,
    pub child: u32,
}

/// height 0 is a leaf entry; an index branch entry carries its levels above the leaf layer.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub page: PageId,
    pub slot: CellId,
    pub side: Side,
    pub height: u32,
    pub revision: Epoch,
}

#[derive(Debug)]
pub struct Cursor {
    pub tree: TreeId,
    pub schema: Epoch,
    pub revision: Epoch,
    pub at: VisibilityAt,
    pub path: Vec<Step>,
    pub here: Option<Place>,
    pub resume: Option<SavedKey>,
    pub direction: Direction,
}

#[derive(Clone, Copy, Debug)]
pub struct Walk {
    pub data: Payload,
    pub next: Option<PageId>,
    pub remaining: u64,
    pub consumed: u64,
    pub tortoise: u32,
    pub visited: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Add,
    Remove,
    Replace,
}

#[derive(Clone, Copy, Debug)]
pub enum Change<'a> {
    Add(Key<'a>, &'a [u8]),
    Remove(Key<'a>),
    Replace(Key<'a>, &'a [u8]),
}

#[derive(Debug)]
pub struct Encoded {
    pub bytes: Bytes,
    pub offsets: Vec<u32>,
    pub ops: Vec<Op>,
}

/// A logical run of cells: each LocalCell spans its body in bytes (no child
/// prefix, no minimum-size padding); left carries the child link of a branch cell.
#[derive(Debug)]
pub struct Neighborhood {
    pub pages: Vec<PageId>,
    pub cells: Vec<LocalCell>,
    pub bytes: Bytes,
    pub right: Option<PageId>,
    pub cuts: Vec<u32>,
    pub costs: Vec<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct PendingDivider {
    pub depth: u32,
    pub slot: CellId,
    pub span: Span,
}

pub const LC_SLOTS: u64 = 256;

pub const LC_MASK: u32 = 255;

pub const LC_NO_FREE: u32 = 0xffff_ffff;

pub const LC_HAS_FB: u32 = 0x8000_0000;

pub const LC_FREE_MASK: u32 = 0x7fff_ffff;

pub const LC_FB_LANES: u64 = 16;

pub const RT_MAX_KEYS: u32 = 512;

/// Compact 32-byte cached frame slot and optional exact free-byte count
/// (`LC_NO_FREE` when unknown; bit 31 `LC_HAS_FB` marks a valid `LC_FB_LANES`-wide
/// slice in `TreeWork.lc_fb` when `free_bytes != LC_NO_FREE`). Valid while
/// `gen == TreeWork.lc_gen` and the frame at `slot` still carries `(incarnation, content, page)`.
#[derive(Clone, Copy, Debug)]
pub struct LeafCache {
    pub page: u32,
    pub gen_: u32,
    pub slot: u32,
    pub free_bytes: u32,
    pub incarnation: u64,
    pub content: u64,
}

/// Out-parameter for `tr_rowid_lookup`, avoiding a large sret tuple return.
#[derive(Clone, Copy, Debug)]
pub struct RowidHit {
    pub has_overflow: bool,
    pub has_free: bool,
    pub free_bytes: u32,
    pub off: u32,
    pub total: u64,
    pub begin: u32,
    pub end: u32,
    pub leaf: PageId,
    pub slot: u32,
    pub depth: u32,
    pub node: Node,
}

#[inline]
pub fn empty_rowid_hit() -> RowidHit {
    RowidHit {
        has_overflow: false,
        has_free: false,
        free_bytes: 0,
        off: 0,
        total: 0,
        begin: 0,
        end: 0,
        leaf: PageId { raw: 0 },
        slot: 0,
        depth: 0,
        node: Node {
            kind: NodeKind::TableLeaf,
            first: 0,
            count: 0,
            content: 0,
            right: None,
            free_bytes: 0,
        },
    }
}

#[inline]
pub fn tr_tag_eq(a: Tag, b: Tag) -> bool {
    if a.page.raw != b.page.raw {
        return false;
    }
    match (a.version, b.version) {
        (VersionKey::Private(x), VersionKey::Private(y)) => x.raw == y.raw,
        (VersionKey::Main(x), VersionKey::Main(y)) => x.raw == y.raw,
        (VersionKey::Wal(x1, x2), VersionKey::Wal(y1, y2)) => x1.raw == y1.raw && x2.raw == y2.raw,
        (VersionKey::Virtual(x), VersionKey::Virtual(y)) => x.raw == y.raw,
        (VersionKey::Hot(x1, x2), VersionKey::Hot(y1, y2)) => x1.raw == y1.raw && x2 == y2,
        _ => false,
    }
}

/// Reusable mutation scratch. cell holds the staged stored cell of the change in
/// flight (no child prefix), independent of out, which receives node images
/// and local edit programs.
#[derive(Debug)]
pub struct TreeWork {
    pub decode: Decode,
    pub check: LayoutScratch,
    pub out: Encoded,
    pub cell: Bytes,
    pub group: Neighborhood,
    pub gather: Neighborhood,
    pub next: Neighborhood,
    pub path: Vec<Step>,
    pub divider: Bytes,
    pub pending_replace: Option<PendingDivider>,
    pub lc_entries: Vec<LeafCache>,
    pub lc_fb: Vec<u16>,
    pub lc_gen: u32,
    pub lc_snap: Epoch,
    pub lc_lease: Epoch,
    pub lc_schema: Epoch,
    pub lc_levels: u64,
    pub lc_mutation: Epoch,
    pub rt_root: u32,
    pub rt_slot: u32,
    pub rt_gen: u32,
    pub rt_right: u32,
    pub rt_inc: u64,
    pub rt_content: u64,
    pub rt_keys: Vec<i64>,
    pub rt_kids: Vec<u32>,
    pub rt2_root: u32,
    pub rt2_slot: u32,
    pub rt2_gen: u32,
    pub rt2_right: u32,
    pub rt2_inc: u64,
    pub rt2_content: u64,
    pub rt2_keys: Vec<i64>,
    pub rt2_kids: Vec<u32>,
    pub ir_root: u32,
    pub ir_slot: u32,
    pub ir_gen: u32,
    pub ir_right: u32,
    pub ir_inc: u64,
    pub ir_content: u64,
    pub ir_flags: u8,
    pub ir_kind: u8,
    pub ir_keys: Vec<i64>,
    pub ir_kids: Vec<u32>,
    pub ir_offs: Vec<u32>,
    pub ir_bytes: Bytes,
}

/// One row to store. id is the table rowid (or the rowid a .Rowid slot asks for);
/// vals are the columns in declaration order.
#[derive(Clone, Debug)]
pub struct WriteRow {
    pub id: i64,
    pub vals: Vec<OwnedVal>,
}

// ---- scratch owners ----------------------------------------------------------
pub fn rec_new() -> Rec {
    Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    }
}

pub fn decode_new() -> Decode {
    Decode {
        left: rec_new(),
        right: rec_new(),
        bytes: Bytes::new(),
        aux: Bytes::new(),
    }
}

pub fn layout_new() -> LayoutScratch {
    LayoutScratch {
        occupied: Vec::new(),
        starts: Vec::new(),
        ends: Vec::new(),
    }
}

pub fn encoded_new() -> Encoded {
    Encoded {
        bytes: Bytes::new(),
        offsets: Vec::new(),
        ops: Vec::new(),
    }
}

pub fn neighborhood_new() -> Neighborhood {
    Neighborhood {
        pages: Vec::new(),
        cells: Vec::new(),
        bytes: Bytes::new(),
        right: None,
        cuts: Vec::new(),
        costs: Vec::new(),
    }
}

pub fn tree_work() -> TreeWork {
    TreeWork {
        decode: decode_new(),
        check: layout_new(),
        out: encoded_new(),
        cell: Bytes::new(),
        group: neighborhood_new(),
        gather: neighborhood_new(),
        next: neighborhood_new(),
        path: Vec::new(),
        divider: Bytes::new(),
        pending_replace: None,
        lc_entries: Vec::new(),
        lc_fb: Vec::new(),
        lc_gen: 0,
        lc_snap: Epoch { raw: 0 },
        lc_lease: Epoch { raw: 0 },
        lc_schema: Epoch { raw: 0 },
        lc_levels: 0,
        lc_mutation: Epoch { raw: 0 },
        rt_root: 0,
        rt_slot: 0,
        rt_gen: 0,
        rt_right: 0,
        rt_inc: 0,
        rt_content: 0,
        rt_keys: Vec::new(),
        rt_kids: Vec::new(),
        rt2_root: 0,
        rt2_slot: 0,
        rt2_gen: 0,
        rt2_right: 0,
        rt2_inc: 0,
        rt2_content: 0,
        rt2_keys: Vec::new(),
        rt2_kids: Vec::new(),
        ir_root: 0,
        ir_slot: 0,
        ir_gen: 0,
        ir_right: 0,
        ir_inc: 0,
        ir_content: 0,
        ir_flags: 0,
        ir_kind: 0,
        ir_keys: Vec::new(),
        ir_kids: Vec::new(),
        ir_offs: Vec::new(),
        ir_bytes: Bytes::new(),
    }
}

// ---- varint and record codec -------------------------------------------------
/// Bytes the SQLite varint for v occupies: 1..8 groups of seven bits, then a ninth byte
/// carrying all eight remaining bits for the full 64-bit range.
#[inline]
pub fn varint_len(v: u64) -> u64 {
    // Z3-proved equivalent across all 2^64 u64 values: b is MSB index of (v | 1) in 0..=63.
    let b: u64 = 63 - (v | 1).leading_zeros() as u64;
    1 + (((b * 9) + 8) >> 6u64)
}

/// Out-of-line encoder for 3..9-byte SQLite varints (`v >= 0x4000`).
pub fn encode_varint_wide(v: u64) -> ([u8; 9], u64) {
    let mut out = [0; 9];
    let n = varint_len(v);
    let (hi, tail) = if n == 9 {
        (v >> 8, (v & 0xff) as u8)
    } else {
        (v >> 7, (v & 0x7f) as u8)
    };
    let lead = n - 1;
    for i in 0..lead {
        out[i as usize] = (((hi >> ((lead - 1 - i) * 7)) & 0x7f) | 0x80) as u8;
    }
    out[lead as usize] = tail;
    (out, n)
}

/// Encodes v as a SQLite varint into a 9-byte stack buffer, returning (bytes, len).
#[inline]
pub fn encode_varint(v: u64) -> ([u8; 9], u64) {
    let mut out = [0; 9];
    if v < 0x80 {
        out[0] = v as u8;
        return (out, 1);
    }
    if v < 0x4000 {
        out[0] = ((v >> 7) | 0x80) as u8;
        out[1] = (v & 0x7f) as u8;
        return (out, 2);
    }
    encode_varint_wide(v)
}

/// Appends v as a SQLite varint. Negative rowids arrive as their two's-complement u64,
/// so they take the full nine bytes and are read back as negative by the format decoder.
pub fn push_varint(out: &mut Vec<u8>, v: u64) {
    let (buf, n) = encode_varint(v);
    for i in 0..n {
        out.push(buf[i as usize]);
    }
}

/// push_varint into a byte buffer.
#[inline]
pub fn put_varint(out: &mut Bytes, v: u64) {
    if v < 0x80 {
        out.push(v as u8);
        return;
    }
    if v < 0x4000 {
        out.push(((v >> 7) | 0x80) as u8);
        out.push((v & 0x7f) as u8);
        return;
    }
    let (buf, n) = encode_varint_wide(v);
    out.extend_from_slice(&buf[..n as usize]);
}

pub fn push_be32(out: &mut Bytes, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// The narrowest serial type for an integer, with the constants 8 and 9 for 0 and 1.
#[inline(always)]
pub fn serial_int(i: i64) -> u64 {
    let u = i as u64;
    if u <= 1 {
        return 8u64.wrapping_add(u);
    }
    // Fold negatives with bitwise NOT so bit 63 is 0 and leading_zeros() is in 1..=64.
    // Byte lanes 0..=7 map (lz - 1) / 8 (8..=1 needed bytes) to serial 6,6,5,5,4,3,2,1.
    let mag = (i ^ (i >> 63)) as u64;
    let sh = (mag.leading_zeros() as u64).wrapping_sub(1) & 0x38;
    0x0102_0304_0505_0606u64.wrapping_shr(sh as u32) & 0xff
}

#[inline(always)]
pub fn tr_int_width(t: u64) -> u64 {
    if t <= 6 { serial_width_1b(t as u8) } else { 0 }
}

#[inline]
pub fn tr_serial(v: &OwnedVal) -> Result<u64, Error> {
    match v {
        OwnedVal::Null => Ok(0),
        OwnedVal::Int(i) => Ok(serial_int(*i)),
        OwnedVal::Real(_) => Ok(7),
        OwnedVal::Text(b) => {
            if b.len() > 2_147_483_647 {
                return Err(Error::ResourceLimit);
            }
            Ok(13 + 2 * b.len() as u64)
        }
        OwnedVal::Blob(b) => {
            if b.len() > 2_147_483_647 {
                return Err(Error::ResourceLimit);
            }
            Ok(12 + 2 * b.len() as u64)
        }
    }
}

#[inline]
pub fn tr_put_int(out: &mut Bytes, i: i64, w: u64) {
    let bits = i as u64;
    if w == 0 {
        return;
    }
    if w == 1 {
        out.push((bits & 0xff) as u8);
        return;
    }
    if w == 2 {
        out.extend_from_slice(&((bits & 0xffff) as u16).to_be_bytes());
        return;
    }
    if w == 4 {
        out.extend_from_slice(&((bits & 0xffff_ffff) as u32).to_be_bytes());
        return;
    }
    if w == 8 {
        out.extend_from_slice(&bits.to_be_bytes());
        return;
    }
    for k in 0..w {
        let shift: u64 = (w - 1 - k) * 8;
        out.push(((bits >> shift) & 0xff) as u8);
    }
}

#[inline]
pub fn tr_put_body_as(v: &OwnedVal, code: u64, out: &mut Bytes) {
    match v {
        OwnedVal::Null => {}
        OwnedVal::Int(i) => tr_put_int(out, *i, tr_int_width(code)),
        OwnedVal::Real(f) => out.extend_from_slice(&(*f).to_bits().to_be_bytes()),
        OwnedVal::Text(b) | OwnedVal::Blob(b) => out.extend_from_slice(b),
    }
}

/// Resolve a physical slot without cloning a text or blob column.
#[inline]
pub fn tr_field(vals: &[OwnedVal], slots: &[Field], i: u64) -> Result<Field, Error> {
    if slots.is_empty() {
        return Ok(Field::Column(ColumnId { raw: i as u32 }));
    }
    let f = slots[i as usize];
    if let Field::Column(c) = f
        && c.raw as u64 >= vals.len() as u64
    {
        return Err(Error::Usage);
    }
    Ok(f)
}

#[inline]
pub fn tr_code(vals: &[OwnedVal], id: i64, f: Field) -> Result<u64, Error> {
    match f {
        Field::Column(c) => tr_serial(&vals[c.raw as usize]),
        Field::NullAlias => Ok(0),
        Field::Rowid => Ok(serial_int(id)),
    }
}

/// The header length H of a record whose serial varints take serials bytes:
/// H = varint_len(H) + serials.
#[inline(always)]
pub fn serial_header_len(serials: u64) -> u64 {
    if serials < 127 {
        return serials + 1;
    }
    let mut h = serials + 2;
    while varint_len(h) + serials != h {
        h += 1;
    }
    h
}

#[inline]
pub fn tr_emit_record(
    vals: &[OwnedVal],
    id: i64,
    slots: &[Field],
    codes: &[u64],
    serials: u64,
    body: u64,
    out: &mut Bytes,
) {
    let h = serial_header_len(serials);
    out.reserve((h + body) as usize);
    put_varint(out, h);
    for i in 0..codes.len() as u64 {
        put_varint(out, codes[i as usize]);
    }
    for i in 0..codes.len() as u64 {
        if slots.is_empty() {
            tr_put_body_as(&vals[i as usize], codes[i as usize], out);
        } else {
            match slots[i as usize] {
                Field::Column(c) => tr_put_body_as(&vals[c.raw as usize], codes[i as usize], out),
                Field::NullAlias => {}
                Field::Rowid => tr_put_int(out, id, tr_int_width(codes[i as usize])),
            }
        }
    }
}

/// Encode one canonical record into out (cleared first). Empty slots write every value
/// in order.
pub fn put_record(
    vals: &[OwnedVal],
    id: i64,
    slots: &[Field],
    out: &mut Bytes,
) -> Result<(), Error> {
    out.clear();
    let n = if slots.is_empty() {
        vals.len() as u64
    } else {
        slots.len() as u64
    };
    let (mut serials, mut body) = (0u64, 0u64);
    if n <= 32 {
        let mut codes = [0u64; 32];
        for i in 0..n {
            let c = tr_code(vals, id, tr_field(vals, slots, i)?)?;
            codes[i as usize] = c;
            serials += varint_len(c);
            body += serial_len(c)?;
        }
        tr_emit_record(vals, id, slots, &codes[..n as usize], serials, body, out);
        return Ok(());
    }
    let mut codes = Vec::with_capacity(n as usize);
    for i in 0..n {
        let c = tr_code(vals, id, tr_field(vals, slots, i)?)?;
        codes.push(c);
        serials += varint_len(c);
        body += serial_len(c)?;
    }
    tr_emit_record(vals, id, slots, &codes, serials, body, out);
    Ok(())
}

/// put_record of an index entry (key, rowid) whose key is an integer or NULL.
/// Both serial types fit one varint byte, so the header is three bytes.
pub fn put_index_int_record(key: Option<i64>, rowid: i64, out: &mut Bytes) {
    out.clear();
    let ks: u64 = match key {
        Some(k) => serial_int(k),
        None => 0,
    };
    let rs = serial_int(rowid);
    out.push(3);
    out.push(ks as u8);
    out.push(rs as u8);
    if let Some(k) = key {
        tr_put_int(out, k, tr_int_width(ks));
    }
    tr_put_int(out, rowid, tr_int_width(rs));
}

pub fn encode_record_into(row: &WriteRow, slots: &[Field], out: &mut Encoded) -> Result<(), Error> {
    put_record(&row.vals, row.id, slots, &mut out.bytes)
}

/// Apply a Patch.Program to a page image held outside the pool, with the same
/// whole-plan validation as patch_page: no operation runs unless all are in [low, end).
pub fn run_program(
    page: &mut Bytes,
    low: u64,
    end: u64,
    ops: &[Op],
    src: &[u8],
) -> Result<(), Error> {
    if end > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    for &op in ops.iter() {
        check_op(op, src.len() as u64, low, end)?;
    }
    for &op in ops.iter() {
        run_op(page, 0, op, src);
    }
    Ok(())
}
