//! Strings, keys, numbers and dates, in text whose line endings are LF.
use crate::json;
use crate::out::put;
use crate::simd::{self, Stops};
use crate::text::{Fault, Spec, bare_end, fault, is_bare, skip_ws, stop};
use heme_simd::{M8, Raw, U8};
use std::borrow::Cow;

/// One key or string, borrowed when it holds no escape. Returns the text and its end.
pub type Text<'a> = (Cow<'a, str>, usize);

pub fn key<'a>(src: &'a str, at: usize, spec: Spec) -> Result<Text<'a>, Fault> {
    let s = src.as_bytes();
    match s.get(at) {
        None => fault(at, "expected a key"),
        Some(c) if is_bare(*c) => {
            let end = bare_end(s, at);
            Ok((src[at..end].into(), end))
        }
        Some(b'"' | b'\'') => string(src, at, false, spec),
        Some(_) => fault(at, "invalid character at the start of a key"),
    }
}

/// The string value at `at`, which may span lines.
pub fn string_value<'a>(src: &'a str, at: usize, spec: Spec) -> Result<Text<'a>, Fault> {
    let s = src.as_bytes();
    let multiline = s[at..].starts_with(&[s[at]; 3]);
    string(src, at, multiline, spec)
}

fn string<'a>(src: &'a str, at: usize, multiline: bool, spec: Spec) -> Result<Text<'a>, Fault> {
    let s = src.as_bytes();
    let quote = s[at];
    let other = if quote == b'"' { b'\\' } else { quote };
    let width = if multiline { 3 } else { 1 };
    let mut i = at + width;
    if multiline && s.get(i) == Some(&b'\n') {
        i += 1;
    }
    // Text up to `run` is already in `out`, unless nothing had to be changed so far.
    let mut run = i;
    let mut out: Option<String> = None;
    loop {
        i = stop(s, i, quote, other);
        let Some(&c) = s.get(i) else {
            return fault(s.len(), "unterminated string");
        };
        if c == quote {
            let mut end = i + 1;
            if multiline {
                // Up to two quotes may stand right before the closing three.
                while end < s.len() && end < i + 5 && s[end] == quote {
                    end += 1;
                }
                if end - i < 3 {
                    i = end;
                    continue;
                }
            }
            let last = &src[run..end - width];
            let text = match out {
                Some(o) => Cow::Owned(o + last),
                None => Cow::Borrowed(last),
            };
            return Ok((text, end));
        }
        if c == b'\\' {
            let o = out.get_or_insert_default();
            o.push_str(&src[run..i]);
            i = escape(s, i + 1, multiline, spec, o)?;
            run = i;
        } else if c == b'\t' || (multiline && c == b'\n') {
            i += 1;
        } else {
            return fault(i, "control character in a string");
        }
    }
}

/// Decodes the escape whose backslash is right before `at` and returns its end.
fn escape(
    s: &[u8],
    at: usize,
    multiline: bool,
    spec: Spec,
    out: &mut String,
) -> Result<usize, Fault> {
    let Some(&c) = s.get(at) else {
        return fault(at, "unterminated escape");
    };
    if multiline && matches!(c, b' ' | b'\t' | b'\n') {
        let mut i = skip_ws(s, at);
        if s.get(i) != Some(&b'\n') {
            return fault(i, "a line-ending backslash must end its line");
        }
        while matches!(s.get(i), Some(b' ' | b'\t' | b'\n')) {
            i += 1;
        }
        return Ok(i);
    }
    let digits = match c {
        b'b' => return push(out, '\u{8}', at),
        b't' => return push(out, '\t', at),
        b'n' => return push(out, '\n', at),
        b'f' => return push(out, '\u{c}', at),
        b'r' => return push(out, '\r', at),
        b'"' | b'\\' => return push(out, c as char, at),
        b'e' if spec == Spec::V1_1 => return push(out, '\u{1b}', at),
        b'x' if spec == Spec::V1_1 => 2,
        b'u' => 4,
        b'U' => 8,
        _ => return fault(at, "invalid escape in a string"),
    };
    let start = at + 1;
    let mut v = 0u64;
    for i in start..start + digits {
        match s.get(i).and_then(|c| (*c as char).to_digit(16)) {
            Some(d) => v = v << 4 | u64::from(d),
            None => return fault(i, "expected a hexadecimal digit in an escape"),
        }
    }
    match u32::try_from(v).ok().and_then(char::from_u32) {
        Some(c) => push(out, c, start + digits - 1),
        None => fault(start, "escape is not a Unicode scalar value"),
    }
}

fn push(out: &mut String, c: char, at: usize) -> Result<usize, Fault> {
    out.push(c);
    Ok(at + 1)
}

/// The end of the plain basic string at `at`: one line without escapes. Zero for any other.
#[inline(always)]
pub fn plain_basic_end(s: &[u8], at: usize) -> usize {
    plain_end(s, at, b'"', b'\\')
}

/// The same for a literal string.
#[inline(always)]
pub fn plain_literal_end(s: &[u8], at: usize) -> usize {
    plain_end(s, at, b'\'', b'\'')
}

#[inline(always)]
fn plain_end(s: &[u8], at: usize, quote: u8, other: u8) -> usize {
    let body = at + 1;
    let end = stop(s, body, quote, other);
    if s.get(end) != Some(&quote) || (end == body && s.get(end + 1) == Some(&quote)) {
        return 0;
    }
    end + 1
}

/// The end of a basic string on one line whose escapes mean the same in JSON, or zero.
#[inline]
pub fn json_basic_end(s: &[u8], at: usize) -> usize {
    if s[at..].starts_with(b"\"\"\"") {
        return 0;
    }
    let mut i = at + 1;
    loop {
        i = stop(s, i, b'"', b'\\');
        match s.get(i) {
            Some(b'"') => return i + 1,
            Some(b'\\') => match s.get(i + 1) {
                Some(b'"' | b'\\' | b'n' | b't' | b'r' | b'b' | b'f') => i += 2,
                _ => return 0,
            },
            _ => return 0,
        }
    }
}

/// Copies the string at `at` to `out` as JSON in one pass and returns its end. On an error,
/// which is left to the exact parser to describe, `out` may hold a part of the string.
pub fn string_to_json(
    s: &[u8],
    at: usize,
    spec: Spec,
    tagged: bool,
    out: &mut Vec<u8>,
) -> Option<usize> {
    let quote = s[at];
    let basic = quote == b'"';
    let multiline = s[at..].starts_with(&[quote; 3]);
    let mut i = at + if multiline { 3 } else { 1 };
    if multiline && s.get(i) == Some(&b'\n') {
        i += 1;
    }
    if tagged {
        put(out, json::TAG_STRING);
    }
    out.push(b'"');
    loop {
        let j = if basic {
            stop(s, i, b'"', b'\\')
        } else {
            literal_stop(s, i)
        };
        let c = *s.get(j)?;
        put(out, &s[i..j]);
        i = j + 1;
        if c == quote {
            if multiline {
                let run = s[j..].iter().take(5).take_while(|c| **c == quote).count();
                i = j + run;
                let inside = if run < 3 { run } else { run - 3 };
                for _ in 0..inside {
                    put(out, if basic { b"\\\"" } else { b"'" });
                }
                if run < 3 {
                    continue;
                }
            }
            put(out, if tagged { b"\"}" } else { b"\"" });
            return Some(i);
        }
        match c {
            b'\n' if multiline => put(out, b"\\n"),
            b'\t' => put(out, b"\\t"),
            b'"' => put(out, b"\\\""),
            b'\\' if !basic => put(out, b"\\\\"),
            b'\\' => match *s.get(i)? {
                e @ (b'n' | b't' | b'r' | b'b' | b'f' | b'"' | b'\\') => {
                    put(out, &[b'\\', e]);
                    i += 1;
                }
                _ => {
                    let mut text = String::new();
                    i = escape(s, i, multiline, spec, &mut text).ok()?;
                    json::escaped(out, text.as_bytes());
                }
            },
            _ => return None,
        }
    }
}

/// What JSON writes differently in a literal string, or what ends it.
struct LiteralStop;

impl Stops for LiteralStop {
    #[inline(always)]
    fn lanes<R: Raw>(&self, v: U8<R>) -> M8<R> {
        v.eq(b'\'') | v.eq(b'"') | v.eq(b'\\') | v.lt(0x20) | v.eq(0x7f)
    }
    #[inline(always)]
    fn one(&self, b: u8) -> bool {
        b < 0x20 || matches!(b, 0x7f | b'\'' | b'"' | b'\\')
    }
}

/// The first byte of a literal string that JSON writes differently or that ends it.
#[inline]
fn literal_stop(s: &[u8], at: usize) -> usize {
    simd::find(s, at, LiteralStop)
}

/// Which RFC 3339 shape a date or time has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Offset,
    LocalDateTime,
    LocalDate,
    LocalTime,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scalar {
    Bool(bool),
    Int(i64),
    /// Infinity or NaN.
    Special(f64),
    /// A float left to convert; the flag says whether it holds underscores.
    Decimal(bool),
    /// `seconds_at` is where omitted seconds belong, or zero.
    Time {
        kind: Kind,
        seconds_at: usize,
    },
}

/// Scans the value at `at` that is not a string, an array or an inline table.
pub fn scalar(s: &[u8], at: usize, spec: Spec) -> Result<(Scalar, usize), Fault> {
    let c = s[at];
    if c.is_ascii_digit() {
        let digits =
            |r: std::ops::Range<usize>| s.get(r).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
        if s.get(at + 4) == Some(&b'-') && digits(at..at + 4) {
            return date(s, at, spec);
        }
        if starts_time(s, at, spec) {
            let t = time(s, at, spec)?;
            let kind = Kind::LocalTime;
            let seconds_at = t.seconds_at;
            return Ok((Scalar::Time { kind, seconds_at }, t.end));
        }
        return number(s, at);
    }
    if s[at..].starts_with(b"true") {
        return Ok((Scalar::Bool(true), at + 4));
    }
    if s[at..].starts_with(b"false") {
        return Ok((Scalar::Bool(false), at + 5));
    }
    let signed = matches!(c, b'+' | b'-');
    let word = at + usize::from(signed);
    if s[word..].starts_with(b"inf") {
        let x = if c == b'-' {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        return Ok((Scalar::Special(x), word + 3));
    }
    if s[word..].starts_with(b"nan") {
        return Ok((Scalar::Special(f64::NAN), word + 3));
    }
    if signed {
        return number(s, at);
    }
    fault(at, "expected a value")
}

fn starts_time(s: &[u8], at: usize, spec: Spec) -> bool {
    let Some(t) = s.get(at..at + 5) else {
        return false;
    };
    let digits = [0, 1, 3, 4].iter().all(|i| t[*i].is_ascii_digit());
    digits && t[2] == b':' && (spec == Spec::V1_1 || s.get(at + 5) == Some(&b':'))
}

fn two(s: &[u8], at: usize) -> Result<u32, Fault> {
    let mut v = 0;
    for i in at..at + 2 {
        match s.get(i) {
            Some(d) if d.is_ascii_digit() => v = v * 10 + u32::from(d - b'0'),
            _ => return fault(i, "expected a decimal digit in a date or time"),
        }
    }
    Ok(v)
}

/// Two digits no greater than `max`, else an error at them.
fn two_within(s: &[u8], at: usize, max: u32, msg: &'static str) -> Result<u32, Fault> {
    let v = two(s, at)?;
    if v > max { fault(at, msg) } else { Ok(v) }
}

fn expect(s: &[u8], at: usize, c: u8, msg: &'static str) -> Result<(), Fault> {
    if s.get(at) == Some(&c) {
        Ok(())
    } else {
        fault(at, msg)
    }
}

fn digits_end(s: &[u8], mut at: usize) -> usize {
    while s.get(at).is_some_and(u8::is_ascii_digit) {
        at += 1;
    }
    at
}

pub struct Time {
    pub end: usize,
    pub seconds_at: usize,
    /// The minute of the day of a leap second.
    leap: Option<i32>,
}

pub fn time(s: &[u8], at: usize, spec: Spec) -> Result<Time, Fault> {
    let hour = two_within(s, at, 23, "hour must be in 00..23")?;
    expect(s, at + 2, b':', "expected ':' in a time")?;
    let minute = two_within(s, at + 3, 59, "minute must be in 00..59")?;
    let mut end = at + 5;
    if s.get(end) != Some(&b':') {
        if spec == Spec::V1_0 {
            return fault(end, "expected ':' before seconds");
        }
        if s.get(end) == Some(&b'.') {
            return fault(end, "fractional seconds require seconds");
        }
        return Ok(Time {
            end,
            seconds_at: end,
            leap: None,
        });
    }
    let second = two_within(s, end + 1, 60, "second must be in 00..60")?;
    end += 3;
    if s.get(end) == Some(&b'.') {
        let digits = digits_end(s, end + 1);
        if digits == end + 1 {
            return fault(digits, "expected a digit after the decimal point");
        }
        end = digits;
    }
    Ok(Time {
        end,
        seconds_at: 0,
        leap: (second == 60).then_some((hour * 60 + minute) as i32),
    })
}

fn month_days(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Minutes east of UTC and the end of the offset, if there is one.
fn offset(s: &[u8], at: usize) -> Result<Option<(i32, usize)>, Fault> {
    let sign = match s.get(at) {
        Some(b'Z' | b'z') => return Ok(Some((0, at + 1))),
        Some(b'+') => 1,
        Some(b'-') => -1,
        _ => return Ok(None),
    };
    let hour = two_within(s, at + 1, 23, "offset hour must be in 00..23")?;
    expect(s, at + 3, b':', "expected ':' in a time offset")?;
    let minute = two_within(s, at + 4, 59, "offset minute must be in 00..59")?;
    Ok(Some((sign * (hour * 60 + minute) as i32, at + 6)))
}

pub fn date(s: &[u8], at: usize, spec: Spec) -> Result<(Scalar, usize), Fault> {
    let year = two(s, at)? * 100 + two(s, at + 2)?;
    expect(s, at + 4, b'-', "expected '-' in a date")?;
    let month = two(s, at + 5)?;
    if !(1..=12).contains(&month) {
        return fault(at + 5, "month must be in 01..12");
    }
    expect(s, at + 7, b'-', "expected '-' in a date")?;
    let day = two(s, at + 8)?;
    let last = month_days(year, month);
    if !(1..=last).contains(&day) {
        return fault(at + 8, "day is out of range for this month");
    }
    let end = at + 10;
    let with_time = match s.get(end) {
        Some(b'T' | b't') => true,
        Some(b' ') => starts_time(s, end + 1, spec),
        _ => false,
    };
    if !with_time {
        let kind = Kind::LocalDate;
        return Ok((
            Scalar::Time {
                kind,
                seconds_at: 0,
            },
            end,
        ));
    }
    let t = time(s, end + 1, spec)?;
    let east = offset(s, t.end)?;
    if let Some(minute) = t.leap {
        // A leap second ends a UTC month; without an offset any time zone is possible.
        let fits = match east {
            None => day == last || day == 1,
            Some((east, _)) => {
                let utc = minute - east;
                (day == last && utc == 1439) || (day == 1 && utc == -1)
            }
        };
        if !fits {
            return fault(end + 7, "a leap second must end a UTC month");
        }
    }
    let kind = match east {
        Some(_) => Kind::Offset,
        None => Kind::LocalDateTime,
    };
    let seconds_at = t.seconds_at;
    let end = east.map_or(t.end, |e| e.1);
    Ok((Scalar::Time { kind, seconds_at }, end))
}

const UNDERSCORE: &str = "an underscore must sit between digits";

/// Digits of `radix` with underscores between them: the value (or `None` when it is too large),
/// whether there were underscores, and the end.
pub fn magnitude(s: &[u8], at: usize, radix: u32) -> Result<(Option<u64>, bool, usize), Fault> {
    let digit = |i: usize| s.get(i).and_then(|c| (*c as char).to_digit(radix));
    let mut v = Some(0u64);
    let mut under = false;
    let mut i = at;
    loop {
        if let Some(d) = digit(i) {
            v = v
                .and_then(|v| v.checked_mul(radix.into()))
                .and_then(|v| v.checked_add(d.into()));
        } else if s.get(i) == Some(&b'_') && i > at {
            if digit(i + 1).is_none() {
                return fault(i, UNDERSCORE);
            }
            under = true;
        } else {
            return Ok((v, under, i));
        }
        i += 1;
    }
}

/// Digits after a decimal point or an exponent.
fn more_digits(s: &[u8], at: usize, under: &mut bool) -> Result<usize, Fault> {
    if !s.get(at).is_some_and(u8::is_ascii_digit) {
        return fault(at, "expected a digit");
    }
    let mut i = at;
    loop {
        i = digits_end(s, i);
        if s.get(i) != Some(&b'_') {
            return Ok(i);
        }
        if !s.get(i + 1).is_some_and(u8::is_ascii_digit) {
            return fault(i, UNDERSCORE);
        }
        *under = true;
        i += 1;
    }
}

const RANGE: &str = "integer out of range for i64";

fn number(s: &[u8], at: usize) -> Result<(Scalar, usize), Fault> {
    let negative = s[at] == b'-';
    let signed = negative || s[at] == b'+';
    let mut i = at + usize::from(signed);
    let Some(&first) = s.get(i) else {
        return fault(i, "expected a number");
    };
    let radix = match s.get(i + 1) {
        Some(b'x') => 16,
        Some(b'o') => 8,
        Some(b'b') => 2,
        _ => 0,
    };
    if !signed && first == b'0' && radix > 0 {
        i += 2;
        let (v, _, end) = magnitude(s, i, radix)?;
        if end == i {
            let msg = match s.get(i) {
                Some(b'_') => "an underscore cannot start a number",
                _ => "expected a digit",
            };
            return fault(i, msg);
        }
        return match v.and_then(|v| i64::try_from(v).ok()) {
            Some(v) => Ok((Scalar::Int(v), end)),
            None => fault(end, RANGE),
        };
    }
    let (mut v, mut under) = (Some(0), false);
    if first == b'0' {
        i += 1;
        if s.get(i).is_some_and(|c| c.is_ascii_digit() || *c == b'_') {
            return fault(i, "a decimal integer cannot have a leading zero");
        }
    } else if first.is_ascii_digit() {
        (v, under, i) = magnitude(s, i, 10)?;
    } else {
        return fault(i, "invalid number");
    }
    let mut float = false;
    if s.get(i) == Some(&b'.') {
        if !s.get(i + 1).is_some_and(u8::is_ascii_digit) {
            return fault(i, "a decimal point must be followed by a digit");
        }
        float = true;
        i = more_digits(s, i + 1, &mut under)?;
    }
    if matches!(s.get(i), Some(b'e' | b'E')) {
        float = true;
        i += 1;
        if matches!(s.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        i = more_digits(s, i, &mut under)?;
    }
    if float {
        return Ok((Scalar::Decimal(under), i));
    }
    let v = v.map(|v| if negative { -i128::from(v) } else { v.into() });
    match v.and_then(|v| i64::try_from(v).ok()) {
        Some(v) => Ok((Scalar::Int(v), i)),
        None => fault(i, RANGE),
    }
}

/// The value of the float written as `text`.
pub fn float(text: &str, underscores: bool) -> f64 {
    let parsed = if underscores {
        text.replace('_', "").parse()
    } else {
        text.parse()
    };
    parsed.expect("a scanned float is valid for Rust too")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, spec: Spec) -> Result<(Scalar, usize), (usize, &'static str)> {
        scalar(text.as_bytes(), 0, spec).map_err(|f| (f.at, f.msg))
    }

    #[test]
    fn integers_cover_the_whole_range() {
        let int = |t: &str| at(t, Spec::V1_1).map(|s| s.0);
        assert_eq!(int("-9223372036854775808"), Ok(Scalar::Int(i64::MIN)));
        assert_eq!(int("9223372036854775807"), Ok(Scalar::Int(i64::MAX)));
        assert_eq!(int("9223372036854775808"), Err((19, RANGE)));
        assert_eq!(int("0x7fff_ffff_ffff_ffff"), Ok(Scalar::Int(i64::MAX)));
        assert_eq!(int("0b1111_0000"), Ok(Scalar::Int(240)));
        assert_eq!(int("1__0"), Err((1, UNDERSCORE)));
        assert_eq!(int("0x_1").unwrap_err().0, 2);
    }

    #[test]
    fn leap_seconds_end_a_utc_month() {
        for (text, ok) in [
            ("2016-12-31T23:59:60Z", true),
            ("2017-01-01T00:59:60+01:00", true),
            ("2017-01-01T08:59:60+09:00", true),
            ("2016-12-31T23:59:60", true),
            ("2016-12-30T23:59:60", false),
            ("2017-01-01T00:58:60+01:00", false),
            ("23:59:60", true),
        ] {
            assert_eq!(at(text, Spec::V1_1).is_ok(), ok, "{text}");
        }
    }

    #[test]
    fn seconds_may_only_be_omitted_since_1_1() {
        let t = Scalar::Time {
            kind: Kind::LocalTime,
            seconds_at: 5,
        };
        assert_eq!(at("07:32", Spec::V1_1), Ok((t, 5)));
        assert!(at("07:32", Spec::V1_0).is_err());
    }
}
