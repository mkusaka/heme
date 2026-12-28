pub mod catalog;
pub mod index;
pub use catalog::*;
pub use index::*;

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeKind {
    Schema,
    Rowids(TableId),
    Clustered(TableId),
    Secondary(IndexId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Column(ColumnId),
    NullAlias,
    Rowid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Asc,
    Desc,
}

#[derive(Clone, Copy, Debug)]
pub struct SortTerm {
    pub field: u32,
    pub coll: Collation,
    pub direction: Direction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UniquePrefix {
    None,
    Terms(u32),
}

#[derive(Clone, Debug)]
pub struct TreeSpec {
    pub id: TreeId,
    pub root: PageId,
    pub kind: TreeKind,
    pub slots: Vec<Field>,
    pub order: Vec<SortTerm>,
    pub unique: UniquePrefix,
    pub partial: Option<Query>,
}

#[derive(Clone, Debug)]
pub struct Rules {
    pub primary: TreeId,
    pub secondaries: Vec<TreeId>,
    pub required: Vec<bool>,
    pub checks: Vec<Query>,
    pub defaults: Vec<DefaultExpr>,
    pub strict: Vec<StrictClass>,
    pub primary_index: Option<u64>,
    pub has_references: bool,
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub epoch: Epoch,
    pub schema: Schema,
    pub trees: Vec<TreeSpec>,
    pub tables: Vec<Rules>,
    pub objects: Option<SqlObjects>,
}

/// Secondary-index coverage certificate. `Exact` was already proved on the
/// committed snapshot for its `schema_epoch`; `Pending` was proved only inside
/// the current uncommitted write transaction and is dropped on full rollback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    Unknown,
    Exact(Epoch, Epoch),
    Pending(Epoch, Epoch),
}

#[derive(Debug)]
pub enum ClassCounts {
    Collecting(Vec<u16>),
    Zero,
    Ready(Vec<u16>),
    Unavailable,
}

#[derive(Debug)]
pub struct Classes {
    pub table: TableId,
    pub column: ColumnId,
    pub state: ClassCounts,
}

pub const CLASS_DELTA_CAP: u64 = 4;

pub const CLASS_DELTA_SLOT_MASK: u32 = 0x3FFF;

pub const CLASS_DELTA_SUB: u32 = 0x4000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassDeltaDir {
    Add,
    Sub,
}

/// Packed inline signed histogram deltas `(class_idx << 16) | sign_bit | slot` recorded
/// against `Evidence.committed` before materializing a copy-on-write `Vec<WorkClass>`.
/// Bit 14 (`CLASS_DELTA_SUB`) encodes `-1` when set and `+1` when clear; bits 0..13 hold
/// the 14-bit bucket slot (`CLASS_BUCKETS == 16_384`).
/// Invariants:
/// - Every entry points at a `ClassCounts.Zero` or `ClassCounts.Ready` class of length
///   `CLASS_BUCKETS` whose
///   index fits in `u16`.
/// - Opposite-sign entries for the same `(class_idx, slot)` cancel on record, so all
///   pending entries for a bucket share one sign.
/// - Every cumulative bucket count (`committed + net`) stays in `0..=65535`, so `.Delta`
///   never alters any class's `.Ready`/`.Unavailable` status and applies order-independently.
#[derive(Clone, Copy, Debug)]
pub struct ClassDelta {
    pub entries: [u32; 4],
    pub len: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassSlotKind {
    Collecting,
    Ready,
    Unavailable,
}

/// Per-slot working histogram inside `ClassWork.Active`.
/// `Inherited(index)` borrows `Evidence.committed[index]` without cloning its 32 KiB
/// bucket vector until a write edits the slot or `commit_class_work` moves it out.
/// Invariant: every `Inherited(index)` in an `Active` vector is `< committed.len()`
/// and appears at most once across that vector.
#[derive(Debug)]
pub enum ClassEntry {
    Inherited(u64),
    Owned(ClassCounts),
}

#[derive(Debug)]
pub struct WorkClass {
    pub table: TableId,
    pub column: ColumnId,
    pub state: ClassEntry,
}

#[derive(Clone, Copy, Debug)]
pub enum PreserveSource {
    Committed(ClassDelta),
    Active,
}

#[derive(Debug)]
pub enum ClassWork {
    Same,
    Delta(ClassDelta),
    Active(Vec<WorkClass>),
    Unavailable,
}

#[derive(Debug)]
pub struct Evidence {
    pub coverage: Vec<Coverage>,
    pub committed: Vec<Classes>,
    pub current: ClassWork,
    pub trusted: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum OwnerEdge {
    Root(TreeId),
    Child(TreeId, PageId),
    Overflow(PageId),
    Trunk,
    Free,
}

#[derive(Clone, Copy, Debug)]
pub struct Admission {
    pub claims: Claims,
}

/// Prefix equality for SQLite's reserved names (ASCII case folding only).
#[inline]
pub fn admit_prefix(name: &str, head: &str) -> bool {
    name.len() >= head.len() && bytes_eq_ci(name.as_bytes(), 0, head.len() as u64, head)
}

#[derive(Clone, Copy, Debug)]
pub struct NodeRecord {
    pub left: Option<PageId>,
    pub rowid: Option<i64>,
    pub payload: Option<Payload>,
}

/// A branch saves child coordinates and the *local* bytes of its promoted
/// records. Overflow chains are visited in order, never buffered per child.
#[derive(Debug)]
pub struct ProofBranch {
    pub page: PageId,
    pub cells: Vec<NodeRecord>,
    pub local: Bytes,
    pub base: u64,
    pub right: PageId,
    pub next: u64,
}

pub const SHORT_CACHE_SHIFT: u64 = 60;

pub const SHORT_CACHE_MUL: u64 = 0x9e37_79b9_7f4a_7c15;

pub const SHORT_CACHE_PLANS: u64 = 2;

#[inline(always)]
pub fn short_shape_slot(shape: u64) -> u64 {
    shape
        .wrapping_mul(SHORT_CACHE_MUL)
        .wrapping_shr(SHORT_CACHE_SHIFT as u32)
}

#[derive(Debug)]
pub struct RecordProof {
    pub rec: Rec,
    pub header: Bytes,
    pub total: u64,
    pub last_row: Option<i64>,
    pub short: u64,
    /// Direct-mapped cache of proven short-row shapes (`short_shape != 0`)
    /// and their packed `body_offset`s for up to `SHORT_CACHE_PLANS` (2) integer
    /// histogram plans (plan 0 in bits 0..7, plan 1 in bits 8..15).
    pub short_keys: [u64; 16],
    pub short_offs: [u16; 16],
    pub last_key: Vec<Val>,
    /// Every term of the last key is an integer, held in `ints`; last_key
    /// is refreshed from it before the general path compares.
    pub int_key: bool,
    pub ints: [i64; 8],
    pub last_bytes: Bytes,
    pub overflow: Bytes,
}

pub fn record_proof() -> RecordProof {
    RecordProof {
        rec: Rec {
            types: Vec::new(),
            offs: Vec::new(),
            body: 0,
        },
        last_row: None,
        short: 0,
        short_keys: [0; 16],
        short_offs: [0; 16],
        total: 0,
        header: Bytes::new(),
        last_key: Vec::new(),
        int_key: false,
        ints: [0; 8],
        last_bytes: Bytes::new(),
        overflow: Bytes::new(),
    }
}

/// Length and *every* header byte have to match. Only then are the
/// previous record's serial widths and absolute offsets a proof for this
/// record too. Values, ordering and overflow ownership are never reused.
#[inline]
pub fn proof_header(r: &mut RecordProof, prefix: &[u8], total: u64) -> Result<(), Error> {
    let old = r.header.len() as u64;
    if total == r.total && prefix.len() as u64 >= old && r.header == prefix[..old as usize] {
        return Ok(());
    }
    checked_record(prefix, total, &mut r.rec)?;
    r.header.clear();
    r.header.push_bytes(&prefix[..r.rec.body as usize]);
    r.total = total;
    Ok(())
}

/// One incoming edge, irrespective of how often its page is read.
pub fn prove_edge(
    p: &mut Pager,
    a: &mut Admission,
    page: PageId,
    why: OwnerEdge,
) -> Result<(), Error> {
    let _ = page_id(p.pool.geometry, page.raw as u64, page_count(p))?;
    if page.raw == 1 && !matches!(why, OwnerEdge::Root(_)) {
        return Err(Error::Corrupt);
    }
    claim(&mut p.work, &mut a.claims, page)
}

/// The table stream is strictly increasing. At a branch, the last value of
/// the left subtree may be *below* its fence after deletions. The next row
/// must be strictly above it. This also works at the two i64 endpoints.
#[inline]
pub fn proof_rowid(r: &mut RecordProof, rowid: i64) -> Result<(), Error> {
    if let Some(last) = r.last_row
        && rowid <= last
    {
        return Err(Error::Corrupt);
    }
    r.last_row = Some(rowid);
    Ok(())
}

/// Compare each physical key with its predecessor just once. Keep decoded
/// scalars; only strings and blobs need bytes to survive the window.
pub fn proof_order(spec: &TreeSpec, bytes: &[u8], r: &mut RecordProof) -> Result<(), Error> {
    let n = spec.order.len() as u64;
    if n == 0 || (r.rec.types.len() as u64) < n {
        return Err(Error::Corrupt);
    }
    if r.int_key {
        for i in 0..r.last_key.len() as u64 {
            r.last_key[i as usize] = Val::Int(r.ints[i as usize]);
        }
    }
    let first = r.last_key.is_empty();
    let mut equal = !first;
    let mut has_null = false;
    let mut ints = true;
    let mut retain = 0u64;
    for i in 0..n {
        let term = spec.order[i as usize];
        let slot = term.field as u64;
        if slot >= spec.slots.len() as u64 || slot >= r.rec.types.len() as u64 {
            return Err(Error::Corrupt);
        }
        let v = val_from_serial(bytes, r.rec.types[slot as usize], r.rec.offs[slot as usize])?;
        if matches!(v, Val::Null) {
            if matches!(spec.kind, TreeKind::Clustered(_)) {
                return Err(Error::Corrupt);
            }
            has_null = true;
        }
        if matches!(spec.slots[slot as usize], Field::Rowid) && !matches!(v, Val::Int(_)) {
            return Err(Error::Corrupt);
        }
        if equal {
            let ord = admit_value_cmp(r.last_key[i as usize], &r.last_bytes, v, bytes, term.coll);
            if !matches!(ord, Ordering::Equal) {
                if matches!(ord, Ordering::Less) != matches!(term.direction, Direction::Asc) {
                    return Err(Error::Corrupt);
                }
                equal = false;
            } else if !has_null && spec.unique == UniquePrefix::Terms((i + 1) as u32) {
                return Err(Error::Corrupt);
            }
        }
        if let Val::Text { off, len } = v {
            retain = retain.max(off as u64 + len as u64);
        }
        if let Val::Blob { off, len } = v {
            retain = retain.max(off as u64 + len as u64);
        }
        if let Val::Int(x) = v
            && i < 8
        {
            r.ints[i as usize] = x;
        } else {
            ints = false;
        }
        if first {
            r.last_key.push(v);
        } else {
            r.last_key[i as usize] = v;
        }
    }
    if equal {
        return Err(Error::Corrupt);
    }
    r.int_key = ints;
    if retain != 0 {
        r.last_bytes.clear();
        r.last_bytes.push_bytes(&bytes[..retain as usize]);
    };
    Ok(())
}

/// SQLite reads a NaN REAL as NULL, so a required serial 7 must carry a
/// number. A value past an overflowed prefix was sampled by logical offset.
/// STRICT types come from the serial alone; NULL is only a NOT NULL matter.
pub fn proof_values(sink: &AdmitSink, bytes: &[u8], rec: &Rec) -> Result<(), Error> {
    let fields = rec.types.len() as u64;
    for i in 0..sink.required.len() as u64 {
        let slot = sink.required[i as usize];
        if slot >= fields {
            if matches!(sink.defaults[slot as usize], MissingValue::Null) {
                return Err(Error::Corrupt);
            }
            continue;
        }
        let ty = rec.types[slot as usize];
        if ty == 0 {
            return Err(Error::Corrupt);
        }
        if ty == 7 {
            let off = rec.offs[slot as usize];
            let v = if off <= bytes.len() as u64 && 8 <= bytes.len() as u64 - off {
                val_from_serial(bytes, 7, off)?
            } else {
                if sink.reals[i as usize].received != 8 {
                    return Err(Error::Corrupt);
                }
                val_from_serial(&sink.reals[i as usize].bytes, 7, 0)?
            };
            if matches!(v, Val::Null) {
                return Err(Error::Corrupt);
            }
        }
    }
    if !sink.strict.is_empty() {
        for slot in 0..fields {
            if !strict_admits(sink.strict[slot as usize], rec.types[slot as usize]) {
                return Err(Error::Corrupt);
            }
        }
    };
    Ok(())
}

/// Byte width of an integer serial (1-6, 8, 9).
#[inline(always)]
pub fn int_width(t: u8) -> u64 {
    if t <= 4 {
        t as u64
    } else if t == 5 {
        6
    } else if t == 6 {
        8
    } else {
        0
    }
}

/// The integer of serial `t` at `at`, read in one load when the page
/// allows. A width past the page reads 0; the caller's length check fails.
#[inline(always)]
pub fn page_int(page: &[u8], at: u64, t: u8) -> i64 {
    let w = int_width(t);
    if w == 0 {
        return if t == 9 { 1 } else { 0 };
    }
    if page.len() >= 8 && at <= (page.len() as u64).wrapping_sub(8) {
        return (load_u64_le(page, at).swap_bytes() as i64)
            .wrapping_shr(8u64.wrapping_sub(w).wrapping_mul(8) as i64 as u32);
    }
    if at >= page.len() as u64 || w > (page.len() as u64).wrapping_sub(at) {
        return 0;
    }
    let mut v = page[at as usize] as u64;
    let negative = v >= 0x80;
    for j in 1..w {
        v = (v << 8) | page[at.wrapping_add(j) as usize] as u64;
    }
    if negative && w < 8 {
        v |= u64::MAX.wrapping_shl(w.wrapping_mul(8) as u32);
    }
    v as i64
}

/// A secondary key of at most eight integer terms, which are its fields in
/// order, after an all-integer key. Returns false, having changed nothing,
/// for any other record; then decides order exactly as proof_order does.
#[inline]
pub fn small_key(
    page: &[u8],
    base: u64,
    len: u64,
    n: u64,
    desc: u64,
    unique: u64,
    r: &mut RecordProof,
) -> Result<bool, Error> {
    if !r.int_key || len <= n || page[base as usize] as u64 != n + 1 {
        return Ok(false);
    }
    let mut cur = [0i64; 8];
    let mut at = base + n + 1;
    for i in 0..n {
        let t = page[(base + 1 + i) as usize];
        if t == 0 || t == 7 || t > 9 {
            return Ok(false);
        }
        cur[i as usize] = page_int(page, at, t);
        at += int_width(t);
    }
    if at != base + len {
        return Ok(false);
    }
    for i in 0..n {
        let x = cur[i as usize];
        let y = r.ints[i as usize];
        if x != y {
            if (y < x) == ((desc >> i) & 1 == 1) {
                return Err(Error::Corrupt);
            }
            r.ints = cur;
            return Ok(true);
        }
        if unique == i + 1 {
            return Err(Error::Corrupt);
        }
    }
    Err(Error::Corrupt)
}

/// A rowid row of at most sixteen fields with a one-byte header that stores
/// every column, needs no NaN or STRICT check, and keeps rowid order. Any
/// other row returns false having changed nothing; proof_record checks it.
#[inline]
pub fn small_row(
    id: i64,
    page: &[u8],
    base: u64,
    len: u64,
    required: u64,
    alias: u64,
    r: &mut RecordProof,
    sink: &mut AdmitSink,
) -> bool {
    let n = sink.defaults.len() as u64;
    if len <= n || page[base as usize] as u64 != n + 1 {
        return false;
    }
    if let Some(last) = r.last_row
        && id <= last
    {
        return false;
    }
    let shape = short_shape(page, base, len);
    // One RecordProof per tree. Identical serials and length prove the
    // same alias/required masks and offsets. Always read each new value.
    // Keep r.short synchronized with sink.plans[i].body_offset.
    let mut cached = false;
    let nplans = sink.plans.len() as u64;
    if shape != 0 {
        if shape == r.short {
            cached = true;
        } else if nplans <= SHORT_CACHE_PLANS {
            let idx = short_shape_slot(shape);
            if r.short_keys[idx as usize] == shape {
                let packed = r.short_offs[idx as usize] as u64;
                if nplans >= 1 {
                    sink.plans[0].body_offset = packed & 0xff;
                }
                if nplans == 2 {
                    sink.plans[1].body_offset = packed >> 8;
                }
                r.short = shape;
                cached = true;
            }
        }
    }
    if !cached {
        let mut offs = [0u64; 16];
        let mut at = base + n + 1;
        let mut nulls = 0u64;
        let mut reals = 0u64;
        for i in 0..n {
            let t = page[(base + 1 + i) as usize];
            offs[i as usize] = at;
            if t == 0 {
                nulls |= 1 << i;
            } else if t == 7 {
                reals |= 1 << i;
            } else if t == 10 || t == 11 || t >= 0x80 {
                return false;
            }
            at += if t >= 12 {
                (t as u64 - 12) / 2
            } else if t == 7 {
                8
            } else {
                int_width(t)
            };
        }
        if at != base + len || nulls & alias != alias || (nulls | reals) & required != 0 {
            return false;
        }
        for plan in sink.plans.iter_mut() {
            plan.body_offset = offs[plan.slot as usize] - base;
        }
        r.short = shape;
        if shape != 0 && nplans <= SHORT_CACHE_PLANS {
            let o0 = if nplans >= 1 {
                sink.plans[0].body_offset
            } else {
                0
            };
            let o1 = if nplans == 2 {
                sink.plans[1].body_offset
            } else {
                0
            };
            if o0 < 256 && o1 < 256 {
                let idx = short_shape_slot(shape);
                r.short_keys[idx as usize] = shape;
                r.short_offs[idx as usize] = (o0 | (o1 << 8)) as u16;
            }
        }
    }
    r.last_row = Some(id);
    for plan in sink.plans.iter_mut() {
        if !plan.active {
            continue;
        }
        let slot = plan.slot;
        let t = page[(base + 1 + slot) as usize];
        if t == 0 {
            continue;
        }
        if !serial_is_int(t as u64) {
            plan.active = false;
            continue;
        }
        let _ = {
            let value = page_int(page, base + plan.body_offset, t);
            bump_class(plan, value)
        };
    }
    true
}

/// proof_record for the local records that dominate real files, as
/// compiled by the sink. False means proof_record must check this one.
#[inline]
pub fn proof_small(
    rowid: Option<i64>,
    page: &[u8],
    base: u64,
    len: u64,
    r: &mut RecordProof,
    sink: &mut AdmitSink,
) -> Result<bool, Error> {
    match sink.small {
        SmallShape::None => Ok(false),
        SmallShape::Key(n, desc, unique) => small_key(page, base, len, n, desc, unique, r),
        SmallShape::Row(required, alias) => {
            let Some(id) = rowid else {
                return Ok(false);
            };
            Ok(small_row(id, page, base, len, required, alias, r, sink))
        }
    }
}

pub fn proof_record(
    spec: &TreeSpec,
    rowid: Option<i64>,
    bytes: &[u8],
    total: u64,
    r: &mut RecordProof,
    sink: &mut AdmitSink,
) -> Result<(), Error> {
    proof_header(r, bytes, total)?;
    let fields = r.rec.types.len() as u64;
    if let Some(id) = rowid {
        proof_rowid(r, id)?;
    }
    if matches!(spec.kind, TreeKind::Schema) {
        if fields != 5 {
            return Err(Error::Corrupt);
        }
        // Match collect_rows: charge row ownership as well as stored bytes.
        let charge = total + 128;
        if charge > MAX_BUFFERED_RECORD - sink.catalog_bytes {
            return Err(Error::Unsupported);
        }
        sink.catalog_bytes += charge;
        let mut row: Vec<OwnedVal> = Vec::new();
        let buf = Buf {
            row: bytes,
            lits: b"",
            agg: b"",
        };
        for i in 0..fields {
            row.push(owned_of(rec_val(bytes, &r.rec, i)?, buf));
        }
        let Some(id) = rowid else {
            return Err(Error::Corrupt);
        };
        sink.rowids.push(id);
        sink.catalog.push(row);
        return Ok(());
    }
    if fields > spec.slots.len() as u64 {
        return Err(Error::Corrupt);
    }
    if rowid.is_none() {
        proof_order(spec, bytes, r)?;
    }
    if matches!(spec.kind, TreeKind::Secondary(_)) {
        if fields != spec.slots.len() as u64 {
            return Err(Error::Corrupt);
        }
        proof_values(sink, bytes, &r.rec)?;
        return Ok(());
    }
    if let Some(slot) = sink.alias
        && (slot >= fields || r.rec.types[slot as usize] != 0)
    {
        return Err(Error::Corrupt);
    }
    proof_values(sink, bytes, &r.rec)?;
    for i in fields..sink.defaults.len() as u64 {
        if matches!(sink.defaults[i as usize], MissingValue::Unknown) {
            return Err(Error::Unsupported);
        }
    }
    admit_observe(sink, bytes, &r.rec, (bytes.len() as u64) < total)
}

/// Calculate how far we need to retain an overflow record. A long unprojected
/// TEXT/BLOB must be claimed all the way through its terminal zero link, but
/// it need not fit in a caller's materialization buffer.
pub fn proof_prefix(
    spec: &TreeSpec,
    prefix: &[u8],
    total: u64,
    r: &mut RecordProof,
) -> Result<u64, Error> {
    proof_header(r, prefix, total)?;
    let rec = &r.rec;
    if matches!(spec.kind, TreeKind::Schema) || matches!(spec.kind, TreeKind::Secondary(_)) {
        return Ok(total);
    }
    let mut end = rec.body;
    for &t in spec.order.iter() {
        let i = t.field as u64;
        if i >= rec.types.len() as u64 {
            return Err(Error::Corrupt);
        }
        end = end.max(rec.offs[i as usize] + serial_len(rec.types[i as usize])?);
    }
    Ok(end)
}

/// At most eight bytes of one fixed-width value, captured by logical offset.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub bytes: [u8; 8],
    pub received: u64,
}

pub fn empty_sample() -> Sample {
    Sample {
        bytes: [0; 8],
        received: 0,
    }
}

/// `part` holds record bytes from logical offset `at`.
pub fn sample_part(s: Sample, start: u64, width: u64, part: &[u8], at: u64) -> Sample {
    let stop = start + width;
    if start >= at + part.len() as u64 || stop <= at {
        return s;
    }
    let mut out = s;
    let left = at.max(start);
    let right = (at + part.len() as u64).min(stop);
    for j in left..right {
        out.bytes[(j - start) as usize] = part[(j - at) as usize];
    }
    out.received += right - left;
    out
}

/// A candidate integer or a required REAL can follow a gigabyte BLOB, or
/// straddle two overflow pages. Capture at most its eight bytes; the bytes
/// in between never enter a materialization buffer.
pub fn sample_values(sink: &mut AdmitSink, rec: &Rec, part: &[u8], at: u64) -> Result<(), Error> {
    for plan in sink.plans.iter_mut() {
        let slot = plan.slot;
        if !plan.active
            || slot >= rec.types.len() as u64
            || !serial_is_int(rec.types[slot as usize])
        {
            continue;
        }
        plan.value = sample_part(
            plan.value,
            rec.offs[slot as usize],
            serial_len(rec.types[slot as usize])?,
            part,
            at,
        );
    }
    for i in 0..sink.required.len() as u64 {
        let slot = sink.required[i as usize];
        if slot >= rec.types.len() as u64 || rec.types[slot as usize] != 7 {
            continue;
        }
        sink.reals[i as usize] =
            sample_part(sink.reals[i as usize], rec.offs[slot as usize], 8, part, at);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub enum ProofHit {
    Proof(ProofPage),
    Live(Ticket),
}

#[inline]
pub fn proof_fetch(p: &mut Pager, id: PageId, live: bool) -> Result<ProofHit, Error> {
    if live {
        Ok(ProofHit::Live(fetch(
            p,
            id,
            VisibilityAt::Current,
            ReadHint::Seek,
        )?))
    } else {
        Ok(ProofHit::Proof(proof_page(p, id)?))
    }
}

#[inline]
pub fn proof_bytes(p: &Pager, hit: ProofHit) -> Result<&[u8], Error> {
    match hit {
        ProofHit::Proof(h) => proof_view(p, h),
        ProofHit::Live(t) => page_view(p, t),
    }
}

/// The local prefix contains the header-size varint even at minimum U.
/// A link after the last byte, or a zero before it, is always a bad edge.
pub fn proof_chain(
    p: &mut Pager,
    a: &mut Admission,
    spec: &TreeSpec,
    sink: &mut AdmitSink,
    data: Payload,
    local: &[u8],
    out: &mut Bytes,
    r: &mut RecordProof,
    live: bool,
) -> Result<(), Error> {
    let Some(first) = data.first else {
        return Err(Error::Corrupt);
    };
    if data.total - local.len() as u64 > (page_count(p) - 1) * (p.pool.geometry.usable - 4) {
        return Err(Error::Corrupt);
    }
    let header_len = record_header_len(local)?;
    if header_len > data.total || header_len > 98_307 {
        return Err(Error::Corrupt);
    }
    out.clear();
    out.push_bytes(local);
    for plan in sink.plans.iter_mut() {
        plan.value = empty_sample();
    }
    for real in sink.reals.iter_mut() {
        *real = empty_sample();
    }
    let mut need = header_len;
    if local.len() as u64 >= header_len {
        need = proof_prefix(spec, local, data.total, r)?;
        sample_values(sink, &r.rec, local, 0)?;
    }
    let chunk = p.pool.geometry.usable - 4;
    let mut at = local.len() as u64;
    let mut cur = first;
    let mut from = data.page;
    while at < data.total {
        prove_edge(p, a, cur, OwnerEdge::Overflow(from))?;
        let hit = proof_fetch(p, cur, live)?;
        let page = proof_bytes(p, hit)?;
        let next = be32(page, 0)?;
        let take = chunk.min(data.total - at);
        if (next == 0) != (take == data.total - at) {
            return Err(Error::Corrupt);
        }
        if at < need {
            if need > MAX_BUFFERED_RECORD {
                if !live {
                    return Err(Error::Unsupported);
                }
                if p.stepped {
                    return Err(Error::ResourceLimit);
                }
            }
            let stop = (at + take).min(need);
            out.push_bytes(&page[4..(4 + stop - at) as usize]);
            if at < header_len && header_len <= stop {
                need = proof_prefix(spec, out, data.total, r)?;
                if need > MAX_BUFFERED_RECORD {
                    if !live {
                        return Err(Error::Unsupported);
                    }
                    if p.stepped {
                        return Err(Error::ResourceLimit);
                    }
                }
                if need > stop {
                    let end = (at + take).min(need);
                    out.push_bytes(&page[(4 + stop - at) as usize..(4 + end - at) as usize]);
                }
            }
        }
        if at + take > header_len && (!sink.plans.is_empty() || !sink.reals.is_empty()) {
            sample_values(sink, &r.rec, &page[4..(4 + take) as usize], at)?;
        }
        at += take;
        from = cur;
        if next != 0 {
            cur = PageId { raw: next };
        }
    }
    Ok(())
}

pub fn proof_detached(
    p: &mut Pager,
    a: &mut Admission,
    spec: &TreeSpec,
    sink: &mut AdmitSink,
    r: &mut RecordProof,
    c: NodeRecord,
    local: &[u8],
    live: bool,
) -> Result<(), Error> {
    let Some(data) = c.payload else {
        return Err(Error::Corrupt);
    };
    if data.first.is_none() {
        proof_record(spec, c.rowid, local, data.total, r, sink)?;
        return Ok(());
    }
    let mut full = std::mem::take(&mut r.overflow);
    proof_chain(p, a, spec, sink, data, local, &mut full, r, live)?;
    proof_record(spec, c.rowid, &full, data.total, r, sink)?;
    r.overflow = full;
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct PackedRun {
    pub idx: u64,
    pub end: u64,
    pub rem: u64,
    pub last: i64,
}

/// Advance a packed run over strictly contiguous cells whose shapes are in
/// the direct-mapped short-row cache. Validate both tracked integer plans
/// completely before committing either count so a stop leaves both untouched.
/// Caller invariants: `r` was populated by `small_row` for the same column
/// count and plan slots, and `u >= MIN_USABLE_SIZE` (so `size <= 127 <= max_local`).
pub fn packed_rows_multi(
    page: &[u8],
    content: u64,
    u: u64,
    first: u64,
    total_count: u64,
    start_next: u64,
    end0: u64,
    rem0: u64,
    last0: i64,
    active0: bool,
    slot0: u64,
    c0: &mut [u16],
    active1: bool,
    slot1: u64,
    c1: &mut [u16],
    r: &RecordProof,
) -> PackedRun {
    let mut idx = start_next;
    let mut end = end0;
    let mut rem = rem0;
    let mut last = last0;
    if u < 8
        || u > page.len() as u64
        || end0 > u
        || first > u
        || total_count > (u.wrapping_sub(first) >> 1)
        || start_next >= total_count
        || (active0 && (slot0 >= 5 || (!c0.is_empty() && c0.len() as u64 != CLASS_BUCKETS)))
        || (active1 && (slot1 >= 5 || (!c1.is_empty() && c1.len() as u64 != CLASS_BUCKETS)))
    {
        return PackedRun {
            idx: start_next,
            end: end0,
            rem: rem0,
            last: last0,
        };
    }
    let mut ptr = first.wrapping_add(start_next << 1);
    let sh0 = 1u64.wrapping_add(slot0) << 3;
    let sh1 = 1u64.wrapping_add(slot1) << 3;
    let mut min_n = 1u64;
    if active0 && slot0.wrapping_add(2) > min_n {
        min_n = slot0.wrapping_add(2);
    }
    if active1 && slot1.wrapping_add(2) > min_n {
        min_n = slot1.wrapping_add(2);
    }
    while idx < total_count {
        let off = load_u16_be(page, ptr) as u64;
        if off < content || off >= end {
            break;
        }
        let stride = end.wrapping_sub(off);
        if stride < 10 || stride > rem {
            break;
        }
        let tb = page[off as usize];
        if tb < 8 || tb > 127 {
            break;
        }
        let size = tb as u64;
        if size.wrapping_add(2) > stride || size.wrapping_add(4) < stride {
            break;
        }
        let prefix = stride.wrapping_sub(size);
        let b0 = page[off.wrapping_add(1) as usize];
        let raw_id = if prefix == 2 {
            if b0 >= 0x80 {
                break;
            }
            b0 as u64
        } else if prefix == 3 {
            let b1 = page[off.wrapping_add(2) as usize];
            if b0 < 0x80 || b1 >= 0x80 {
                break;
            }
            (((b0 & 0x7f) as u64) << 7) | b1 as u64
        } else {
            let b1 = page[off.wrapping_add(2) as usize];
            let b2 = page[off.wrapping_add(3) as usize];
            if b0 < 0x80 || b1 < 0x80 || b2 >= 0x80 {
                break;
            }
            (((b0 & 0x7f) as u64) << 14) | (((b1 & 0x7f) as u64) << 7) | b2 as u64
        };
        let id = raw_id as i64;
        if id <= last {
            break;
        }
        let body = off.wrapping_add(prefix);
        if body > u.wrapping_sub(8) {
            break;
        }
        let word = load_u64_le(page, body);
        let n = word & 255;
        if n < min_n || n > 6 {
            break;
        }
        let shape = (word & u64::MAX.wrapping_shr(64u64.wrapping_sub(n << 3) as u32))
            | (size.wrapping_sub(1) << 48);
        let hs = short_shape_slot(shape);
        if r.short_keys[hs as usize] != shape {
            break;
        }
        let packed = r.short_offs[hs as usize] as u64;
        let o0 = packed & 0xff;
        let o1 = packed >> 8;
        let mut bump0 = false;
        let mut at0 = 0u64;
        let mut next0 = 0u16;
        let mut bump1 = false;
        let mut at1 = 0u64;
        let mut next1 = 0u16;
        // short_shape(page, body, size) reads the same first eight bytes;
        // reuse word for the serial bytes t0 and t1.
        if active0 {
            let t0 = (word.wrapping_shr(sh0 as u32) & 0xff) as u8;
            if t0 != 0 {
                if t0 == 7 || t0 > 9 || c0.len() as u64 != CLASS_BUCKETS {
                    break;
                }
                if t0 < 8 && body.wrapping_add(o0) > u.wrapping_sub(8) {
                    break;
                }
                let v0 = page_int(page, body.wrapping_add(o0), t0);
                at0 = v0 as u64 & CLASS_BUCKETS.wrapping_sub(1);
                let old0 = c0[at0 as usize];
                if old0 == u16::MAX {
                    break;
                }
                bump0 = true;
                next0 = old0.wrapping_add(1);
            }
        }
        if active1 {
            let t1 = (word.wrapping_shr(sh1 as u32) & 0xff) as u8;
            if t1 != 0 {
                if t1 == 7 || t1 > 9 || c1.len() as u64 != CLASS_BUCKETS {
                    break;
                }
                if t1 < 8 && body.wrapping_add(o1) > u.wrapping_sub(8) {
                    break;
                }
                let v1 = page_int(page, body.wrapping_add(o1), t1);
                at1 = v1 as u64 & CLASS_BUCKETS.wrapping_sub(1);
                let old1 = c1[at1 as usize];
                if old1 == u16::MAX {
                    break;
                }
                bump1 = true;
                next1 = old1.wrapping_add(1);
            }
        }
        if bump0 {
            c0[at0 as usize] = next0;
        }
        if bump1 {
            c1[at1 as usize] = next1;
        }
        end = off;
        rem = rem.wrapping_sub(stride);
        last = id;
        idx = idx.wrapping_add(1);
        ptr = ptr.wrapping_add(2);
    }
    PackedRun {
        idx,
        end,
        rem,
        last,
    }
}

/// Continue a checked, tightly packed table leaf across cached short-row
/// shapes on strictly contiguous packed cells, with up to SHORT_CACHE_PLANS (2)
/// tracked integer plans. Stop untouched before any uncached, non-contiguous,
/// non-integer, near-end-of-page, unallocated, or saturating cell so layout_local/layout_next
/// and small_row own it.
pub fn packed_rows(
    page: &[u8],
    leaf: LocalLeaf,
    pass: &mut LayoutPass,
    r: &mut RecordProof,
    sink: &mut AdmitSink,
) {
    let end = pass.top;
    let nplans = sink.plans.len() as u64;
    if end == 0 || r.short == 0 || nplans > SHORT_CACHE_PLANS {
        return;
    }
    let u = page.len() as u64;
    let content = pass.node.content as u64;
    let first = pass.node.first as u64;
    let total_count = pass.node.count as u64;
    let start = pass.next;
    let rem = pass.remaining;
    let last0 = leaf.rowid;
    let run: PackedRun;
    if nplans == 0 {
        let mut empty0: [u16; 0] = [];
        let mut empty1: [u16; 0] = [];
        run = packed_rows_multi(
            page,
            content,
            u,
            first,
            total_count,
            start,
            end,
            rem,
            last0,
            false,
            0,
            &mut empty0,
            false,
            0,
            &mut empty1,
            r,
        );
    } else if nplans == 1 {
        let mut empty: [u16; 0] = [];
        let active0 = sink.plans[0].active;
        let slot0 = sink.plans[0].slot;
        run = packed_rows_multi(
            page,
            content,
            u,
            first,
            total_count,
            start,
            end,
            rem,
            last0,
            active0,
            slot0,
            &mut sink.plans[0].counts,
            false,
            0,
            &mut empty,
            r,
        );
    } else {
        let active0 = sink.plans[0].active;
        let slot0 = sink.plans[0].slot;
        let active1 = sink.plans[1].active;
        let slot1 = sink.plans[1].slot;
        let mut keep0 = std::mem::take(&mut sink.plans[0].counts);
        let mut keep1 = std::mem::take(&mut sink.plans[1].counts);
        run = packed_rows_multi(
            page,
            content,
            u,
            first,
            total_count,
            start,
            end,
            rem,
            last0,
            active0,
            slot0,
            &mut keep0,
            active1,
            slot1,
            &mut keep1,
            r,
        );
        let _ = std::mem::replace(&mut sink.plans[0].counts, keep0);
        let _ = std::mem::replace(&mut sink.plans[1].counts, keep1);
    }
    // Leave r.short and plans[i].body_offset matching each other for small_row.
    if run.idx != pass.next {
        r.last_row = Some(run.last);
        pass.top = run.end;
        pass.next = run.idx;
        pass.remaining = run.rem;
    }
}

/// Walk table and index trees on the same bounded in-order path. A leaf
/// normally completes entirely in the proof window. Only an overflow fetch
/// needs a detached suffix of the leaf's cell area.
pub fn proof_walk(
    p: &mut Pager,
    a: &mut Admission,
    spec: &TreeSpec,
    sink: &mut AdmitSink,
) -> Result<(), Error> {
    let _ = proof_walk_in(p, a, spec, sink, false)?;
    Ok(())
}

pub fn proof_walk_live(
    p: &mut Pager,
    a: &mut Admission,
    spec: &TreeSpec,
) -> Result<Option<u64>, Error> {
    let mut sink = admit_sink();
    for i in 0..spec.slots.len() as u64 {
        if matches!(spec.slots[i as usize], Field::NullAlias) {
            sink.alias = Some(i);
        }
    }
    Ok(
        match 'try_1: {
            Ok(Some(match proof_walk_in(p, a, spec, &mut sink, true) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(Error::Corrupt) => None,
            Err(e) => return Err(e),
        },
    )
}

pub fn proof_walk_in(
    p: &mut Pager,
    a: &mut Admission,
    spec: &TreeSpec,
    sink: &mut AdmitSink,
    live: bool,
) -> Result<u64, Error> {
    let g = p.pool.geometry;
    let mut path: Vec<ProofBranch> = Vec::new();
    let mut layout = LayoutScratch {
        occupied: Vec::new(),
        starts: Vec::new(),
        ends: Vec::new(),
    };
    let mut cells: Vec<NodeRecord> = Vec::new();
    let mut spare = Bytes::new();
    let mut r = record_proof();
    let mut leaf = LocalLeaf {
        rowid: 0,
        body: 0,
        total: 0,
    };
    let mut leaf_depth: Option<u64> = None;
    let mut entries: u64 = 0;
    let mut id = spec.root;
    let mut edge = OwnerEdge::Root(spec.id);
    loop {
        if path.len() as u64 >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        prove_edge(p, a, id, edge)?;
        let hit = proof_fetch(p, id, live)?;
        let page = &proof_bytes(p, hit)?[..g.usable as usize];
        let mut pass = begin_layout(page, id, g, spec, &mut layout)?;
        let h = pass.node;
        let base = h.content as u64;
        cells.clear();
        if h.right.is_none() {
            if leaf_depth.is_none() {
                leaf_depth = Some(path.len() as u64);
            } else if leaf_depth != Some(path.len() as u64) {
                return Err(Error::Corrupt);
            }
        }
        loop {
            // Records go straight from the window until the first overflow
            // cell; after it, cells must wait for the page borrow to end.
            if cells.is_empty() && layout_local(page, &mut layout, &mut pass, &mut leaf)? {
                let rowid = if matches!(h.kind, NodeKind::TableLeaf) {
                    Some(leaf.rowid)
                } else {
                    None
                };
                if !proof_small(rowid, page, leaf.body, leaf.total, &mut r, sink)? {
                    let body = &page[leaf.body as usize..(leaf.body + leaf.total) as usize];
                    proof_record(spec, rowid, body, leaf.total, &mut r, sink)?;
                } else if matches!(h.kind, NodeKind::TableLeaf)
                    && matches!(sink.small, SmallShape::Row(..))
                {
                    packed_rows(page, leaf, &mut pass, &mut r, sink);
                }
                continue;
            }
            let Some((c, payload)) = layout_next(page, id, g, &mut layout, &mut pass)? else {
                break;
            };
            if c.left.is_none() && cells.is_empty() {
                let Some(data) = payload else {
                    return Err(Error::Corrupt);
                };
                if data.first.is_none() {
                    let at = data.off as u64;
                    proof_record(
                        spec,
                        c.rowid,
                        &page[at as usize..(at + data.total) as usize],
                        data.total,
                        &mut r,
                        sink,
                    )?;
                    continue;
                }
            }
            // Once we hit overflow we must visit the remaining cells in
            // order, after the page borrow ends. Save only that suffix.
            cells.push(NodeRecord {
                left: c.left,
                rowid: c.rowid,
                payload,
            });
        }
        if !matches!(h.kind, NodeKind::TableBranch) {
            entries += h.count as u64;
        }
        if let Some(right) = h.right {
            let mut local = Bytes::new();
            if matches!(h.kind, NodeKind::IndexBranch) {
                local.push_bytes(&page[base as usize..g.usable as usize]);
            }
            let child = if cells.is_empty() {
                right
            } else {
                let Some(left) = cells[0].left else {
                    return Err(Error::Corrupt);
                };
                left
            };
            path.push(ProofBranch {
                page: id,
                cells,
                local,
                base,
                right,
                next: 0,
            });
            cells = Vec::new();
            edge = OwnerEdge::Child(spec.id, id);
            id = child;
            continue;
        }
        if !cells.is_empty() {
            spare.clear();
            spare.push_bytes(&page[base as usize..g.usable as usize]);
            for &c in cells.iter() {
                let Some(data) = c.payload else {
                    return Err(Error::Corrupt);
                };
                let at = data.off as u64 - base;
                proof_detached(
                    p,
                    a,
                    spec,
                    sink,
                    &mut r,
                    c,
                    &spare[at as usize..(at + data.local as u64) as usize],
                    live,
                )?;
            }
        }
        // Ascend past exhausted rightmost children. Consume exactly the
        // divider whose left subtree just finished, then visit its right.
        loop {
            if path.is_empty() {
                return Ok(entries);
            }
            let top = path.len() as u64 - 1;
            let j = path[top as usize].next;
            if j == path[top as usize].cells.len() as u64 {
                path.truncate(top as usize);
                continue;
            }
            let c = path[top as usize].cells[j as usize];
            if let Some(fence) = c.rowid {
                let Some(last) = r.last_row else {
                    return Err(Error::Corrupt);
                };
                if last > fence {
                    return Err(Error::Corrupt);
                }
                r.last_row = Some(fence);
            } else {
                let Some(data) = c.payload else {
                    return Err(Error::Corrupt);
                };
                let at = data.off as u64 - path[top as usize].base;
                let local =
                    &path[top as usize].local[at as usize..(at + data.local as u64) as usize];
                proof_detached(p, a, spec, sink, &mut r, c, local, live)?;
            }
            path[top as usize].next = j + 1;
            id = if j + 1 == path[top as usize].cells.len() as u64 {
                path[top as usize].right
            } else {
                let Some(left) = path[top as usize].cells[(j + 1) as usize].left else {
                    return Err(Error::Corrupt);
                };
                left
            };
            edge = OwnerEdge::Child(spec.id, path[top as usize].page);
            break;
        }
    }
}

pub const CLASS_BUCKETS: u64 = 16_384;

pub const CLASS_LIMIT: u64 = 2;

#[derive(Clone, Copy, Debug)]
pub enum MissingValue {
    Null,
    Integer(i64),
    Bytes(u64),
    Unknown,
}

#[derive(Debug)]
pub struct AdmitPlan {
    pub column: ColumnId,
    pub slot: u64,
    pub missing: MissingValue,
    pub body_offset: u64,
    pub active: bool,
    pub counts: Vec<u16>,
    pub value: Sample,
}

#[derive(Debug)]
pub struct AdmitSink {
    pub catalog: Vec<Vec<OwnedVal>>,
    pub catalog_bytes: u64,
    pub rowids: Vec<i64>,
    pub alias: Option<u64>,
    pub defaults: Vec<MissingValue>,
    pub plans: Vec<AdmitPlan>,
    /// Slots that may never read as NULL, each with its streamed REAL sample.
    pub required: Vec<u64>,
    pub reals: Vec<Sample>,
    /// One class per physical slot of a STRICT table, otherwise empty.
    pub strict: Vec<StrictClass>,
    pub small: SmallShape,
}

/// What proof_small may decide for this tree, as slot bit masks.
#[derive(Clone, Copy, Debug)]
pub enum SmallShape {
    None,
    /// Rowid rows: the slots that may not read NULL, and the alias slot.
    Row(u64, u64),
    /// Secondary entries: term count, descending terms, UNIQUE prefix or 0.
    Key(u64, u64, u64),
}

pub fn admit_sink() -> AdmitSink {
    AdmitSink {
        catalog: Vec::new(),
        catalog_bytes: 0,
        alias: None,
        defaults: Vec::new(),
        plans: Vec::new(),
        required: Vec::new(),
        reals: Vec::new(),
        strict: Vec::new(),
        small: SmallShape::None,
        rowids: Vec::new(),
    }
}

pub fn require_slot(sink: &mut AdmitSink, slot: u64) {
    sink.required.push(slot);
    sink.reals.push(empty_sample());
}

/// The class of an ALTER default under STRICT. Affinity conversion of a
/// mismatched default is refused rather than approximated.
pub fn strict_default(c: StrictClass, d: MissingValue, dflt: &Dflt) -> MissingValue {
    let ty: u64 = match dflt {
        Dflt::None | Dflt::Null => 0,
        Dflt::Int(_) => 1,
        Dflt::Real(_) => 7,
        Dflt::Text(_) => 13,
        Dflt::Blob(_) => 12,
        Dflt::CurrentDate | Dflt::CurrentTime | Dflt::CurrentTimestamp => 13,
        Dflt::Expr(_) | Dflt::Unsupported => return MissingValue::Unknown,
    };
    if strict_admits(c, ty) {
        d
    } else {
        MissingValue::Unknown
    }
}

pub fn missing_value(d: &Dflt) -> MissingValue {
    match d {
        Dflt::None | Dflt::Null => MissingValue::Null,
        Dflt::Int(i) => MissingValue::Integer(*i),
        Dflt::Real(_) => MissingValue::Bytes(8),
        Dflt::Text(s) => MissingValue::Bytes(s.len() as u64),
        Dflt::Blob(s) => MissingValue::Bytes(s.len() as u64 / 2),
        Dflt::CurrentDate => MissingValue::Bytes(10),
        Dflt::CurrentTime => MissingValue::Bytes(8),
        Dflt::CurrentTimestamp => MissingValue::Bytes(19),
        Dflt::Expr(_) | Dflt::Unsupported => MissingValue::Unknown,
    }
}

#[inline]
pub fn tracks_class_column(c: &ColSpec, slot: u64) -> bool {
    matches!(c.affinity, Affinity::Integer) && c.slot == slot as i64
}

/// Collect the up to `CLASS_LIMIT` tracked integer columns of `spec` without
/// allocating `AdmitSink` vectors or 32 KiB histogram buffers. Scans every slot so
/// a trailing `.Rowid` fails `Corrupt`, matching `primary_sink`.
pub fn primary_class_columns(
    spec: &TreeSpec,
    t: &Table,
    out: &mut Vec<ColumnId>,
) -> Result<(), Error> {
    out.clear();
    for i in 0..spec.slots.len() as u64 {
        match spec.slots[i as usize] {
            Field::Column(col) => {
                if (out.len() as u64) < CLASS_LIMIT
                    && tracks_class_column(&t.cols[col.raw as usize], i)
                {
                    out.push(col);
                }
            }
            Field::NullAlias => {}
            Field::Rowid => return Err(Error::Corrupt),
        }
    }
    Ok(())
}

/// Compile all decisions that depend on the table once, not per row.
/// An INTEGER PRIMARY KEY alias is a NULL storage slot, never an empty
/// integer histogram. Its real key is available by ordinary rowid seek.
pub fn primary_sink(spec: &TreeSpec, t: &Table, rules: &Rules) -> Result<AdmitSink, Error> {
    let mut sink = admit_sink();
    let strict = !rules.strict.is_empty();
    for i in 0..spec.slots.len() as u64 {
        match spec.slots[i as usize] {
            Field::Column(col) => {
                let c = &t.cols[col.raw as usize];
                let missing = missing_value(&c.dflt);
                if strict {
                    let class = rules.strict[col.raw as usize];
                    sink.strict.push(class);
                    sink.defaults.push(strict_default(class, missing, &c.dflt));
                } else {
                    sink.defaults.push(missing);
                }
                if rules.required[col.raw as usize] {
                    require_slot(&mut sink, i);
                }
                if (sink.plans.len() as u64) < CLASS_LIMIT && tracks_class_column(c, i) {
                    sink.plans.push(AdmitPlan {
                        column: col,
                        slot: i,
                        missing,
                        active: true,
                        counts: Vec::new(),
                        value: empty_sample(),
                        body_offset: 0,
                    });
                }
            }
            Field::NullAlias => {
                sink.defaults.push(MissingValue::Null);
                sink.alias = Some(i);
                if strict {
                    sink.strict.push(StrictClass::Any);
                }
            }
            Field::Rowid => return Err(Error::Corrupt),
        }
    }
    if matches!(spec.kind, TreeKind::Rowids(_)) && !strict && spec.slots.len() <= 16 {
        let mut required = 0u64;
        for &slot in sink.required.iter() {
            required |= 1 << slot;
        }
        let alias = if let Some(slot) = sink.alias {
            1u64 << slot
        } else {
            0
        };
        sink.small = SmallShape::Row(required, alias);
    }
    Ok(sink)
}

/// A WITHOUT ROWID locator is a primary key term and never NULL. Under
/// STRICT, an index term has its column's class; the rowid is proven an
/// integer by the ordering pass.
pub fn secondary_sink(spec: &TreeSpec, t: &Table, rules: &Rules) -> AdmitSink {
    let mut sink = admit_sink();
    let strict = !rules.strict.is_empty();
    for i in 0..spec.slots.len() as u64 {
        if let Field::Column(col) = spec.slots[i as usize] {
            if t.without_rowid && t.cols[col.raw as usize].pk {
                require_slot(&mut sink, i);
            }
            if strict {
                sink.strict.push(rules.strict[col.raw as usize]);
            }
        } else if strict {
            sink.strict.push(StrictClass::Any);
        }
    }
    let n = spec.order.len() as u64;
    if !strict && sink.required.is_empty() && n != 0 && n <= 8 && n == spec.slots.len() as u64 {
        let mut desc = 0u64;
        let mut ordered = true;
        for i in 0..n {
            if spec.order[i as usize].field as u64 != i {
                ordered = false;
            }
            if matches!(spec.order[i as usize].direction, Direction::Desc) {
                desc |= 1 << i;
            }
        }
        let unique = if let UniquePrefix::Terms(k) = spec.unique {
            k as u64
        } else {
            0
        };
        if ordered {
            sink.small = SmallShape::Key(n, desc, unique);
        }
    }
    sink
}

#[inline]
pub fn bump_class(plan: &mut AdmitPlan, value: i64) -> bool {
    if plan.counts.is_empty() {
        plan.counts = vec![0; CLASS_BUCKETS as usize];
    }
    let at = value as u64 & (CLASS_BUCKETS - 1);
    let old = plan.counts[at as usize];
    if old == u16::MAX {
        plan.active = false;
        return false;
    }
    plan.counts[at as usize] = old + 1;
    true
}

/// Eligibility is about serial types, before affinity, numeric comparison
/// or conversion of a NaN to NULL. A disqualified column stays that way.
#[inline]
pub fn admit_observe(
    s: &mut AdmitSink,
    payload: &[u8],
    rec: &Rec,
    streamed: bool,
) -> Result<(), Error> {
    for plan in s.plans.iter_mut() {
        if !plan.active {
            continue;
        }
        let slot = plan.slot;
        let x: i64;
        if slot < rec.types.len() as u64 {
            let ty = rec.types[slot as usize];
            if ty == 0 {
                continue;
            }
            if !serial_is_int(ty) {
                plan.active = false;
                continue;
            }
            let value = if streamed {
                if plan.value.received != serial_len(ty)? {
                    return Err(Error::Corrupt);
                }
                val_from_serial(&plan.value.bytes, ty, 0)?
            } else {
                val_from_serial(payload, ty, rec.offs[slot as usize])?
            };
            let Val::Int(v) = value else {
                return Err(Error::Corrupt);
            };
            x = v;
        } else {
            let missing = plan.missing;
            if matches!(missing, MissingValue::Null) {
                continue;
            }
            let MissingValue::Integer(v) = missing else {
                plan.active = false;
                continue;
            };
            x = v;
        }
        let _ = bump_class(plan, x);
    }
    Ok(())
}

pub fn finish_classes(table: TableId, sink: AdmitSink, out: &mut Vec<Classes>) {
    let plans = sink.plans;
    for item in plans {
        let state = if !item.active {
            ClassCounts::Unavailable
        } else if item.counts.is_empty() {
            ClassCounts::Zero
        } else {
            ClassCounts::Ready(item.counts)
        };
        out.push(Classes {
            table,
            column: item.column,
            state,
        });
    }
}

/// Read bucket `slot` from a ready histogram (`.Zero` reads as 0 without a buffer).
/// Returns `.None` for out-of-range slots, wrong-length `.Ready`, or non-ready states.
#[inline]
pub fn class_counts_bucket(state: &ClassCounts, slot: u64) -> Option<u16> {
    if slot >= CLASS_BUCKETS {
        return None;
    }
    match state {
        ClassCounts::Zero => Some(0),
        ClassCounts::Ready(counts) => {
            if counts.len() as u64 == CLASS_BUCKETS {
                Some(counts[slot as usize])
            } else {
                None
            }
        }
        ClassCounts::Collecting(_) | ClassCounts::Unavailable => None,
    }
}

#[inline]
pub fn state_ready_bound(state: &ClassCounts, x: i64) -> Option<u64> {
    let Some(n) = class_counts_bucket(state, x as u64 & (CLASS_BUCKETS - 1)) else {
        return None;
    };
    Some(n as u64)
}

pub fn ready_bound(classes: &[Classes], table: TableId, column: ColumnId, x: i64) -> Option<u64> {
    for c in classes.iter() {
        if c.table != table || c.column != column {
            continue;
        }
        return state_ready_bound(&c.state, x);
    }
    None
}

pub fn work_ready_bound(
    committed: &[Classes],
    classes: &[WorkClass],
    table: TableId,
    column: ColumnId,
    x: i64,
) -> Option<u64> {
    for c in classes.iter() {
        if c.table != table || c.column != column {
            continue;
        }
        return match &c.state {
            ClassEntry::Owned(st) => state_ready_bound(st, x),
            ClassEntry::Inherited(bi) => {
                if *bi < committed.len() as u64 {
                    state_ready_bound(&committed[*bi as usize].state, x)
                } else {
                    None
                }
            }
        };
    }
    None
}

#[inline]
pub fn class_delta_len(d: ClassDelta) -> u64 {
    let n = d.len as u64;
    if n > CLASS_DELTA_CAP {
        CLASS_DELTA_CAP
    } else {
        n
    }
}

#[inline]
pub fn class_delta_entry(ci: u64, slot: u64, dir: ClassDeltaDir) -> u32 {
    let base = ((ci as u32) << 16u32) | (slot as u32 & CLASS_DELTA_SLOT_MASK);
    match dir {
        ClassDeltaDir::Add => base,
        ClassDeltaDir::Sub => base | CLASS_DELTA_SUB,
    }
}

/// Signed net delta for `(ci, slot)` across `d.entries[0..d.len]`.
#[inline]
pub fn class_delta_net(d: ClassDelta, ci: u64, slot: u64) -> i64 {
    let add_key = class_delta_entry(ci, slot, ClassDeltaDir::Add);
    let sub_key = class_delta_entry(ci, slot, ClassDeltaDir::Sub);
    let n = class_delta_len(d);
    let mut net = 0i64;
    for k in 0u64..n {
        let e = d.entries[k as usize];
        if e == add_key {
            net += 1;
        } else if e == sub_key {
            net -= 1;
        }
    }
    net
}

/// Record one `+1` (`.Add`) or `-1` (`.Sub`) delta for `(idx, slot)` into `next`,
/// cancelling an opposite-sign pending entry when present. Returns `false` if `state` is
/// not `.Zero` or `.Ready` of length `CLASS_BUCKETS`, the bucket would saturate/underflow, `idx`
/// exceeds `u16`, or `next` is full with no matching opposite-sign entry.
#[inline]
pub fn class_delta_record(
    next: &mut ClassDelta,
    state: &ClassCounts,
    idx: u64,
    slot: u64,
    dir: ClassDeltaDir,
) -> bool {
    if idx >= 65536 || slot >= CLASS_BUCKETS {
        return false;
    }
    let n = next.len as u64;
    if n > CLASS_DELTA_CAP {
        return false;
    }
    let Some(base) = class_counts_bucket(state, slot) else {
        return false;
    };
    let cur = base as i64 + class_delta_net(*next, idx, slot);
    match dir {
        ClassDeltaDir::Add => {
            if cur >= 65535 {
                return false;
            }
        }
        ClassDeltaDir::Sub => {
            if cur <= 0 {
                return false;
            }
        }
    }
    let entry = class_delta_entry(idx, slot, dir);
    let opp = entry ^ CLASS_DELTA_SUB;
    for k in 0u64..n {
        if next.entries[k as usize] == opp {
            let last = n - 1;
            next.entries[k as usize] = next.entries[last as usize];
            next.entries[last as usize] = 0;
            next.len = last as u8;
            return true;
        }
    }
    if n >= CLASS_DELTA_CAP {
        return false;
    }
    next.entries[n as usize] = entry;
    next.len = (n + 1) as u8;
    true
}

/// Increment `slot` while `state` is `.Zero` or `.Ready` below `u16.MAX`, allocating
/// the bucket vector on the first bump from `.Zero` and retiring to `.Unavailable`
/// on saturation or unexpected shape.
#[inline]
pub fn class_counts_bump(state: &mut ClassCounts, slot: u64) {
    let held = std::mem::replace(state, ClassCounts::Unavailable);
    match held {
        ClassCounts::Zero => {
            if slot < CLASS_BUCKETS {
                let mut counts = vec![0u16; CLASS_BUCKETS as usize];
                counts[slot as usize] = 1;
                *state = ClassCounts::Ready(counts);
            }
        }
        ClassCounts::Ready(mut counts) => {
            if counts.len() as u64 == CLASS_BUCKETS
                && slot < CLASS_BUCKETS
                && counts[slot as usize] < 65535
            {
                counts[slot as usize] += 1;
                *state = ClassCounts::Ready(counts);
            }
        }
        ClassCounts::Collecting(_) | ClassCounts::Unavailable => {}
    }
}

/// Decrement `slot` while `state` is `.Ready` and non-zero, retiring to `.Unavailable` otherwise.
#[inline(always)]
pub fn class_counts_dec(state: &mut ClassCounts, slot: u64) {
    let held = std::mem::replace(state, ClassCounts::Unavailable);
    match held {
        ClassCounts::Ready(mut counts) => {
            if counts.len() as u64 == CLASS_BUCKETS
                && slot < CLASS_BUCKETS
                && counts[slot as usize] != 0
            {
                counts[slot as usize] = counts[slot as usize].wrapping_sub(1);
                *state = ClassCounts::Ready(counts);
            }
        }
        ClassCounts::Zero | ClassCounts::Collecting(_) | ClassCounts::Unavailable => {}
    }
}

#[inline]
pub fn class_delta_slot(entry: u32) -> u64 {
    (entry & CLASS_DELTA_SLOT_MASK) as u64
}

#[inline]
pub fn class_delta_dir(entry: u32) -> ClassDeltaDir {
    if (entry & CLASS_DELTA_SUB) != 0 {
        ClassDeltaDir::Sub
    } else {
        ClassDeltaDir::Add
    }
}

#[inline]
pub fn class_delta_touches(d: ClassDelta, ci: u64) -> bool {
    let n = class_delta_len(d);
    if ci >= 65536 || n == 0 {
        return false;
    }
    let ci32 = ci as u32;
    for k in 0..n {
        if (d.entries[k as usize] >> 16) == ci32 {
            return true;
        }
    }
    false
}

#[inline]
pub fn class_counts_kind(state: &ClassCounts) -> ClassSlotKind {
    match state {
        ClassCounts::Collecting(_) => ClassSlotKind::Collecting,
        ClassCounts::Zero | ClassCounts::Ready(_) => ClassSlotKind::Ready,
        ClassCounts::Unavailable => ClassSlotKind::Unavailable,
    }
}

#[inline]
pub fn class_entry_kind(committed: &[Classes], entry: &ClassEntry) -> ClassSlotKind {
    match entry {
        ClassEntry::Owned(st) => class_counts_kind(st),
        ClassEntry::Inherited(bi) => {
            if *bi < committed.len() as u64 {
                class_counts_kind(&committed[*bi as usize].state)
            } else {
                ClassSlotKind::Unavailable
            }
        }
    }
}

/// Return whether `facts` has any non-`.Unavailable` class on `table` accepted by `matches`.
#[inline(always)]
pub fn evidence_has_tracked(
    facts: &Evidence,
    table: TableId,
    mut matches: impl FnMut(u32) -> bool,
) -> bool {
    let count = match &facts.current {
        ClassWork::Unavailable => return false,
        ClassWork::Active(w) => w.len() as u64,
        ClassWork::Same | ClassWork::Delta(_) => facts.committed.len() as u64,
    };
    let committed = &facts.committed;
    for i in 0..count {
        let (ct, col, live) = match &facts.current {
            ClassWork::Active(w) => {
                let c = &w[i as usize];
                (
                    c.table,
                    c.column.raw,
                    !matches!(
                        class_entry_kind(committed, &c.state),
                        ClassSlotKind::Unavailable
                    ),
                )
            }
            ClassWork::Same | ClassWork::Delta(_) => {
                let c = &committed[i as usize];
                (
                    c.table,
                    c.column.raw,
                    !matches!(c.state, ClassCounts::Unavailable),
                )
            }
            ClassWork::Unavailable => return false,
        };
        if ct == table && live && matches(col) {
            return true;
        }
    }
    false
}

#[inline]
pub fn class_counts_can_apply(state: &ClassCounts, slot: u64, dir: ClassDeltaDir) -> bool {
    let Some(cur) = class_counts_bucket(state, slot) else {
        return false;
    };
    match dir {
        ClassDeltaDir::Add => cur < 65535,
        ClassDeltaDir::Sub => cur != 0,
    }
}

#[inline]
pub fn class_counts_apply_delta(state: &mut ClassCounts, entry: u32) {
    match class_delta_dir(entry) {
        ClassDeltaDir::Sub => class_counts_dec(state, class_delta_slot(entry)),
        ClassDeltaDir::Add => class_counts_bump(state, class_delta_slot(entry)),
    }
}

pub fn apply_class_delta_one(state: &mut ClassCounts, ci: u64, d: ClassDelta) {
    if ci >= 65536 || d.len == 0 {
        return;
    }
    let ci32 = ci as u32;
    let n = class_delta_len(d);
    for k in 0u64..n {
        let entry = d.entries[k as usize];
        if (entry >> 16u32) != ci32 {
            continue;
        }
        class_counts_apply_delta(state, entry);
    }
}

pub fn apply_class_deltas(committed: &mut Vec<Classes>, d: ClassDelta) {
    let n = class_delta_len(d);
    for k in 0u64..n {
        let entry = d.entries[k as usize];
        let ci = (entry >> 16u32) as u64;
        if ci >= committed.len() as u64 {
            continue;
        }
        class_counts_apply_delta(&mut committed[ci as usize].state, entry);
    }
}

pub fn class_bound(facts: &Evidence, table: TableId, column: ColumnId, x: i64) -> Option<u64> {
    match &facts.current {
        ClassWork::Same => ready_bound(&facts.committed, table, column, x),
        ClassWork::Delta(d) => {
            let slot = x as u64 & (CLASS_BUCKETS - 1);
            let mut ci = 0u64;
            for c in facts.committed.iter() {
                let idx = ci;
                ci += 1;
                if c.table != table || c.column != column {
                    continue;
                }
                let Some(base) = class_counts_bucket(&c.state, slot) else {
                    return None;
                };
                let net = if idx < 65536 {
                    class_delta_net(*d, idx, slot)
                } else {
                    0
                };
                let total = base as i64 + net;
                if total < 0 || total > 65535 {
                    return None;
                }
                return Some(total as u64);
            }
            None
        }
        ClassWork::Active(classes) => work_ready_bound(&facts.committed, classes, table, column, x),
        ClassWork::Unavailable => None,
    }
}

pub fn copy_class_state(state: &ClassCounts) -> ClassCounts {
    match state {
        ClassCounts::Collecting(counts) => ClassCounts::Collecting(counts.clone()),
        ClassCounts::Zero => ClassCounts::Zero,
        ClassCounts::Ready(counts) => ClassCounts::Ready(counts.clone()),
        ClassCounts::Unavailable => ClassCounts::Unavailable,
    }
}

/// Apply one signed delta to a working slot, cloning an inherited histogram only on
/// its first valid write. Retires directly to `.Owned(.Unavailable)` without cloning
/// when out of bounds, non-`.Ready`, or saturating/underflowing.
#[inline]
pub fn class_entry_apply(
    committed: &[Classes],
    entry: &mut ClassEntry,
    slot: u64,
    dir: ClassDeltaDir,
) {
    if let ClassEntry::Inherited(bi) = entry {
        if *bi < committed.len() as u64
            && class_counts_can_apply(&committed[*bi as usize].state, slot, dir)
        {
            *entry = ClassEntry::Owned(copy_class_state(&committed[*bi as usize].state));
        } else {
            *entry = ClassEntry::Owned(ClassCounts::Unavailable);
            return;
        }
    }
    let held = std::mem::replace(entry, ClassEntry::Owned(ClassCounts::Unavailable));
    match held {
        ClassEntry::Owned(mut state) => {
            match dir {
                ClassDeltaDir::Add => class_counts_bump(&mut state, slot),
                ClassDeltaDir::Sub => class_counts_dec(&mut state, slot),
            }
            *entry = ClassEntry::Owned(state);
        }
        ClassEntry::Inherited(_) => {}
    }
}

/// Build a copy-on-write working slice over `base`, cloning only slots touched by `d`.
pub fn materialize_class_deltas(base: &[Classes], d: ClassDelta) -> Vec<WorkClass> {
    let mut out = Vec::with_capacity(base.len());
    for i in 0..base.len() as u64 {
        out.push(WorkClass {
            table: base[i as usize].table,
            column: base[i as usize].column,
            state: ClassEntry::Inherited(i),
        });
    }
    for k in 0..class_delta_len(d) {
        let entry = d.entries[k as usize];
        let ci = (entry >> 16) as u64;
        if ci < out.len() as u64 {
            class_entry_apply(
                base,
                &mut out[ci as usize].state,
                class_delta_slot(entry),
                class_delta_dir(entry),
            );
        }
    }
    out
}

/// Adopt proved working class counts into `facts.committed`, moving untouched inherited
/// buffers directly without cloning, and reset `facts.current` to `.Same`.
pub fn commit_class_work(facts: &mut Evidence) {
    let held = std::mem::replace(&mut facts.current, ClassWork::Same);
    match held {
        ClassWork::Same => {}
        ClassWork::Unavailable => {
            facts.committed = Vec::new();
        }
        ClassWork::Delta(d) => apply_class_deltas(&mut facts.committed, d),
        ClassWork::Active(work) => {
            let mut old = std::mem::take(&mut facts.committed);
            let mut next = Vec::with_capacity(work.len());
            for item in work {
                let state = match item.state {
                    ClassEntry::Inherited(bi) => {
                        if bi < old.len() as u64 {
                            std::mem::replace(&mut old[bi as usize].state, ClassCounts::Unavailable)
                        } else {
                            ClassCounts::Unavailable
                        }
                    }
                    ClassEntry::Owned(st) => st,
                };
                next.push(Classes {
                    table: item.table,
                    column: item.column,
                    state,
                });
            }
            facts.committed = next;
        }
    }
}

pub fn same_dflt(a: &Dflt, b: &Dflt) -> bool {
    if matches!(a, Dflt::None) {
        return matches!(b, Dflt::None);
    }
    if matches!(a, Dflt::Null) {
        return matches!(b, Dflt::Null);
    }
    if matches!(a, Dflt::CurrentDate) {
        return matches!(b, Dflt::CurrentDate);
    }
    if matches!(a, Dflt::CurrentTime) {
        return matches!(b, Dflt::CurrentTime);
    }
    if matches!(a, Dflt::CurrentTimestamp) {
        return matches!(b, Dflt::CurrentTimestamp);
    }
    if matches!(a, Dflt::Unsupported) {
        return matches!(b, Dflt::Unsupported);
    }
    if let Dflt::Int(x) = a {
        return matches!(b, Dflt::Int(y) if *x == *y);
    }
    if let Dflt::Real(x) = a {
        return matches!(b, Dflt::Real(y) if *x == *y);
    }
    if let Dflt::Text(x) = a {
        return matches!(b, Dflt::Text(y) if x == y);
    }
    if let Dflt::Blob(x) = a {
        return matches!(b, Dflt::Blob(y) if x == y);
    }
    if let Dflt::Expr(x) = a {
        return matches!(b, Dflt::Expr(y) if x == y);
    }
    false
}

pub fn same_strict(a: StrictClass, b: StrictClass) -> bool {
    if matches!(a, StrictClass::Int) {
        return matches!(b, StrictClass::Int);
    }
    if matches!(a, StrictClass::Real) {
        return matches!(b, StrictClass::Real);
    }
    if matches!(a, StrictClass::Text) {
        return matches!(b, StrictClass::Text);
    }
    if matches!(a, StrictClass::Blob) {
        return matches!(b, StrictClass::Blob);
    }
    matches!(b, StrictClass::Any)
}

pub fn same_col(a: &ColSpec, b: &ColSpec) -> bool {
    if !name_eq(&a.name, &b.name)
        || a.slot != b.slot
        || !(a.affinity == b.affinity)
        || !same_dflt(&a.dflt, &b.dflt)
        || a.generated != b.generated
        || a.generated_virtual != b.generated_virtual
        || a.generated_expr != b.generated_expr
        || a.pk != b.pk
        || a.integer_pk != b.integer_pk
        || a.not_null != b.not_null
    {
        return false;
    }
    true
}

pub fn same_table(before: &Catalog, old: TableId, after: &Catalog, next: TableId) -> bool {
    let a = &before.schema.tables[old.raw as usize];
    let b = &after.schema.tables[next.raw as usize];
    if !name_eq(&a.name, &b.name)
        || a.root != b.root
        || a.without_rowid != b.without_rowid
        || !(a.rowid_alias == b.rowid_alias)
        || a.cols.len() != b.cols.len()
        || a.generated.len() != b.generated.len()
    {
        return false;
    }
    let ar = &before.tables[old.raw as usize];
    let br = &after.tables[next.raw as usize];
    if ar.strict.len() != br.strict.len() {
        return false;
    }
    for i in 0..a.cols.len() as u64 {
        if !same_col(&a.cols[i as usize], &b.cols[i as usize]) {
            return false;
        }
        if !ar.strict.is_empty() && !same_strict(ar.strict[i as usize], br.strict[i as usize]) {
            return false;
        }
    }
    true
}

/// Reader catalogs leave `Rules.required` and `Rules.strict` empty; class
/// collection needs a writer catalog whose rule vectors cover every column.
pub fn check_writer_rules(cat: &Catalog, ti: u64) -> Result<(), Error> {
    if cat.tables.len() != cat.schema.tables.len() || ti >= cat.schema.tables.len() as u64 {
        return Err(Error::Usage);
    }
    let cols = cat.schema.tables[ti as usize].cols.len() as u64;
    let rules = &cat.tables[ti as usize];
    if rules.primary.raw as u64 >= cat.trees.len() as u64
        || rules.required.len() as u64 != cols
        || (!rules.strict.is_empty() && rules.strict.len() as u64 != cols)
    {
        return Err(Error::Usage);
    }
    for &slot in cat.trees[rules.primary.raw as usize].slots.iter() {
        if let Field::Column(col) = slot
            && col.raw as u64 >= cols
        {
            return Err(Error::Usage);
        }
    }
    Ok(())
}

pub fn check_writer_catalog(cat: &Catalog) -> Result<(), Error> {
    if cat.tables.len() != cat.schema.tables.len() {
        return Err(Error::Usage);
    }
    for ti in 0..cat.schema.tables.len() as u64 {
        check_writer_rules(cat, ti)?;
    }
    Ok(())
}

/// Rebuild a table's class histograms from the live rows. New tables are
/// empty; a populated tree is scanned from Current.
pub fn record_classes(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    out: &mut Vec<Classes>,
) -> Result<(), Error> {
    check_writer_rules(cat, table.raw as u64)?;
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let spec = &cat.trees[rules.primary.raw as usize];
    let mut sink = primary_sink(spec, t, rules)?;
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    let mut r = record_proof();
    let mut buf = Bytes::new();
    let mut d = decode_new();
    let mut at = first(p, spec, &mut c)?;
    while let Some(pos) = at {
        let id = if matches!(spec.kind, TreeKind::Rowids(_)) {
            Some(place_rowid(p, spec, &c, pos)?)
        } else {
            None
        };
        let data = payload_at(p, spec, &c, pos)?;
        let total = data.total;
        load_payload(p, VisibilityAt::Current, data, &mut buf)?;
        proof_record(spec, id, &buf, total, &mut r, &mut sink)?;
        at = advance(p, spec, &mut c, &mut d)?;
    }
    finish_classes(table, sink, out);
    Ok(())
}

#[inline]
pub fn preserve_base_key(
    committed: &[Classes],
    active: &[WorkClass],
    source: PreserveSource,
    i: u64,
) -> u64 {
    match source {
        PreserveSource::Active => {
            admit_class_key(active[i as usize].table, active[i as usize].column)
        }
        PreserveSource::Committed(_) => {
            admit_class_key(committed[i as usize].table, committed[i as usize].column)
        }
    }
}

/// Carry class histograms through a pure metadata edit (CREATE TABLE/INDEX),
/// keying lookup maps with `hash_key`. Unchanged tables stay `.Inherited` (or move
/// their `.Owned` state from an active transaction); only delta-touched or new/changed
/// tables allocate. Consumes `facts.current` after catalog validation, leaving it
/// `.Unavailable` if a later scan fails while leaving `facts.committed` untouched.
pub fn preserve_classes_with_key(
    p: &mut Pager,
    before: &Catalog,
    after: &Catalog,
    facts: &mut Evidence,
    hash_key: SipKey,
) -> Result<ClassWork, Error> {
    check_writer_catalog(before)?;
    check_writer_catalog(after)?;
    if matches!(facts.current, ClassWork::Unavailable) {
        return Ok(ClassWork::Unavailable);
    }
    let held = std::mem::replace(&mut facts.current, ClassWork::Unavailable);
    let (source, mut active) = match held {
        ClassWork::Same => (
            PreserveSource::Committed(ClassDelta {
                entries: [0; 4],
                len: 0,
            }),
            Vec::new(),
        ),
        ClassWork::Delta(d) => (PreserveSource::Committed(d), Vec::new()),
        ClassWork::Active(w) => (PreserveSource::Active, w),
        ClassWork::Unavailable => return Ok(ClassWork::Unavailable),
    };
    let committed = &facts.committed;
    let base_len = match source {
        PreserveSource::Active => active.len() as u64,
        PreserveSource::Committed(_) => committed.len() as u64,
    };
    let before_idx = admit_build_table_index(&before.schema.tables, hash_key);
    let base_idx = admit_build_class_index(base_len, hash_key, |i| {
        preserve_base_key(committed, &active, source, i)
    });
    let mut used = vec![false; base_len as usize];
    let mut req_cols = Vec::with_capacity(CLASS_LIMIT as usize);
    let mut matched = Vec::with_capacity(CLASS_LIMIT as usize);
    let mut out = Vec::with_capacity((base_len + CLASS_LIMIT) as usize);
    for ti in 0..after.schema.tables.len() as u64 {
        let table = TableId { raw: ti as u32 };
        let t = &after.schema.tables[ti as usize];
        if let Some(oi) = admit_find_table(&before.schema, &before_idx, &t.name) {
            let old = TableId { raw: oi as u32 };
            if same_table(before, old, after, table) {
                let rules = &after.tables[table.raw as usize];
                primary_class_columns(&after.trees[rules.primary.raw as usize], t, &mut req_cols)?;
                matched.clear();
                for &col in req_cols.iter() {
                    let want = admit_class_key(old, col);
                    let hit = admit_find_class(base_len, &base_idx, want, |i| {
                        preserve_base_key(committed, &active, source, i)
                    });
                    let Some(ci) = hit else {
                        matched.clear();
                        break;
                    };
                    let seen = 'find_2: {
                        for &prev in matched.iter() {
                            if prev == ci {
                                break 'find_2 true;
                            }
                        }
                        false
                    };
                    if used[ci as usize] || seen {
                        matched.clear();
                        break;
                    }
                    matched.push(ci);
                }
                if matched.len() == req_cols.len() {
                    for &ci in matched.iter() {
                        used[ci as usize] = true;
                        let (column, state) = match source {
                            PreserveSource::Active => {
                                let st = std::mem::replace(
                                    &mut active[ci as usize].state,
                                    ClassEntry::Owned(ClassCounts::Unavailable),
                                );
                                (active[ci as usize].column, st)
                            }
                            PreserveSource::Committed(delta) => {
                                let st = if class_delta_touches(delta, ci) {
                                    let mut copied =
                                        copy_class_state(&committed[ci as usize].state);
                                    apply_class_delta_one(&mut copied, ci, delta);
                                    ClassEntry::Owned(copied)
                                } else {
                                    ClassEntry::Inherited(ci)
                                };
                                (committed[ci as usize].column, st)
                            }
                        };
                        out.push(WorkClass {
                            table,
                            column,
                            state,
                        });
                    }
                    continue;
                }
            }
        }
        let mut fresh: Vec<Classes> = Vec::new();
        record_classes(p, after, table, &mut fresh)?;
        for item in fresh {
            out.push(WorkClass {
                table: item.table,
                column: item.column,
                state: ClassEntry::Owned(item.state),
            });
        }
    }
    Ok(ClassWork::Active(out))
}

/// Carry class histograms through a pure metadata edit (CREATE TABLE/INDEX).
/// Delegates to `preserve_classes_with_key` with the all-zero `SipKey`.
pub fn preserve_classes(
    p: &mut Pager,
    before: &Catalog,
    after: &Catalog,
    facts: &mut Evidence,
) -> Result<ClassWork, Error> {
    preserve_classes_with_key(p, before, after, facts, default_hash_key())
}

pub fn schema_tree() -> TreeSpec {
    TreeSpec {
        id: TreeId { raw: 0 },
        root: PageId { raw: 1 },
        kind: TreeKind::Schema,
        slots: Vec::new(),
        order: Vec::new(),
        unique: UniquePrefix::None,
        partial: None,
    }
}

pub fn sort_term(key: IndexKey, i: u64) -> SortTerm {
    SortTerm {
        field: i as u32,
        coll: key.coll,
        direction: if key.desc {
            Direction::Desc
        } else {
            Direction::Asc
        },
    }
}

pub fn primary_spec(
    t: &Table,
    primary: &[IndexKey],
    tid: TableId,
    id: TreeId,
    root: PageId,
) -> Result<TreeSpec, Error> {
    let mut slots: Vec<Field> = Vec::new();
    let mut order: Vec<SortTerm> = Vec::new();
    if t.without_rowid {
        if primary.is_empty() {
            return Err(Error::Corrupt);
        }
        for &k in primary.iter() {
            order.push(sort_term(k, slots.len() as u64));
            slots.push(Field::Column(ColumnId { raw: k.column }));
        }
    }
    for i in 0..t.cols.len() as u64 {
        let c = &t.cols[i as usize];
        if c.slot < 0 || (t.without_rowid && c.pk) {
            continue;
        }
        if c.slot as u64 != slots.len() as u64 {
            return Err(Error::Corrupt);
        }
        if t.rowid_alias == Some(i as u32) {
            slots.push(Field::NullAlias);
        } else {
            slots.push(Field::Column(ColumnId { raw: i as u32 }));
        }
    }
    if slots.is_empty() {
        return Err(Error::Corrupt);
    }
    let kind = if t.without_rowid {
        TreeKind::Clustered(tid)
    } else {
        TreeKind::Rowids(tid)
    };
    Ok(TreeSpec {
        id,
        root,
        kind,
        slots,
        order,
        unique: UniquePrefix::None,
        partial: None,
    })
}

/// `keys` is the physical layout, including any missing clustered PK terms.
/// Only the declared prefix decides UNIQUE. The signed rowid locator of a
/// rowid secondary is always ascending.
pub fn secondary_spec(
    t: &Table,
    keys: &[IndexKey],
    unique: UniquePrefix,
    iid: IndexId,
    id: TreeId,
    root: PageId,
    partial: &Option<Query>,
) -> TreeSpec {
    let mut slots: Vec<Field> = Vec::new();
    let mut order: Vec<SortTerm> = Vec::new();
    for &k in keys.iter() {
        order.push(sort_term(k, slots.len() as u64));
        slots.push(Field::Column(ColumnId { raw: k.column }));
    }
    if !t.without_rowid && !keys.is_empty() {
        order.push(SortTerm {
            field: slots.len() as u64 as u32,
            coll: Collation::Binary,
            direction: Direction::Asc,
        });
        slots.push(Field::Rowid);
    }
    TreeSpec {
        id,
        root,
        kind: TreeKind::Secondary(iid),
        slots,
        order,
        unique,
        partial: partial.clone(),
    }
}

pub fn admit_owner(defs: &[WriteDef], name: &str) -> Option<u64> {
    for i in 0..defs.len() as u64 {
        if name_eq(&defs[i as usize].table.name, name) {
            return Some(i);
        }
    }
    None
}

pub fn catalog_error(e: Error) -> Error {
    if matches!(e, Error::Sql(_)) {
        return Error::Corrupt;
    }
    e
}

/// True when a `sqlite_stat*` `tbl` or `idx` column can be matched by a raw
/// `BINARY` record scan in `stat_delete`.
pub fn is_plain_stat_column(c: &ColSpec) -> bool {
    !c.generated
        && !c.generated_virtual
        && !c.integer_pk
        && c.slot >= 0
        && matches!(c.coll, Collation::Binary)
        && matches!(c.affinity, Affinity::None | Affinity::Blob | Affinity::Text)
        && matches!(c.dflt, Dflt::None)
}

/// Reject non-plain `sqlite_stat1..4` definitions that `stat_delete` cannot
/// maintain via raw rowid-tree removal.
pub fn admit_stat_table(def: &WriteDef) -> Result<(), Error> {
    if def.table.without_rowid
        || def.table.rowid_alias.is_some()
        || def.has_references
        || !def.primary.is_empty()
        || !def.autos.is_empty()
    {
        return Err(Error::Unsupported);
    }
    for &col_name in ["tbl", "idx"].iter() {
        let Some(ci) = def.table.col_index(col_name) else {
            return Err(Error::Unsupported);
        };
        if !is_plain_stat_column(&def.table.cols[ci as usize]) {
            return Err(Error::Unsupported);
        }
    }
    Ok(())
}

/// Decode tables first, keying internal name maps with `hash_key`. An implicit
/// index must consume exactly one DDL reservation with the right owner.
/// Repetition is detected before removal.
pub fn bind_catalog_with_key(
    rows: &[Vec<OwnedVal>],
    format: u32,
    defs: &mut Vec<WriteDef>,
    fts: &mut Vec<FtsTable>,
    hash_key: SipKey,
) -> Result<Vec<DbIndex>, Error> {
    if !rows.is_empty() && format != 4 {
        return Err(Error::Unsupported);
    }
    let use_idx = rows.len() as u64 >= ADMIT_INDEX_MIN;
    let mut def_idx = SecureMap::with_key(hash_key);
    let mut fts_set = SecureMap::with_key(hash_key);
    let mut idx_set = SecureMap::with_key(hash_key);
    if use_idx {
        for i in 0..defs.len() as u64 {
            let k = admit_fold_name(&defs[i as usize].table.name);
            if !def_idx.contains(&k) {
                def_idx.insert(k, i);
            }
        }
        for ft in fts.iter() {
            fts_set.insert(admit_fold_name(&ft.name), ());
        }
    }
    for row in rows.iter() {
        let kind = text_field(row, 0)?;
        // Rootless programs are validated by physical_catalog after all
        // their potential owners have acquired physical identities.
        if name_eq(&kind, "index") || name_eq(&kind, "view") || name_eq(&kind, "trigger") {
            continue;
        }
        if !name_eq(&kind, "table") {
            return Err(Error::Unsupported);
        }
        let name = text_field(row, 1)?;
        let sql = text_field(row, 4)?;
        if name.is_empty() || !name_eq(&name, &text_field(row, 2)?) || sql.is_empty() {
            return Err(Error::Corrupt);
        }
        let allow_internal = name_eq(&name, "sqlite_sequence") || is_stat_table(&name);
        if admit_prefix(&name, "sqlite_") && !allow_internal {
            return Err(Error::Unsupported);
        }
        if starts_create_virtual(sql.as_bytes()) {
            if allow_internal {
                return Err(Error::Corrupt);
            }
            let mut ft = fts_parse_ddl(&sql).map_err(|e| catalog_error(e))?;
            if !name_eq(&name, &ft.name)
                || !matches!(row[3], OwnedVal::Int(0))
                || admit_lookup_owner(defs, &def_idx, use_idx, &name).is_some()
            {
                return Err(Error::Corrupt);
            }
            if admit_has_fts_name(fts, &fts_set, use_idx, &name) {
                return Err(Error::Corrupt);
            }
            if use_idx {
                fts_set.insert(admit_fold_name(&ft.name), ());
            }
            ft.sql = sql;
            fts.push(ft);
            continue;
        }
        let mut def = write_table_with_key_mode(&sql, hash_key, DefaultExprMode::DeferUnsupported)
            .map_err(|e| catalog_error(e))?;
        if !name_eq(&name, &def.table.name)
            || admit_lookup_owner(defs, &def_idx, use_idx, &name).is_some()
        {
            return Err(Error::Corrupt);
        }
        if admit_has_fts_name(fts, &fts_set, use_idx, &name) {
            return Err(Error::Corrupt);
        }
        if is_stat_table(&name) {
            admit_stat_table(&def)?;
        }
        def.table.sql = sql;
        def.table.root = int_field(row, 3);
        if def.table.root < 2 {
            return Err(Error::Corrupt);
        }
        if use_idx {
            def_idx.insert(admit_fold_name(&def.table.name), defs.len() as u64);
        }
        defs.push(def);
    }
    let mut auto_idx = if use_idx {
        admit_build_auto_index(defs, hash_key)
    } else {
        SecureMap::with_key(hash_key)
    };
    let mut indexes: Vec<DbIndex> = Vec::new();
    for row in rows.iter() {
        if !name_eq(&text_field(row, 0)?, "index") {
            continue;
        }
        let name = text_field(row, 1)?;
        let tbl = text_field(row, 2)?;
        let Some(ti) = admit_lookup_owner(defs, &def_idx, use_idx, &tbl) else {
            return Err(Error::Corrupt);
        };
        if admit_prefix(&tbl, "sqlite_") {
            return Err(Error::Unsupported);
        }
        let root = int_field(row, 3);
        if root < 2
            || name.is_empty()
            || admit_lookup_owner(defs, &def_idx, use_idx, &name).is_some()
        {
            return Err(Error::Corrupt);
        }
        if admit_has_fts_name(fts, &fts_set, use_idx, &name) {
            return Err(Error::Corrupt);
        }
        if admit_has_index_name(&indexes, &idx_set, use_idx, &name) {
            return Err(Error::Corrupt);
        }
        let mut ix = if matches!(row[4], OwnedVal::Null) {
            admit_take_auto(defs, &mut auto_idx, use_idx, ti, &name)?
        } else {
            let sql = text_field(row, 4)?;
            let mut explicit =
                write_index(&sql, &defs[ti as usize].table).map_err(|e| catalog_error(e))?;
            if !name_eq(&explicit.name, &name) {
                return Err(Error::Corrupt);
            }
            explicit.sql = sql;
            explicit
        };
        if use_idx {
            idx_set.insert(admit_fold_name(&ix.name), ());
        }
        ix.root = root;
        indexes.push(ix);
    }
    for def in defs.iter() {
        if !def.autos.is_empty() {
            return Err(Error::Unsupported);
        }
    }
    Ok(indexes)
}
