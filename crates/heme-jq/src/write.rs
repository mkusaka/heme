//! JSON output: compact, indented, sorted, ASCII, and colored forms.
use crate::json;
use crate::num;
use crate::value::Value;

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Json,
    Raw,
    Join,
}

#[derive(Clone, Copy)]
pub struct Format {
    pub compact: bool,
    pub sorted: bool,
    pub zero: bool,
    pub indent: usize,
    pub tab: bool,
    pub ascii: bool,
    pub color: bool,
    pub seq: bool,
    pub style: Style,
}

/// 0 = copy, 1 = escape, 2 = non-ASCII lead or continuation byte.
const CLASS: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = if i < 32 || i == 34 || i == 92 || i == 127 {
            1
        } else if i >= 128 {
            2
        } else {
            0
        };
        i += 1;
    }
    t
};

const LOW: u64 = 0x0101_0101_0101_0101;
const HIGH: u64 = LOW << 7;

/// Index of the first byte below 32, or equal to `"`, `\`, or DEL.
pub fn find_special(b: &[u8]) -> usize {
    scan_plain(b).0
}

/// `find_special`, and whether every byte before it is ASCII. The second answer may be a false
/// "no" when a later byte is not ASCII.
#[inline]
pub fn scan_plain(b: &[u8]) -> (usize, bool) {
    let mut i = 0;
    let mut seen = 0;
    while let Some(w) = b.get(i..i + 8) {
        let w = u64::from_le_bytes(w.try_into().unwrap_or_default());
        let eq = |c: u64| {
            let x = w ^ (LOW * c);
            x.wrapping_sub(LOW) & !x
        };
        seen |= w;
        let hit = (w.wrapping_sub(LOW * 32) & !w) | eq(34) | eq(92) | eq(127);
        if hit & HIGH != 0 {
            // The lowest flagged byte is exact: borrows only travel upwards.
            let n = i + ((hit & HIGH).trailing_zeros() / 8) as usize;
            return (n, seen & HIGH == 0);
        }
        i += 8;
    }
    while i < b.len() && CLASS[b[i] as usize] != 1 {
        seen |= u64::from(b[i]);
        i += 1;
    }
    (i, seen & HIGH == 0)
}

fn hex4(out: &mut Vec<u8>, u: u32) {
    const H: &[u8; 16] = b"0123456789abcdef";
    out.extend_from_slice(b"\\u");
    for s in [12, 8, 4, 0] {
        out.push(H[(u >> s & 15) as usize]);
    }
}

pub fn string(out: &mut Vec<u8>, s: &str, ascii: bool) {
    let mut b = s.as_bytes();
    out.push(b'"');
    loop {
        let n = if ascii {
            b.iter().position(|c| CLASS[*c as usize] != 0)
        } else {
            Some(find_special(b)).filter(|n| *n < b.len())
        };
        let Some(n) = n else {
            out.extend_from_slice(b);
            break;
        };
        out.extend_from_slice(&b[..n]);
        let c = b[n];
        let mut used = 1;
        let short = match c {
            b'"' | b'\\' => Some(c),
            8 => Some(b'b'),
            9 => Some(b't'),
            10 => Some(b'n'),
            12 => Some(b'f'),
            13 => Some(b'r'),
            _ => None,
        };
        if let Some(e) = short {
            out.extend_from_slice(&[b'\\', e]);
        } else if c < 128 {
            hex4(out, u32::from(c));
        } else {
            let at = s.len() - b.len() + n;
            if let Some(ch) = s[at..].chars().next() {
                used = ch.len_utf8();
                for u in ch.encode_utf16(&mut [0; 2]) {
                    hex4(out, u32::from(*u));
                }
            }
        }
        b = &b[n + used..];
    }
    out.push(b'"');
}

pub fn compact(out: &mut Vec<u8>, v: &Value) {
    match v {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Int(i) => num::push_i64(out, *i),
        Value::Num(f) => num::push_double(out, *f),
        Value::Lit(l) => num::push_literal(out, &l.text),
        Value::Str(s) => string(out, s, false),
        Value::Arr(a) => {
            out.push(b'[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                compact(out, x);
            }
            out.push(b']');
        }
        Value::Obj(o) => {
            out.push(b'{');
            for (i, (k, x)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                string(out, k, false);
                out.push(b':');
                compact(out, x);
            }
            out.push(b'}');
        }
    }
}

/// How much output to gather before writing it.
pub const FLUSH: usize = 64 << 10;

const RESET: &[u8] = b"\x1b[0m";
const BOX: &[u8] = b"\x1b[1;39m";
const KEY: &[u8] = b"\x1b[0m\x1b[1;34m";

fn newline(out: &mut Vec<u8>, level: usize, f: &Format) {
    out.push(b'\n');
    let (n, c) = if f.tab {
        (level, b'\t')
    } else {
        (level * f.indent, b' ')
    };
    out.resize(out.len() + n, c);
}

fn render(out: &mut Vec<u8>, v: &Value, f: &Format, level: usize) {
    if f.color {
        out.extend_from_slice(match v {
            Value::Null => b"\x1b[0;90m",
            Value::Str(_) => b"\x1b[0;32m",
            Value::Arr(_) | Value::Obj(_) => BOX,
            _ => b"\x1b[0;39m",
        });
    }
    let (open, close, n) = match v {
        Value::Arr(a) => (b'[', b']', a.len()),
        Value::Obj(o) => (b'{', b'}', o.len()),
        Value::Str(s) => {
            string(out, s, f.ascii);
            (0, 0, 0)
        }
        _ => {
            compact(out, v);
            (0, 0, 0)
        }
    };
    if open != 0 {
        out.push(open);
    }
    if n > 0 {
        let sep = |out: &mut Vec<u8>, i: usize| {
            if i > 0 {
                out.push(b',');
            }
            if !f.compact {
                newline(out, level + 1, f);
            }
        };
        match v {
            Value::Arr(a) => {
                for (i, x) in a.iter().enumerate() {
                    sep(out, i);
                    render(out, x, f, level + 1);
                    if f.color {
                        out.extend_from_slice(BOX);
                    }
                }
            }
            Value::Obj(o) => {
                let mut member = |i: usize, k: &str, x: &Value| {
                    sep(out, i);
                    if f.color {
                        out.extend_from_slice(KEY);
                    }
                    string(out, k, f.ascii);
                    if f.color {
                        out.extend_from_slice(RESET);
                        out.extend_from_slice(BOX);
                    }
                    out.extend_from_slice(if f.compact { b":" } else { b": " });
                    if f.color {
                        out.extend_from_slice(RESET);
                    }
                    render(out, x, f, level + 1);
                    if f.color {
                        out.extend_from_slice(BOX);
                    }
                };
                if f.sorted {
                    for (i, (k, x)) in o.sorted().into_iter().enumerate() {
                        member(i, k, x);
                    }
                } else {
                    for (i, (k, x)) in o.iter().enumerate() {
                        member(i, k, x);
                    }
                }
            }
            _ => {}
        }
        if !f.compact {
            newline(out, level, f);
        }
        if f.color {
            out.extend_from_slice(BOX);
        }
    }
    if close != 0 {
        out.push(close);
    }
    if f.color {
        out.extend_from_slice(RESET);
    }
}

/// Lays out a document that `json::check_doc` accepted, straight from its text. `flush` empties
/// the buffer when it has grown large.
pub fn copy<E>(
    out: &mut Vec<u8>,
    b: &[u8],
    f: &Format,
    mut flush: impl FnMut(&mut Vec<u8>) -> Result<(), E>,
) -> Result<(), E> {
    if f.seq {
        out.push(30);
    }
    let (mut i, mut level) = (0, 0);
    while let Some(&c) = b.get(i) {
        i += 1;
        match c {
            b' ' | b'\t' | b'\r' | b'\n' => {}
            b'"' => {
                let start = i;
                let mut plain = true;
                loop {
                    i += find_special(&b[i..]);
                    match b.get(i) {
                        Some(b'"') | None => break,
                        Some(b'\\') if b.get(i + 1).is_some_and(|c| json::is_short(*c)) => i += 2,
                        Some(b'\\') => {
                            i += 2;
                            plain = false;
                        }
                        Some(_) => {
                            i += 1;
                            plain = false;
                        }
                    }
                }
                if plain {
                    out.extend_from_slice(&b[start - 1..=i]);
                } else {
                    string(out, &json::decode(&b[start..i]), false);
                }
                i += 1;
            }
            b'[' | b'{' => {
                out.push(c);
                while b.get(i).is_some_and(|c| json::is_ws(*c)) {
                    i += 1;
                }
                if b.get(i) == Some(&(c + 2)) {
                    out.push(c + 2);
                    i += 1;
                    continue;
                }
                level += 1;
                if !f.compact {
                    newline(out, level, f);
                }
            }
            b']' | b'}' => {
                level -= 1;
                if !f.compact {
                    newline(out, level, f);
                }
                out.push(c);
            }
            b',' => {
                out.push(c);
                if !f.compact {
                    newline(out, level, f);
                }
                if out.len() >= FLUSH {
                    flush(out)?;
                }
            }
            b':' => out.extend_from_slice(if f.compact { b":" } else { b": " }),
            _ => {
                let start = i - 1;
                let more = |c: &u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'+' | b'-');
                i += b[i..].iter().take_while(|c| more(c)).count();
                let text = &b[start..i];
                if c.is_ascii_alphabetic() || num::canon_int(text).is_some() {
                    out.extend_from_slice(text);
                } else {
                    compact(out, &Value::literal(&String::from_utf8_lossy(text)));
                }
            }
        }
    }
    if f.zero {
        out.push(0);
    } else if f.style != Style::Join {
        out.push(b'\n');
    }
    Ok(())
}

/// Writes one result with its terminator.
pub fn result(out: &mut Vec<u8>, v: &Value, f: &Format) -> Result<(), String> {
    match v {
        Value::Str(s) if f.style != Style::Json => {
            if f.ascii {
                string(out, s, true);
            } else {
                if f.zero && memchr::memchr(0, s.as_bytes()).is_some() {
                    return Err(
                        "Cannot dump a string containing NUL with --raw-output0 option".into(),
                    );
                }
                out.extend_from_slice(s.as_bytes());
            }
        }
        _ => {
            if f.seq {
                out.push(30);
            }
            if f.compact && !f.sorted && !f.ascii && !f.color {
                compact(out, v);
            } else {
                render(out, v, f, 0);
            }
        }
    }
    if f.zero {
        out.push(0);
    } else if f.style != Style::Join {
        out.push(b'\n');
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_bytes_are_found_at_every_offset() {
        for n in 0..40 {
            for c in 0..=255u8 {
                let mut b = vec![b'a'; 40];
                b[n] = c;
                let want = if CLASS[c as usize] == 1 { n } else { 40 };
                assert_eq!(find_special(&b), want, "{c} at {n}");
            }
        }
    }
}
