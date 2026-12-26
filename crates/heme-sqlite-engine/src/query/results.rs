pub mod project;
pub use project::*;

use crate::*;

/// Results which must outlive a cursor step have independent typed columns.
/// Direction, collation and NULL placement live once in the bound ORDER BY.
#[derive(Debug)]
pub struct OutRow {
    pub vals: Vec<OwnedVal>,
    pub keys: Vec<OwnedVal>,
    pub ord: u64,
    pub bytes: u64,
    pub col0_json: bool,
}

/// Per-row runtime error deferred for an unordered correlated scalar subquery.
#[derive(Clone, Copy, Debug)]
pub struct RowErr {
    pub ord: u64,
    pub err: Error,
    pub skippable: bool,
}

/// Per-key runtime error that poisons an ordered or grouped correlation key.
#[derive(Debug)]
pub struct KeyErr {
    pub key: OwnedVal,
    pub err: Error,
}

#[derive(Debug)]
pub struct Results {
    pub rows: Vec<OutRow>,
    pub row_errs: Vec<RowErr>,
    pub poison_errs: Vec<KeyErr>,
    pub distinct: SecureMap<Vec<u8>, u8>,
    pub cap: u64,
    pub retained: u64,
    pub skipped: u64,
    pub peak: u64,
    pub key_buf: Bytes,
    pub alias_ready: u8,
    pub alias_all: bool,
    pub order_aliases: Vec<i64>,
    pub order_colls: Vec<Collation>,
    pub col_mult: Vec<u64>,
    pub win: WinBuf,
}

#[derive(Clone, Copy, Debug)]
pub struct IntSortSlot {
    pub sort_key: u64,
    pub ord: u64,
    pub idx: u32,
    pub null_rank: u8,
}

pub const MAX_RETAINED: u64 = 134_217_728;

pub const KEY_NULL: u8 = 0;

pub const KEY_INT: u8 = 1;

pub const KEY_REAL: u8 = 2;

pub const KEY_TEXT: u8 = 3;

pub const KEY_BLOB: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NullPair {
    Neither,
    Left,
    Right,
    Both,
}

#[inline]
pub fn charge(bytes: &mut u64, n: u64) -> Result<(), Error> {
    if n > MAX_RETAINED - *bytes {
        return Err(Error::ResourceLimit);
    }
    *bytes += n;
    Ok(())
}

#[inline]
pub fn null_rank_of(nulls: NullPlacement, desc: bool) -> u8 {
    match nulls {
        NullPlacement::First => 0,
        NullPlacement::Last => 2,
        NullPlacement::Native => {
            if desc {
                2
            } else {
                0
            }
        }
    }
}

#[inline]
pub fn apply_dir(desc: bool, ord: Ordering) -> Ordering {
    if desc { flip_ord(ord) } else { ord }
}

#[inline]
pub fn order_nulls(nulls: NullPlacement, desc: bool, pair: NullPair) -> Option<Ordering> {
    match pair {
        NullPair::Neither => None,
        NullPair::Both => Some(Ordering::Equal),
        NullPair::Left => Some(if null_rank_of(nulls, desc) == 0 {
            Ordering::Less
        } else {
            Ordering::Greater
        }),
        NullPair::Right => Some(if null_rank_of(nulls, desc) == 0 {
            Ordering::Greater
        } else {
            Ordering::Less
        }),
    }
}

#[inline]
pub fn owned_is_null(v: &OwnedVal) -> bool {
    match v {
        OwnedVal::Null => true,
        OwnedVal::Real(f) => (*f).is_nan(),
        _ => false,
    }
}

#[inline]
pub fn val_is_null(v: Val) -> bool {
    match v {
        Val::Null => true,
        Val::Real(f) => f.is_nan(),
        _ => false,
    }
}

/// Bucket rank in `0..=4` preserving NULL placement, SQLite storage-class order
/// (`INT/REAL < TEXT < BLOB`), and `DESC` inversion of non-NULL classes.
#[inline]
pub fn class_rank_of(tag: u8, nulls: NullPlacement, desc: bool) -> u8 {
    if tag == KEY_NULL {
        return if null_rank_of(nulls, desc) == 0 { 0 } else { 4 };
    }
    if tag == KEY_TEXT {
        return 2;
    }
    if tag == KEY_BLOB {
        return if desc { 1 } else { 3 };
    }
    if desc { 3 } else { 1 }
}

#[inline]
pub fn key_class(tag: u8) -> u8 {
    if tag == KEY_TEXT {
        2
    } else if tag == KEY_BLOB {
        3
    } else {
        1
    }
}

/// Monotonic IEEE-754 order key for non-NaN `f64` with `-0.0` canonicalized to
/// `+0.0`. Because `i64.to_f64()` is monotonically non-decreasing, different keys
/// strictly decide both `INT` and `REAL` pairs; equal keys fall through to exact
/// integer and `cmp_int_real` comparison.
#[inline]
pub fn encode_f64_order(f: f64) -> u64 {
    let x = if f == 0.0 { 0.0 } else { f };
    let bits = x.to_bits();
    if (bits >> 63) != 0 {
        bits ^ u64::MAX
    } else {
        bits ^ 0x8000_0000_0000_0000
    }
}

#[inline]
pub fn has_zero_byte(w: u64) -> bool {
    (w.wrapping_sub(0x0101_0101_0101_0101) & (w ^ u64::MAX) & 0x8080_8080_8080_8080) != 0
}

/// Whether any of the 5 bytes packed in the low 40 bits of `c` is zero.
#[inline]
pub fn chunk40_has_zero(c: u64) -> bool {
    has_zero_byte((c << 24) | 0x00ff_ffff)
}

/// Fold ASCII `A..Z` to `a..z` across eight bytes without altering non-ASCII bytes.
#[inline]
pub fn fold_ascii_u64(w: u64) -> u64 {
    let high = w & 0x8080_8080_8080_8080;
    let lo7 = w & 0x7f7f_7f7f_7f7f_7f7f;
    let ge_a = lo7.wrapping_add(0x3f3f_3f3f_3f3f_3f3f) & 0x8080_8080_8080_8080;
    let gt_z = lo7.wrapping_add(0x2525_2525_2525_2525) & 0x8080_8080_8080_8080;
    w | ((ge_a & (gt_z ^ u64::MAX) & (high ^ u64::MAX)) >> 2)
}

/// Big-endian 8-byte prefix of `b[0..n]`, zero-padded on the right.
#[inline]
pub fn bytes_prefix_be(b: &[u8], n: u64) -> u64 {
    if n >= 8 {
        return load_u64_be(b, 0);
    }
    let mut out = 0u64;
    for i in 0..n {
        out |= (b[i as usize] as u64) << ((7 - i) * 8);
    }
    out
}

/// Collation-normalized 8-byte prefix and tie-break length of TEXT bytes.
/// `RTRIM` trims trailing ASCII spaces; `NOCASE` stops at the first NUL while
/// retaining the full byte length for the tie-break.
#[inline]
pub fn text_prefix_be(b: &[u8], coll: Collation) -> (u64, u64) {
    if matches!(coll, Collation::RTrim) {
        let n = rtrim_len(b);
        return (bytes_prefix_be(b, n), n);
    }
    if matches!(coll, Collation::NoCase) {
        if b.len() >= 8 {
            let raw = load_u64_be(b, 0);
            if !has_zero_byte(raw) {
                return (fold_ascii_u64(raw), b.len() as u64);
            }
        }
        let n = (b.len() as u64).min(8);
        let mut out = 0u64;
        for i in 0..n {
            let c = b[i as usize];
            if c == 0 {
                break;
            }
            out |= (c.to_ascii_lowercase() as u64) << ((7 - i) * 8);
        }
        return (out, b.len() as u64);
    }
    (bytes_prefix_be(b, b.len() as u64), b.len() as u64)
}

/// Normalized 5-byte big-endian chunk starting at `depth` (in the low 40 bits),
/// zero-padded on the right, together with the effective byte length.
/// For `NOCASE`, callers guarantee no byte in `0..depth` was NUL.
#[inline]
pub fn bytes_chunk40(b: &[u8], coll: Collation, depth: u64) -> (u64, u64) {
    let eff = if matches!(coll, Collation::RTrim) {
        rtrim_len(b)
    } else {
        b.len() as u64
    };
    if eff <= depth {
        return (0, eff);
    }
    let rem = eff - depth;
    if matches!(coll, Collation::NoCase) {
        if b.len() as u64 - depth >= 8 {
            let raw = load_u64_be(b, depth) & 0xffff_ffff_ff00_0000;
            let masked = raw | 0x00ff_ffff;
            if !has_zero_byte(masked) {
                return (fold_ascii_u64(raw) >> 24, eff);
            }
        }
        let take = rem.min(5);
        let mut out = 0u64;
        for i in 0..take {
            let c = b[(depth + i) as usize];
            if c == 0 {
                break;
            }
            out |= (c.to_ascii_lowercase() as u64) << ((4 - i) * 8);
        }
        return (out, eff);
    }
    if rem >= 8 {
        return (load_u64_be(b, depth) >> 24, eff);
    }
    let take = rem.min(5);
    let mut out = 0u64;
    for i in 0..take {
        out |= (b[(depth + i) as usize] as u64) << ((4 - i) * 8);
    }
    (out, eff)
}

/// Unsigned byte comparison when `a.len > 8`, `b.len > 8`, and `a[0..8] == b[0..8]`.
#[inline]
pub fn bytes_cmp_after8(a: &[u8], b: &[u8]) -> Ordering {
    let n = (a.len() as u64).min(b.len() as u64);
    if n <= 16 {
        let ta = load_u64_be(a, n - 8);
        let tb = load_u64_be(b, n - 8);
        if ta != tb {
            return if ta < tb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        return (a.len() as u64).cmp(&(b.len() as u64));
    }
    let xa = load_u64_be(a, 8);
    let xb = load_u64_be(b, 8);
    if xa != xb {
        return if xa < xb {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if n <= 24 {
        let ta = load_u64_be(a, n - 8);
        let tb = load_u64_be(b, n - 8);
        if ta != tb {
            return if ta < tb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        return (a.len() as u64).cmp(&(b.len() as u64));
    }
    let ya = load_u64_be(a, 16);
    let yb = load_u64_be(b, 16);
    if ya != yb {
        return if ya < yb {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if n <= 32 {
        let ta = load_u64_be(a, n - 8);
        let tb = load_u64_be(b, n - 8);
        if ta != tb {
            return if ta < tb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        return (a.len() as u64).cmp(&(b.len() as u64));
    }
    cmp_bytes(&a[24..a.len()], &b[24..b.len()])
}

/// `NOCASE` comparison starting at `start`, assuming bytes `0..start` of both
/// slices are already known to be NUL-free and equal after ASCII folding.
#[inline]
pub fn compare_nocase_from(a: &[u8], b: &[u8], start: u64) -> Ordering {
    let n = (a.len() as u64).min(b.len() as u64);
    if start < n {
        let mut off = start;
        while n.wrapping_sub(off) >= 8 {
            let xa = load_u64_be(a, off);
            let xb = load_u64_be(b, off);
            if has_zero_byte(xa) || has_zero_byte(xb) {
                break;
            }
            let fa = fold_ascii_u64(xa);
            let fb = fold_ascii_u64(xb);
            if fa != fb {
                return if fa < fb {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            off = off.wrapping_add(8);
        }
        for i in off..n {
            let x = a[i as usize].to_ascii_lowercase();
            let y = b[i as usize].to_ascii_lowercase();
            if x != y {
                return x.cmp(&y);
            }
            if x == 0 {
                break;
            }
        }
    }
    (a.len() as u64).cmp(&(b.len() as u64))
}

/// `NOCASE` comparison when bytes `0..8` of both slices are already known to be
/// NUL-free and equal after ASCII folding.
pub fn compare_nocase_from8(a: &[u8], b: &[u8]) -> Ordering {
    compare_nocase_from(a, b, 8)
}

#[inline]
pub fn compare_text_fast(a: &[u8], b: &[u8], coll: Collation, pa: u64, pb: u64) -> Ordering {
    if pa != pb {
        return if pa < pb {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if matches!(coll, Collation::RTrim) {
        let na = rtrim_len(a);
        let nb = rtrim_len(b);
        if na <= 8 && nb <= 8 {
            return na.cmp(&nb);
        }
        if na <= 8 {
            return Ordering::Less;
        }
        if nb <= 8 {
            return Ordering::Greater;
        }
        return bytes_cmp_after8(&a[..na as usize], &b[..nb as usize]);
    }
    if matches!(coll, Collation::NoCase) {
        if has_zero_byte(pa) {
            return (a.len() as u64).cmp(&(b.len() as u64));
        }
        return compare_nocase_from8(a, b);
    }
    if a.len() <= 8 && b.len() <= 8 {
        return (a.len() as u64).cmp(&(b.len() as u64));
    }
    if a.len() <= 8 {
        return Ordering::Less;
    }
    if b.len() <= 8 {
        return Ordering::Greater;
    }
    bytes_cmp_after8(a, b)
}

pub fn compare_text_slice(a: &[u8], b: &[u8], coll: Collation) -> Ordering {
    if matches!(coll, Collation::RTrim) {
        return cmp_bytes(&a[..rtrim_len(a) as usize], &b[..rtrim_len(b) as usize]);
    }
    if matches!(coll, Collation::NoCase) {
        return compare_nocase_from(a, b, 0);
    }
    cmp_bytes(a, b)
}

pub fn compare_num_tags(ta: u8, wa: u64, tb: u8, wb: u64) -> Ordering {
    if ta == KEY_INT {
        if tb == KEY_INT {
            return (wa as i64).cmp(&(wb as i64));
        }
        return cmp_int_real(wa as i64, f64::from_bits(wb)).unwrap_or(Ordering::Equal);
    }
    let rx = f64::from_bits(wa);
    if tb == KEY_INT {
        return match cmp_int_real(wb as i64, rx) {
            Some(o) => flip_ord(o),
            None => Ordering::Equal,
        };
    }
    let ry = f64::from_bits(wb);
    if rx < ry {
        Ordering::Less
    } else if rx > ry {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// Compare two non-NULL, non-NaN `OwnedVal`s whose raw 8-byte prefixes are `pa` and `pb`.
pub fn compare_owned_with_prefix(
    a: &OwnedVal,
    b: &OwnedVal,
    coll: Collation,
    pa: u64,
    pb: u64,
) -> Ordering {
    if let OwnedVal::Text(sa) = a
        && let OwnedVal::Text(sb) = b
    {
        return compare_text_fast(sa, sb, coll, pa, pb);
    }
    if let OwnedVal::Blob(ba) = a
        && let OwnedVal::Blob(bb) = b
    {
        return compare_text_fast(ba, bb, Collation::Binary, pa, pb);
    }
    if let OwnedVal::Int(xi) = a {
        if let OwnedVal::Int(yi) = b {
            return (*xi).cmp(yi);
        }
        if let OwnedVal::Real(ry) = b {
            return cmp_int_real(*xi, *ry).unwrap_or(Ordering::Equal);
        }
    } else if let OwnedVal::Real(rx) = a {
        if let OwnedVal::Int(yi) = b {
            return match cmp_int_real(*yi, *rx) {
                Some(o) => flip_ord(o),
                None => Ordering::Equal,
            };
        }
        if let OwnedVal::Real(ry) = b {
            return if *rx < *ry {
                Ordering::Less
            } else if *rx > *ry {
                Ordering::Greater
            } else {
                Ordering::Equal
            };
        }
    }
    compare_owned(a, b, coll)
}

pub fn compare_owned_term(
    nulls: NullPlacement,
    desc: bool,
    coll: Collation,
    x: &OwnedVal,
    y: &OwnedVal,
) -> Ordering {
    if let OwnedVal::Int(xi) = x
        && let OwnedVal::Int(yi) = y
    {
        return apply_dir(desc, (*xi).cmp(yi));
    }
    if let Some(ord) = order_nulls(
        nulls,
        desc,
        if owned_is_null(x) {
            if owned_is_null(y) {
                NullPair::Both
            } else {
                NullPair::Left
            }
        } else if owned_is_null(y) {
            NullPair::Right
        } else {
            NullPair::Neither
        },
    ) {
        return ord;
    }
    if let OwnedVal::Text(sa) = x
        && let OwnedVal::Text(sb) = y
    {
        return apply_dir(desc, compare_text_slice(sa, sb, coll));
    }
    if let OwnedVal::Blob(ba) = x
        && let OwnedVal::Blob(bb) = y
    {
        return apply_dir(desc, cmp_bytes(ba, bb));
    }
    apply_dir(desc, compare_owned(x, y, coll))
}

/// Whether `q.order[order_idx]` evaluates the exact same deterministic stored,
/// rowid, or aggregate reference as projected column `j`.
pub fn order_alias_col(q: &Query, order_idx: u64) -> Option<u64> {
    let target = gs_target(q, q.order[order_idx as usize].expr);
    let kind = q.exprs[target.raw as usize].kind;
    match kind {
        ExprKind::Col(ci) => {
            for j in 0..q.cols.len() as u64 {
                if let ExprKind::Col(cj) =
                    q.exprs[gs_target(q, q.cols[j as usize].expr).raw as usize].kind
                    && cj == ci
                {
                    return Some(j);
                }
            }
            None
        }
        ExprKind::Rowid => {
            for j in 0..q.cols.len() as u64 {
                if matches!(
                    q.exprs[gs_target(q, q.cols[j as usize].expr).raw as usize].kind,
                    ExprKind::Rowid
                ) {
                    return Some(j);
                }
            }
            None
        }
        ExprKind::Agg(ai) => {
            for j in 0..q.cols.len() as u64 {
                if let ExprKind::Agg(aj) =
                    q.exprs[gs_target(q, q.cols[j as usize].expr).raw as usize].kind
                    && aj == ai
                {
                    return Some(j);
                }
            }
            None
        }
        ExprKind::Win(wi) => {
            for j in 0..q.cols.len() as u64 {
                if let ExprKind::Win(wj) =
                    q.exprs[gs_target(q, q.cols[j as usize].expr).raw as usize].kind
                    && wj == wi
                {
                    return Some(j);
                }
            }
            None
        }
        _ => None,
    }
}

pub fn resolve_order_terms(q: &Query, aliases: &mut Vec<i64>, colls: &mut Vec<Collation>) {
    let n = q.order.len() as u64;
    aliases.clear();
    colls.clear();
    if n == 0 {
        return;
    }
    aliases.reserve(n as usize);
    colls.reserve(n as usize);
    for i in 0..n {
        colls.push(expr_coll(q, q.order[i as usize].expr));
        aliases.push(match order_alias_col(q, i) {
            Some(j) => j as i64,
            None => -1,
        });
    }
}

/// Resolve each ORDER BY term's projected-column alias, collation, and per-column
/// charge multiplicity once per result set (re-resolving multi-row VALUES).
pub fn ensure_order_aliases(q: &Query, t: TableRef<'_>, r: &mut Results) {
    if r.alias_ready != 0 && q.value_rows.len() <= 1 {
        return;
    }
    resolve_order_terms(q, &mut r.order_aliases, &mut r.order_colls);
    r.col_mult.clear();
    let n = q.order.len() as u64;
    if n == 0 {
        r.alias_all = false;
        r.alias_ready = if q.value_rows.len() > 1 { 0 } else { 1 };
        return;
    }
    let mut all = true;
    for i in 0..n {
        if r.order_aliases[i as usize] < 0 {
            all = false;
        } else {
            let kind = q.exprs[gs_target(q, q.order[i as usize].expr).raw as usize].kind;
            if let ExprKind::Col(ci) = kind
                && ci != ROWID_COL
                && (ci as u64) < t.cols.len() as u64
                && (t.cols[ci as usize].generated_virtual
                    || dflt_short_unsupported(&t.cols[ci as usize].dflt))
            {
                all = false;
            }
        }
    }
    if all {
        r.col_mult.reserve(q.cols.len());
        for _ in 0..q.cols.len() as u64 {
            r.col_mult.push(1);
        }
        for i in 0..n {
            r.col_mult[r.order_aliases[i as usize] as u64 as usize] += 1;
        }
    }
    r.alias_all = all;
    r.alias_ready = if q.value_rows.len() > 1 { 0 } else { 1 };
}

pub fn compare_out_term_at(
    o: OrderKey,
    coll: Collation,
    a: &OutRow,
    b: &OutRow,
    i: u64,
    alias: i64,
) -> Ordering {
    let ak = !a.keys.is_empty();
    let bk = !b.keys.is_empty();
    if ak && bk {
        return compare_owned_term(
            o.nulls,
            o.desc,
            coll,
            &a.keys[i as usize],
            &b.keys[i as usize],
        );
    }
    if alias < 0 {
        if ak {
            return compare_owned_term(o.nulls, o.desc, coll, &a.keys[i as usize], &OwnedVal::Null);
        }
        if bk {
            return compare_owned_term(o.nulls, o.desc, coll, &OwnedVal::Null, &b.keys[i as usize]);
        }
        return Ordering::Equal;
    }
    let j = alias as u64;
    if !ak && !bk {
        return compare_owned_term(
            o.nulls,
            o.desc,
            coll,
            &a.vals[j as usize],
            &b.vals[j as usize],
        );
    }
    if ak {
        compare_owned_term(
            o.nulls,
            o.desc,
            coll,
            &a.keys[i as usize],
            &b.vals[j as usize],
        )
    } else {
        compare_owned_term(
            o.nulls,
            o.desc,
            coll,
            &a.vals[j as usize],
            &b.keys[i as usize],
        )
    }
}

pub fn compare_out_prefix_0(
    o: OrderKey,
    coll: Collation,
    a: &OutRow,
    b: &OutRow,
    alias0: i64,
    pa: u64,
    pb: u64,
) -> Ordering {
    let ak = !a.keys.is_empty();
    let bk = !b.keys.is_empty();
    if ak && bk {
        return apply_dir(
            o.desc,
            compare_owned_with_prefix(&a.keys[0], &b.keys[0], coll, pa, pb),
        );
    }
    if alias0 < 0 {
        return Ordering::Equal;
    }
    let j = alias0 as u64;
    if !ak && !bk {
        return apply_dir(
            o.desc,
            compare_owned_with_prefix(&a.vals[j as usize], &b.vals[j as usize], coll, pa, pb),
        );
    }
    if ak {
        apply_dir(
            o.desc,
            compare_owned_with_prefix(&a.keys[0], &b.vals[j as usize], coll, pa, pb),
        )
    } else {
        apply_dir(
            o.desc,
            compare_owned_with_prefix(&a.vals[j as usize], &b.keys[0], coll, pa, pb),
        )
    }
}

#[inline]
pub fn row_int_key0(r: &OutRow, alias0: i64) -> Option<Option<i64>> {
    if !r.keys.is_empty() {
        return match &r.keys[0] {
            OwnedVal::Int(k) => Some(Some(*k)),
            OwnedVal::Null => Some(None),
            _ => None,
        };
    }
    if alias0 >= 0 {
        return match &r.vals[alias0 as u64 as usize] {
            OwnedVal::Int(k) => Some(Some(*k)),
            OwnedVal::Null => Some(None),
            _ => None,
        };
    }
    Some(None)
}

#[inline]
pub fn row_owned_slot0(
    o: OrderKey,
    coll: Collation,
    r: &OutRow,
    alias0: i64,
    i: u64,
) -> IntSortSlot {
    if !r.keys.is_empty() {
        return owned_slot(o, coll, &r.keys[0], r.ord, i);
    }
    if alias0 >= 0 {
        return owned_slot(o, coll, &r.vals[alias0 as u64 as usize], r.ord, i);
    }
    owned_slot(o, coll, &OwnedVal::Null, r.ord, i)
}

#[inline]
pub fn row_chunk40_0(r: &OutRow, alias0: i64, coll: Collation, depth: u64) -> (u64, u64) {
    if !r.keys.is_empty() {
        return owned_chunk40(&r.keys[0], coll, depth);
    }
    if alias0 >= 0 {
        return owned_chunk40(&r.vals[alias0 as u64 as usize], coll, depth);
    }
    (0, 0)
}

#[inline]
pub fn owned_chunk40(v: &OwnedVal, coll: Collation, depth: u64) -> (u64, u64) {
    match v {
        OwnedVal::Text(s) => bytes_chunk40(s, coll, depth),
        OwnedVal::Blob(b) => bytes_chunk40(b, Collation::Binary, depth),
        _ => (0, 0),
    }
}

pub fn order_cmp_cached(
    order: &[OrderKey],
    aliases: &[i64],
    colls: &[Collation],
    a: &OutRow,
    b: &OutRow,
) -> Ordering {
    for i in 0..order.len() as u64 {
        let ord = compare_out_term_at(
            order[i as usize],
            colls[i as usize],
            a,
            b,
            i,
            aliases[i as usize],
        );
        if !matches!(ord, Ordering::Equal) {
            return ord;
        }
    }
    a.ord.cmp(&b.ord)
}

pub fn order_cmp(q: &Query, a: &OutRow, b: &OutRow) -> Ordering {
    for i in 0..q.order.len() as u64 {
        let o = q.order[i as usize];
        let alias: i64 = if !a.keys.is_empty() && !b.keys.is_empty() {
            -1
        } else {
            match order_alias_col(q, i) {
                Some(j) => j as i64,
                None => -1,
            }
        };
        let ord = compare_out_term_at(o, expr_coll(q, o.expr), a, b, i, alias);
        if !matches!(ord, Ordering::Equal) {
            return ord;
        }
    }
    a.ord.cmp(&b.ord)
}

#[inline]
pub fn int_slot_cmp(a: IntSortSlot, b: IntSortSlot) -> Ordering {
    if a.null_rank != b.null_rank {
        return a.null_rank.cmp(&b.null_rank);
    }
    if a.sort_key != b.sort_key {
        return a.sort_key.cmp(&b.sort_key);
    }
    if a.ord != b.ord {
        return a.ord.cmp(&b.ord);
    }
    a.idx.cmp(&b.idx)
}

#[inline]
pub fn encode_int_sort_key(k: i64, desc: bool) -> u64 {
    let u: u64 = k as u64 ^ 0x8000_0000_0000_0000;
    if desc { u ^ u64::MAX } else { u }
}

/// The slot of row `i` under `o` whose integer key is `key`, `.None` for NULL.
#[inline]
pub fn int_slot(o: OrderKey, key: Option<i64>, ord: u64, i: u64) -> IntSortSlot {
    let Some(k) = key else {
        return IntSortSlot {
            sort_key: 0,
            ord,
            idx: i as u32,
            null_rank: null_rank_of(o.nulls, o.desc),
        };
    };
    IntSortSlot {
        sort_key: encode_int_sort_key(k, o.desc),
        ord,
        idx: i as u32,
        null_rank: 1,
    }
}

#[inline]
pub fn owned_slot(o: OrderKey, coll: Collation, v: &OwnedVal, ord: u64, i: u64) -> IntSortSlot {
    let (tag, prefix) = match v {
        OwnedVal::Null => (KEY_NULL, 0),
        OwnedVal::Int(k) => (KEY_INT, encode_f64_order(*k as f64)),
        OwnedVal::Real(f) => {
            if (*f).is_nan() {
                (KEY_NULL, 0)
            } else {
                (KEY_REAL, encode_f64_order(*f))
            }
        }
        OwnedVal::Text(s) => (KEY_TEXT, text_prefix_be(s, coll).0),
        OwnedVal::Blob(b) => (KEY_BLOB, bytes_prefix_be(b, b.len() as u64)),
    };
    let rank = class_rank_of(tag, o.nulls, o.desc);
    let sort_key = if o.desc && tag != KEY_NULL {
        prefix ^ u64::MAX
    } else {
        prefix
    };
    IntSortSlot {
        sort_key,
        ord,
        idx: i as u32,
        null_rank: rank,
    }
}

/// Row indexes take the low bits of a packed slot; its rank and key the rest.
pub const PACK_IDX_BITS: u64 = 20;

pub const PACK_IDX_MASK: u64 = (1 << PACK_IDX_BITS) - 1;

pub const PACK_RANK_SHIFT: u64 = 61;

pub const PACK_KEY_SHIFT: u64 = 23;

pub const CHUNK40_MASK: u64 = 0x00ff_ffff_ffff;

pub const MSD_RADIX_MIN: u64 = 64;

pub const MSD_MAX_DEPTH: u64 = 40;

pub const MSD_STACK_CAP: u64 = 128;

pub const RUN_INSERT_MAX: u64 = 48;

/// Stably sort `slots` by key and ordinal, leaving each sorted position's
/// original row index in `.idx` (other fields are not rewritten on the packed
/// radix path). Returns false when `slots` was already in sorted order.
pub fn sort_slots(slots: &mut Vec<IntSortSlot>) -> bool {
    let n = slots.len() as u64;
    let top = (1u64 << (64 - PACK_IDX_BITS)) - 1;
    let mut lo = u64::MAX;
    let mut hi = 0u64;
    let mut sorted = true;
    let mut packable = n <= 1 << PACK_IDX_BITS;
    for i in 0..n {
        let s = slots[i as usize];
        if s.null_rank == 1 {
            lo = lo.min(s.sort_key);
            hi = hi.max(s.sort_key);
        }
        if i > 0 && matches!(int_slot_cmp(s, slots[(i - 1) as usize]), Ordering::Less) {
            sorted = false;
        }
        if i > 0 && s.ord < slots[(i - 1) as usize].ord {
            packable = false;
        }
    }
    if sorted {
        return false;
    }
    if packable && (lo > hi || hi - lo < top - 1) {
        // NULLs take the packed key's two ends, integers the range between.
        let mut packed = Vec::with_capacity(n as usize);
        for &s in slots.iter() {
            let key = if s.null_rank == 0 {
                0
            } else if s.null_rank == 2 {
                top
            } else {
                s.sort_key - lo + 1
            };
            packed.push((key << PACK_IDX_BITS) | s.idx as u64);
        }
        packed.sort_unstable();
        for i in 0..n {
            slots[i as usize].idx = (packed[i as usize] & PACK_IDX_MASK) as u32;
        }
    } else {
        slots.sort_unstable_by(|&a, &b| int_slot_cmp(a, b));
    }
    true
}

/// Pack `(null_rank, top41(sort_key), row_idx)` into `u64`s and radix-sort when
/// at least two buckets differ. Callers then refine equal-bucket runs `lo..hi`.
pub fn pack_radix_slots(slots: &[IntSortSlot]) -> Vec<u64> {
    let n = slots.len() as u64;
    let mut packed = Vec::with_capacity(n as usize);
    let mut lo_b = u64::MAX;
    let mut hi_b = 0u64;
    for i in 0..n {
        let s = slots[i as usize];
        let bucket = ((s.null_rank as u64) << (PACK_RANK_SHIFT - PACK_IDX_BITS))
            | (s.sort_key >> PACK_KEY_SHIFT);
        if bucket < lo_b {
            lo_b = bucket;
        }
        if bucket > hi_b {
            hi_b = bucket;
        }
        packed.push((bucket << PACK_IDX_BITS) | i);
    }
    if lo_b != hi_b {
        packed.sort_unstable();
    }
    packed
}

#[inline]
pub fn next_packed_run(packed: &[u64], lo: u64, limit: u64) -> u64 {
    let bucket = packed[lo as usize] >> PACK_IDX_BITS;
    let mut hi = lo + 1;
    while hi < limit && (packed[hi as usize] >> PACK_IDX_BITS) == bucket {
        hi += 1;
    }
    hi
}

#[inline]
pub fn scatter_packed_slots(packed: &[u64], slots: &mut Vec<IntSortSlot>) {
    for i in 0..packed.len() as u64 {
        slots[i as usize].idx = (packed[i as usize] & PACK_IDX_MASK) as u32;
    }
}

#[inline]
pub fn rank_is_bytes(rank: u64, desc: bool) -> bool {
    rank == 2 || rank == (if desc { 1 } else { 3 })
}
