pub mod access;
pub mod disjunctive;
pub use disjunctive::*;
pub mod plan;
pub mod seek;
pub use access::*;
pub use plan::*;
pub use seek::*;

use crate::*;

/// A large batch of point seeks costs more than abandoning an optional probe
/// and scanning the table. Explicit INDEXED BY instead has a hard memory limit.
pub const INDEX_PROBE_CAP: u64 = 256;

pub const MAX_INDEX_IDS: u64 = 1_048_576;

pub const MAX_INDEX_EQ: u64 = 4;

pub const EMPTY_INDEX_KEY: IndexKey = IndexKey {
    column: 0,
    coll: Collation::Binary,
    desc: false,
};

#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub value: Val,
    pub inclusive: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub lo: Option<Edge>,
    pub hi: Option<Edge>,
    pub equal: bool,
}

/// One bound operand stored inside a `Copy` [[IndexPlan]] without heap allocation.
#[derive(Clone, Copy, Debug)]
pub enum BoundVal {
    Lit(Val),
    /// Parameter slot index (0-based) resolved per execution against `values`.
    Param(u32),
    /// `TEXT` equal to `lits[off..off+len]` followed by one byte `last`.
    PlusByte {
        off: u32,
        len: u32,
        last: u8,
    },
    /// `TEXT` equal to `lits[a_off..a_off+a_len]` followed by `lits[b_off..b_off+b_len]`.
    Concat {
        a_off: u32,
        a_len: u32,
        b_off: u32,
        b_len: u32,
    },
    /// Single-byte `BLOB` `[byte]` used for the `BLOB` pass of `LIKE` prefix narrowing.
    BlobByte(u8),
}

#[derive(Clone, Copy, Debug)]
pub struct KeyEdge {
    pub value: BoundVal,
    pub inclusive: bool,
}

/// Leading equality prefix `0..eq_count` plus an optional range bound on the next key.
#[derive(Clone, Copy, Debug)]
pub struct CompositeSpec {
    pub eq_count: u8,
    pub has_range: bool,
    /// Non-zero (`1..=0x7e`) when the range came from `LIKE 'prefix%'` on a `TEXT`
    /// `NOCASE` index: holds the ASCII first byte so a second pass scans matching `BLOB`s.
    pub like_byte: u8,
    pub eq_keys: [IndexKey; 4],
    pub eq_affs: [Affinity; 4],
    pub eq_vals: [BoundVal; 4],
    pub range_key: IndexKey,
    pub range_aff: Affinity,
    pub range_lo: Option<KeyEdge>,
    pub range_hi: Option<KeyEdge>,
}

#[derive(Clone, Copy, Debug)]
pub enum IndexAccess {
    All,
    Bounded(IndexKey, Affinity, Bounds),
    Composite(CompositeSpec),
}

#[derive(Clone, Copy, Debug)]
pub enum IndexTail {
    Rowid,
    Primary(u64),
    Clustered(u64),
}

#[derive(Clone, Copy, Debug)]
pub struct IndexPlan {
    pub tail: IndexTail,
    pub root: u32,
    pub unique_eq: bool,
    pub arity: u64,
    pub access: IndexAccess,
    pub all_stripped: bool,
}

pub fn expr_all_stripped(q: &Query, e: ExprId, strip: &ExprStripSet) -> bool {
    if expr_strip_set_contains(strip, e) {
        return true;
    }
    if let ExprKind::And(a, b) = q.exprs[e.raw as usize].kind {
        return expr_all_stripped(q, a, strip) && expr_all_stripped(q, b, strip);
    }
    false
}

pub fn plan_ord_start(access: &IndexAccess) -> u64 {
    match access {
        IndexAccess::All => 0,
        IndexAccess::Bounded(_, _, b) => {
            if b.equal {
                1
            } else {
                0
            }
        }
        IndexAccess::Composite(spec) => spec.eq_count as u64,
    }
}

/// Exact `WHERE` conjunct IDs fully enforced by a planned [[IndexPlan]].
#[derive(Debug)]
pub struct ExprStripSet {
    pub count: u8,
    pub ids: [u32; 16],
}

impl ExprStripSet {
    pub fn add(&mut self, id: ExprId) {
        for i in 0..self.count as u64 {
            if self.ids[i as usize] == id.raw {
                return;
            }
        }
        if (self.count as u64) < 16 {
            self.ids[self.count as u64 as usize] = id.raw;
            self.count += 1;
        }
    }
}

pub fn expr_strip_set_contains(s: &ExprStripSet, id: ExprId) -> bool {
    for i in 0..s.count as u64 {
        if s.ids[i as usize] == id.raw {
            return true;
        }
    }
    false
}

#[derive(Debug)]
pub struct ColNarrow {
    pub aff: Affinity,
    pub lo: Option<KeyEdge>,
    pub hi: Option<KeyEdge>,
    pub equal: bool,
    pub like_byte: u8,
    pub eq_expr: Option<ExprId>,
    pub lo_expr: Option<ExprId>,
    pub hi_expr: Option<ExprId>,
    pub between_expr: Option<ExprId>,
}

/// Exact immediate successor of ASCII byte `b` (`1..=0x7e`) under `NOCASE` order.
#[inline]
pub fn nocase_next_byte(b: u8) -> u8 {
    if b == 0x40 {
        return 0x5b;
    }
    if b >= 0x41 && b <= 0x5a {
        return b + 33;
    }
    b + 1
}

#[inline]
pub fn swar_ascii_lower(x: u64) -> u64 {
    let lo7 = x & 0x7f7f_7f7f_7f7f_7f7f;
    let hi_bit = 0x8080_8080_8080_8080u64;
    let ge_a = lo7.wrapping_add(0x3f3f_3f3f_3f3f_3f3f);
    let le_z = lo7.wrapping_add(0x2525_2525_2525_2525) ^ hi_bit;
    let is_ascii = (x & hi_bit) ^ hi_bit;
    x | ((ge_a & le_z & is_ascii & hi_bit) >> 2u64)
}

#[inline]
pub fn coll_tag(c: Collation) -> u8 {
    match c {
        Collation::Binary => 0,
        Collation::NoCase => 1,
        Collation::RTrim => 2,
        Collation::Unknown => 3,
    }
}

#[inline]
pub fn tag_coll(t: u8) -> Collation {
    if t == 2 {
        Collation::RTrim
    } else if t == 1 {
        Collation::NoCase
    } else if t == 0 {
        Collation::Binary
    } else {
        Collation::Unknown
    }
}

#[inline(always)]
pub fn int_w(t: u8) -> u64 {
    if t <= 4 {
        t as u64
    } else if t >= 8 {
        0
    } else if t == 6 {
        8
    } else {
        6
    }
}

#[cold]
pub fn read_int_wide(b: &[u8], at: u64, t: u8) -> i64 {
    page_int(b, at, t)
}

/// Signed integer of SQLite serial type `t` (1..=6, 8, 9) at `at` without a
/// byte-by-byte loop when fewer than 8 bytes remain in the slice.
#[inline(always)]
pub fn read_int_fast(b: &[u8], at: u64, t: u8) -> i64 {
    if t == 1 && at < b.len() as u64 {
        return ((b[at as usize] as u64) << 56u64) as i64 >> 56i64;
    }
    if t == 2 && b.len() >= 2 && at <= (b.len() as u64).wrapping_sub(2) {
        return ((load_u16_be(b, at) as u64) << 48u64) as i64 >> 48i64;
    }
    if t == 3 && b.len() >= 3 && at <= (b.len() as u64).wrapping_sub(3) {
        return ((((b[at as usize] as u64) << 16u64) | load_u16_be(b, at.wrapping_add(1)) as u64)
            << 40u64) as i64
            >> 40i64;
    }
    if t == 4 && b.len() >= 4 && at <= (b.len() as u64).wrapping_sub(4) {
        return ((load_u32_be(b, at) as u64) << 32u64) as i64 >> 32i64;
    }
    if t == 8 {
        return 0;
    }
    if t == 9 {
        return 1;
    }
    if t == 6 && b.len() >= 8 && at <= (b.len() as u64).wrapping_sub(8) {
        return load_u64_be(b, at) as i64;
    }
    read_int_wide(b, at, t)
}

/// Cold wrapper so the rare final-7-byte integer tail stays out of hot seek loops.
pub fn page_int_tail(page: &[u8], at: u64, t: u8) -> i64 {
    if t == 8 {
        return 0;
    }
    if t == 9 {
        return 1;
    }
    if t < 1 || t > 6 {
        return 0;
    }
    let w = int_width(t);
    if w > page.len() as u64 || at > page.len() as u64 - w {
        return 0;
    }
    read_int_fast(page, at, t)
}

#[inline(always)]
pub fn page_int_inline(page: &[u8], at: u64, t: u8, w: u64) -> i64 {
    if w == 0 {
        return t.wrapping_sub(8) as i64;
    }
    if page.len() >= 8 && at <= (page.len() as u64).wrapping_sub(8) {
        return (load_u64_be(page, at) as i64)
            .wrapping_shr((8u64.wrapping_sub(w) << 3u64) as i64 as u32);
    }
    page_int_tail(page, at, t)
}

/// Conservative check for whether text `b` could equal any numeric value under
/// SQLite TEXT comparison affinity (used to gate early 1-row unique termination).
#[inline]
pub fn text_could_be_num(b: &[u8]) -> bool {
    let mut i = 0u64;
    while i < b.len() as u64 {
        let c = b[i as usize];
        if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' || c == 0x0b || c == 0x0c {
            i += 1;
        } else {
            break;
        }
    }
    if i < b.len() as u64 && (b[i as usize] == b'-' || b[i as usize] == b'+') {
        i += 1;
    }
    if i >= b.len() as u64 {
        return false;
    }
    let d = b[i as usize];
    (d >= b'0' && d <= b'9') || d == b'.' || d == b'I' || d == b'i' || d == b'N' || d == b'n'
}

#[inline]
pub fn is_full_eq_access(access: &IndexAccess, key_count: u64) -> bool {
    if key_count == 0 {
        return false;
    }
    match access {
        IndexAccess::All => false,
        IndexAccess::Bounded(_, _, b) => b.equal && key_count == 1,
        IndexAccess::Composite(s) => {
            !s.has_range && s.like_byte == 0 && s.eq_count as u64 == key_count
        }
    }
}

#[cold]
pub fn cmp_text_other(a: &[u8], b: &[u8], coll: u8) -> Ordering {
    compare_text(a, b, tag_coll(coll))
}

#[cold]
pub fn cmp_text_nocase_slow(a: &[u8], b: &[u8], start: u64) -> Ordering {
    let n: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    let mut i = start;
    while n.wrapping_sub(i) >= 8 {
        let la = swar_ascii_lower(load_u64_be(a, i));
        if has_zero_byte(la) {
            break;
        }
        let lb = swar_ascii_lower(load_u64_be(b, i));
        if la != lb {
            return if la < lb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        i = i.wrapping_add(8);
    }
    while i < n {
        let x = a[i as usize].to_ascii_lowercase();
        let y = b[i as usize].to_ascii_lowercase();
        if x != y {
            return x.cmp(&y);
        }
        if x == 0 {
            break;
        }
        i = i.wrapping_add(1);
    }
    (a.len() as u64).cmp(&(b.len() as u64))
}

#[inline]
pub fn cmp_bytes_bin(a: &[u8], b: &[u8]) -> Ordering {
    let n: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    if n >= 8 {
        let xa = load_u64_be(a, 0);
        let xb = load_u64_be(b, 0);
        if xa != xb {
            return if xa < xb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        if n <= 16 {
            let ta = load_u64_be(a, n.wrapping_sub(8));
            let tb = load_u64_be(b, n.wrapping_sub(8));
            if ta != tb {
                return if ta < tb {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            return (a.len() as u64).cmp(&(b.len() as u64));
        }
        return bytes_cmp_after8(a, b);
    }
    if n >= 4 {
        let xa = load_u32_be(a, 0);
        let xb = load_u32_be(b, 0);
        if xa != xb {
            return if xa < xb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let ta = load_u32_be(a, n.wrapping_sub(4));
        let tb = load_u32_be(b, n.wrapping_sub(4));
        if ta != tb {
            return if ta < tb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        return (a.len() as u64).cmp(&(b.len() as u64));
    }
    let mut i: u64 = 0;
    while i < n {
        let x = a[i as usize];
        let y = b[i as usize];
        if x != y {
            return x.cmp(&y);
        }
        i = i.wrapping_add(1);
    }
    (a.len() as u64).cmp(&(b.len() as u64))
}

#[inline]
pub fn cmp_text_nocase(a: &[u8], b: &[u8]) -> Ordering {
    let n: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    if n >= 8 {
        let la = swar_ascii_lower(load_u64_be(a, 0));
        if !has_zero_byte(la) {
            let lb = swar_ascii_lower(load_u64_be(b, 0));
            if la != lb {
                return if la < lb {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            if n <= 16 {
                let ta = swar_ascii_lower(load_u64_be(a, n.wrapping_sub(8)));
                if !has_zero_byte(ta) {
                    let tb = swar_ascii_lower(load_u64_be(b, n.wrapping_sub(8)));
                    if ta != tb {
                        return if ta < tb {
                            Ordering::Less
                        } else {
                            Ordering::Greater
                        };
                    }
                    return (a.len() as u64).cmp(&(b.len() as u64));
                }
            }
            return cmp_text_nocase_slow(a, b, 8);
        }
    }
    cmp_text_nocase_slow(a, b, 0)
}

/// Fast text comparison matching `compare_text` (including `NOCASE` NUL-stop + length tie-break).
#[inline]
pub fn cmp_text_fast(a: &[u8], b: &[u8], coll: u8) -> Ordering {
    if coll == 0 {
        return cmp_bytes_bin(a, b);
    }
    if coll == 1 {
        return cmp_text_nocase(a, b);
    }
    cmp_text_other(a, b, coll)
}

/// Compares `va` against the logical concatenation `a ++ b` without allocating.
pub fn cmp_text_parts(va: &[u8], a: &[u8], b: &[u8], coll: u8) -> Ordering {
    if coll == 0 {
        let m = if va.len() < a.len() {
            va.len() as u64
        } else {
            a.len() as u64
        };
        let o1 = cmp_bytes(&va[..m as usize], &a[..m as usize]);
        if !matches!(o1, Ordering::Equal) {
            return o1;
        }
        if va.len() < a.len() {
            return Ordering::Less;
        }
        return cmp_bytes(&va[a.len()..va.len()], b);
    }
    if coll == 1 {
        let total = a.len() as u64 + b.len() as u64;
        let m = if va.len() < a.len() {
            va.len() as u64
        } else {
            a.len() as u64
        };
        let mut i = 0u64;
        while i < m {
            let x = va[i as usize].to_ascii_lowercase();
            let y = a[i as usize].to_ascii_lowercase();
            if x != y {
                return x.cmp(&y);
            }
            if x == 0 {
                return (va.len() as u64).cmp(&total);
            }
            i += 1;
        }
        if va.len() < a.len() {
            return Ordering::Less;
        }
        let rem = va.len() as u64 - a.len() as u64;
        let m2 = if rem < b.len() as u64 {
            rem
        } else {
            b.len() as u64
        };
        let mut j = 0u64;
        while j < m2 {
            let x = va[(a.len() as u64 + j) as usize].to_ascii_lowercase();
            let y = b[j as usize].to_ascii_lowercase();
            if x != y {
                return x.cmp(&y);
            }
            if x == 0 {
                return (va.len() as u64).cmp(&total);
            }
            j += 1;
        }
        return (va.len() as u64).cmp(&total);
    }
    let vn = rtrim_len(va);
    let bn = rtrim_len(b);
    let an = if bn == 0 {
        rtrim_len(a)
    } else {
        a.len() as u64
    };
    let m = if vn < an { vn } else { an };
    let o1 = cmp_bytes(&va[..m as usize], &a[..m as usize]);
    if !matches!(o1, Ordering::Equal) {
        return o1;
    }
    if vn < an {
        return Ordering::Less;
    }
    cmp_bytes(&va[an as usize..vn as usize], &b[..bn as usize])
}

#[inline]
pub fn cmp_text_bound(va: &[u8], bv: BoundVal, coll: u8, lits: &[u8]) -> Option<Ordering> {
    match bv {
        BoundVal::Lit(Val::LitText { off, len }) => Some(cmp_text_fast(
            va,
            &lits[off as u64 as usize..(off as u64 + len as u64) as usize],
            coll,
        )),
        BoundVal::PlusByte { off, len, last } => {
            let one: [u8; 1] = [last];
            Some(cmp_text_parts(
                va,
                &lits[off as u64 as usize..(off as u64 + len as u64) as usize],
                &one,
                coll,
            ))
        }
        BoundVal::Concat {
            a_off,
            a_len,
            b_off,
            b_len,
        } => {
            let a = &lits[a_off as u64 as usize..(a_off as u64 + a_len as u64) as usize];
            let b = &lits[b_off as u64 as usize..(b_off as u64 + b_len as u64) as usize];
            Some(cmp_text_parts(va, a, b, coll))
        }
        _ => None,
    }
}

pub fn bound_text_slice(bv: BoundVal, lits: &[u8]) -> Option<&[u8]> {
    match bv {
        BoundVal::Lit(Val::LitText { off, len }) => {
            Some(&lits[off as u64 as usize..(off as u64 + len as u64) as usize])
        }
        _ => None,
    }
}

pub fn bound_is_text(bv: BoundVal) -> bool {
    match bv {
        BoundVal::Lit(v) => is_text(v),
        BoundVal::PlusByte { .. } => true,
        BoundVal::Concat { .. } => true,
        _ => false,
    }
}

pub fn bound_is_blob(bv: BoundVal) -> bool {
    match bv {
        BoundVal::Lit(v) => class_rank(v) == 3,
        BoundVal::BlobByte(_) => true,
        _ => false,
    }
}

pub fn bound_is_below_blob(bv: BoundVal) -> bool {
    match bv {
        BoundVal::Lit(v) => !matches!(v, Val::Null) && class_rank(v) < 3,
        BoundVal::PlusByte { .. } => true,
        BoundVal::Concat { .. } => true,
        BoundVal::BlobByte(_) => false,
        BoundVal::Param(_) => false,
    }
}

pub fn cmp_bounds_same(
    a: BoundVal,
    b: BoundVal,
    aff: Affinity,
    coll: Collation,
    lits: &[u8],
) -> Option<Ordering> {
    if !matches!(aff, Affinity::Real)
        && let BoundVal::Lit(Val::Int(x)) = a
        && let BoundVal::Lit(Val::Int(y)) = b
    {
        return Some(x.cmp(&y));
    }
    if !numeric_affinity(aff) {
        if bound_is_text(a) && bound_is_blob(b) {
            return Some(Ordering::Less);
        }
        if bound_is_blob(a) && bound_is_text(b) {
            return Some(Ordering::Greater);
        }
        if let Some(sa) = bound_text_slice(a, lits) {
            return cmp_text_bound(sa, b, coll_tag(coll), lits);
        }
        if let Some(sb) = bound_text_slice(b, lits)
            && let Some(o) = cmp_text_bound(sb, a, coll_tag(coll), lits)
        {
            return Some(flip_ord(o));
        }
    }
    None
}

pub fn tighter_lo(
    cand: KeyEdge,
    prev: KeyEdge,
    aff: Affinity,
    coll: Collation,
    lits: &[u8],
) -> bool {
    match cmp_bounds_same(cand.value, prev.value, aff, coll, lits) {
        Some(Ordering::Greater) => true,
        Some(Ordering::Equal) => !cand.inclusive && prev.inclusive,
        _ => false,
    }
}

pub fn tighter_hi(
    cand: KeyEdge,
    prev: KeyEdge,
    aff: Affinity,
    coll: Collation,
    lits: &[u8],
) -> bool {
    match cmp_bounds_same(cand.value, prev.value, aff, coll, lits) {
        Some(Ordering::Less) => true,
        Some(Ordering::Equal) => !cand.inclusive && prev.inclusive,
        _ => false,
    }
}

pub fn is_strippable_col(t: TableRef<'_>, key: IndexKey, aff: Affinity) -> bool {
    if matches!(key.coll, Collation::Unknown)
        || is_rowid_col(t, key.column)
        || key.column as u64 >= t.cols.len() as u64
    {
        return false;
    }
    let col = &t.cols[key.column as usize];
    !col.generated_virtual && col.slot >= 0 && col.affinity == aff
}

pub fn extract_bound_val(
    q: &Query,
    aff: Affinity,
    allow_params: bool,
    e: ExprId,
) -> Option<(BoundVal, bool)> {
    if folded_comparison_affinity(aff, q.facts[e.raw as usize].aff) != Some(aff) {
        return None;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(v) => {
            if matches!(v, Val::Null) {
                None
            } else {
                Some((BoundVal::Lit(v), true))
            }
        }
        ExprKind::Extension(site) => {
            if allow_params && (site as u64) < q.operands.len() as u64 {
                Some((BoundVal::Param(q.operands[site as usize].slot.raw), true))
            } else {
                None
            }
        }
        ExprKind::Bin(cb) => {
            if cb.op != OP_CONCAT || numeric_affinity(aff) {
                return None;
            }
            let ExprKind::Lit(Val::LitText { off: ao, len: al }) =
                q.exprs[cb.lhs.raw as usize].kind
            else {
                return None;
            };
            let ExprKind::Lit(Val::LitText { off: bo, len: bl }) =
                q.exprs[cb.rhs.raw as usize].kind
            else {
                return None;
            };
            Some((
                BoundVal::Concat {
                    a_off: ao,
                    a_len: al,
                    b_off: bo,
                    b_len: bl,
                },
                false,
            ))
        }
        _ => None,
    }
}

pub fn apply_cmp_edge(
    op: u8,
    edge: KeyEdge,
    aff: Affinity,
    coll: Collation,
    lits: &[u8],
    tag: Option<ExprId>,
    n: &mut ColNarrow,
) {
    if op == CMP_EQ {
        n.lo = Some(edge);
        n.hi = Some(edge);
        n.equal = true;
        n.like_byte = 0;
        n.eq_expr = tag;
        n.lo_expr = None;
        n.hi_expr = None;
        n.between_expr = None;
    } else if op == CMP_LT || op == CMP_LE {
        let replace = match n.hi {
            None => true,
            Some(prev) => tighter_hi(edge, prev, aff, coll, lits),
        };
        if replace {
            n.hi = Some(edge);
            n.hi_expr = tag;
        }
    } else if op == CMP_GT || op == CMP_GE {
        let replace = match n.lo {
            None => true,
            Some(prev) => tighter_lo(edge, prev, aff, coll, lits),
        };
        if replace {
            n.lo = Some(edge);
            n.lo_expr = tag;
        }
    }
}

pub fn narrow_col(
    q: &Query,
    t: TableRef<'_>,
    key: IndexKey,
    aff: Affinity,
    allow_params: bool,
    e: ExprId,
    n: &mut ColNarrow,
) {
    if n.equal
        && let Some(e0) = n.lo
        && matches!(e0.value, BoundVal::Lit(Val::Null))
    {
        return;
    }
    let lits = &q.lits;
    let expr = q.exprs[e.raw as usize].kind;
    if let ExprKind::And(x, y) = expr {
        narrow_col(q, t, key, aff, allow_params, x, n);
        narrow_col(q, t, key, aff, allow_params, y, n);
    } else if let ExprKind::CmpCol(x) = expr
        && x.col == key.column
        && x.coll == key.coll
    {
        if !rowid_op(x.op) {
            return;
        }
        if matches!(x.lit, Val::Null) {
            // `col <op> NULL` is always UNKNOWN; `compare` returns `.None` and
            // `access_col_order_slow` maps it to `.Less`, yielding an empty seek.
            let edge = KeyEdge {
                value: BoundVal::Lit(Val::Null),
                inclusive: true,
            };
            {
                let aff = n.aff;
                apply_cmp_edge(CMP_EQ, edge, aff, key.coll, lits, None, n)
            };
            return;
        }
        if n.equal {
            return;
        }
        if x.aff != n.aff {
            let can_switch = matches!(aff, Affinity::Text)
                && matches!(x.aff, Affinity::Blob | Affinity::Text)
                && ((n.lo.is_none() && n.hi.is_none()) || x.op == CMP_EQ);
            if !can_switch {
                return;
            }
            *n = ColNarrow {
                aff: x.aff,
                lo: None,
                hi: None,
                equal: false,
                like_byte: 0,
                eq_expr: None,
                lo_expr: None,
                hi_expr: None,
                between_expr: None,
            };
        }
        let edge = KeyEdge {
            value: BoundVal::Lit(x.lit),
            inclusive: x.op != CMP_LT && x.op != CMP_GT,
        };
        let tag = if x.aff == aff && is_strippable_col(t, key, aff) {
            Some(e)
        } else {
            None
        };
        {
            let aff = n.aff;
            apply_cmp_edge(x.op, edge, aff, key.coll, lits, tag, n)
        };
    } else if n.equal {
    } else if n.aff == aff
        && let ExprKind::Bin(bn) = expr
        && bn.op != CMP_NE
        && bn.op >= CMP_EQ
        && bn.op <= CMP_GE
    {
        let (col_e, other_e, op) = if matches!(q.exprs[bn.lhs.raw as usize].kind, ExprKind::Col(_))
        {
            (bn.lhs, bn.rhs, bn.op)
        } else {
            (bn.rhs, bn.lhs, flip_cmp(bn.op))
        };
        let ExprKind::Col(ci) = q.exprs[col_e.raw as usize].kind else {
            return;
        };
        if ci != key.column || comparison_coll(q, bn.lhs, bn.rhs) != key.coll {
            return;
        }
        let Some((bv, strippable)) = extract_bound_val(q, aff, allow_params, other_e) else {
            return;
        };
        let edge = KeyEdge {
            value: bv,
            inclusive: op != CMP_LT && op != CMP_GT,
        };
        let tag = if strippable && is_strippable_col(t, key, aff) {
            Some(e)
        } else {
            None
        };
        apply_cmp_edge(op, edge, aff, key.coll, lits, tag, n);
    } else if n.aff == aff
        && let ExprKind::Between(b) = expr
        && !b.negated
    {
        let ExprKind::Col(ci) = q.exprs[b.operand.raw as usize].kind else {
            return;
        };
        if ci != key.column {
            return;
        }
        let had_lo = n.lo.is_some();
        let had_hi = n.hi.is_some();
        let can_strip = is_strippable_col(t, key, aff) && !had_lo && !had_hi;
        let mut lo_strip = false;
        let mut hi_strip = false;
        if comparison_coll(q, b.operand, b.lo) == key.coll
            && let Some((bv, st)) = extract_bound_val(q, aff, allow_params, b.lo)
        {
            let edge = KeyEdge {
                value: bv,
                inclusive: true,
            };
            apply_cmp_edge(CMP_GE, edge, aff, key.coll, lits, None, n);
            if !had_lo && st {
                lo_strip = true;
            }
        }
        if comparison_coll(q, b.operand, b.hi) == key.coll
            && let Some((bv, st)) = extract_bound_val(q, aff, allow_params, b.hi)
        {
            let edge = KeyEdge {
                value: bv,
                inclusive: true,
            };
            apply_cmp_edge(CMP_LE, edge, aff, key.coll, lits, None, n);
            if !had_hi && st {
                hi_strip = true;
            }
        }
        if can_strip && lo_strip && hi_strip {
            n.lo_expr = Some(e);
            n.hi_expr = Some(e);
            n.between_expr = Some(e);
        }
    } else if n.aff == aff
        && let ExprKind::Like(la) = expr
        && !la.negated
        && la.escape.is_none()
        && matches!(aff, Affinity::Text)
        && matches!(key.coll, Collation::NoCase)
    {
        let ExprKind::Col(ci) = q.exprs[la.operand.raw as usize].kind else {
            return;
        };
        if ci != key.column || !matches!(q.facts[la.pattern.raw as usize].aff, Affinity::None) {
            return;
        }
        let ExprKind::Lit(Val::LitText { off, len }) = q.exprs[la.pattern.raw as usize].kind else {
            return;
        };
        if len as u64 > 50_000 {
            return;
        }
        let raw = &lits[off as u64 as usize..(off as u64 + len as u64) as usize];
        let mut plen = 0u64;
        while plen < raw.len() as u64
            && raw[plen as usize] != 0
            && raw[plen as usize] != b'%'
            && raw[plen as usize] != b'_'
        {
            plen += 1;
        }
        while plen > 0 && raw[(plen - 1) as usize] >= 0x7f {
            plen -= 1;
        }
        if plen == 0 || raw[0] >= 0x7f {
            return;
        }
        let next_b = nocase_next_byte(raw[(plen - 1) as usize]);
        let lo_edge = KeyEdge {
            value: BoundVal::Lit(Val::LitText {
                off,
                len: plen as u32,
            }),
            inclusive: true,
        };
        let hi_edge = KeyEdge {
            value: BoundVal::PlusByte {
                off,
                len: (plen - 1) as u32,
                last: next_b,
            },
            inclusive: false,
        };
        apply_cmp_edge(CMP_GE, lo_edge, aff, key.coll, lits, None, n);
        apply_cmp_edge(CMP_LT, hi_edge, aff, key.coll, lits, None, n);
        if n.like_byte == 0 {
            n.like_byte = raw[0];
        }
    }
}

pub fn record_col_strip(n: &ColNarrow, strip: &mut ExprStripSet) {
    if n.equal {
        if let Some(id) = n.eq_expr {
            strip.add(id);
        }
        return;
    }
    // Two-phase LIKE overwrites range bounds during the BLOB pass, so keep range/BETWEEN filters.
    if n.like_byte != 0 {
        return;
    }
    if let Some(be) = n.between_expr {
        if n.lo_expr == Some(be) && n.hi_expr == Some(be) {
            strip.add(be);
        } else {
            if let Some(id) = n.lo_expr
                && id != be
            {
                strip.add(id);
            }
            if let Some(id) = n.hi_expr
                && id != be
            {
                strip.add(id);
            }
        }
        return;
    }
    if let Some(id) = n.lo_expr {
        strip.add(id);
    }
    if let Some(id) = n.hi_expr {
        strip.add(id);
    }
}

pub fn narrow_keys(
    q: &Query,
    t: TableRef<'_>,
    keys: &[IndexKey],
    fe: ExprId,
    allow_params: bool,
    strip: &mut ExprStripSet,
) -> Option<IndexAccess> {
    narrow_keys_with(q, t, keys, fe, allow_params, None, strip).map(|nk| pack_access(nk.spec))
}

pub struct NarrowedKeys {
    pub spec: CompositeSpec,
    pub in_slot: Option<(usize, Vec<Val>)>,
}

pub fn narrow_keys_with(
    q: &Query,
    t: TableRef<'_>,
    keys: &[IndexKey],
    fe: ExprId,
    allow_params: bool,
    disj: Option<DisjunctiveLimit>,
    strip: &mut ExprStripSet,
) -> Option<NarrowedKeys> {
    let mut in_slot = None;
    if keys.is_empty() {
        return None;
    }
    let mut spec = CompositeSpec {
        eq_count: 0,
        has_range: false,
        like_byte: 0,
        eq_keys: [EMPTY_INDEX_KEY; 4],
        eq_affs: [Affinity::None; 4],
        eq_vals: [BoundVal::Lit(Val::Null); 4],
        range_key: EMPTY_INDEX_KEY,
        range_aff: Affinity::None,
        range_lo: None,
        range_hi: None,
    };
    let limit = (keys.len() as u64).min(MAX_INDEX_EQ + 1);
    let mut k = 0u64;
    while k < limit {
        let key = keys[k as usize];
        if matches!(key.coll, Collation::Unknown) {
            break;
        }
        if allow_params && is_rowid_col(t, key.column) {
            break;
        }
        let aff = column_affinity(t, key.column);
        let mut n = ColNarrow {
            aff,
            lo: None,
            hi: None,
            equal: false,
            like_byte: 0,
            eq_expr: None,
            lo_expr: None,
            hi_expr: None,
            between_expr: None,
        };
        narrow_col(q, t, key, aff, allow_params, fe, &mut n);
        if n.equal {
            if spec.eq_count as u64 >= MAX_INDEX_EQ {
                break;
            }
            let Some(edge) = n.lo else {
                break;
            };
            let slot = spec.eq_count as u64;
            spec.eq_keys[slot as usize] = key;
            spec.eq_affs[slot as usize] = n.aff;
            spec.eq_vals[slot as usize] = edge.value;
            spec.eq_count += 1;
            record_col_strip(&n, strip);
            if matches!(edge.value, BoundVal::Lit(Val::Null)) {
                break;
            }
            k += 1;
            continue;
        }
        if in_slot.is_none()
            && let Some(lim) = disj
            && (spec.eq_count as u64) < MAX_INDEX_EQ
            && let Some(vals) = extract_col_in_or(q, t, key, aff, fe, lim)
        {
            let slot = spec.eq_count as usize;
            spec.eq_keys[slot] = key;
            spec.eq_affs[slot] = aff;
            spec.eq_count += 1;
            if vals.is_empty() {
                return Some(NarrowedKeys {
                    spec,
                    in_slot: Some((slot, vals)),
                });
            }
            spec.eq_vals[slot] = BoundVal::Lit(vals[0]);
            in_slot = Some((slot, vals));
            k += 1;
            continue;
        }
        if n.lo.is_some() || n.hi.is_some() {
            spec.has_range = true;
            spec.range_key = key;
            spec.range_aff = n.aff;
            spec.range_lo = n.lo;
            spec.range_hi = n.hi;
            spec.like_byte = n.like_byte;
            record_col_strip(&n, strip);
        }
        break;
    }
    if spec.eq_count == 0 && !spec.has_range {
        return None;
    }
    Some(NarrowedKeys { spec, in_slot })
}
