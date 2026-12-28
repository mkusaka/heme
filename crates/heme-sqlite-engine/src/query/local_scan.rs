use crate::*;

// Borrowed scans over local table records, shared by the fast read paths. A walk
// lends each table leaf from the buffer pool or the read-ahead window instead of
// copying it, a record's leading fields decode once into fixed registers, and
// integer predicates and integer-set membership test those registers. A row these
// primitives cannot read exactly (an overflowing record, a stored value that is
// neither an integer nor NULL where one is required) is reported, never
// approximated, so the caller can hand the statement to the general executor
// before any output.
/// Whether a borrowed scan finished or met a row only the general executor can serve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanOutcome {
    Done,
    Bail,
}

/// One table leaf lent by `next_leaf`, valid until its next call.
#[derive(Clone, Copy, Debug)]
pub struct ScanLeaf {
    pub page: ScanPage,
    pub layout: PageLayout,
}

impl ScanLeaf {
    /// The usable bytes of a lent leaf.
    pub fn view(self, p: &Pager) -> Result<&[u8], Error> {
        Ok(&scan_view(p, self.page)?[..usable(p) as usize])
    }
}

/// One leaf cell: a local record, a rowid outside the walk's range, or a
/// record that spills onto overflow pages.
#[derive(Clone, Copy, Debug)]
pub enum ScanCell<'a> {
    Row(i64, &'a [u8]),
    Skip,
    Spilled,
}

/// The next table leaf whose rowids may fall in the walk's range, borrowed
/// rather than copied. Page 1's live header overlay covers only the 100-byte
/// file header, which no b-tree parser reads.
pub fn next_leaf(c: &mut TableCursor, p: &mut Pager) -> Result<Option<ScanLeaf>, Error> {
    if c.range.lo > c.range.hi {
        return Ok(None);
    }
    let u = usable(p);
    while let Some(node) = c.pending.pop().ok_or(NotFound {}).ok() {
        c.visit(node)?;
        let at = scan_page(p, PageId { raw: node.pgno })?;
        let page = &scan_view(p, at)?[..u as usize];
        let h = page_layout(page, page_header_off(node.pgno))?;
        if h.kind == PAGE_LEAF_TABLE {
            return Ok(Some(ScanLeaf {
                page: at,
                layout: h,
            }));
        }
        c.expand(page, node, h)?;
    }
    Ok(None)
}

impl TableCursor {
    /// Cell `i` of a lent leaf. Rowids must still ascend strictly across the walk.
    #[inline]
    pub fn local_cell<'a>(
        &mut self,
        page: &'a [u8],
        h: PageLayout,
        i: u64,
    ) -> Result<ScanCell<'a>, Error> {
        let cell = self.cell(page, h, i)?;
        if cell.rowid < self.range.lo || cell.rowid > self.range.hi {
            return Ok(ScanCell::Skip);
        }
        if cell.local != cell.total {
            return Ok(ScanCell::Spilled);
        }
        Ok(ScanCell::Row(
            cell.rowid,
            &page[cell.payload_off as usize..(cell.payload_off + cell.total) as usize],
        ))
    }
}

/// The most leading record fields the fast paths decode into registers.
pub const LOCAL_FIELDS: u64 = 32;

/// A column the fast paths read from a local record: the rowid or a leading field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCol {
    Rowid,
    Field(u64),
}

impl LocalCol {
    /// The leading fields a read of `col` needs decoded.
    pub fn need(self) -> u64 {
        match self {
            LocalCol::Rowid => 0,
            LocalCol::Field(i) => i + 1,
        }
    }
}

/// A column the fast paths read verbatim, with its affinity: the rowid, or a
/// stored leading field whose short records owe no DEFAULT.
pub fn local_col(t: TableRef<'_>, ci: u32) -> Option<(LocalCol, Affinity)> {
    if is_rowid_col(t, ci) {
        return if t.without_rowid {
            None
        } else {
            Some((LocalCol::Rowid, Affinity::Integer))
        };
    }
    if ci as u64 >= t.cols.len() as u64 {
        return None;
    }
    let col = &t.cols[ci as usize];
    if col.slot < 0
        || col.slot as u64 >= LOCAL_FIELDS
        || !matches!(col.dflt, Dflt::None | Dflt::Null)
    {
        return None;
    }
    Some((LocalCol::Field(col.slot as u64), col.affinity))
}

/// The same for a bare column or rowid expression, through alias wrappers.
pub fn local_expr(q: &Query, t: TableRef<'_>, e: ExprId) -> Option<(LocalCol, Affinity)> {
    match q.exprs[gs_target(q, e).raw as usize].kind {
        ExprKind::Rowid => local_col(t, ROWID_COL),
        ExprKind::Col(ci) => local_col(t, ci),
        _ => None,
    }
}

/// A column value the fast paths act on unboxed: an integer, a NULL, or
/// anything else, which only `val_from_serial` decodes exactly.
#[derive(Clone, Copy, Debug)]
pub enum LocalNum {
    Int(i64),
    Null,
    Other,
}

/// The serial types and body offsets of a local record's leading fields,
/// plus an 8-slot direct-mapped cache of proven short (`hdr_len <= 8`,
/// `8 <= total < 128`) single-byte-serial headers. `hdr_keys[i]` stores the
/// masked little-endian header bytes (`0` = empty, reusing `hdr_cache_key`
/// and `hdr_cache_slot`); `hdr_offs[i]` packs field offsets `0..6` in bits
/// `0..55` and exact payload length `total` in bits `56..63`.
#[derive(Clone, Copy, Debug)]
pub struct LocalFields {
    pub count: u64,
    pub types: [u64; 32],
    pub offs: [u64; 32],
    pub hdr_keys: [u64; 8],
    pub hdr_offs: [u64; 8],
}

impl LocalFields {
    pub fn empty() -> LocalFields {
        LocalFields {
            count: 0,
            types: [0; 32],
            offs: [0; 32],
            hdr_keys: [0; 8],
            hdr_offs: [0; 8],
        }
    }
}

/// Decode an integer field (`st` in `1..=6, 8, 9`) from `payload` using a
/// tail-aligned 8-byte load (`fast_page_int_short`) when `payload.len() >= 8`,
/// falling back to `page_int` for shorter payloads. Caller guarantees
/// `off + int_width(st) <= payload.len()` (established by `LocalFields.read`).
#[inline(always)]
pub fn local_page_int(payload: &[u8], off: u64, st: u8) -> i64 {
    let n = payload.len() as u64;
    if n >= 8 {
        fast_page_int_short(payload, n, off, st)
    } else {
        page_int(payload, off, st)
    }
}

impl LocalFields {
    #[cold]
    pub fn read_miss(&mut self, payload: &[u8], need: u64) -> Result<(), Error> {
        let n = payload.len() as u64;
        if n >= 1 && n <= MAX_PAGE_SIZE {
            let h = payload[0] as u64;
            if h >= 1 && h < 0x80 && h <= n {
                let (mut body, mut k, lim, mut ok) = (h, 0u64, h.wrapping_sub(1).min(need), true);
                let mut po = 0u64;
                while k < lim {
                    let sb = payload[1u64.wrapping_add(k) as usize];
                    if sb >= 0x80 || sb == 10 || sb == 11 {
                        ok = false;
                        break;
                    }
                    let w = fast_serial_len(sb);
                    if w > n.wrapping_sub(body) {
                        ok = false;
                        break;
                    }
                    self.offs[k as usize] = body;
                    self.types[k as usize] = sb as u64;
                    if k < 7 {
                        po |= body.wrapping_shl((k << 3) as u32);
                    }
                    body = body.wrapping_add(w);
                    k = k.wrapping_add(1);
                }
                if ok && (h.wrapping_sub(1) > need || body == n) {
                    self.count = lim;
                    if h <= 8 && n >= 8 && n < 128 {
                        let (mut tbody, mut tk, mut tok) = (body, lim, true);
                        while tk < h.wrapping_sub(1) {
                            let sb = payload[1u64.wrapping_add(tk) as usize];
                            if sb >= 0x80 || sb == 10 || sb == 11 {
                                tok = false;
                                break;
                            }
                            let w = fast_serial_len(sb);
                            if w > n.wrapping_sub(tbody) {
                                tok = false;
                                break;
                            }
                            po |= tbody.wrapping_shl((tk << 3) as u32);
                            tbody = tbody.wrapping_add(w);
                            tk = tk.wrapping_add(1);
                        }
                        if tok && tbody == n {
                            let key = hdr_cache_key(load_u64_le(payload, 0));
                            let idx = hdr_cache_slot(key);
                            self.hdr_keys[idx as usize] = key;
                            self.hdr_offs[idx as usize] = po | (n << 56);
                        }
                    }
                    return Ok(());
                }
            }
        }
        let mut c = SerialCursor::open(payload, n)?;
        let hdr = &payload[..c.len as usize];
        self.count = 0;
        while c.at < c.len && self.count < need {
            self.offs[self.count as usize] = c.body;
            let (serial, _) = c.field(hdr)?;
            self.types[self.count as usize] = serial;
            self.count = self.count.wrapping_add(1);
        }
        c.finish()
    }
}

impl LocalFields {
    /// Decode the first `need` (at most `LOCAL_FIELDS`) fields with the checks of
    /// `record_prefix`. A short record leaves `count` below `need`. Callers may vary
    /// `need` across calls on the same cache: only complete valid headers are
    /// cached, with all `h - 1` offsets stored.
    #[inline]
    pub fn read(&mut self, payload: &[u8], need: u64) -> Result<(), Error> {
        if need > LOCAL_FIELDS {
            return Err(Error::Corrupt);
        }
        let n = payload.len() as u64;
        if n >= 8 && n < 128 {
            let key = hdr_cache_key(load_u64_le(payload, 0));
            if key != 0 {
                let idx = hdr_cache_slot(key);
                if self.hdr_keys[idx as usize] == key {
                    let po = self.hdr_offs[idx as usize];
                    if n == (po >> 56) {
                        let lim = (key & 0xff).wrapping_sub(1).min(need);
                        let mut tk = key >> 8;
                        let mut to = po;
                        let mut k = 0u64;
                        while k < lim {
                            self.types[k as usize] = tk & 0xff;
                            self.offs[k as usize] = to & 0xff;
                            tk >>= 8;
                            to >>= 8;
                            k = k.wrapping_add(1);
                        }
                        self.count = lim;
                        return Ok(());
                    }
                }
            }
        }
        self.read_miss(payload, need)
    }
}

impl LocalFields {
    /// `col` of the current row. A field past a short record reads NULL.
    #[inline]
    pub fn num(&self, payload: &[u8], rowid: i64, col: LocalCol) -> LocalNum {
        let LocalCol::Field(i) = col else {
            return LocalNum::Int(rowid);
        };
        if i >= self.count || self.types[i as usize] == 0 {
            return LocalNum::Null;
        }
        let serial = self.types[i as usize];
        if serial_is_int(serial) {
            LocalNum::Int(local_page_int(payload, self.offs[i as usize], serial as u8))
        } else {
            LocalNum::Other
        }
    }
}

impl LocalFields {
    /// Whether `col` reads NULL, a stored NaN included.
    pub fn is_null(&self, payload: &[u8], rowid: i64, col: LocalCol) -> Result<bool, Error> {
        match self.num(payload, rowid, col) {
            LocalNum::Int(_) => Ok(false),
            LocalNum::Null => Ok(true),
            LocalNum::Other => Ok(matches!(
                self.val(payload, rowid, col, Affinity::None)?,
                Val::Null
            )),
        }
    }
}

impl LocalFields {
    /// `col` exactly as `read_col` decodes it, NaN as NULL.
    pub fn val(
        &self,
        payload: &[u8],
        rowid: i64,
        col: LocalCol,
        affinity: Affinity,
    ) -> Result<Val, Error> {
        let LocalCol::Field(i) = col else {
            return Ok(Val::Int(rowid));
        };
        if i >= self.count {
            return Ok(Val::Null);
        }
        Ok(real_affinity(
            val_from_serial(payload, self.types[i as usize], self.offs[i as usize])?,
            affinity,
        ))
    }
}

impl LocalFields {
    /// Own `col` of the current row into `vals`, charged as `project` charges a
    /// projected value. `data` sums the row's value bytes against `limit`.
    #[inline]
    pub fn own(
        &self,
        payload: &[u8],
        rowid: i64,
        col: LocalCol,
        affinity: Affinity,
        limit: u64,
        data: &mut u64,
        bytes: &mut u64,
        vals: &mut Vec<OwnedVal>,
    ) -> Result<(), Error> {
        match col {
            LocalCol::Rowid => {
                if *data > limit {
                    return Err(Error::ResourceLimit);
                }
                charge(bytes, 32)?;
                vals.push(OwnedVal::Int(rowid));
                return Ok(());
            }
            LocalCol::Field(i) => {
                if i >= self.count || self.types[i as usize] == 0 {
                    if *data > limit {
                        return Err(Error::ResourceLimit);
                    }
                    charge(bytes, 32)?;
                    vals.push(OwnedVal::Null);
                    return Ok(());
                }
                let serial = self.types[i as usize];
                if serial_is_int(serial) {
                    let iv = local_page_int(payload, self.offs[i as usize], serial as u8);
                    if *data > limit {
                        return Err(Error::ResourceLimit);
                    }
                    charge(bytes, 32)?;
                    vals.push(if matches!(affinity, Affinity::Real) {
                        OwnedVal::Real(iv as f64)
                    } else {
                        OwnedVal::Int(iv)
                    });
                    return Ok(());
                }
            }
        }
        let v = self.val(payload, rowid, col, affinity)?;
        let buf = Buf {
            row: payload,
            lits: &[],
            agg: &[],
        };
        let n = val_bytes(v, buf).len() as u64;
        if n > limit - *data {
            return Err(Error::ResourceLimit);
        }
        *data += n;
        charge(bytes, 32 + n)?;
        vals.push(owned_of(v, buf));
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntCmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

pub fn int_cmp(op: u8) -> Option<IntCmp> {
    if op == CMP_EQ {
        Some(IntCmp::Eq)
    } else if op == CMP_NE {
        Some(IntCmp::Ne)
    } else if op == CMP_LT {
        Some(IntCmp::Lt)
    } else if op == CMP_LE {
        Some(IntCmp::Le)
    } else if op == CMP_GT {
        Some(IntCmp::Gt)
    } else if op == CMP_GE {
        Some(IntCmp::Ge)
    } else {
        None
    }
}

impl IntCmp {
    #[inline]
    pub fn holds(self, a: i64, b: i64) -> bool {
        match self {
            IntCmp::Eq => a == b,
            IntCmp::Ne => a != b,
            IntCmp::Lt => a < b,
            IntCmp::Le => a <= b,
            IntCmp::Gt => a > b,
            IntCmp::Ge => a >= b,
        }
    }
}

/// A conjunct an integer register decides exactly.
#[derive(Clone, Copy, Debug)]
pub enum IntPred {
    Cmp { col: LocalCol, op: IntCmp, rhs: i64 },
    IsNull(LocalCol),
    IsNotNull(LocalCol),
}

/// `col op integer` compared as numbers, or `col IS [NOT] NULL`; `.None` for
/// any other conjunct. An integer literal compares numerically outside TEXT
/// affinity, and a REAL column would read its integers back as REAL.
pub fn int_pred(q: &Query, t: TableRef<'_>, e: ExprId) -> Option<IntPred> {
    match q.exprs[e.raw as usize].kind {
        ExprKind::CmpCol(x) => {
            let Some(op) = int_cmp(x.op) else {
                return None;
            };
            let Val::Int(rhs) = x.lit else {
                return None;
            };
            let Some((col, aff)) = local_col(t, x.col) else {
                return None;
            };
            if matches!(x.aff, Affinity::Text) || matches!(aff, Affinity::Text | Affinity::Real) {
                return None;
            }
            Some(IntPred::Cmp { col, op, rhs })
        }
        ExprKind::IsNull(x) => {
            let Some((col, _)) = local_expr(q, t, x.operand) else {
                return None;
            };
            Some(if x.negated {
                IntPred::IsNotNull(col)
            } else {
                IntPred::IsNull(col)
            })
        }
        _ => None,
    }
}

impl IntPred {
    pub fn col(self) -> LocalCol {
        match self {
            IntPred::Cmp { col, .. } => col,
            IntPred::IsNull(col) => col,
            IntPred::IsNotNull(col) => col,
        }
    }
}

impl IntPred {
    /// The predicate on the current row, or `.None` when a comparison meets a
    /// stored value that is neither an integer nor NULL.
    #[inline]
    pub fn test(self, f: &LocalFields, payload: &[u8], rowid: i64) -> Result<Option<bool>, Error> {
        match self {
            IntPred::Cmp { col, op, rhs } => match f.num(payload, rowid, col) {
                LocalNum::Int(v) => Ok(Some(op.holds(v, rhs))),
                LocalNum::Null => Ok(Some(false)),
                LocalNum::Other => Ok(None),
            },
            IntPred::IsNull(col) => Ok(Some(f.is_null(payload, rowid, col)?)),
            IntPred::IsNotNull(col) => Ok(Some(!f.is_null(payload, rowid, col)?)),
        }
    }
}

/// Membership of a column in an integer set, decided as `eval_set` decides it.
#[derive(Clone, Copy, Debug)]
pub struct SetPred {
    pub col: LocalCol,
    pub affinity: Affinity,
    pub lookup: SetTest,
}

/// A WHERE the fast paths decide on a local record: exact rowid bounds, which
/// the walk's range enforces, integer predicates and integer-set memberships.
#[derive(Debug)]
pub struct LocalFilter {
    pub preds: Vec<IntPred>,
    pub sets: Vec<SetPred>,
    pub range: RowRange,
    pub need: u64,
}

/// The filter `e` reduces to, or `.None` when a conjunct is none of those.
pub fn local_filter(q: &Query, t: TableRef<'_>, e: Option<ExprId>) -> Option<LocalFilter> {
    let mut f = LocalFilter {
        preds: Vec::new(),
        sets: Vec::new(),
        range: RowRange {
            lo: i64::MIN,
            hi: i64::MAX,
        },
        need: 0,
    };
    let Some(root) = e else {
        return Some(f);
    };
    if !f.add(q, t, root) {
        return None;
    }
    narrow_rows(q, t, root, &mut f.range);
    Some(f)
}

/// Exact uncoerced 64-bit integer literal (`n` or `+n`; the parser already folds
/// uncollated `-n` for `n != i64.MIN` into `.Lit(.Int(_))`, leaving `-i64.MIN`
/// unfolded so it falls back to the general executor).
pub fn agg_int_lit(q: &Query, e: ExprId) -> Option<i64> {
    if !matches!(q.facts[e.raw as usize].aff, Affinity::None) {
        return None;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(Val::Int(v)) => Some(v),
        ExprKind::Positive(inner) => match q.exprs[inner.raw as usize].kind {
            ExprKind::Lit(Val::Int(v))
                if matches!(q.facts[inner.raw as usize].aff, Affinity::None) =>
            {
                Some(v)
            }
            _ => None,
        },
        _ => None,
    }
}

impl LocalFilter {
    pub fn add(&mut self, q: &Query, t: TableRef<'_>, e: ExprId) -> bool {
        match q.exprs[e.raw as usize].kind {
            ExprKind::And(a, b) => self.add(q, t, a) && self.add(q, t, b),
            ExprKind::SetTest(x) => {
                if matches!(x.kind, TestKind::Scalar(..))
                    || x.id as u64 >= q.sets.len() as u64
                    || !q.sets[x.id as usize].int_set.active
                {
                    return false;
                }
                let Some((col, affinity)) = local_expr(q, t, x.probe) else {
                    return false;
                };
                self.need = self.need.max(col.need());
                self.sets.push(SetPred {
                    col,
                    affinity,
                    lookup: x,
                });
                true
            }
            _ => {
                if exact_rowid_bound(q, t, e) {
                    return true;
                }
                let Some(pr) = int_pred(q, t, e) else {
                    return false;
                };
                self.need = self.need.max(pr.col().need());
                self.preds.push(pr);
                true
            }
        }
    }
}

impl LocalFilter {
    /// Whether the current row passes every conjunct, or `.None` when a
    /// comparison meets a value only the general executor decides.
    #[inline]
    pub fn test(
        &self,
        q: &Query,
        f: &LocalFields,
        payload: &[u8],
        rowid: i64,
    ) -> Result<Option<bool>, Error> {
        for &pr in self.preds.iter() {
            match pr.test(f, payload, rowid)? {
                Some(true) => {}
                Some(false) => return Ok(Some(false)),
                None => return Ok(None),
            }
        }
        for &s in self.sets.iter() {
            if !s.holds(q, f, payload, rowid)? {
                return Ok(Some(false));
            }
        }
        Ok(Some(true))
    }
}

impl SetPred {
    #[inline]
    pub fn holds(
        self,
        q: &Query,
        f: &LocalFields,
        payload: &[u8],
        rowid: i64,
    ) -> Result<bool, Error> {
        let num = f.num(payload, rowid, self.col);
        let v = if let LocalNum::Int(i) = num
            && !matches!(self.affinity, Affinity::Real)
        {
            Val::Int(i)
        } else {
            f.val(payload, rowid, self.col, self.affinity)?
        };
        let set = &q.sets[self.lookup.id as usize];
        let buf = Buf {
            row: payload,
            lits: &q.lits,
            agg: b"",
        };
        Ok(matches!(
            set_truth(set, self.lookup.kind, v, int_set_pos(set, v, buf)),
            Val::Int(1)
        ))
    }
}

impl LocalFilter {
    /// The access path a walk of the filter's rowid range reports.
    pub fn access(&self) -> Plan {
        let r = self.range;
        if r.lo == r.hi {
            Plan::RowidSeek(r.lo)
        } else if r.lo == i64::MIN && r.hi == i64::MAX {
            Plan::TableScan
        } else {
            Plan::RowidRange(r)
        }
    }
}

// ---- pre-parsed ASCII LIKE and local arithmetic for aggregate scans ------------
pub const LIKE_MAX_PATTERN: u64 = 50_000;

pub const LIKE_FAST_NONE: u8 = 0;

pub const LIKE_FAST_ANY: u8 = 1;

pub const LIKE_FAST_EXACT: u8 = 2;

pub const LIKE_FAST_PREFIX: u8 = 3;

pub const LIKE_FAST_SUFFIX: u8 = 4;

pub const LIKE_FAST_CONTAINS: u8 = 5;

#[inline]
pub fn like_byte_mask(b: u8) -> (u8, u8) {
    let lo = b.to_ascii_lowercase();
    (lo, if lo >= 97 && lo <= 122 { 0x20 } else { 0 })
}

/// Parse an unescaped ASCII-only, NUL-free LIKE pattern with no internal `%` or `_`.
/// Returns `(mode, needle_off, needle_len)` within `pat`, or `.None` to keep the general path
/// (including contains needles longer than `LIKE_FAST_CONTAINS_MAX_NEEDLE`, which may hit
/// `pattern_step_limit` and must stay on the budgeted `eval_like` path).
pub fn parse_like_ascii(pat: &[u8]) -> Option<(u8, u16, u16)> {
    if pat.len() as u64 > LIKE_MAX_PATTERN {
        return None;
    }
    let mut p0 = 0u64;
    while p0 < pat.len() as u64 && pat[p0 as usize] == b'%' {
        p0 += 1;
    }
    if p0 == pat.len() as u64 {
        return Some((
            if p0 > 0 {
                LIKE_FAST_ANY
            } else {
                LIKE_FAST_EXACT
            },
            0,
            0,
        ));
    }
    let mut p1 = pat.len() as u64;
    while p1 > p0 && pat[(p1 - 1) as usize] == b'%' {
        p1 -= 1;
    }
    let mut j = p0;
    while j < p1 {
        let b = pat[j as usize];
        if b == 0 || b == b'%' || b == b'_' || b >= 0x80 {
            return None;
        }
        j += 1;
    }
    let nlen = p1 - p0;
    let mode = if p0 > 0 && p1 < pat.len() as u64 {
        LIKE_FAST_CONTAINS
    } else if p0 > 0 {
        LIKE_FAST_SUFFIX
    } else if p1 < pat.len() as u64 {
        LIKE_FAST_PREFIX
    } else {
        LIKE_FAST_EXACT
    };
    if mode == LIKE_FAST_CONTAINS && nlen > LIKE_FAST_CONTAINS_MAX_NEEDLE {
        return None;
    }
    Some((mode, p0 as u16, nlen as u16))
}

/// Pre-parse a literal ASCII `LIKE` node at bind time without growing `ExprKind`.
pub fn fold_like(q: &Query, la: LikeArg) -> Option<LikeArg> {
    if la.escape.is_some() || la.fast_mode != LIKE_FAST_NONE {
        return None;
    }
    let pat_node = q.exprs[la.pattern.raw as usize];
    let ExprKind::Lit(Val::LitText { off, len }) = pat_node.kind else {
        return None;
    };
    if (pat_node.hint & EXPR_HINT_SCALAR_SUB) != 0 || find_sub_by_target(q, la.pattern).is_some() {
        return None;
    }
    let poff = off as u64;
    let plen = len as u64;
    let lits = &q.lits;
    if plen > LIKE_MAX_PATTERN || poff > lits.len() as u64 || plen > lits.len() as u64 - poff {
        return None;
    }
    let (mode, p0, nlen) = parse_like_ascii(&lits[poff as usize..(poff + plen) as usize])?;
    let mut next = la;
    next.fast_mode = mode;
    next.fast_p0 = p0;
    next.fast_len = nlen;
    Some(next)
}

/// Single-pass NUL-aware ASCII case-insensitive substring search.
/// Caller guarantees `needle.len >= 1` and every byte of `needle` is in `0x01..=0x7f`.
/// Tracking NUL bytes on the leading lane at `i` is exact because a NUL-free needle
/// cannot span a NUL byte, so any valid match must begin strictly before the first NUL.
pub fn like_contains_ci_nul(
    text: &[u8],
    needle: &[u8],
    f: u8,
    f_mask: u8,
    l: u8,
    l_mask: u8,
) -> bool {
    let n = needle.len() as u64;
    if (text.len() as u64) < n {
        return false;
    }
    if n == 1 {
        let pos = if f_mask == 0 {
            find_byte2(text, 0, text.len() as u64, f, 0)
        } else {
            find_byte3(text, 0, text.len() as u64, f, f.wrapping_sub(32), 0)
        };
        return pos < text.len() as u64 && text[pos as usize] != 0;
    }
    let last_off = n.wrapping_sub(1);
    let limit = (text.len() as u64).wrapping_sub(last_off);
    let mid = &needle[1..last_off as usize];
    let mut i = 0u64;
    if limit >= 32 {
        let v0 = U8x32::splat(0);
        let vf = U8x32::splat(f);
        let vfm = U8x32::splat(f_mask);
        let vl = U8x32::splat(l);
        let vlm = U8x32::splat(l_mask);
        let tail_off = limit.wrapping_sub(32);
        loop {
            let cur = U8x32::load(text, i);
            let eq0 = cur.eq_lanes(v0);
            let hit = (cur | vfm).eq_lanes(vf)
                & (U8x32::load(text, i.wrapping_add(last_off)) | vlm).eq_lanes(vl);
            if (eq0 | hit).bitmask() != 0 {
                let mz = eq0.bitmask();
                let mut m = hit.bitmask();
                if mz != 0 {
                    m &= (mz & 0u32.wrapping_sub(mz)).wrapping_sub(1);
                }
                while m != 0 {
                    let pos = i.wrapping_add(m.trailing_zeros() as u32 as u64);
                    if mid.is_empty() || like_eq_ci(text, pos.wrapping_add(1), mid) {
                        return true;
                    }
                    m &= m.wrapping_sub(1);
                }
                if mz != 0 {
                    return false;
                }
            }
            if i == tail_off {
                return false;
            }
            i = if i.wrapping_add(32) <= tail_off {
                i.wrapping_add(32)
            } else {
                tail_off
            };
        }
    }
    if limit >= 16 {
        let v0 = U8x16::splat(0);
        let vf = U8x16::splat(f);
        let vfm = U8x16::splat(f_mask);
        let vl = U8x16::splat(l);
        let vlm = U8x16::splat(l_mask);
        let tail_off = limit.wrapping_sub(16);
        loop {
            let cur = U8x16::load(text, i);
            let eq0 = cur.eq_lanes(v0);
            let hit = (cur | vfm).eq_lanes(vf)
                & (U8x16::load(text, i.wrapping_add(last_off)) | vlm).eq_lanes(vl);
            if (eq0 | hit).bitmask() != 0 {
                let mz = eq0.bitmask();
                let mut m = hit.bitmask();
                if mz != 0 {
                    m &= (mz & 0u32.wrapping_sub(mz)).wrapping_sub(1);
                }
                while m != 0 {
                    let pos = i.wrapping_add(m.trailing_zeros() as u32 as u64);
                    if mid.is_empty() || like_eq_ci(text, pos.wrapping_add(1), mid) {
                        return true;
                    }
                    m &= m.wrapping_sub(1);
                }
                if mz != 0 {
                    return false;
                }
            }
            if i == tail_off {
                return false;
            }
            i = tail_off;
        }
    }
    while i < limit {
        let b = text[i as usize];
        if b == 0 {
            return false;
        }
        if (b | f_mask) == f
            && (text[i.wrapping_add(last_off) as usize] | l_mask) == l
            && (mid.is_empty() || like_eq_ci(text, i.wrapping_add(1), mid))
        {
            return true;
        }
        i = i.wrapping_add(1);
    }
    false
}

#[inline]
pub fn like_ascii_match_raw(raw: &[u8], needle: &[u8], mode: u8) -> bool {
    if mode == LIKE_FAST_CONTAINS {
        let (f, f_mask) = like_byte_mask(needle[0]);
        let (l, l_mask) = like_byte_mask(needle[needle.len() - 1]);
        return like_contains_ci_nul(raw, needle, f, f_mask, l, l_mask);
    }
    if mode == LIKE_FAST_ANY {
        return true;
    }
    if mode == LIKE_FAST_PREFIX {
        return raw.len() >= needle.len() && like_eq_ci(raw, 0, needle);
    }
    if mode == LIKE_FAST_EXACT {
        if raw.len() < needle.len() {
            return false;
        }
        if !needle.is_empty() && !like_eq_ci(raw, 0, needle) {
            return false;
        }
        return raw.len() == needle.len() || raw[needle.len()] == 0;
    }
    let end = find_byte(raw, 0, raw.len() as u64, 0);
    end >= needle.len() as u64 && like_eq_ci(raw, end - needle.len() as u64, needle)
}

/// A bound ASCII `LIKE` predicate evaluated directly on local record bytes.
#[derive(Clone, Copy, Debug)]
pub struct LikePred {
    pub col: LocalCol,
    pub affinity: Affinity,
    pub needle_off: u32,
    pub needle_len: u32,
    pub mode: u8,
    pub negated: bool,
    pub f: u8,
    pub f_mask: u8,
    pub l: u8,
    pub l_mask: u8,
}

pub fn like_pred(q: &Query, t: TableRef<'_>, la: LikeArg) -> Option<LikePred> {
    if la.escape.is_some() {
        return None;
    }
    let (col, affinity) = local_expr(q, t, la.operand)?;
    let ExprKind::Lit(Val::LitText { off, len }) = q.exprs[la.pattern.raw as usize].kind else {
        return None;
    };
    let poff = off as u64;
    let plen = len as u64;
    let lits = &q.lits;
    if plen > LIKE_MAX_PATTERN || poff > lits.len() as u64 || plen > lits.len() as u64 - poff {
        return None;
    }
    let (mode, p0, nlen) = if la.fast_mode != LIKE_FAST_NONE {
        (la.fast_mode, la.fast_p0, la.fast_len)
    } else {
        parse_like_ascii(&lits[poff as usize..(poff + plen) as usize])?
    };
    let start = poff + p0 as u64;
    let n = nlen as u64;
    if p0 as u64 > plen || n > plen - p0 as u64 {
        return None;
    }
    let (f, f_mask, l, l_mask) = if n > 0 {
        let (fb, fm) = like_byte_mask(lits[start as usize]);
        let (lb, lm) = like_byte_mask(lits[(start + n - 1) as usize]);
        (fb, fm, lb, lm)
    } else {
        (0, 0, 0, 0)
    };
    Some(LikePred {
        col,
        affinity,
        needle_off: start as u32,
        needle_len: n as u32,
        mode,
        negated: la.negated,
        f,
        f_mask,
        l,
        l_mask,
    })
}

impl LikePred {
    #[inline]
    pub fn match_bytes(self, raw: &[u8], needle: &[u8]) -> bool {
        if self.mode == LIKE_FAST_CONTAINS {
            return like_contains_ci_nul(raw, needle, self.f, self.f_mask, self.l, self.l_mask);
        }
        like_ascii_match_raw(raw, needle, self.mode)
    }
}

impl LikePred {
    pub fn test_num(self, lits: &[u8], v: Val, scratch: &mut Bytes) -> bool {
        if self.mode == LIKE_FAST_ANY {
            return !self.negated;
        }
        scratch.clear();
        let empty = &lits[..0];
        let buf = Buf {
            row: empty,
            lits: empty,
            agg: empty,
        };
        push_val(v, buf, scratch);
        let start = self.needle_off as u64;
        let needle = &lits[start as usize..(start + self.needle_len as u64) as usize];
        self.match_bytes(scratch, needle) != self.negated
    }
}

impl LikePred {
    #[inline(always)]
    pub fn test(
        self,
        lits: &[u8],
        f: &LocalFields,
        payload: &[u8],
        rowid: i64,
        scratch: &mut Bytes,
    ) -> Result<bool, Error> {
        let LocalCol::Field(i) = self.col else {
            return Ok(self.test_num(lits, Val::Int(rowid), scratch));
        };
        if i >= f.count {
            return Ok(false);
        }
        let serial = f.types[i as usize];
        if serial == 0 {
            return Ok(false);
        }
        if serial >= 12 {
            let off = f.offs[i as usize];
            let width = (serial - 12) >> 1;
            let start = self.needle_off as u64;
            let needle = &lits[start as usize..(start + self.needle_len as u64) as usize];
            return Ok(
                self.match_bytes(&payload[off as usize..(off + width) as usize], needle)
                    != self.negated,
            );
        }
        if self.mode == LIKE_FAST_ANY && serial != 7 {
            return Ok(!self.negated);
        }
        let v = real_affinity(
            val_from_serial(payload, serial, f.offs[i as usize])?,
            self.affinity,
        );
        if matches!(v, Val::Null) {
            return Ok(false);
        }
        Ok(self.test_num(lits, v, scratch))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
}

pub fn arith_op(op: u8) -> Option<ArithOp> {
    if op == OP_ADD {
        Some(ArithOp::Add)
    } else if op == OP_SUB {
        Some(ArithOp::Sub)
    } else if op == OP_MUL {
        Some(ArithOp::Mul)
    } else {
        None
    }
}

#[inline]
pub fn arith_op_code(op: ArithOp) -> u8 {
    match op {
        ArithOp::Add => OP_ADD,
        ArithOp::Sub => OP_SUB,
        ArithOp::Mul => OP_MUL,
    }
}

#[inline]
pub fn int_cmp_op(op: IntCmp) -> u8 {
    match op {
        IntCmp::Eq => CMP_EQ,
        IntCmp::Ne => CMP_NE,
        IntCmp::Lt => CMP_LT,
        IntCmp::Le => CMP_LE,
        IntCmp::Gt => CMP_GT,
        IntCmp::Ge => CMP_GE,
    }
}

#[inline]
pub fn apply_arith_i64(op: ArithOp, a: i64, b: i64) -> Option<i64> {
    match op {
        ArithOp::Add => add_i(a, b),
        ArithOp::Sub => sub_i(a, b),
        ArithOp::Mul => mul_i(a, b),
    }
}

pub const LEAF_LIT: i8 = -2;

pub const LEAF_ROWID: i8 = -1;

/// Compact 16-byte arithmetic operand: `slot >= 0` is a record field, `-1` is rowid, `-2` is `lit`.
#[derive(Clone, Copy, Debug)]
pub struct ArithLeaf {
    pub lit: i64,
    pub slot: i8,
    pub real: bool,
}

pub fn leaf_from_col(col: LocalCol, aff: Affinity) -> ArithLeaf {
    match col {
        LocalCol::Rowid => ArithLeaf {
            slot: LEAF_ROWID,
            lit: 0,
            real: false,
        },
        LocalCol::Field(i) => ArithLeaf {
            slot: i as i8,
            real: matches!(aff, Affinity::Real),
            lit: 0,
        },
    }
}

pub fn arith_leaf(q: &Query, t: TableRef<'_>, e: ExprId) -> Option<(ArithLeaf, u64)> {
    let target = gs_target(q, e);
    match q.exprs[target.raw as usize].kind {
        ExprKind::Lit(Val::Int(v)) => Some((
            ArithLeaf {
                lit: v,
                slot: LEAF_LIT,
                real: false,
            },
            0,
        )),
        ExprKind::Rowid => {
            let (col, aff) = local_col(t, ROWID_COL)?;
            Some((leaf_from_col(col, aff), col.need()))
        }
        ExprKind::Col(ci) => {
            let (col, aff) = local_col(t, ci)?;
            Some((leaf_from_col(col, aff), col.need()))
        }
        _ => None,
    }
}

impl ArithLeaf {
    #[inline]
    pub fn eval_int(self, f: &LocalFields, payload: &[u8], rowid: i64) -> LocalNum {
        if self.slot == LEAF_LIT {
            return LocalNum::Int(self.lit);
        }
        if self.slot == LEAF_ROWID {
            return LocalNum::Int(rowid);
        }
        let i = self.slot as u64;
        if i >= f.count || f.types[i as usize] == 0 {
            return LocalNum::Null;
        }
        if self.real {
            return LocalNum::Other;
        }
        let serial = f.types[i as usize];
        if serial_is_int(serial) {
            LocalNum::Int(page_int(payload, f.offs[i as usize], serial as u8))
        } else {
            LocalNum::Other
        }
    }
}

impl ArithLeaf {
    #[inline]
    pub fn eval_val(self, f: &LocalFields, payload: &[u8], rowid: i64) -> Result<Val, Error> {
        if self.slot == LEAF_LIT {
            return Ok(Val::Int(self.lit));
        }
        if self.slot == LEAF_ROWID {
            return Ok(Val::Int(rowid));
        }
        let i = self.slot as u64;
        if i >= f.count {
            return Ok(Val::Null);
        }
        Ok(real_affinity(
            val_from_serial(payload, f.types[i as usize], f.offs[i as usize])?,
            if self.real {
                Affinity::Real
            } else {
                Affinity::None
            },
        ))
    }
}

/// One or two chained `+`/`-`/`*` operations over local columns and integer literals (56 bytes).
#[derive(Clone, Copy, Debug)]
pub struct LocalArith {
    pub a: ArithLeaf,
    pub b: ArithLeaf,
    pub c: ArithLeaf,
    pub op1: ArithOp,
    pub op2: Option<ArithOp>,
    pub c_left: bool,
}

pub fn local_arith_bin(
    q: &Query,
    t: TableRef<'_>,
    e: ExprId,
) -> Option<(ArithLeaf, ArithOp, ArithLeaf, u64)> {
    let ExprKind::Bin(bn) = q.exprs[gs_target(q, e).raw as usize].kind else {
        return None;
    };
    let op = arith_op(bn.op)?;
    let (a, na) = arith_leaf(q, t, bn.lhs)?;
    let (b, nb) = arith_leaf(q, t, bn.rhs)?;
    Some((a, op, b, na.max(nb)))
}

pub fn local_arith(q: &Query, t: TableRef<'_>, e: ExprId) -> Option<(LocalArith, u64)> {
    let target = gs_target(q, e);
    let ExprKind::Bin(bn) = q.exprs[target.raw as usize].kind else {
        return None;
    };
    let op = arith_op(bn.op)?;
    if let Some((a, na)) = arith_leaf(q, t, bn.lhs) {
        if let Some((b, nb)) = arith_leaf(q, t, bn.rhs) {
            return Some((
                LocalArith {
                    a,
                    op1: op,
                    b,
                    c: ArithLeaf {
                        lit: 0,
                        slot: LEAF_LIT,
                        real: false,
                    },
                    op2: None,
                    c_left: false,
                },
                na.max(nb),
            ));
        }
        if let Some((x, op1, y, nxy)) = local_arith_bin(q, t, bn.rhs) {
            return Some((
                LocalArith {
                    a: x,
                    op1,
                    b: y,
                    op2: Some(op),
                    c: a,
                    c_left: true,
                },
                na.max(nxy),
            ));
        }
        return None;
    }
    if let Some((c, nc)) = arith_leaf(q, t, bn.rhs)
        && let Some((x, op1, y, nxy)) = local_arith_bin(q, t, bn.lhs)
    {
        return Some((
            LocalArith {
                a: x,
                op1,
                b: y,
                op2: Some(op),
                c,
                c_left: false,
            },
            nc.max(nxy),
        ));
    }
    None
}

impl LocalArith {
    #[inline]
    pub fn eval_int(self, f: &LocalFields, payload: &[u8], rowid: i64) -> LocalNum {
        let va = match self.a.eval_int(f, payload, rowid) {
            LocalNum::Int(v) => v,
            LocalNum::Null => return LocalNum::Null,
            LocalNum::Other => return LocalNum::Other,
        };
        let vb = match self.b.eval_int(f, payload, rowid) {
            LocalNum::Int(v) => v,
            LocalNum::Null => return LocalNum::Null,
            LocalNum::Other => return LocalNum::Other,
        };
        let Some(r1) = apply_arith_i64(self.op1, va, vb) else {
            return LocalNum::Other;
        };
        let Some(op2) = self.op2 else {
            return LocalNum::Int(r1);
        };
        let vc = match self.c.eval_int(f, payload, rowid) {
            LocalNum::Int(v) => v,
            LocalNum::Null => return LocalNum::Null,
            LocalNum::Other => return LocalNum::Other,
        };
        let res = if self.c_left {
            apply_arith_i64(op2, vc, r1)
        } else {
            apply_arith_i64(op2, r1, vc)
        };
        match res {
            Some(r2) => LocalNum::Int(r2),
            None => LocalNum::Other,
        }
    }
}

impl LocalArith {
    #[inline]
    pub fn eval_val(
        self,
        f: &LocalFields,
        payload: &[u8],
        rowid: i64,
        buf: Buf<'_>,
    ) -> Result<Val, Error> {
        let va = self.a.eval_val(f, payload, rowid)?;
        let vb = self.b.eval_val(f, payload, rowid)?;
        let r1 = arith(arith_op_code(self.op1), va, vb, buf);
        let Some(op2) = self.op2 else {
            return Ok(r1);
        };
        let vc = self.c.eval_val(f, payload, rowid)?;
        if self.c_left {
            Ok(arith(arith_op_code(op2), vc, r1, buf))
        } else {
            Ok(arith(arith_op_code(op2), r1, vc, buf))
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ArithPred {
    pub expr: u32,
    pub op: IntCmp,
    pub rhs: i64,
}

pub fn arith_pred(q: &Query, t: TableRef<'_>, e: ExprId) -> Option<(LocalArith, IntCmp, i64, u64)> {
    let ExprKind::Bin(bn) = q.exprs[e.raw as usize].kind else {
        return None;
    };
    let _ = int_cmp(bn.op)?;
    let (eid, lit_id, raw_op) = if matches!(
        q.exprs[bn.rhs.raw as usize].kind,
        ExprKind::Lit(Val::Int(_))
    ) {
        (bn.lhs, bn.rhs, bn.op)
    } else if matches!(
        q.exprs[bn.lhs.raw as usize].kind,
        ExprKind::Lit(Val::Int(_))
    ) {
        (bn.rhs, bn.lhs, flip_cmp(bn.op))
    } else {
        return None;
    };
    let ExprKind::Lit(Val::Int(rhs)) = q.exprs[lit_id.raw as usize].kind else {
        return None;
    };
    if !matches!(q.facts[lit_id.raw as usize].aff, Affinity::None)
        || !matches!(q.facts[eid.raw as usize].aff, Affinity::None)
    {
        return None;
    }
    let op = int_cmp(raw_op)?;
    let (expr, need) = local_arith(q, t, eid)?;
    Some((expr, op, rhs, need))
}

impl ArithPred {
    #[inline]
    pub fn test(
        self,
        la: LocalArith,
        q: &Query,
        f: &LocalFields,
        payload: &[u8],
        rowid: i64,
    ) -> Result<bool, Error> {
        match la.eval_int(f, payload, rowid) {
            LocalNum::Int(v) => Ok(self.op.holds(v, self.rhs)),
            LocalNum::Null => Ok(false),
            LocalNum::Other => {
                let buf = Buf {
                    row: payload,
                    lits: &q.lits,
                    agg: b"",
                };
                let v = la.eval_val(f, payload, rowid, buf)?;
                Ok(matches!(
                    cmp_result(
                        int_cmp_op(self.op),
                        compare(
                            v,
                            Affinity::None,
                            Val::Int(self.rhs),
                            Affinity::None,
                            Collation::Binary,
                            buf
                        )
                    ),
                    Val::Int(1)
                ))
            }
        }
    }
}

/// Filter used exclusively by `fast_agg`, extending `LocalFilter` with pre-parsed
/// ASCII `LIKE` predicates, non-negated integer-literal `BETWEEN` predicates, and
/// simple arithmetic comparisons without changing the `LocalFilter` contract relied
/// on by `fast_dml` and `fast_topk`.
#[derive(Debug)]
pub struct AggFilter {
    pub base: LocalFilter,
    pub likes: Vec<LikePred>,
    pub arith: Vec<ArithPred>,
    pub arith_exprs: Vec<LocalArith>,
    pub need: u64,
    pub active: bool,
}

/// Minimum leading-field decode width required by `q` for local fast-path scans,
/// or `.None` when `q` contains window syntax (including unreferenced `WINDOW`
/// clauses) or requires more than `LOCAL_FIELDS` columns.
#[inline]
pub fn fast_scan_need(q: &Query) -> Option<u64> {
    if has_win_syntax(q) {
        return None;
    }
    let need = q.need.max(q.need_cmp);
    if need > LOCAL_FIELDS {
        return None;
    }
    Some(need)
}

pub fn agg_filter(q: &Query, t: TableRef<'_>, e: Option<ExprId>) -> Option<AggFilter> {
    let Some(q_need) = fast_scan_need(q) else {
        return None;
    };
    let mut f = AggFilter {
        need: q_need,
        base: LocalFilter {
            preds: Vec::new(),
            sets: Vec::new(),
            range: RowRange {
                lo: i64::MIN,
                hi: i64::MAX,
            },
            need: 0,
        },
        likes: Vec::new(),
        arith: Vec::new(),
        arith_exprs: Vec::new(),
        active: false,
    };
    let Some(root) = e else {
        return Some(f);
    };
    let mut has_between = false;
    if !f.add(q, t, root, &mut has_between) {
        return None;
    }
    narrow_rows(q, t, root, &mut f.base.range);
    // Conservatively restrict non-rowid `BETWEEN` to unbounded, ungrouped,
    // sample-free scans (matching the pinned `agg_filter` contract in
    // `pkg/bsqlite/index_scan_perf_tests.blood`). Note `fast_agg` in
    // `fast_scan/agg.blood` already routes singleton rowid ranges via
    // `seek_cell` and replaces retained `sample_minmax` winners on updates;
    // lifting this restriction requires parity coverage across grouped/bounded
    // non-rowid `BETWEEN` shapes.
    if has_between
        && (!q.group_by.is_empty()
            || q.needs_sample
            || f.base.range.lo != i64::MIN
            || f.base.range.hi != i64::MAX)
    {
        return None;
    }
    f.active = !f.base.preds.is_empty()
        || !f.base.sets.is_empty()
        || !f.likes.is_empty()
        || !f.arith.is_empty();
    Some(f)
}

impl AggFilter {
    pub fn add(&mut self, q: &Query, t: TableRef<'_>, e: ExprId, has_between: &mut bool) -> bool {
        match q.exprs[e.raw as usize].kind {
            ExprKind::And(a, b) => self.add(q, t, a, has_between) && self.add(q, t, b, has_between),
            ExprKind::Between(x) if !x.negated => {
                if exact_rowid_bound(q, t, e) {
                    return true;
                }
                let Some((col, aff)) = local_expr(q, t, x.operand) else {
                    return false;
                };
                let op_aff = q.facts[x.operand.raw as usize].aff;
                if matches!(aff, Affinity::Text | Affinity::Real)
                    || matches!(op_aff, Affinity::Text | Affinity::Real)
                {
                    return false;
                }
                let Some(lo) = agg_int_lit(q, x.lo) else {
                    return false;
                };
                let Some(hi) = agg_int_lit(q, x.hi) else {
                    return false;
                };
                self.base.need = self.base.need.max(col.need());
                self.need = self.need.max(col.need());
                self.base.preds.push(IntPred::Cmp {
                    col,
                    op: IntCmp::Ge,
                    rhs: lo,
                });
                self.base.preds.push(IntPred::Cmp {
                    col,
                    op: IntCmp::Le,
                    rhs: hi,
                });
                *has_between = true;
                true
            }
            ExprKind::Like(la) => {
                let Some(lp) = like_pred(q, t, la) else {
                    return false;
                };
                self.need = self.need.max(lp.col.need());
                self.likes.push(lp);
                true
            }
            _ => {
                if let Some((la, op, rhs, aneed)) = arith_pred(q, t, e) {
                    let idx = self.arith_exprs.len() as u64 as u32;
                    self.arith_exprs.push(la);
                    self.arith.push(ArithPred { expr: idx, op, rhs });
                    self.need = self.need.max(aneed);
                    return true;
                }
                if !self.base.add(q, t, e) {
                    return false;
                }
                self.need = self.need.max(self.base.need);
                true
            }
        }
    }
}

impl AggFilter {
    #[inline]
    pub fn test(
        &self,
        q: &Query,
        f: &LocalFields,
        payload: &[u8],
        rowid: i64,
        scratch: &mut Bytes,
    ) -> Result<Option<bool>, Error> {
        if !self.active {
            return Ok(Some(true));
        }
        if !self.base.preds.is_empty() || !self.base.sets.is_empty() {
            match self.base.test(q, f, payload, rowid)? {
                Some(true) => {}
                Some(false) => return Ok(Some(false)),
                None => return Ok(None),
            }
        }
        for &ap in self.arith.iter() {
            if !ap.test(self.arith_exprs[ap.expr as usize], q, f, payload, rowid)? {
                return Ok(Some(false));
            }
        }
        if !self.likes.is_empty() {
            let lits = &q.lits;
            for &lp in self.likes.iter() {
                if !lp.test(lits, f, payload, rowid, scratch)? {
                    return Ok(Some(false));
                }
            }
        }
        Ok(Some(true))
    }
}
