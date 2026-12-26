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
        write!(out, "{x:?}")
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
