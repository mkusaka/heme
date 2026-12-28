//! `pkg/toml/parse/value/scalar.blood`.
use crate::*;

/// Check mode needs neither float conversion nor an owned timestamp.
/// A zero insert_at means no missing seconds.
#[derive(Clone, Copy, Debug)]
pub enum ScalarToken {
    Bool(bool),
    Integer { value: i64, raw: bool },
    Special(f64),
    Decimal(bool),
    Time { kind: DateKind, insert_at: u64 },
}

pub fn scan_scalar(at: &mut u64, s: &[u8], spec: Spec) -> Result<ScalarToken, ValueFault> {
    let c = s[*at as usize];
    if is_digit(c) {
        let mut insert_at: u64 = 0;
        if (*at).wrapping_add(4) < s.len() as u64
            && s[(*at).wrapping_add(4) as usize] == b'-'
            && is_digit(s[(*at).wrapping_add(1) as usize])
            && is_digit(s[(*at).wrapping_add(2) as usize])
            && is_digit(s[(*at).wrapping_add(3) as usize])
        {
            let kind = scan_datetime(at, s, spec, &mut insert_at)?;
            return Ok(ScalarToken::Time { kind, insert_at });
        }
        if starts_time_b(s, *at, spec) {
            let _ = scan_time_body(at, s, spec, &mut insert_at)?;
            return Ok(ScalarToken::Time {
                kind: DateKind::LocalTime,
                insert_at,
            });
        }
        return scan_number(at, s);
    }
    if c == b't' && matches_word(s, *at, b"true") {
        *at = (*at).wrapping_add(4);
        return Ok(ScalarToken::Bool(true));
    }
    if c == b'f' && matches_word(s, *at, b"false") {
        *at = (*at).wrapping_add(5);
        return Ok(ScalarToken::Bool(false));
    }
    let signed = c == b'+' || c == b'-';
    let word = if signed { (*at).wrapping_add(1) } else { *at };
    if matches_word(s, word, b"inf") {
        *at = word.wrapping_add(3);
        return Ok(ScalarToken::Special(if c == b'-' {
            -1.0 / 0.0
        } else {
            1.0 / 0.0
        }));
    }
    if matches_word(s, word, b"nan") {
        *at = word.wrapping_add(3);
        return Ok(ScalarToken::Special(f64::NAN));
    }
    if signed {
        return scan_number(at, s);
    }
    Err(ValueFault::ExpectedValue(*at))
}

#[inline]
pub(crate) fn starts_time_b(sb: &[u8], at: u64, spec: Spec) -> bool {
    let hm: bool = at.wrapping_add(4) < sb.len() as u64
        && sb[at.wrapping_add(2) as usize] == b':'
        && is_digit(sb[at as usize])
        && is_digit(sb[at.wrapping_add(1) as usize])
        && is_digit(sb[at.wrapping_add(3) as usize])
        && is_digit(sb[at.wrapping_add(4) as usize]);
    if !hm {
        return false;
    }
    if matches!(spec, Spec::V1_1) {
        return true;
    }
    at.wrapping_add(5) < sb.len() as u64 && sb[at.wrapping_add(5) as usize] == b':'
}

#[inline(always)]
pub fn scan_fixed2(at: &mut u64, s: &[u8]) -> Result<u64, ValueFault> {
    let n: u64 = s.len() as u64;
    let i: u64 = *at;
    if i >= n || !is_digit(s[i as usize]) {
        return Err(ValueFault::DateDigit(i));
    }
    let d0: u64 = s[i as usize].wrapping_sub(b'0') as u64;
    if i.wrapping_add(1) >= n || !is_digit(s[i.wrapping_add(1) as usize]) {
        return Err(ValueFault::DateDigit(i.wrapping_add(1)));
    }
    let d1: u64 = s[i.wrapping_add(1) as usize].wrapping_sub(b'0') as u64;
    *at = i.wrapping_add(2);
    Ok(d0.wrapping_mul(10).wrapping_add(d1))
}

#[inline(always)]
pub(crate) fn month_days(year: u64, month: u64) -> u64 {
    if month == 2 {
        if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
            29
        } else {
            28
        }
    } else if month == 4 || month == 6 || month == 9 || month == 11 {
        30
    } else {
        31
    }
}

/// RFC 3339 §5.7: a positive leap second can occur only at the end of a UTC month.
#[inline]
pub(crate) fn leap_position_raw(day: u64, last: u64, minute: i64, east: i64) -> bool {
    if east == 10000 {
        return day == last || day == 1;
    }
    let utc: i64 = minute.wrapping_sub(east);
    (day == last && utc == 1439) || (day == 1 && utc == -1)
}

#[inline(always)]
pub fn scan_time_body(
    at: &mut u64,
    s: &[u8],
    spec: Spec,
    insert_at: &mut u64,
) -> Result<i64, ValueFault> {
    let n: u64 = s.len() as u64;
    let mut i: u64 = *at;
    if i.wrapping_add(8) <= n
        && s[i.wrapping_add(2) as usize] == b':'
        && s[i.wrapping_add(5) as usize] == b':'
    {
        let (h0, h1, m0, m1, s0, s1): (u8, u8, u8, u8, u8, u8) = (
            s[i as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(1) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(3) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(4) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(6) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(7) as usize].wrapping_sub(b'0'),
        );
        if h0 <= 9
            && h1 <= 9
            && m0 <= 9
            && m1 <= 9
            && s0 <= 9
            && s1 <= 9
            && h0.wrapping_mul(10).wrapping_add(h1) <= 23
            && m0.wrapping_mul(10).wrapping_add(m1) <= 59
            && s0.wrapping_mul(10).wrapping_add(s1) <= 59
        {
            i = i.wrapping_add(8);
            if i < n && s[i as usize] == b'.' {
                i = i.wrapping_add(1);
                if i >= n || !is_digit(s[i as usize]) {
                    return Err(ValueFault::FractionDigit(i));
                }
                i = i.wrapping_add(1);
                while i < n && is_digit(s[i as usize]) {
                    i = i.wrapping_add(1);
                }
            }
            *at = i;
            return Ok(-1);
        }
    }
    let hour: u64 = scan_fixed2(&mut i, s)?;
    if hour > 23 {
        return Err(ValueFault::Hour(i.wrapping_sub(2)));
    }
    if i >= n || s[i as usize] != b':' {
        return Err(ValueFault::TimeColon(i));
    }
    i = i.wrapping_add(1);
    let minute: u64 = scan_fixed2(&mut i, s)?;
    if minute > 59 {
        return Err(ValueFault::Minute(i.wrapping_sub(2)));
    }
    if i >= n || s[i as usize] != b':' {
        if matches!(spec, Spec::V1_1) {
            if i < n && s[i as usize] == b'.' {
                return Err(ValueFault::FractionWithoutSeconds(i));
            }
            *insert_at = i;
            *at = i;
            return Ok(-1);
        }
        return Err(ValueFault::SecondsColon(i));
    }
    i = i.wrapping_add(1);
    let second: u64 = scan_fixed2(&mut i, s)?;
    if second > 60 {
        return Err(ValueFault::Second(i.wrapping_sub(2)));
    }
    if i < n && s[i as usize] == b'.' {
        i = i.wrapping_add(1);
        if i >= n || !is_digit(s[i as usize]) {
            return Err(ValueFault::FractionDigit(i));
        }
        while i < n && is_digit(s[i as usize]) {
            i = i.wrapping_add(1);
        }
    }
    *at = i;
    if second == 60 {
        Ok(hour.wrapping_mul(60).wrapping_add(minute) as i64)
    } else {
        Ok(-1)
    }
}

/// Minutes east of UTC, `10000` when absent.
#[inline(always)]
pub fn scan_offset(at: &mut u64, s: &[u8]) -> Result<i64, ValueFault> {
    let n: u64 = s.len() as u64;
    let mut i: u64 = *at;
    if i >= n {
        return Ok(10000);
    }
    let sign: u8 = s[i as usize];
    if sign == b'Z' || sign == b'z' {
        *at = i.wrapping_add(1);
        return Ok(0);
    }
    if sign != b'+' && sign != b'-' {
        return Ok(10000);
    }
    if i.wrapping_add(6) <= n && s[i.wrapping_add(3) as usize] == b':' {
        let (h0, h1, m0, m1): (u8, u8, u8, u8) = (
            s[i.wrapping_add(1) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(2) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(4) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(5) as usize].wrapping_sub(b'0'),
        );
        let (hh, mm): (u8, u8) = (
            h0.wrapping_mul(10).wrapping_add(h1),
            m0.wrapping_mul(10).wrapping_add(m1),
        );
        if h0 <= 9 && h1 <= 9 && m0 <= 9 && m1 <= 9 && hh <= 23 && mm <= 59 {
            *at = i.wrapping_add(6);
            let total: i64 = (hh as i64).wrapping_mul(60).wrapping_add(mm as i64);
            return Ok(if sign == b'-' {
                0i64.wrapping_sub(total)
            } else {
                total
            });
        }
    }
    i = i.wrapping_add(1);
    let hour: u64 = scan_fixed2(&mut i, s)?;
    if hour > 23 {
        return Err(ValueFault::OffsetHour(i.wrapping_sub(2)));
    }
    if i >= n || s[i as usize] != b':' {
        return Err(ValueFault::OffsetColon(i));
    }
    i = i.wrapping_add(1);
    let minute: u64 = scan_fixed2(&mut i, s)?;
    if minute > 59 {
        return Err(ValueFault::OffsetMinute(i.wrapping_sub(2)));
    }
    *at = i;
    let total: i64 = hour.wrapping_mul(60).wrapping_add(minute) as i64;
    if sign == b'-' {
        Ok(0i64.wrapping_sub(total))
    } else {
        Ok(total)
    }
}

pub fn scan_datetime(
    at: &mut u64,
    s: &[u8],
    spec: Spec,
    insert_at: &mut u64,
) -> Result<DateKind, ValueFault> {
    let n: u64 = s.len() as u64;
    let mut i: u64 = *at;
    let (mut year, mut month, mut day, mut last, mut fast_date): (u64, u64, u64, u64, bool) =
        (0, 0, 0, 0, false);
    if n.wrapping_sub(i) >= 10
        && s[i.wrapping_add(4) as usize] == b'-'
        && s[i.wrapping_add(7) as usize] == b'-'
    {
        let (y0, y1, y2, y3): (u8, u8, u8, u8) = (
            s[i as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(1) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(2) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(3) as usize].wrapping_sub(b'0'),
        );
        let (m0, m1, d0, d1): (u8, u8, u8, u8) = (
            s[i.wrapping_add(5) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(6) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(8) as usize].wrapping_sub(b'0'),
            s[i.wrapping_add(9) as usize].wrapping_sub(b'0'),
        );
        if y0 <= 9 && y1 <= 9 && y2 <= 9 && y3 <= 9 && m0 <= 9 && m1 <= 9 && d0 <= 9 && d1 <= 9 {
            let (mm, dd): (u64, u64) = (
                m0.wrapping_mul(10).wrapping_add(m1) as u64,
                d0.wrapping_mul(10).wrapping_add(d1) as u64,
            );
            if mm >= 1 && mm <= 12 && dd >= 1 {
                let yy: u64 = (y0.wrapping_mul(10).wrapping_add(y1) as u64)
                    .wrapping_mul(100)
                    .wrapping_add(y2.wrapping_mul(10).wrapping_add(y3) as u64);
                let md: u64 = if dd <= 28 { 0 } else { month_days(yy, mm) };
                if dd <= 28 || dd <= md {
                    year = yy;
                    month = mm;
                    day = dd;
                    last = md;
                    i = i.wrapping_add(10);
                    fast_date = true;
                }
            }
        }
    }
    if !fast_date {
        let y_hi: u64 = scan_fixed2(&mut i, s)?;
        let y_lo: u64 = scan_fixed2(&mut i, s)?;
        year = y_hi.wrapping_mul(100).wrapping_add(y_lo);
        if i >= n || s[i as usize] != b'-' {
            return Err(ValueFault::DateDash(i));
        }
        i = i.wrapping_add(1);
        month = scan_fixed2(&mut i, s)?;
        if month < 1 || month > 12 {
            return Err(ValueFault::Month(i.wrapping_sub(2)));
        }
        if i >= n || s[i as usize] != b'-' {
            return Err(ValueFault::DateDash(i));
        }
        i = i.wrapping_add(1);
        day = scan_fixed2(&mut i, s)?;
        last = month_days(year, month);
        if day < 1 || day > last {
            return Err(ValueFault::Day(i.wrapping_sub(2)));
        }
    }
    let mut kind: DateKind = DateKind::LocalDate;
    if i < n {
        let c: u8 = s[i as usize];
        if c == b'T' || c == b't' || (c == b' ' && starts_time_b(s, i.wrapping_add(1), spec)) {
            i = i.wrapping_add(1);
            let seconds: u64 = i.wrapping_add(6);
            let leap: i64 = scan_time_body(&mut i, s, spec, insert_at)?;
            let east: i64 = scan_offset(&mut i, s)?;
            if leap >= 0 {
                let lm: u64 = if last != 0 {
                    last
                } else {
                    month_days(year, month)
                };
                if !leap_position_raw(day, lm, leap, east) {
                    return Err(ValueFault::LeapSecond(seconds));
                }
            }
            kind = if east != 10000 {
                DateKind::OffsetDateTime
            } else {
                DateKind::LocalDateTime
            };
        }
    }
    *at = i;
    Ok(kind)
}

#[inline]
pub(crate) fn scan_mag_dec(
    at: &mut u64,
    s: &[u8],
    over: &mut bool,
    has_under: &mut bool,
) -> Result<u64, ValueFault> {
    let n: u64 = s.len() as u64;
    let start: u64 = *at;
    let mut i: u64 = start;
    let mut v: u64 = 0;
    while i < n && i.wrapping_sub(start) < 19 && is_digit(s[i as usize]) {
        v = v
            .wrapping_mul(10)
            .wrapping_add(s[i as usize].wrapping_sub(b'0') as u64);
        i = i.wrapping_add(1);
    }
    while i < n {
        let b: u8 = s[i as usize];
        if b == b'_' {
            if i.wrapping_add(1) >= n || !is_digit(s[i.wrapping_add(1) as usize]) {
                return Err(ValueFault::Underscore(i));
            }
            *has_under = true;
        } else if is_digit(b) {
            let digit: u64 = b.wrapping_sub(b'0') as u64;
            if v > DEC_MAX_DIV10 || (v == DEC_MAX_DIV10 && digit > 5) {
                *over = true;
            }
            v = v.wrapping_mul(10).wrapping_add(digit);
        } else {
            break;
        }
        i = i.wrapping_add(1);
    }
    *at = i;
    Ok(v)
}

pub(crate) const HEX_VAL: [u8; 256] = [
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 99, 99, 99, 99, 99, 99, 99, 10, 11, 12, 13, 14, 15, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 10,
    11, 12, 13, 14, 15, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

pub fn scan_mag_pow2(
    at: &mut u64,
    sb: &[u8],
    base: u64,
    shift: u64,
    over: &mut bool,
) -> Result<u64, ValueFault> {
    let n: u64 = sb.len() as u64;
    let max_pre: u64 = u64::MAX.wrapping_shr(shift as u32);
    let mut i: u64 = *at;
    let mut v: u64 = 0;
    let mut any: bool = false;
    while i < n {
        let b: u8 = sb[i as usize];
        let d: u64 = HEX_VAL[b as u64 as usize] as u64;
        if d < base {
            if v > max_pre {
                *over = true;
            } else {
                v = v.wrapping_shl(shift as u32) | d;
            }
            any = true;
            i = i.wrapping_add(1);
            continue;
        }
        if b == b'_' {
            if !any {
                return Err(ValueFault::InitialUnderscore(i));
            }
            if i.wrapping_add(1) >= n
                || HEX_VAL[sb[i.wrapping_add(1) as usize] as u64 as usize] as u64 >= base
            {
                return Err(ValueFault::Underscore(i));
            }
            i = i.wrapping_add(1);
            continue;
        }
        break;
    }
    *at = i;
    if !any {
        return Err(ValueFault::Digit(i));
    }
    Ok(v)
}

#[inline]
pub fn scan_frac_digits(at: &mut u64, s: &[u8], has_under: &mut bool) -> Result<(), ValueFault> {
    let n: u64 = s.len() as u64;
    let mut i: u64 = *at;
    if i >= n || !is_digit(s[i as usize]) {
        return Err(ValueFault::Digit(i));
    }
    i = i.wrapping_add(1);
    while i < n {
        let b: u8 = s[i as usize];
        if is_digit(b) {
            i = i.wrapping_add(1);
        } else if b == b'_' {
            if i.wrapping_add(1) >= n || !is_digit(s[i.wrapping_add(1) as usize]) {
                return Err(ValueFault::Underscore(i));
            }
            *has_under = true;
            i = i.wrapping_add(1);
        } else {
            break;
        }
    }
    *at = i;
    Ok(())
}

#[inline]
pub(crate) fn finish_int_i64(end: u64, mag: u64, neg: bool, over: bool) -> Result<i64, ValueFault> {
    let limit: u64 = if neg {
        9223372036854775808
    } else {
        9223372036854775807
    };
    if over || mag > limit {
        return Err(ValueFault::IntegerRange(end));
    }
    if neg {
        if mag == 9223372036854775808 {
            Ok(i64::MIN)
        } else {
            Ok(0 - mag as i64)
        }
    } else {
        Ok(mag as i64)
    }
}

pub fn scan_number(at: &mut u64, s: &[u8]) -> Result<ScalarToken, ValueFault> {
    let n: u64 = s.len() as u64;
    let start: u64 = *at;
    let first: u8 = s[start as usize];
    let neg: bool = first == b'-';
    let signed: bool = neg || first == b'+';
    let mut i: u64 = if signed { start.wrapping_add(1) } else { start };
    if i >= n {
        return Err(ValueFault::ExpectedNumber(i));
    }
    let c0: u8 = s[i as usize];
    if !signed && c0 == b'0' && i.wrapping_add(1) < n {
        let nx: u8 = s[i.wrapping_add(1) as usize];
        if nx == b'x' || nx == b'o' || nx == b'b' {
            i = i.wrapping_add(2);
            let mut over: bool = false;
            let base: u64 = if nx == b'x' {
                16
            } else if nx == b'o' {
                8
            } else {
                2
            };
            let shift: u64 = if nx == b'x' {
                4
            } else if nx == b'o' {
                3
            } else {
                1
            };
            let mag: u64 = scan_mag_pow2(&mut i, s, base, shift, &mut over)?;
            let value = finish_int_i64(i, mag, false, over)?;
            *at = i;
            return Ok(ScalarToken::Integer { value, raw: false });
        }
    }
    let mut mag: u64 = 0;
    let mut over: bool = false;
    let mut has_under: bool = false;
    if c0 == b'0' {
        i = i.wrapping_add(1);
        if i < n && (is_digit(s[i as usize]) || s[i as usize] == b'_') {
            return Err(ValueFault::LeadingZero(i));
        }
    } else {
        if !is_digit(c0) {
            return Err(ValueFault::InvalidNumber(i));
        }
        mag = scan_mag_dec(&mut i, s, &mut over, &mut has_under)?;
    }
    let mut is_float: bool = false;
    if i < n && s[i as usize] == b'.' {
        if i.wrapping_add(1) >= n || !is_digit(s[i.wrapping_add(1) as usize]) {
            return Err(ValueFault::DecimalPoint(i));
        }
        i = i.wrapping_add(1);
        is_float = true;
        scan_frac_digits(&mut i, s, &mut has_under)?;
    }
    if i < n && (s[i as usize] == b'e' || s[i as usize] == b'E') {
        is_float = true;
        i = i.wrapping_add(1);
        if i < n && (s[i as usize] == b'+' || s[i as usize] == b'-') {
            i = i.wrapping_add(1);
        }
        scan_frac_digits(&mut i, s, &mut has_under)?;
    }
    *at = i;
    if is_float {
        return Ok(ScalarToken::Decimal(has_under));
    }
    let value = finish_int_i64(i, mag, neg, over)?;
    let raw = !has_under && (!signed || (neg && c0 != b'0'));
    Ok(ScalarToken::Integer { value, raw })
}

pub fn capture_time_src(
    s: &[u8],
    src: &str,
    start: u64,
    end: u64,
    insert_at: u64,
    mode: Mode,
) -> Result<Str, Error> {
    if matches!(mode, Mode::Check) {
        return Ok(Str::new());
    }
    if insert_at == 0 {
        return slice_or_decode(s, src, start, end);
    }
    let mut out = Bytes::with_capacity((end - start + 3) as usize);
    push_time(&mut out, s, start, end, insert_at);
    decode_bytes_owned(out)
}

#[inline(always)]
pub fn push_time(out: &mut Bytes, s: &[u8], start: u64, end: u64, insert_at: u64) {
    if insert_at == 0 {
        push_slice_fast(out, s, start, end.wrapping_sub(start));
    } else {
        push_slice_fast(out, s, start, insert_at.wrapping_sub(start));
        rt::push_bytes(out, ":00".as_bytes());
        push_slice_fast(out, s, insert_at, end.wrapping_sub(insert_at));
    }
}

pub fn scan_float_value(
    s: &[u8],
    start: u64,
    end: u64,
    has_under: bool,
) -> Result<f64, ValueFault> {
    Ok(
        match 'try_7: {
            Ok(if has_under {
                let clean = strip_underscores(s, start, end);
                match rt::num::parse_f64_bytes(&clean) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }
            } else {
                match rt::num::parse_f64_bytes(&s[start as usize..end as usize]) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }
            })
        } {
            Ok(v) => v,
            Err(Malformed { .. }) => return Err(ValueFault::Float(end)),
        },
    )
}

#[inline]
pub(crate) fn emit_float_parsed(x: f64, tagged: bool, out: &mut Bytes) {
    if x.is_nan() {
        if tagged {
            rt::push_bytes(out, b"{\"type\":\"float\",\"value\":\"nan\"}");
        } else {
            rt::push_bytes(out, b"\"nan\"");
        }
        return;
    }
    if x == 1.0 / 0.0 || x == -1.0 / 0.0 {
        let lbl: &[u8] = if x < 0.0 { &b"-inf"[..] } else { &b"inf"[..] };
        if tagged {
            emit_tagged_val(out, TAG_FLT_PFX, lbl);
        } else {
            emit_quoted_span(out, lbl, false);
        }
        return;
    }
    let mut fs: Str = Str::new();
    rt::text::push_f64_shortest(&mut fs, x);
    if tagged {
        emit_tagged_val(out, TAG_FLT_PFX, fs.as_bytes());
    } else {
        rt::push_bytes(out, fs.as_bytes());
    }
}

#[inline(always)]
pub(crate) fn emit_quoted_span(out: &mut Bytes, inner: &[u8], tagged: bool) {
    let extra: u64 = if tagged {
        TAG_STR_PFX.len() as u64 + 3
    } else {
        2
    };
    let _ = write_spare(out, inner.len() as u64 + extra, |w: &mut SpareWriter| {
        if tagged {
            w.push_bytes(TAG_STR_PFX);
        }
        w.push_bytes(b"\"");
        w.push_bytes(inner);
        if tagged {
            w.push_bytes(b"\"}");
        } else {
            w.push_bytes(b"\"");
        }
    });
}

#[inline(always)]
pub(crate) fn emit_time_span(
    kind: DateKind,
    s: &[u8],
    start: u64,
    end: u64,
    insert_at: u64,
    tagged: bool,
    out: &mut Bytes,
) {
    if !tagged && insert_at == 0 {
        emit_quoted_span(out, &s[start as usize..end as usize], false);
        return;
    }
    let pfx: &[u8] = if !tagged {
        &b"\""[..]
    } else {
        &(match kind {
            DateKind::OffsetDateTime => &b"{\"type\":\"datetime\",\"value\":\""[..],
            DateKind::LocalDateTime => &b"{\"type\":\"datetime-local\",\"value\":\""[..],
            DateKind::LocalDate => &b"{\"type\":\"date-local\",\"value\":\""[..],
            DateKind::LocalTime => &b"{\"type\":\"time-local\",\"value\":\""[..],
        })[..]
    };
    bytes_reserve(
        out,
        (pfx.len() as u64)
            .wrapping_add(end.wrapping_sub(start))
            .wrapping_add(6),
    );
    rt::push_bytes(out, pfx);
    push_time(out, s, start, end, insert_at);
    if tagged {
        rt::push_bytes(out, b"\"}");
    } else {
        rt::push_byte(out, b'"');
    }
}

#[inline]
pub fn emit_scalar(
    token: ScalarToken,
    s: &[u8],
    start: u64,
    end: u64,
    tagged: bool,
    out: &mut Bytes,
) -> Result<(), ValueFault> {
    match token {
        ScalarToken::Bool(b) => {
            if tagged {
                rt::push_bytes(out, if b { TAG_TRUE } else { TAG_FALSE });
                Ok(())
            } else if b {
                rt::push_bytes(out, &0x65757274u32.to_le_bytes());
                Ok(())
            } else {
                rt::push_bytes(out, "false".as_bytes());
                Ok(())
            }
        }
        ScalarToken::Integer { value, raw } => {
            if tagged {
                if raw {
                    emit_tagged_val(out, TAG_INT_PFX, &s[start as usize..end as usize]);
                    Ok(())
                } else {
                    rt::push_bytes(out, TAG_INT_PFX);
                    rt::bytes::bytes_::push_i64(out, value);
                    rt::push_bytes(out, b"\"}");
                    Ok(())
                }
            } else if raw {
                push_slice_fast(out, s, start, end.wrapping_sub(start));
                Ok(())
            } else {
                rt::bytes::bytes_::push_i64(out, value);
                Ok(())
            }
        }
        ScalarToken::Special(x) => {
            emit_float_parsed(x, tagged, out);
            Ok(())
        }
        ScalarToken::Decimal(underscores) => {
            emit_float_parsed(scan_float_value(s, start, end, underscores)?, tagged, out);
            Ok(())
        }
        ScalarToken::Time { kind, insert_at } => {
            emit_time_span(kind, s, start, end, insert_at, tagged, out);
            Ok(())
        }
    }
}
