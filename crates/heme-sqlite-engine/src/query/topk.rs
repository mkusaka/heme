use crate::*;

// An ordered scan for single-table `ORDER BY` over stored columns and the rowid.
// With `LIMIT k`, a fixed-size max-heap keeps the `k + offset` best rowids and
// fetches only the winners at the end: a row that loses the heap comparison
// never copies its key bytes or evaluates its projection. TEXT/BLOB keys longer
// than 8 bytes live in one compacting `Bytes` arena alongside an inline 8-byte
// normalized prefix. With no LIMIT, flat `OrderRows` stores every row once in
// scan order and sorts lightweight slots by integer or inline-prefix keys.
//
// Both walk borrowed leaves through `local_scan`. Any overflowing record, or a
// non-numeric value encountered on an integer-affinity specialized scan, hands
// the statement to the generic path before one byte of output. Comparators
// reproduce `order_cmp` exactly: NULL placement, DESC flipping, SQLite storage
// class order, exact int/real comparison, collations, and scan-order tiebreaks.
/// The largest LIMIT + OFFSET this path will hold. Past it the generic sort already
/// owns an equivalent number of rows, so the fixed heap would only duplicate its cost.
pub const FAST_TOPK_MAX: u64 = 4096;

/// The most ORDER BY terms the fixed heap carries. More keys belong to the boxed
/// sorter, whose per-row keys can grow with the query rather than the slot table.
pub const FAST_TOPK_KEYS: u64 = 8;

/// One ORDER BY term reduced to a local column. `real` is the declared REAL
/// affinity `read_col` applies to an integer serial, so an integer on disk
/// compares as the REAL value the engine would print. `proj_idx` names the
/// matching projected column in an unbounded `OrderRows` scan, or `-1`.
#[derive(Clone, Copy, Debug)]
pub struct FastTerm {
    pub col: LocalCol,
    pub real: bool,
    pub desc: bool,
    pub nulls: NullPlacement,
    pub coll: Collation,
    pub proj_idx: i32,
}

/// Compact sort key for bounded top-K. `word` carries raw `i64` bits for INT,
/// `f64` bits for REAL, or the big-endian 8-byte normalized prefix for TEXT and
/// BLOB. `len` is the effective comparison length (after collation trimming such
/// as `RTRIM`), while `raw_len` records the original payload byte length for
/// `MAX_RETAINED` accounting. When `len > 8`, `off..off + len` points into the
/// current leaf payload while `in_payload` is true, and into `FastHeap.arena`
/// once admitted.
#[derive(Clone, Copy, Debug)]
pub struct FastKey {
    pub tag: u8,
    pub in_payload: bool,
    pub off: u32,
    pub len: u32,
    pub raw_len: u32,
    pub word: u64,
}

/// A max-heap over fixed rows, plus one candidate slot at `cap`. `keys` holds
/// `cap + 1` rows of `k` keys each; `arena` holds long admitted TEXT/BLOB keys
/// (`live_bytes` live) and compacts whenever dead bytes exceed live bytes.
/// `orig_key_bytes` sums original payload lengths of admitted TEXT/BLOB keys,
/// including inline and trimmed bytes, matching generic retention accounting.
#[derive(Debug)]
pub struct FastHeap {
    pub keys: Vec<FastKey>,
    pub rowids: Vec<i64>,
    pub ords: Vec<u64>,
    pub arena: Bytes,
    pub live_bytes: u64,
    pub orig_key_bytes: u64,
    pub retained: u64,
    pub cap: u64,
    pub k: u64,
    pub len: u64,
}

pub fn fast_heap_new(cap: u64, k: u64) -> FastHeap {
    if cap == 0 {
        return FastHeap {
            keys: Vec::new(),
            rowids: Vec::new(),
            ords: Vec::new(),
            arena: Bytes::new(),
            live_bytes: 0,
            orig_key_bytes: 0,
            retained: 0,
            cap: 0,
            k,
            len: 0,
        };
    }
    let total = (cap + 1) * k;
    let mut keys = Vec::with_capacity(total as usize);
    let blank = FastKey {
        tag: KEY_NULL,
        in_payload: false,
        off: 0,
        len: 0,
        raw_len: 0,
        word: 0,
    };
    for _ in 0..total {
        keys.push(blank);
    }
    let mut rowids = Vec::with_capacity((cap + 1) as usize);
    let mut ords = Vec::with_capacity((cap + 1) as usize);
    for _ in 0..(cap + 1) {
        rowids.push(0);
        ords.push(0);
    }
    FastHeap {
        keys,
        rowids,
        ords,
        arena: Bytes::new(),
        live_bytes: 0,
        orig_key_bytes: 0,
        retained: 0,
        cap,
        k,
        len: 0,
    }
}

#[inline]
pub fn fast_heap_copy_row(h: &mut FastHeap, from: u64, to: u64) {
    for t in 0..h.k {
        h.keys[(to * h.k + t) as usize] = h.keys[(from * h.k + t) as usize];
    }
    h.rowids[to as usize] = h.rowids[from as usize];
    h.ords[to as usize] = h.ords[from as usize];
}

impl FastHeap {
    #[inline]
    pub fn swap_rows(&mut self, a: u64, b: u64) {
        for t in 0..self.k {
            let tmp = self.keys[(a * self.k + t) as usize];
            self.keys[(a * self.k + t) as usize] = self.keys[(b * self.k + t) as usize];
            self.keys[(b * self.k + t) as usize] = tmp;
        }
        let rid = self.rowids[a as usize];
        self.rowids[a as usize] = self.rowids[b as usize];
        self.rowids[b as usize] = rid;
        let ord = self.ords[a as usize];
        self.ords[a as usize] = self.ords[b as usize];
        self.ords[b as usize] = ord;
    }
}

#[inline]
pub fn fast_key_bytes_cmp(
    a: FastKey,
    b: FastKey,
    coll: Collation,
    arena: &[u8],
    payload: &[u8],
) -> Ordering {
    if a.word != b.word {
        return if a.word < b.word {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if a.len <= 8 && b.len <= 8 {
        return a.len.cmp(&b.len);
    }
    if a.len <= 8 {
        return Ordering::Less;
    }
    if b.len <= 8 {
        return Ordering::Greater;
    }
    if matches!(coll, Collation::NoCase) && has_zero_byte(a.word) {
        return a.len.cmp(&b.len);
    }
    let sa = if a.in_payload {
        &payload[a.off as u64 as usize..(a.off as u64 + a.len as u64) as usize]
    } else {
        &arena[a.off as u64 as usize..(a.off as u64 + a.len as u64) as usize]
    };
    let sb = if b.in_payload {
        &payload[b.off as u64 as usize..(b.off as u64 + b.len as u64) as usize]
    } else {
        &arena[b.off as u64 as usize..(b.off as u64 + b.len as u64) as usize]
    };
    if matches!(coll, Collation::NoCase) {
        compare_nocase_from8(sa, sb)
    } else {
        bytes_cmp_after8(sa, sb)
    }
}

pub fn fast_key_cmp(
    a: FastKey,
    b: FastKey,
    coll: Collation,
    arena: &[u8],
    payload: &[u8],
) -> Ordering {
    if a.tag == KEY_INT && b.tag == KEY_INT {
        return (a.word as i64).cmp(&(b.word as i64));
    }
    if a.tag == KEY_TEXT && b.tag == KEY_TEXT {
        return fast_key_bytes_cmp(a, b, coll, arena, payload);
    }
    if a.tag == KEY_BLOB && b.tag == KEY_BLOB {
        return fast_key_bytes_cmp(a, b, Collation::Binary, arena, payload);
    }
    if (a.tag == KEY_INT || a.tag == KEY_REAL) && (b.tag == KEY_INT || b.tag == KEY_REAL) {
        return compare_num_tags(a.tag, a.word, b.tag, b.word);
    }
    key_class(a.tag).cmp(&key_class(b.tag))
}

#[inline]
pub fn fast_cmp_num(h: &FastHeap, terms: &[FastTerm], a: u64, b: u64) -> Ordering {
    let mut t: u64 = 0;
    while t < h.k {
        let o = terms[t as usize];
        let x = h.keys[(a * h.k + t) as usize];
        let y = h.keys[(b * h.k + t) as usize];
        if x.tag == KEY_INT && y.tag == KEY_INT {
            if x.word != y.word {
                return apply_dir(o.desc, (x.word as i64).cmp(&(y.word as i64)));
            }
            t += 1;
            continue;
        }
        if let Some(nord) = order_nulls(
            o.nulls,
            o.desc,
            if x.tag == KEY_NULL {
                if y.tag == KEY_NULL {
                    NullPair::Both
                } else {
                    NullPair::Left
                }
            } else if y.tag == KEY_NULL {
                NullPair::Right
            } else {
                NullPair::Neither
            },
        ) {
            if !matches!(nord, Ordering::Equal) {
                return nord;
            }
            t += 1;
            continue;
        }
        let ord = apply_dir(o.desc, compare_num_tags(x.tag, x.word, y.tag, y.word));
        if !matches!(ord, Ordering::Equal) {
            return ord;
        }
        t += 1;
    }
    h.ords[a as usize].cmp(&h.ords[b as usize])
}

/// The total order between two heap rows: the bound ORDER BY, then input order.
#[inline]
pub fn fast_cmp(h: &FastHeap, terms: &[FastTerm], payload: &[u8], a: u64, b: u64) -> Ordering {
    let arena = &h.arena;
    let mut t: u64 = 0;
    while t < h.k {
        let o = terms[t as usize];
        let x = h.keys[(a * h.k + t) as usize];
        let y = h.keys[(b * h.k + t) as usize];
        if let Some(nord) = order_nulls(
            o.nulls,
            o.desc,
            if x.tag == KEY_NULL {
                if y.tag == KEY_NULL {
                    NullPair::Both
                } else {
                    NullPair::Left
                }
            } else if y.tag == KEY_NULL {
                NullPair::Right
            } else {
                NullPair::Neither
            },
        ) {
            if !matches!(nord, Ordering::Equal) {
                return nord;
            }
            t += 1;
            continue;
        }
        let ord = apply_dir(o.desc, fast_key_cmp(x, y, o.coll, arena, payload));
        if !matches!(ord, Ordering::Equal) {
            return ord;
        }
        t += 1;
    }
    h.ords[a as usize].cmp(&h.ords[b as usize])
}

impl FastHeap {
    pub fn sift_up_num(&mut self, terms: &[FastTerm], start: u64) {
        let mut child = start;
        while child != 0 {
            let parent: u64 = (child - 1) / 2;
            if !matches!(fast_cmp_num(self, terms, parent, child), Ordering::Less) {
                break;
            }
            self.swap_rows(parent, child);
            child = parent;
        }
    }
}

impl FastHeap {
    pub fn sift_down_num(&mut self, terms: &[FastTerm], at: u64, end: u64) {
        let mut node = at;
        while node * 2 + 1 < end {
            let mut child: u64 = node * 2 + 1;
            if child + 1 < end
                && matches!(fast_cmp_num(self, terms, child, child + 1), Ordering::Less)
            {
                child += 1;
            }
            if !matches!(fast_cmp_num(self, terms, node, child), Ordering::Less) {
                break;
            }
            self.swap_rows(node, child);
            node = child;
        }
    }
}

impl FastHeap {
    pub fn sift_up(&mut self, terms: &[FastTerm], start: u64) {
        let mut child = start;
        while child != 0 {
            let parent: u64 = (child - 1) / 2;
            if !matches!(fast_cmp(self, terms, b"", parent, child), Ordering::Less) {
                break;
            }
            self.swap_rows(parent, child);
            child = parent;
        }
    }
}

impl FastHeap {
    pub fn sift_down(&mut self, terms: &[FastTerm], at: u64, end: u64) {
        let mut node = at;
        while node * 2 + 1 < end {
            let mut child: u64 = node * 2 + 1;
            if child + 1 < end
                && matches!(fast_cmp(self, terms, b"", child, child + 1), Ordering::Less)
            {
                child += 1;
            }
            if !matches!(fast_cmp(self, terms, b"", node, child), Ordering::Less) {
                break;
            }
            self.swap_rows(node, child);
            node = child;
        }
    }
}

/// Move any `len > 8` TEXT/BLOB keys in the candidate slot `cap` from `payload`
/// into `h.arena`, checking `MAX_RETAINED` before mutating state and compacting
/// `h.arena` when dead bytes from prior evictions exceed live bytes.
pub fn fast_heap_intern_candidate(
    h: &mut FastHeap,
    payload: &[u8],
    evict_root: bool,
) -> Result<(), Error> {
    let mut add_bytes = 0u64;
    let mut add_orig = 0u64;
    let base = h.cap * h.k;
    for t in 0..h.k {
        let fk = h.keys[(base + t) as usize];
        if fk.tag == KEY_TEXT || fk.tag == KEY_BLOB {
            let raw = fk.raw_len as u64;
            if raw > MAX_RETAINED - add_orig {
                return Err(Error::ResourceLimit);
            }
            add_orig += raw;
            if fk.len > 8 {
                add_bytes += fk.len as u64;
            }
        }
    }
    let mut evict_bytes = 0u64;
    let mut evict_orig = 0u64;
    if evict_root {
        for t in 0..h.k {
            let fk = h.keys[t as usize];
            if fk.tag == KEY_TEXT || fk.tag == KEY_BLOB {
                evict_orig += fk.raw_len as u64;
                if fk.len > 8 {
                    evict_bytes += fk.len as u64;
                }
            }
        }
    }
    let row_fixed = 80 + h.k * 32;
    let kept_retained = if evict_root {
        h.retained - (row_fixed + evict_orig)
    } else {
        h.retained
    };
    if row_fixed > MAX_RETAINED - add_orig {
        return Err(Error::ResourceLimit);
    }
    let add_charge = row_fixed + add_orig;
    if add_charge > MAX_RETAINED - kept_retained {
        return Err(Error::ResourceLimit);
    }
    let new_live = h.live_bytes - evict_bytes + add_bytes;
    let new_orig = h.orig_key_bytes - evict_orig + add_orig;
    if add_bytes > 0 {
        if add_bytes > MAX_RETAINED - h.arena.len() as u64
            || h.arena.len() as u64 + add_bytes > new_live * 2 + 4096
        {
            let mut next = Bytes::with_capacity(new_live as usize);
            let start_row = if evict_root { 1u64 } else { 0 };
            for r in start_row..h.len {
                for t in 0..h.k {
                    let ki = r * h.k + t;
                    let fk = h.keys[ki as usize];
                    if (fk.tag == KEY_TEXT || fk.tag == KEY_BLOB) && fk.len > 8 {
                        let new_off = next.len() as u64 as u32;
                        next.push_bytes(
                            &h.arena
                                [fk.off as u64 as usize..(fk.off as u64 + fk.len as u64) as usize],
                        );
                        h.keys[ki as usize].off = new_off;
                    }
                }
            }
            h.arena = next;
        }
        for t in 0..h.k {
            let ki = base + t;
            let fk = h.keys[ki as usize];
            if fk.tag == KEY_TEXT || fk.tag == KEY_BLOB {
                if fk.len > 8 {
                    let new_off = h.arena.len() as u64 as u32;
                    h.arena.push_bytes(
                        &payload[fk.off as u64 as usize..(fk.off as u64 + fk.len as u64) as usize],
                    );
                    h.keys[ki as usize].off = new_off;
                } else {
                    h.keys[ki as usize].off = 0;
                }
                h.keys[ki as usize].in_payload = false;
            }
        }
    } else {
        for t in 0..h.k {
            let ki = base + t;
            if h.keys[ki as usize].in_payload {
                h.keys[ki as usize].off = 0;
                h.keys[ki as usize].in_payload = false;
            }
        }
    }
    h.live_bytes = new_live;
    h.orig_key_bytes = new_orig;
    h.retained = kept_retained + add_charge;
    Ok(())
}

impl FastHeap {
    /// Admits a numeric-only candidate in slot `cap`, never allocating or failing.
    #[inline]
    pub fn offer_num(&mut self, terms: &[FastTerm], rowid: i64, ord: u64) {
        self.rowids[self.cap as usize] = rowid;
        self.ords[self.cap as usize] = ord;
        if self.len < self.cap {
            {
                let from = self.cap;
                let to = self.len;
                fast_heap_copy_row(self, from, to)
            };
            {
                let start = self.len;
                self.sift_up_num(terms, start)
            };
            self.len += 1;
            return;
        }
        if matches!(
            {
                let a = self.cap;
                fast_cmp_num(self, terms, a, 0)
            },
            Ordering::Less
        ) {
            {
                let from = self.cap;
                fast_heap_copy_row(self, from, 0)
            };
            {
                let end = self.len;
                self.sift_down_num(terms, 0, end)
            };
        }
    }
}

impl FastHeap {
    /// Admits the candidate in slot `cap`, replacing the root only when it sorts earlier.
    pub fn offer_any(
        &mut self,
        terms: &[FastTerm],
        payload: &[u8],
        rowid: i64,
        ord: u64,
    ) -> Result<(), Error> {
        self.rowids[self.cap as usize] = rowid;
        self.ords[self.cap as usize] = ord;
        if self.len < self.cap {
            fast_heap_intern_candidate(self, payload, false)?;
            {
                let from = self.cap;
                let to = self.len;
                fast_heap_copy_row(self, from, to)
            };
            {
                let start = self.len;
                self.sift_up(terms, start)
            };
            self.len += 1;
            return Ok(());
        }
        if matches!(
            {
                let a = self.cap;
                fast_cmp(self, terms, payload, a, 0)
            },
            Ordering::Less
        ) {
            fast_heap_intern_candidate(self, payload, true)?;
            {
                let from = self.cap;
                fast_heap_copy_row(self, from, 0)
            };
            {
                let end = self.len;
                self.sift_down(terms, 0, end)
            };
        };
        Ok(())
    }
}

impl FastHeap {
    /// A max-heap empties into ascending order by moving its root past the shrinking end.
    pub fn sort_asc(&mut self, terms: &[FastTerm], int_only: bool) {
        let mut end = self.len;
        while end > 1 {
            self.swap_rows(0, end - 1);
            end -= 1;
            if int_only {
                self.sift_down_num(terms, 0, end);
            } else {
                self.sift_down(terms, 0, end);
            }
        }
    }
}

/// Numeric-only key decode for integer-affinity scans; returns `.None` for TEXT or BLOB.
#[inline]
pub fn fast_key_num(
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    term: FastTerm,
) -> Result<Option<FastKey>, Error> {
    let real = match f.num(payload, rowid, term.col) {
        LocalNum::Int(i) => {
            if term.real {
                i as f64
            } else {
                return Ok(Some(FastKey {
                    tag: KEY_INT,
                    in_payload: false,
                    off: 0,
                    len: 0,
                    raw_len: 0,
                    word: i as u64,
                }));
            }
        }
        LocalNum::Null => {
            return Ok(Some(FastKey {
                tag: KEY_NULL,
                in_payload: false,
                off: 0,
                len: 0,
                raw_len: 0,
                word: 0,
            }));
        }
        LocalNum::Other => match f.val(payload, rowid, term.col, Affinity::None)? {
            Val::Real(x) => x,
            Val::Null => {
                return Ok(Some(FastKey {
                    tag: KEY_NULL,
                    in_payload: false,
                    off: 0,
                    len: 0,
                    raw_len: 0,
                    word: 0,
                }));
            }
            _ => return Ok(None),
        },
    };
    Ok(Some(FastKey {
        tag: KEY_REAL,
        in_payload: false,
        off: 0,
        len: 0,
        raw_len: 0,
        word: real.to_bits(),
    }))
}

/// Full storage-class key decode for `term`, keeping `len > 8` TEXT/BLOB slices
/// borrowed from `payload` until `fast_heap_intern_candidate` admits the row.
#[inline]
pub fn fast_key_any(
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    term: FastTerm,
) -> Result<FastKey, Error> {
    let aff = if term.real {
        Affinity::Real
    } else {
        Affinity::None
    };
    match f.val(payload, rowid, term.col, aff)? {
        Val::Null => Ok(FastKey {
            tag: KEY_NULL,
            in_payload: false,
            off: 0,
            len: 0,
            raw_len: 0,
            word: 0,
        }),
        Val::Int(i) => Ok(FastKey {
            tag: KEY_INT,
            in_payload: false,
            off: 0,
            len: 0,
            raw_len: 0,
            word: i as u64,
        }),
        Val::Real(x) => Ok(FastKey {
            tag: KEY_REAL,
            in_payload: false,
            off: 0,
            len: 0,
            raw_len: 0,
            word: x.to_bits(),
        }),
        Val::Text { off, len } => {
            let slice = &payload[off as u64 as usize..(off as u64 + len as u64) as usize];
            let (pref, eff) = text_prefix_be(slice, term.coll);
            Ok(FastKey {
                tag: KEY_TEXT,
                in_payload: true,
                off,
                len: eff as u32,
                raw_len: len,
                word: pref,
            })
        }
        Val::Blob { off, len } => {
            let slice = &payload[off as u64 as usize..(off as u64 + len as u64) as usize];
            let pref = bytes_prefix_be(slice, slice.len() as u64);
            Ok(FastKey {
                tag: KEY_BLOB,
                in_payload: true,
                off,
                len,
                raw_len: len,
                word: pref,
            })
        }
        _ => Ok(FastKey {
            tag: KEY_NULL,
            in_payload: false,
            off: 0,
            len: 0,
            raw_len: 0,
            word: 0,
        }),
    }
}

#[inline]
pub fn scalar_slot(term: FastTerm, tag: u8, prefix: u64, ord: u64) -> IntSortSlot {
    let rank = class_rank_of(tag, term.nulls, term.desc);
    let sort_key = if term.desc && tag != KEY_NULL {
        prefix ^ u64::MAX
    } else {
        prefix
    };
    IntSortSlot {
        sort_key,
        ord,
        idx: ord as u32,
        null_rank: rank,
    }
}

pub fn fast_col_safe(t: TableRef<'_>, ci: u32) -> bool {
    if ci == ROWID_COL || is_rowid_col(t, ci) {
        return true;
    }
    let idx = ci as u64;
    if idx >= t.cols.len() as u64 {
        return false;
    }
    let col = &t.cols[idx as usize];
    !col.generated_virtual && col.slot >= 0 && !dflt_short_unsupported(&col.dflt)
}

/// Accepts only projection expressions guaranteed not to raise a runtime
/// evaluation error on evicted rows (plain stored/rowid columns, literals,
/// aliases, and infallible boolean/null wrappers). Function calls (e.g.
/// `abs(INT64_MIN)`), virtual generated columns, arithmetic, concat, JSON,
/// `LIKE`, casts, and subqueries fail closed to the generic path.
pub fn fast_proj_safe(q: &Query, t: TableRef<'_>, e: ExprId) -> bool {
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(_) | ExprKind::Truth(_) | ExprKind::Rowid => true,
        ExprKind::Col(ci) => fast_col_safe(t, ci),
        ExprKind::CmpCol(x) => fast_col_safe(t, x.col),
        ExprKind::Alias(inner) | ExprKind::Positive(inner) | ExprKind::Not(inner) => {
            fast_proj_safe(q, t, inner)
        }
        ExprKind::IsNull(x) => fast_proj_safe(q, t, x.operand),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            fast_proj_safe(q, t, a) && fast_proj_safe(q, t, b)
        }
        _ => false,
    }
}

/// Whether the bound query is a single-table order: no distinct, no grouping,
/// no compound arm, no forced index, and every projection infallible.
pub fn fast_topk_eligible(q: &Query, t: TableRef<'_>) -> bool {
    if q.order.is_empty()
        || q.order.len() as u64 > FAST_TOPK_KEYS
        || q.distinct
        || q.has_agg
        || has_win_syntax(q)
    {
        return false;
    }
    if q.having.is_some() {
        return false;
    }
    if !q.arms.is_empty() || q.sources.len() != 1 || !q.value_rows.is_empty() {
        return false;
    }
    if matches!(q.sources[0].hint, IndexHint::Force(_)) {
        return false;
    }
    if t.root == 0 || t.without_rowid {
        return false;
    }
    for col in q.cols.iter() {
        if !fast_proj_safe(q, t, col.expr) {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FastWalkMode {
    IntOnly,
    General,
}

/// The local shape of an ordered scan: its keys, its filter, and for an
/// unbounded order the bare columns each row owns.
#[derive(Debug)]
pub struct TopkPlan {
    pub terms: Vec<FastTerm>,
    pub filter: LocalFilter,
    pub need: u64,
    pub cols: Vec<(LocalCol, Affinity)>,
    pub mode: FastWalkMode,
}

/// One compact projected cell in an unbounded ordered scan. `KEY_NULL` has
/// `len = 0, data = 0`; `KEY_INT` stores `i64.to_u64()` in `data`;
/// `KEY_REAL` stores `f64.to_bits()` in `data`; `KEY_TEXT` and
/// `KEY_BLOB` store `len` bytes at `OrderRows.arena[data..(data + len)]`
/// with `len <= MAX_RETAINED < std.u32.MAX`, always appended and truncated in
/// lockstep with `OrderRows.vals`.
#[derive(Clone, Copy, Debug)]
pub struct OrderCell {
    pub tag: u8,
    pub len: u32,
    pub data: u64,
}

/// Every row of an unbounded order packed row-major in `vals` (`width` entries
/// per row) in scan order, with its sort slot. `pos..end` selects sorted slots.
/// Text and blob bytes live in one contiguous `arena`.
#[derive(Debug)]
pub struct OrderRows {
    pub vals: Vec<OrderCell>,
    pub arena: Vec<u8>,
    pub slots: Vec<IntSortSlot>,
    pub width: u64,
    pub pos: u64,
    pub end: u64,
    pub retained: u64,
}

pub fn order_cell_slice(c: OrderCell, arena: &[u8]) -> &[u8] {
    if c.tag == KEY_TEXT || c.tag == KEY_BLOB {
        return &arena[c.data as usize..(c.data + c.len as u64) as usize];
    }
    b""
}

pub fn order_cell_extra_bytes(c: OrderCell) -> u64 {
    if c.tag == KEY_TEXT || c.tag == KEY_BLOB {
        c.len as u64
    } else {
        0
    }
}

pub fn order_cell_is_null(c: OrderCell) -> bool {
    c.tag == KEY_NULL || (c.tag == KEY_REAL && f64::from_bits(c.data).is_nan())
}

pub fn order_cell_to_owned(c: OrderCell, arena: &[u8]) -> OwnedVal {
    if c.tag == KEY_NULL {
        return OwnedVal::Null;
    }
    if c.tag == KEY_INT {
        return OwnedVal::Int(c.data as i64);
    }
    if c.tag == KEY_REAL {
        return OwnedVal::Real(f64::from_bits(c.data));
    }
    let n = c.len as u64;
    let mut v = Vec::with_capacity(n as usize);
    if n > 0 {
        v.extend_from_slice(&arena[c.data as usize..(c.data + n) as usize]);
    }
    if c.tag == KEY_TEXT {
        OwnedVal::Text(v)
    } else {
        OwnedVal::Blob(v)
    }
}

pub fn order_cell_ref(c: OrderCell, which: BytesIn) -> Val {
    if c.tag == KEY_NULL {
        return Val::Null;
    }
    if c.tag == KEY_INT {
        return Val::Int(c.data as i64);
    }
    if c.tag == KEY_REAL {
        return number_result(f64::from_bits(c.data));
    }
    byte_value(c.tag == KEY_TEXT, 0, c.len, which)
}

pub fn order_cell_chunk40(c: OrderCell, arena: &[u8], coll: Collation, depth: u64) -> (u64, u64) {
    if c.tag == KEY_TEXT {
        return bytes_chunk40(order_cell_slice(c, arena), coll, depth);
    }
    if c.tag == KEY_BLOB {
        return bytes_chunk40(order_cell_slice(c, arena), Collation::Binary, depth);
    }
    (0, 0)
}

/// Compare two order cells, mirroring `compare_owned`.
pub fn compare_order_cell(a: OrderCell, b: OrderCell, arena: &[u8], coll: Collation) -> Ordering {
    let left = order_cell_ref(a, BytesIn::Row);
    let right = order_cell_ref(b, BytesIn::Literals);
    let av = order_cell_slice(a, arena);
    let bv = order_cell_slice(b, arena);
    let buf = Buf {
        row: av,
        lits: bv,
        agg: b"",
    };
    if is_text(left) && is_text(right) {
        return compare_text(buf.row, buf.lits, coll);
    }
    sort_cmp(left, right, buf)
}

/// Compare two non-NULL, non-NaN order cells whose raw 8-byte prefixes are `pa` and `pb`.
pub fn compare_order_cell_with_prefix(
    a: OrderCell,
    b: OrderCell,
    arena: &[u8],
    coll: Collation,
    pa: u64,
    pb: u64,
) -> Ordering {
    if a.tag == KEY_TEXT && b.tag == KEY_TEXT {
        return compare_text_fast(
            order_cell_slice(a, arena),
            order_cell_slice(b, arena),
            coll,
            pa,
            pb,
        );
    }
    if a.tag == KEY_BLOB && b.tag == KEY_BLOB {
        return compare_text_fast(
            order_cell_slice(a, arena),
            order_cell_slice(b, arena),
            Collation::Binary,
            pa,
            pb,
        );
    }
    if (a.tag == KEY_INT || a.tag == KEY_REAL) && (b.tag == KEY_INT || b.tag == KEY_REAL) {
        return compare_num_tags(a.tag, a.data, b.tag, b.data);
    }
    compare_order_cell(a, b, arena, coll)
}

pub fn compare_order_cell_term(
    nulls: NullPlacement,
    desc: bool,
    coll: Collation,
    x: OrderCell,
    y: OrderCell,
    arena: &[u8],
) -> Ordering {
    if x.tag == KEY_INT && y.tag == KEY_INT {
        return apply_dir(desc, (x.data as i64).cmp(&(y.data as i64)));
    }
    if let Some(ord) = order_nulls(
        nulls,
        desc,
        if order_cell_is_null(x) {
            if order_cell_is_null(y) {
                NullPair::Both
            } else {
                NullPair::Left
            }
        } else if order_cell_is_null(y) {
            NullPair::Right
        } else {
            NullPair::Neither
        },
    ) {
        return ord;
    }
    if x.tag == KEY_TEXT && y.tag == KEY_TEXT {
        return apply_dir(
            desc,
            compare_text_slice(order_cell_slice(x, arena), order_cell_slice(y, arena), coll),
        );
    }
    if x.tag == KEY_BLOB && y.tag == KEY_BLOB {
        return apply_dir(
            desc,
            cmp_bytes(order_cell_slice(x, arena), order_cell_slice(y, arena)),
        );
    }
    apply_dir(desc, compare_order_cell(x, y, arena, coll))
}

/// Append one order cell to `out`, mirroring `push_owned`.
pub fn push_order_cell(c: OrderCell, arena: &[u8], out: &mut Output) -> Result<(), Error> {
    if c.tag == KEY_NULL {
        return Ok(());
    }
    if c.tag == KEY_INT {
        let at = out.buf.len() as u64;
        push_i64_text(&mut out.buf, c.data as i64);
        out.settle_number(at)?;
        return Ok(());
    }
    if c.tag == KEY_REAL {
        let at = out.buf.len() as u64;
        fmt_real(f64::from_bits(c.data), &mut out.buf);
        out.settle_number(at)?;
        return Ok(());
    }
    let s = order_cell_slice(c, arena);
    if c.tag == KEY_TEXT {
        put_bytes(out, until_nul(s))
    } else {
        put_bytes(out, s)
    }
}

/// Own `col` of the current row as a compact `OrderCell`, charging as
/// `LocalFields.own` does and appending text/blob bytes to `arena`.
pub fn own_order_cell(
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    col: LocalCol,
    affinity: Affinity,
    limit: u64,
    data: &mut u64,
    bytes: &mut u64,
    vals: &mut Vec<OrderCell>,
    arena: &mut Vec<u8>,
) -> Result<(), Error> {
    match col {
        LocalCol::Rowid => {
            if *data > limit {
                return Err(Error::ResourceLimit);
            }
            charge(bytes, 32)?;
            vals.push(OrderCell {
                tag: KEY_INT,
                len: 0,
                data: rowid as u64,
            });
            return Ok(());
        }
        LocalCol::Field(i) => {
            if i >= f.count || f.types[i as usize] == 0 {
                if *data > limit {
                    return Err(Error::ResourceLimit);
                }
                charge(bytes, 32)?;
                vals.push(OrderCell {
                    tag: KEY_NULL,
                    len: 0,
                    data: 0,
                });
                return Ok(());
            }
            let serial = f.types[i as usize];
            if serial_is_int(serial) {
                let iv = local_page_int(payload, f.offs[i as usize], serial as u8);
                if *data > limit {
                    return Err(Error::ResourceLimit);
                }
                charge(bytes, 32)?;
                if matches!(affinity, Affinity::Real) {
                    vals.push(OrderCell {
                        tag: KEY_REAL,
                        len: 0,
                        data: (iv as f64).to_bits(),
                    });
                } else {
                    vals.push(OrderCell {
                        tag: KEY_INT,
                        len: 0,
                        data: iv as u64,
                    });
                }
                return Ok(());
            }
        }
    }
    let v = f.val(payload, rowid, col, affinity)?;
    let buf = Buf {
        row: payload,
        lits: &[],
        agg: &[],
    };
    let s = val_bytes(v, buf);
    let n = s.len() as u64;
    if n > limit - *data || n > u32::MAX as u64 {
        return Err(Error::ResourceLimit);
    }
    *data += n;
    charge(bytes, 32 + n)?;
    match v {
        Val::Null => {
            vals.push(OrderCell {
                tag: KEY_NULL,
                len: 0,
                data: 0,
            });
            Ok(())
        }
        Val::Int(iv) => {
            vals.push(OrderCell {
                tag: KEY_INT,
                len: 0,
                data: iv as u64,
            });
            Ok(())
        }
        Val::Real(rv) => {
            vals.push(OrderCell {
                tag: KEY_REAL,
                len: 0,
                data: rv.to_bits(),
            });
            Ok(())
        }
        Val::Text { .. } | Val::LitText { .. } | Val::AggText { .. } | Val::JsonText { .. } => {
            let aoff = arena.len() as u64;
            if n > 0 {
                arena.extend_from_slice(s);
            }
            vals.push(OrderCell {
                tag: KEY_TEXT,
                len: n as u32,
                data: aoff,
            });
            Ok(())
        }
        Val::Blob { .. } | Val::LitBlob { .. } | Val::AggBlob { .. } => {
            let aoff = arena.len() as u64;
            if n > 0 {
                arena.extend_from_slice(s);
            }
            vals.push(OrderCell {
                tag: KEY_BLOB,
                len: n as u32,
                data: aoff,
            });
            Ok(())
        }
    }
}

pub fn walk_fast_rows(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    plan: &TopkPlan,
    h: &mut FastHeap,
    all: &mut OrderRows,
) -> Result<bool, Error> {
    let is_limit = q.limit.is_some();
    let is_int = matches!(plan.mode, FastWalkMode::IntOnly);
    let is_all_any = !is_limit && !is_int;
    if is_all_any && (plan.terms.len() > 64 || plan.cols.len() > 64 || all.retained > MAX_RETAINED)
    {
        return Ok(false);
    }
    let terms = &plan.terms;
    let cols = &plan.cols;
    let limit = if q.stepped {
        MAX_BUFFERED_RECORD
    } else {
        u64::MAX
    };
    let row_base_bytes = if is_all_any {
        80u64.wrapping_add((plan.terms.len() as u64).wrapping_mul(32))
    } else {
        0
    };
    let mut col_mult = if is_all_any {
        vec![1u64; cols.len()]
    } else {
        Vec::new()
    };
    if is_all_any {
        for &term in plan.terms.iter() {
            col_mult[term.proj_idx as u64 as usize] =
                col_mult[term.proj_idx as u64 as usize].wrapping_add(1);
        }
    }
    let mut f = LocalFields::empty();
    let mut c = TableCursor::open(p, t.root, false);
    c.range = plan.filter.range;
    let mut seen = 0u64;
    while let Some(leaf) = next_leaf(&mut c, p)? {
        let page = leaf.view(p)?;
        if is_all_any && plan.filter.preds.is_empty() && plan.filter.sets.is_empty() {
            all.slots.reserve(leaf.layout.count as usize);
            all.vals
                .reserve(leaf.layout.count.wrapping_mul(cols.len() as u64) as usize);
        }
        for i in 0..leaf.layout.count {
            let (rowid, payload) = match c.local_cell(page, leaf.layout, i)? {
                ScanCell::Row(rowid, payload) => (rowid, payload),
                ScanCell::Skip => continue,
                ScanCell::Spilled => return Ok(false),
            };
            if plan.need > 0 {
                f.read(payload, plan.need)?;
            }
            match plan.filter.test(q, &f, payload, rowid)? {
                Some(true) => {}
                Some(false) => continue,
                None => return Ok(false),
            }
            if is_limit && is_int {
                for k in 0..h.k {
                    let Some(key) = fast_key_num(&f, payload, rowid, terms[k as usize])? else {
                        return Ok(false);
                    };
                    h.keys[h.cap.wrapping_mul(h.k).wrapping_add(k) as usize] = key;
                }
                seen = seen.wrapping_add(1);
                h.offer_num(terms, rowid, seen);
            } else if is_limit {
                let t0 = terms[0];
                seen = seen.wrapping_add(1);
                let k0 = fast_key_any(&f, payload, rowid, t0)?;
                if h.len == h.cap {
                    let root0 = h.keys[0];
                    if k0.tag == KEY_TEXT && root0.tag == KEY_TEXT && k0.word != root0.word {
                        if if t0.desc {
                            k0.word < root0.word
                        } else {
                            k0.word > root0.word
                        } {
                            continue;
                        }
                    } else if k0.tag == KEY_INT
                        && root0.tag == KEY_INT
                        && k0.word != root0.word
                        && if t0.desc {
                            (k0.word as i64) < root0.word as i64
                        } else {
                            k0.word as i64 > root0.word as i64
                        }
                    {
                        continue;
                    }
                }
                h.keys[h.cap.wrapping_mul(h.k) as usize] = k0;
                for k in 1..h.k {
                    h.keys[h.cap.wrapping_mul(h.k).wrapping_add(k) as usize] =
                        fast_key_any(&f, payload, rowid, terms[k as usize])?;
                }
                h.offer_any(terms, payload, rowid, seen)?;
            } else if is_int {
                let Some(key) = fast_key_num(&f, payload, rowid, terms[0])? else {
                    return Ok(false);
                };
                if key.tag == KEY_REAL {
                    return Ok(false);
                }
                let n = all.slots.len() as u64;
                let mut bytes = 112u64;
                let mut data = 0u64;
                for &(col, affinity) in cols.iter() {
                    own_order_cell(
                        &f,
                        payload,
                        rowid,
                        col,
                        affinity,
                        limit,
                        &mut data,
                        &mut bytes,
                        &mut all.vals,
                        &mut all.arena,
                    )?;
                }
                charge(&mut all.retained, bytes)?;
                all.slots.push(int_slot(
                    q.order[0],
                    if key.tag == KEY_INT {
                        Some(key.word as i64)
                    } else {
                        None
                    },
                    n,
                    n,
                ));
            } else {
                let t0 = terms[0];
                let primary_proj = t0.proj_idx as u64;
                let n = all.slots.len() as u64;
                let vals_mark = all.vals.len() as u64;
                let arena_mark = all.arena.len() as u64;
                let avail = MAX_RETAINED.wrapping_sub(all.retained);
                if row_base_bytes > avail {
                    all.vals.truncate(vals_mark as usize);
                    all.arena.truncate(arena_mark as usize);
                    return Err(Error::ResourceLimit);
                }
                let mut bytes = row_base_bytes;
                let mut data = 0u64;
                let mut slot = IntSortSlot {
                    sort_key: 0,
                    ord: n,
                    idx: n as u32,
                    null_rank: 0,
                };
                for j in 0..cols.len() as u64 {
                    let (col, affinity) = cols[j as usize];
                    if matches!(col, LocalCol::Rowid) {
                        if 32 > avail.wrapping_sub(bytes) {
                            all.vals.truncate(vals_mark as usize);
                            all.arena.truncate(arena_mark as usize);
                            return Err(Error::ResourceLimit);
                        }
                        bytes = bytes.wrapping_add(32);
                        if j == primary_proj {
                            slot = scalar_slot(t0, KEY_INT, encode_f64_order(rowid as f64), n);
                        }
                        all.vals.push(OrderCell {
                            tag: KEY_INT,
                            len: 0,
                            data: rowid as u64,
                        });
                        continue;
                    }
                    let v = f.val(payload, rowid, col, affinity)?;
                    let raw_span = match v {
                        Val::Text { off, len } => Some((off, len, true)),
                        Val::Blob { off, len } => Some((off, len, false)),
                        _ => None,
                    };
                    if let Some((off, len, is_text)) = raw_span {
                        let nb = len as u64;
                        let mult = col_mult[j as usize];
                        if nb > limit.wrapping_sub(data)
                            || 32 > avail.wrapping_sub(bytes)
                            || nb > avail.wrapping_sub(bytes).wrapping_sub(32) / mult
                        {
                            all.vals.truncate(vals_mark as usize);
                            all.arena.truncate(arena_mark as usize);
                            return Err(Error::ResourceLimit);
                        }
                        data = data.wrapping_add(nb);
                        bytes = bytes.wrapping_add(32u64.wrapping_add(nb.wrapping_mul(mult)));
                        let slice =
                            &payload[off as u64 as usize..(off as u64).wrapping_add(nb) as usize];
                        if j == primary_proj {
                            if is_text {
                                let (pref, _) = text_prefix_be(slice, t0.coll);
                                slot = scalar_slot(t0, KEY_TEXT, pref, n);
                            } else {
                                slot = scalar_slot(t0, KEY_BLOB, bytes_prefix_be(slice, nb), n);
                            }
                        }
                        let aoff = all.arena.len() as u64;
                        if nb > 0 {
                            all.arena.extend_from_slice(slice);
                        }
                        let tag: u8 = if is_text { KEY_TEXT } else { KEY_BLOB };
                        all.vals.push(OrderCell {
                            tag,
                            len: nb as u32,
                            data: aoff,
                        });
                    } else {
                        if 32 > avail.wrapping_sub(bytes) {
                            all.vals.truncate(vals_mark as usize);
                            all.arena.truncate(arena_mark as usize);
                            return Err(Error::ResourceLimit);
                        }
                        bytes = bytes.wrapping_add(32);
                        match v {
                            Val::Int(iv) => {
                                if j == primary_proj {
                                    slot = scalar_slot(t0, KEY_INT, encode_f64_order(iv as f64), n);
                                }
                                all.vals.push(OrderCell {
                                    tag: KEY_INT,
                                    len: 0,
                                    data: iv as u64,
                                });
                            }
                            Val::Real(rv) => {
                                if j == primary_proj {
                                    slot = if rv.is_nan() {
                                        scalar_slot(t0, KEY_NULL, 0, n)
                                    } else {
                                        scalar_slot(t0, KEY_REAL, encode_f64_order(rv), n)
                                    };
                                }
                                all.vals.push(OrderCell {
                                    tag: KEY_REAL,
                                    len: 0,
                                    data: rv.to_bits(),
                                });
                            }
                            _ => {
                                if j == primary_proj {
                                    slot = scalar_slot(t0, KEY_NULL, 0, n);
                                }
                                all.vals.push(OrderCell {
                                    tag: KEY_NULL,
                                    len: 0,
                                    data: 0,
                                });
                            }
                        }
                    }
                }
                all.retained = all.retained.wrapping_add(bytes);
                all.slots.push(slot);
            }
        }
    }
    Ok(true)
}

/// One borrowed walk of the filtered rows: each offers its keys to `h` under a
/// LIMIT, else joins `all`. `false`: a row only the generic path can serve.
pub fn fast_walk(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    plan: &TopkPlan,
    h: &mut FastHeap,
    all: &mut OrderRows,
) -> Result<bool, Error> {
    walk_fast_rows(p, q, t, plan, h, all)
}

#[inline]
pub fn compare_order_tail(
    terms: &[FastTerm],
    vals: &[OrderCell],
    arena: &[u8],
    width: u64,
    ai: u64,
    bi: u64,
) -> Ordering {
    let ba = ai * width;
    let bb = bi * width;
    for ti in 1..terms.len() as u64 {
        let term = terms[ti as usize];
        let pj = term.proj_idx as u64;
        let ord = compare_order_cell_term(
            term.nulls,
            term.desc,
            term.coll,
            vals[(ba + pj) as usize],
            vals[(bb + pj) as usize],
            arena,
        );
        if !matches!(ord, Ordering::Equal) {
            return ord;
        }
    }
    ai.cmp(&bi)
}

#[derive(Clone, Copy, Debug)]
pub struct FlatRowSortOrder<'a> {
    pub terms: &'a [FastTerm],
    pub vals: &'a [OrderCell],
    pub arena: &'a [u8],
    pub width: u16,
    pub p0: u16,
    pub desc0: bool,
    pub coll0: Collation,
}

impl RadixSortOrder for FlatRowSortOrder<'_> {
    #[inline]
    fn chunk40_0(&self, idx: u64, coll: Collation, depth: u64) -> (u64, u64) {
        order_cell_chunk40(
            self.vals[(idx * self.width as u64 + self.p0 as u64) as usize],
            self.arena,
            coll,
            depth,
        )
    }
    #[inline]
    fn cmp_term0_body(&self, ai: u64, bi: u64, pa: u64, pb: u64) -> Result<Ordering, Error> {
        Ok(apply_dir(
            self.desc0,
            compare_order_cell_with_prefix(
                self.vals[(ai * self.width as u64 + self.p0 as u64) as usize],
                self.vals[(bi * self.width as u64 + self.p0 as u64) as usize],
                self.arena,
                self.coll0,
                pa,
                pb,
            ),
        ))
    }
    #[inline]
    fn cmp_tail(&self, a: IntSortSlot, b: IntSortSlot) -> Result<Ordering, Error> {
        Ok(compare_order_tail(
            self.terms,
            self.vals,
            self.arena,
            self.width as u64,
            a.idx as u64,
            b.idx as u64,
        ))
    }
    #[inline]
    fn cmp_tie(&self, a: IntSortSlot, b: IntSortSlot) -> Ordering {
        a.idx.cmp(&b.idx)
    }
}

pub fn sort_order_rows(
    terms: &[FastTerm],
    vals: &[OrderCell],
    arena: &[u8],
    width: u64,
    slots: &mut Vec<IntSortSlot>,
) -> Result<(), Error> {
    if slots.len() < 2 {
        return Ok(());
    }
    let t0 = terms[0];
    // `walk_fast_rows` (is_all_any) enforces width <= 64, so both fit in u16.
    let ctx = FlatRowSortOrder {
        terms,
        vals,
        arena,
        width: width as u16,
        p0: t0.proj_idx as u64 as u16,
        desc0: t0.desc,
        coll0: t0.coll,
    };
    let opts = RadixSortOptions {
        desc0: t0.desc,
        coll0: t0.coll,
        single: terms.len() == 1,
        ords_nd: true,
    };
    let _ = sort_radix_entries(&ctx, opts, slots)?;
    Ok(())
}

/// Fetches the selected rows by rowid via borrowed local seeks and evaluates their
/// projections only now. `fast_walk` declines every overflowing row, so each
/// winner is local. Every value is owned before a byte is written.
pub fn fast_materialize(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    rowids: &[i64],
    start: u64,
    end: u64,
    key_retained: u64,
    mode: Run<'_>,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<(), Error> {
    let mut rec = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    let mut tmp = Bytes::new();
    let mut rows: Vec<OutRow> = Vec::new();
    let mut retained = key_retained;
    let mut i = start;
    while i < end {
        let rowid = rowids[i as usize];
        let LocalRow::Local(payload) = seek_local_rowid(p, t.root, rowid)? else {
            return Err(Error::Corrupt);
        };
        if q.need > 0 {
            rec_fill(payload, q.need, &mut rec)?;
        }
        tmp.clear();
        let row = RowView {
            table: t,
            payload,
            rowid,
            types: &rec.types,
            offsets: &rec.offs,
            aggs: &[],
            values: &[],
            sql: q.sql,
            wins: None,
            missing: false,
        };
        let mut orow = bare_row();
        orow.vals.reserve_exact(q.cols.len());
        let mut row_budget = retained;
        charge(&mut row_budget, orow.bytes)?;
        let mut data = 0u64;
        for col in q.cols.iter() {
            let (v, n) = eval_proj_col(q, &row, col.expr, &mut tmp, 1, &mut data, &mut orow.bytes)?;
            charge(&mut row_budget, 32 + n)?;
            orow.vals.push(owned_of(v, row.buf(q, &tmp)));
        }
        if matches!(mode.destination, Destination::Typed) {
            charge(&mut rel.retained, orow.bytes)?;
            rel.rows.push(orow);
        } else {
            rows.push(orow);
        }
        retained = row_budget;
        i += 1;
    }
    if mode.header && !rows.is_empty() {
        put_header(q, out)?;
    }
    for row in rows.iter() {
        render_row_vals(row, out)?;
    }
    Ok(())
}

/// The ordered scan's entry: `.None` means "not this shape, or a row the fast
/// decode cannot prove", and the caller runs the generic scan unchanged.
pub fn fast_topk(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    mode: Run<'_>,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Option<Outcome>, Error> {
    if !fast_topk_eligible(q, t) {
        return Ok(None);
    }
    let Some(base_need) = fast_scan_need(q) else {
        return Ok(None);
    };
    let Some(filter) = local_filter(q, t, q.filter) else {
        return Ok(None);
    };
    // Delegate singleton rowid ranges to the generic `scan_point` -> `seek_cell` probe so interior
    // sibling child pointers and landing-leaf cell extents match `fast_paths = false` (even when
    // unbounded `ORDER BY` or `LIMIT 1 OFFSET 1` skips `fast_materialize`'s re-seek).
    if filter.range.lo == filter.range.hi {
        return Ok(None);
    }
    // Same prefix as load_row's rec_fill(head, q.need): catches corrupt projected trailing fields even on filtered-out rows.
    let need = filter.need.max(base_need);
    let mut plan = TopkPlan {
        terms: Vec::new(),
        filter,
        need,
        cols: Vec::new(),
        mode: FastWalkMode::IntOnly,
    };
    let mut all_int_aff = true;
    for &o in q.order.iter() {
        let Some((col, affinity)) = local_expr(q, t, o.expr) else {
            return Ok(None);
        };
        let coll = expr_coll(q, o.expr);
        if matches!(coll, Collation::Unknown) {
            return Ok(None);
        }
        plan.need = plan.need.max(col.need());
        if !matches!(affinity, Affinity::Integer) {
            all_int_aff = false;
        }
        plan.terms.push(FastTerm {
            col,
            real: matches!(affinity, Affinity::Real),
            desc: o.desc,
            nulls: o.nulls,
            coll,
            proj_idx: -1,
        });
    }
    let cap: u64 = match q.limit {
        Some(limit) => {
            if limit == 0 || limit > FAST_TOPK_MAX || q.offset > FAST_TOPK_MAX - limit {
                return Ok(None);
            }
            plan.mode = if all_int_aff {
                FastWalkMode::IntOnly
            } else {
                FastWalkMode::General
            };
            limit + q.offset
        }
        None => {
            for c in q.cols.iter() {
                let Some((col, affinity)) = local_expr(q, t, c.expr) else {
                    return Ok(None);
                };
                plan.need = plan.need.max(col.need());
                plan.cols.push((col, affinity));
            }
            if plan.terms.len() == 1 && all_int_aff {
                plan.mode = FastWalkMode::IntOnly;
            } else {
                // Reuse projected `OrderRows.vals` entries directly so unbounded
                // TEXT/BLOB/REAL and multi-key orders never duplicate key bytes.
                for item in plan.terms.iter_mut() {
                    let term = *item;
                    let mut found = -1i32;
                    for j in 0..plan.cols.len() as u64 {
                        let (pc, paff) = plan.cols[j as usize];
                        if pc == term.col && matches!(paff, Affinity::Real) == term.real {
                            found = j as i32;
                            break;
                        }
                    }
                    if found < 0 {
                        return Ok(None);
                    }
                    item.proj_idx = found;
                }
                plan.mode = FastWalkMode::General;
            }
            0
        }
    };
    if plan.need > LOCAL_FIELDS {
        return Ok(None);
    }
    let mut h = fast_heap_new(cap, plan.terms.len() as u64);
    let mut all = OrderRows {
        width: plan.cols.len() as u64,
        vals: Vec::new(),
        arena: Vec::new(),
        slots: Vec::new(),
        pos: 0,
        end: 0,
        retained: 0,
    };
    if !fast_walk(p, q, t, &plan, &mut h, &mut all)? {
        return Ok(None);
    }
    let access = plan.filter.access();
    let Some(limit) = q.limit else {
        let n = all.slots.len() as u64;
        if matches!(plan.mode, FastWalkMode::IntOnly) {
            let _ = sort_slots(&mut all.slots);
        } else {
            {
                let width = all.width;
                sort_order_rows(&plan.terms, &all.vals, &all.arena, width, &mut all.slots)
            }?;
        }
        let shown = deliver_flat(q, mode, all, rel, out)?;
        return Ok(Some(Outcome {
            rows: shown,
            plan: access,
            peak_rows: n,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            used_outer: false,
            used_non_trig_outer: false,
            ran: false,
        }));
    };
    h.sort_asc(&plan.terms, matches!(plan.mode, FastWalkMode::IntOnly));
    let n = h.len;
    let start: u64 = if q.offset < n { q.offset } else { n };
    let mut end = n;
    if limit < n - start {
        end = start + limit;
    }
    // Release sort-only heap storage before materializing winners while carrying
    // the heap's key charge into the shared MAX_RETAINED budget.
    let key_retained: u64 = h.orig_key_bytes + h.len * h.k * 32;
    h.arena = Bytes::new();
    h.keys = Vec::new();
    h.ords = Vec::new();
    h.live_bytes = 0;
    h.orig_key_bytes = 0;
    h.retained = 0;
    fast_materialize(p, q, t, &h.rowids, start, end, key_retained, mode, rel, out)?;
    Ok(Some(Outcome {
        rows: end - start,
        plan: access,
        peak_rows: n,
        changes: 0,
        total_changes: 0,
        last_insert_rowid: 0,
        used_outer: false,
        used_non_trig_outer: false,
        ran: false,
    }))
}
