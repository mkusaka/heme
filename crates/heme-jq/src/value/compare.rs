//! `apps/bjq/value/compare.blood`.
use crate::*;

pub(crate) fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(..) => true,
        Value::Str(..) => true,
        Value::List(..) => true,
        Value::Object { .. } => true,
    }
}

pub(crate) fn type_name(v: &Value) -> Str {
    match v {
        Value::Null => Str::lit("null"),
        Value::Bool(..) => Str::lit("boolean"),
        Value::Number(..) => Str::lit("number"),
        Value::Str(..) => Str::lit("string"),
        Value::List(..) => Str::lit("array"),
        Value::Object { .. } => Str::lit("object"),
    }
}

#[inline]
pub(crate) fn is_nan_text(text: &str) -> bool {
    text == "+nan" || text == "NaN"
}

/// The double a number's kept text names. A computed number's text carries a leading plus
/// (`double_text`'s sentinel, which no JSON literal can start with), so the plus comes off
/// before the digits are read: `-(-3)` and `-3 | length` must see -3, not fail to 0.
pub(crate) fn text_f64(text: &str) -> f64 {
    if is_nan_text(text) {
        return f64::NAN;
    }
    if text == "+inf" {
        return 1.0 / 0.0;
    }
    if text == "+-inf" {
        return -1.0 / 0.0;
    }
    let start: u64 = if !text.is_empty() && text.as_bytes()[0] == b'+' {
        1
    } else {
        0
    };
    if let Some(v) = parse_f64_slice(text.as_bytes(), start, text.len() as u64) {
        return v;
    }
    rt::num::parse_f64(if start == 0 {
        text
    } else {
        &text[1..text.len()]
    })
    .unwrap_or(0.0)
}

/// The double a number value holds; a non-number answers 0, which no caller relies on.
pub(crate) fn as_f64(v: &Value) -> f64 {
    match v {
        Value::Number(value) => text_f64(&value.text),
        _ => 0.0,
    }
}

/// A computed number as the text a value keeps: preserves `+nan`/`+inf`/`+-inf` sentinels so
/// jq 1.7 semantics (`NaN | type == "number"`, `NaN == NaN -> false`, `NaN % 1 -> NaN`,
/// `Inf - Inf -> NaN`, `1e309 == 1e309 * 1`) match exactly, while `push_number_text` renders
/// `NaN` as `null` and infinities as `±DBL_MAX`.
pub(crate) fn number_of(x: f64) -> Value {
    if x.is_nan() {
        return Value::Number(Number {
            text: Str::lit("+nan"),
        });
    }
    if x == 1.0 / 0.0 {
        return Value::Number(Number {
            text: Str::lit("+inf"),
        });
    }
    if x == -1.0 / 0.0 {
        return Value::Number(Number {
            text: Str::lit("+-inf"),
        });
    }
    if x == 0.0 {
        return Value::Number(Number {
            text: if (x.to_bits() >> 63) == 1 {
                Str::lit("+-0")
            } else {
                Str::lit("+0")
            },
        });
    }
    if x >= -999_999_999_999_999.0 && x <= 999_999_999_999_999.0 {
        let iv: i64 = x as i64;
        if iv as f64 == x {
            return Value::Number(Number {
                text: computed_i64_text(iv),
            });
        }
    }
    Value::Number(Number {
        text: double_text(x),
    })
}

/// Exact integer index encoding matching `number_of(n.to_f64())` without routing through `f64`
/// formatting and `parse_sci`. Values `< 1e15` are exact in IEEE-754 double and always render plain.
pub(crate) fn number_of_u64(n: u64) -> Value {
    if n >= 1_000_000_000_000_000 {
        return number_of(n as f64);
    }
    let mut s: Str = Str::lit("+");
    rt::text::push_u64(&mut s, n);
    Value::Number(Number { text: s })
}

pub(crate) fn has_exp_char(text: &str) -> bool {
    for i in 0..text.len() as u64 {
        let c = text.as_bytes()[i as usize];
        if c == b'e' || c == b'E' {
            return true;
        }
    }
    false
}

/// Whether a number's text (leading minus already dropped) names zero by mantissa alone (`0`,
/// `0.00`, `0e5`, `0E+5`). Exponent digits are not mantissa digits, so scanning stops at `e`/`E`.
pub(crate) fn number_text_is_zero(text: &str) -> bool {
    for i in 0..text.len() as u64 {
        let c = text.as_bytes()[i as usize];
        if c == b'e' || c == b'E' {
            break;
        }
        if c >= b'1' && c <= b'9' {
            return false;
        }
    }
    true
}

/// `-x` for a number (`decNumberCopyNegate` on literals, IEEE-754 negation on computed `+` doubles):
/// toggles a literal's leading minus while keeping its digits (`12.50` -> `-12.50`, `1e3` -> `-1E+3`)
/// and never signs any zero (`0.0` -> `0.0`, `-0` -> `0`, `0e5` -> `0E+5`, subnormal `4e-1147483647`
/// -> `0E-1147483646`).
pub(crate) fn negated_number(text: &str) -> Value {
    if text.is_empty() {
        return number_of(0.0);
    }
    if is_nan_text(text) {
        return number_of(f64::NAN);
    }
    if text.as_bytes()[0] == b'+' {
        return number_of(-text_f64(text));
    }
    let minus = text.as_bytes()[0] == b'-';
    let digits: &str = if minus { &text[1..text.len()] } else { text };
    let is_zero = number_text_is_zero(digits)
        || (has_exp_char(digits) && matches!(dec_norm(digits), DecNorm::Zero));
    if is_zero || minus {
        return Value::Number(Number {
            text: rt::owned(&digits),
        });
    }
    Value::Number(Number {
        text: rt::str_concat("-", text),
    })
}

/// Magnitude of a number for `length` (`decNumberCopyAbs` on literals, `fabs` with `+0` on computed
/// `+` doubles): strips a literal's leading `-` while keeping its lexical digits (`-0.0` -> `0.0`,
/// `-12.50` -> `12.50`, `-1e309` -> `1E+309`).
pub(crate) fn positive_number(text: &str) -> Value {
    if text.is_empty() {
        return number_of(0.0);
    }
    if is_nan_text(text) {
        return number_of(f64::NAN);
    }
    if text.as_bytes()[0] == b'+' {
        let x = text_f64(text);
        return number_of(if x == 0.0 {
            0.0
        } else if x < 0.0 {
            0.0 - x
        } else {
            x
        });
    }
    let digits: &str = if text.as_bytes()[0] == b'-' {
        &text[1..text.len()]
    } else {
        text
    };
    Value::Number(Number {
        text: rt::owned(&digits),
    })
}

/// jq's containment kinds: `false` and `true` are distinct kinds in jq 1.7 so
/// `true | contains(false)` and `false | contains(true)` fail at the top level.
pub(crate) fn kind_rank(v: &Value) -> u8 {
    match v {
        Value::Null => 0,
        Value::Bool(value) => {
            if *value {
                2
            } else {
                1
            }
        }
        Value::Number(..) => 3,
        Value::Str(..) => 4,
        Value::List(..) => 5,
        Value::Object { .. } => 6,
    }
}

/// Total order on `f64` matching jq 1.7: `NaN` sorts before every finite and `-Inf` number.
pub(crate) fn cmp_f64(a: f64, b: f64) -> Ordering {
    let na: bool = a.is_nan();
    let nb: bool = b.is_nan();
    if na {
        return if nb { Ordering::Equal } else { Ordering::Less };
    }
    if nb {
        return Ordering::Greater;
    }
    if a < b {
        Ordering::Less
    } else if a > b {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// First significant digit offset of a plain JSON integer literal (after optional `-` and leading
/// `0`s, keeping one `0` for zero).
pub(crate) fn int_sig_start(text: &str) -> u64 {
    let mut i: u64 = if !text.is_empty() && text.as_bytes()[0] == b'-' {
        1
    } else {
        0
    };
    while i + 1 < text.len() as u64 && text.as_bytes()[i as usize] == b'0' {
        i = i + 1;
    }
    i
}

pub(crate) fn int_is_neg(text: &str, start: u64) -> bool {
    if text.is_empty() || text.as_bytes()[0] != b'-' || start >= text.len() as u64 {
        return false;
    }
    !(text.len() as u64 - start == 1 && text.as_bytes()[start as usize] == b'0')
}

#[derive(Debug)]
pub(crate) enum DecNorm {
    NegInf,
    Zero,
    PosInf,
    Finite { neg: bool, adj: i64, digits: Str },
}

pub(crate) fn dec_rank(d: &DecNorm) -> u8 {
    match d {
        DecNorm::NegInf => 0,
        DecNorm::Finite { neg, .. } => {
            if *neg {
                1
            } else {
                3
            }
        }
        DecNorm::Zero => 2,
        DecNorm::PosInf => 4,
    }
}

pub(crate) fn trim_trailing_zeros(s: &str) -> Str {
    let mut hi: u64 = s.len() as u64;
    while hi > 1 && s.as_bytes()[(hi - 1) as usize] == b'0' {
        hi -= 1;
    }
    if hi == s.len() as u64 {
        rt::owned(&s)
    } else {
        Str::from(&s[..hi as usize])
    }
}

/// Normalizes a JSON number literal (no leading `+` sentinel) using jq 1.7's decNumber limits
/// (`DECNUM_MAX_EXP` saturation to `±Inf`, `DECNUM_ETINY` half-up rounding).
pub(crate) fn dec_norm(text: &str) -> DecNorm {
    let neg: bool = !text.is_empty() && text.as_bytes()[0] == b'-';
    let sci: SciNum = parse_sci(text.as_bytes(), if neg { 1 } else { 0 }, true);
    let all_zero: bool = sci.digits.len() == 1 && sci.digits.as_bytes()[0] == b'0';
    if all_zero {
        return DecNorm::Zero;
    }
    if !sci.neg_exp && (sci.exp_overflow || sci.decpt - 1 > DECNUM_MAX_EXP) {
        return if neg {
            DecNorm::NegInf
        } else {
            DecNorm::PosInf
        };
    }
    if sci.neg_exp && sci.exp_overflow {
        return DecNorm::Zero;
    }
    let n: i64 = sci.digits.len() as u64 as i64;
    let lsd_exp: i64 = sci.decpt - n;
    if lsd_exp < DECNUM_ETINY {
        let drop: i64 = DECNUM_ETINY - lsd_exp;
        if drop > n {
            return DecNorm::Zero;
        }
        if drop == n {
            return if sci.digits.as_bytes()[0] >= b'5' {
                DecNorm::Finite {
                    neg,
                    adj: DECNUM_ETINY,
                    digits: Str::lit("1"),
                }
            } else {
                DecNorm::Zero
            };
        }
        let keep: u64 = (n - drop) as u64;
        let mut new_decpt: i64 = sci.decpt;
        let rounded: Str = trim_trailing_zeros(&round_half_up_digits(
            &sci.digits,
            keep,
            sci.decpt,
            &mut new_decpt,
        ));
        if rounded.len() == 1 && rounded.as_bytes()[0] == b'0' {
            return DecNorm::Zero;
        }
        return DecNorm::Finite {
            neg,
            adj: new_decpt - 1,
            digits: rounded,
        };
    }
    DecNorm::Finite {
        neg,
        adj: sci.decpt - 1,
        digits: sci.digits,
    }
}

pub(crate) fn invert_ord(o: Ordering) -> Ordering {
    match o {
        Ordering::Less => Ordering::Greater,
        Ordering::Greater => Ordering::Less,
        Ordering::Equal => Ordering::Equal,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DecSpan {
    pub(crate) kind: u8,
    pub(crate) adj: i64,
    pub(crate) lo: u64,
    pub(crate) hi: u64,
    pub(crate) d7: u64,
}

pub(crate) fn scan_dec_span(d: &[u8], start: u64, end: u64) -> Option<DecSpan> {
    if start >= end {
        return None;
    }
    let neg: bool = d[start as usize] == b'-';
    let mut i: u64 = if neg { start.wrapping_add(1) } else { start };
    let mut seen_dot: bool = false;
    let mut seen_nz: bool = false;
    let mut adj: i64 = -1;
    let mut lo: u64 = 0;
    let mut hi: u64 = 0;
    let mut nz_cnt: i64 = 0;
    let mut cur_cnt: i64 = 0;
    let mut d7: u64 = 0;
    let mut sig: u64 = 0;
    while i < end {
        let c: u8 = d[i as usize];
        if c >= b'0' && c <= b'9' {
            if !seen_nz {
                if c == b'0' {
                    if seen_dot {
                        adj = adj.wrapping_sub(1);
                    }
                } else {
                    seen_nz = true;
                    if !seen_dot {
                        adj = 0;
                    }
                    lo = i;
                    hi = i.wrapping_add(1);
                    cur_cnt = 1;
                    nz_cnt = 1;
                    d7 = c.wrapping_sub(b'0') as u64;
                    sig = 1;
                }
            } else {
                if !seen_dot {
                    adj = adj.wrapping_add(1);
                }
                cur_cnt = cur_cnt.wrapping_add(1);
                if sig < 7 {
                    d7 = d7
                        .wrapping_mul(10)
                        .wrapping_add(c.wrapping_sub(b'0') as u64);
                    sig = sig.wrapping_add(1);
                }
                if c != b'0' {
                    hi = i.wrapping_add(1);
                    nz_cnt = cur_cnt;
                }
            }
        } else if c == b'.' {
            seen_dot = true;
        } else {
            break;
        }
        i = i.wrapping_add(1);
    }
    if !seen_nz {
        return Some(DecSpan {
            kind: 2,
            adj: 0,
            lo: 0,
            hi: 0,
            d7: 0,
        });
    }
    if i < end && (d[i as usize] == b'e' || d[i as usize] == b'E') {
        i = i.wrapping_add(1);
        let eneg: bool = i < end && d[i as usize] == b'-';
        if i < end && (d[i as usize] == b'+' || d[i as usize] == b'-') {
            i = i.wrapping_add(1);
        }
        let mut ev: i64 = 0;
        while i < end && d[i as usize] >= b'0' && d[i as usize] <= b'9' {
            if ev >= EXP_ACC_CAP {
                return None;
            }
            ev = ev
                .wrapping_mul(10)
                .wrapping_add(d[i as usize].wrapping_sub(b'0') as i64);
            i = i.wrapping_add(1);
        }
        adj = adj.wrapping_add(if eneg { ev.wrapping_neg() } else { ev });
    }
    if adj > DECNUM_MAX_EXP || adj.wrapping_add(1).wrapping_sub(nz_cnt) < DECNUM_ETINY {
        return None;
    }
    while sig < 7 {
        d7 = d7.wrapping_mul(10);
        sig = sig.wrapping_add(1);
    }
    Some(DecSpan {
        kind: if neg { 1 } else { 3 },
        adj,
        lo,
        hi,
        d7,
    })
}

#[inline]
pub(crate) fn dec_top40(data: &[u8], start: u64, end: u64) -> Option<u64> {
    let s: DecSpan = scan_dec_span(data, start, end)?;
    if s.kind == 2 {
        return Some(0x80_0000_0000);
    }
    if s.adj < -16382 || s.adj > 16382 {
        return None;
    }
    let mag: u64 = ((s.adj.wrapping_add(16384) as u64) << 24u64) | s.d7;
    Some(if s.kind == 1 {
        (!mag) & 0x7f_ffff_ffff
    } else {
        0x80_0000_0000 | mag
    })
}

/// Zero-allocation exact comparison for two JSON decimal literals within decNumber finite range.
pub(crate) fn dec_cmp_bytes(
    da: &[u8],
    a0: u64,
    a1: u64,
    db: &[u8],
    b0: u64,
    b1: u64,
) -> Option<Ordering> {
    let sa = scan_dec_span(da, a0, a1)?;
    let sb = scan_dec_span(db, b0, b1)?;
    if sa.kind != sb.kind {
        return Some(sa.kind.cmp(&sb.kind));
    }
    if sa.kind == 2 {
        return Some(Ordering::Equal);
    }
    let mag: Ordering = if sa.adj != sb.adj {
        sa.adj.cmp(&sb.adj)
    } else {
        let mut ia: u64 = sa.lo;
        let mut ib: u64 = sb.lo;
        loop {
            if ia < sa.hi && da[ia as usize] == b'.' {
                ia = ia.wrapping_add(1);
            }
            if ib < sb.hi && db[ib as usize] == b'.' {
                ib = ib.wrapping_add(1);
            }
            if ia >= sa.hi || ib >= sb.hi {
                break if ia < sa.hi {
                    Ordering::Greater
                } else if ib < sb.hi {
                    Ordering::Less
                } else {
                    Ordering::Equal
                };
            }
            if da[ia as usize] != db[ib as usize] {
                break if da[ia as usize] < db[ib as usize] {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            ia = ia.wrapping_add(1);
            ib = ib.wrapping_add(1);
        }
    };
    Some(if sa.kind == 1 { invert_ord(mag) } else { mag })
}

/// Exact decNumber comparison for two JSON number literals (neither starting with `+`).
pub(crate) fn dec_cmp(a: &str, b: &str) -> Ordering {
    if let Some(ord) = dec_cmp_bytes(
        a.as_bytes(),
        0,
        a.len() as u64,
        b.as_bytes(),
        0,
        b.len() as u64,
    ) {
        return ord;
    }
    let da: DecNorm = dec_norm(a);
    let db: DecNorm = dec_norm(b);
    let ra: u8 = dec_rank(&da);
    let rb: u8 = dec_rank(&db);
    if ra != rb {
        return ra.cmp(&rb);
    }
    match &da {
        DecNorm::Finite {
            neg,
            adj: aa,
            digits: sa,
        } => match &db {
            DecNorm::Finite {
                adj: ab,
                digits: sb,
                ..
            } => {
                let mag: Ordering = if *aa != *ab {
                    (*aa).cmp(&*ab)
                } else {
                    rt::text::cmp(sa, sb)
                };
                if *neg { invert_ord(mag) } else { mag }
            }
            _ => Ordering::Equal,
        },
        _ => Ordering::Equal,
    }
}

pub(crate) fn is_computed_num(text: &str) -> bool {
    !text.is_empty() && text.as_bytes()[0] == b'+'
}

/// A jq comparison treats a numeric NaN on the left as less, even
/// against another NaN inside an array or object. Sorting still needs
/// an ordering that ties identical keys.
#[derive(Clone, Copy, Debug)]
pub(crate) enum OrderRule {
    Relation,
    Total,
}

pub(crate) fn number_cmp(a: &str, b: &str, rule: OrderRule) -> Ordering {
    let na: bool = is_nan_text(a);
    let nb: bool = is_nan_text(b);
    if na {
        return if nb && matches!(rule, OrderRule::Total) {
            Ordering::Equal
        } else {
            Ordering::Less
        };
    }
    if nb {
        return Ordering::Greater;
    }
    if a == b {
        return Ordering::Equal;
    }
    if is_computed_num(a) || is_computed_num(b) {
        return cmp_f64(text_f64(a), text_f64(b));
    }
    if is_plain_int(a) && is_plain_int(b) {
        let sa: u64 = int_sig_start(a);
        let sb: u64 = int_sig_start(b);
        let neg_a: bool = int_is_neg(a, sa);
        let neg_b: bool = int_is_neg(b, sb);
        if neg_a && !neg_b {
            return Ordering::Less;
        }
        if !neg_a && neg_b {
            return Ordering::Greater;
        }
        let la: u64 = a.len() as u64 - sa;
        let lb: u64 = b.len() as u64 - sb;
        let mag: Ordering = if la != lb {
            la.cmp(&lb)
        } else {
            rt::text::cmp(&a[sa as usize..a.len()], &b[sb as usize..b.len()])
        };
        return if neg_a { invert_ord(mag) } else { mag };
    }
    dec_cmp(a, b)
}

/// Whether two JSON numbers name the same value: two literals compare by exact decNumber rules
/// (matching jq 1.7's `jvp_number_cmp`), while a computed double (leading `+`) compares as `f64`.
pub(crate) fn number_eq(a: &str, b: &str) -> bool {
    if is_nan_text(a) || is_nan_text(b) {
        return false;
    }
    if a == b {
        return true;
    }
    if is_computed_num(a) || is_computed_num(b) {
        return text_f64(a) == text_f64(b);
    }
    if is_plain_int(a) && is_plain_int(b) {
        let sa: u64 = int_sig_start(a);
        let sb: u64 = int_sig_start(b);
        if int_is_neg(a, sa) != int_is_neg(b, sb) {
            return false;
        }
        return &a[sa as usize..a.len()] == &b[sb as usize..b.len()];
    }
    matches!(dec_cmp(a, b), Ordering::Equal)
}

/// An integer literal's value as digits: the sign kept, leading zeros dropped, and `-0` written
/// as `0` (jq's decimal numbers have one zero).
pub(crate) fn canonical_int(text: &str) -> Str {
    let i: u64 = int_sig_start(text);
    let digits = &text[i as usize..text.len()];
    if int_is_neg(text, i) {
        rt::str_concat("-", digits)
    } else {
        rt::owned(&digits)
    }
}

pub(crate) fn is_plain_int(text: &str) -> bool {
    if !text.is_empty() && text.as_bytes()[0] == b'+' {
        return false;
    }
    for i in 0..text.len() as u64 {
        let c: u8 = text.as_bytes()[i as usize];
        if c == b'.' || c == 101 || c == 69 {
            return false;
        }
    }
    true
}

/// Builds a `Map<str, u64>` mapping each distinct key to its last index (zero value clones).
pub(crate) fn key_last_map(keys: &Vec<Str>) -> Map<Str, u64> {
    let mut m: Map<Str, u64> = rt::Map::<Str, u64>::with_capacity(keys.len() as u64 * 2);
    for i in 0..keys.len() as u64 {
        m.insert_str_view(&keys[i as usize], i);
    }
    m
}

#[inline]
pub(crate) fn obj_index_valid(keys: &Vec<Str>, index: &Vec<u32>) -> bool {
    let cap: u64 = index.len() as u64;
    cap != 0 && cap == obj_index_cap(keys.len() as u64)
}

/// Counts distinct keys recorded in a valid open-addressed `JsonObj.index` (`0` = empty, one slot
/// per distinct key, updated in place on duplicates) without hashing or string comparisons.
pub(crate) fn obj_index_nonzero(index: &Vec<u32>) -> u64 {
    let mut n: u64 = 0;
    for i in 0..index.len() as u64 {
        if index[i as usize] != 0 {
            n += 1;
        }
    }
    n
}

pub(crate) fn obj_distinct_count(keys: &Vec<Str>, index: &Vec<u32>) -> u64 {
    if obj_index_valid(keys, index) {
        return obj_index_nonzero(index);
    }
    let mut n: u64 = 0;
    for i in 0..keys.len() as u64 {
        if let Some(last_i) = object_find_idx(keys, &keys[i as usize])
            && last_i == i
        {
            n += 1;
        }
    }
    n
}

pub(crate) fn obj_eq_indexed(
    ak: &Vec<Str>,
    av: &Vec<Value>,
    ai: &Vec<u32>,
    bk: &Vec<Str>,
    bv: &Vec<Value>,
    bi: &Vec<u32>,
    depth: u64,
) -> bool {
    let na: u64 = ak.len() as u64;
    let nb: u64 = bk.len() as u64;
    let da: u64 = obj_distinct_count(ak, ai);
    let db: u64 = obj_distinct_count(bk, bi);
    if da != db {
        return false;
    }
    let a_unique: bool = da == na;
    let b_unique: bool = db == nb;
    for i in 0..na {
        let k = &ak[i as usize];
        if !a_unique {
            if !matches!(obj_parts_find_idx(ak, ai, k), Some(last_i) if last_i == i) {
                continue;
            }
        }
        if b_unique && i < nb && bk[i as usize] == *k {
            if !value_eq_at(&av[i as usize], &bv[i as usize], depth + 1) {
                return false;
            }
        } else {
            match obj_parts_find_idx(bk, bi, k) {
                None => return false,
                Some(j) => {
                    if !value_eq_at(&av[i as usize], &bv[j as usize], depth + 1) {
                        return false;
                    }
                }
            }
        }
    }
    true
}

/// Last-wins equality of two JSON objects with zero value clones (handles any un-deduped
/// `Value` passed directly by unit tests as well as deduplicated objects). Reuses prebuilt
/// `JsonObj.index` buffers when present (or builds flat `buf<u32>` scratch indices with zero
/// key-string clones) instead of allocating `Map<str, u64>` copies.
pub(crate) fn object_eq_at(
    ak: &Vec<Str>,
    av: &Vec<Value>,
    ai: &Vec<u32>,
    bk: &Vec<Str>,
    bv: &Vec<Value>,
    bi: &Vec<u32>,
    depth: u64,
) -> bool {
    let na: u64 = ak.len() as u64;
    let nb: u64 = bk.len() as u64;
    if na <= OBJ_MAP_THRESHOLD && nb <= OBJ_MAP_THRESHOLD {
        let mut distinct_a: u64 = 0;
        for i in 0..na {
            let k = &ak[i as usize];
            if let Some(last_i) = object_find_idx(ak, k)
                && last_i == i
            {
                distinct_a += 1;
                match object_find_idx(bk, k) {
                    None => return false,
                    Some(j) => {
                        if !value_eq_at(&av[i as usize], &bv[j as usize], depth + 1) {
                            return false;
                        }
                    }
                }
            }
        }
        let mut distinct_b: u64 = 0;
        for j in 0..nb {
            if let Some(last_j) = object_find_idx(bk, &bk[j as usize])
                && last_j == j
            {
                distinct_b += 1;
            }
        }
        return distinct_a == distinct_b;
    }
    let need_a: bool = na > OBJ_MAP_THRESHOLD && !obj_index_valid(ak, ai);
    let need_b: bool = nb > OBJ_MAP_THRESHOLD && !obj_index_valid(bk, bi);
    if (!need_a || obj_index_cap(na) != 0) && (!need_b || obj_index_cap(nb) != 0) {
        if !need_a && !need_b {
            return obj_eq_indexed(ak, av, ai, bk, bv, bi, depth);
        }
        if need_a && !need_b {
            let sa: Vec<u32> = build_obj_index(ak);
            return obj_eq_indexed(ak, av, &sa, bk, bv, bi, depth);
        }
        if !need_a && need_b {
            let sb: Vec<u32> = build_obj_index(bk);
            return obj_eq_indexed(ak, av, ai, bk, bv, &sb, depth);
        }
        let sa: Vec<u32> = build_obj_index(ak);
        let sb: Vec<u32> = build_obj_index(bk);
        return obj_eq_indexed(ak, av, &sa, bk, bv, &sb, depth);
    }
    let ma: Map<Str, u64> = key_last_map(ak);
    let mb: Map<Str, u64> = key_last_map(bk);
    if ma.len() != mb.len() {
        return false;
    }
    for i in 0..na {
        let k = &ak[i as usize];
        if let Some(last_i) = ma.lookup_str(k) {
            if last_i == i {
                match mb.lookup_str(k) {
                    None => return false,
                    Some(j) => {
                        if !value_eq_at(&av[i as usize], &bv[j as usize], depth + 1) {
                            return false;
                        }
                    }
                }
            }
        }
    }
    true
}

pub(crate) fn push_list_eq_rhs(
    ai: Vec<Value>,
    mut y: Value,
    lefts: &mut Vec<Value>,
    rights: &mut Vec<Value>,
) -> bool {
    let mut la = ai;
    match &mut y {
        Value::List(bi) => {
            let bi = rt::deep::take(bi);
            let mut lb = bi;
            if la.len() != lb.len() {
                drop_value_iter(list_of(la));
                drop_value_iter(list_of(lb));
                return false;
            }
            while !la.is_empty() {
                lefts.push_grown(la.pop().expect("pop of an empty buffer"));
                rights.push_grown(lb.pop().expect("pop of an empty buffer"));
            }
            true
        }
        Value::Object(bobj) => {
            let bobj = rt::deep::take(bobj);
            let bk = bobj.keys;
            let bv = bobj.values;
            drop_value_iter(list_of(la));
            drop_object_buffers(bk, bv);
            false
        }
        _ => {
            drop_value_iter(list_of(la));
            false
        }
    }
}

pub(crate) fn push_obj_eq_rhs(
    ak: Vec<Str>,
    av: Vec<Value>,
    mut y: Value,
    lefts: &mut Vec<Value>,
    rights: &mut Vec<Value>,
) -> bool {
    let ka = ak;
    let mut la = av;
    match &mut y {
        Value::Object(bobj) => {
            let bobj = rt::deep::take(bobj);
            let kb = bobj.keys;
            let mut lb = bobj.values;
            let ma = key_last_map(&ka);
            let mb = key_last_map(&kb);
            if ma.len() != mb.len() {
                drop_value_iter(list_of(la));
                drop_value_iter(list_of(lb));
                return false;
            }
            for i in 0..ka.len() as u64 {
                let k = &ka[i as usize];
                if let Some(last_i) = ma.lookup_str(k)
                    && last_i == i
                {
                    let Some(j) = mb.lookup_str(k) else {
                        drop_value_iter(list_of(la));
                        drop_value_iter(list_of(lb));
                        return false;
                    };
                    lefts.push_grown(take_slot_null(&mut la, i));
                    rights.push_grown(take_slot_null(&mut lb, j));
                }
            }
            drop_value_iter(list_of(la));
            drop_value_iter(list_of(lb));
            true
        }
        Value::List(bi) => {
            let bi = rt::deep::take(bi);
            drop_object_buffers(ka, la);
            drop_value_iter(list_of(bi));
            false
        }
        _ => {
            drop_object_buffers(ka, la);
            false
        }
    }
}

pub(crate) fn value_eq_deep(a: Value, b: Value) -> bool {
    let mut lefts = vec![a];
    let mut rights = vec![b];
    while !lefts.is_empty() {
        let mut x = lefts.pop().expect("pop of an empty buffer");
        let mut y = rights.pop().expect("pop of an empty buffer");
        let ok = match &mut x {
            Value::Null => {
                if matches!(y, Value::Null) {
                    true
                } else {
                    drop_value_iter(y);
                    false
                }
            }
            Value::Bool(av) => {
                let av = *av;
                match y {
                    Value::Bool(bv) => av == bv,
                    other => {
                        drop_value_iter(other);
                        false
                    }
                }
            }
            Value::Number(av) => {
                let av = rt::deep::take(av);
                match &mut y {
                    Value::Number(bv) => {
                        let bv = rt::deep::take(bv);
                        number_eq(&av.text, &bv.text)
                    }
                    other => {
                        let other = rt::deep::take(other);
                        drop_value_iter(other);
                        false
                    }
                }
            }
            Value::Str(av) => {
                let av = rt::deep::take(av);
                match &mut y {
                    Value::Str(bv) => {
                        let bv = rt::deep::take(bv);
                        av == bv
                    }
                    other => {
                        let other = rt::deep::take(other);
                        drop_value_iter(other);
                        false
                    }
                }
            }
            Value::List(ai) => {
                let ai = rt::deep::take(ai);
                push_list_eq_rhs(ai, y, &mut lefts, &mut rights)
            }
            Value::Object(aobj) => {
                let aobj = rt::deep::take(aobj);
                let ak = aobj.keys;
                let av = aobj.values;
                push_obj_eq_rhs(ak, av, y, &mut lefts, &mut rights)
            }
        };
        if !ok {
            drop_value_iter(list_of(lefts));
            drop_value_iter(list_of(rights));
            return false;
        }
    }
    true
}

pub(crate) fn value_eq_at(a: &Value, b: &Value, depth: u64) -> bool {
    if depth >= FAST_WALK_DEPTH {
        return value_eq_deep(clone_value(a), clone_value(b));
    }
    match a {
        Value::Null => matches!(b, Value::Null),
        Value::Bool(av) => match b {
            Value::Bool(bv) => *av == *bv,
            _ => false,
        },
        Value::Number(av) => match b {
            Value::Number(bv) => number_eq(&av.text, &bv.text),
            _ => false,
        },
        Value::Str(av) => match b {
            Value::Str(bv) => av == bv,
            _ => false,
        },
        Value::List(ai) => match b {
            Value::List(bi) => {
                if ai.len() != bi.len() {
                    return false;
                }
                for i in 0..ai.len() as u64 {
                    if !value_eq_at(&ai[i as usize], &bi[i as usize], depth + 1) {
                        return false;
                    }
                }
                true
            }
            _ => false,
        },
        Value::Object(JsonObj {
            keys: ak,
            values: av,
            index: ai,
        }) => match b {
            Value::Object(JsonObj {
                keys: bk,
                values: bv,
                index: bi,
            }) => object_eq_at(ak, av, ai, bk, bv, bi, depth),
            _ => false,
        },
    }
}

pub(crate) fn value_eq(a: &Value, b: &Value) -> bool {
    value_eq_at(a, b, 0)
}

/// Sorted unique member indices keeping the last index for each duplicate key (O(K log K), zero
/// key/value clones).
pub(crate) fn sorted_last_indices(keys: &Vec<Str>) -> Vec<u64> {
    let n: u64 = keys.len() as u64;
    let mut order: Vec<u64> = natural_order(n);
    rt::sure(rt::vec_::sort_by(
        &mut order,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            let c: Ordering = rt::text::cmp(&keys[a as usize], &keys[b as usize]);
            if matches!(c, Ordering::Equal) {
                Ok(a.cmp(&b))
            } else {
                Ok(c)
            }
        },
    ));
    let mut out: Vec<u64> = Vec::with_capacity(n as usize);
    for i in 0..n {
        let idx: u64 = order[i as usize];
        if i + 1 == n || keys[idx as usize] != keys[order[(i + 1) as usize] as usize] {
            out.push_grown(idx);
        }
    }
    out
}

pub(crate) fn value_cmp_deep(a: Value, b: Value, rule: OrderRule) -> Ordering {
    let mut lefts = vec![a];
    let mut rights = vec![b];
    while !lefts.is_empty() {
        let mut x = lefts.pop().expect("pop of an empty buffer");
        let mut y = rights.pop().expect("pop of an empty buffer");
        let rx = kind_rank(&x);
        let ry = kind_rank(&y);
        if rx != ry {
            drop_value_iter(x);
            drop_value_iter(y);
            drop_value_iter(Value::List(lefts));
            drop_value_iter(Value::List(rights));
            return rx.cmp(&ry);
        }
        let step: Ordering = match &mut x {
            Value::Null => {
                drop_value_iter(y);
                Ordering::Equal
            }
            Value::Bool(av) => {
                let av = *av;
                match y {
                    Value::Bool(bv) => av.cmp(&bv),
                    _ => Ordering::Equal,
                }
            }
            Value::Number(av) => {
                let av = rt::deep::take(av);
                match &mut y {
                    Value::Number(bv) => {
                        let bv = rt::deep::take(bv);
                        number_cmp(&av.text, &bv.text, rule)
                    }
                    _ => Ordering::Equal,
                }
            }
            Value::Str(av) => {
                let av = rt::deep::take(av);
                match &mut y {
                    Value::Str(bv) => {
                        let bv = rt::deep::take(bv);
                        rt::text::cmp(&av, &bv)
                    }
                    _ => Ordering::Equal,
                }
            }
            Value::List(ai) => {
                let ai = rt::deep::take(ai);
                match &mut y {
                    Value::List(bi) => {
                        let bi = rt::deep::take(bi);
                        let mut la = ai;
                        let mut lb = bi;
                        let na = la.len() as u64;
                        let nb = lb.len() as u64;
                        let n = if na < nb { na } else { nb };
                        if na != nb {
                            lefts.push_grown(Value::Bool(na > nb));
                            rights.push_grown(Value::Bool(na < nb));
                        }
                        let mut i = n;
                        while i > 0 {
                            i -= 1;
                            lefts.push_grown(take_slot_null(&mut la, i));
                            rights.push_grown(take_slot_null(&mut lb, i));
                        }
                        drop_value_iter(Value::List(la));
                        drop_value_iter(Value::List(lb));
                        Ordering::Equal
                    }
                    _ => Ordering::Equal,
                }
            }
            Value::Object(aobj) => {
                let aobj = rt::deep::take(aobj);
                match &mut y {
                    Value::Object(bobj) => {
                        let bobj = rt::deep::take(bobj);
                        let ka = aobj.keys;
                        let kb = bobj.keys;
                        let ia = sorted_last_indices(&ka);
                        let ib = sorted_last_indices(&kb);
                        let mut la = aobj.values;
                        let mut lb = bobj.values;
                        let n = if ia.len() < ib.len() {
                            ia.len() as u64
                        } else {
                            ib.len() as u64
                        };
                        let mut diff = Ordering::Equal;
                        for i in 0..n {
                            let c = rt::text::cmp(
                                &ka[ia[i as usize] as usize],
                                &kb[ib[i as usize] as usize],
                            );
                            if !matches!(c, Ordering::Equal) {
                                diff = c;
                                break;
                            }
                        }
                        if matches!(diff, Ordering::Equal) && ia.len() != ib.len() {
                            diff = (ia.len() as u64).cmp(&(ib.len() as u64));
                        }
                        if matches!(diff, Ordering::Equal) {
                            let mut k = ia.len() as u64;
                            while k > 0 {
                                k -= 1;
                                lefts.push_grown(take_slot_null(&mut la, ia[k as usize]));
                                rights.push_grown(take_slot_null(&mut lb, ib[k as usize]));
                            }
                        }
                        drop_value_iter(Value::List(la));
                        drop_value_iter(Value::List(lb));
                        diff
                    }
                    _ => Ordering::Equal,
                }
            }
        };
        if !matches!(step, Ordering::Equal) {
            drop_value_iter(Value::List(lefts));
            drop_value_iter(Value::List(rights));
            return step;
        }
    }
    Ordering::Equal
}

/// jq orders null, false, true, numbers, strings, arrays, objects. Arrays compare
/// element by element and then by length; objects compare their sorted keys and then values.
pub(crate) fn value_cmp_at(a: &Value, b: &Value, depth: u64, rule: OrderRule) -> Ordering {
    if depth >= FAST_WALK_DEPTH {
        return value_cmp_deep(clone_value(a), clone_value(b), rule);
    }
    match a {
        Value::Null => {
            if matches!(b, Value::Null) {
                Ordering::Equal
            } else {
                Ordering::Less
            }
        }
        Value::Bool(av) => match b {
            Value::Null => Ordering::Greater,
            Value::Bool(bv) => av.cmp(bv),
            _ => Ordering::Less,
        },
        Value::Number(av) => match b {
            Value::Number(bv) => number_cmp(&av.text, &bv.text, rule),
            Value::Null => Ordering::Greater,
            Value::Bool(..) => Ordering::Greater,
            _ => Ordering::Less,
        },
        Value::Str(av) => match b {
            Value::Str(bv) => rt::text::cmp(av, bv),
            Value::List(..) => Ordering::Less,
            Value::Object { .. } => Ordering::Less,
            _ => Ordering::Greater,
        },
        Value::List(ai) => match b {
            Value::List(bi) => {
                let n: u64 = if ai.len() < bi.len() {
                    ai.len() as u64
                } else {
                    bi.len() as u64
                };
                for i in 0..n {
                    let c: Ordering =
                        value_cmp_at(&ai[i as usize], &bi[i as usize], depth + 1, rule);
                    if !matches!(c, Ordering::Equal) {
                        return c;
                    }
                }
                (ai.len() as u64).cmp(&(bi.len() as u64))
            }
            Value::Object { .. } => Ordering::Less,
            _ => Ordering::Greater,
        },
        Value::Object(JsonObj {
            keys: ak,
            values: av,
            ..
        }) => match b {
            Value::Object(JsonObj {
                keys: bk,
                values: bv,
                ..
            }) => cmp_object_at(ak, av, bk, bv, depth, rule),
            _ => Ordering::Greater,
        },
    }
}

pub(crate) fn value_cmp(a: &Value, b: &Value) -> Ordering {
    value_cmp_at(a, b, 0, OrderRule::Total)
}

pub(crate) fn keys_strictly_sorted(ks: &Vec<Str>) -> bool {
    let n: u64 = ks.len() as u64;
    let mut i: u64 = 1;
    while i < n {
        if !matches!(
            rt::text::cmp(&ks[(i - 1) as usize], &ks[i as usize]),
            Ordering::Less
        ) {
            return false;
        }
        i += 1;
    }
    true
}

pub(crate) fn cmp_object_at(
    ak: &Vec<Str>,
    av: &Vec<Value>,
    bk: &Vec<Str>,
    bv: &Vec<Value>,
    depth: u64,
    rule: OrderRule,
) -> Ordering {
    if keys_strictly_sorted(ak) && keys_strictly_sorted(bk) {
        let an: u64 = ak.len() as u64;
        let bn: u64 = bk.len() as u64;
        let n: u64 = if an < bn { an } else { bn };
        for i in 0..n {
            let c: Ordering = rt::text::cmp(&ak[i as usize], &bk[i as usize]);
            if !matches!(c, Ordering::Equal) {
                return c;
            }
        }
        if an != bn {
            return an.cmp(&bn);
        }
        for i in 0..an {
            let c: Ordering = value_cmp_at(&av[i as usize], &bv[i as usize], depth + 1, rule);
            if !matches!(c, Ordering::Equal) {
                return c;
            }
        }
        return Ordering::Equal;
    }
    let ia: Vec<u64> = sorted_last_indices(ak);
    let ib: Vec<u64> = sorted_last_indices(bk);
    let n: u64 = if ia.len() < ib.len() {
        ia.len() as u64
    } else {
        ib.len() as u64
    };
    for i in 0..n {
        let c: Ordering = rt::text::cmp(&ak[ia[i as usize] as usize], &bk[ib[i as usize] as usize]);
        if !matches!(c, Ordering::Equal) {
            return c;
        }
    }
    if ia.len() != ib.len() {
        return (ia.len() as u64).cmp(&(ib.len() as u64));
    }
    for i in 0..ia.len() as u64 {
        let c: Ordering = value_cmp_at(
            &av[ia[i as usize] as usize],
            &bv[ib[i as usize] as usize],
            depth + 1,
            rule,
        );
        if !matches!(c, Ordering::Equal) {
            return c;
        }
    }
    Ordering::Equal
}
