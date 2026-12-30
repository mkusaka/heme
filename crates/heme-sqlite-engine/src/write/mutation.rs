pub mod apply;
pub mod exec;
pub use apply::*;
pub use exec::*;

use crate::*;

// Locators own no page position. Clustered locators contain just the ordered
// PK prefix; signed rowids use the sign-flipped big-endian sort projection.
pub fn mu_locator(primary: &TreeSpec, row: &WriteRow, buf: &mut Bytes) -> Result<(), Error> {
    if matches!(primary.kind, TreeKind::Rowids(_)) {
        buf.clear();
        tr_put_int(buf, (row.id as u64 ^ 0x8000000000000000) as i64, 8);
        Ok(())
    } else {
        put_record(
            &row.vals,
            row.id,
            &(&primary.slots)[..primary.order.len()],
            buf,
        )
    }
}

pub fn mu_key<'a>(primary: &TreeSpec, bytes: &'a [u8]) -> Result<Key<'a>, Error> {
    if matches!(primary.kind, TreeKind::Rowids(_)) {
        if bytes.len() != 8 {
            return Err(Error::Corrupt);
        }
        return Ok(Key::Rowid((be64(bytes, 0)? ^ 0x8000000000000000) as i64));
    }
    Ok(Key::Record(bytes, primary.order.len() as u64 as u32))
}

pub fn mu_bytes(a: &[u8], b: &[u8]) -> bool {
    matches!(cmp_bytes(a, b), Ordering::Equal)
}

/// Parse one complete SQLite record strictly: canonical minimal varints for
/// the header length and every serial type, exact header/body boundaries
/// (no truncation or trailing bytes), and non-reserved serial types.
pub fn mu_parse_entry(bytes: &[u8], rec: &mut Rec) -> bool {
    rec.types.clear();
    rec.offs.clear();
    let Some((hdr_len, first)) = varint(bytes, 0).ok() else {
        return false;
    };
    if first != varint_len(hdr_len)
        || hdr_len < first
        || hdr_len > bytes.len() as u64
        || hdr_len > 98_307
    {
        return false;
    }
    let mut at = first;
    let mut body = hdr_len;
    let hdr = &bytes[..hdr_len as usize];
    while at < hdr_len {
        let Some((serial, next)) = varint(hdr, at).ok() else {
            return false;
        };
        if next - at != varint_len(serial) {
            return false;
        }
        let Some(width) = serial_len(serial).ok() else {
            return false;
        };
        if width > bytes.len() as u64 - body {
            return false;
        }
        rec.types.push(serial);
        rec.offs.push(body);
        body += width;
        at = next;
    }
    if body != bytes.len() as u64 {
        return false;
    }
    rec.body = hdr_len;
    true
}

/// Whether a canonical minimal-width integer serial field and an IEEE-754
/// REAL field encode the exact same value under REAL affinity (excluding
/// `-0.0`, which SQLite stores as serial type 7).
pub fn mu_real_int_eq(
    int_bytes: &[u8],
    int_ty: u64,
    int_off: u64,
    real_bytes: &[u8],
    real_ty: u64,
    real_off: u64,
) -> Result<bool, Error> {
    if !serial_is_int(int_ty) || real_ty != 7 {
        return Ok(false);
    }
    let Val::Int(iv) = val_from_serial(int_bytes, int_ty, int_off)? else {
        return Ok(false);
    };
    if int_ty != serial_int(iv) {
        return Ok(false);
    }
    let Val::Real(rv) = val_from_serial(real_bytes, 7, real_off)? else {
        return Ok(false);
    };
    Ok(affinity_integer(rv, AffinitySource::Real) == Some(iv))
}

/// Byte-mismatch fallback for secondary index entries. Accepts only strictly
/// canonical SQLite records with exact slot count, identical serial types and
/// payload bytes for every rowid and non-REAL slot, and exact canonical
/// integer / IEEE-754 REAL equivalence on REAL-affinity columns (e.g.
/// SQLite's compact integer encoding of integral REAL values).
#[cold]
pub fn mu_certify_entry_eq(
    t: &Table,
    ix: &TreeSpec,
    expected: &[u8],
    actual: &[u8],
    erec: &mut Rec,
    arec: &mut Rec,
) -> Result<bool, Error> {
    if !mu_parse_entry(expected, erec) || !mu_parse_entry(actual, arec) {
        return Ok(false);
    }
    if erec.types.len() != ix.slots.len() || arec.types.len() != ix.slots.len() {
        return Ok(false);
    }
    for j in 0..ix.slots.len() as u64 {
        let et = erec.types[j as usize];
        let at = arec.types[j as usize];
        let eo = erec.offs[j as usize];
        let ao = arec.offs[j as usize];
        if et == at {
            let w = serial_len(et)?;
            if !mu_bytes(
                &expected[eo as usize..(eo + w) as usize],
                &actual[ao as usize..(ao + w) as usize],
            ) {
                return Ok(false);
            }
            continue;
        }
        let Field::Column(col) = ix.slots[j as usize] else {
            return Ok(false);
        };
        if col.raw as u64 >= t.cols.len() as u64
            || !matches!(t.cols[col.raw as usize].affinity, Affinity::Real)
        {
            return Ok(false);
        }
        let ok = mu_real_int_eq(actual, at, ao, expected, et, eo)?
            || mu_real_int_eq(expected, et, eo, actual, at, ao)?;
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Seek with caller-owned ascending cursor `c` to the lower-bound candidate for
/// `key` and load its payload (including promoted index cells) into `d.bytes`.
/// Callers still verify record-key equality when `key` is `.Record`.
pub fn mu_seek_payload(
    p: &mut Pager,
    spec: &TreeSpec,
    c: &mut Cursor,
    key: Key<'_>,
    d: &mut Decode,
) -> Result<bool, Error> {
    let Some(pos) = seek(p, spec, c, key, BoundKind::Lower, d)? else {
        return Ok(false);
    };
    if let Key::Rowid(id) = key
        && place_rowid(p, spec, c, pos)? != id
    {
        return Ok(false);
    }
    let data = payload_at(p, spec, c, pos)?;
    load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
    Ok(true)
}

// seek is a lower bound, not an exact lookup. Leave the matching payload
// detached in d.bytes, including when the hit was a promoted index cell.
pub fn mu_find(
    p: &mut Pager,
    spec: &TreeSpec,
    key: Key<'_>,
    d: &mut Decode,
) -> Result<bool, Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    if !mu_seek_payload(p, spec, &mut c, key, d)? {
        return Ok(false);
    }
    if let Key::Record(k, n) = key {
        return Ok(matches!(
            compare_split(spec, &d.bytes, k, n, &mut d.left, &mut d.right)?,
            Ordering::Equal
        ));
    }
    Ok(true)
}

pub fn mu_decode(
    primary: &TreeSpec,
    t: &Table,
    defaults: &[OwnedVal],
    id: i64,
    d: &mut Decode,
) -> Result<WriteRow, Error> {
    let mut vals: Vec<OwnedVal> = Vec::new();
    ss_row_values(primary, t, defaults, &d.bytes, id, &mut d.left, &mut vals)?;
    let mut row = WriteRow { id, vals };
    let mut gtmp = Bytes::new();
    compute_virtual_row(
        t,
        &mut row,
        &mut gtmp,
        SqlState {
            rng: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            now_ns: 0,
            now_set: false,
            zone_offset_s: 0,
            schema: false,
        },
    )?;
    Ok(row)
}

pub fn mu_load(
    p: &mut Pager,
    primary: &TreeSpec,
    t: &Table,
    key: Key<'_>,
    d: &mut Decode,
) -> Result<WriteRow, Error> {
    if !mu_find(p, primary, key, d)? {
        return Err(Error::Corrupt);
    }
    let id = if let Key::Rowid(n) = key { n } else { 0 };
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    mu_decode(primary, t, &defaults, id, d)
}

pub fn mu_at(
    p: &mut Pager,
    primary: &TreeSpec,
    t: &Table,
    defaults: &[OwnedVal],
    c: &Cursor,
    pos: Place,
    d: &mut Decode,
) -> Result<WriteRow, Error> {
    let id = if matches!(primary.kind, TreeKind::Rowids(_)) {
        place_rowid(p, primary, c, pos)?
    } else {
        0
    };
    let data = payload_at(p, primary, c, pos)?;
    load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
    mu_decode(primary, t, defaults, id, d)
}

/// Verify that `spec` contains `expected` (or a canonical REAL/int equivalent
/// on a secondary index), reusing caller-owned ascending cursor `c`.
pub fn mu_require_at(
    p: &mut Pager,
    t: &Table,
    spec: &TreeSpec,
    c: &mut Cursor,
    expected: &[u8],
    d: &mut Decode,
) -> Result<(), Error> {
    let terms = spec.order.len() as u64 as u32;
    if !mu_seek_payload(p, spec, c, Key::Record(expected, terms), d)? {
        return Err(Error::Corrupt);
    }
    let actual = &d.bytes;
    if mu_bytes(expected, actual) {
        return Ok(());
    }
    let ord = compare_split(spec, actual, expected, terms, &mut d.left, &mut d.right)?;
    if !matches!(ord, Ordering::Equal) {
        return Err(Error::Corrupt);
    }
    let eq = matches!(spec.kind, TreeKind::Secondary(_))
        && mu_certify_entry_eq(t, spec, expected, actual, &mut d.left, &mut d.right)?;
    if !eq {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn mu_require(
    p: &mut Pager,
    t: &Table,
    spec: &TreeSpec,
    bytes: &[u8],
    d: &mut Decode,
) -> Result<(), Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    mu_require_at(p, t, spec, &mut c, bytes, d)
}

// A secondary carries the whole locator, but PK fields can already occur
// among declared terms. Map by physical column, never by suffix length.
pub fn mu_resolve(
    p: &mut Pager,
    primary: &TreeSpec,
    t: &Table,
    ix: &TreeSpec,
    entry: &[u8],
    d: &mut Decode,
) -> Result<WriteRow, Error> {
    checked_record(entry, entry.len() as u64, &mut d.left)?;
    if d.left.types.len() != ix.slots.len() {
        return Err(Error::Corrupt);
    }
    let mut buf = Bytes::new();
    let key = if matches!(primary.kind, TreeKind::Rowids(_)) {
        let last = ix.slots.len() as u64 - 1;
        if !matches!(ix.slots[last as usize], Field::Rowid) {
            return Err(Error::Corrupt);
        }
        let Val::Int(id) = rec_val(entry, &d.left, last)? else {
            return Err(Error::Corrupt);
        };
        Key::Rowid(id)
    } else {
        let mut vals: Vec<OwnedVal> = Vec::new();
        for i in 0..primary.order.len() as u64 {
            for j in 0..ix.slots.len() as u64 {
                if ix.slots[j as usize] == primary.slots[i as usize] {
                    let v = rec_val(entry, &d.left, j)?;
                    vals.push(owned_of(
                        v,
                        Buf {
                            row: entry,
                            lits: b"",
                            agg: b"",
                        },
                    ));
                    break;
                }
            }
            if vals.len() as u64 != i + 1 {
                return Err(Error::Corrupt);
            }
        }
        put_record(&vals, 0, &[], &mut buf)?;
        Key::Record(&buf, primary.order.len() as u64 as u32)
    };
    let row = mu_load(p, primary, t, key, d)?;
    put_record(&row.vals, row.id, &ix.slots, &mut buf)?;
    if !mu_bytes(entry, &buf)
        && !mu_certify_entry_eq(t, ix, &buf, entry, &mut d.left, &mut d.right)?
    {
        return Err(Error::Corrupt);
    }
    Ok(row)
}

pub fn mu_tuple(t: &Table, row: &WriteRow) -> Result<Tuple, Error> {
    let mut tuple = Tuple {
        values: Vec::new(),
        bytes: Bytes::new(),
        key: Bytes::new(),
        key_peak: 0,
        steps: 0,
        sql: SqlState {
            rng: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            now_ns: 0,
            now_set: false,
            zone_offset_s: 0,
            schema: false,
        },
        fast: false,
        skip_filter: false,
        tvf_guard_end: 0,
        guard_skipped: false,
        pending_inner_res: Residual::None,
        memo_gen: 0,
        usable: 0,
        max_pg: 0,
        reachable: 0,
        direct_cols: Vec::new(),
    };
    for i in 0..row.vals.len() as u64 {
        let v = lend_owned(&row.vals[i as usize], BytesIn::Row, &mut tuple.bytes)?;
        tuple
            .values
            .push(real_affinity(v, t.cols[i as usize].affinity));
    }
    Ok(tuple)
}

pub fn mu_view<'a>(
    t: TableRef<'a>,
    tuple: &'a Tuple,
    id: i64,
    empty: &'a [u64],
    sql: SqlState,
) -> RowView<'a> {
    RowView {
        table: t,
        payload: &tuple.bytes,
        types: empty,
        offsets: empty,
        rowid: id,
        values: &tuple.values,
        aggs: &(&tuple.values)[..0],
        sql,
        wins: None,
        missing: false,
    }
}

pub fn mu_matches(
    q: &Query,
    t: &Table,
    row: &WriteRow,
    tmp: &mut Bytes,
    sql: SqlState,
) -> Result<bool, Error> {
    let Some(expr) = q.filter else {
        return Ok(true);
    };
    let tuple = mu_tuple(t, row)?;
    tmp.clear();
    Ok(matches!(
        predicate(
            q,
            &mu_view(writable_ref(t), &tuple, row.id, &[], sql),
            expr,
            tmp
        )?,
        Tri::True
    ))
}

/// Evaluate a partial index predicate for one row.
pub fn partial_match(
    spec: &TreeSpec,
    t: &Table,
    row: &WriteRow,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    let Some(pq) = &spec.partial else {
        return Ok(true);
    };
    let tuple = mu_tuple(t, row)?;
    tmp.clear();
    let mut view = mu_view(
        writable_ref(t),
        &tuple,
        row.id,
        &[],
        SqlState {
            rng: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            now_ns: 0,
            now_set: false,
            zone_offset_s: 0,
            schema: false,
        },
    );
    view.sql.schema = true;
    Ok(matches!(
        predicate(pq, &view, pq.cols[0].expr, tmp)?,
        Tri::True
    ))
}

pub fn query_reads_col(q: &Query, ci: u32) -> bool {
    for &node in q.exprs.iter() {
        match node.kind {
            ExprKind::Col(c) => {
                if c == ci {
                    return true;
                }
            }
            ExprKind::CmpCol(x) => {
                if x.col == ci {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Splits a bound `col = expr` or `expr = col` comparison into the column id,
/// column affinity, effective comparison collation, and opposite operand.
pub fn eq_col_operand(q: &Query, bn: ExprBin) -> Option<(u32, Affinity, Collation, ExprId)> {
    if bn.op != CMP_EQ {
        return None;
    }
    if bn.lhs.raw as u64 >= q.facts.len() as u64 || bn.rhs.raw as u64 >= q.facts.len() as u64 {
        return None;
    }
    let (col_e, other_e) = if matches!(
        q.exprs[bn.lhs.raw as usize].kind,
        ExprKind::Col(_) | ExprKind::Rowid
    ) {
        (bn.lhs, bn.rhs)
    } else {
        (bn.rhs, bn.lhs)
    };
    let ci = match q.exprs[col_e.raw as usize].kind {
        ExprKind::Col(c) => c,
        ExprKind::Rowid => ROWID_COL,
        _ => return None,
    };
    Some((
        ci,
        q.facts[col_e.raw as usize].aff,
        comparison_coll(q, bn.lhs, bn.rhs),
        other_e,
    ))
}

/// Evaluates a deterministic, column-free, subquery-free equality operand with
/// no intrinsic affinity so DML can seek on computed keys. Fails closed to
/// `.None` on `NULL`, evaluation errors, function calls, and unbound parameters.
pub fn eval_const_key(q: &Query, e: ExprId) -> Option<OwnedVal> {
    if e.raw as u64 >= q.facts.len() as u64
        || !matches!(q.facts[e.raw as usize].aff, Affinity::None)
    {
        return None;
    }
    if !is_const_frame_offset(q, e, 0) {
        return None;
    }
    let tab = TableRef {
        cols: &[],
        root: 0,
        rowid_alias: None,
        without_rowid: false,
        generated: None,
    };
    let empty = RowView {
        table: tab,
        payload: b"",
        types: &[],
        offsets: &[],
        rowid: 0,
        values: &[],
        aggs: &[],
        missing: true,
        sql: q.sql,
        wins: None,
    };
    let mut tmp = Bytes::new();
    let Ok(v) = eval_expr(q, &empty, e, &mut tmp) else {
        return None;
    };
    if matches!(v, Val::Null) {
        return None;
    }
    Some(owned_of(
        v,
        Buf {
            row: b"",
            lits: &q.lits,
            agg: &tmp,
        },
    ))
}

// Only narrow a clustered scan when the AND terms pin every PK field
// under the same collation. Re-evaluate the entire filter on the hit.
pub fn mu_pk_term(
    q: &Query,
    expr: ExprId,
    column: ColumnId,
    coll: Collation,
) -> Option<(OwnedVal, ExprId)> {
    let kind = q.exprs[expr.raw as usize].kind;
    if let ExprKind::And(a, b) = kind {
        let left = mu_pk_term(q, a, column, coll);
        if left.is_some() {
            return left;
        }
        return mu_pk_term(q, b, column, coll);
    }
    if let ExprKind::CmpCol(c) = kind {
        if c.op != CMP_EQ || c.col != column.raw || c.coll != coll {
            return None;
        }
        // Avoid a lossy numeric conversion, e.g. through REAL affinity.
        if let Val::Int(n) = c.lit
            && matches!(c.aff, Affinity::Integer | Affinity::Numeric)
        {
            return Some((OwnedVal::Int(n), expr));
        }
        if matches!(c.aff, Affinity::Text) && is_text(c.lit) {
            return Some((
                owned_of(
                    c.lit,
                    Buf {
                        row: b"",
                        lits: &q.lits,
                        agg: b"",
                    },
                ),
                expr,
            ));
        }
        return None;
    }
    let ExprKind::Bin(bn) = kind else {
        return None;
    };
    let Some((col, aff, cmp_coll, other)) = eq_col_operand(q, bn) else {
        return None;
    };
    if col != column.raw
        || cmp_coll != coll
        || !matches!(aff, Affinity::Integer | Affinity::Numeric | Affinity::Text)
    {
        return None;
    }
    let Some(val) = eval_const_key(q, other) else {
        return None;
    };
    match val {
        OwnedVal::Int(n) if matches!(aff, Affinity::Integer | Affinity::Numeric) => {
            Some((OwnedVal::Int(n), expr))
        }
        OwnedVal::Text(bytes) if matches!(aff, Affinity::Text) => {
            Some((OwnedVal::Text(bytes), expr))
        }
        _ => None,
    }
}

pub fn mu_pk_prefix(
    primary: &TreeSpec,
    q: &Query,
    expr: ExprId,
) -> Result<Option<(Vec<OwnedVal>, Vec<ExprId>)>, Error> {
    let mut vals: Vec<OwnedVal> = Vec::new();
    let mut exprs: Vec<ExprId> = Vec::new();
    for &term in primary.order.iter() {
        if term.field as u64 >= primary.slots.len() as u64 {
            return Err(Error::Corrupt);
        }
        let Field::Column(col) = primary.slots[term.field as usize] else {
            return Err(Error::Corrupt);
        };
        let Some(hit) = mu_pk_term(q, expr, col, term.coll) else {
            break;
        };
        let (v, pe) = hit;
        vals.push(v);
        exprs.push(pe);
    }
    if vals.is_empty() {
        return Ok(None);
    }
    Ok(Some((vals, exprs)))
}

pub fn mu_has_primary_narrow(
    primary: &TreeSpec,
    t: &Table,
    tref: TableRef<'_>,
    q: &Query,
) -> Result<bool, Error> {
    let Some(filter) = q.filter else {
        return Ok(false);
    };
    if t.without_rowid {
        return Ok(mu_pk_prefix(primary, q, filter)?.is_some());
    }
    let mut range = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    narrow_rows(q, tref, filter, &mut range);
    Ok(range.lo != i64::MIN || range.hi != i64::MAX)
}

// Whether `raw` can equal `push_val(num)` under `coll` for some INT or REAL.
// `push_val` emits only digits, a leading '-', or "Inf"/"-Inf".
pub fn mu_text_could_be_num(raw: &[u8], coll: Collation) -> bool {
    let n = if matches!(coll, Collation::RTrim) {
        rtrim_len(raw)
    } else {
        raw.len() as u64
    };
    if n == 0 {
        return false;
    }
    let start: u64 = if raw[0] == b'-' { 1 } else { 0 };
    if start >= n {
        return false;
    }
    let d = raw[start as usize];
    if d >= b'0' && d <= b'9' {
        return true;
    }
    n - start == 3
        && raw[start as usize].to_ascii_uppercase() == b'I'
        && raw[(start + 1) as usize].to_ascii_uppercase() == b'N'
        && raw[(start + 2) as usize].to_ascii_uppercase() == b'F'
}

// Check whether any entry in `spec` sharing a leading prefix of `vals`
// (`1 <= vals.len <= spec.order.len()`) may match only through comparison
// affinity: stored TEXT in an INTEGER/NUMERIC term, or stored INT/REAL in a
// TEXT term compared to a numeric-looking literal. Fails closed (returns true)
// when term direction, collation, or slot layout prevents a single-seek proof.
pub fn mu_tree_prefix_has_mixed_affinity(
    p: &mut Pager,
    spec: &TreeSpec,
    vals: &[OwnedVal],
    d: &mut Decode,
) -> Result<bool, Error> {
    if vals.is_empty() || vals.len() > spec.order.len() || vals.len() > spec.slots.len() {
        return Ok(true);
    }
    let mut tvals: Vec<OwnedVal> = Vec::new();
    let mut probe = Bytes::new();
    let mut entry_buf = Bytes::new();
    for i in 0..vals.len() as u64 {
        let term = spec.order[i as usize];
        if term.field as u64 != i {
            return Ok(true);
        }
        let want_text = matches!(vals[i as usize], OwnedVal::Int(_));
        let want_num = match &vals[i as usize] {
            OwnedVal::Text(b) => mu_text_could_be_num(b, term.coll),
            _ => false,
        };
        if !want_text && !want_num {
            continue;
        }
        if !matches!(term.direction, Direction::Asc)
            || (want_text && !matches!(term.coll, Collation::Binary))
        {
            return Ok(true);
        }
        tvals.clear();
        for j in 0..i {
            tvals.push(vals[j as usize].clone());
        }
        let sentinel = if want_text {
            OwnedVal::Text(Vec::new())
        } else {
            OwnedVal::Null
        };
        tvals.push(sentinel);
        put_record(&tvals, 0, &[], &mut probe)?;
        let bound = if want_text {
            BoundKind::Lower
        } else {
            BoundKind::Upper
        };
        let nterms = (i + 1) as u32;
        let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
        if let Some(pos) = seek(p, spec, &mut c, Key::Record(&probe, nterms), bound, d)? {
            let data = payload_at(p, spec, &c, pos)?;
            load_payload(p, VisibilityAt::Current, data, &mut entry_buf)?;
            let entry = &entry_buf;
            let ord = compare_record(spec, entry, &probe, nterms, d)?;
            if matches!(ord, Ordering::Less) || (want_num && matches!(ord, Ordering::Equal)) {
                return Err(Error::Corrupt);
            }
            checked_record(entry, entry.len() as u64, &mut d.left)?;
            let ntypes = d.left.types.len() as u64;
            let field = term.field as u64;
            let exact_slots = matches!(spec.kind, TreeKind::Secondary(_));
            if (exact_slots && ntypes != spec.slots.len() as u64)
                || (!exact_slots
                    && (ntypes < spec.order.len() as u64 || ntypes > spec.slots.len() as u64))
                || field >= ntypes
            {
                return Err(Error::Corrupt);
            }
            let ty = d.left.types[field as usize];
            if i == 0
                || matches!(
                    compare_record(spec, entry, &probe, i as u32, d)?,
                    Ordering::Equal
                )
            {
                if want_text && serial_is_text(ty) {
                    return Ok(true);
                }
                if want_num && (serial_is_int(ty) || ty == 7) {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

#[cold]
pub fn mu_pk_scan_affinity(
    p: &mut Pager,
    cat: &Catalog,
    primary: &TreeSpec,
    t: &Table,
    q: &Query,
    pk_exprs: &[ExprId],
    verify: Option<TreeId>,
    e: &mut ExecScratch,
    work: &mut StatementWork,
) -> Result<(), Error> {
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let tref = writable_ref(t);
    let sql = live_sql(p);
    let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut at = first(p, primary, &mut c)?;
    while let Some(pos) = at {
        let data = payload_at(p, primary, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut e.decode.bytes)?;
        let mut vals: Vec<OwnedVal> = Vec::new();
        ss_row_values(
            primary,
            t,
            &defaults,
            &e.decode.bytes,
            0,
            &mut e.decode.left,
            &mut vals,
        )?;
        let mut row = WriteRow { id: 0, vals };
        let pk_ok = {
            let tuple = mu_tuple(t, &row)?;
            let view = mu_view(tref, &tuple, 0, &[], sql);
            'find_1: {
                for &pe in pk_exprs.iter() {
                    e.result.clear();
                    if !matches!(predicate(q, &view, pe, &mut e.result)?, Tri::True) {
                        break 'find_1 false;
                    }
                }
                true
            }
        };
        if pk_ok {
            let mut gtmp = Bytes::new();
            compute_virtual_row(
                t,
                &mut row,
                &mut gtmp,
                SqlState {
                    rng: 0,
                    changes: 0,
                    total_changes: 0,
                    last_insert_rowid: 0,
                    now_ns: 0,
                    now_set: false,
                    zone_offset_s: 0,
                    schema: false,
                },
            )?;
            if mu_matches(q, t, &row, &mut e.result, sql)? {
                if let Some(id) = verify {
                    let ix = &cat.trees[id.raw as usize];
                    encode_record_into(&row, &ix.slots, &mut work.key_buf)?;
                    mu_require(p, t, ix, &work.key_buf.bytes, &mut e.decode)?;
                }
                mu_locator(primary, &row, &mut e.row)?;
                spool_row(&mut p.work, &mut work.targets, &e.row)?;
            }
        }
        at = advance(p, primary, &mut c, &mut e.decode)?;
    }
    Ok(())
}

pub fn mu_pk_prefix_scan(
    p: &mut Pager,
    cat: &Catalog,
    primary: &TreeSpec,
    t: &Table,
    q: &Query,
    expr: ExprId,
    verify: Option<TreeId>,
    e: &mut ExecScratch,
    work: &mut StatementWork,
) -> Result<bool, Error> {
    let Some(found) = mu_pk_prefix(primary, q, expr)? else {
        return Ok(false);
    };
    let (vals, pk_exprs) = found;
    if mu_tree_prefix_has_mixed_affinity(p, primary, &vals, &mut e.decode)? {
        mu_pk_scan_affinity(p, cat, primary, t, q, &pk_exprs, verify, e, work)?;
        return Ok(true);
    }
    let nterms = vals.len() as u64 as u32;
    if vals.len() == primary.order.len() {
        put_record(&vals, 0, &[], &mut e.row)?;
        let key = Key::Record(&e.row, nterms);
        if mu_find(p, primary, key, &mut e.decode)? {
            let defaults = ss_defaults_at(t, p.sql.now_ns)?;
            let row = mu_decode(primary, t, &defaults, 0, &mut e.decode)?;
            if mu_matches(q, t, &row, &mut e.result, live_sql(p))? {
                if let Some(id) = verify {
                    let ix = &cat.trees[id.raw as usize];
                    encode_record_into(&row, &ix.slots, &mut work.key_buf)?;
                    mu_require(p, t, ix, &work.key_buf.bytes, &mut e.decode)?;
                }
                mu_locator(primary, &row, &mut e.row)?;
                spool_row(&mut p.work, &mut work.targets, &e.row)?;
            }
        }
        return Ok(true);
    }
    let mut prefix_key = Bytes::new();
    put_record(&vals, 0, &[], &mut prefix_key)?;
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let sql = live_sql(p);
    let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut at = seek(
        p,
        primary,
        &mut c,
        Key::Record(&prefix_key, nterms),
        BoundKind::Lower,
        &mut e.decode,
    )?;
    while let Some(pos) = at {
        let data = payload_at(p, primary, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut e.decode.bytes)?;
        let ord = compare_split(
            primary,
            &e.decode.bytes,
            &prefix_key,
            nterms,
            &mut e.decode.left,
            &mut e.decode.right,
        )?;
        if matches!(ord, Ordering::Greater) {
            break;
        }
        if matches!(ord, Ordering::Less) {
            return Err(Error::Corrupt);
        }
        let row = mu_decode(primary, t, &defaults, 0, &mut e.decode)?;
        if mu_matches(q, t, &row, &mut e.result, sql)? {
            if let Some(id) = verify {
                let ix = &cat.trees[id.raw as usize];
                encode_record_into(&row, &ix.slots, &mut work.key_buf)?;
                mu_require(p, t, ix, &work.key_buf.bytes, &mut e.decode)?;
            }
            mu_locator(primary, &row, &mut e.row)?;
            spool_row(&mut p.work, &mut work.targets, &e.row)?;
        }
        at = advance(p, primary, &mut c, &mut e.decode)?;
    }
    Ok(true)
}

pub fn mu_primary(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    q: &Query,
    verify: Option<TreeId>,
    e: &mut ExecScratch,
    work: &mut StatementWork,
) -> Result<(), Error> {
    let t = &cat.schema.tables[table.raw as usize];
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    if t.without_rowid
        && let Some(filter) = q.filter
        && mu_pk_prefix_scan(p, cat, primary, t, q, filter, verify, e, work)?
    {
        return Ok(());
    }
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut range = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    if !t.without_rowid
        && let Some(expr) = q.filter
    {
        narrow_rows(q, writable_ref(t), expr, &mut range);
    }
    if range.lo > range.hi {
        return Ok(());
    }
    let mut at = if range.lo == i64::MIN {
        first(p, primary, &mut c)?
    } else {
        seek(
            p,
            primary,
            &mut c,
            Key::Rowid(range.lo),
            BoundKind::Lower,
            &mut e.decode,
        )?
    };
    while let Some(pos) = at {
        let row = mu_at(p, primary, t, &defaults, &c, pos, &mut e.decode)?;
        if row.id > range.hi {
            break;
        }
        if mu_matches(q, t, &row, &mut e.result, live_sql(p))? {
            if let Some(id) = verify {
                let ix = &cat.trees[id.raw as usize];
                encode_record_into(&row, &ix.slots, &mut work.key_buf)?;
                mu_require(p, t, ix, &work.key_buf.bytes, &mut e.decode)?;
            }
            mu_locator(primary, &row, &mut e.row)?;
            spool_row(&mut p.work, &mut work.targets, &e.row)?;
        }
        if row.id == range.hi {
            break;
        }
        at = advance(p, primary, &mut c, &mut e.decode)?;
    }
    Ok(())
}

// Conjunctive integer-binary bounds extracted for secondary-index range scans.
#[derive(Clone, Copy, Debug)]
pub struct MuBound {
    pub value: i64,
    pub inclusive: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct MuRange {
    pub lo: Option<MuBound>,
    pub hi: Option<MuBound>,
}

pub fn mu_drain_sorted(
    p: &mut Pager,
    cat: &Catalog,
    e: &mut ExecScratch,
    work: &mut StatementWork,
    count: u64,
) -> Result<(), Error> {
    if count == 0 {
        return Ok(());
    }
    let mut left = count;
    sort_seal(&mut p.work, &mut work.changes, cat)?;
    while sort_next(&mut p.work, &mut work.changes, &mut e.row)?.is_some() {
        if left == 0 {
            return Err(Error::Corrupt);
        }
        spool_row(&mut p.work, &mut work.targets, &e.row)?;
        left -= 1;
    }
    if left != 0 {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn mu_eq_cmp(tref: TableRef<'_>, q: &Query) -> Option<CmpCol> {
    let Some(expr) = q.filter else {
        return None;
    };
    match q.exprs[expr.raw as usize].kind {
        ExprKind::CmpCol(cmp) => {
            if cmp.op == CMP_EQ
                && matches!(cmp.aff, Affinity::Integer)
                && matches!(cmp.coll, Collation::Binary)
                && matches!(cmp.lit, Val::Int(_))
                && !is_rowid_col(tref, cmp.col)
            {
                return Some(cmp);
            }
            None
        }
        ExprKind::Bin(bn) => {
            let Some((col, aff, coll, other)) = eq_col_operand(q, bn) else {
                return None;
            };
            if !matches!(aff, Affinity::Integer)
                || !matches!(coll, Collation::Binary)
                || is_rowid_col(tref, col)
            {
                return None;
            }
            let Some(OwnedVal::Int(n)) = eval_const_key(q, other) else {
                return None;
            };
            Some(CmpCol {
                col,
                op: CMP_EQ,
                lit: Val::Int(n),
                aff,
                coll,
            })
        }
        _ => None,
    }
}

pub fn mu_range_empty(r: MuRange) -> bool {
    if let Some(l) = r.lo
        && let Some(h) = r.hi
    {
        return l.value > h.value || (l.value == h.value && (!l.inclusive || !h.inclusive));
    }
    false
}

pub fn mu_range_score(r: MuRange) -> u32 {
    if r.lo.is_none() && r.hi.is_none() {
        return 0;
    }
    if mu_range_empty(r) {
        return 4;
    }
    if let Some(l) = r.lo
        && let Some(h) = r.hi
    {
        return if l.value == h.value { 3 } else { 2 };
    }
    1
}

pub fn mu_tighten_lo(r: &mut MuRange, v: i64, inclusive: bool) {
    match r.lo {
        None => {
            r.lo = Some(MuBound {
                value: v,
                inclusive,
            });
        }
        Some(prev) => {
            if v > prev.value || (v == prev.value && prev.inclusive && !inclusive) {
                r.lo = Some(MuBound {
                    value: v,
                    inclusive,
                });
            }
        }
    }
}

pub fn mu_tighten_hi(r: &mut MuRange, v: i64, inclusive: bool) {
    match r.hi {
        None => {
            r.hi = Some(MuBound {
                value: v,
                inclusive,
            });
        }
        Some(prev) => {
            if v < prev.value || (v == prev.value && prev.inclusive && !inclusive) {
                r.hi = Some(MuBound {
                    value: v,
                    inclusive,
                });
            }
        }
    }
}

pub fn mu_int_bound(q: &Query, e: ExprId) -> Option<i64> {
    if !matches!(q.facts[e.raw as usize].aff, Affinity::None) {
        return None;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(Val::Int(v)) => Some(v),
        _ => None,
    }
}

pub fn mu_col_range(q: &Query, col: u32, e: ExprId, depth: u32, r: &mut MuRange) {
    if depth >= MAX_EXPR_DEPTH {
        return;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::And(a, b) => {
            mu_col_range(q, col, a, depth + 1, r);
            mu_col_range(q, col, b, depth + 1, r);
        }
        ExprKind::CmpCol(cmp) => {
            if cmp.col == col
                && matches!(cmp.aff, Affinity::Integer)
                && matches!(cmp.coll, Collation::Binary)
                && let Val::Int(v) = cmp.lit
            {
                if cmp.op == CMP_EQ {
                    mu_tighten_lo(r, v, true);
                    mu_tighten_hi(r, v, true);
                } else if cmp.op == CMP_GE {
                    mu_tighten_lo(r, v, true);
                } else if cmp.op == CMP_GT {
                    mu_tighten_lo(r, v, false);
                } else if cmp.op == CMP_LE {
                    mu_tighten_hi(r, v, true);
                } else if cmp.op == CMP_LT {
                    mu_tighten_hi(r, v, false);
                }
            }
        }
        ExprKind::Between(b) if !b.negated => {
            if let ExprKind::Col(ci) = q.exprs[b.operand.raw as usize].kind
                && ci == col
                && matches!(q.facts[b.operand.raw as usize].aff, Affinity::Integer)
            {
                if matches!(comparison_coll(q, b.operand, b.lo), Collation::Binary)
                    && let Some(v) = mu_int_bound(q, b.lo)
                {
                    mu_tighten_lo(r, v, true);
                }
                if matches!(comparison_coll(q, b.operand, b.hi), Collation::Binary)
                    && let Some(v) = mu_int_bound(q, b.hi)
                {
                    mu_tighten_hi(r, v, true);
                }
            }
        }
        _ => {}
    }
}

pub fn mu_pick_range(
    cat: &Catalog,
    p: &Pager,
    table: TableId,
    q: &Query,
    facts: &Evidence,
) -> Option<(TreeId, MuRange)> {
    let Some(filter) = q.filter else {
        return None;
    };
    let secondaries = &cat.tables[table.raw as usize].secondaries;
    if secondaries.is_empty() {
        return None;
    }
    let tref = writable_ref(&cat.schema.tables[table.raw as usize]);
    let mut best_tree = TreeId { raw: 0 };
    let mut best_range = MuRange { lo: None, hi: None };
    let mut best_rank = 0u32;
    for &tree in secondaries.iter() {
        let ix = &cat.trees[tree.raw as usize];
        if ix.partial.is_some() || ix.slots.is_empty() || ix.order.is_empty() {
            continue;
        }
        if ix.order[0].field != 0
            || !matches!(ix.order[0].coll, Collation::Binary)
            || !matches!(ix.order[0].direction, Direction::Asc)
        {
            continue;
        }
        let Field::Column(column) = ix.slots[0] else {
            continue;
        };
        if is_rowid_col(tref, column.raw)
            || !matches!(column_affinity(tref, column.raw), Affinity::Integer)
        {
            continue;
        }
        let mut r = MuRange { lo: None, hi: None };
        mu_col_range(q, column.raw, filter, 0, &mut r);
        let score = mu_range_score(r);
        if score == 0 {
            continue;
        }
        let exact_bonus: u32 = if mu_coverage_exact(cat, p, facts, ix) {
            1
        } else {
            0
        };
        let rank = score * 2 + exact_bonus;
        if rank > best_rank {
            best_rank = rank;
            best_tree = tree;
            best_range = r;
        }
    }
    if best_rank == 0 {
        return None;
    }
    Some((best_tree, best_range))
}

#[inline]
pub fn coverage_matches(c: Coverage, epoch: Epoch, revision: Epoch) -> bool {
    match c {
        Coverage::Exact(e, r) | Coverage::Pending(e, r) => e == epoch && r == revision,
        Coverage::Unknown => false,
    }
}

pub fn mu_coverage_exact(cat: &Catalog, p: &Pager, facts: &Evidence, ix: &TreeSpec) -> bool {
    let TreeKind::Secondary(id) = ix.kind else {
        return false;
    };
    (id.raw as u64) < facts.coverage.len() as u64
        && coverage_matches(facts.coverage[id.raw as usize], cat.epoch, p.mutation)
}

pub fn mu_certify_index(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    ix: &TreeSpec,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let TreeKind::Secondary(id) = ix.kind else {
        return Err(Error::Corrupt);
    };
    while (facts.coverage.len() as u64) <= id.raw as u64 {
        facts.coverage.push(Coverage::Unknown);
    }
    if !coverage_matches(facts.coverage[id.raw as usize], cat.epoch, p.mutation) {
        mu_certify(p, cat, table, ix, tmp)?;
        let was_committed = match facts.coverage[id.raw as usize] {
            Coverage::Exact(e, _) => e == cat.epoch,
            _ => false,
        };
        facts.coverage[id.raw as usize] = if matches!(p.phase, Phase::Snapshot) || was_committed {
            Coverage::Exact(cat.epoch, p.mutation)
        } else {
            Coverage::Pending(cat.epoch, p.mutation)
        };
    };
    Ok(())
}

pub fn mu_ensure_range_coverage(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    q: &Query,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    if facts.trusted {
        return Ok(());
    }
    let t = &cat.schema.tables[table.raw as usize];
    let tref = writable_ref(t);
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    if mu_eq_cmp(tref, q).is_some() || mu_has_primary_narrow(primary, t, tref, q)? {
        return Ok(());
    }
    if let Some(picked) = mu_pick_range(cat, p, table, q, facts) {
        let (tree, _) = picked;
        let ix = &cat.trees[tree.raw as usize];
        if mu_coverage_exact(cat, p, facts, ix) {
            return Ok(());
        }
        reject_indexed_between(tref, q)?;
        mu_certify_index(p, cat, table, ix, facts, tmp)?;
    };
    Ok(())
}

// Under INTEGER affinity, numeric TEXT (e.g. "12") compares as a number in
// residual evaluation, while BINARY index order places all TEXT after numbers
// and before BLOBs. One lower-bound seek on "" (serial type 13) detects any
// TEXT in column 0 so upper-bounded range scans can fall back to mu_primary.
// Caller must guarantee ix is Asc, Binary, and ordered by slot 0 first.
pub fn mu_index_has_text(p: &mut Pager, ix: &TreeSpec, e: &mut ExecScratch) -> Result<bool, Error> {
    let mut tkey = Bytes::new();
    let tvals: Vec<OwnedVal> = vec![OwnedVal::Text(Vec::new())];
    put_record(&tvals, 0, &[], &mut tkey)?;
    let mut c = open_cursor(p, ix, VisibilityAt::Current, Direction::Asc);
    let Some(pos) = seek(
        p,
        ix,
        &mut c,
        Key::Record(&tkey, 1),
        BoundKind::Lower,
        &mut e.decode,
    )?
    else {
        return Ok(false);
    };
    let data = payload_at(p, ix, &c, pos)?;
    load_payload(p, VisibilityAt::Current, data, &mut e.row)?;
    let entry = &e.row;
    if matches!(
        compare_record(ix, entry, &tkey, 1, &mut e.decode)?,
        Ordering::Less
    ) {
        return Err(Error::Corrupt);
    }
    checked_record(entry, entry.len() as u64, &mut e.decode.left)?;
    if e.decode.left.types.len() != ix.slots.len() || e.decode.left.types.is_empty() {
        return Err(Error::Corrupt);
    }
    Ok(serial_is_text(e.decode.left.types[0]))
}

// Caller must guarantee ix is certified Coverage.Exact at (cat.epoch, p.mutation).
// Re-evaluates the full filter on every candidate so residual conjuncts stay exact.
/// True when fixing the leading key term of `ix` yields rowids in strictly
/// ascending order directly from the index (a single-key rowid secondary whose
/// second sort term is `Field.Rowid` ASC).
pub fn mu_index_rowid_ordered(primary: &TreeSpec, ix: &TreeSpec) -> bool {
    matches!(primary.kind, TreeKind::Rowids(_))
        && ix.order.len() == 2
        && ix.slots.len() == 2
        && ix.order[0].field == 0
        && ix.order[1].field == 1
        && matches!(ix.order[1].direction, Direction::Asc)
        && matches!(ix.slots[1], Field::Rowid)
}

/// True when an untrusted secondary-index equality prefix should be certified and
/// sought via `.Prefix`: composite, non-`Int`, and non-`BINARY` prefixes remain
/// eligible, while single-column `Int` `BINARY` prefixes require `ASC` order
/// (matching `mu_tree_prefix_has_mixed_affinity`) and non-`INTEGER` affinity
/// (leaving `INTEGER` columns to `mu_eq_cmp` and `mu_pick_range`).
pub fn mu_use_untrusted_prefix(tref: TableRef<'_>, ix: &TreeSpec, vals: &[OwnedVal]) -> bool {
    if vals.is_empty()
        || vals.len() > ix.order.len()
        || vals.len() > ix.slots.len()
        || ix.order[0].field != 0
    {
        return false;
    }
    if vals.len() != 1
        || !matches!(vals[0], OwnedVal::Int(_))
        || !matches!(ix.order[0].coll, Collation::Binary)
    {
        return true;
    }
    if !matches!(ix.order[0].direction, Direction::Asc) {
        return false;
    }
    let Field::Column(col) = ix.slots[0] else {
        return true;
    };
    !matches!(column_affinity(tref, col.raw), Affinity::Integer)
}

/// Find the best non-partial secondary index on `table` whose leading `1..=k`
/// sort terms are pinned by equality conjuncts in `expr`, preferring a full
/// unique-key hit, longer matched prefix `k`, and unique indexes.
pub fn mu_find_index_prefix(
    cat: &Catalog,
    table: TableId,
    q: &Query,
    expr: ExprId,
) -> Option<(TreeId, Vec<OwnedVal>)> {
    if !q.sources.is_empty() && matches!(q.sources[0].hint, IndexHint::Table) {
        return None;
    }
    let tref = writable_ref(&cat.schema.tables[table.raw as usize]);
    let mut best_tree = TreeId { raw: 0 };
    let mut best_vals: Vec<OwnedVal> = Vec::new();
    let mut best_rank = 0u64;
    for &tree in cat.tables[table.raw as usize].secondaries.iter() {
        let ix = &cat.trees[tree.raw as usize];
        if ix.partial.is_some() || ix.slots.is_empty() || ix.order.is_empty() {
            continue;
        }
        let mut cur: Vec<OwnedVal> = Vec::new();
        for idx in 0..ix.order.len() as u64 {
            let term = ix.order[idx as usize];
            if term.field as u64 != idx || matches!(term.coll, Collation::Unknown) {
                break;
            }
            if idx >= ix.slots.len() as u64 {
                break;
            }
            let Field::Column(col) = ix.slots[idx as usize] else {
                break;
            };
            if is_rowid_col(tref, col.raw)
                || col.raw as u64 >= tref.cols.len() as u64
                || tref.cols[col.raw as usize].generated_virtual
            {
                break;
            }
            let Some(found) = mu_pk_term(q, expr, col, term.coll) else {
                break;
            };
            let (v, _) = found;
            cur.push(v);
        }
        if cur.is_empty() {
            continue;
        }
        let full_uniq: u64 = match ix.unique {
            UniquePrefix::Terms(n) => {
                if cur.len() as u64 >= n as u64 {
                    1
                } else {
                    0
                }
            }
            UniquePrefix::None => 0,
        };
        let uniq_bonus: u64 = if matches!(ix.unique, UniquePrefix::None) {
            0
        } else {
            1
        };
        let rank = full_uniq * 1024 + cur.len() as u64 * 4 + uniq_bonus;
        if rank > best_rank {
            best_rank = rank;
            best_tree = tree;
            best_vals = cur;
        }
    }
    if best_rank == 0 {
        return None;
    }
    Some((best_tree, best_vals))
}

pub fn mu_expr_only_prefix_ints(
    q: &Query,
    tref: TableRef<'_>,
    ix: &TreeSpec,
    vals: &[OwnedVal],
    expr: ExprId,
) -> bool {
    if let ExprKind::And(a, b) = q.exprs[expr.raw as usize].kind {
        return mu_expr_only_prefix_ints(q, tref, ix, vals, a)
            && mu_expr_only_prefix_ints(q, tref, ix, vals, b);
    }
    let ExprKind::CmpCol(cmp) = q.exprs[expr.raw as usize].kind else {
        return false;
    };
    if cmp.op != CMP_EQ
        || !matches!(cmp.aff, Affinity::Integer)
        || !matches!(cmp.coll, Collation::Binary)
        || is_rowid_col(tref, cmp.col)
    {
        return false;
    }
    let Val::Int(cx) = cmp.lit else {
        return false;
    };
    for idx in 0..vals.len() as u64 {
        let Field::Column(col) = ix.slots[idx as usize] else {
            return false;
        };
        if col.raw == cmp.col {
            return matches!(&vals[idx as usize], OwnedVal::Int(vx) if *vx == cx);
        }
    }
    false
}

/// Tight upper bound from `class_bound` across all `vals.len` leading integer
/// `BINARY` equality columns of `ix` when `expr` has no residual predicates and
/// every leading column's `ClassCounts` is `.Zero` or `.Ready` (no non-integer serial types).
pub fn mu_exact_prefix_bound(
    tref: TableRef<'_>,
    q: &Query,
    expr: ExprId,
    ix: &TreeSpec,
    vals: &[OwnedVal],
    facts: &Evidence,
    table: TableId,
) -> Option<u64> {
    if vals.is_empty() || vals.len() > ix.order.len() || vals.len() > ix.slots.len() {
        return None;
    }
    let mut min_b = u64::MAX;
    for idx in 0..vals.len() as u64 {
        let term = ix.order[idx as usize];
        if term.field as u64 != idx || !matches!(term.coll, Collation::Binary) {
            return None;
        }
        let Field::Column(col) = ix.slots[idx as usize] else {
            return None;
        };
        if is_rowid_col(tref, col.raw)
            || !matches!(column_affinity(tref, col.raw), Affinity::Integer)
        {
            return None;
        }
        let OwnedVal::Int(x) = &vals[idx as usize] else {
            return None;
        };
        let Some(b) = class_bound(facts, table, col, *x) else {
            return None;
        };
        if b < min_b {
            min_b = b;
        }
    }
    if !mu_expr_only_prefix_ints(q, tref, ix, vals, expr) {
        return None;
    }
    Some(min_b)
}

#[derive(Debug)]
pub enum MuScanMode {
    Exact(Vec<OwnedVal>, Option<u64>),
    Range(MuRange),
    Prefix(Vec<OwnedVal>, bool),
}

#[derive(Debug)]
pub struct MuScanSpec {
    pub table: TableId,
    pub tree: TreeId,
    pub mode: MuScanMode,
}

pub fn mu_scan_index(
    p: &mut Pager,
    cat: &Catalog,
    q: &Query,
    spec: MuScanSpec,
    e: &mut ExecScratch,
    work: &mut StatementWork,
) -> Result<Option<u64>, Error> {
    let sp = spec;
    let t = &cat.schema.tables[sp.table.raw as usize];
    let primary = &cat.trees[cat.tables[sp.table.raw as usize].primary.raw as usize];
    let ix = &cat.trees[sp.tree.raw as usize];
    let mut lo_key = Bytes::new();
    let mut hi_key = Bytes::new();
    let mut lo_inc = true;
    let mut hi_inc = true;
    let mut has_hi = false;
    let mut hi_is_lo = true;
    let mut seek_kind: BoundKind = BoundKind::Lower;
    let ordered: bool;
    let mut check_order = true;
    let mut require_match = false;
    let mut bound: Option<u64> = None;
    let mut nterms = 1u32;
    match sp.mode {
        MuScanMode::Exact(vals, b) => {
            nterms = vals.len() as u64 as u32;
            put_record(&vals, 0, &[], &mut lo_key)?;
            ordered = vals.len() == 1
                && matches!(primary.kind, TreeKind::Rowids(_))
                && ix.order.len() == 2;
            require_match = true;
            bound = b;
        }
        MuScanMode::Range(range) => {
            if mu_range_empty(range) {
                return Ok(Some(0));
            }
            hi_is_lo = false;
            if let Some(h) = range.hi {
                if mu_index_has_text(p, ix, e)? {
                    return Ok(None);
                }
                let hvals: Vec<OwnedVal> = vec![OwnedVal::Int(h.value)];
                put_record(&hvals, 0, &[], &mut hi_key)?;
                hi_inc = h.inclusive;
                has_hi = true;
            }
            match range.lo {
                Some(l) => {
                    lo_inc = l.inclusive;
                    seek_kind = if l.inclusive {
                        BoundKind::Lower
                    } else {
                        BoundKind::Upper
                    };
                    let lvals: Vec<OwnedVal> = vec![OwnedVal::Int(l.value)];
                    put_record(&lvals, 0, &[], &mut lo_key)?;
                }
                None => {
                    lo_inc = false;
                    seek_kind = BoundKind::Upper;
                    let nvals: Vec<OwnedVal> = vec![OwnedVal::Null];
                    put_record(&nvals, 0, &[], &mut lo_key)?;
                }
            }
            ordered = if let Some(l) = range.lo
                && let Some(h) = range.hi
            {
                l.value == h.value
                    && matches!(primary.kind, TreeKind::Rowids(_))
                    && ix.order.len() == 2
            } else {
                false
            };
        }
        MuScanMode::Prefix(vals, verify_ord) => {
            if mu_tree_prefix_has_mixed_affinity(p, ix, &vals, &mut e.decode)? {
                return Ok(None);
            }
            nterms = vals.len() as u64 as u32;
            put_record(&vals, 0, &[], &mut lo_key)?;
            ordered = vals.len() == 1 && mu_index_rowid_ordered(primary, ix);
            check_order = verify_ord;
        }
    }
    let mut c = open_cursor(p, ix, VisibilityAt::Current, Direction::Asc);
    let mut at = seek(
        p,
        ix,
        &mut c,
        Key::Record(&lo_key, nterms),
        seek_kind,
        &mut e.decode,
    )?;
    let mut prior = Bytes::new();
    let mut has_prior = false;
    let mut count = 0u64;
    let sql = live_sql(p);
    while let Some(pos) = at {
        let data = payload_at(p, ix, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut e.row)?;
        let entry = &e.row;
        if hi_is_lo {
            let ord = compare_record(ix, entry, &lo_key, nterms, &mut e.decode)?;
            if matches!(ord, Ordering::Greater) {
                break;
            }
            if matches!(ord, Ordering::Less) || matches!(bound, Some(n) if count >= n) {
                return Err(Error::Corrupt);
            }
        } else {
            if !has_prior {
                let lo_ord = compare_record(ix, entry, &lo_key, 1, &mut e.decode)?;
                if matches!(lo_ord, Ordering::Less)
                    || (matches!(lo_ord, Ordering::Equal) && !lo_inc)
                {
                    return Err(Error::Corrupt);
                }
            }
            if has_hi {
                let ord = compare_record(ix, entry, &hi_key, 1, &mut e.decode)?;
                if matches!(ord, Ordering::Greater) || (matches!(ord, Ordering::Equal) && !hi_inc) {
                    break;
                }
            }
        }
        if check_order
            && has_prior
            && !matches!(
                compare_record(
                    ix,
                    &prior,
                    entry,
                    ix.order.len() as u64 as u32,
                    &mut e.decode
                )?,
                Ordering::Less
            )
        {
            return Err(Error::Corrupt);
        }
        let row = mu_resolve(p, primary, t, ix, entry, &mut e.decode)?;
        if check_order {
            prior.clear();
            prior.push_bytes(entry);
            has_prior = true;
        }
        if mu_matches(q, t, &row, &mut e.result, sql)? {
            mu_locator(primary, &row, &mut work.key_buf.bytes)?;
            if ordered {
                spool_row(&mut p.work, &mut work.targets, &work.key_buf.bytes)?;
            } else {
                sort_add(
                    &mut p.work,
                    &mut work.changes,
                    cat,
                    primary.id,
                    ChangeKind::Add,
                    count,
                    &work.key_buf.bytes,
                )?;
            }
            count += 1;
        } else if require_match {
            return Err(Error::Corrupt);
        }
        at = advance(p, ix, &mut c, &mut e.decode)?;
    }
    if require_match {
        let Some(matched) = bound else {
            return Ok(None);
        };
        if matched != count {
            return Ok(None);
        }
    }
    if !ordered && count > 0 {
        mu_drain_sorted(p, cat, e, work, count)?;
    }
    Ok(Some(count))
}

pub fn mu_select(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    q: &Query,
    facts: &Evidence,
    e: &mut ExecScratch,
    work: &mut StatementWork,
) -> Result<SearchProof, Error> {
    let t = &cat.schema.tables[table.raw as usize];
    let tref = writable_ref(t);
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    reject_indexed_between(tref, q)?;
    if t.without_rowid
        && let Some(filter) = q.filter
        && mu_pk_prefix(primary, q, filter)?.is_some()
    {
        mu_primary(p, cat, table, q, None, e, work)?;
        return Ok(SearchProof::Primary);
    }
    if facts.trusted
        && let Some(expr) = q.filter
        && let Some(found) = mu_find_index_prefix(cat, table, q, expr)
    {
        let (tree, vals) = found;
        if let Some(n) = mu_scan_index(
            p,
            cat,
            q,
            MuScanSpec {
                table,
                tree,
                mode: MuScanMode::Prefix(vals, false),
            },
            e,
            work,
        )? {
            return Ok(SearchProof::Bounded(tree, n));
        }
    }
    let floor = p.work.spool_top;
    if let Some(cmp) = mu_eq_cmp(tref, q)
        && let Val::Int(x) = cmp.lit
    {
        let column = ColumnId { raw: cmp.col };
        let bound = class_bound(facts, table, column, x);
        for &tree in cat.tables[table.raw as usize].secondaries.iter() {
            let ix = &cat.trees[tree.raw as usize];
            if ix.partial.is_some() {
                continue;
            }
            if ix.slots.is_empty()
                || ix.slots[0] != Field::Column(column)
                || !matches!(ix.order[0].coll, Collation::Binary)
            {
                continue;
            }
            if let Some(n) = mu_scan_index(
                p,
                cat,
                q,
                MuScanSpec {
                    table,
                    tree,
                    mode: MuScanMode::Exact(vec![OwnedVal::Int(x)], bound),
                },
                e,
                work,
            )? {
                return Ok(SearchProof::Bounded(tree, n));
            }
            // Only a valid but inconclusive range gets here. Every match in
            // the original primary must have the exact expected old entry.
            reset_work_to(&mut p.work, work, floor);
            mu_primary(p, cat, table, q, Some(tree), e, work)?;
            return Ok(SearchProof::Primary);
        }
    } else if !mu_has_primary_narrow(primary, t, tref, q)? {
        if let Some(expr) = q.filter
            && let Some(found) = mu_find_index_prefix(cat, table, q, expr)
        {
            let (ptree, pvals) = found;
            let pix = &cat.trees[ptree.raw as usize];
            if mu_use_untrusted_prefix(tref, pix, &pvals)
                && mu_coverage_exact(cat, p, facts, pix)
                && mu_scan_index(
                    p,
                    cat,
                    q,
                    MuScanSpec {
                        table,
                        tree: ptree,
                        mode: MuScanMode::Prefix(pvals, true),
                    },
                    e,
                    work,
                )?
                .is_some()
            {
                return Ok(SearchProof::Complete(ptree));
            }
        }
        if let Some(picked) = mu_pick_range(cat, p, table, q, facts) {
            let (tree, range) = picked;
            let ix = &cat.trees[tree.raw as usize];
            if mu_coverage_exact(cat, p, facts, ix)
                && mu_scan_index(
                    p,
                    cat,
                    q,
                    MuScanSpec {
                        table,
                        tree,
                        mode: MuScanMode::Range(range),
                    },
                    e,
                    work,
                )?
                .is_some()
            {
                return Ok(SearchProof::Complete(tree));
            }
        }
    }
    mu_primary(p, cat, table, q, None, e, work)?;
    Ok(SearchProof::Primary)
}

/// DML execution entry point: prefers authoritative clustered PK prefix and
/// class-bounded secondary equality first, and certifies an eligible secondary
/// index once per `(cat.epoch, p.mutation)` when `class_bound` collides or is
/// unavailable (e.g. >16,384 rows, composite equality prefixes, or TEXT keys).
pub fn mu_select_for_modify(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    q: &Query,
    facts: &mut Evidence,
    e: &mut ExecScratch,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<SearchProof, Error> {
    let t = &cat.schema.tables[table.raw as usize];
    let tref = writable_ref(t);
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    reject_indexed_between(tref, q)?;
    if mu_has_primary_narrow(primary, t, tref, q)? {
        mu_primary(p, cat, table, q, None, e, work)?;
        return Ok(SearchProof::Primary);
    }
    if !facts.trusted {
        let floor = p.work.spool_top;
        if let Some(cmp) = mu_eq_cmp(tref, q)
            && let Val::Int(x) = cmp.lit
        {
            let column = ColumnId { raw: cmp.col };
            let bound = class_bound(facts, table, column, x);
            for &tree in cat.tables[table.raw as usize].secondaries.iter() {
                let ix = &cat.trees[tree.raw as usize];
                if ix.partial.is_some() {
                    continue;
                }
                if ix.slots.is_empty()
                    || ix.slots[0] != Field::Column(column)
                    || !matches!(ix.order[0].coll, Collation::Binary)
                {
                    continue;
                }
                if !mu_coverage_exact(cat, p, facts, ix) {
                    if let Some(n) = mu_scan_index(
                        p,
                        cat,
                        q,
                        MuScanSpec {
                            table,
                            tree,
                            mode: MuScanMode::Exact(vec![OwnedVal::Int(x)], bound),
                        },
                        e,
                        work,
                    )? {
                        return Ok(SearchProof::Bounded(tree, n));
                    }
                    reset_work_to(&mut p.work, work, floor);
                    mu_certify_index(p, cat, table, ix, facts, tmp)?;
                }
                if mu_scan_index(
                    p,
                    cat,
                    q,
                    MuScanSpec {
                        table,
                        tree,
                        mode: MuScanMode::Prefix(vec![OwnedVal::Int(x)], true),
                    },
                    e,
                    work,
                )?
                .is_some()
                {
                    return Ok(SearchProof::Complete(tree));
                }
                reset_work_to(&mut p.work, work, floor);
                mu_primary(p, cat, table, q, Some(tree), e, work)?;
                return Ok(SearchProof::Primary);
            }
        }
        if let Some(expr) = q.filter
            && let Some(found) = mu_find_index_prefix(cat, table, q, expr)
        {
            let (ptree, pvals) = found;
            let pix = &cat.trees[ptree.raw as usize];
            if mu_use_untrusted_prefix(tref, pix, &pvals) {
                let mut certified = mu_coverage_exact(cat, p, facts, pix);
                if !certified {
                    if pvals.len() > 1
                        && let Some(pb) =
                            mu_exact_prefix_bound(tref, q, expr, pix, &pvals, facts, table)
                    {
                        if let Some(n) = mu_scan_index(
                            p,
                            cat,
                            q,
                            MuScanSpec {
                                table,
                                tree: ptree,
                                mode: MuScanMode::Exact(pvals.clone(), Some(pb)),
                            },
                            e,
                            work,
                        )? {
                            return Ok(SearchProof::Bounded(ptree, n));
                        }
                        reset_work_to(&mut p.work, work, floor);
                    }
                    if !mu_tree_prefix_has_mixed_affinity(p, pix, &pvals, &mut e.decode)? {
                        mu_certify_index(p, cat, table, pix, facts, tmp)?;
                        certified = true;
                    }
                }
                if certified {
                    if mu_scan_index(
                        p,
                        cat,
                        q,
                        MuScanSpec {
                            table,
                            tree: ptree,
                            mode: MuScanMode::Prefix(pvals, true),
                        },
                        e,
                        work,
                    )?
                    .is_some()
                    {
                        return Ok(SearchProof::Complete(ptree));
                    }
                    reset_work_to(&mut p.work, work, floor);
                }
            }
        }
        mu_ensure_range_coverage(p, cat, table, q, facts, tmp)?;
    }
    mu_select(p, cat, table, q, facts, e, work)
}

/// Bind the sole cached comparison operand without modifying the program.
pub fn targets(
    p: &mut Pager,
    cat: &Catalog,
    change: &Mutation,
    facts: &Evidence,
    e: &mut ExecScratch,
    work: &mut StatementWork,
) -> Result<SearchProof, Error> {
    if cat.epoch != p.schema_epoch {
        return Err(Error::Corrupt);
    }
    let ChangeTarget::Table(table) = change.target else {
        return Err(Error::Usage);
    };
    if e.values.is_empty() {
        return mu_select(p, cat, table, &change.query, facts, e, work);
    }
    let Some(expr) = change.query.filter else {
        return Err(Error::Corrupt);
    };
    let holes = [Hole {
        param: ParamId { raw: 0 },
        expr,
        kind: HoleKind::Int,
    }];
    let q = bound_query(&change.query, &holes, &e.values)?;
    mu_select(p, cat, table, &q, facts, e, work)
}

// Constraints see the row after assignment and affinity, before any edit.
/// Type failures always abort. NOT NULL, in contrast, can be handled
/// by the statement's conflict action, even on an unrelated column.
pub fn strict_row(p: &mut Pager, rules: &Rules, row: &WriteRow) -> Result<(), Error> {
    if rules.strict.is_empty() {
        return Ok(());
    }
    if rules.strict.len() != row.vals.len() {
        return Err(Error::Corrupt);
    }
    for i in 0..row.vals.len() as u64 {
        if !strict_admits(rules.strict[i as usize], tr_serial(&row.vals[i as usize])?) {
            fail_constraint(p, EXT_CONSTRAINT_DATATYPE)?;
        }
    }
    Ok(())
}

/// Returns 0 when `row` passes NOT NULL, STRICT, and CHECK; otherwise returns
/// the SQLite extended constraint code (NOTNULL = 1299 or CHECK = 275).
/// STRICT failures abort immediately with DATATYPE = 3091.
pub fn mu_accepts(
    p: &mut Pager,
    t: &Table,
    rules: &Rules,
    row: &WriteRow,
    sql: SqlState,
) -> Result<i32, Error> {
    let rej = mu_check_not_null(t, rules, row)?;
    if rej != 0 {
        return Ok(rej);
    }
    strict_row(p, rules, row)?;
    if rules.checks.is_empty() {
        return Ok(0);
    }
    let tuple = mu_tuple(t, row)?;
    let view_row = mu_view(writable_ref(t), &tuple, row.id, &[], sql);
    let mut tmp = Bytes::new();
    for q in rules.checks.iter() {
        tmp.clear();
        if matches!(
            predicate(q, &view_row, q.cols[0].expr, &mut tmp)?,
            Tri::False
        ) {
            return Ok(EXT_CONSTRAINT_CHECK);
        }
    }
    Ok(0)
}

pub fn mu_same(primary: &TreeSpec, a: Key<'_>, b: Key<'_>, d: &mut Decode) -> Result<bool, Error> {
    match a {
        Key::Rowid(n) => Ok(matches!(b, Key::Rowid(m) if n == m)),
        Key::Record(bytes, terms) => {
            let Key::Record(other, _) = b else {
                return Err(Error::Corrupt);
            };
            Ok(matches!(
                compare_record(primary, bytes, other, terms, d)?,
                Ordering::Equal
            ))
        }
    }
}

pub fn mu_conflict(
    p: &mut Pager,
    ext: i32,
    primary: &TreeSpec,
    key: Key<'_>,
    old: Option<Key<'_>>,
    mode: Conflict,
    victims: &mut Vec<SavedKey>,
    d: &mut Decode,
) -> Result<Decision, Error> {
    if let Some(own) = old
        && mu_same(primary, key, own, d)?
    {
        return Ok(Decision::Apply);
    }
    if mode == Conflict::Ignore {
        p.err_ext = ext;
        return Ok(Decision::Skip);
    }
    if mode != Conflict::Replace {
        fail_constraint(p, ext)?;
    }
    for v in victims.iter() {
        let saved = match v {
            SavedKey::Rowid(n) => Key::Rowid(*n),
            SavedKey::Record(b, n) => Key::Record(b, *n),
        };
        if mu_same(primary, key, saved, d)? {
            return Ok(Decision::Apply);
        }
    }
    match key {
        Key::Rowid(id) => victims.push(SavedKey::Rowid(id)),
        Key::Record(bytes, n) => {
            let mut saved = Bytes::new();
            saved.push_bytes(bytes);
            victims.push(SavedKey::Record(saved, n));
        }
    }
    Ok(Decision::Apply)
}
