//! JSON text, plain or with a type tag on every scalar.
use crate::lex::Kind;
use crate::out::{put, put_all};
use crate::parse::Value;
use crate::simd::{self, Stops};
use heme_simd::{M8, Raw, U8};
use std::io::Write;

pub const TAG_STRING: &[u8] = b"{\"type\":\"string\",\"value\":";
pub const TAG_INTEGER: &[u8] = b"{\"type\":\"integer\",\"value\":\"";
pub const TAG_FLOAT: &[u8] = b"{\"type\":\"float\",\"value\":\"";
pub const TAG_TRUE: &[u8] = b"{\"type\":\"bool\",\"value\":\"true\"}";
pub const TAG_FALSE: &[u8] = b"{\"type\":\"bool\",\"value\":\"false\"}";

/// What JSON escapes.
struct Escaped;

impl Stops for Escaped {
    #[inline(always)]
    fn lanes<R: Raw>(&self, v: U8<R>) -> M8<R> {
        v.lt(0x20) | v.eq(b'"') | v.eq(b'\\')
    }
    #[inline(always)]
    fn one(&self, b: u8) -> bool {
        b < 0x20 || b == b'"' || b == b'\\'
    }
}

/// The first byte that JSON escapes, or the length.
#[inline]
pub fn find_escape(s: &[u8], at: usize) -> usize {
    simd::find(s, at, Escaped)
}

/// The inside of a JSON string.
pub fn escaped(out: &mut Vec<u8>, s: &[u8]) {
    let mut run = 0;
    loop {
        let at = find_escape(s, run);
        put(out, &s[run..at]);
        let Some(&c) = s.get(at) else { return };
        let short = match c {
            b'"' | b'\\' => c,
            8 => b'b',
            9 => b't',
            10 => b'n',
            12 => b'f',
            13 => b'r',
            _ => {
                write!(out, "\\u{c:04x}").expect("a Vec takes every write");
                run = at + 1;
                continue;
            }
        };
        put(out, &[b'\\', short]);
        run = at + 1;
    }
}

pub fn string(out: &mut Vec<u8>, s: &[u8]) {
    out.push(b'"');
    escaped(out, s);
    out.push(b'"');
}

/// A string literal that is already valid JSON, quotes included.
#[inline(always)]
pub fn quoted(out: &mut Vec<u8>, literal: &[u8], tagged: bool) {
    if tagged {
        put_all(out, [TAG_STRING, literal, b"}"]);
    } else {
        put(out, literal);
    }
}

pub fn integer(out: &mut Vec<u8>, v: i64, tagged: bool) {
    let written = if tagged {
        put(out, TAG_INTEGER);
        write!(out, "{v}\"}}")
    } else {
        write!(out, "{v}")
    };
    written.expect("a Vec takes every write");
}

pub fn boolean(out: &mut Vec<u8>, v: bool, tagged: bool) {
    put(
        out,
        match (tagged, v) {
            (true, true) => TAG_TRUE,
            (true, false) => TAG_FALSE,
            (false, true) => b"true",
            (false, false) => b"false",
        },
    );
}

/// The shortest digits that read back as `x`, in the layout of `{x:?}`. Where two such numbers are equally near, Blood takes
/// the even one, and `{x:?}` the other.
fn shortest(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return format!("{x:?}");
    }
    let mut buffer = zmij::Buffer::new();
    let text = buffer.format_finite(x.abs());
    let (number, exp) = text.split_once('e').unwrap_or((text, "0"));
    let (int, frac) = number.split_once('.').unwrap_or((number, ""));
    let all = format!("{int}{frac}");
    let zeros = all.len() - all.trim_start_matches('0').len();
    let digits = all[zeros..].trim_end_matches('0');
    // Where the point goes, counted from the first digit.
    let point = int.len() as i32 - zeros as i32 + exp.parse::<i32>().expect("an exponent");
    let sign = if x < 0.0 { "-" } else { "" };
    let n = digits.len() as i32;
    match point {
        1..=16 if n <= point => format!("{sign}{digits}{}.0", "0".repeat((point - n) as usize)),
        1..=16 => format!(
            "{sign}{}.{}",
            &digits[..point as usize],
            &digits[point as usize..]
        ),
        -3..=0 => format!("{sign}0.{}{digits}", "0".repeat(-point as usize)),
        _ if n == 1 => format!("{sign}{digits}e{}", point - 1),
        _ => format!("{sign}{}.{}e{}", &digits[..1], &digits[1..], point - 1),
    }
}

/// Infinities and NaN are strings in plain JSON too.
pub fn float(out: &mut Vec<u8>, x: f64, tagged: bool) {
    if tagged {
        put(out, TAG_FLOAT);
    } else if !x.is_finite() {
        out.push(b'"');
    }
    let written = if x.is_nan() {
        write!(out, "nan")
    } else {
        write!(out, "{}", shortest(x))
    };
    written.expect("a Vec takes every write");
    if tagged {
        put(out, b"\"}");
    } else if !x.is_finite() {
        out.push(b'"');
    }
}

/// A date or time. Seconds omitted at `seconds_at`, if not zero, are filled in.
pub fn time(out: &mut Vec<u8>, raw: &[u8], seconds_at: usize, kind: Kind, tagged: bool) {
    put(
        out,
        match kind {
            _ if !tagged => b"\"",
            Kind::Offset => &b"{\"type\":\"datetime\",\"value\":\""[..],
            Kind::LocalDateTime => b"{\"type\":\"datetime-local\",\"value\":\"",
            Kind::LocalDate => b"{\"type\":\"date-local\",\"value\":\"",
            Kind::LocalTime => b"{\"type\":\"time-local\",\"value\":\"",
        },
    );
    if seconds_at == 0 {
        put(out, raw);
    } else {
        put_all(out, [&raw[..seconds_at], b":00", &raw[seconds_at..]]);
    }
    put(out, if tagged { b"\"}" } else { b"\"" });
}

pub fn write(out: &mut Vec<u8>, value: &Value, tagged: bool) {
    match value {
        Value::Str(s) => {
            if tagged {
                put(out, TAG_STRING);
            }
            string(out, s.as_bytes());
            if tagged {
                out.push(b'}');
            }
        }
        Value::Int(v) => integer(out, *v, tagged),
        Value::Float(x) => float(out, *x, tagged),
        Value::Bool(b) => boolean(out, *b, tagged),
        Value::Time { raw, kind } => time(out, raw.as_bytes(), 0, *kind, tagged),
        Value::Array(items) => {
            out.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write(out, item, tagged);
            }
            out.push(b']');
        }
        Value::Table(entries) => {
            out.push(b'{');
            for (i, (key, value)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                string(out, key.as_bytes());
                out.push(b':');
                write(out, value, tagged);
            }
            out.push(b'}');
        }
    }
}

#[cfg(test)]
mod shortest_tests {
    use super::shortest;

    #[test]
    fn the_even_digit_wins_between_two_that_are_equally_near() {
        // What Blood's btoml prints.
        for (written, printed) in [
            ("-738396107951040.25", "-738396107951040.2"),
            ("850148047442740.25", "850148047442740.2"),
            ("738396107951040.75", "738396107951040.8"),
        ] {
            assert_eq!(shortest(written.parse().unwrap()), printed);
        }
    }

    #[test]
    fn the_layout_is_that_of_debug_and_the_number_reads_back() {
        let mut bits = 0x9e37_79b9_7f4a_7c15u64;
        let powers = (-330..=308).map(|e| format!("1e{e}").parse().unwrap());
        let others = std::iter::repeat_with(|| {
            bits = bits.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
            f64::from_bits(bits ^ (bits >> 29))
        });
        let near_the_limits = [
            0.0,
            -0.0,
            1e16,
            9999999999999998.0,
            1e-4,
            9.999e-5,
            1e-5,
            123456.0,
            0.1,
            5e-324,
            f64::MAX,
        ];
        for x in near_the_limits
            .into_iter()
            .chain(powers)
            .chain(others.take(20_000))
        {
            if x.is_nan() {
                continue;
            }
            let (ours, debug) = (shortest(x), format!("{x:?}"));
            assert_eq!(ours.parse::<f64>().unwrap().to_bits(), x.to_bits());
            // Only the last digit may differ.
            let layout = |s: &str| {
                s.bytes()
                    .map(|b| if b.is_ascii_digit() { b'0' } else { b })
                    .collect::<Vec<_>>()
            };
            assert_eq!(layout(&ours), layout(&debug), "{debug}");
        }
    }
}
