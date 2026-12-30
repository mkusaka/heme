use crate::*;

// SQLite's value model: five storage classes, the five-rule type affinity, three-valued
// logic, and the storage-class comparison order (NULL < numbers < text < blob).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collation {
    Binary,
    NoCase,
    RTrim,
    Unknown,
}

pub fn collation(name: &str) -> Collation {
    if name_eq(name, "BINARY") {
        return Collation::Binary;
    }
    if name_eq(name, "NOCASE") {
        return Collation::NoCase;
    }
    if name_eq(name, "RTRIM") {
        return Collation::RTrim;
    }
    Collation::Unknown
}

/// The five type affinities a declared column type can resolve to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affinity {
    None,
    Blob,
    Text,
    Integer,
    Real,
    Numeric,
}

/// Case-insensitive ASCII substring test over a declared type.
pub fn contains_ci(text: &[u8], needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if text.len() < needle.len() {
        return false;
    }
    let mut start: u64 = 0;
    while (start + needle.len() as u64) <= text.len() as u64 {
        let mut hit = true;
        let mut i: u64 = 0;
        while i < needle.len() as u64 {
            if text[(start + i) as usize].to_ascii_uppercase()
                != needle.as_bytes()[i as usize].to_ascii_uppercase()
            {
                hit = false;
                break;
            }
            i += 1;
        }
        if hit {
            return true;
        }
        start += 1;
    }
    false
}

/// SQLite's five affinity rules, applied to the declared type text.
pub fn affinity_of(decl: &[u8]) -> Affinity {
    if contains_ci(decl, "INT") {
        return Affinity::Integer;
    }
    if contains_ci(decl, "CHAR") || contains_ci(decl, "CLOB") || contains_ci(decl, "TEXT") {
        return Affinity::Text;
    }
    if decl.is_empty() || contains_ci(decl, "BLOB") {
        return Affinity::Blob;
    }
    if contains_ci(decl, "REAL") || contains_ci(decl, "FLOA") || contains_ci(decl, "DOUB") {
        return Affinity::Real;
    }
    Affinity::Numeric
}

/// Three-valued logic: every predicate is one of these, never a bare `bool`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tri {
    False,
    True,
    Unknown,
}

/// A value that points into the current row payload, the query's literal pool, or the
/// aggregate text buffer. `off`/`len` are byte ranges into `Buf.row` (`Text`/`Blob`),
/// `Buf.lits` (`LitText`/`LitBlob`) or `Buf.agg` (`AggText`/`AggBlob`).
#[derive(Clone, Copy, Debug)]
pub enum Val {
    Null,
    Int(i64),
    Real(f64),
    Text { off: u32, len: u32 },
    LitText { off: u32, len: u32 },
    Blob { off: u32, len: u32 },
    LitBlob { off: u32, len: u32 },
    AggText { off: u32, len: u32 },
    JsonText { off: u32, len: u32 },
    AggBlob { off: u32, len: u32 },
}

/// The byte buffers a `Val` can point into: the row payload, the literal pool, and the
/// already-finished aggregate values (so `HAVING min(x) > ...` compares real text).
#[derive(Clone, Copy, Debug)]
pub struct Buf<'a> {
    pub row: &'a [u8],
    pub lits: &'a [u8],
    pub agg: &'a [u8],
}

#[derive(Clone, Copy, Debug)]
pub struct DmlAttempt {
    pub changes: i64,
    pub total_changes: i64,
    pub aborted_total: i64,
    pub last_insert_rowid: i64,
}

/// Connection-level SQL state visible to scalar expressions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SqlState {
    pub(crate) rng: u64,
    pub changes: i64,
    pub total_changes: i64,
    pub last_insert_rowid: i64,
    pub now_ns: i64,
    pub now_set: bool,
    pub zone_offset_s: i64,
    pub schema: bool,
}

/// Deterministic fallback wall-clock UTC time in nanoseconds (2026-12-15T16:00:00Z)
/// used until a connection sets its own clock with `Database.set_clock_wall_ns`.
pub fn clock_wall_ns() -> i64 {
    1797350400 * 1_000_000_000
}

pub fn live_clock_ns(p: &Pager) -> i64 {
    match p.clock_wall_ns {
        Some(v) => v,
        None => {
            if p.real_clock {
                p.real_now_ns.unwrap_or_else(|| clock_wall_ns())
            } else {
                clock_wall_ns()
            }
        }
    }
}

pub fn live_zone_offset_s(p: &Pager) -> i64 {
    match p.zone_offset_s {
        Some(v) => v,
        None => 0,
    }
}

pub fn stamp_sql_clock_if(p: &mut Pager, need_real: bool) {
    p.sql.now_ns = if need_real && p.real_clock {
        live_clock_ns(p)
    } else {
        p.clock_wall_ns.unwrap_or_else(|| clock_wall_ns())
    };
    p.sql.now_set = true;
    p.sql.zone_offset_s = live_zone_offset_s(p);
    if let Some(live) = p.live_sql {
        let mut st = live;
        st.now_ns = p.sql.now_ns;
        st.now_set = true;
        st.zone_offset_s = p.sql.zone_offset_s;
        p.live_sql = Some(st);
    }
}

pub fn stamp_sql_clock(p: &mut Pager) {
    stamp_sql_clock_if(p, true);
}

/// Snapshot of the clock fields on `SqlState`, leaving DML counters untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SqlClock {
    pub now_ns: i64,
    pub now_set: bool,
    pub zone_offset_s: i64,
}

#[inline]
pub fn save_sql_clock(p: &Pager) -> SqlClock {
    let st = live_sql(p);
    SqlClock {
        now_ns: st.now_ns,
        now_set: st.now_set,
        zone_offset_s: st.zone_offset_s,
    }
}

#[inline]
pub fn restore_sql_clock(p: &mut Pager, clk: SqlClock) {
    p.sql.now_ns = clk.now_ns;
    p.sql.now_set = clk.now_set;
    p.sql.zone_offset_s = clk.zone_offset_s;
    if let Some(live) = p.live_sql {
        let mut st = live;
        st.now_ns = clk.now_ns;
        st.now_set = clk.now_set;
        st.zone_offset_s = clk.zone_offset_s;
        p.live_sql = Some(st);
    }
}

pub fn state_now_ns(state: SqlState) -> i64 {
    if state.now_set {
        state.now_ns
    } else {
        clock_wall_ns()
    }
}

pub fn live_sql(p: &Pager) -> SqlState {
    match p.live_sql {
        Some(st) => st,
        None => p.sql,
    }
}

/// Monotonic clock reading in nanoseconds.
pub fn clock_mono_ns() -> u64 {
    now_ns()
}

/// The bytes behind a text/blob value (empty for scalars).
pub fn val_bytes(v: Val, buf: Buf<'_>) -> &[u8] {
    match v {
        Val::Text { off, len } => &buf.row[off as u64 as usize..(off as u64 + len as u64) as usize],
        Val::LitText { off, len } => {
            &buf.lits[off as u64 as usize..(off as u64 + len as u64) as usize]
        }
        Val::Blob { off, len } => &buf.row[off as u64 as usize..(off as u64 + len as u64) as usize],
        Val::LitBlob { off, len } => {
            &buf.lits[off as u64 as usize..(off as u64 + len as u64) as usize]
        }
        Val::AggText { off, len } => {
            &buf.agg[off as u64 as usize..(off as u64 + len as u64) as usize]
        }
        Val::JsonText { off, len } => {
            &buf.agg[off as u64 as usize..(off as u64 + len as u64) as usize]
        }
        Val::AggBlob { off, len } => {
            &buf.agg[off as u64 as usize..(off as u64 + len as u64) as usize]
        }
        Val::Null => &buf.row[..0],
        Val::Int(_) => &buf.row[..0],
        Val::Real(_) => &buf.row[..0],
    }
}

pub fn is_num(v: Val) -> bool {
    matches!(v, Val::Int(_) | Val::Real(_))
}

pub fn is_text(v: Val) -> bool {
    matches!(
        v,
        Val::Text { .. } | Val::LitText { .. } | Val::AggText { .. } | Val::JsonText { .. }
    )
}

/// Storage-class rank used when two values are of different classes.
pub fn class_rank(v: Val) -> u8 {
    match v {
        Val::Null => 0,
        Val::Int(_) => 1,
        Val::Real(_) => 1,
        Val::Text { .. } => 2,
        Val::LitText { .. } => 2,
        Val::AggText { .. } => 2,
        Val::JsonText { .. } => 2,
        Val::Blob { .. } => 3,
        Val::LitBlob { .. } => 3,
        Val::AggBlob { .. } => 3,
    }
}

pub fn real_of(v: Val) -> f64 {
    match v {
        Val::Int(i) => i as f64,
        Val::Real(f) => f,
        _ => 0.0,
    }
}

pub fn until_nul(s: &[u8]) -> &[u8] {
    let end = find_byte(s, 0, s.len() as u64, 0);
    &s[..end as usize]
}

/// Ordering of two byte strings under BINARY collation (memcmp, then length).
#[inline]
pub fn bytes_cmp(a: &[u8], b: &[u8]) -> Ordering {
    let n: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    if n >= 8 {
        return cmp_bytes(a, b);
    }
    let mut i: u64 = 0;
    while i < n {
        if a[i as usize] < b[i as usize] {
            return Ordering::Less;
        }
        if a[i as usize] > b[i as usize] {
            return Ordering::Greater;
        }
        i += 1;
    }
    (a.len() as u64).cmp(&(b.len() as u64))
}

pub fn flip_ord(o: Ordering) -> Ordering {
    match o {
        Ordering::Less => Ordering::Greater,
        Ordering::Greater => Ordering::Less,
        Ordering::Equal => Ordering::Equal,
    }
}

/// Exact comparison of a 64-bit integer against an IEEE-754 double without rounding `i`
/// to `f64` (matching SQLite's `sqlite3IntFloatCompare`).
pub fn cmp_int_real(i: i64, r: f64) -> Option<Ordering> {
    if r.is_nan() {
        return None;
    }
    if r < -9223372036854775808.0 {
        return Some(Ordering::Greater);
    }
    if r >= 9223372036854775808.0 {
        return Some(Ordering::Less);
    }
    let y = r as i64;
    if i < y {
        return Some(Ordering::Less);
    }
    if i > y {
        return Some(Ordering::Greater);
    }
    let fy = y as f64;
    if fy < r {
        return Some(Ordering::Less);
    }
    if fy > r {
        return Some(Ordering::Greater);
    }
    Some(Ordering::Equal)
}

/// Compares two values; `None` when either is NULL (SQLite's incomparable case).
#[inline]
pub fn cmp_vals(a: Val, b: Val, buf: Buf<'_>) -> Option<Ordering> {
    if matches!(a, Val::Null) || matches!(b, Val::Null) {
        return None;
    }
    if is_num(a) && is_num(b) {
        if let Val::Int(x) = a {
            if let Val::Int(y) = b {
                return Some(x.cmp(&y));
            }
            if let Val::Real(ry) = b {
                return cmp_int_real(x, ry);
            }
        }
        if let Val::Real(rx) = a {
            if let Val::Int(y) = b {
                return match cmp_int_real(y, rx) {
                    Some(o) => Some(flip_ord(o)),
                    None => None,
                };
            }
            if let Val::Real(ry) = b {
                if rx.is_nan() || ry.is_nan() {
                    return None;
                }
                if rx < ry {
                    return Some(Ordering::Less);
                }
                if rx > ry {
                    return Some(Ordering::Greater);
                }
                return Some(Ordering::Equal);
            }
        }
    }
    let ra = class_rank(a);
    let rb = class_rank(b);
    if ra != rb {
        if ra < rb {
            return Some(Ordering::Less);
        }
        return Some(Ordering::Greater);
    }
    Some(bytes_cmp(val_bytes(a, buf), val_bytes(b, buf)))
}

/// Sort order: NULL sorts first, then the storage-class order of `cmp_vals`.
pub fn sort_cmp(a: Val, b: Val, buf: Buf<'_>) -> Ordering {
    if matches!(a, Val::Null) && matches!(b, Val::Null) {
        return Ordering::Equal;
    }
    if matches!(a, Val::Null) {
        return Ordering::Less;
    }
    if matches!(b, Val::Null) {
        return Ordering::Greater;
    }
    cmp_vals(a, b, buf).unwrap_or(Ordering::Equal)
}

pub fn parse_i64_opt(t: &str) -> Option<i64> {
    parse_i64(t).ok()
}

pub fn parse_f64_opt(t: &str) -> Option<f64> {
    parse_f64(t).ok()
}

/// Numeric prefix bounds and the first non-space byte after it.
pub fn numeric_bounds(b: &[u8]) -> (u64, u64, u64) {
    let mut start: u64 = 0;
    while start < b.len() as u64 && (is_space(b[start as usize]) || b[start as usize] == 11) {
        start += 1;
    }
    let mut at = start;
    if at < b.len() as u64 && (b[at as usize] == b'-' || b[at as usize] == b'+') {
        at += 1;
    }
    let end = decimal_end(b, at, Digits::Text);
    if end == at {
        return (start, start, start);
    }
    let mut tail = end;
    while tail < b.len() as u64 && (is_space(b[tail as usize]) || b[tail as usize] == 11) {
        tail += 1;
    }
    (start, end, tail)
}

pub fn parse_i64_bytes_opt(b: &[u8]) -> Option<i64> {
    parse_i64_bytes(b).ok()
}

pub fn parse_f64_bytes_opt(b: &[u8]) -> Option<f64> {
    parse_f64_bytes(b).ok()
}

/// SQLite arithmetic interprets a numeric prefix; comparison affinity, unlike
/// arithmetic, needs a complete decimal (up to the first NUL).
pub fn parse_numeric(b: &[u8], whole: bool) -> Option<Val> {
    let (start, end, tail) = numeric_bounds(b);
    let at_nul = tail < b.len() as u64 && b[tail as usize] == 0;
    if end == start || (whole && tail < b.len() as u64 && !at_nul) {
        return None;
    }
    let sign: u64 = if b[start as usize] == b'+' {
        start + 1
    } else {
        start
    };
    let slice = &b[sign as usize..end as usize];
    // A NUL stops the decimal scan but not the exact integer scan. Only
    // affinity can recover an integer here, in SQLite's signed 52-bit
    // round-trip range. Arithmetic still uses the REAL prefix.
    if (!at_nul || whole)
        && let Some(i) = parse_i64_bytes_opt(slice)
        && (!at_nul || (i >= -2_251_799_813_685_248 && i < 2_251_799_813_685_248))
    {
        return Some(Val::Int(i));
    }
    if let Some(f) = parse_f64_bytes_opt(slice) {
        return Some(Val::Real(f));
    }
    None
}

pub fn text_to_num(b: &[u8]) -> Val {
    parse_numeric(b, false).unwrap_or_else(|| Val::Int(0))
}

pub fn numeric_text_like(b: &[u8]) -> bool {
    parse_numeric(b, true).is_some()
}

pub fn rtrim_len(b: &[u8]) -> u64 {
    let mut n = b.len() as u64;
    while n > 0 && b[(n - 1) as usize] == b' ' {
        n -= 1;
    }
    n
}

pub fn nocase_skip_simd(a: &[u8], b: &[u8], n: u64) -> u64 {
    assert!(n <= a.len() as u64 && n <= b.len() as u64);
    let mut start: u64 = 0;
    let zero = U8x32::splat(0);
    let cap_a = U8x32::splat(65);
    let span = U8x32::splat(25);
    let bit5 = U8x32::splat(32);
    while n.wrapping_sub(start) >= 32 {
        let va = U8x32::load(a, start);
        let vb = U8x32::load(b, start);
        if va.eq_lanes(zero).bitmask() != 0 {
            break;
        }
        if va.ne_lanes(vb).bitmask() != 0 {
            let fa = U8x32::select((va - cap_a).le_lanes(span), va | bit5, va);
            let fb = U8x32::select((vb - cap_a).le_lanes(span), vb | bit5, vb);
            if fa.ne_lanes(fb).bitmask() != 0 {
                break;
            }
        }
        start = start.wrapping_add(32);
    }
    assert!(start <= n);
    start
}

/// Collations affect TEXT only. NOCASE folds ASCII, stops at NUL and breaks
/// ties by the full byte length. RTRIM removes trailing U+0020, not whitespace.
pub fn compare_text(a: &[u8], b: &[u8], coll: Collation) -> Ordering {
    if matches!(coll, Collation::RTrim) {
        return bytes_cmp(&a[..rtrim_len(a) as usize], &b[..rtrim_len(b) as usize]);
    }
    if matches!(coll, Collation::NoCase) {
        let n: u64 = if a.len() < b.len() {
            a.len() as u64
        } else {
            b.len() as u64
        };
        if n == 0 {
            return (a.len() as u64).cmp(&(b.len() as u64));
        }
        let x0 = a[0].to_ascii_lowercase();
        let y0 = b[0].to_ascii_lowercase();
        if x0 != y0 {
            return x0.cmp(&y0);
        }
        if x0 == 0 {
            return (a.len() as u64).cmp(&(b.len() as u64));
        }
        let start: u64 = if n >= 32 {
            nocase_skip_simd(a, b, n)
        } else {
            1
        };
        for i in start..n {
            let x = a[i as usize].to_ascii_lowercase();
            let y = b[i as usize].to_ascii_lowercase();
            if x != y {
                return x.cmp(&y);
            }
            if x == 0 {
                break;
            }
        }
        return (a.len() as u64).cmp(&(b.len() as u64));
    }
    bytes_cmp(a, b)
}

pub fn numeric_affinity(a: Affinity) -> bool {
    matches!(a, Affinity::Integer | Affinity::Real | Affinity::Numeric)
}

pub fn compare(
    a: Val,
    aa: Affinity,
    b: Val,
    ab: Affinity,
    coll: Collation,
    buf: Buf<'_>,
) -> Option<Ordering> {
    if matches!(a, Val::Null) || matches!(b, Val::Null) {
        return None;
    }
    if numeric_affinity(aa) || numeric_affinity(ab) {
        let a2 = if is_text(a) {
            parse_numeric(val_bytes(a, buf), true).unwrap_or(a)
        } else {
            a
        };
        let b2 = if is_text(b) {
            parse_numeric(val_bytes(b, buf), true).unwrap_or(b)
        } else {
            b
        };
        if is_text(a2) && is_text(b2) {
            return Some(compare_text(val_bytes(a2, buf), val_bytes(b2, buf), coll));
        }
        return cmp_vals(a2, b2, buf);
    }
    if is_text(a) && is_text(b) {
        return Some(compare_text(val_bytes(a, buf), val_bytes(b, buf), coll));
    }
    // An expression has no affinity. A declared BLOB column does: unlike a
    // literal it must not be converted to TEXT by the other operand. When one
    // side has TEXT affinity and the other has none, SQLite applies TEXT
    // affinity to both sides (including an integer carried by a TEXT-typed
    // compound scalar subquery).
    if (matches!(aa, Affinity::Text) && matches!(ab, Affinity::None))
        || (matches!(ab, Affinity::Text) && matches!(aa, Affinity::None))
    {
        if is_num(b) && is_text(a) {
            let mut tmp = Bytes::with_capacity(32);
            push_val(b, buf, &mut tmp);
            return Some(compare_text(val_bytes(a, buf), &tmp, coll));
        }
        if is_num(a) && is_text(b) {
            let mut tmp = Bytes::with_capacity(32);
            push_val(a, buf, &mut tmp);
            return Some(compare_text(&tmp, val_bytes(b, buf), coll));
        }
    }
    cmp_vals(a, b, buf)
}

/// Interprets a value as a predicate.
pub fn truth(v: Val, buf: Buf<'_>) -> Tri {
    match v {
        Val::Null => Tri::Unknown,
        Val::Int(i) => {
            if i != 0 {
                Tri::True
            } else {
                Tri::False
            }
        }
        Val::Real(f) => {
            if f != 0.0 {
                Tri::True
            } else {
                Tri::False
            }
        }
        Val::Text { .. } => text_truth(val_bytes(v, buf)),
        Val::LitText { .. } => text_truth(val_bytes(v, buf)),
        Val::AggText { .. } => text_truth(val_bytes(v, buf)),
        Val::JsonText { .. } => text_truth(val_bytes(v, buf)),
        Val::Blob { .. } => text_truth(val_bytes(v, buf)),
        Val::LitBlob { .. } => text_truth(val_bytes(v, buf)),
        Val::AggBlob { .. } => text_truth(val_bytes(v, buf)),
    }
}

pub fn text_truth(b: &[u8]) -> Tri {
    let n = text_to_num(b);
    if let Val::Int(i) = n {
        return if i != 0 { Tri::True } else { Tri::False };
    }
    if let Val::Real(f) = n {
        return if f != 0.0 { Tri::True } else { Tri::False };
    }
    Tri::False
}

// --- serial decoding -------------------------------------------------------
#[inline]
pub fn decode_int(b: &[u8], off: u64, n: u64) -> i64 {
    // one 8-byte load and a byte swap beats a per-byte shift loop; fall back at the tail
    if off + 8 <= b.len() as u64 {
        let be = load_u64_le(b, off).swap_bytes();
        if n == 8 {
            return be as i64;
        }
        let shifted: u64 = be >> ((8 - n) * 8);
        let sign_bit: u64 = 1;
        if (shifted & (sign_bit << ((n * 8) - 1))) != 0 {
            let one: i64 = 1;
            return shifted as i64 - (one << (n * 8) as i64);
        }
        return shifted as i64;
    }
    let mut v: i64 = 0;
    let mut i: u64 = 0;
    while i < n {
        v = (v << 8) | b[(off + i) as usize] as i64;
        i += 1;
    }
    if n < 8 && (b[off as usize] & 0x80) != 0 {
        let one: i64 = 1;
        return v - (one << (n * 8) as i64);
    }
    v
}

#[inline]
pub fn val_from_serial(payload: &[u8], t: u64, off: u64) -> Result<Val, Error> {
    val_from_serial_inner(payload, t, off)
}

#[inline]
pub fn val_from_serial_inner(payload: &[u8], t: u64, off: u64) -> Result<Val, Error> {
    let width: u64 = serial_len(t)?;
    // compare by subtraction so `off + width` can never wrap
    if off > payload.len() as u64 || width > payload.len() as u64 - off {
        return Err(Error::Corrupt);
    }
    if t == 0 {
        return Ok(Val::Null);
    }
    if t == 7 {
        let f = f64::from_bits(decode_int(payload, off, 8) as u64);
        return Ok(if f.is_nan() { Val::Null } else { Val::Real(f) });
    }
    if t <= 6 {
        return Ok(Val::Int(decode_int(payload, off, width)));
    }
    if t == 8 {
        return Ok(Val::Int(0));
    }
    if t == 9 {
        return Ok(Val::Int(1));
    }
    // a value span is held as u32 offsets: refuse a column wider than that, never truncate
    if off > 4294967295 || width > 4294967295 {
        return Err(Error::Unsupported);
    }
    if t % 2 == 0 {
        return Ok(Val::Blob {
            off: off as u32,
            len: width as u32,
        });
    }
    Ok(Val::Text {
        off: off as u32,
        len: width as u32,
    })
}

// --- arithmetic ------------------------------------------------------------
pub const OP_ADD: u8 = 1;

pub const OP_SUB: u8 = 2;

pub const OP_MUL: u8 = 3;

pub const OP_DIV: u8 = 4;

pub const OP_MOD: u8 = 5;

/// Saturating truncation of `f` to `i64`, matching SQLite's `sqlite3VdbeIntValue`.
pub fn real_to_i64_trunc(f: f64) -> i64 {
    if f.is_nan() {
        return 0;
    }
    if f <= -9223372036854775808.0 {
        return -9223372036854775807 - 1;
    }
    if f >= 9223372036854775808.0 {
        return 9223372036854775807;
    }
    f as i64
}

/// Numeric form of a value: text coerces like SQLite's arithmetic does, NULL stays NULL.
pub fn numeric(v: Val, buf: Buf<'_>) -> Val {
    if !is_num(v) && !matches!(v, Val::Null) {
        return text_to_num(val_bytes(v, buf));
    }
    v
}

/// Remainder uses the storage value's integer conversion. Text consumes
/// the signed integer prefix, so '5e-1' % 2.0 is 1.0 and not 0.0.
pub fn integer_value(v: Val, buf: Buf<'_>) -> i64 {
    if let Val::Int(i) = v {
        return i;
    }
    if let Val::Real(f) = v {
        return real_to_i64_trunc(f);
    }
    cast_integer(val_bytes(v, buf))
}

pub fn number_result(f: f64) -> Val {
    if f.is_nan() {
        return Val::Null;
    }
    Val::Real(f)
}

#[inline]
pub fn add_i(a: i64, b: i64) -> Option<i64> {
    a.checked_add(b).ok_or(Overflow {}).ok()
}

#[inline]
pub fn sub_i(a: i64, b: i64) -> Option<i64> {
    a.checked_sub(b).ok_or(Overflow {}).ok()
}

#[inline]
pub fn mul_i(a: i64, b: i64) -> Option<i64> {
    a.checked_mul(b).ok_or(Overflow {}).ok()
}

pub fn div_i(a: i64, b: i64) -> Option<i64> {
    a.checked_div(b).ok_or(Overflow {}).ok()
}

pub fn rem_i(a: i64, b: i64) -> Option<i64> {
    a.checked_rem(b).ok_or(Overflow {}).ok()
}

pub fn neg_i(a: i64) -> Option<i64> {
    a.checked_neg().ok_or(Overflow {}).ok()
}

/// Checked `+`, `-`, `*` on two integers, promoting overflow to REAL.
#[inline]
pub fn arith_int_fast(op: u8, ia: i64, ib: i64) -> Val {
    if op == OP_ADD {
        match add_i(ia, ib) {
            Some(r) => Val::Int(r),
            None => Val::Real(ia as f64 + ib as f64),
        }
    } else if op == OP_SUB {
        match sub_i(ia, ib) {
            Some(r) => Val::Int(r),
            None => Val::Real(ia as f64 - ib as f64),
        }
    } else {
        match mul_i(ia, ib) {
            Some(r) => Val::Int(r),
            None => Val::Real(ia as f64 * ib as f64),
        }
    }
}

/// `+`, `-`, `*`, `/` and `%` with SQLite's integer-then-real rule:
/// integer overflow and `MIN / -1` promote to REAL, and division by zero is NULL.
pub fn arith(op: u8, a: Val, b: Val, buf: Buf<'_>) -> Val {
    let x = numeric(a, buf);
    let y = numeric(b, buf);
    if matches!(x, Val::Null) || matches!(y, Val::Null) {
        return Val::Null;
    }
    if let Val::Int(ia) = x
        && let Val::Int(ib) = y
    {
        if op >= OP_ADD && op <= OP_MUL {
            return arith_int_fast(op, ia, ib);
        }
        if ib == 0 {
            return Val::Null;
        }
        if op == OP_DIV {
            match div_i(ia, ib) {
                Some(r) => return Val::Int(r),
                None => return Val::Real(ia as f64 / ib as f64),
            }
        }
        match rem_i(ia, ib) {
            Some(r) => return Val::Int(r),
            None => return Val::Int(0),
        }
    }
    let fa = real_of(x);
    let fb = real_of(y);
    if op == OP_DIV {
        if fb == 0.0 {
            return Val::Null;
        }
        return number_result(fa / fb);
    }
    if op == OP_MOD {
        let ka = integer_value(a, buf);
        let kb = integer_value(b, buf);
        if kb == 0 {
            return Val::Null;
        }
        return Val::Real(rem_i(ka, kb).unwrap_or(0) as f64);
    }
    if op == OP_ADD {
        return number_result(fa + fb);
    }
    if op == OP_SUB {
        return number_result(fa - fb);
    }
    number_result(fa * fb)
}

/// Unary minus with the same overflow promotion. Uses `0.0 - f` on REAL so
/// negating a runtime zero yields `+0.0` (only literal `-0.0` keeps its sign,
/// folded in `parse_primary` and `negate_default`).
pub fn arith_neg(a: Val, buf: Buf<'_>) -> Val {
    let x = numeric(a, buf);
    if let Val::Int(i) = x {
        match neg_i(i) {
            Some(r) => return Val::Int(r),
            None => return Val::Real(-(i as f64)),
        }
    }
    if let Val::Real(f) = x {
        return Val::Real(0.0 - f);
    }
    Val::Null
}

// --- rendering -------------------------------------------------------------
/// Renders a value as the text `sqlite3` prints in list mode (NULL is empty).
pub fn push_val(v: Val, buf: Buf<'_>, out: &mut Bytes) {
    match v {
        Val::Null => {}
        Val::Int(i) => push_i64_text(out, i),
        Val::Real(f) => fmt_real(f, out),
        Val::Text { .. } => out.push_bytes(val_bytes(v, buf)),
        Val::LitText { .. } => out.push_bytes(val_bytes(v, buf)),
        Val::AggText { .. } => out.push_bytes(val_bytes(v, buf)),
        Val::JsonText { .. } => out.push_bytes(val_bytes(v, buf)),
        Val::Blob { .. } => out.push_bytes(val_bytes(v, buf)),
        Val::LitBlob { .. } => out.push_bytes(val_bytes(v, buf)),
        Val::AggBlob { .. } => out.push_bytes(val_bytes(v, buf)),
    }
}

// --- owned values ----------------------------------------------------------
/// Keep original bytes even for TEXT (which may be ill-formed UTF-8). Only
/// catalog identifiers and SQL source must decode to a Blood string.
#[derive(Clone, Debug)]
pub enum OwnedVal {
    Null,
    Int(i64),
    Real(f64),
    Text(Vec<u8>),
    Blob(Vec<u8>),
}

impl OwnedVal {
    /// Construct a `TEXT` value copying the UTF-8 bytes of `s`.
    #[inline]
    pub fn text(s: &str) -> OwnedVal {
        OwnedVal::Text(own_bytes(s.as_bytes()))
    }
}

impl OwnedVal {
    /// Construct a `BLOB` value copying `data`.
    #[inline]
    pub fn blob(data: &[u8]) -> OwnedVal {
        OwnedVal::Blob(own_bytes(data))
    }
}

impl OwnedVal {
    /// Construct an `INTEGER` value representing a SQLite boolean (`1` or `0`).
    #[inline]
    pub fn bool(v: bool) -> OwnedVal {
        OwnedVal::Int(if v { 1 } else { 0 })
    }
}

impl OwnedVal {
    #[inline]
    pub fn is_null(&self) -> bool {
        matches!(self, OwnedVal::Null)
    }
}

impl OwnedVal {
    #[inline]
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            OwnedVal::Int(i) => Some(*i),
            _ => None,
        }
    }
}

impl OwnedVal {
    /// Returns the stored `REAL` value without coercing `INTEGER` or `TEXT`.
    #[inline]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            OwnedVal::Real(f) => Some(*f),
            _ => None,
        }
    }
}

impl OwnedVal {
    /// Decodes a `TEXT` value as UTF-8, returning `.None` for other variants or
    /// `TEXT` containing ill-formed UTF-8 bytes.
    pub fn as_str(&self) -> Option<Str> {
        match self {
            OwnedVal::Text(b) => bytes_to_str(b).ok(),
            _ => None,
        }
    }
}

impl OwnedVal {
    /// Returns a borrowed slice of a `BLOB` value's bytes, or `.None` for other variants.
    #[inline]
    pub fn as_blob(&self) -> Option<&[u8]> {
        match self {
            OwnedVal::Blob(b) => Some(b),
            _ => None,
        }
    }
}

impl OwnedVal {
    /// Interprets an `INTEGER` value as a SQLite boolean (`0` is `false`, nonzero is
    /// `true`). Returns `.None` for non-integer variants.
    #[inline]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            OwnedVal::Int(i) => Some(*i != 0),
            _ => None,
        }
    }
}

pub fn own_bytes(bytes: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(bytes);
    out
}

#[inline]
pub fn owned_of(v: Val, buf: Buf<'_>) -> OwnedVal {
    match v {
        Val::Null => OwnedVal::Null,
        Val::Int(i) => OwnedVal::Int(i),
        Val::Real(f) => OwnedVal::Real(f),
        Val::Text { .. } | Val::LitText { .. } | Val::AggText { .. } | Val::JsonText { .. } => {
            OwnedVal::Text(own_bytes(val_bytes(v, buf)))
        }
        Val::Blob { .. } | Val::LitBlob { .. } | Val::AggBlob { .. } => {
            OwnedVal::Blob(own_bytes(val_bytes(v, buf)))
        }
    }
}

/// Address offsets are relative to this row's, this statement's, or this
/// evaluation's byte buffer. The value is never used without those buffers.
#[derive(Clone, Copy, Debug)]
pub enum BytesIn {
    Row,
    Literals,
    Computed,
}

pub fn byte_value(text: bool, at: u32, n: u32, arena: BytesIn) -> Val {
    match arena {
        BytesIn::Row => {
            if text {
                Val::Text { off: at, len: n }
            } else {
                Val::Blob { off: at, len: n }
            }
        }
        BytesIn::Literals => {
            if text {
                Val::LitText { off: at, len: n }
            } else {
                Val::LitBlob { off: at, len: n }
            }
        }
        BytesIn::Computed => {
            if text {
                Val::AggText { off: at, len: n }
            } else {
                Val::AggBlob { off: at, len: n }
            }
        }
    }
}

pub fn owned_ref(v: &OwnedVal, off: u64, arena: BytesIn) -> Val {
    match v {
        OwnedVal::Null => Val::Null,
        OwnedVal::Int(n) => Val::Int(*n),
        OwnedVal::Real(f) => number_result(*f),
        OwnedVal::Text(b) => byte_value(true, off as u32, b.len() as u64 as u32, arena),
        OwnedVal::Blob(b) => byte_value(false, off as u32, b.len() as u64 as u32, arena),
    }
}

pub fn lend_owned(v: &OwnedVal, arena: BytesIn, data: &mut Bytes) -> Result<Val, Error> {
    let at = data.len() as u64;
    let bytes = match v {
        OwnedVal::Text(s) => s,
        OwnedVal::Blob(s) => s,
        _ => &b""[..],
    };
    if at + bytes.len() as u64 > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    data.push_bytes(bytes);
    Ok(owned_ref(v, at, arena))
}

pub fn compare_val_owned(x: Val, xbuf: Buf<'_>, y: &OwnedVal, coll: Collation) -> Ordering {
    if matches!(x, Val::Null) && matches!(y, OwnedVal::Null) {
        return Ordering::Equal;
    }
    if matches!(x, Val::Null) {
        return Ordering::Less;
    }
    if matches!(y, OwnedVal::Null) {
        return Ordering::Greater;
    }
    let right = owned_ref(y, 0, BytesIn::Literals);
    if is_text(x) && is_text(right) {
        let yv = match y {
            OwnedVal::Text(s) => s,
            _ => &b""[..],
        };
        return compare_text(val_bytes(x, xbuf), yv, coll);
    }
    if class_rank(x) == 3 && class_rank(right) == 3 {
        let yv = match y {
            OwnedVal::Blob(s) => s,
            _ => &b""[..],
        };
        return bytes_cmp(val_bytes(x, xbuf), yv);
    }
    sort_cmp(x, right, xbuf)
}

pub fn compare_owned(a: &OwnedVal, b: &OwnedVal, coll: Collation) -> Ordering {
    let left = owned_ref(a, 0, BytesIn::Row);
    let right = owned_ref(b, 0, BytesIn::Literals);
    let av = match a {
        OwnedVal::Text(s) => s,
        OwnedVal::Blob(s) => s,
        _ => &b""[..],
    };
    let bv = match b {
        OwnedVal::Text(s) => s,
        OwnedVal::Blob(s) => s,
        _ => &b""[..],
    };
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

/// Exact number of bytes `append_key(v, buf, coll, ...)` appends (saturating at `u64.MAX`).
#[inline]
pub fn key_encoded_len(v: Val, buf: Buf<'_>, coll: Collation) -> u64 {
    if matches!(v, Val::Null) {
        return 1;
    }
    if !is_text(v) || matches!(coll, Collation::Binary) {
        let bl = val_bytes(v, buf).len() as u64;
        return if bl > u64::MAX - 9 { u64::MAX } else { 9 + bl };
    }
    let b = val_bytes(v, buf);
    let n: u64 = if matches!(coll, Collation::RTrim) {
        rtrim_len(b)
    } else {
        b.len() as u64
    };
    if n > u64::MAX - 9 { u64::MAX } else { 9 + n }
}

/// Encode the equality class used by GROUP BY, DISTINCT and DISTINCT aggregates.
pub fn append_key(v: Val, buf: Buf<'_>, coll: Collation, out: &mut Bytes) {
    if !is_text(v) || matches!(coll, Collation::Binary) {
        push_key(v, buf, out);
        return;
    }
    let b = val_bytes(v, buf);
    let n: u64 = if matches!(coll, Collation::RTrim) {
        rtrim_len(b)
    } else {
        b.len() as u64
    };
    push_key_bytes(3, &b[..n as usize], out);
    if matches!(coll, Collation::NoCase) {
        fold_key_case(n, out);
    }
}

/// `append_key` guarded by `cap`, failing `Error.ResourceLimit` before
/// allocating or copying if the encoded bytes would exceed `cap`.
#[inline]
pub fn append_key_capped(
    v: Val,
    buf: Buf<'_>,
    coll: Collation,
    cap: u64,
    out: &mut Bytes,
) -> Result<(), Error> {
    let need = key_encoded_len(v, buf, coll);
    if need > cap || out.len() as u64 > cap - need {
        return Err(Error::ResourceLimit);
    }
    append_key(v, buf, coll, out);
    Ok(())
}

/// `append_key` for TEXT or BLOB bytes already held at `out[lo..lo + n]`.
pub fn append_key_within(text: bool, lo: u64, n: u64, coll: Collation, out: &mut Bytes) {
    let len: u64 = if text && matches!(coll, Collation::RTrim) {
        rtrim_len(&out[lo as usize..(lo + n) as usize])
    } else {
        n
    };
    out.push_byte(if text { 3 } else { 4 });
    out.push_bytes(&len.to_le_bytes());
    let dst = out.len() as u64;
    out.resize((dst + len) as usize, 0);
    if len > 0 {
        copy_within(out, dst, lo, len);
    }
    if text && matches!(coll, Collation::NoCase) {
        fold_key_case(len, out);
    }
}

/// NOCASE folds ASCII up to the first NUL and zeroes the rest of the last `n` key bytes.
pub fn fold_key_case(n: u64, out: &mut Bytes) {
    let mut nul = false;
    for i in (out.len() as u64 - n)..out.len() as u64 {
        let c = out[i as usize];
        if c == 0 {
            nul = true;
        }
        out[i as usize] = if nul { 0 } else { c.to_ascii_lowercase() };
    }
}

/// Appends a value's canonical key bytes: one type tag plus a length-prefixed body,
/// with INTEGRAL REALs canonicalized to INTEGER so `1` and `1.0` group together.
pub fn push_key(v: Val, buf: Buf<'_>, out: &mut Bytes) {
    match v {
        Val::Null => out.push_byte(0),
        Val::Int(i) => push_key_int(i, out),
        Val::Real(f) => {
            if f >= -9223372036854775808.0 && f < 9223372036854775808.0 {
                let t = f.trunc() as i64;
                if t as f64 == f {
                    push_key_int(t, out);
                } else {
                    out.push_byte(2);
                    out.push_bytes(&f.to_bits().to_le_bytes());
                }
            } else {
                out.push_byte(2);
                out.push_bytes(&f.to_bits().to_le_bytes());
            }
        }
        Val::Text { .. } => push_key_bytes(3, val_bytes(v, buf), out),
        Val::LitText { .. } => push_key_bytes(3, val_bytes(v, buf), out),
        Val::AggText { .. } => push_key_bytes(3, val_bytes(v, buf), out),
        Val::JsonText { .. } => push_key_bytes(3, val_bytes(v, buf), out),
        Val::Blob { .. } => push_key_bytes(4, val_bytes(v, buf), out),
        Val::LitBlob { .. } => push_key_bytes(4, val_bytes(v, buf), out),
        Val::AggBlob { .. } => push_key_bytes(4, val_bytes(v, buf), out),
    }
}

pub fn push_key_int(i: i64, out: &mut Bytes) {
    out.push_byte(1);
    out.push_bytes(&(i as u64 ^ 0x8000_0000_0000_0000).to_le_bytes());
}

pub fn push_key_bytes(tag: u8, b: &[u8], out: &mut Bytes) {
    out.push_byte(tag);
    out.push_bytes(&(b.len() as u64).to_le_bytes());
    out.push_bytes(b);
}
