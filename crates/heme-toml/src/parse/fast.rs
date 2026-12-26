//! Scanners for values that need no diagnostics (`parse/value/fast.blood`, `scalar.blood`).
//!
//! Checking and writing JSON share one walk. `None` means that the exact parser has to look at the
//! value: the position and the output are then meaningless, and the caller restores them.
use super::tree::{Doc, Field, Focus, INLINE_FALSE, INLINE_FLOAT, INLINE_INT, INLINE_TRUE, Key};
use super::tree::{Probe, ROOT, Tag, write_safe_key};
use super::value::{array_next, inline_rest, inline_separator, inline_start, value};
use super::{MAX_DEPTH, Mode, Outcome, Source};
use crate::json::{self, find_escape};
use crate::lex::{
    Kind, Scalar, date, float, json_basic_end, magnitude, plain_basic_end, plain_literal_end,
    scalar, string_to_json, time,
};
use crate::out::{put, put_all};
use crate::text::{bare_end, is_bare, skip_ws};

/// Scans the value at `at` and says whether it is an array or a table.
#[inline]
pub fn scan(
    src: Source,
    at: &mut usize,
    depth: usize,
    mode: Mode,
    out: &mut Vec<u8>,
) -> Outcome<bool> {
    let (start, saved) = (*at, out.len());
    if let Some(composite) = scan_value(src, at, depth, mode, out) {
        return Ok(composite);
    }
    *at = start;
    out.truncate(saved);
    scan_exact(src, at, depth, mode, out)
}

/// The same through the exact parser.
#[cold]
pub fn scan_exact(
    src: Source,
    at: &mut usize,
    depth: usize,
    mode: Mode,
    out: &mut Vec<u8>,
) -> Outcome<bool> {
    let v = value(src, at, mode != Mode::Check, depth)?;
    if mode != Mode::Check {
        json::write(out, &v, mode == Mode::Tagged);
    }
    Ok(v.is_composite())
}

#[inline(always)]
fn has_word(s: &[u8], at: usize, word: &[u8]) -> bool {
    s[at..].starts_with(word)
}

fn is_digit(s: &[u8], at: usize) -> bool {
    s.get(at).is_some_and(u8::is_ascii_digit)
}

#[inline(always)]
fn digits_end(s: &[u8], mut at: usize) -> usize {
    while is_digit(s, at) {
        at += 1;
    }
    at
}

pub fn scan_value(
    src: Source,
    at: &mut usize,
    depth: usize,
    mode: Mode,
    out: &mut Vec<u8>,
) -> Option<bool> {
    if depth > MAX_DEPTH {
        return None;
    }
    let (s, i) = (src.s, *at);
    let tagged = mode == Mode::Tagged;
    let emit = mode != Mode::Check;
    match *s.get(i)? {
        b'[' => return scan_array(src, at, depth, mode, out).map(|()| true),
        b'{' => return scan_inline(src, at, depth, mode, out).map(|()| true),
        b'"' => {
            let plain = plain_basic_end(s, i);
            let end = if plain > 0 {
                plain
            } else {
                json_basic_end(s, i)
            };
            if end > 0 {
                if emit {
                    json::quoted(out, &s[i..end], tagged);
                }
                *at = end;
            } else {
                *at = long_string(src, i, mode, out)?;
            }
        }
        b'\'' => {
            let end = plain_literal_end(s, i);
            if end > 0 {
                if emit {
                    if tagged {
                        put(out, json::TAG_STRING);
                    }
                    json::string(out, &s[i + 1..end - 1]);
                    if tagged {
                        out.push(b'}');
                    }
                }
                *at = end;
            } else {
                *at = long_string(src, i, mode, out)?;
            }
        }
        b't' if has_word(s, i, b"true") => {
            if emit {
                json::boolean(out, true, tagged);
            }
            *at = i + 4;
        }
        b'f' if has_word(s, i, b"false") => {
            if emit {
                json::boolean(out, false, tagged);
            }
            *at = i + 5;
        }
        c => {
            let digits = i + usize::from(c == b'-');
            let end = if is_digit(s, digits) {
                scan_number(src, i, digits, mode, out)?
            } else {
                None
            };
            *at = match end {
                Some(end) => end,
                None => any_scalar(src, i, mode, out)?,
            };
        }
    }
    Some(false)
}

/// A string on several lines or with escapes that JSON does not have.
fn long_string(src: Source, at: usize, mode: Mode, out: &mut Vec<u8>) -> Option<usize> {
    if mode != Mode::Check {
        return string_to_json(src.s, at, src.spec, mode == Mode::Tagged, out);
    }
    let text = crate::lex::string_value(src.text, at, src.spec);
    text.ok().map(|t| t.1)
}

fn any_scalar(src: Source, at: usize, mode: Mode, out: &mut Vec<u8>) -> Option<usize> {
    let (token, end) = scalar(src.s, at, src.spec).ok()?;
    if mode == Mode::Check {
        return Some(end);
    }
    let tagged = mode == Mode::Tagged;
    match token {
        Scalar::Bool(b) => json::boolean(out, b, tagged),
        Scalar::Int(v) => json::integer(out, v, tagged),
        Scalar::Special(x) => json::float(out, x, tagged),
        Scalar::Decimal(under) => json::float(out, float(&src.text[at..end], under), tagged),
        Scalar::Time { kind, seconds_at } => {
            write_time(src.s, (at, end), seconds_at, kind, tagged, out);
        }
    }
    Some(end)
}

fn write_time(
    s: &[u8],
    (at, end): (usize, usize),
    seconds_at: usize,
    kind: Kind,
    tagged: bool,
    out: &mut Vec<u8>,
) {
    json::time(
        out,
        &s[at..end],
        seconds_at.saturating_sub(at),
        kind,
        tagged,
    );
}

/// If a decimal with up to 15 digits is spelled like the shortest form of its value but for
/// trailing zeros, the end without them. `point` is where the fraction starts.
#[inline(always)]
fn short_float_end(s: &[u8], whole: usize, point: usize, end: usize) -> Option<usize> {
    let whole_len = point - 1 - whole;
    if whole_len + end - point > 15 {
        return None;
    }
    let mut trim = end;
    while trim > point + 1 && s[trim - 1] == b'0' {
        trim -= 1;
    }
    if s[whole] == b'0' && s[trim - 1] != b'0' {
        // Below 1e-4 the shortest form has an exponent.
        let zeros = s[point..trim].iter().take_while(|b| **b == b'0').count();
        if zeros > 3 {
            return None;
        }
    }
    Some(trim)
}

/// A number or date whose digits start at `digits`. `Some(None)` leaves it to the general scanner.
fn scan_number(
    src: Source,
    i: usize,
    digits: usize,
    mode: Mode,
    out: &mut Vec<u8>,
) -> Option<Option<usize>> {
    let s = src.s;
    let negative = digits > i;
    let (emit, tagged) = (mode != Mode::Check, mode == Mode::Tagged);
    let first = s[digits];
    let j = if first == b'0' {
        digits + 1
    } else {
        digits_end(s, digits)
    };
    let len = j - digits;
    let next = s.get(j).copied().unwrap_or(b'\n');
    let plain = |out: &mut Vec<u8>, end: usize| {
        let text = &s[i..end];
        if tagged {
            put_all(out, [json::TAG_FLOAT, text, b"\"}"]);
        } else {
            put(out, text);
        }
    };
    match next {
        b'.' => {
            let point = j + 1;
            let k = digits_end(s, point);
            if k == point {
                return Some(None);
            }
            match s.get(k) {
                Some(b'_' | b'.' | b'-' | b':') => return Some(None),
                Some(b'e' | b'E') => {}
                _ => {
                    if emit {
                        match short_float_end(s, digits, point, k) {
                            Some(end) => plain(out, end),
                            None => json::float(out, float(&src.text[i..k], false), tagged),
                        }
                    }
                    return Some(Some(k));
                }
            }
            let mut e = k + 1;
            let sign = s.get(e).copied().filter(|b| matches!(b, b'-' | b'+'));
            e += usize::from(sign.is_some());
            let end = digits_end(s, e);
            if end == e || matches!(s.get(end), Some(b'_' | b'.' | b'-' | b':' | b'e' | b'E')) {
                return Some(None);
            }
            if emit {
                let exponent = s[e..end].iter().fold(0usize, |v, d| {
                    v.saturating_mul(10).saturating_add(usize::from(d - b'0'))
                });
                // Spelled like the shortest form: `d.ddde-NN`.
                let shortest = len == 1
                    && first != b'0'
                    && 1 + k - point <= 15
                    && s[k - 1] != b'0'
                    && s[k] == b'e'
                    && s[e] != b'0'
                    && match sign {
                        None => (16..=300).contains(&exponent),
                        Some(b'-') => (5..=300).contains(&exponent),
                        Some(_) => false,
                    };
                if shortest {
                    plain(out, end);
                } else {
                    json::float(out, float(&src.text[i..end], false), tagged);
                }
            }
            Some(Some(end))
        }
        b'-' if !negative && len == 4 => {
            let (Scalar::Time { kind, seconds_at }, end) = date(s, i, src.spec).ok()? else {
                return None;
            };
            if emit {
                write_time(s, (i, end), seconds_at, kind, tagged, out);
            }
            Some(Some(end))
        }
        b':' if !negative && len == 2 => {
            let t = time(s, i, src.spec).ok()?;
            if emit {
                write_time(s, (i, t.end), t.seconds_at, Kind::LocalTime, tagged, out);
            }
            Some(Some(t.end))
        }
        b'x' | b'o' | b'b' if !negative && first == b'0' && len == 1 => Some(None),
        b'-' | b':' | b'_' | b'e' | b'E' => Some(None),
        b'0'..=b'9' => Some(None),
        _ if (first == b'0' && negative) || len > 18 => Some(None),
        _ => {
            if emit {
                let text = &s[i..j];
                if tagged {
                    put_all(out, [json::TAG_INTEGER, text, b"\"}"]);
                } else {
                    put(out, text);
                }
            }
            Some(Some(j))
        }
    }
}

/// A plain decimal integer or a float in its shortest form but for trailing zeros.
pub struct Plain {
    /// The end in the source, where the caller checks what follows.
    pub end: usize,
    /// The end of what to write.
    pub written: usize,
    pub float: bool,
}

#[inline(always)]
pub fn plain_number(s: &[u8], i: usize) -> Option<Plain> {
    let digits = i + usize::from(s[i] == b'-');
    if !is_digit(s, digits) {
        return None;
    }
    let zero = s[digits] == b'0';
    let j = if zero {
        digits + 1
    } else {
        digits_end(s, digits)
    };
    if s.get(j) == Some(&b'.') {
        let point = j + 1;
        let end = digits_end(s, point);
        if end == point {
            return None;
        }
        let written = short_float_end(s, digits, point, end)?;
        return Some(Plain {
            end,
            written,
            float: true,
        });
    }
    if (zero && digits > i) || j - digits > 18 {
        return None;
    }
    Some(Plain {
        end: j,
        written: j,
        float: false,
    })
}

/// Whether an array element that was scanned without a full check really ends at `at`.
#[inline(always)]
fn ends_element(s: &[u8], at: usize) -> bool {
    matches!(s.get(at), None | Some(b',' | b']' | b' ' | b'\t' | b'\n'))
}

/// The end of the date or time at `i`, and whether seconds were omitted.
#[inline(always)]
fn array_time(src: Source, i: usize) -> Option<(usize, bool)> {
    let s = src.s;
    let (end, seconds_at) = if s.get(i + 4) == Some(&b'-') && digits_end(s, i) == i + 4 {
        match date(s, i, src.spec).ok()? {
            (Scalar::Time { seconds_at, .. }, end) => (end, seconds_at),
            _ => return None,
        }
    } else if s.get(i + 2) == Some(&b':') && is_digit(s, i + 1) {
        let t = time(s, i, src.spec).ok()?;
        (t.end, t.seconds_at)
    } else {
        return None;
    };
    ends_element(s, end).then_some((end, seconds_at > 0))
}

/// Why the loop over plain elements stopped.
enum Stop {
    /// Behind the closing bracket, which is written.
    Closed,
    /// At an element that is not plain.
    Element,
    /// At a comment behind an element.
    Comment,
}

/// Writes consecutive plain elements from `at` on.
fn plain_elements(
    src: Source,
    at: &mut usize,
    first: &mut bool,
    out: &mut Vec<u8>,
) -> Option<Stop> {
    let s = src.s;
    let blank = |mut i: usize| {
        while matches!(s.get(i), Some(b' ' | b'\t' | b'\n')) {
            i += 1;
        }
        i
    };
    let mut i = *at;
    loop {
        *at = i;
        let c = *s.get(i)?;
        // The end of the element, and what of it to write in which quotes.
        let (end, text, quoted) = match c {
            b'"' => {
                let plain = plain_basic_end(s, i);
                let end = if plain > 0 {
                    plain
                } else {
                    json_basic_end(s, i)
                };
                if end == 0 {
                    return Some(Stop::Element);
                }
                (end, i..end, false)
            }
            b'0'..=b'9' | b'-' => {
                let time = if c == b'-' { None } else { array_time(src, i) };
                match time {
                    Some((end, false)) => (end, i..end, true),
                    _ => match plain_number(s, i) {
                        Some(n) if ends_element(s, n.end) => (n.end, i..n.written, false),
                        _ => return Some(Stop::Element),
                    },
                }
            }
            b'\'' => {
                let end = plain_literal_end(s, i);
                if end == 0 || find_escape(&s[i + 1..end - 1], 0) < end - i - 2 {
                    return Some(Stop::Element);
                }
                (end, i + 1..end - 1, true)
            }
            b't' if has_word(s, i, b"true") && ends_element(s, i + 4) => (i + 4, i..i + 4, false),
            b'f' if has_word(s, i, b"false") && ends_element(s, i + 5) => (i + 5, i..i + 5, false),
            _ => return Some(Stop::Element),
        };
        let (open, close): (&[u8], &[u8]) = match (*first, quoted) {
            (true, false) => (b"", b""),
            (true, true) => (b"\"", b"\""),
            (false, false) => (b",", b""),
            (false, true) => (b",\"", b"\""),
        };
        put_all(out, [open, &s[text], close]);
        *first = false;
        i = blank(end);
        match s.get(i)? {
            b',' => {
                i = blank(i + 1);
                if s.get(i) != Some(&b']') {
                    continue;
                }
            }
            b']' => {}
            b'#' => {
                *at = i;
                return Some(Stop::Comment);
            }
            _ => return None,
        }
        out.push(b']');
        *at = i + 1;
        return Some(Stop::Closed);
    }
}

/// The end of a plain element that is only checked, or zero.
#[inline(always)]
fn checked_element(src: Source, i: usize, misses: &mut u32) -> usize {
    let s = src.s;
    match s[i] {
        b'"' => {
            let end = plain_basic_end(s, i);
            if end > 0 { end } else { json_basic_end(s, i) }
        }
        b'\'' => plain_literal_end(s, i),
        c @ (b'0'..=b'9' | b'-') if *misses < 2 => {
            if c != b'-'
                && let Some((end, _)) = array_time(src, i)
            {
                return end;
            }
            match plain_number(s, i) {
                Some(n) if ends_element(s, n.end) => n.end,
                _ => {
                    *misses += 1;
                    0
                }
            }
        }
        _ => 0,
    }
}

pub fn scan_array(
    src: Source,
    at: &mut usize,
    depth: usize,
    mode: Mode,
    out: &mut Vec<u8>,
) -> Option<()> {
    if depth >= MAX_DEPTH {
        return None;
    }
    let emit = mode != Mode::Check;
    let mut first = true;
    // After two elements in a row that are not plain, each one is taken as it comes.
    let mut misses = 0;
    if emit {
        out.push(b'[');
    }
    while array_next(src.s, at, first).ok()? {
        if mode == Mode::Json && misses < 2 {
            let before = *at;
            match plain_elements(src, at, &mut first, out)? {
                Stop::Closed => return Some(()),
                Stop::Comment => {
                    misses = 0;
                    continue;
                }
                Stop::Element => misses = if *at == before { misses + 1 } else { 0 },
            }
        } else if !emit {
            let end = checked_element(src, *at, &mut misses);
            if end > 0 {
                *at = end;
                first = false;
                misses = 0;
                continue;
            }
        }
        if !first && emit {
            out.push(b',');
        }
        scan_value(src, at, depth + 1, mode, out)?;
        first = false;
    }
    if emit {
        out.push(b']');
    }
    Some(())
}

/// A bare or plainly quoted key, up to the value behind it.
#[inline(always)]
fn inline_key(s: &[u8], at: &mut usize) -> Option<(usize, usize)> {
    let i = *at;
    let (from, to, end) = if is_bare(s[i]) {
        let end = bare_end(s, i);
        (i, end, end)
    } else {
        let end = if s[i] == b'"' {
            plain_basic_end(s, i)
        } else {
            0
        };
        if end == 0 {
            return None;
        }
        (i + 1, end - 1, end)
    };
    let equals = skip_ws(s, end);
    if s.get(equals) != Some(&b'=') {
        return None;
    }
    *at = skip_ws(s, equals + 1);
    Some((from, to))
}

/// Inline tables with more keys are finished by a document of their own.
const INLINE_KEYS: usize = 16;

fn scan_inline(
    src: Source,
    at: &mut usize,
    depth: usize,
    mode: Mode,
    out: &mut Vec<u8>,
) -> Option<()> {
    let s = src.s;
    let emit = mode != Mode::Check;
    if !inline_start(src, at, depth).ok()? {
        if emit {
            put(out, b"{}");
        }
        return Some(());
    }
    if emit {
        out.push(b'{');
    }
    let mut keys = [(0, 0); INLINE_KEYS];
    let mut composite = [false; INLINE_KEYS];
    let mut count = 0;
    loop {
        let key = if count < INLINE_KEYS {
            inline_key(s, at)
        } else {
            None
        };
        let Some((from, to)) = key else {
            // The first key that is dotted, escaped or one too many.
            let focus = if emit { Focus::Json } else { Focus::Skip };
            let mut doc = Doc::new(0, focus, Focus::Keep, &[], mode == Mode::Tagged);
            doc.header_depth = depth + 1;
            for (key, composite) in keys[..count].iter().zip(composite) {
                let key = Key::safe(key.0, key.1);
                doc.push_sealed(s, ROOT, key, composite, Probe::default());
            }
            inline_rest(src, at, &mut doc).ok()?;
            if emit {
                doc.members_json(ROOT, out);
                out.push(b'}');
            }
            return Some(());
        };
        let name = &s[from..to];
        if keys[..count].iter().any(|k| s[k.0..k.1] == *name) {
            return None;
        }
        if emit {
            write_safe_key(out, count > 0, name);
        }
        composite[count] = scan_value(src, at, depth + 1, mode, out)?;
        keys[count] = (from, to);
        count += 1;
        if inline_separator(src, at).ok()? {
            if emit {
                out.push(b'}');
            }
            return Some(());
        }
    }
}

const POWERS: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// Whether what follows a statement's value can be ignored for now.
#[inline(always)]
pub fn ends_statement(s: &[u8], at: usize) -> bool {
    matches!(s.get(at), None | Some(b'\n' | b' ' | b'\t' | b'#'))
}

/// A float with up to 15 digits and a small exponent, whose value one operation gives exactly
/// (Clinger's fast path). `whole` holds the digits before `point`.
fn short_float(
    s: &[u8],
    point: usize,
    (mut whole, mut digits): (u64, usize),
) -> Option<(f64, usize)> {
    if digits >= 15 || !is_digit(s, point + 1) {
        return None;
    }
    let mut k = point + 1;
    while digits < 15 && is_digit(s, k) {
        whole = whole * 10 + u64::from(s[k] - b'0');
        digits += 1;
        k += 1;
    }
    let mut exponent = -((k - point - 1) as i64);
    if matches!(s.get(k), Some(b'e' | b'E')) {
        k += 1;
        let negative = s.get(k) == Some(&b'-');
        k += usize::from(negative || s.get(k) == Some(&b'+'));
        let end = digits_end(s, k);
        if end == k {
            return None;
        }
        let e = s[k..end]
            .iter()
            .fold(0, |e: i64, d| (e * 10 + i64::from(d - b'0')).min(100));
        exponent += if negative { -e } else { e };
        k = end;
    }
    let power = *POWERS.get(exponent.unsigned_abs() as usize)?;
    let whole = whole as f64;
    Some((
        if exponent < 0 {
            whole / power
        } else {
            whole * power
        },
        k,
    ))
}

/// The scalar at `at` as a field, when it is simple and ends its statement.
#[inline]
pub fn kept_scalar(s: &[u8], at: &mut usize, key: Key) -> Option<Field> {
    let i = *at;
    let c = *s.get(i)?;
    let mut done = |end: usize, bits: u64, kind: usize| {
        *at = end;
        Some(Field::new(key, bits, kind, Tag::Inline))
    };
    match c {
        b'"' | b'\'' => {
            let end = if c == b'"' {
                plain_basic_end(s, i)
            } else {
                plain_literal_end(s, i)
            };
            if end == 0 {
                return None;
            }
            *at = end;
            Some(Field::new(key, i as u64 + 1, end - 1, Tag::Span))
        }
        b't' if has_word(s, i, b"true") && ends_statement(s, i + 4) => done(i + 4, 0, INLINE_TRUE),
        b'f' if has_word(s, i, b"false") && ends_statement(s, i + 5) => {
            done(i + 5, 0, INLINE_FALSE)
        }
        b'0'..=b'9' | b'-' => {
            let negative = c == b'-';
            let digits = i + usize::from(negative);
            let sign = |x: f64| if negative { -x } else { x };
            let first = *s.get(digits).filter(|b| b.is_ascii_digit())?;
            let mut j = digits + 1;
            let mut v = u64::from(first - b'0');
            let mut count = 1;
            let mut under = false;
            if first == b'0' {
                if !negative && let Some(b'x' | b'o' | b'b') = s.get(j) {
                    let radix = match s[j] {
                        b'x' => 16,
                        b'o' => 8,
                        _ => 2,
                    };
                    let (v, _, end) = magnitude(s, j + 1, radix).ok()?;
                    let v = i64::try_from(v?).ok()?;
                    let whole = end > j + 1 && ends_statement(s, end);
                    return if whole {
                        done(end, v as u64, INLINE_INT)
                    } else {
                        None
                    };
                }
            } else {
                while count < 18 {
                    match s.get(j) {
                        Some(d) if d.is_ascii_digit() => {
                            v = v * 10 + u64::from(d - b'0');
                            count += 1;
                        }
                        Some(b'_') if is_digit(s, j + 1) => under = true,
                        _ => break,
                    }
                    j += 1;
                }
            }
            if ends_statement(s, j) {
                let v = v as i64;
                return done(j, if negative { -v } else { v } as u64, INLINE_INT);
            }
            if s[j] != b'.' || under {
                return None;
            }
            let (x, end) = short_float(s, j, (v, count))?;
            if !ends_statement(s, end) {
                return None;
            }
            done(end, sign(x).to_bits(), INLINE_FLOAT)
        }
        _ => None,
    }
}
