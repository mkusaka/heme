pub mod bind;
pub mod row_set;
pub use bind::*;
pub use row_set::*;

use crate::*;

/// Uncorrelated membership, correlated self-key membership and the safe
/// equi-correlated subset share a statement-local lookup. NULL in a set only
/// affects IN; EXISTS and the self-key boolean test are Boolean.
#[derive(Clone, Copy, Debug)]
pub enum TestKind {
    In(bool),
    SelfIn(bool),
    Exists(bool),
    Scalar(Val, u64),
    /// Inline row-value comparison: `lhs[0..w]` op `rhs[0..w]` in `q.args`.
    RowListCmp(u8),
    /// Inline row-value `[NOT] BETWEEN`: `a`, `lo`, `hi` in `q.args`.
    RowListBetween(bool),
    /// Inline row-value `[NOT] IN ((...), ...)`: `probe[0..w]` then `rows` tuples.
    RowListIn(bool, u32),
    /// Row-value simple `CASE (a...) WHEN (w...) THEN t ... ELSE e END`.
    RowCase(u32),
    /// Uncorrelated row-value comparison against a subquery row (`op`, `swapped`).
    RowSubCmp(u8, bool),
    /// Uncorrelated row-value `[NOT] IN` against a subquery relation.
    RowSubIn(bool),
    /// Uncorrelated subquery row `[NOT] BETWEEN (lo...) AND (hi...)`.
    RowSubBetween(bool),
    /// Uncorrelated subquery row `CASE (SELECT ...) WHEN (w...) THEN t ... ELSE e END`.
    RowSubCase(u32),
    /// Correlated single-key equi-joined multi-column scalar subquery (`op`, `swapped`, `offset`).
    RowScalar(u8, bool, u64),
    /// Held 0-or-1 row from LHS subquery of a `(SELECT ...) OP/IN (SELECT ...)` pair.
    RowHold,
    /// Runtime error from an uncorrelated scalar subquery deferred until evaluated.
    DeferredErr(Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCoercion {
    Direct,
    Number,
    Text,
}

#[derive(Clone, Copy, Debug)]
pub enum RowAffMode {
    Side,
    Combined,
}

/// SQLite distinguishes value evaluation from conditional jump evaluation for
/// `BETWEEN` (eager upper bound in value context; skip on FALSE or matching NULL
/// in conditional context).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BetweenMode {
    Value,
    CondTrue,
    CondFalse,
}

/// Three-state explicit collation separating `EP_Collate` from a concrete sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExprCollate {
    None,
    Unspecified,
    Seq(Collation),
}

/// Natural storage category used to combine compound/VALUES column affinities.
/// `CastNum` marks an uncollated numeric `CAST`, which SQLite lowers to `NUMERIC`
/// when it appears on the leftmost arm of a compound or multi-row `VALUES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColAffKind {
    Unknown,
    AnyNull,
    Text,
    Num,
    CastNum,
    Blob,
}

/// How a multi-row `VALUES` clause partitioned under SQLite's greedy plain-run
/// merging (`SCAN k-ROW VALUES CLAUSE`, `k >= 2`): `SingleRun` merges every row,
/// `MultiArm` leaves multiple arms ending in a single constant row, and
/// `MultiArmTailRun` leaves multiple arms ending in a merged plain run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValuesShape {
    None,
    SingleRun,
    MultiArm,
    MultiArmTailRun,
}

#[derive(Clone, Copy, Debug)]
pub struct SetTest {
    pub probe: ExprId,
    pub id: u32,
    pub kind: TestKind,
}

/// A set for strictly INTEGER membership subqueries (IN / SelfIn / Exists):
/// a bitset over `min..=min + span` when that is no larger than the table,
/// else open addressing. `occ` stores 0 (empty) or 1 (occupied) so every
/// `i64` including `MIN`/`MAX` fits without a sentinel value.
#[derive(Clone, Debug)]
pub struct IntSet {
    pub bits: Vec<u64>,
    pub min: i64,
    pub span: u64,
    pub keys: Vec<i64>,
    pub occ: Vec<u8>,
    pub mask: u64,
    pub len: u64,
    pub active: bool,
    pub hash_key: SipKey,
}

/// High-bit tag in `Membership.index` values pointing into `Membership.errs`.
pub const SET_ERR_BIT: u64 = 1 << 63;

#[derive(Clone, Copy, Debug)]
pub struct SetRowErr {
    pub row: u64,
    pub err: Error,
    pub skippable: bool,
}

#[derive(Clone, Debug)]
pub struct Membership {
    pub keys: Vec<Val>,
    pub payload: Vec<Val>,
    pub payload_json: Vec<bool>,
    pub errs: Vec<Error>,
    pub row_errs: Vec<SetRowErr>,
    pub poison_keys: Vec<Val>,
    pub poison_errs: Vec<Error>,
    pub index: SecureMap<Vec<u8>, u64>,
    pub int_set: IntSet,
    pub has_null: bool,
    pub aff: Affinity,
    pub coll: Collation,
    pub coll_explicit: bool,
    pub inner_first: bool,
    pub probe_mode: KeyCoercion,
    pub width: u32,
    pub probe_first: u32,
    pub deferred_args: u32,
    pub cols_aff: Vec<Affinity>,
    pub cols_coll: Vec<Collation>,
    pub cols_explicit: Vec<bool>,
    pub compound_rhs: bool,
    pub between_mode: BetweenMode,
    pub null_rows: Vec<u32>,
    pub hash_key: SipKey,
}

pub fn coercion(aff: Affinity, other: Affinity) -> KeyCoercion {
    if numeric_affinity(aff) || numeric_affinity(other) {
        return KeyCoercion::Number;
    }
    if (matches!(aff, Affinity::None) && matches!(other, Affinity::Text))
        || (matches!(aff, Affinity::Text) && matches!(other, Affinity::None))
    {
        return KeyCoercion::Text;
    }
    KeyCoercion::Direct
}

pub fn set_key_append(v: Val, mode: KeyCoercion, coll: Collation, buf: Buf<'_>, bytes: &mut Bytes) {
    if matches!(mode, KeyCoercion::Number)
        && is_text(v)
        && let Some(n) = parse_numeric(val_bytes(v, buf), true)
    {
        push_key(n, buf, bytes);
        return;
    }
    if matches!(mode, KeyCoercion::Text) && is_num(v) {
        // Render the number, encode its key after it, then slide the key down.
        let start = bytes.len() as u64;
        push_val(v, buf, bytes);
        let n: u64 = bytes.len() as u64 - start;
        append_key_within(true, start, n, coll, bytes);
        let key: u64 = bytes.len() as u64 - start - n;
        copy_within(bytes, start, start + n, key);
        bytes.truncate((start + key) as usize);
        return;
    }
    append_key(v, buf, coll, bytes);
}

pub fn set_key(v: Val, mode: KeyCoercion, coll: Collation, buf: Buf<'_>, bytes: &mut Bytes) {
    bytes.clear();
    set_key_append(v, mode, coll, buf, bytes);
}

/// The widest span a bitset covers: 65,536 integers in 8 KiB.
pub const INT_SET_SPAN_MAX: u64 = 65_535;

#[inline]
pub fn int_set_has(s: &IntSet, key: i64) -> bool {
    if s.len == 0 {
        return false;
    }
    if !s.bits.is_empty() {
        let d = (key as u64).wrapping_sub(s.min as u64);
        return d <= s.span && (s.bits[(d >> 6) as usize] >> (d & 63)) & 1 != 0;
    }
    let mut slot: u64 = s.hash_key.hash13_le(key as u64, 8) & s.mask;
    loop {
        if s.occ[slot as usize] == 0 {
            return false;
        }
        if s.keys[slot as usize] == key {
            return true;
        }
        slot = (slot + 1) & s.mask;
    }
}

/// The exact INTEGER an equality probe can meet in an all-INTEGER key set, with
/// numeric TEXT parsed only when the comparison applies numeric affinity.
#[inline]
pub fn int_probe_key(v: Val, numeric: bool, buf: Buf<'_>) -> Option<i64> {
    match v {
        Val::Null => None,
        Val::Int(x) => Some(x),
        Val::Real(f) => bound_seek(RowidBound::Real(f)),
        _ => {
            if !numeric || !is_text(v) {
                return None;
            }
            match parse_numeric(val_bytes(v, buf), true) {
                Some(Val::Int(x)) => Some(x),
                Some(Val::Real(f)) => bound_seek(RowidBound::Real(f)),
                _ => None,
            }
        }
    }
}

pub fn try_build_int_set_with_key(
    keys: &[Val],
    hash_key: SipKey,
    has_null: &mut bool,
    retained: &mut u64,
) -> Option<IntSet> {
    let n = keys.len() as u64;
    if n >= u32::MAX as u64 {
        return None;
    }
    let mut count: u64 = 0;
    let mut lo = i64::MAX;
    let mut hi = i64::MIN;
    for i in 0..n {
        match keys[i as usize] {
            Val::Null => {
                *has_null = true;
            }
            Val::Int(x) => {
                count += 1;
                lo = lo.min(x);
                hi = hi.max(x);
            }
            _ => return None,
        }
    }
    if count == 0 {
        return Some(IntSet {
            active: true,
            hash_key,
            bits: Vec::new(),
            min: 0,
            span: 0,
            keys: Vec::new(),
            occ: Vec::new(),
            mask: 0,
            len: 0,
        });
    }
    let mut cap: u64 = 16;
    let target: u64 = count * 2;
    while cap < target && cap < (1 << 30) {
        cap *= 2;
    }
    // Wrapping keeps `hi - lo` exact across the sign boundary.
    let span = (hi as u64).wrapping_sub(lo as u64);
    if span <= INT_SET_SPAN_MAX && ((span >> 6) + 1) * 8 <= cap * 9 {
        let words = (span >> 6) + 1;
        if charge(retained, words * 8).is_err() {
            return None;
        }
        let mut out = IntSet {
            bits: vec![0; words as usize],
            min: lo,
            span,
            active: true,
            hash_key,
            keys: Vec::new(),
            occ: Vec::new(),
            mask: 0,
            len: 0,
        };
        for i in 0..n {
            if let Val::Int(x) = keys[i as usize] {
                let d = (x as u64).wrapping_sub(lo as u64);
                let bit = 1u64 << (d & 63);
                if out.bits[(d >> 6) as usize] & bit == 0 {
                    out.len += 1;
                }
                out.bits[(d >> 6) as usize] |= bit;
            }
        }
        return Some(out);
    }
    if cap <= count {
        return None;
    }
    // A table that would break the budget yields to the generic key index.
    if charge(retained, cap * 9).is_err() {
        return None;
    }
    let mut out = IntSet {
        keys: vec![0; cap as usize],
        occ: vec![0; cap as usize],
        mask: cap - 1,
        len: 0,
        active: true,
        hash_key,
        bits: Vec::new(),
        min: 0,
        span: 0,
    };
    for i in 0..n {
        if let Val::Int(x) = keys[i as usize] {
            let mut slot: u64 = hash_key.hash13_le(x as u64, 8) & out.mask;
            loop {
                if out.occ[slot as usize] == 0 {
                    out.occ[slot as usize] = 1;
                    out.keys[slot as usize] = x;
                    out.len += 1;
                    break;
                }
                if out.keys[slot as usize] == x {
                    break;
                }
                slot = (slot + 1) & out.mask;
            }
        }
    }
    Some(out)
}

pub fn index_set(
    f: ExprFacts,
    lookup: SetTest,
    lits: &[u8],
    set: &mut Membership,
    retained: &mut u64,
) -> Result<(), Error> {
    // A self-key membership compares its outer key with the inner projection.
    // A differing lifted where-collation can only meet at BINARY, which keeps
    // the selected inner rows exact under SQLite's membership rule.
    let outer_coll = if f.ep_collate {
        f.explicit.unwrap_or(Collation::Binary)
    } else if set.coll_explicit {
        f.explicit.unwrap_or(set.coll)
    } else {
        f.explicit.unwrap_or_else(|| f.declared.unwrap_or(set.coll))
    };
    let where_coll = if set.inner_first {
        set.coll
    } else {
        outer_coll
    };
    let coll = if matches!(lookup.kind, TestKind::SelfIn(_)) && where_coll != outer_coll {
        Collation::Binary
    } else {
        where_coll
    };
    let is_scalar = matches!(lookup.kind, TestKind::Scalar(..) | TestKind::RowScalar(..));
    let has_deferred_errs = !set.poison_keys.is_empty() || !set.row_errs.is_empty();
    if is_scalar {
        // Grouping by the inner key is legal only when its equality
        // classes coincide with the equality used by the correlation.
        if coll != set.coll
            || (f.aff != set.aff && !(numeric_affinity(f.aff) && numeric_affinity(set.aff)))
        {
            return Err(Error::Unsupported);
        }
    } else if matches!(lookup.kind, TestKind::SelfIn(_)) && has_deferred_errs && coll != where_coll
    {
        // Narrowing `coll` to BINARY could hide a deferred ORDER BY / filter error
        // on an inner row that matched the correlation WHERE under `where_coll`.
        return Err(Error::Unsupported);
    }
    set.coll = coll;
    set.probe_mode = coercion(f.aff, set.aff);
    let key_mode = coercion(set.aff, f.aff);
    if !is_scalar
        && !has_deferred_errs
        && matches!(coll, Collation::Binary)
        && !matches!(key_mode, KeyCoercion::Text)
        && !matches!(set.probe_mode, KeyCoercion::Text)
    {
        let mut null_seen = set.has_null;
        if let Some(iset) =
            try_build_int_set_with_key(&set.keys, set.hash_key, &mut null_seen, retained)
        {
            set.has_null = null_seen;
            set.int_set = iset;
            set.keys.clear();
            return Ok(());
        }
    }
    if set.index.len() != 0 {
        return Err(Error::Corrupt);
    }
    set.index = SecureMap::with_key(set.hash_key);
    let buf = Buf {
        row: b"",
        lits,
        agg: b"",
    };
    let mut bytes = Bytes::new();
    // A scalar OFFSET is per outer equality class. The first entry for
    // each key uses the payload length as a miss until its offset is met.
    let skip = match lookup.kind {
        TestKind::Scalar(_, n) | TestKind::RowScalar(_, _, n) => n,
        _ => 0,
    };
    let mut pending: Vec<u64> = Vec::new();
    for p in 0..set.poison_keys.len() as u64 {
        let v = set.poison_keys[p as usize];
        if matches!(v, Val::Null) {
            continue;
        }
        set_key(v, key_mode, coll, buf, &mut bytes);
        if set
            .index
            .index_of_slice_opt(&bytes)
            .ok_or(NotFound {})
            .is_ok()
        {
            continue;
        }
        charge(retained, bytes.len() as u64 + 80)?;
        let ei = set.errs.len() as u64;
        set.errs.push(set.poison_errs[p as usize]);
        if skip != 0 {
            charge(retained, 8)?;
            pending.push(0);
        }
        set.index.insert(own_bytes(&bytes), SET_ERR_BIT | ei);
    }
    set.poison_keys.clear();
    set.poison_errs.clear();
    let mut ei_cur: u64 = 0;
    for i in 0..set.keys.len() as u64 {
        let rerr = if ei_cur < set.row_errs.len() as u64 && set.row_errs[ei_cur as usize].row == i {
            let re = set.row_errs[ei_cur as usize];
            ei_cur += 1;
            Some(re)
        } else {
            None
        };
        let v = set.keys[i as usize];
        if matches!(v, Val::Null) {
            set.has_null = true;
            continue;
        }
        set_key(v, key_mode, coll, buf, &mut bytes);
        if let Ok(at) = set.index.index_of_slice_opt(&bytes).ok_or(NotFound {}) {
            if skip != 0 && pending[at as usize] != 0 {
                if let Some(re) = rerr
                    && !re.skippable
                {
                    charge(retained, 16)?;
                    let ei = set.errs.len() as u64;
                    set.errs.push(re.err);
                    pending[at as usize] = 0;
                    let values = &mut set.index.values;
                    values[at as usize] = SET_ERR_BIT | ei;
                } else {
                    pending[at as usize] -= 1;
                    if pending[at as usize] == 0 {
                        let values = &mut set.index.values;
                        if values[at as usize] != set.payload.len() as u64 {
                            return Err(Error::Corrupt);
                        }
                        if let Some(re) = rerr {
                            charge(retained, 16)?;
                            let ei = set.errs.len() as u64;
                            set.errs.push(re.err);
                            values[at as usize] = SET_ERR_BIT | ei;
                        } else {
                            values[at as usize] = i;
                        }
                    }
                }
            } else if skip == 0
                && matches!(lookup.kind, TestKind::SelfIn(_))
                && let Some(re) = rerr
                && !re.skippable
                && set.index.values[at as usize] < SET_ERR_BIT
            {
                charge(retained, 16)?;
                let ei = set.errs.len() as u64;
                set.errs.push(re.err);
                let values = &mut set.index.values;
                values[at as usize] = SET_ERR_BIT | ei;
            }
        } else {
            charge(retained, bytes.len() as u64 + 64)?;
            if let Some(re) = rerr
                && (skip == 0 || !re.skippable)
            {
                charge(retained, 16)?;
                let ei = set.errs.len() as u64;
                set.errs.push(re.err);
                if skip != 0 {
                    charge(retained, 8)?;
                    pending.push(0);
                }
                set.index.insert(own_bytes(&bytes), SET_ERR_BIT | ei);
            } else if skip == 0 {
                set.index.insert(own_bytes(&bytes), i);
            } else {
                charge(retained, 8)?;
                pending.push(skip);
                {
                    let v = set.payload.len() as u64;
                    set.index.insert(own_bytes(&bytes), v)
                };
            }
        }
    }
    set.keys.clear();
    set.row_errs.clear();
    Ok(())
}

/// Looks up a probe whose TEXT or BLOB bytes live at `tmp[lo..lo + n]`, encoding
/// its key after `mark` without copying the probe out of scratch.
pub fn lookup_tmp_bytes(
    set: &Membership,
    lo: u64,
    n: u64,
    is_txt: bool,
    mark: u64,
    tmp: &mut Bytes,
) -> Option<u64> {
    let parsed = if is_txt && matches!(set.probe_mode, KeyCoercion::Number) {
        parse_numeric(&tmp[lo as usize..(lo + n) as usize], true)
    } else {
        None
    };
    if let Some(num) = parsed {
        push_key(
            num,
            Buf {
                row: b"",
                lits: b"",
                agg: b"",
            },
            tmp,
        );
    } else {
        append_key_within(is_txt, lo, n, set.coll, tmp);
    }
    set.index
        .index_of_slice_opt(&tmp[mark as usize..])
        .ok_or(NotFound {})
        .ok()
}

/// Probes `set.index` for `v` (returning `.None` for `NULL`), routing
/// scratch-backed TEXT/BLOB values through `lookup_tmp_bytes` and restoring
/// `tmp` to its entry length.
pub fn lookup_set_index(
    set: &Membership,
    v: Val,
    row_bytes: &[u8],
    lits: &[u8],
    tmp: &mut Bytes,
) -> Option<u64> {
    if matches!(v, Val::Null) {
        return None;
    }
    let mark = tmp.len() as u64;
    let pos = match v {
        Val::AggText { off, len } | Val::JsonText { off, len } => {
            lookup_tmp_bytes(set, off as u64, len as u64, true, mark, tmp)
        }
        Val::AggBlob { off, len } => {
            lookup_tmp_bytes(set, off as u64, len as u64, false, mark, tmp)
        }
        _ => {
            set_key_append(
                v,
                set.probe_mode,
                set.coll,
                Buf {
                    row: row_bytes,
                    lits,
                    agg: b"",
                },
                tmp,
            );
            set.index
                .index_of_slice_opt(&tmp[mark as usize..])
                .ok_or(NotFound {})
                .ok()
        }
    };
    tmp.truncate(mark as usize);
    pos
}

/// Decodes a `set.index` slot value, failing with the recorded `SET_ERR_BIT`
/// error or `Error.Corrupt` when its error index is out of bounds.
pub fn set_index_entry(set: &Membership, pos: u64) -> Result<u64, Error> {
    let at = set.index.values[pos as usize];
    if at >= SET_ERR_BIT {
        let ei: u64 = at - SET_ERR_BIT;
        if ei < set.errs.len() as u64 {
            return Err(set.errs[ei as usize]);
        }
        return Err(Error::Corrupt);
    }
    Ok(at)
}

/// Probes `set.index` for a `RowScalar` key and returns the matching payload
/// row index when present and in bounds for `set.width`.
pub fn lookup_row_scalar(
    set: &Membership,
    kv: Val,
    row_bytes: &[u8],
    lits: &[u8],
    tmp: &mut Bytes,
) -> Result<Option<u64>, Error> {
    let Some(i) = lookup_set_index(set, kv, row_bytes, lits, tmp) else {
        return Ok(None);
    };
    let at: u64 = set_index_entry(set, i)?;
    let width = set.width as u64;
    if width > 0 && at < set.payload.len() as u64 / width {
        Ok(Some(at))
    } else {
        Ok(None)
    }
}

/// Where an integer set holds probe `v`: presence only, at position 0.
#[inline]
pub fn int_set_pos(set: &Membership, v: Val, buf: Buf<'_>) -> Option<u64> {
    let Some(k) = int_probe_key(v, matches!(set.probe_mode, KeyCoercion::Number), buf) else {
        return None;
    };
    if int_set_has(&set.int_set, k) {
        Some(0)
    } else {
        None
    }
}

pub fn eval_set(
    q: &Query,
    row: &RowView<'_>,
    lookup: SetTest,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    if let TestKind::DeferredErr(err) = lookup.kind {
        return Err(err);
    }
    let set = &q.sets[lookup.id as usize];
    if !matches!(
        lookup.kind,
        TestKind::In(_) | TestKind::SelfIn(_) | TestKind::Exists(_) | TestKind::Scalar(..)
    ) {
        return eval_row_set(q, row, set, lookup, tmp);
    }
    let v = eval_expr(q, row, lookup.probe, tmp)?;
    let pos = if set.int_set.active {
        int_set_pos(set, v, row.buf(q, tmp))
    } else {
        lookup_set_index(set, v, row.payload, &q.lits, tmp)
    };
    if matches!(lookup.kind, TestKind::Scalar(..) | TestKind::SelfIn(_))
        && let Some(i) = pos
        && !set.int_set.active
    {
        let at: u64 = set_index_entry(set, i)?;
        if matches!(lookup.kind, TestKind::Scalar(..))
            && at < set.payload_json.len() as u64
            && set.payload_json[at as usize]
            && at < set.payload.len() as u64
            && let Val::LitText { off, len } = set.payload[at as usize]
        {
            return computed_json(
                &(&q.lits)[off as u64 as usize..(off as u64 + len as u64) as usize],
                tmp,
            );
        }
    }
    Ok(set_truth(set, lookup.kind, v, pos))
}

/// The value of a membership test whose probe `v` the set holds at `pos`.
#[inline]
pub fn set_truth(set: &Membership, kind: TestKind, v: Val, pos: Option<u64>) -> Val {
    let count: u64 = if set.int_set.active {
        set.int_set.len
    } else {
        set.index.len()
    };
    match kind {
        TestKind::Exists(negated) | TestKind::SelfIn(negated) => {
            truth_int(pos.is_some() != negated)
        }
        TestKind::Scalar(fallback, _) => {
            if let Some(i) = pos {
                let at = set.index.values[i as usize];
                if at < set.payload.len() as u64 {
                    return set.payload[at as usize];
                }
            }
            fallback
        }
        TestKind::In(negated) => {
            if pos.is_some() {
                return truth_int(!negated);
            }
            if set.has_null || (matches!(v, Val::Null) && count > 0) {
                return Val::Null;
            }
            truth_int(negated)
        }
        _ => Val::Null,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Correlation {
    pub comparison: ExprId,
    pub outer: ExprId,
    pub inner: ExprId,
    pub inner_first: bool,
    pub kind: TestKind,
}

#[derive(Debug)]
pub struct InnerSourceCols {
    pub loaded: bool,
    pub ok: bool,
    pub table_idx: Option<u64>,
    pub derived: Vec<ColSpec>,
}

pub fn parent_matches_qualifier(parent: &Query, outside: &str) -> bool {
    for source in parent.sources.iter() {
        if qualifier_matches(source, outside) {
            return true;
        }
    }
    false
}

pub fn inner_source_has_col(
    p: &mut Pager,
    child: &Query,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    cache: &mut InnerSourceCols,
    name: &str,
) -> bool {
    if !cache.loaded {
        cache.loaded = true;
        if let Some((ti, dc, _)) = inspect_child_source(p, child, s, env, depth) {
            cache.ok = true;
            cache.table_idx = ti;
            cache.derived = dc;
        }
    }
    if !cache.ok {
        return false;
    }
    match resolve_single_source_col(child, s, cache.table_idx, &cache.derived, name, None, false) {
        Ok(hit) => hit,
        Err(_) => false,
    }
}

pub fn find_correlation(
    p: &mut Pager,
    parent: &Query,
    child: &Query,
    s: &Schema,
    env: &mut Scope<'_>,
    sub_depth: u64,
    inner_cols: &mut InnerSourceCols,
    e: ExprId,
    depth: u32,
) -> Option<Correlation> {
    if depth >= MAX_EXPR_DEPTH {
        return None;
    }
    let kind = child.exprs[e.raw as usize].kind;
    if let ExprKind::And(a, b) = kind {
        if let Some(c) = find_correlation(
            p,
            parent,
            child,
            s,
            env,
            sub_depth,
            inner_cols,
            a,
            depth + 1,
        ) {
            return Some(c);
        }
        return find_correlation(
            p,
            parent,
            child,
            s,
            env,
            sub_depth,
            inner_cols,
            b,
            depth + 1,
        );
    }
    let ExprKind::Bin(op) = kind else {
        return None;
    };
    if op.op != CMP_EQ {
        return None;
    }
    let a = child.exprs[op.lhs.raw as usize];
    let b = child.exprs[op.rhs.raw as usize];
    let ExprKind::Name(na) = a.kind else {
        return None;
    };
    let ExprKind::Name(nb) = b.kind else {
        return None;
    };
    if a.collate.is_some() || b.collate.is_some() {
        return None;
    }
    let inner_first: bool;
    let outside: Str;
    let mut unqual_span: Option<StrSpan> = None;
    match (a.qualifier, b.qualifier) {
        (Some(qa), Some(qb)) => {
            let first = span_str(&child.lits, qa);
            let second = span_str(&child.lits, qb);
            inner_first = qualifier_matches(&child.sources[0], &first);
            if qualifier_matches(&child.sources[0], &second) == inner_first {
                return None;
            }
            outside = if inner_first { second } else { first };
        }
        (None, Some(qb)) => {
            if a.in_main {
                return None;
            }
            outside = span_str(&child.lits, qb);
            if qualifier_matches(&child.sources[0], &outside) {
                return None;
            }
            inner_first = true;
            unqual_span = Some(na);
        }
        (Some(qa), None) => {
            if b.in_main {
                return None;
            }
            outside = span_str(&child.lits, qa);
            if qualifier_matches(&child.sources[0], &outside) {
                return None;
            }
            inner_first = false;
            unqual_span = Some(nb);
        }
        (None, None) => return None,
    }
    if !parent_matches_qualifier(parent, &outside) {
        return None;
    }
    if let Some(us) = unqual_span {
        let iname = span_str(&child.lits, us);
        if !inner_source_has_col(p, child, s, env, sub_depth, inner_cols, &iname) {
            return None;
        }
    }
    Some(Correlation {
        comparison: e,
        inner: if inner_first { op.lhs } else { op.rhs },
        outer: if inner_first { op.rhs } else { op.lhs },
        inner_first,
        kind: TestKind::Exists(false),
    })
}

pub fn same_inner_col(child: &Query, proj_id: ExprId, inner_id: ExprId) -> bool {
    let proj = child.exprs[proj_id.raw as usize];
    let inner = child.exprs[inner_id.raw as usize];
    if proj.collate.is_some() || inner.collate.is_some() {
        return false;
    }
    let ExprKind::Name(ps) = proj.kind else {
        return false;
    };
    let ExprKind::Name(ispan) = inner.kind else {
        return false;
    };
    if !name_eq(&span_str(&child.lits, ps), &span_str(&child.lits, ispan)) {
        return false;
    }
    if let Some(pq) = proj.qualifier
        && !qualifier_matches(&child.sources[0], &span_str(&child.lits, pq))
    {
        return false;
    }
    true
}

pub fn same_outer_col(parent: &Query, lhs_id: ExprId, child: &Query, outer_id: ExprId) -> bool {
    let lhs = parent.exprs[lhs_id.raw as usize];
    let outer = child.exprs[outer_id.raw as usize];
    if lhs.collate.is_some() || outer.collate.is_some() {
        return false;
    }
    let ExprKind::Name(ls) = lhs.kind else {
        return false;
    };
    let ExprKind::Name(os) = outer.kind else {
        return false;
    };
    let Some(oq) = outer.qualifier else {
        return false;
    };
    if !name_eq(&span_str(&parent.lits, ls), &span_str(&child.lits, os)) {
        return false;
    }
    let out_qual = span_str(&child.lits, oq);
    if let Some(lq) = lhs.qualifier {
        return name_eq(&span_str(&parent.lits, lq), &out_qual);
    }
    parent.sources.len() == 1 && qualifier_matches(&parent.sources[0], &out_qual)
}

pub fn trigger_outer_covers_parent_refs(parent: &Query, child: &Query, outer: &OuterScope) -> bool {
    for &node in child.exprs.iter() {
        if let ExprKind::Name(nspan) = node.kind
            && let Some(qa) = node.qualifier
        {
            let qname = span_str(&child.lits, qa);
            let in_child = 'find_1: {
                for cs in child.sources.iter() {
                    if qualifier_matches(cs, &qname) {
                        break 'find_1 true;
                    }
                }
                false
            };
            if !in_child {
                let in_parent = 'find_2: {
                    for ps in parent.sources.iter() {
                        if qualifier_matches(ps, &qname) {
                            break 'find_2 true;
                        }
                    }
                    false
                };
                if in_parent {
                    let name = span_str(&child.lits, nspan);
                    if node.in_main
                        || !outer_qual_matches(outer, &qname)
                        || !outer_has_name(outer, &name)
                    {
                        return false;
                    }
                }
            }
        }
    }
    true
}

pub fn references_outer(parent: &Query, child: &Query) -> bool {
    for &node in child.exprs.iter() {
        if matches!(node.kind, ExprKind::Name(_))
            && let Some(qa) = node.qualifier
        {
            let qname = span_str(&child.lits, qa);
            let in_child = 'find_3: {
                for cs in child.sources.iter() {
                    if qualifier_matches(cs, &qname) {
                        break 'find_3 true;
                    }
                }
                false
            };
            if !in_child {
                for ps in parent.sources.iter() {
                    if qualifier_matches(ps, &qname) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Lift one equi-correlation (qualified outer column, qualified or inner-owned
/// unqualified inner column) from the inner WHERE. EXISTS becomes a set lookup.
/// A single aggregate becomes a GROUP BY with the correct empty-set fallback;
/// a single non-aggregate projection retains the first row per key.
pub fn decorrelate(
    p: &mut Pager,
    q: &mut Query,
    probe: ExprId,
    how: SubqueryKind,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    child: &mut Query,
) -> Option<Correlation> {
    let row_sub = find_sub_by_probe(q, probe);
    let mut is_row_scalar = false;
    let mut is_row_any = false;
    let mut want_cols: u64 = 0;
    let mut row_op: u8 = 0;
    let mut row_swapped = false;
    let mut is_row_pair_single = false;
    if let Some(si) = row_sub {
        let sub = &q.subqueries[si as usize];
        if sub.row_pair == 1 || (sub.row_pair == 2 && sub.row_op != 0) {
            is_row_pair_single = true;
            is_row_any = true;
        } else if sub.row_pair == 2 {
            return None;
        } else if sub.row_count >= 2 {
            is_row_any = true;
            if sub.row_op != 0 {
                is_row_scalar = true;
                want_cols = sub.row_count as u64;
                row_op = sub.row_op;
                row_swapped = sub.row_swapped;
            } else {
                return None;
            }
        }
    }
    if is_row_pair_single {
        clamp_single_row(child);
        return None;
    }
    let scalar_like = matches!(how, SubqueryKind::ScalarValue) || is_row_scalar;
    let cap_single = is_row_scalar && child.limit != Some(0);
    if child.offset != 0 && (!scalar_like || !child.agg_args.is_empty() || child.distinct) {
        if cap_single {
            clamp_single_row(child);
        }
        return None;
    }
    if ((matches!(how, SubqueryKind::Exists) || scalar_like) && child.bad_limit_zero)
        || !child.arms.is_empty()
        || child.sources.len() != 1
        || !child.group_by.is_empty()
        || child.having.is_some()
        || has_win(child)
    {
        if cap_single {
            clamp_single_row(child);
        }
        return None;
    }
    let Some(filter) = child.filter else {
        if cap_single {
            clamp_single_row(child);
        }
        return None;
    };
    let mut inner_cols = InnerSourceCols {
        loaded: false,
        ok: false,
        table_idx: None,
        derived: Vec::new(),
    };
    let Some(c) = find_correlation(p, q, child, s, env, depth, &mut inner_cols, filter, 0) else {
        if cap_single {
            clamp_single_row(child);
        }
        return None;
    };
    let mut grouped_agg = false;
    let kind = if matches!(how, SubqueryKind::Exists)
        && child.agg_args.is_empty()
        && child.limit.is_none()
    {
        TestKind::Exists(false)
    } else if matches!(how, SubqueryKind::ScalarValue)
        && child.cols.len() == 1
        && child.agg_args.len() == 1
        && child.limit.is_none()
        && child.order.is_empty()
        && !child.distinct
    {
        if !matches!(
            child.exprs[child.cols[0].expr.raw as usize].kind,
            ExprKind::Agg(_)
        ) {
            return None;
        }
        let fallback = match child.agg_args[0].func {
            Aggregate::Count => Val::Int(0),
            Aggregate::Total => Val::Real(0.0),
            Aggregate::Avg
            | Aggregate::Min
            | Aggregate::Max
            | Aggregate::Sum
            | Aggregate::Concat => Val::Null,
        };
        grouped_agg = true;
        TestKind::Scalar(fallback, 0)
    } else if matches!(how, SubqueryKind::ScalarValue)
        && child.cols.len() == 1
        && child.agg_args.is_empty()
    {
        // LIMIT 0 suppresses all evaluations, including projection errors.
        // Otherwise each outer row wants at most one value after its skip.
        let offset = child.offset;
        child.offset = 0;
        if child.limit != Some(0) {
            child.limit = None;
        }
        TestKind::Scalar(Val::Null, offset)
    } else if is_row_scalar
        && row_op >= CMP_EQ
        && row_op <= CMP_IS_NOT
        && child.agg_args.is_empty()
        && (child.cols.len() as u64 == want_cols || child_has_star(child))
        && (child.limit == Some(0) || !child_proj_may_fail(child, s))
    {
        let offset = child.offset;
        child.offset = 0;
        if child.limit != Some(0) {
            child.limit = None;
        }
        TestKind::RowScalar(row_op, row_swapped, offset)
    } else if !is_row_any
        && let SubqueryKind::Membership(lhs, negated) = how
        && child.cols.len() == 1
        && child.agg_args.is_empty()
        && child.limit.is_none()
        && !child.distinct
        && {
            let proj_id = child.cols[0].expr;
            same_inner_col(child, proj_id, c.inner)
        }
        && same_outer_col(q, lhs, child, c.outer)
    {
        TestKind::SelfIn(negated)
    } else {
        if cap_single {
            clamp_single_row(child);
        }
        return None;
    };
    let outer = child.exprs[c.outer.raw as usize];
    let ExprKind::Name(col) = outer.kind else {
        return None;
    };
    let Some(qualifier) = outer.qualifier else {
        return None;
    };
    // Verify no second correlated outer reference exists elsewhere in child.
    let saved_kind = child.exprs[c.outer.raw as usize].kind;
    child.exprs[c.outer.raw as usize].kind = ExprKind::Lit(Val::Null);
    if references_outer(q, child) {
        child.exprs[c.outer.raw as usize].kind = saved_kind;
        if cap_single {
            clamp_single_row(child);
        }
        return None;
    }
    let name = intern(q, &span_str(&child.lits, col));
    let src = intern(q, &span_str(&child.lits, qualifier));
    q.exprs[probe.raw as usize].kind = ExprKind::Name(name);
    q.exprs[probe.raw as usize].qualifier = Some(src);
    q.exprs[probe.raw as usize].in_main = outer.in_main;
    lift_sites(q, probe, child, c.outer);
    child.exprs[c.comparison.raw as usize].kind = ExprKind::Lit(Val::Int(1));
    if (matches!(kind, TestKind::Scalar(..) | TestKind::RowScalar(..)) && child.limit != Some(0))
        || (matches!(kind, TestKind::SelfIn(_)) && !child.order.is_empty())
    {
        child.defer_key_err = true;
    }
    // DISTINCT cannot change non-emptiness, and the projection below is the
    // correlation key: keep it from deduplicating matching rows under the
    // key's own collation.
    if !matches!(kind, TestKind::SelfIn(_)) && child.limit != Some(0) {
        child.bad_limit = None;
    }
    if matches!(kind, TestKind::Exists(_)) {
        child.distinct = false;
    }
    if grouped_agg {
        child.group_by.push(c.inner);
        child.group_ord.push(Ordinal {
            is_ord: false,
            n: 0,
            at: 0,
        });
    }
    let mut result = c;
    result.kind = kind;
    Some(result)
}

/// A single unqualified result name can resolve in the outer scope. E.g.
/// `x IN (SELECT y FROM empty)` does not fail if only the outer table owns y.
/// No value from the inner row is needed in this case, only its existence.
/// Report `true` when `child` has zero or one main-table source with no missing
/// local references, yet at least one unqualified name (absent from `child` and
/// its aliases) resolves against a main-table source of `parent`.
pub fn parent_has_column(parent: &Query, name: &str, s: &Schema, env: &Scope<'_>) -> bool {
    for psrc in parent.sources.iter() {
        if !psrc.sql.is_empty()
            || !matches!(psrc.tvf_kind, TvfKind::None)
            || (!psrc.in_main && lookup_cte(env, &psrc.name).is_some())
        {
            continue;
        }
        let Some(pi) = s.table_index(&psrc.name) else {
            continue;
        };
        let ptbl = &s.tables[pi as usize];
        for pc in ptbl.cols.iter() {
            if name_eq(&pc.name, name) {
                return true;
            }
        }
        if !ptbl.without_rowid
            && (name_eq(name, "rowid") || name_eq(name, "_rowid_") || name_eq(name, "oid"))
        {
            return true;
        }
    }
    false
}

pub fn table_has_col_or_rowid(tbl: &Table, name: &str) -> bool {
    for c in tbl.cols.iter() {
        if name_eq(&c.name, name) {
            return true;
        }
    }
    !tbl.without_rowid
        && (name_eq(name, "rowid") || name_eq(name, "_rowid_") || name_eq(name, "oid"))
}

pub fn is_base_table_source(src: &Source, env: &Scope<'_>) -> bool {
    src.sql.is_empty()
        && matches!(src.tvf_kind, TvfKind::None)
        && (src.in_main || lookup_cte(env, &src.name).is_none())
}

pub fn resolve_single_source_col(
    child: &Query,
    s: &Schema,
    table_idx: Option<u64>,
    derived: &[ColSpec],
    name: &str,
    qualifier: Option<StrSpan>,
    in_main: bool,
) -> Result<bool, Error> {
    if let Some(cidx) = table_idx {
        return Ok(resolve_column(
            child,
            table_ref_of(&s.tables[cidx as usize]),
            name,
            qualifier,
            in_main,
        )?
        .is_some());
    }
    let ct = TableRef {
        cols: derived,
        without_rowid: true,
        root: 0,
        rowid_alias: None,
        generated: None,
    };
    Ok(resolve_column(child, ct, name, qualifier, in_main)?.is_some())
}

pub fn inspect_single_source(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    src: &Source,
    depth: u64,
) -> Option<(Option<u64>, Vec<ColSpec>, bool)> {
    if is_base_table_source(src, env)
        && let Some(ci) = s.table_index(&src.name)
    {
        return Some((Some(ci), Vec::new(), true));
    }
    let Some((dc, dm)) = describe_source_cols(p, s, env, src, depth) else {
        return None;
    };
    Some((None, dc, dm))
}

pub fn inspect_child_source(
    p: &mut Pager,
    child: &Query,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
) -> Option<(Option<u64>, Vec<ColSpec>, bool)> {
    let need_ctes = !child.ctes.is_empty()
        && (!child.sources[0].sql.is_empty() || is_child_cte(&[], &child.ctes, &child.sources[0]));
    if !need_ctes {
        return inspect_single_source(p, s, env, &child.sources[0], depth);
    }
    if env.statements >= 128 {
        return None;
    }
    let saved_binds = env.bindings.len() as u64;
    let saved_tbls = env.tables.len() as u64;
    let saved_vis = env.visible;
    let result = (|| {
        let mut tmp = empty_query();
        for cte in child.ctes.iter() {
            tmp.ctes.push(cte.clone());
        }
        if declare_ctes(&mut tmp, env).is_err() {
            return None;
        }
        inspect_single_source(p, s, env, &child.sources[0], depth)
    })();
    {
        env.visible = saved_vis;
        env.bindings.truncate(saved_binds as usize);
        env.tables.truncate(saved_tbls as usize);
    }
    result
}

pub fn parent_has_alias(parent: &Query, probe: ExprId, name: &str) -> bool {
    probe.raw as u64 >= parent.projected
        && !parent.exprs[probe.raw as usize].no_alias
        && find_select_alias(&parent.cols, name).is_some()
}

pub fn is_rowid_alias(name: &str) -> bool {
    name_eq(name, "rowid") || name_eq(name, "_rowid_") || name_eq(name, "oid")
}

pub fn outer_scope_bytes(outer: &OuterScope) -> u64 {
    let mut total: u64 = 0;
    for v in outer.vals.iter() {
        total += binding_bytes(v);
    }
    total
}

pub fn outer_pair_bytes(first: &Option<OuterScope>, extra: &[OuterScope]) -> u64 {
    let mut total: u64 = match first {
        Some(o) => outer_scope_bytes(o),
        None => 0,
    };
    for o in extra.iter() {
        let ob = outer_scope_bytes(o);
        total = if ob > u64::MAX - total {
            u64::MAX
        } else {
            total + ob
        };
    }
    total
}

pub fn charge_clone_outer_pair(
    retained: &mut u64,
    src: &Option<OuterScope>,
    extra: &[OuterScope],
    depth: u64,
) -> Result<(Option<OuterScope>, Vec<OuterScope>, u64), Error> {
    if src.is_none() && extra.is_empty() {
        return Ok((None, Vec::new(), 0));
    }
    if depth > 16 {
        return Err(Error::ResourceLimit);
    }
    let ob = outer_pair_bytes(src, extra);
    if ob > 0 {
        charge(retained, ob)?;
    }
    let mut ce = Vec::with_capacity(extra.len());
    for o in extra.iter() {
        ce.push(o.clone());
    }
    Ok((src.clone(), ce, ob))
}

pub fn outer_has_name_mode(outer: &OuterScope, name: &str, qualified: bool) -> bool {
    for oi in 0..outer.cols.len() as u64 {
        let c = &outer.cols[oi as usize];
        if matches!(c.visibility, Visibility::Internal) {
            continue;
        }
        if !qualified && matches!(c.visibility, Visibility::Merged | Visibility::MergedHidden) {
            continue;
        }
        if name_eq(&c.name, name) {
            return true;
        }
    }
    !outer.without_rowid && is_rowid_alias(name)
}

pub fn outer_has_name(outer: &OuterScope, name: &str) -> bool {
    outer_has_name_mode(outer, name, true)
}

pub fn env_outer_at_has(env: &Scope<'_>, outer_idx: i64, name: &str) -> bool {
    if outer_idx < 0 {
        return matches!(&env.outer, Some(o) if !o.require_qualifier && outer_has_name_mode(o, name, false));
    }
    let idx = outer_idx as u64;
    idx < env.outer_extra.len() as u64
        && !env.outer_extra[idx as usize].require_qualifier
        && outer_has_name_mode(&env.outer_extra[idx as usize], name, false)
}

pub fn env_outer_at_has_rowid(env: &Scope<'_>, outer_idx: i64) -> bool {
    env_outer_at_has(env, outer_idx, "rowid")
        || env_outer_at_has(env, outer_idx, "_rowid_")
        || env_outer_at_has(env, outer_idx, "oid")
}

pub fn parent_aliases_shadow_scope(parent: &Query, probe: ExprId, outer: &OuterScope) -> bool {
    if outer.require_qualifier {
        return false;
    }
    for oi in 0..outer.cols.len() as u64 {
        let c = &outer.cols[oi as usize];
        if matches!(
            c.visibility,
            Visibility::Merged | Visibility::MergedHidden | Visibility::Internal
        ) {
            continue;
        }
        if parent_has_alias(parent, probe, &c.name) {
            return true;
        }
    }
    !outer.without_rowid
        && (parent_has_alias(parent, probe, "rowid")
            || parent_has_alias(parent, probe, "_rowid_")
            || parent_has_alias(parent, probe, "oid"))
}

pub fn parent_shadows_outer(
    p: &mut Pager,
    parent: &Query,
    probe: ExprId,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    outer_idx: i64,
) -> bool {
    // In SQLite resolve.c, trigger NEW./OLD. binds before any enclosing SELECT's FROM clause.
    let skip_or_alias: i32 = if outer_idx < 0 {
        match &env.outer {
            None => -1,
            Some(o) => {
                if o.require_qualifier {
                    -1
                } else if parent_aliases_shadow_scope(parent, probe, o) {
                    1
                } else {
                    0
                }
            }
        }
    } else {
        let idx = outer_idx as u64;
        if idx >= env.outer_extra.len() as u64 || env.outer_extra[idx as usize].require_qualifier {
            -1
        } else if parent_aliases_shadow_scope(parent, probe, &env.outer_extra[idx as usize]) {
            1
        } else {
            0
        }
    };
    if skip_or_alias != 0 {
        return skip_or_alias > 0;
    }
    for si in 0..parent.sources.len() as u64 {
        let src = parent.sources[si as usize].clone();
        if is_base_table_source(&src, env)
            && let Some(ci) = s.table_index(&src.name)
        {
            let tbl = &s.tables[ci as usize];
            if !tbl.without_rowid && env_outer_at_has_rowid(env, outer_idx) {
                return true;
            }
            for ti in 0..tbl.cols.len() as u64 {
                if env_outer_at_has(env, outer_idx, &tbl.cols[ti as usize].name) {
                    return true;
                }
            }
            continue;
        }
        let Some((dc, _)) = describe_source_cols(p, s, env, &src, depth) else {
            return true;
        };
        for ci in 0..dc.len() as u64 {
            if matches!(dc[ci as usize].visibility, Visibility::Rowid)
                && env_outer_at_has_rowid(env, outer_idx)
            {
                return true;
            }
            if env_outer_at_has(env, outer_idx, &dc[ci as usize].name) {
                return true;
            }
        }
    }
    false
}

pub fn has_unqualified_outer_ref(
    p: &mut Pager,
    parent: &Query,
    probe: ExprId,
    child: &mut Query,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    lifted_alias: &Option<Str>,
) -> Result<bool, Error> {
    has_unqualified_outer_ref_mode(p, parent, probe, child, s, env, depth, lifted_alias, false)
}

pub fn has_unqualified_outer_ref_mode(
    p: &mut Pager,
    parent: &Query,
    probe: ExprId,
    child: &mut Query,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
    lifted_alias: &Option<Str>,
    all_sources: bool,
) -> Result<bool, Error> {
    let has_alias_scope = probe.raw as u64 >= parent.projected
        && !parent.exprs[probe.raw as usize].no_alias
        && !parent.cols.is_empty();
    if (parent.sources.is_empty() && !has_alias_scope)
        || child.sources.len() > 1
        || !child.arms.is_empty()
        || (!child.ctes.is_empty() && !all_sources)
        || !child.value_rows.is_empty()
    {
        return Ok(false);
    }
    let has_local = child.sources.len() == 1;
    let mut table_idx: Option<u64> = None;
    let mut derived_cols: Vec<ColSpec> = Vec::new();
    let mut saved_main = false;
    if has_local {
        saved_main = child.sources[0].is_main_table;
        let Some((ti, dc, dm)) = inspect_child_source(p, child, s, env, depth) else {
            return Ok(false);
        };
        table_idx = ti;
        derived_cols = dc;
        child.sources[0].is_main_table = dm;
    }
    let result: Result<_, Error> = (|| {
        let mut saw_outer = false;
        let bad = 'find_4: {
            for i in 0..child.exprs.len() as u64 {
                let node = child.exprs[i as usize];
                let ExprKind::Name(span) = node.kind else {
                    continue;
                };
                let name = span_str(&child.lits, span);
                if let Some(qs) = node.qualifier {
                    let qname = span_str(&child.lits, qs);
                    if has_local
                        && qualifier_matches(&child.sources[0], &qname)
                        && resolve_single_source_col(
                            child,
                            s,
                            table_idx,
                            &derived_cols,
                            &name,
                            node.qualifier,
                            node.in_main,
                        )?
                    {
                        continue;
                    }
                    let in_parent_qual = 'find_5: {
                        for psrc in parent.sources.iter() {
                            if qualifier_matches(psrc, &qname) {
                                break 'find_5 true;
                            }
                        }
                        false
                    };
                    if !in_parent_qual && !env_outer_has_qual(env, &qname, &name, node.in_main) {
                        break 'find_4 true;
                    }
                    continue;
                }
                if has_local
                    && resolve_single_source_col(
                        child,
                        s,
                        table_idx,
                        &derived_cols,
                        &name,
                        None,
                        node.in_main,
                    )?
                {
                    continue;
                }
                if i >= child.projected
                    && !node.no_alias
                    && !node.in_main
                    && find_select_alias(&child.cols, &name).is_some()
                {
                    if let Some(la) = lifted_alias
                        && name_eq(la, &name)
                    {
                        saw_outer = true;
                    }
                    continue;
                }
                let in_parent = if all_sources {
                    parent_has_input_col(p, parent, &name, s, env, depth)
                } else {
                    parent_has_column(parent, &name, s, env)
                };
                if in_parent || (!node.in_main && parent_has_alias(parent, probe, &name)) {
                    saw_outer = true;
                    continue;
                }
                if env_outer_has_unqual(env, &name) {
                    continue;
                }
                if !node.in_main && (node.hint & EXPR_HINT_QUOTED) == 0 && is_truth_name(&name) {
                    continue;
                }
                break 'find_4 true;
            }
            false
        };
        Ok(!bad && saw_outer)
    })();
    if has_local {
        child.sources[0].is_main_table = saved_main;
    }
    result
}

#[derive(Clone, Copy, Debug)]
pub enum OuterTruthCols {
    TrueOnly,
    FalseOnly,
    Both,
}

pub fn outer_truth_matches(mask: OuterTruthCols, name: &str) -> bool {
    match mask {
        OuterTruthCols::TrueOnly => name_eq(name, "true"),
        OuterTruthCols::FalseOnly => name_eq(name, "false"),
        OuterTruthCols::Both => name_eq(name, "true") || name_eq(name, "false"),
    }
}

pub fn is_child_cte(outer_ctes: &[CommonTable], inner_ctes: &[CommonTable], src: &Source) -> bool {
    if src.in_main || !src.sql.is_empty() || !matches!(src.tvf_kind, TvfKind::None) {
        return false;
    }
    for cte in outer_ctes.iter() {
        if name_eq(&cte.name, &src.name) {
            return true;
        }
    }
    for cte in inner_ctes.iter() {
        if name_eq(&cte.name, &src.name) {
            return true;
        }
    }
    false
}

pub fn sources_have_truth_col(
    sources: &[Source],
    s: &Schema,
    env: &Scope<'_>,
    outer_ctes: &[CommonTable],
    inner_ctes: &[CommonTable],
    name: &str,
) -> bool {
    for cs in sources.iter() {
        if is_base_table_source(cs, env)
            && !is_child_cte(outer_ctes, inner_ctes, cs)
            && let Some(ci) = s.table_index(&cs.name)
            && table_has_col_or_rowid(&s.tables[ci as usize], name)
        {
            return true;
        }
    }
    false
}

/// Guard multi-source, compound, CTE, derived, nested, or VALUES subqueries against
/// silently turning an unqualified `true`/`false` column reference to `parent` into a literal.
pub fn query_uses_outer_truth(
    child: &Query,
    s: &Schema,
    env: &mut Scope<'_>,
    ctes: &[CommonTable],
    mask: OuterTruthCols,
    depth: u64,
    nested_only: bool,
    seen_ctes: &mut Vec<u8>,
) -> Result<bool, Error> {
    if depth > 16 {
        return Ok(true);
    }
    let saved_frag = env.fragments.len() as u64;
    let result: Result<_, Error> = (|| {
        let mut all_ctes: Vec<CommonTable> = Vec::new();
        let has_all = !child.ctes.is_empty();
        if has_all {
            for c in ctes.iter() {
                all_ctes.push(c.clone());
            }
            for c in child.ctes.iter() {
                all_ctes.push(c.clone());
            }
        }
        for ci in 0..child.ctes.len() as u64 {
            let csql = &child.ctes[ci as usize].sql;
            let cbase = child.ctes[ci as usize].base;
            if let Ok(cq) = child_query(env, csql, cbase) {
                let hit = if has_all {
                    query_uses_outer_truth(
                        &cq,
                        s,
                        env,
                        &all_ctes,
                        mask,
                        depth + 1,
                        false,
                        seen_ctes,
                    )?
                } else {
                    query_uses_outer_truth(&cq, s, env, ctes, mask, depth + 1, false, seen_ctes)?
                };
                if hit {
                    return Ok(true);
                }
            }
        }
        if !child.arms.is_empty() {
            for ai in 0..child.arms.len() as u64 {
                let asql = &child.arms[ai as usize].sql;
                let abase = child.arms[ai as usize].base;
                if let Ok(aq) = child_query(env, asql, abase) {
                    let hit = if has_all {
                        query_uses_outer_truth(
                            &aq,
                            s,
                            env,
                            &all_ctes,
                            mask,
                            depth + 1,
                            false,
                            seen_ctes,
                        )?
                    } else {
                        query_uses_outer_truth(
                            &aq,
                            s,
                            env,
                            ctes,
                            mask,
                            depth + 1,
                            false,
                            seen_ctes,
                        )?
                    };
                    if hit {
                        return Ok(true);
                    }
                }
            }
            return Ok(false);
        }
        let local_true = sources_have_truth_col(&child.sources, s, env, ctes, &child.ctes, "true");
        let local_false =
            sources_have_truth_col(&child.sources, s, env, ctes, &child.ctes, "false");
        if !nested_only {
            for i in 0..child.exprs.len() as u64 {
                let node = child.exprs[i as usize];
                let ExprKind::Name(span) = node.kind else {
                    continue;
                };
                if node.qualifier.is_some() || node.in_main || (node.hint & EXPR_HINT_QUOTED) != 0 {
                    continue;
                }
                let name = span_str(&child.lits, span);
                if !outer_truth_matches(mask, &name) {
                    continue;
                }
                if i >= child.projected
                    && !node.no_alias
                    && find_select_alias(&child.cols, &name).is_some()
                {
                    continue;
                }
                if name_eq(&name, "true") && local_true {
                    continue;
                }
                if name_eq(&name, "false") && local_false {
                    continue;
                }
                return Ok(true);
            }
        }
        for si in 0..child.sources.len() as u64 {
            let ssql = &child.sources[si as usize].sql;
            if !ssql.is_empty() {
                let sbase = child.sources[si as usize].base;
                if let Ok(sq) = child_query(env, ssql, sbase) {
                    let hit = if has_all {
                        query_uses_outer_truth(
                            &sq,
                            s,
                            env,
                            &all_ctes,
                            mask,
                            depth + 1,
                            false,
                            seen_ctes,
                        )?
                    } else {
                        query_uses_outer_truth(
                            &sq,
                            s,
                            env,
                            ctes,
                            mask,
                            depth + 1,
                            false,
                            seen_ctes,
                        )?
                    };
                    if hit {
                        return Ok(true);
                    }
                }
                continue;
            }
            if child.sources[si as usize].in_main
                || !matches!(child.sources[si as usize].tvf_kind, TvfKind::None)
                || is_child_cte(ctes, &child.ctes, &child.sources[si as usize])
            {
                continue;
            }
            if let Some(cid) = lookup_cte(env, &child.sources[si as usize].name) {
                let bit: u8 = match mask {
                    OuterTruthCols::TrueOnly => 1,
                    OuterTruthCols::FalseOnly => 2,
                    OuterTruthCols::Both => 3,
                };
                if cid.raw < seen_ctes.len() as u64 {
                    if (seen_ctes[cid.raw as usize] & bit) == bit {
                        continue;
                    }
                    seen_ctes[cid.raw as usize] |= bit;
                }
                let (csql, cbase, chead) = match &env.bindings[cid.raw as usize].state {
                    CteState::Pending(body)
                    | CteState::Described(body)
                    | CteState::ReadyOuter(body) => (body.sql.to_text(), body.base, body.head),
                    CteState::Resolving => return Ok(true),
                    CteState::Ready => continue,
                };
                let saved_vis = env.visible;
                env.visible = Some(chead);
                let hit_res = 'try_6: {
                    Ok(if let Ok(cq) = child_query(env, &csql, cbase) {
                        match query_uses_outer_truth(
                            &cq,
                            s,
                            env,
                            &[],
                            mask,
                            depth + 1,
                            false,
                            seen_ctes,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }
                    } else {
                        false
                    })
                };
                env.visible = saved_vis;
                match hit_res {
                    Ok(hit) => {
                        if hit {
                            return Ok(true);
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        if !child.subqueries.is_empty() {
            let keep_true =
                !local_true && matches!(mask, OuterTruthCols::TrueOnly | OuterTruthCols::Both);
            let keep_false =
                !local_false && matches!(mask, OuterTruthCols::FalseOnly | OuterTruthCols::Both);
            let next_mask = if keep_true && keep_false {
                Some(OuterTruthCols::Both)
            } else if keep_true {
                Some(OuterTruthCols::TrueOnly)
            } else if keep_false {
                Some(OuterTruthCols::FalseOnly)
            } else {
                None
            };
            if let Some(sub_mask) = next_mask {
                for bi in 0..child.subqueries.len() as u64 {
                    let bsql = &child.subqueries[bi as usize].sql;
                    let bbase = child.subqueries[bi as usize].base;
                    if let Ok(sq) = child_query(env, bsql, bbase) {
                        let hit = if has_all {
                            query_uses_outer_truth(
                                &sq,
                                s,
                                env,
                                &all_ctes,
                                sub_mask,
                                depth + 1,
                                false,
                                seen_ctes,
                            )?
                        } else {
                            query_uses_outer_truth(
                                &sq,
                                s,
                                env,
                                ctes,
                                sub_mask,
                                depth + 1,
                                false,
                                seen_ctes,
                            )?
                        };
                        if hit {
                            return Ok(true);
                        }
                    }
                }
            }
        }
        Ok(false)
    })();
    env.fragments.truncate(saved_frag as usize);
    result
}

pub fn env_outer_has_qual(env: &Scope<'_>, qname: &str, name: &str, in_main: bool) -> bool {
    if let Some(o) = &env.outer
        && !(in_main && (o.require_qualifier || !o.from_main))
        && outer_qual_matches(o, qname)
        && outer_has_name_mode(o, name, true)
    {
        return true;
    }
    for o in env.outer_extra.iter() {
        if !(in_main && (o.require_qualifier || !o.from_main))
            && outer_qual_matches(o, qname)
            && outer_has_name_mode(o, name, true)
        {
            return true;
        }
    }
    false
}

pub fn env_outer_has_unqual(env: &Scope<'_>, name: &str) -> bool {
    if let Some(o) = &env.outer
        && !o.require_qualifier
        && outer_has_name_mode(o, name, false)
    {
        return true;
    }
    for o in env.outer_extra.iter() {
        if !o.require_qualifier && outer_has_name_mode(o, name, false) {
            return true;
        }
    }
    false
}

/// Lexer-backed case-insensitive identifier check that skips whitespace, comments,
/// string literals, and unqualified `name(` calls (including `json (x)` and `"json"(x)`).
pub fn sql_contains_ident_ci(hay: &[u8], needle: &str) -> bool {
    if needle.is_empty() || needle.len() > hay.len() {
        return false;
    }
    let mut prev_dot = false;
    let mut cur = lex_at(hay, 0);
    while cur.kind != TK_END && cur.kind != TK_BAD {
        let next = lex_at(hay, tok_after(cur));
        if is_ident_token(cur) && cur.len >= needle.len() as u64 {
            let is_call = !prev_dot && tok_punct(hay, next, b'(');
            if !is_call && name_eq(&span_text(hay, cur), needle) {
                return true;
            }
        }
        prev_dot = tok_punct(hay, cur, b'.');
        cur = next;
    }
    cur.kind == TK_BAD
}

pub fn json_fn_returns_subtype(f: JsonFn) -> bool {
    !matches!(
        f,
        JsonFn::JsonValid | JsonFn::JsonType | JsonFn::JsonArrayLength | JsonFn::JsonErrorPosition
    )
}

/// Mirrors SQLite 3.55.0's subtype-capability check governing `OP_ClrSubtype` at a
/// scalar subquery boundary: true for subtype-producing JSON functions / `->`, any
/// function-like node (`Call` except `~`, `LIKE`, `->>`, `+`, alias, `RowCase` /
/// `RowSubCase` result arms) wrapping one, and pinned `.Fn`/`.FnPlain` guard literals.
pub fn expr_can_return_subtype(q: &Query, e: ExprId, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return true;
    }
    let node = q.exprs[e.raw as usize];
    let next: u32 = depth + 1;
    match node.kind {
        ExprKind::Lit(_) => matches!(node.json_lit, JsonLit::Fn | JsonLit::FnPlain),
        ExprKind::Alias(a) | ExprKind::Positive(a) => expr_can_return_subtype(q, a, next),
        ExprKind::Bin(bn) => {
            if bn.op == OP_ARROW {
                true
            } else if bn.op == OP_ARROW2 {
                expr_can_return_subtype(q, bn.lhs, next) || expr_can_return_subtype(q, bn.rhs, next)
            } else {
                false
            }
        }
        ExprKind::Like(lk) => {
            expr_can_return_subtype(q, lk.operand, next)
                || expr_can_return_subtype(q, lk.pattern, next)
                || matches!(lk.escape, Some(es) if expr_can_return_subtype(q, es, next))
        }
        ExprKind::Call(c) => {
            if matches!(c.func, Scalar::BitNot) {
                return false;
            }
            if let Scalar::Json(jf) = c.func
                && json_fn_returns_subtype(jf)
            {
                return true;
            }
            let base = c.first as u64;
            if !expr_args_in_bounds(q.args.len() as u64, base, c.count as u64) {
                return true;
            }
            for k in 0..c.count as u64 {
                if expr_can_return_subtype(q, q.args[(base + k) as usize], next) {
                    return true;
                }
            }
            false
        }
        ExprKind::SetTest(x) => match x.kind {
            TestKind::RowCase(arms) => {
                let Some((base, _, _)) = set_test_children(q, x) else {
                    return true;
                };
                let w = q.sets[x.id as usize].width as u64;
                for r in 0..arms as u64 {
                    if expr_can_return_subtype(
                        q,
                        q.args[(base + w + r * (w + 1) + w) as usize],
                        next,
                    ) {
                        return true;
                    }
                }
                expr_can_return_subtype(
                    q,
                    q.args[(base + w + arms as u64 * (w + 1)) as usize],
                    next,
                )
            }
            TestKind::RowSubCase(arms) => {
                let Some((base, _, _)) = set_test_children(q, x) else {
                    return true;
                };
                let w = q.sets[x.id as usize].width as u64;
                for r in 0..arms as u64 {
                    if expr_can_return_subtype(q, q.args[(base + r * (w + 1) + w) as usize], next) {
                        return true;
                    }
                }
                expr_can_return_subtype(q, q.args[(base + arms as u64 * (w + 1)) as usize], next)
            }
            TestKind::DeferredErr(_) => false,
            _ => false,
        },
        _ => false,
    }
}

/// Whether `q`'s `ORDER BY` crosses a subtype-stripping sorter in SQLite 3.55.0.
/// Single-table `ORDER BY rowid [ASC|DESC]` is already moved into `q.row_order` by
/// `bind_query`; a single JSON TVF source emits rows naturally in ascending `rowid` order.
/// True when a trailing `ORDER BY` term is a deterministic, column-free, subquery-free constant
/// that SQLite drops before deciding whether a single-TVF ascending `rowid` scan avoids a sorter.
pub fn order_term_is_const(q: &Query, e: ExprId, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return false;
    }
    let node = q.exprs[e.raw as usize];
    if node.from_outer
        || node.register_coll.is_some()
        || (node.hint & (EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN)) != 0
        || find_sub_by_target(q, e).is_some()
    {
        return false;
    }
    let next: u32 = depth + 1;
    match node.kind {
        ExprKind::Lit(_) | ExprKind::Truth(_) => true,
        ExprKind::Col(_)
        | ExprKind::CmpCol(_)
        | ExprKind::Rowid
        | ExprKind::Star
        | ExprKind::Agg(_)
        | ExprKind::Win(_)
        | ExprKind::Name(_)
        | ExprKind::Extension(_) => false,
        ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            order_term_is_const(q, x, next)
        }
        ExprKind::IsNull(x) => order_term_is_const(q, x.operand, next),
        ExprKind::Bin(x) => {
            order_term_is_const(q, x.lhs, next) && order_term_is_const(q, x.rhs, next)
        }
        ExprKind::And(a, b) => {
            matches!(
                expr_eval_class(q, e, true, false, depth),
                ExprEvalClass::LitZero
            ) || (order_term_is_const(q, a, next) && order_term_is_const(q, b, next))
        }
        ExprKind::Or(a, b) => order_term_is_const(q, a, next) && order_term_is_const(q, b, next),
        ExprKind::Between(x) => {
            order_term_is_const(q, x.operand, next)
                && order_term_is_const(q, x.lo, next)
                && order_term_is_const(q, x.hi, next)
        }
        ExprKind::Like(x) => {
            order_term_is_const(q, x.operand, next)
                && order_term_is_const(q, x.pattern, next)
                && (match x.escape {
                    Some(es) => order_term_is_const(q, es, next),
                    None => true,
                })
        }
        ExprKind::InList(x) => {
            if x.count == 0 {
                return !expr_has_ep_func(q, x.operand, 0)
                    || order_term_is_const(q, x.operand, next);
            }
            if !expr_args_in_bounds(q.args.len() as u64, x.first as u64, x.count as u64) {
                return false;
            }
            if !order_term_is_const(q, x.operand, next) {
                return false;
            }
            for k in 0..x.count as u64 {
                if !order_term_is_const(q, q.args[(x.first as u64 + k) as usize], next) {
                    return false;
                }
            }
            true
        }
        ExprKind::Call(c) => {
            if matches!(
                c.func,
                Scalar::Core(
                    CoreFn::Random
                        | CoreFn::RandomBlob
                        | CoreFn::Changes
                        | CoreFn::TotalChanges
                        | CoreFn::LastInsertRowid
                        | CoreFn::Bm25
                        | CoreFn::FtsBm25
                )
            ) {
                return false;
            }
            if !expr_args_in_bounds(q.args.len() as u64, c.first as u64, c.count as u64) {
                return false;
            }
            for k in 0..c.count as u64 {
                if !order_term_is_const(q, q.args[(c.first as u64 + k) as usize], next) {
                    return false;
                }
            }
            true
        }
        ExprKind::SetTest(x) => {
            if matches!(x.kind, TestKind::RowListIn(_, 0)) {
                if !empty_in_has_ep_func(q, e) {
                    return true;
                }
            } else if !matches!(
                x.kind,
                TestKind::RowListCmp(_) | TestKind::RowListBetween(_) | TestKind::RowCase(_)
            ) {
                return false;
            }
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                return false;
            };
            if visit_probe && !order_term_is_const(q, x.probe, next) {
                return false;
            }
            for k in 0..n {
                if !order_term_is_const(q, q.args[(base + k) as usize], next) {
                    return false;
                }
            }
            true
        }
    }
}

pub fn expr_has_dup_coll(q: &Query, raw: u32) -> bool {
    for &v in q.dup_coll_exprs.iter() {
        if v == raw {
            return true;
        }
    }
    false
}

pub fn unwrap_order_aliases(q: &Query, oe: ExprId) -> (ExprId, u32, bool) {
    let mut cur = oe;
    let mut steps: u32 = 0;
    let mut coll_count: u32 = 0;
    let mut all_bin = true;
    while (cur.raw as u64) < q.exprs.len() as u64 {
        if (q.exprs[cur.raw as usize].hint & (EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN)) != 0
            || find_sub_by_target(q, cur).is_some()
        {
            return (cur, 2, false);
        }
        if let Some(c) = q.exprs[cur.raw as usize].collate {
            coll_count += if !matches!(q.exprs[cur.raw as usize].kind, ExprKind::Alias(_))
                && expr_has_dup_coll(q, cur.raw)
            {
                2
            } else {
                1
            };
            if c != Collation::Binary {
                all_bin = false;
            }
        }
        if steps >= MAX_EXPR_DEPTH {
            return (cur, 2, false);
        }
        match q.exprs[cur.raw as usize].kind {
            ExprKind::Alias(a) => {
                cur = a;
                steps += 1;
            }
            _ => break,
        }
    }
    (cur, coll_count, all_bin)
}

pub fn order_strips_tvf_subtype(q: &Query, t: TableRef<'_>) -> bool {
    if q.order.is_empty() {
        return false;
    }
    if q.sources.len() != 1 || matches!(q.sources[0].tvf_kind, TvfKind::None) {
        return true;
    }
    let mut start: u64 = 0;
    while start < q.order.len() as u64 {
        let ok = q.order[start as usize];
        if ok.is_ord {
            break;
        }
        let (cur, _, _) = unwrap_order_aliases(q, ok.expr);
        if !order_term_is_const(q, cur, 0) {
            break;
        }
        start += 1;
    }
    if start >= q.order.len() as u64 {
        return true;
    }
    let first = q.order[start as usize];
    if !first.desc && !first.is_ord && !matches!(first.nulls, NullPlacement::Last) {
        let (inner, f_cc, _) = unwrap_order_aliases(q, first.expr);
        if f_cc < 2
            && (inner.raw as u64) < q.exprs.len() as u64
            && let ExprKind::Col(ci) = q.exprs[inner.raw as usize].kind
            && (ci as u64) < t.cols.len() as u64
            && matches!(t.cols[ci as usize].visibility, Visibility::Rowid)
        {
            for oi in (start + 1)..q.order.len() as u64 {
                let ok = q.order[oi as usize];
                let (cur, cc, all_bin) = unwrap_order_aliases(q, ok.expr);
                if !ok.is_ord && order_term_is_const(q, cur, 0) {
                    continue;
                }
                if cc >= 2 {
                    return true;
                }
                let bad_nulls = if ok.desc {
                    matches!(ok.nulls, NullPlacement::First)
                } else {
                    matches!(ok.nulls, NullPlacement::Last)
                };
                if bad_nulls {
                    return true;
                }
                let is_rid = (cur.raw as u64) < q.exprs.len() as u64
                    && (match q.exprs[cur.raw as usize].kind {
                        ExprKind::Rowid => true,
                        ExprKind::Col(rci) => {
                            (rci as u64) < t.cols.len() as u64
                                && matches!(t.cols[rci as usize].visibility, Visibility::Rowid)
                        }
                        _ => false,
                    });
                if !is_rid {
                    if !all_bin {
                        return true;
                    }
                    if cur.raw as u64 >= q.exprs.len() as u64
                        || !matches!(q.exprs[cur.raw as usize].kind, ExprKind::Col(_))
                    {
                        return true;
                    }
                }
            }
            return false;
        }
    }
    true
}

pub fn preserves_col0_json(q: &Query, t: TableRef<'_>, ce: ExprId, v: Val) -> bool {
    matches!(v, Val::JsonText { .. })
        && q.arms.is_empty()
        && q.value_rows.len() <= 1
        && q.group_by.is_empty()
        && !order_strips_tvf_subtype(q, t)
        && !expr_can_return_subtype(q, ce, 0)
}

pub fn build_row_outer_scopes(
    q: &Query,
    t: TableRef<'_>,
    rowid: i64,
    vals: &[OwnedVal],
    prev_outer: &Option<OuterScope>,
    prev_extra: &[OuterScope],
    s: &Schema,
    record_cols: bool,
    track: bool,
) -> (Option<OuterScope>, Vec<OuterScope>, u32) {
    let mut cur_depth: u32 = match prev_outer {
        Some(po) => po.depth + 1,
        None => 0,
    };
    for pe in prev_extra.iter() {
        if pe.depth + 1 > cur_depth {
            cur_depth = pe.depth + 1;
        }
    }
    let mut first: Option<OuterScope> = None;
    let mut extra: Vec<OuterScope> = Vec::new();
    for si in 0..q.sources.len() as u64 {
        let src_name = source_qualifier(&q.sources[si as usize]);
        let from_main = q.sources[si as usize].is_main_table;
        let track_table = if track && from_main {
            match s.table_index(&q.sources[si as usize].name) {
                Some(ti) => Some(ti as u32),
                None => None,
            }
        } else {
            None
        };
        let track_aliased = q.sources[si as usize].alias.is_some();
        let mut scols: Vec<ColSpec> = Vec::new();
        let mut svals: Vec<OwnedVal> = Vec::new();
        let mut pcols: Vec<u32> = Vec::new();
        let mut tcols: Vec<u32> = Vec::new();
        let mut srowid: i64 = if t.root != 0 && si == 0 { rowid } else { 0 };
        let mut has_rowid = t.root != 0 && si == 0 && !t.without_rowid;
        let mut rowid_null = false;
        for ci in 0..t.cols.len() as u64 {
            let c = &t.cols[ci as usize];
            if c.source as u64 != si || matches!(c.visibility, Visibility::Internal) {
                continue;
            }
            if matches!(c.visibility, Visibility::Rowid) {
                has_rowid = true;
                if ci < vals.len() as u64
                    && let OwnedVal::Int(n) = &vals[ci as usize]
                {
                    srowid = *n;
                    rowid_null = false;
                } else {
                    srowid = 0;
                    rowid_null = true;
                }
                continue;
            }
            let mut cc = c.clone();
            if cc.is_json_tvf_val {
                cc.is_json_tvf_val = ci < vals.len() as u64
                    && matches!(vals[ci as usize], OwnedVal::Text(_))
                    && ci + 2 < vals.len() as u64
                    && matches!(vals[(ci + 2) as usize], OwnedVal::Null);
            }
            scols.push(cc);
            if ci < vals.len() as u64 {
                svals.push(vals[ci as usize].clone());
            } else {
                svals.push(OwnedVal::Null);
            }
            if record_cols {
                pcols.push(ci as u32);
            }
            if let Some(ti) = track_table {
                let tc: u32 = match s.tables[ti as usize].col_index(&c.name) {
                    Some(k) => k as u32,
                    None => u32::MAX,
                };
                tcols.push(tc);
            }
        }
        let scope = OuterScope {
            name: src_name,
            cols: scols,
            vals: svals,
            rowid: srowid,
            without_rowid: !has_rowid,
            rowid_null,
            depth: cur_depth,
            from_main,
            parent_cols: pcols,
            track_table,
            track_aliased,
            track_cols: tcols,
            rowid_alias: None,
            require_qualifier: false,
        };
        if first.is_none() {
            first = Some(scope);
        } else {
            extra.push(scope);
        }
    }
    if let Some(po) = prev_outer {
        extra.push(po.clone());
    }
    for pe in prev_extra.iter() {
        extra.push(pe.clone());
    }
    (first, extra, cur_depth)
}

/// Validate per-row correlated projection subqueries eagerly against dummy NULL
/// outer scopes so missing columns, bad widths, and prepared fragments are resolved
/// during describe/bind and on 0-row inputs.
pub fn validate_per_row_subs(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    s: &Schema,
    env: &mut Scope<'_>,
    depth: u64,
) -> Result<(), Error> {
    let dummy = vec![OwnedVal::Null; t.cols.len()];
    let base_charge = outer_pair_bytes(&env.outer, &env.outer_extra);
    if base_charge > 0 {
        charge(&mut env.retained, base_charge)?;
    }
    let (new_o, new_e, cur_depth) = build_row_outer_scopes(
        q,
        t,
        0,
        &dummy,
        &env.outer,
        &env.outer_extra,
        s,
        true,
        env.tracking,
    );
    let saved_o = std::mem::replace(&mut env.outer, new_o);
    let saved_e = std::mem::replace(&mut env.outer_extra, new_e);
    let saved_desc = env.describe_only;
    let saved_floor = env.cte_cache_floor;
    let saved_stmts = env.statements;
    let saved_used = env.used_outer;
    let saved_nondet = env.used_nondet;
    let saved_min_nt = env.min_non_trig_depth;
    let saved_min_d = env.min_outer_depth;
    let saved_orefs = env.outer_refs.len() as u64;
    env.describe_only = true;
    let saved_temp_desc = enter_temp_desc(env);
    env.cte_cache_floor = saved_floor.max(env.bindings.len() as u64);
    let mut min_seen = u32::MAX;
    let mut min_nt_seen = u32::MAX;
    let res = 'try_7: {
        for i in 0..q.subqueries.len() as u64 {
            let is_empty_in = q.subqueries[i as usize].empty_in;
            if !q.subqueries[i as usize].per_row && !is_empty_in {
                continue;
            }
            if spec_work_exhausted(env) {
                break 'try_7 Err(Error::ResourceLimit);
            }
            let sub_orefs = env.outer_refs.len() as u64;
            env.statements = saved_stmts;
            env.used_outer = false;
            env.min_non_trig_depth = u32::MAX;
            env.min_outer_depth = u32::MAX;
            let saved_ei_td = if is_empty_in {
                Some(enter_temp_desc(env))
            } else {
                None
            };
            let step_res = 'try_8: {
                let target = q.subqueries[i as usize].target;
                let kind = q.subqueries[i as usize].kind;
                let mut child = match parse_subquery(&q.subqueries[i as usize], env) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                let mut c_charge: u64 = 0;
                let result: Result<_, Error> = (|| {
                    let (co, ce, cb) = charge_clone_outer_pair(
                        &mut env.retained,
                        &env.outer,
                        &env.outer_extra,
                        depth,
                    )?;
                    child.outer = co;
                    child.outer_extra = ce;
                    c_charge = cb;
                    if !matches!(kind, SubqueryKind::Membership(..)) {
                        clamp_single_row(&mut child);
                    }
                    let mut srel = relation();
                    let mut ssink = Output::memory();
                    let _ = run_query(
                        p,
                        &mut child,
                        s,
                        env,
                        Run {
                            destination: Destination::Typed,
                            depth,
                            exists_only: matches!(kind, SubqueryKind::Exists),
                            header: false,
                            pull: false,
                            trusted_indexes: false,
                            key_proj: KeyProj::None,
                            pushed: PushedRef::Absent,
                        },
                        &mut srel,
                        &mut ssink,
                    )?;
                    child.outer = None;
                    child.outer_extra = Vec::new();
                    env.retained -= c_charge;
                    c_charge = 0;
                    if !matches!(kind, SubqueryKind::Exists) && srel.cols.len() != 1 {
                        return Err(Error::Unsupported);
                    }
                    if is_empty_in {
                        truncate_outer_refs(env, sub_orefs);
                        Ok(())
                    } else {
                        if env.used_outer && env.min_outer_depth < min_seen {
                            min_seen = env.min_outer_depth;
                        }
                        if env.min_non_trig_depth < min_nt_seen {
                            min_nt_seen = env.min_non_trig_depth;
                        }
                        if matches!(kind, SubqueryKind::ScalarValue) {
                            q.exprs[target.raw as usize].affinity = rel_in_aff(&srel, 0);
                            q.exprs[target.raw as usize].hint |= EXPR_HINT_SCALAR_SUB;
                        };
                        Ok(())
                    }
                })();
                env.retained -= c_charge;
                result
            };
            if let Some(td) = saved_ei_td {
                restore_temp_desc(env, td);
            }
            if env.statements > saved_stmts {
                {
                    let delta = env.statements - saved_stmts;
                    charge_spec_work(env, delta)
                };
            }
            env.statements = saved_stmts;
            if let Err(e) = step_res {
                break 'try_7 Err(e);
            }
        }
        Ok(())
    };
    env.outer = saved_o;
    env.outer_extra = saved_e;
    env.retained -= base_charge;
    restore_temp_desc(env, saved_temp_desc);
    env.describe_only = saved_desc;
    env.cte_cache_floor = saved_floor;
    env.used_nondet = saved_nondet;
    env.statements = saved_stmts;
    let mut need = vec![false; t.cols.len()];
    let mut kept: Vec<(u32, u32)> = Vec::new();
    for ri in saved_orefs..env.outer_refs.len() as u64 {
        let pair = env.outer_refs[ri as usize];
        if pair.0 == cur_depth {
            if (pair.1 as u64) < need.len() as u64 {
                need[pair.1 as usize] = true;
            }
        } else {
            kept.push(pair);
        }
    }
    truncate_outer_refs(env, saved_orefs);
    let keep_res = 'try_9: {
        if res.is_ok() && saved_desc {
            for &pair in kept.iter() {
                match push_outer_ref(env, pair) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
            }
        }
        Ok(())
    };
    if keep_res.is_err() {
        truncate_outer_refs(env, saved_orefs);
    }
    q.per_row_need_cols = need;
    if min_seen < cur_depth {
        q.uses_outer = true;
        if min_seen < q.min_outer_depth {
            q.min_outer_depth = min_seen;
        }
        env.used_outer = true;
        env.min_outer_depth = saved_min_d.min(min_seen);
        if min_nt_seen < cur_depth {
            if min_nt_seen < q.min_non_trig_depth {
                q.min_non_trig_depth = min_nt_seen;
            }
            env.min_non_trig_depth = saved_min_nt.min(min_nt_seen);
        } else {
            env.min_non_trig_depth = saved_min_nt;
        }
    } else {
        env.used_outer = saved_used;
        env.min_non_trig_depth = saved_min_nt;
        env.min_outer_depth = saved_min_d;
    }
    if let Err(e) = res {
        return Err(e);
    }
    if let Err(e) = keep_res {
        return Err(e);
    };
    Ok(())
}

pub fn expr_has_nondet(q: &Query, e: ExprId, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return true;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Alias(a) | ExprKind::Neg(a) | ExprKind::Not(a) | ExprKind::Positive(a) => {
            expr_has_nondet(q, a, depth + 1)
        }
        ExprKind::Bin(bn) => {
            expr_has_nondet(q, bn.lhs, depth + 1) || expr_has_nondet(q, bn.rhs, depth + 1)
        }
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            expr_has_nondet(q, a, depth + 1) || expr_has_nondet(q, b, depth + 1)
        }
        ExprKind::IsNull(ba) => expr_has_nondet(q, ba.operand, depth + 1),
        ExprKind::Between(bt) => {
            expr_has_nondet(q, bt.operand, depth + 1)
                || expr_has_nondet(q, bt.lo, depth + 1)
                || expr_has_nondet(q, bt.hi, depth + 1)
        }
        ExprKind::Like(lk) => {
            expr_has_nondet(q, lk.operand, depth + 1)
                || expr_has_nondet(q, lk.pattern, depth + 1)
                || matches!(lk.escape, Some(es) if expr_has_nondet(q, es, depth + 1))
        }
        ExprKind::InList(il) => {
            if il.count == 0 {
                return false;
            }
            if !expr_args_in_bounds(q.args.len() as u64, il.first as u64, il.count as u64) {
                return true;
            }
            if expr_has_nondet(q, il.operand, depth + 1) {
                return true;
            }
            for k in 0..il.count as u64 {
                if expr_has_nondet(q, q.args[(il.first as u64 + k) as usize], depth + 1) {
                    return true;
                }
            }
            false
        }
        ExprKind::Call(c) => {
            if matches!(
                c.func,
                Scalar::Core(CoreFn::Random | CoreFn::RandomBlob | CoreFn::Bm25)
            ) {
                return true;
            }
            if !expr_args_in_bounds(q.args.len() as u64, c.first as u64, c.count as u64) {
                return true;
            }
            for k in 0..c.count as u64 {
                if expr_has_nondet(q, q.args[(c.first as u64 + k) as usize], depth + 1) {
                    return true;
                }
            }
            false
        }
        ExprKind::SetTest(x) => {
            if matches!(x.kind, TestKind::RowListIn(_, 0)) {
                return false;
            }
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                return if x.id == u32::MAX {
                    expr_has_nondet(q, x.probe, depth + 1)
                } else {
                    true
                };
            };
            if visit_probe && expr_has_nondet(q, x.probe, depth + 1) {
                return true;
            }
            for k in 0..n {
                if expr_has_nondet(q, q.args[(base + k) as usize], depth + 1) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

pub fn pin_guard_val(
    q: &mut Query,
    row: &RowView<'_>,
    e: ExprId,
    v: Val,
    tmp: &Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
) -> Result<(), Error> {
    if !expr_has_nondet(q, e, 0) {
        return Ok(());
    }
    let can_st = expr_can_return_subtype(q, e, 0);
    let buf = row.buf(q, tmp);
    let lit = subquery_value(&owned_of(v, buf), &mut q.lits)?;
    pinned.push((
        e.raw,
        q.exprs[e.raw as usize].kind,
        q.exprs[e.raw as usize].json_lit,
    ));
    q.exprs[e.raw as usize].kind = ExprKind::Lit(lit);
    q.exprs[e.raw as usize].json_lit = if can_st {
        if matches!(v, Val::JsonText { .. }) {
            JsonLit::Fn
        } else {
            JsonLit::FnPlain
        }
    } else if matches!(v, Val::JsonText { .. }) {
        JsonLit::Tvf
    } else {
        JsonLit::None
    };
    Ok(())
}

pub fn pin_guard_pred(
    q: &mut Query,
    e: ExprId,
    tv: Tri,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
) {
    if !expr_has_nondet(q, e, 0) {
        return;
    }
    let can_st = expr_can_return_subtype(q, e, 0);
    let lv = match tv {
        Tri::True => Val::Int(1),
        Tri::False => Val::Int(0),
        _ => Val::Null,
    };
    pinned.push((
        e.raw,
        q.exprs[e.raw as usize].kind,
        q.exprs[e.raw as usize].json_lit,
    ));
    q.exprs[e.raw as usize].kind = ExprKind::Lit(lv);
    q.exprs[e.raw as usize].json_lit = if can_st {
        JsonLit::FnPlain
    } else {
        JsonLit::None
    };
}

pub fn restore_pinned(q: &mut Query, pinned: &mut Vec<(u32, ExprKind, JsonLit)>) {
    let mut i = pinned.len() as u64;
    while i > 0 {
        i -= 1;
        let (idx, kind, jlit) = pinned[i as usize];
        q.exprs[idx as usize].kind = kind;
        q.exprs[idx as usize].json_lit = jlit;
    }
    pinned.clear();
}

pub fn row_args_reach(q: &Query, base: u64, count: u64, target: ExprId) -> bool {
    for k in 0..count {
        if expr_reaches(q, q.args[(base + k) as usize], target, 0) {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubNeed {
    Skip,
    Need,
    Defer(u64),
}

#[derive(Clone, Copy, Debug)]
pub enum SlotEval {
    Val(Val),
    Defer(u64),
}

pub fn sub_under_expr(q: &Query, root: ExprId, target: ExprId) -> bool {
    let mut cur = target;
    let mut steps: u64 = 0;
    while steps <= q.subqueries.len() as u64 {
        if expr_reaches(q, root, cur, 0) {
            return true;
        }
        let Some((nt, _)) = enclosing_sub_step(q, cur) else {
            return false;
        };
        cur = nt;
        steps += 1;
    }
    false
}

pub fn first_pending_per_row(q: &Query, root: ExprId, done: &[bool]) -> Option<u64> {
    for sj in 0..q.subqueries.len() as u64 {
        if sj < done.len() as u64
            && q.subqueries[sj as usize].per_row
            && !done[sj as usize]
            && sub_under_expr(q, root, q.subqueries[sj as usize].target)
        {
            return Some(sj);
        }
    }
    None
}

pub fn eval_and_pin_slot(
    q: &mut Query,
    row: &RowView<'_>,
    e: ExprId,
    done: &[bool],
    tmp: &mut Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
) -> Result<SlotEval, Error> {
    if let Some(sj) = first_pending_per_row(q, e, done) {
        return Ok(SlotEval::Defer(sj));
    }
    let _ = pin_absorbed_consts(q, e, pinned, 0);
    let mark = tmp.len() as u64;
    let v = eval_expr(q, row, e, tmp)?;
    pin_guard_val(q, row, e, v, tmp, pinned)?;
    let stable = subquery_value(&owned_of(v, row.buf(q, tmp)), &mut q.lits)?;
    tmp.truncate(mark as usize);
    Ok(SlotEval::Val(stable))
}

pub fn row_exprs_need_sub(
    q: &mut Query,
    row: &RowView<'_>,
    op: u8,
    w: u64,
    a_base: u64,
    b_base: u64,
    target: ExprId,
    done: &[bool],
    tmp: &mut Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
    depth: u32,
) -> Result<SubNeed, Error> {
    let mut has_null = false;
    for j in 0..w {
        let ae = q.args[(a_base + j) as usize];
        let be = q.args[(b_base + j) as usize];
        if expr_reaches(q, ae, target, 0) {
            let ra = sub_needed_in_expr(q, row, ae, target, done, tmp, pinned, depth)?;
            if !matches!(ra, SubNeed::Skip) {
                return Ok(ra);
            }
        }
        let hit_b = expr_reaches(q, be, target, 0);
        let more = row_args_reach(q, a_base + j + 1, w - j - 1, target)
            || row_args_reach(q, b_base + j + 1, w - j - 1, target);
        if !hit_b && !more {
            return Ok(SubNeed::Skip);
        }
        let av = match eval_and_pin_slot(q, row, ae, done, tmp, pinned)? {
            SlotEval::Val(v) => v,
            SlotEval::Defer(sj) => return Ok(SubNeed::Defer(sj)),
        };
        if hit_b {
            let rb = sub_needed_in_expr(q, row, be, target, done, tmp, pinned, depth)?;
            if !matches!(rb, SubNeed::Skip) {
                return Ok(rb);
            }
        }
        if !more {
            return Ok(SubNeed::Skip);
        }
        let bv = match eval_and_pin_slot(q, row, be, done, tmp, pinned)? {
            SlotEval::Val(v) => v,
            SlotEval::Defer(sj) => return Ok(SubNeed::Defer(sj)),
        };
        if cmp_row_step(
            op,
            av,
            q.facts[ae.raw as usize].aff,
            bv,
            q.facts[be.raw as usize].aff,
            comparison_coll(q, ae, be),
            row.buf(q, tmp),
            &mut has_null,
        )
        .is_some()
        {
            return Ok(SubNeed::Skip);
        }
    }
    Ok(SubNeed::Skip)
}

pub fn row_vals_vs_exprs_need_sub(
    q: &mut Query,
    row: &RowView<'_>,
    op: u8,
    swapped: bool,
    w: u64,
    sv: &[Val],
    sa: &[Affinity],
    s_base: Option<u64>,
    expr_base: u64,
    target: ExprId,
    need_val: bool,
    done: &[bool],
    tmp: &mut Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
    depth: u32,
) -> Result<(SubNeed, Val), Error> {
    let mut has_null = false;
    for j in 0..w {
        let ee = q.args[(expr_base + j) as usize];
        if expr_reaches(q, ee, target, 0) {
            let re = sub_needed_in_expr(q, row, ee, target, done, tmp, pinned, depth)?;
            if !matches!(re, SubNeed::Skip) {
                return Ok((re, Val::Null));
            }
        }
        if !need_val && !row_args_reach(q, expr_base + j + 1, w - j - 1, target) {
            return Ok((SubNeed::Skip, Val::Null));
        }
        let ea = q.facts[ee.raw as usize].aff;
        let svj = if j < sv.len() as u64 {
            sv[j as usize]
        } else {
            Val::Null
        };
        let saj = if j < sa.len() as u64 {
            sa[j as usize]
        } else {
            Affinity::None
        };
        let coll = match s_base {
            Some(sb) => {
                if swapped {
                    {
                        let a = q.args[(sb + j) as usize];
                        comparison_coll(q, a, ee)
                    }
                } else {
                    {
                        let b = q.args[(sb + j) as usize];
                        comparison_coll(q, ee, b)
                    }
                }
            }
            None => expr_coll(q, ee),
        };
        let ev = match eval_and_pin_slot(q, row, ee, done, tmp, pinned)? {
            SlotEval::Val(v) => v,
            SlotEval::Defer(sj) => return Ok((SubNeed::Defer(sj), Val::Null)),
        };
        let jmark = tmp.len() as u64;
        let step = if swapped {
            cmp_row_step_aff(
                op,
                svj,
                saj,
                ev,
                ea,
                coll,
                RowAffMode::Side,
                row.payload,
                &q.lits,
                tmp,
                &mut has_null,
            )
        } else {
            cmp_row_step_aff(
                op,
                ev,
                ea,
                svj,
                saj,
                coll,
                RowAffMode::Side,
                row.payload,
                &q.lits,
                tmp,
                &mut has_null,
            )
        };
        tmp.truncate(jmark as usize);
        if let Some(res) = step {
            return Ok((SubNeed::Skip, res));
        }
    }
    Ok((SubNeed::Skip, cmp_row_finish(op, has_null)))
}

pub fn row_case_need_sub(
    q: &mut Query,
    row: &RowView<'_>,
    w: u64,
    av: &[Val],
    aa: &[Affinity],
    a_base: Option<u64>,
    arms_base: u64,
    arms: u64,
    target: ExprId,
    done: &[bool],
    tmp: &mut Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
    depth: u32,
) -> Result<SubNeed, Error> {
    let total: u64 = arms * (w + 1) + 1;
    for r in 0..arms {
        let off: u64 = r * (w + 1);
        let wb: u64 = arms_base + off;
        let tail_has = row_args_reach(q, wb + w, total - off - w, target);
        let (hit, res) = row_vals_vs_exprs_need_sub(
            q, row, CMP_EQ, true, w, av, aa, a_base, wb, target, tail_has, done, tmp, pinned, depth,
        )?;
        if !matches!(hit, SubNeed::Skip) {
            return Ok(hit);
        }
        if !tail_has {
            return Ok(SubNeed::Skip);
        }
        if matches!(res, Val::Int(1)) {
            return Ok(
                if {
                    let e = q.args[(wb + w) as usize];
                    expr_reaches(q, e, target, 0)
                } {
                    {
                        let e = q.args[(wb + w) as usize];
                        sub_needed_in_expr(q, row, e, target, done, tmp, pinned, depth)
                    }?
                } else {
                    SubNeed::Skip
                },
            );
        }
    }
    let ee = q.args[(arms_base + arms * (w + 1)) as usize];
    if expr_reaches(q, ee, target, 0) {
        sub_needed_in_expr(q, row, ee, target, done, tmp, pinned, depth)
    } else {
        Ok(SubNeed::Skip)
    }
}

pub fn row_between_need_sub(
    q: &mut Query,
    row: &RowView<'_>,
    w: u64,
    av: &[Val],
    aa: &[Affinity],
    a_base: Option<u64>,
    lo_base: u64,
    hi_base: u64,
    negated: bool,
    mode: BetweenMode,
    target: ExprId,
    done: &[bool],
    tmp: &mut Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
    depth: u32,
) -> Result<SubNeed, Error> {
    let hi_has = row_args_reach(q, hi_base, w, target);
    let (hit_lo, low) = row_vals_vs_exprs_need_sub(
        q, row, CMP_GE, true, w, av, aa, a_base, lo_base, target, hi_has, done, tmp, pinned, depth,
    )?;
    if !matches!(hit_lo, SubNeed::Skip) {
        return Ok(hit_lo);
    }
    if !hi_has {
        return Ok(SubNeed::Skip);
    }
    if !matches!(mode, BetweenMode::Value) {
        if matches!(low, Val::Int(0)) {
            return Ok(SubNeed::Skip);
        }
        let skip_null = match mode {
            BetweenMode::CondTrue => !negated,
            BetweenMode::CondFalse => negated,
            BetweenMode::Value => false,
        };
        if skip_null && matches!(low, Val::Null) {
            return Ok(SubNeed::Skip);
        }
    }
    let (hit_hi, _) = row_vals_vs_exprs_need_sub(
        q, row, CMP_LE, true, w, av, aa, a_base, hi_base, target, false, done, tmp, pinned, depth,
    )?;
    Ok(hit_hi)
}

pub fn eval_row_subject_need(
    q: &mut Query,
    row: &RowView<'_>,
    base: u64,
    w: u64,
    total: u64,
    target: ExprId,
    done: &[bool],
    tmp: &mut Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
    depth: u32,
) -> Result<(SubNeed, Vec<Val>, bool), Error> {
    let mut av = Vec::with_capacity(w as usize);
    for j in 0..w {
        let ae = q.args[(base + j) as usize];
        if expr_reaches(q, ae, target, 0) {
            let ra = sub_needed_in_expr(q, row, ae, target, done, tmp, pinned, depth)?;
            if !matches!(ra, SubNeed::Skip) {
                return Ok((ra, av, false));
            }
        }
        if !row_args_reach(q, base + j + 1, total - j - 1, target) {
            return Ok((SubNeed::Skip, av, false));
        }
        let v = match eval_and_pin_slot(q, row, ae, done, tmp, pinned)? {
            SlotEval::Val(x) => x,
            SlotEval::Defer(sj) => return Ok((SubNeed::Defer(sj), av, false)),
        };
        av.push(v);
    }
    Ok((SubNeed::Skip, av, true))
}

pub fn sub_needed_in_expr(
    q: &mut Query,
    row: &RowView<'_>,
    e: ExprId,
    target: ExprId,
    done: &[bool],
    tmp: &mut Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
    depth: u32,
) -> Result<SubNeed, Error> {
    sub_needed_in_expr_mode(
        q,
        row,
        e,
        target,
        BetweenMode::Value,
        done,
        tmp,
        pinned,
        depth,
    )
}

pub fn query_exprs_nondet(q: &Query) -> bool {
    for &node in q.exprs.iter() {
        if let ExprKind::Call(c) = node.kind
            && matches!(c.func, Scalar::Core(CoreFn::Random | CoreFn::RandomBlob))
        {
            return true;
        }
    }
    false
}

pub fn pin_expr_val(q: &mut Query, e: ExprId, lv: Val, pinned: &mut Vec<(u32, ExprKind, JsonLit)>) {
    pinned.push((
        e.raw,
        q.exprs[e.raw as usize].kind,
        q.exprs[e.raw as usize].json_lit,
    ));
    q.exprs[e.raw as usize].kind = ExprKind::Lit(lv);
    q.exprs[e.raw as usize].json_lit = JsonLit::None;
}

/// Single-pass classification matching SQLite 3.55.0's syntactic boolean folding:
/// - `LitZero`: syntactic `TK_INTEGER` `0`, empty `IN ()`, and `AND` chains containing `LitZero`
///   (drops sibling AST / clears `EP_Subquery`).
/// - `ConstFalse` / `ConstFalseSub`: `FALSE` and `0 OR 0` (absorbs `AND`, retains `EP_Subquery`
///   under `NOT`/`=`/`ORDER BY` when paired with a subquery).
/// - `ConstTrue` / `ConstTrueSub`: positive syntactic int, `TRUE`, empty `NOT IN ()`, `1 AND 1`,
///   and `OR 1` (absorbs `OR`, retains `EP_Subquery` under `NOT`/`=`/`ORDER BY` when paired with a subquery).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExprEvalClass {
    HasSub,
    Pure,
    LitZero,
    ConstFalse,
    ConstFalseSub,
    ConstTrue,
    ConstTrueSub,
}

pub fn is_sub_bearing(c: ExprEvalClass) -> bool {
    matches!(
        c,
        ExprEvalClass::HasSub | ExprEvalClass::ConstFalseSub | ExprEvalClass::ConstTrueSub
    )
}

pub fn is_const_false(c: ExprEvalClass) -> bool {
    matches!(
        c,
        ExprEvalClass::LitZero | ExprEvalClass::ConstFalse | ExprEvalClass::ConstFalseSub
    )
}

pub fn is_const_true(c: ExprEvalClass) -> bool {
    matches!(c, ExprEvalClass::ConstTrue | ExprEvalClass::ConstTrueSub)
}

pub fn is_syntax_int(q: &Query, raw: u32) -> bool {
    q.syntax_ints.binary_search(&raw).is_ok()
}

/// Caller must already have excluded subquery targets (`EXPR_HINT_SCALAR_SUB`,
/// `EXPR_HINT_LIFTED_IN`, and `find_sub_by_target`).
pub fn plain_const_class(q: &Query, e: ExprId, node: ExprNode) -> Option<ExprEvalClass> {
    if node.from_outer || node.collate.is_some() {
        return None;
    }
    match node.kind {
        ExprKind::Truth(false) => Some(ExprEvalClass::ConstFalse),
        ExprKind::Truth(true) => Some(ExprEvalClass::ConstTrue),
        ExprKind::Lit(Val::Int(v)) => {
            if v >= 0 && v <= 2_147_483_647 && is_syntax_int(q, e.raw) {
                Some(if v == 0 {
                    ExprEvalClass::LitZero
                } else {
                    ExprEvalClass::ConstTrue
                })
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn combine_and_class(ca: ExprEvalClass, cb: ExprEvalClass, drop_ok: bool) -> ExprEvalClass {
    if (matches!(ca, ExprEvalClass::LitZero) || matches!(cb, ExprEvalClass::LitZero)) && drop_ok {
        return ExprEvalClass::LitZero;
    }
    let has_s = is_sub_bearing(ca) || is_sub_bearing(cb);
    if is_const_false(ca) || is_const_false(cb) {
        return if has_s {
            ExprEvalClass::ConstFalseSub
        } else {
            ExprEvalClass::ConstFalse
        };
    }
    if is_const_true(ca) && is_const_true(cb) {
        return if has_s {
            ExprEvalClass::ConstTrueSub
        } else {
            ExprEvalClass::ConstTrue
        };
    }
    if has_s {
        ExprEvalClass::HasSub
    } else {
        ExprEvalClass::Pure
    }
}

pub fn combine_or_class(ca: ExprEvalClass, cb: ExprEvalClass) -> ExprEvalClass {
    let has_s = is_sub_bearing(ca) || is_sub_bearing(cb);
    if is_const_true(ca) || is_const_true(cb) {
        return if has_s {
            ExprEvalClass::ConstTrueSub
        } else {
            ExprEvalClass::ConstTrue
        };
    }
    if is_const_false(ca) && is_const_false(cb) {
        return if has_s {
            ExprEvalClass::ConstFalseSub
        } else {
            ExprEvalClass::ConstFalse
        };
    }
    if has_s {
        ExprEvalClass::HasSub
    } else {
        ExprEvalClass::Pure
    }
}

pub fn apply_coll_class(
    c: ExprEvalClass,
    has_coll: bool,
    allow_root_coll: bool,
    coll_drops_sub: bool,
) -> ExprEvalClass {
    if !has_coll {
        return c;
    }
    if allow_root_coll {
        if !coll_drops_sub {
            return c;
        }
        return match c {
            ExprEvalClass::HasSub => ExprEvalClass::Pure,
            ExprEvalClass::ConstFalseSub => ExprEvalClass::ConstFalse,
            ExprEvalClass::ConstTrueSub => ExprEvalClass::ConstTrue,
            _ => c,
        };
    }
    match c {
        ExprEvalClass::LitZero | ExprEvalClass::ConstFalse | ExprEvalClass::ConstTrue => {
            ExprEvalClass::Pure
        }
        ExprEvalClass::HasSub | ExprEvalClass::ConstFalseSub | ExprEvalClass::ConstTrueSub => {
            if coll_drops_sub {
                ExprEvalClass::Pure
            } else {
                ExprEvalClass::HasSub
            }
        }
        ExprEvalClass::Pure => ExprEvalClass::Pure,
    }
}

pub fn expr_empty_in_has_sub_in(
    q: &Query,
    e: ExprId,
    coll_drops_sub: bool,
    depth: u32,
    memo: &mut EvalMemo,
) -> bool {
    if depth >= MAX_EXPR_DEPTH {
        memo.hit_cap = true;
        return true;
    }
    if depth > memo.max_depth {
        memo.max_depth = depth;
    }
    if e.raw as u64 >= q.exprs.len() as u64 {
        return true;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::InList(x) => eval_slice_has_sub(q, &[x.operand], coll_drops_sub, depth, memo),
        ExprKind::SetTest(x) => {
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                return true;
            };
            (visit_probe && eval_slice_has_sub(q, &[x.probe], coll_drops_sub, depth, memo))
                || eval_args_has_sub(q, base, n, coll_drops_sub, depth, memo)
        }
        _ => false,
    }
}

pub fn empty_in_class_in(
    q: &Query,
    e: ExprId,
    neg: bool,
    has_coll: bool,
    allow_root_coll: bool,
    coll_drops_sub: bool,
    depth: u32,
    memo: &mut EvalMemo,
) -> ExprEvalClass {
    if has_coll && coll_drops_sub && !allow_root_coll {
        return ExprEvalClass::Pure;
    }
    let cache = eval_ep_cache(memo);
    let raw = if !empty_in_has_ep_func_in(q, e, cache, &mut memo.ep) {
        if neg {
            ExprEvalClass::ConstTrue
        } else {
            ExprEvalClass::LitZero
        }
    } else {
        let has_s = expr_empty_in_has_sub_in(q, e, coll_drops_sub, depth, memo);
        if neg {
            if has_s {
                ExprEvalClass::ConstTrueSub
            } else {
                ExprEvalClass::ConstTrue
            }
        } else {
            if has_s {
                ExprEvalClass::ConstFalseSub
            } else {
                ExprEvalClass::ConstFalse
            }
        }
    };
    apply_coll_class(raw, has_coll, allow_root_coll, coll_drops_sub)
}

pub fn empty_in_class(
    q: &Query,
    e: ExprId,
    neg: bool,
    has_coll: bool,
    allow_root_coll: bool,
    coll_drops_sub: bool,
    depth: u32,
) -> ExprEvalClass {
    let mut memo = eval_memo_new();
    empty_in_class_in(
        q,
        e,
        neg,
        has_coll,
        allow_root_coll,
        coll_drops_sub,
        depth,
        &mut memo,
    )
}

pub fn expr_eval_class_in(
    q: &Query,
    e: ExprId,
    allow_root_coll: bool,
    coll_drops_sub: bool,
    depth: u32,
    memo: &mut EvalMemo,
) -> ExprEvalClass {
    if depth >= MAX_EXPR_DEPTH {
        memo.hit_cap = true;
        return ExprEvalClass::HasSub;
    }
    if depth > memo.max_depth {
        memo.max_depth = depth;
    }
    if e.raw as u64 >= q.exprs.len() as u64 {
        return ExprEvalClass::HasSub;
    }
    let node = q.exprs[e.raw as usize];
    let has_coll = node.collate.is_some();
    if (node.hint & (EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN)) != 0
        || find_sub_by_target(q, e).is_some()
    {
        return if has_coll && coll_drops_sub {
            ExprEvalClass::Pure
        } else {
            ExprEvalClass::HasSub
        };
    }
    if let Some(c) = plain_const_class(q, e, node) {
        return c;
    }
    if has_coll && coll_drops_sub && !allow_root_coll && !matches!(node.kind, ExprKind::SetTest(_))
    {
        return ExprEvalClass::Pure;
    }
    if expr_kind_is_eval_leaf(node.kind) {
        return ExprEvalClass::Pure;
    }
    if memo.alias_depth > 0 && !allow_root_coll {
        return eval_cached(q, e, node, coll_drops_sub, depth, memo);
    }
    expr_eval_class_body(q, e, node, allow_root_coll, coll_drops_sub, depth, memo)
}

pub fn expr_eval_class_body(
    q: &Query,
    e: ExprId,
    node: ExprNode,
    allow_root_coll: bool,
    coll_drops_sub: bool,
    depth: u32,
    memo: &mut EvalMemo,
) -> ExprEvalClass {
    let has_coll = node.collate.is_some();
    let next: u32 = depth + 1;
    match node.kind {
        ExprKind::Alias(x) => apply_coll_class(
            eval_alias(q, x, coll_drops_sub, next, memo),
            has_coll,
            allow_root_coll,
            coll_drops_sub,
        ),
        ExprKind::And(a, b) => {
            let ca = expr_eval_class_in(q, a, false, coll_drops_sub, next, memo);
            let cb = expr_eval_class_in(q, b, false, coll_drops_sub, next, memo);
            let drop_ok = if matches!(ca, ExprEvalClass::LitZero) {
                matches!(cb, ExprEvalClass::LitZero)
                    || !{
                        let cache = eval_ep_cache(memo);
                        ep_has_func_in(q, b, 0, cache, &mut memo.ep)
                    }
            } else if matches!(cb, ExprEvalClass::LitZero) {
                !{
                    let cache = eval_ep_cache(memo);
                    ep_has_func_in(q, a, 0, cache, &mut memo.ep)
                }
            } else {
                false
            };
            apply_coll_class(
                combine_and_class(ca, cb, drop_ok),
                has_coll,
                allow_root_coll,
                coll_drops_sub,
            )
        }
        ExprKind::Or(a, b) => apply_coll_class(
            combine_or_class(
                expr_eval_class_in(q, a, false, coll_drops_sub, next, memo),
                expr_eval_class_in(q, b, false, coll_drops_sub, next, memo),
            ),
            has_coll,
            allow_root_coll,
            coll_drops_sub,
        ),
        ExprKind::InList(x) if x.count == 0 => empty_in_class_in(
            q,
            e,
            x.negated,
            has_coll,
            allow_root_coll,
            coll_drops_sub,
            next,
            memo,
        ),
        ExprKind::SetTest(x) => eval_set_test_class(
            q,
            e,
            x,
            has_coll,
            allow_root_coll,
            coll_drops_sub,
            next,
            memo,
        ),
        _ => {
            if (has_coll && coll_drops_sub)
                || !eval_std_child_has_sub(q, node.kind, coll_drops_sub, next, memo)
            {
                ExprEvalClass::Pure
            } else {
                ExprEvalClass::HasSub
            }
        }
    }
}

pub fn expr_eval_class(
    q: &Query,
    e: ExprId,
    allow_root_coll: bool,
    coll_drops_sub: bool,
    depth: u32,
) -> ExprEvalClass {
    let mut memo = eval_memo_new();
    expr_eval_class_in(q, e, allow_root_coll, coll_drops_sub, depth, &mut memo)
}

/// Pin syntactically absorbed `.And`/`.Or` subtrees to `Val.Int(0|1)` in one bottom-up pass
/// before calling `predicate` so bypassed siblings are never evaluated by `eval_expr`.
/// `pin_expr_val` preserves `node.collate`.
pub fn pin_absorbed_consts(
    q: &mut Query,
    e: ExprId,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
    depth: u32,
) -> ExprEvalClass {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return ExprEvalClass::HasSub;
    }
    let node = q.exprs[e.raw as usize];
    let has_coll = node.collate.is_some();
    let sub_idx = find_sub_by_target(q, e);
    let is_sub_target =
        (node.hint & (EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN)) != 0 || sub_idx.is_some();
    if is_sub_target {
        let is_pr = matches!(sub_idx, Some(si) if q.subqueries[si as usize].per_row);
        if matches!(node.kind, ExprKind::Lit(_)) {
            return if has_coll {
                ExprEvalClass::Pure
            } else {
                ExprEvalClass::HasSub
            };
        }
        if is_pr && !matches!(node.kind, ExprKind::SetTest(_)) {
            return if has_coll {
                ExprEvalClass::Pure
            } else {
                ExprEvalClass::HasSub
            };
        }
    }
    if !is_sub_target && let Some(c) = plain_const_class(q, e, node) {
        return c;
    }
    let next: u32 = depth + 1;
    let res = match node.kind {
        ExprKind::Alias(x) => apply_coll_class(
            pin_absorbed_consts(q, x, pinned, next),
            has_coll,
            false,
            true,
        ),
        ExprKind::And(a, b) => {
            let a_fn = expr_has_ep_func(q, a, 0);
            let b_fn = expr_has_ep_func(q, b, 0);
            let ca = pin_absorbed_consts(q, a, pinned, next);
            let cb = pin_absorbed_consts(q, b, pinned, next);
            let drop_ok = if matches!(ca, ExprEvalClass::LitZero) {
                matches!(cb, ExprEvalClass::LitZero) || !b_fn
            } else if matches!(cb, ExprEvalClass::LitZero) {
                !a_fn
            } else {
                false
            };
            let raw = combine_and_class(ca, cb, drop_ok);
            if is_const_false(raw) {
                pin_expr_val(q, e, Val::Int(0), pinned);
            } else if is_const_true(raw) {
                pin_expr_val(q, e, Val::Int(1), pinned);
            }
            apply_coll_class(raw, has_coll, false, true)
        }
        ExprKind::Or(a, b) => {
            let ca = pin_absorbed_consts(q, a, pinned, next);
            let cb = pin_absorbed_consts(q, b, pinned, next);
            let raw = combine_or_class(ca, cb);
            if is_const_true(raw) {
                pin_expr_val(q, e, Val::Int(1), pinned);
            } else if is_const_false(raw) {
                pin_expr_val(q, e, Val::Int(0), pinned);
            }
            apply_coll_class(raw, has_coll, false, true)
        }
        ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            let _ = pin_absorbed_consts(q, x, pinned, next);
            ExprEvalClass::Pure
        }
        ExprKind::IsNull(x) => {
            let _ = pin_absorbed_consts(q, x.operand, pinned, next);
            ExprEvalClass::Pure
        }
        ExprKind::Bin(x) => {
            let _ = pin_absorbed_consts(q, x.lhs, pinned, next);
            let _ = pin_absorbed_consts(q, x.rhs, pinned, next);
            ExprEvalClass::Pure
        }
        ExprKind::Between(x) => {
            let _ = pin_absorbed_consts(q, x.operand, pinned, next);
            let _ = pin_absorbed_consts(q, x.lo, pinned, next);
            let _ = pin_absorbed_consts(q, x.hi, pinned, next);
            ExprEvalClass::Pure
        }
        ExprKind::Like(x) => {
            let _ = pin_absorbed_consts(q, x.operand, pinned, next);
            let _ = pin_absorbed_consts(q, x.pattern, pinned, next);
            if let Some(es) = x.escape {
                let _ = pin_absorbed_consts(q, es, pinned, next);
            }
            ExprEvalClass::Pure
        }
        ExprKind::InList(x) => {
            if x.count == 0 {
                return empty_in_class(q, e, x.negated, has_coll, false, true, next);
            }
            if expr_args_in_bounds(q.args.len() as u64, x.first as u64, x.count as u64) {
                let _ = pin_absorbed_consts(q, x.operand, pinned, next);
                for k in 0..x.count as u64 {
                    let _ = {
                        let e = q.args[(x.first as u64 + k) as usize];
                        pin_absorbed_consts(q, e, pinned, next)
                    };
                }
            }
            ExprEvalClass::Pure
        }
        ExprKind::Call(c) => {
            if expr_args_in_bounds(q.args.len() as u64, c.first as u64, c.count as u64) {
                for k in 0..c.count as u64 {
                    let _ = {
                        let e = q.args[(c.first as u64 + k) as usize];
                        pin_absorbed_consts(q, e, pinned, next)
                    };
                }
            }
            ExprEvalClass::Pure
        }
        ExprKind::SetTest(x) => {
            if let TestKind::RowListIn(neg, 0) = x.kind {
                return empty_in_class(q, e, neg, has_coll, false, true, next);
            }
            if !matches!(x.kind, TestKind::RowHold | TestKind::DeferredErr(_))
                && let Some((base, n, visit_probe)) = set_test_children(q, x)
            {
                if visit_probe {
                    let _ = pin_absorbed_consts(q, x.probe, pinned, next);
                }
                for k in 0..n {
                    let _ = {
                        let e = q.args[(base + k) as usize];
                        pin_absorbed_consts(q, e, pinned, next)
                    };
                }
            }
            ExprEvalClass::Pure
        }
        _ => ExprEvalClass::Pure,
    };
    if is_sub_target && !has_coll {
        ExprEvalClass::HasSub
    } else {
        res
    }
}

pub fn sub_needed_in_expr_mode(
    q: &mut Query,
    row: &RowView<'_>,
    e: ExprId,
    target: ExprId,
    mode: BetweenMode,
    done: &[bool],
    tmp: &mut Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
    depth: u32,
) -> Result<SubNeed, Error> {
    if depth >= MAX_EXPR_DEPTH {
        return Ok(SubNeed::Need);
    }
    if e.raw == target.raw {
        return Ok(SubNeed::Need);
    }
    if !expr_reaches(q, e, target, 0) {
        return Ok(SubNeed::Skip);
    }
    let eff_mode = if q.exprs[e.raw as usize].collate.is_some() {
        BetweenMode::Value
    } else {
        mode
    };
    let next = depth + 1;
    match q.exprs[e.raw as usize].kind {
        ExprKind::And(a, b) => {
            let ca = expr_eval_class(q, a, false, true, 0);
            let cb_nc = expr_eval_class(q, b, false, true, 0);
            if is_const_false(ca) || is_const_false(cb_nc) {
                pin_expr_val(q, e, Val::Int(0), pinned);
                return Ok(SubNeed::Skip);
            }
            let cb = if q.exprs[b.raw as usize].collate.is_some() {
                expr_eval_class(q, b, true, true, 0)
            } else {
                cb_nc
            };
            let swap = is_sub_bearing(ca) && (is_const_false(cb) || !is_sub_bearing(cb));
            let in_a = expr_reaches(q, a, target, 0);
            let in_b = expr_reaches(q, b, target, 0);
            if swap && in_a && !in_b {
                // SQLite evaluates the non-subquery operand of AND before a subquery operand.
                if is_const_false(cb) {
                    pin_expr_val(q, e, Val::Int(0), pinned);
                    return Ok(SubNeed::Skip);
                }
                if let Some(sj) = first_pending_per_row(q, b, done) {
                    return Ok(SubNeed::Defer(sj));
                }
                let _ = pin_absorbed_consts(q, b, pinned, 0);
                tmp.clear();
                let tv = predicate(q, row, b, tmp)?;
                pin_guard_pred(q, b, tv, pinned);
                if matches!(tv, Tri::False) {
                    pin_expr_val(q, e, Val::Int(0), pinned);
                    return Ok(SubNeed::Skip);
                }
                if matches!(tv, Tri::Unknown) && matches!(eff_mode, BetweenMode::CondTrue) {
                    pin_expr_val(q, e, Val::Null, pinned);
                    return Ok(SubNeed::Skip);
                }
                return sub_needed_in_expr_mode(
                    q, row, a, target, eff_mode, done, tmp, pinned, next,
                );
            }
            if swap && in_b && !in_a {
                if is_const_false(cb) {
                    pin_expr_val(q, e, Val::Int(0), pinned);
                    return Ok(SubNeed::Skip);
                }
                return sub_needed_in_expr_mode(
                    q, row, b, target, eff_mode, done, tmp, pinned, next,
                );
            }
            if in_a {
                let ra =
                    sub_needed_in_expr_mode(q, row, a, target, eff_mode, done, tmp, pinned, next)?;
                if !matches!(ra, SubNeed::Skip) {
                    return Ok(ra);
                }
            }
            if !in_b {
                return Ok(SubNeed::Skip);
            }
            if let Some(sj) = first_pending_per_row(q, a, done) {
                return Ok(SubNeed::Defer(sj));
            }
            let _ = pin_absorbed_consts(q, a, pinned, 0);
            tmp.clear();
            let tv = predicate(q, row, a, tmp)?;
            pin_guard_pred(q, a, tv, pinned);
            if matches!(tv, Tri::False)
                || (matches!(tv, Tri::Unknown) && matches!(eff_mode, BetweenMode::CondTrue))
            {
                return Ok(SubNeed::Skip);
            }
            sub_needed_in_expr_mode(q, row, b, target, eff_mode, done, tmp, pinned, next)
        }
        ExprKind::Or(a, b) => {
            let ca = expr_eval_class(q, a, false, true, 0);
            let cb_nc = expr_eval_class(q, b, false, true, 0);
            if is_const_true(ca) || is_const_true(cb_nc) {
                pin_expr_val(q, e, Val::Int(1), pinned);
                return Ok(SubNeed::Skip);
            }
            let cb = if q.exprs[b.raw as usize].collate.is_some() {
                expr_eval_class(q, b, true, true, 0)
            } else {
                cb_nc
            };
            let swap = is_sub_bearing(ca) && (is_const_true(cb) || !is_sub_bearing(cb));
            let in_a = expr_reaches(q, a, target, 0);
            let in_b = expr_reaches(q, b, target, 0);
            if swap && in_a && !in_b {
                // SQLite evaluates the non-subquery operand of OR before a subquery operand.
                if is_const_true(cb) {
                    pin_expr_val(q, e, Val::Int(1), pinned);
                    return Ok(SubNeed::Skip);
                }
                if let Some(sj) = first_pending_per_row(q, b, done) {
                    return Ok(SubNeed::Defer(sj));
                }
                let _ = pin_absorbed_consts(q, b, pinned, 0);
                tmp.clear();
                let tv = predicate(q, row, b, tmp)?;
                pin_guard_pred(q, b, tv, pinned);
                if matches!(tv, Tri::True) {
                    pin_expr_val(q, e, Val::Int(1), pinned);
                    return Ok(SubNeed::Skip);
                }
                if matches!(tv, Tri::Unknown) && matches!(eff_mode, BetweenMode::CondFalse) {
                    pin_expr_val(q, e, Val::Null, pinned);
                    return Ok(SubNeed::Skip);
                }
                return sub_needed_in_expr_mode(
                    q, row, a, target, eff_mode, done, tmp, pinned, next,
                );
            }
            if swap && in_b && !in_a {
                if is_const_true(cb) {
                    pin_expr_val(q, e, Val::Int(1), pinned);
                    return Ok(SubNeed::Skip);
                }
                return sub_needed_in_expr_mode(
                    q, row, b, target, eff_mode, done, tmp, pinned, next,
                );
            }
            if in_a {
                let ra =
                    sub_needed_in_expr_mode(q, row, a, target, eff_mode, done, tmp, pinned, next)?;
                if !matches!(ra, SubNeed::Skip) {
                    return Ok(ra);
                }
            }
            if !in_b {
                return Ok(SubNeed::Skip);
            }
            if let Some(sj) = first_pending_per_row(q, a, done) {
                return Ok(SubNeed::Defer(sj));
            }
            let _ = pin_absorbed_consts(q, a, pinned, 0);
            tmp.clear();
            let tv = predicate(q, row, a, tmp)?;
            pin_guard_pred(q, a, tv, pinned);
            if matches!(tv, Tri::True)
                || (matches!(tv, Tri::Unknown) && matches!(eff_mode, BetweenMode::CondFalse))
            {
                return Ok(SubNeed::Skip);
            }
            sub_needed_in_expr_mode(q, row, b, target, eff_mode, done, tmp, pinned, next)
        }
        ExprKind::Call(c) => {
            let base = c.first as u64;
            let n = c.count as u64;
            if matches!(c.func, Scalar::SimpleCase) && n >= 2 {
                let first = q.args[base as usize];
                if expr_reaches(q, first, target, 0) {
                    return sub_needed_in_expr(q, row, first, target, done, tmp, pinned, next);
                }
                if let Some(sj) = first_pending_per_row(q, first, done) {
                    return Ok(SubNeed::Defer(sj));
                }
                let _ = pin_absorbed_consts(q, first, pinned, 0);
                tmp.clear();
                let base_val = eval_expr(q, row, first, tmp)?;
                pin_guard_val(q, row, first, base_val, tmp, pinned)?;
                let mut k: u64 = 1;
                while k + 1 < n {
                    let when_e = q.args[(base + k) as usize];
                    let then_e = q.args[(base + k + 1) as usize];
                    if expr_reaches(q, when_e, target, 0) {
                        return sub_needed_in_expr(q, row, when_e, target, done, tmp, pinned, next);
                    }
                    if let Some(sj) = first_pending_per_row(q, when_e, done) {
                        return Ok(SubNeed::Defer(sj));
                    }
                    let _ = pin_absorbed_consts(q, when_e, pinned, 0);
                    let wv = eval_expr(q, row, when_e, tmp)?;
                    pin_guard_val(q, row, when_e, wv, tmp, pinned)?;
                    let buf = row.buf(q, tmp);
                    if compare(
                        base_val,
                        q.facts[first.raw as usize].aff,
                        wv,
                        q.facts[when_e.raw as usize].aff,
                        comparison_coll(q, first, when_e),
                        buf,
                    ) == Some(Ordering::Equal)
                    {
                        return sub_needed_in_expr_mode(
                            q,
                            row,
                            then_e,
                            target,
                            BetweenMode::Value,
                            done,
                            tmp,
                            pinned,
                            next,
                        );
                    }
                    k += 2;
                }
                if k < n {
                    return {
                        let e = q.args[(base + k) as usize];
                        sub_needed_in_expr_mode(
                            q,
                            row,
                            e,
                            target,
                            BetweenMode::Value,
                            done,
                            tmp,
                            pinned,
                            next,
                        )
                    };
                }
                return Ok(SubNeed::Skip);
            }
            if matches!(c.func, Scalar::SearchedCase | Scalar::If) {
                let mut k: u64 = 0;
                while k + 1 < n {
                    let cond = q.args[(base + k) as usize];
                    let then_e = q.args[(base + k + 1) as usize];
                    if expr_reaches(q, cond, target, 0) {
                        return sub_needed_in_expr_mode(
                            q,
                            row,
                            cond,
                            target,
                            BetweenMode::CondTrue,
                            done,
                            tmp,
                            pinned,
                            next,
                        );
                    }
                    if let Some(sj) = first_pending_per_row(q, cond, done) {
                        return Ok(SubNeed::Defer(sj));
                    }
                    let _ = pin_absorbed_consts(q, cond, pinned, 0);
                    tmp.clear();
                    let tv = predicate(q, row, cond, tmp)?;
                    pin_guard_pred(q, cond, tv, pinned);
                    if matches!(tv, Tri::True) {
                        return sub_needed_in_expr_mode(
                            q,
                            row,
                            then_e,
                            target,
                            BetweenMode::Value,
                            done,
                            tmp,
                            pinned,
                            next,
                        );
                    }
                    k += 2;
                }
                if k < n {
                    return {
                        let e = q.args[(base + k) as usize];
                        sub_needed_in_expr_mode(
                            q,
                            row,
                            e,
                            target,
                            BetweenMode::Value,
                            done,
                            tmp,
                            pinned,
                            next,
                        )
                    };
                }
                return Ok(SubNeed::Skip);
            }
            if matches!(c.func, Scalar::Coalesce) {
                for k in 0..n {
                    let ae = q.args[(base + k) as usize];
                    if expr_reaches(q, ae, target, 0) {
                        return sub_needed_in_expr(q, row, ae, target, done, tmp, pinned, next);
                    }
                    if let Some(sj) = first_pending_per_row(q, ae, done) {
                        return Ok(SubNeed::Defer(sj));
                    }
                    let _ = pin_absorbed_consts(q, ae, pinned, 0);
                    tmp.clear();
                    let v = eval_expr(q, row, ae, tmp)?;
                    pin_guard_val(q, row, ae, v, tmp, pinned)?;
                    if !matches!(v, Val::Null) {
                        return Ok(SubNeed::Skip);
                    }
                }
                return Ok(SubNeed::Skip);
            }
            for k in 0..n {
                let rk = {
                    let e = q.args[(base + k) as usize];
                    sub_needed_in_expr(q, row, e, target, done, tmp, pinned, next)
                }?;
                if !matches!(rk, SubNeed::Skip) {
                    return Ok(rk);
                }
            }
            Ok(SubNeed::Skip)
        }
        ExprKind::Alias(a) => {
            let amode = if (q.exprs[e.raw as usize].hint & EXPR_HINT_STRIP_DECL_COLL) != 0 {
                BetweenMode::Value
            } else {
                eff_mode
            };
            sub_needed_in_expr_mode(q, row, a, target, amode, done, tmp, pinned, next)
        }
        ExprKind::Not(a) => {
            let flipped = match eff_mode {
                BetweenMode::CondTrue => BetweenMode::CondFalse,
                BetweenMode::CondFalse => BetweenMode::CondTrue,
                BetweenMode::Value => BetweenMode::Value,
            };
            sub_needed_in_expr_mode(q, row, a, target, flipped, done, tmp, pinned, next)
        }
        ExprKind::Neg(a) | ExprKind::Positive(a) => sub_needed_in_expr_mode(
            q,
            row,
            a,
            target,
            BetweenMode::Value,
            done,
            tmp,
            pinned,
            next,
        ),
        ExprKind::Bin(bn) => {
            let lmode = if !matches!(eff_mode, BetweenMode::Value)
                && (bn.op == CMP_IS || bn.op == CMP_IS_NOT)
            {
                match expr_truth_literal(q, bn.rhs) {
                    Some(want) => {
                        if want {
                            BetweenMode::CondTrue
                        } else {
                            BetweenMode::CondFalse
                        }
                    }
                    None => BetweenMode::Value,
                }
            } else {
                BetweenMode::Value
            };
            let rl =
                sub_needed_in_expr_mode(q, row, bn.lhs, target, lmode, done, tmp, pinned, next)?;
            if !matches!(rl, SubNeed::Skip) {
                return Ok(rl);
            }
            sub_needed_in_expr_mode(
                q,
                row,
                bn.rhs,
                target,
                BetweenMode::Value,
                done,
                tmp,
                pinned,
                next,
            )
        }
        ExprKind::IsNull(ba) => sub_needed_in_expr_mode(
            q,
            row,
            ba.operand,
            target,
            BetweenMode::Value,
            done,
            tmp,
            pinned,
            next,
        ),
        ExprKind::Between(bt) => {
            if expr_reaches(q, bt.operand, target, 0) {
                return sub_needed_in_expr_mode(
                    q,
                    row,
                    bt.operand,
                    target,
                    BetweenMode::Value,
                    done,
                    tmp,
                    pinned,
                    next,
                );
            }
            if expr_reaches(q, bt.lo, target, 0) {
                return sub_needed_in_expr_mode(
                    q,
                    row,
                    bt.lo,
                    target,
                    BetweenMode::Value,
                    done,
                    tmp,
                    pinned,
                    next,
                );
            }
            if !expr_reaches(q, bt.hi, target, 0) {
                return Ok(SubNeed::Skip);
            }
            let hint = q.exprs[e.raw as usize].hint;
            let bmode = if (hint & EXPR_HINT_BET_TRUE) != 0 {
                BetweenMode::CondTrue
            } else if (hint & EXPR_HINT_BET_FALSE) != 0 {
                BetweenMode::CondFalse
            } else {
                eff_mode
            };
            if !matches!(bmode, BetweenMode::Value) {
                let av = match eval_and_pin_slot(q, row, bt.operand, done, tmp, pinned)? {
                    SlotEval::Val(v) => v,
                    SlotEval::Defer(sj) => return Ok(SubNeed::Defer(sj)),
                };
                let lv = match eval_and_pin_slot(q, row, bt.lo, done, tmp, pinned)? {
                    SlotEval::Val(v) => v,
                    SlotEval::Defer(sj) => return Ok(SubNeed::Defer(sj)),
                };
                let low = compare(
                    av,
                    q.facts[bt.operand.raw as usize].aff,
                    lv,
                    q.facts[bt.lo.raw as usize].aff,
                    comparison_coll(q, bt.operand, bt.lo),
                    row.buf(q, tmp),
                );
                if low == Some(Ordering::Less) {
                    return Ok(SubNeed::Skip);
                }
                let skip_null = match bmode {
                    BetweenMode::CondTrue => !bt.negated,
                    BetweenMode::CondFalse => bt.negated,
                    BetweenMode::Value => false,
                };
                if skip_null && low.is_none() {
                    return Ok(SubNeed::Skip);
                }
            }
            sub_needed_in_expr_mode(
                q,
                row,
                bt.hi,
                target,
                BetweenMode::Value,
                done,
                tmp,
                pinned,
                next,
            )
        }
        ExprKind::Like(lk) => {
            let r0 = sub_needed_in_expr_mode(
                q,
                row,
                lk.operand,
                target,
                BetweenMode::Value,
                done,
                tmp,
                pinned,
                next,
            )?;
            if !matches!(r0, SubNeed::Skip) {
                return Ok(r0);
            }
            let r1 = sub_needed_in_expr_mode(
                q,
                row,
                lk.pattern,
                target,
                BetweenMode::Value,
                done,
                tmp,
                pinned,
                next,
            )?;
            if !matches!(r1, SubNeed::Skip) {
                return Ok(r1);
            }
            if let Some(es) = lk.escape {
                sub_needed_in_expr_mode(
                    q,
                    row,
                    es,
                    target,
                    BetweenMode::Value,
                    done,
                    tmp,
                    pinned,
                    next,
                )
            } else {
                Ok(SubNeed::Skip)
            }
        }
        ExprKind::InList(il) => {
            let n = il.count as u64;
            if n == 0 {
                return Ok(SubNeed::Skip);
            }
            if expr_reaches(q, il.operand, target, 0) {
                return sub_needed_in_expr_mode(
                    q,
                    row,
                    il.operand,
                    target,
                    BetweenMode::Value,
                    done,
                    tmp,
                    pinned,
                    next,
                );
            }
            let base = il.first as u64;
            if !row_args_reach(q, base, n, target) {
                return Ok(SubNeed::Skip);
            }
            let lhs = match eval_and_pin_slot(q, row, il.operand, done, tmp, pinned)? {
                SlotEval::Val(v) => v,
                SlotEval::Defer(sj) => return Ok(SubNeed::Defer(sj)),
            };
            let aff = q.facts[il.operand.raw as usize].aff;
            let coll = expr_coll(q, il.operand);
            for k in 0..n {
                let item = q.args[(base + k) as usize];
                if expr_reaches(q, item, target, 0) {
                    return sub_needed_in_expr_mode(
                        q,
                        row,
                        item,
                        target,
                        BetweenMode::Value,
                        done,
                        tmp,
                        pinned,
                        next,
                    );
                }
                if !row_args_reach(q, base + k + 1, n - k - 1, target) {
                    return Ok(SubNeed::Skip);
                }
                let iv = match eval_and_pin_slot(q, row, item, done, tmp, pinned)? {
                    SlotEval::Val(v) => v,
                    SlotEval::Defer(sj) => return Ok(SubNeed::Defer(sj)),
                };
                if !matches!(lhs, Val::Null)
                    && compare(lhs, aff, iv, Affinity::None, coll, row.buf(q, tmp))
                        == Some(Ordering::Equal)
                {
                    return Ok(SubNeed::Skip);
                }
            }
            Ok(SubNeed::Skip)
        }
        ExprKind::SetTest(x) => {
            if matches!(x.kind, TestKind::RowListIn(_, 0)) {
                return Ok(SubNeed::Skip);
            }
            let Some((base, n, visit_probe)) = set_test_children(q, x) else {
                return Ok(if x.id == u32::MAX {
                    if expr_reaches(q, x.probe, target, 0) {
                        sub_needed_in_expr(q, row, x.probe, target, done, tmp, pinned, next)?
                    } else {
                        SubNeed::Skip
                    }
                } else {
                    SubNeed::Need
                });
            };
            if visit_probe && expr_reaches(q, x.probe, target, 0) {
                let rp = sub_needed_in_expr(q, row, x.probe, target, done, tmp, pinned, next)?;
                if !matches!(rp, SubNeed::Skip) {
                    return Ok(rp);
                }
            }
            if (x.id as u64) < q.sets.len() as u64 {
                let set = &q.sets[x.id as usize];
                let w = set.width as u64;
                if !row_args_reach(q, base, n, target) {
                    return Ok(SubNeed::Skip);
                }
                match x.kind {
                    TestKind::RowListCmp(op) => {
                        return row_exprs_need_sub(
                            q,
                            row,
                            op,
                            w,
                            base,
                            base + w,
                            target,
                            done,
                            tmp,
                            pinned,
                            next,
                        );
                    }
                    TestKind::RowSubCmp(op, swapped) => {
                        let sk = set.keys.clone();
                        let sa = set.cols_aff.clone();
                        let (hit, _) = row_vals_vs_exprs_need_sub(
                            q, row, op, swapped, w, &sk, &sa, None, base, target, false, done, tmp,
                            pinned, next,
                        )?;
                        return Ok(hit);
                    }
                    TestKind::RowCase(arms) => {
                        let (hit, av, cont) = eval_row_subject_need(
                            q, row, base, w, n, target, done, tmp, pinned, next,
                        )?;
                        if !matches!(hit, SubNeed::Skip) || !cont {
                            return Ok(hit);
                        }
                        let aa = tuple_affs(q, base, w);
                        return row_case_need_sub(
                            q,
                            row,
                            w,
                            &av,
                            &aa,
                            Some(base),
                            base + w,
                            arms as u64,
                            target,
                            done,
                            tmp,
                            pinned,
                            next,
                        );
                    }
                    TestKind::RowSubCase(arms) => {
                        let sk = set.keys.clone();
                        let sa = set.cols_aff.clone();
                        return row_case_need_sub(
                            q,
                            row,
                            w,
                            &sk,
                            &sa,
                            None,
                            base,
                            arms as u64,
                            target,
                            done,
                            tmp,
                            pinned,
                            next,
                        );
                    }
                    TestKind::RowListBetween(negated) => {
                        let bmode = set.between_mode;
                        let (hit, av, cont) = eval_row_subject_need(
                            q, row, base, w, n, target, done, tmp, pinned, next,
                        )?;
                        if !matches!(hit, SubNeed::Skip) || !cont {
                            return Ok(hit);
                        }
                        let aa = tuple_affs(q, base, w);
                        return row_between_need_sub(
                            q,
                            row,
                            w,
                            &av,
                            &aa,
                            Some(base),
                            base + w,
                            base + w * 2,
                            negated,
                            bmode,
                            target,
                            done,
                            tmp,
                            pinned,
                            next,
                        );
                    }
                    TestKind::RowSubBetween(negated) => {
                        let bmode = set.between_mode;
                        let sk = set.keys.clone();
                        let sa = set.cols_aff.clone();
                        return row_between_need_sub(
                            q,
                            row,
                            w,
                            &sk,
                            &sa,
                            None,
                            base,
                            base + w,
                            negated,
                            bmode,
                            target,
                            done,
                            tmp,
                            pinned,
                            next,
                        );
                    }
                    TestKind::RowScalar(op, swapped, _) => {
                        let kv = match eval_and_pin_slot(q, row, x.probe, done, tmp, pinned)? {
                            SlotEval::Val(v) => v,
                            SlotEval::Defer(sj) => return Ok(SubNeed::Defer(sj)),
                        };
                        let set_p = &q.sets[x.id as usize];
                        let hit_row = lookup_row_scalar(set_p, kv, row.payload, &q.lits, tmp)?;
                        let sk = match hit_row {
                            Some(at) => {
                                let mut v = Vec::with_capacity(w as usize);
                                for k in 0..w {
                                    v.push(set_p.payload[(at * w + k) as usize]);
                                }
                                v
                            }
                            None => Vec::new(),
                        };
                        let sa = set_p.cols_aff.clone();
                        let (hit, _) = row_vals_vs_exprs_need_sub(
                            q, row, op, swapped, w, &sk, &sa, None, base, target, false, done, tmp,
                            pinned, next,
                        )?;
                        return Ok(hit);
                    }
                    _ => {
                        for k in 0..n {
                            let ae = q.args[(base + k) as usize];
                            if expr_reaches(q, ae, target, 0) {
                                let rk = sub_needed_in_expr(
                                    q, row, ae, target, done, tmp, pinned, next,
                                )?;
                                if !matches!(rk, SubNeed::Skip) {
                                    return Ok(rk);
                                }
                            }
                        }
                    }
                }
            }
            Ok(SubNeed::Skip)
        }
        _ => Ok(SubNeed::Need),
    }
}

pub fn enclosing_sub_slot(q: &Query, sub: &Subquery, cur: ExprId) -> Option<ExprId> {
    if let SubqueryKind::Membership(operand, _) = sub.kind
        && expr_reaches(q, operand, cur, 0)
    {
        return Some(operand);
    }
    if sub.row_count >= 2 && sub.row_pair == 0 {
        let n = sub_arg_count(sub);
        let base = sub.row_first as u64;
        for k in 0..n {
            let arg = q.args[(base + k) as usize];
            if expr_reaches(q, arg, cur, 0) {
                return Some(arg);
            }
        }
    }
    None
}

pub fn sub_needed_for_proj(
    q: &mut Query,
    row: &RowView<'_>,
    target: ExprId,
    done: &[bool],
    tmp: &mut Bytes,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
) -> Result<SubNeed, Error> {
    let mut chain: Vec<(ExprId, ExprId)> = Vec::new();
    let mut cur = target;
    let mut steps: u64 = 0;
    while steps < q.subqueries.len() as u64 {
        let Some((nt, _)) = enclosing_sub_step(q, cur) else {
            break;
        };
        if let Some(idx) = find_sub_by_target(q, nt) {
            if matches!(q.exprs[nt.raw as usize].kind, ExprKind::SetTest(_)) {
                chain.push((nt, cur));
            } else if let Some(slot_e) = enclosing_sub_slot(q, &q.subqueries[idx as usize], cur) {
                chain.push((slot_e, cur));
            }
        }
        cur = nt;
        steps += 1;
    }
    let mut in_proj: SubNeed = SubNeed::Skip;
    for ci in 0..q.cols.len() as u64 {
        let rc = {
            let e = q.cols[ci as usize].expr;
            sub_needed_in_expr(q, row, e, cur, done, tmp, pinned, 0)
        }?;
        if matches!(rc, SubNeed::Defer(_)) {
            return Ok(rc);
        }
        if matches!(rc, SubNeed::Need) {
            in_proj = SubNeed::Need;
            break;
        }
    }
    if matches!(in_proj, SubNeed::Skip) {
        return Ok(SubNeed::Skip);
    }
    let mut k = chain.len() as u64;
    while k > 0 {
        k -= 1;
        let (operand, child_t) = chain[k as usize];
        let rk = sub_needed_in_expr(q, row, operand, child_t, done, tmp, pinned, 0)?;
        if !matches!(rk, SubNeed::Need) {
            return Ok(rk);
        }
    }
    Ok(SubNeed::Need)
}

pub fn reset_per_row_state(
    q: &mut Query,
    env: &mut Scope<'_>,
    pinned: &mut Vec<(u32, ExprKind, JsonLit)>,
    base_lits: u64,
    base_sets: u64,
    set_charge: &mut u64,
    saved_orefs: u64,
) {
    restore_pinned(q, pinned);
    q.lits.truncate(base_lits as usize);
    q.sets.truncate(base_sets as usize);
    env.retained -= *set_charge;
    *set_charge = 0;
    truncate_outer_refs(env, saved_orefs);
    for si in 0..q.subqueries.len() as u64 {
        if q.subqueries[si as usize].per_row {
            let tr = q.subqueries[si as usize].target.raw;
            q.exprs[tr as usize].kind = ExprKind::Lit(Val::Null);
            q.exprs[tr as usize].json_lit = JsonLit::None;
        }
    }
}

pub fn run_correlated_rows(
    p: &mut Pager,
    q: &mut Query,
    t: TableRef<'_>,
    s: &Schema,
    env: &mut Scope<'_>,
    ids: &[u64],
    index: Option<IndexPlan>,
    mode: Run<'_>,
    rel: &mut Relation,
    out: &mut Output,
) -> Result<Outcome, Error> {
    let mut mat = relation();
    // Compute while q.order is still unpinned so pinning absorbed constants cannot mask subtype stripping.
    let order_strips = order_strips_tvf_subtype(q, t);
    let scan_out = {
        let q_saved_o = q.outer.take();
        let q_saved_e = std::mem::take(&mut q.outer_extra);
        let q_saved_refs = std::mem::take(&mut q.outer_refs);
        let q_saved_need = std::mem::take(&mut q.per_row_need_cols);
        let q_saved_trk = std::mem::take(&mut q.outer_track);
        let mut q_scan = q.clone();
        q.outer = q_saved_o;
        q.outer_extra = q_saved_e;
        q.outer_refs = q_saved_refs;
        q.per_row_need_cols = q_saved_need;
        q.outer_track = q_saved_trk;
        q_scan.has_per_row_sub = false;
        q_scan.group_by.clear();
        q_scan.having = None;
        q_scan.distinct = false;
        q_scan.has_agg = false;
        q_scan.agg_args.clear();
        q_scan.windows.clear();
        q_scan.window_defs.clear();
        q_scan.win_orders.clear();
        q_scan.skip_proj = 0;
        q_scan.stream = false;
        q_scan.defer_key_err = false;
        q_scan.cols.clear();
        let order_uses_per_row = 'find_10: {
            for &ok in q.order.iter() {
                let hit = 'find_11: {
                    for sub in q.subqueries.iter() {
                        if sub.per_row && {
                            let target = enclosing_sub_target(q, sub.target);
                            expr_reaches(q, ok.expr, target, 0)
                        } {
                            break 'find_11 true;
                        }
                    }
                    false
                };
                if hit {
                    break 'find_10 true;
                }
            }
            false
        };
        if !q.distinct && !order_uses_per_row {
            q_scan.limit = q.limit;
            q_scan.offset = q.offset;
            if q.order.is_empty() && q.offset == 0 && q.skip_proj > 0 {
                q_scan.skip_proj = q.skip_proj;
            }
            q.order.clear();
            q.limit = None;
            q.offset = 0;
            q.skip_proj = 0;
        } else {
            q_scan.order.clear();
            q_scan.limit = None;
            q_scan.offset = 0;
        }
        let rid_e = push_node(
            &mut q_scan,
            if t.root != 0 && !t.without_rowid {
                ExprKind::Rowid
            } else {
                ExprKind::Lit(Val::Int(0))
            },
        );
        q_scan.facts.push(ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        });
        q_scan.cols.push(ProjCol {
            expr: rid_e,
            alias: None,
            is_star: false,
            label: Str::new(),
        });
        let mut need_col = vec![false; t.cols.len()];
        for &node in q.exprs.iter() {
            match node.kind {
                ExprKind::Col(ci) => {
                    if (ci as u64) < t.cols.len() as u64 {
                        need_col[ci as usize] = true;
                    }
                }
                ExprKind::CmpCol(x) => {
                    if (x.col as u64) < t.cols.len() as u64 {
                        need_col[x.col as usize] = true;
                    }
                }
                _ => {}
            }
        }
        if let Some(ra) = t.rowid_alias
            && (ra as u64) < t.cols.len() as u64
        {
            need_col[ra as usize] = true;
        }
        for ci in 0..t.cols.len() as u64 {
            if need_col[ci as usize] {
                continue;
            }
            if matches!(t.cols[ci as usize].visibility, Visibility::Rowid)
                || (ci < q.per_row_need_cols.len() as u64 && q.per_row_need_cols[ci as usize])
            {
                need_col[ci as usize] = true;
            }
        }
        for ci in 0..t.cols.len() as u64 {
            if need_col[ci as usize]
                && t.cols[ci as usize].is_json_tvf_val
                && ci + 2 < t.cols.len() as u64
            {
                need_col[(ci + 2) as usize] = true;
            }
        }
        for ci in 0..t.cols.len() as u64 {
            let ce = push_node(
                &mut q_scan,
                if need_col[ci as usize] {
                    ExprKind::Col(ci as u32)
                } else {
                    ExprKind::Lit(Val::Null)
                },
            );
            q_scan.facts.push(ExprFacts {
                aff: Affinity::None,
                declared: None,
                explicit: None,
                ep_collate: false,
                depth: 1,
                aggregate: false,
                window: false,
                need: 0,
            });
            q_scan.cols.push(ProjCol {
                expr: ce,
                alias: None,
                is_star: false,
                label: Str::new(),
            });
        }
        q_scan.need = t.cols.len() as u64;
        q_scan.need_cmp = t.cols.len() as u64;
        q_scan.resident = resident_slots(&q_scan, t);
        let mut msink = Output::memory();
        let scan_mode = Run {
            destination: Destination::Typed,
            depth: mode.depth + 1,
            header: false,
            pull: false,
            exists_only: false,
            trusted_indexes: mode.trusted_indexes,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        };
        run_plan(
            p,
            &mut q_scan,
            t,
            s,
            env,
            ids,
            index,
            scan_mode,
            &mut mat,
            &mut msink,
        )?
    };
    let mat_charge = mat.retained;
    if mat_charge > 0 {
        charge(&mut env.retained, mat_charge)?;
    }
    let result: Result<_, Error> = (|| {
        q.filter = None;
        q.defer_filter = None;
        q.stream = false;
        let mut acc = accumulator_with_key(q, mode.header, env.hash_key);
        let base_lits = q.lits.len() as u64;
        let base_sets = q.sets.len() as u64;
        let saved_o = env.outer.take();
        let saved_e = std::mem::take(&mut env.outer_extra);
        let prev_bytes = outer_pair_bytes(&saved_o, &saved_e);
        let mut row_charge: u64 = 0;
        let mut set_charge: u64 = 0;
        let mut pinned: Vec<(u32, ExprKind, JsonLit)> = Vec::new();
        let saved_stmts = env.statements;
        let saved_spec = env.spec_work;
        let mut max_stmts = saved_stmts;
        let mut max_spec = saved_spec;
        let saved_desc = env.describe_only;
        let saved_floor = env.cte_cache_floor;
        let saved_track = env.tracking;
        let saved_used = env.used_outer;
        let saved_min_nt = env.min_non_trig_depth;
        let saved_min_d = env.min_outer_depth;
        let saved_orefs = env.outer_refs.len() as u64;
        env.describe_only = false;
        env.cte_cache_floor = saved_floor.max(env.bindings.len() as u64);
        env.tracking = false;
        let mut cur_depth: u32 = match &saved_o {
            Some(po) => po.depth + 1,
            None => 0,
        };
        for pe in saved_e.iter() {
            if pe.depth + 1 > cur_depth {
                cur_depth = pe.depth + 1;
            }
        }
        let mut min_seen = u32::MAX;
        let mut min_nt_seen = u32::MAX;
        let loop_res = 'try_12: {
            let mut row_bytes = Bytes::new();
            let mut lend_vals = Vec::with_capacity(t.cols.len());
            for ri in 0..mat.rows.len() as u64 {
                if acc.stopped {
                    break;
                }
                let rvals = &mat.rows[ri as usize].vals;
                if rvals.len() < 1 + t.cols.len() {
                    break 'try_12 Err(Error::Corrupt);
                }
                let rid: i64 = match &rvals[0] {
                    OwnedVal::Int(n) => *n,
                    _ => 0,
                };
                let cvals = &rvals[1..(1 + t.cols.len() as u64) as usize];
                row_bytes.clear();
                lend_vals.clear();
                for ci in 0..t.cols.len() as u64 {
                    lend_vals.push(match lend_join_val(&cvals[ci as usize], &mut row_bytes) {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    });
                }
                let rv = RowView {
                    table: t,
                    payload: &row_bytes,
                    types: &[],
                    offsets: &[],
                    values: &lend_vals,
                    aggs: &[],
                    rowid: rid,
                    sql: q.sql,
                    wins: None,
                    missing: false,
                };
                env.outer = None;
                env.outer_extra = Vec::new();
                env.retained -= row_charge;
                row_charge = 0;
                let mut need_row = prev_bytes;
                for cv in cvals.iter() {
                    let vb = binding_bytes(cv);
                    need_row = if vb > u64::MAX - need_row {
                        u64::MAX
                    } else {
                        need_row + vb
                    };
                }
                if need_row > 0 {
                    match charge(&mut env.retained, need_row) {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    };
                    row_charge = need_row;
                }
                let (no, ne, _) =
                    build_row_outer_scopes(q, t, rid, cvals, &saved_o, &saved_e, s, false, false);
                env.outer = no;
                env.outer_extra = ne;
                env.statements = saved_stmts;
                env.spec_work = saved_spec;
                let saved_row_td = enter_temp_desc(env);
                let mut done = vec![false; q.subqueries.len()];
                let mut in_stack = vec![false; q.subqueries.len()];
                let mut stack: Vec<u64> = Vec::new();
                let sub_res = 'try_13: {
                    for root_si in 0..q.subqueries.len() as u64 {
                        if !q.subqueries[root_si as usize].per_row || done[root_si as usize] {
                            continue;
                        }
                        in_stack[root_si as usize] = true;
                        stack.push(root_si);
                        while !stack.is_empty() {
                            let si = stack[stack.len() - 1];
                            let target = q.subqueries[si as usize].target;
                            let need = match sub_needed_for_proj(
                                q,
                                &rv,
                                target,
                                &done,
                                &mut acc.tmp,
                                &mut pinned,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_13 Err(e),
                            };
                            if let SubNeed::Defer(sj) = need
                                && sj < done.len() as u64
                                && q.subqueries[sj as usize].per_row
                                && !done[sj as usize]
                                && !in_stack[sj as usize]
                            {
                                in_stack[sj as usize] = true;
                                stack.push(sj);
                                continue;
                            }
                            stack.truncate(stack.len() - 1);
                            in_stack[si as usize] = false;
                            done[si as usize] = true;
                            if matches!(need, SubNeed::Skip) {
                                q.exprs[target.raw as usize].kind = ExprKind::Lit(Val::Null);
                                q.exprs[target.raw as usize].json_lit = JsonLit::None;
                                continue;
                            }
                            if env.correlated_execs >= MAX_CORRELATED_EXECS {
                                break 'try_13 Err(Error::ResourceLimit);
                            }
                            env.correlated_execs += 1;
                            env.used_outer = false;
                            env.min_non_trig_depth = u32::MAX;
                            env.min_outer_depth = u32::MAX;
                            let kind = q.subqueries[si as usize].kind;
                            let mut child = match parse_subquery(&q.subqueries[si as usize], env) {
                                Ok(v) => v,
                                Err(e) => break 'try_13 Err(e),
                            };
                            let mut c_charge: u64 = 0;
                            let result: Result<_, Error> = (|| {
                                let (co, ce, cb) = charge_clone_outer_pair(
                                    &mut env.retained,
                                    &env.outer,
                                    &env.outer_extra,
                                    mode.depth + 1,
                                )?;
                                child.outer = co;
                                child.outer_extra = ce;
                                c_charge = cb;
                                if !matches!(kind, SubqueryKind::Membership(..)) {
                                    clamp_single_row(&mut child);
                                }
                                let mut srel = relation();
                                let mut ssink = Output::memory();
                                let _ = run_query(
                                    p,
                                    &mut child,
                                    s,
                                    env,
                                    Run {
                                        destination: Destination::Typed,
                                        depth: mode.depth + 1,
                                        exists_only: matches!(kind, SubqueryKind::Exists),
                                        trusted_indexes: mode.trusted_indexes,
                                        header: false,
                                        pull: false,
                                        key_proj: KeyProj::None,
                                        pushed: PushedRef::Absent,
                                    },
                                    &mut srel,
                                    &mut ssink,
                                )?;
                                child.outer = None;
                                child.outer_extra = Vec::new();
                                env.retained -= c_charge;
                                c_charge = 0;
                                if env.used_outer && env.min_outer_depth < min_seen {
                                    min_seen = env.min_outer_depth;
                                }
                                if env.min_non_trig_depth < min_nt_seen {
                                    min_nt_seen = env.min_non_trig_depth;
                                }
                                if let SubqueryKind::Membership(e, negated) = kind {
                                    bind_set(q, target, e, TestKind::In(negated), false, &srel)?;
                                    let sid = q.sets.len() as u64 - 1;
                                    q.sets[sid as usize].hash_key = env.hash_key;
                                    let ExprKind::SetTest(lookup) =
                                        q.exprs[target.raw as usize].kind
                                    else {
                                        return Err(Error::Corrupt);
                                    };
                                    let before_idx = env.retained;
                                    let idx_res = {
                                        let f = q.facts[lookup.probe.raw as usize];
                                        index_set(
                                            f,
                                            lookup,
                                            &q.lits,
                                            &mut q.sets[lookup.id as usize],
                                            &mut env.retained,
                                        )
                                    };
                                    set_charge += env.retained - before_idx;
                                    if let Err(ie) = idx_res {
                                        return Err(ie);
                                    };
                                    Ok(())
                                } else {
                                    bind_result(q, target, kind, &srel)
                                }
                            })();
                            env.retained -= c_charge;
                            match result {
                                Ok(v) => v,
                                Err(e) => break 'try_13 Err(e),
                            };
                        }
                    }
                    Ok(())
                };
                restore_temp_desc(env, saved_row_td);
                if let Err(se) = sub_res {
                    break 'try_12 Err(se);
                }
                if env.statements > max_stmts {
                    max_stmts = env.statements;
                }
                if env.spec_work > max_spec {
                    max_spec = env.spec_work;
                }
                for ci in 0..q.cols.len() as u64 {
                    let _ = {
                        let e = q.cols[ci as usize].expr;
                        pin_absorbed_consts(q, e, &mut pinned, 0)
                    };
                }
                for oi in 0..q.order.len() as u64 {
                    let _ = {
                        let e = q.order[oi as usize].expr;
                        pin_absorbed_consts(q, e, &mut pinned, 0)
                    };
                }
                match emit(p, q, &rv, no_tail(), &mut acc, out) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                reset_per_row_state(
                    q,
                    env,
                    &mut pinned,
                    base_lits,
                    base_sets,
                    &mut set_charge,
                    saved_orefs,
                );
            }
            Ok(())
        };
        if env.statements > max_stmts {
            max_stmts = env.statements;
        }
        if env.spec_work > max_spec {
            max_spec = env.spec_work;
        }
        reset_per_row_state(
            q,
            env,
            &mut pinned,
            base_lits,
            base_sets,
            &mut set_charge,
            saved_orefs,
        );
        env.outer = saved_o;
        env.outer_extra = saved_e;
        env.retained -= row_charge;
        env.statements = max_stmts;
        env.spec_work = max_spec;
        env.describe_only = saved_desc;
        env.cte_cache_floor = saved_floor;
        env.tracking = saved_track;
        if min_seen < cur_depth {
            q.uses_outer = true;
            if min_seen < q.min_outer_depth {
                q.min_outer_depth = min_seen;
            }
            env.used_outer = true;
            env.min_outer_depth = saved_min_d.min(min_seen);
            if min_nt_seen < cur_depth {
                if min_nt_seen < q.min_non_trig_depth {
                    q.min_non_trig_depth = min_nt_seen;
                }
                env.min_non_trig_depth = saved_min_nt.min(min_nt_seen);
            } else {
                env.min_non_trig_depth = saved_min_nt;
            }
        } else {
            env.used_outer = saved_used;
            env.min_non_trig_depth = saved_min_nt;
            env.min_outer_depth = saved_min_d;
        }
        if let Err(e) = loop_res {
            return Err(e);
        }
        let mut done = finish(q, t, scan_out.plan, mode, acc, rel, out)?;
        if mat.skipped > 0 && matches!(mode.destination, Destination::Typed) {
            rel.skipped += mat.skipped;
            done.rows += mat.skipped;
        }
        if order_strips {
            for row in rel.rows.iter_mut() {
                row.col0_json = false;
            }
        }
        Ok(done)
    })();
    env.retained -= mat_charge;
    result
}
