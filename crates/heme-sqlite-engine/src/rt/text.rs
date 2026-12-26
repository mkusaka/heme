//! Text formatting and byte scanning.

use super::simd::search;
use super::{Bytes, Malformed};
use heme_simd::U8x64;

/// `x` with exactly `decimals` digits after the point, half away from zero.
/// `decimals` above 18 counts as 18.
pub fn fmt_f64_fixed(x: f64, decimals: u64) -> String {
    let p = decimals.min(18) as usize;
    if !x.is_finite() {
        return if x.is_nan() {
            "NaN".to_string()
        } else {
            (if x < 0.0 { "-inf" } else { "inf" }).to_string()
        };
    }
    // The formatter rounds exact ties to even. A tie has one more digit, a 5,
    // and a power-of-two denominator no larger than 2^(p + 1).
    let scaled = x * (1u64 << (p + 1)) as f64;
    if scaled.is_finite() && scaled.fract() == 0.0 {
        let s = format!("{x:.*}", p + 1);
        if s.ends_with('5') {
            return round_up_last(s, p);
        }
    }
    format!("{x:.p$}")
}

/// Drop the final digit of `s` and add one in the place before it.
fn round_up_last(s: String, p: usize) -> String {
    let mut b = s.into_bytes();
    b.pop();
    if p == 0 {
        b.pop();
    }
    let mut i = b.len();
    loop {
        if i == 0 || b[i - 1] == b'-' {
            b.insert(i, b'1');
            break;
        }
        i -= 1;
        match b[i] {
            b'.' => {}
            b'9' => b[i] = b'0',
            _ => {
                b[i] += 1;
                break;
            }
        }
    }
    String::from_utf8(b).expect("digits are ASCII")
}

/// Write `x` in decimal at `at`, answering the end offset.
#[inline]
pub fn write_i64(out: &mut [u8], at: u64, x: i64) -> u64 {
    let mut at = at as usize;
    if x < 0 {
        out[at] = b'-';
        at += 1;
    }
    let mut mag = x.unsigned_abs();
    let end = at + super::num::decimal_len(mag) as usize;
    let mut i = end;
    while i > at {
        i -= 1;
        out[i] = b'0' + (mag % 10) as u8;
        mag /= 10;
    }
    end as u64
}

/// Append the UTF-8 form of `c`, or U+FFFD when it is no scalar value.
pub fn push_scalar(out: &mut Bytes, c: u32) -> u64 {
    let c = char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER);
    let mut buf = [0; 4];
    let s = c.encode_utf8(&mut buf);
    out.extend_from_slice(s.as_bytes());
    s.len() as u64
}

#[inline]
pub fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Append `x` in lowercase hex, zero-filled to at least `width` digits.
pub fn push_hex_lower(out: &mut Bytes, x: u64, width: u64) {
    out.extend_from_slice(format!("{x:0w$x}", w = width as usize).as_bytes());
}

/// Append the bytes `s` spells in hex. Nothing is appended on failure.
pub fn push_hex_decoded(out: &mut Bytes, s: &str) -> Result<u64, Malformed> {
    let (pairs, odd) = s.as_bytes().as_chunks::<2>();
    if !odd.is_empty() {
        return Err(Malformed);
    }
    let at = out.len();
    for &[hi, lo] in pairs {
        match (hex_nibble(hi), hex_nibble(lo)) {
            (Some(hi), Some(lo)) => out.push(hi << 4 | lo),
            _ => {
                out.truncate(at);
                return Err(Malformed);
            }
        }
    }
    Ok(pairs.len() as u64)
}

/// Appends into capacity reserved up front (`std.bytes.SpareWriter`).
#[derive(Debug)]
pub struct SpareWriter<'a>(&'a mut Bytes);

impl SpareWriter<'_> {
    #[inline(always)]
    pub fn push(&mut self, b: u8) {
        self.0.push(b);
    }
    #[inline]
    pub fn push_bytes(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
    #[inline]
    pub fn fill(&mut self, b: u8, n: u64) {
        let len = self.0.len() + n as usize;
        self.0.resize(len, b);
    }
}

/// Reserve `n` bytes, let `f` append into them, and answer how many it wrote.
#[inline]
pub fn write_spare(out: &mut Bytes, n: u64, mut f: impl FnMut(&mut SpareWriter<'_>)) -> u64 {
    out.reserve(n as usize);
    let at = out.len();
    f(&mut SpareWriter(out));
    (out.len() - at) as u64
}

/// The first byte at or above 0x80 in `d[from..to]`, or `to`.
#[inline]
pub fn find_non_ascii(d: &[u8], from: u64, to: u64) -> u64 {
    search!(d, from, to, v => v.high(), c => c >= 0x80)
}

/// The first `a` or `b` in `d[from..to]`, or `to`.
#[inline]
pub fn find_byte2(d: &[u8], from: u64, to: u64, a: u8, b: u8) -> u64 {
    search!(d, from, to, v => v.eq(a) | v.eq(b), c => c == a || c == b)
}

/// The first `a`, `b` or `c` in `d[from..to]`, or `to`.
#[inline]
pub fn find_byte3(d: &[u8], from: u64, to: u64, a: u8, b: u8, c: u8) -> u64 {
    search!(d, from, to, v => v.eq(a) | v.eq(b) | v.eq(c), x => x == a || x == b || x == c)
}

/// The first `needle` in `d[from..to]`, or `to`.
pub fn find_seq(d: &[u8], from: u64, to: u64, needle: &[u8]) -> u64 {
    let Some((&first, rest)) = needle.split_first() else {
        return from;
    };
    let Some(&last) = rest.last() else {
        return super::bytes::find_byte(d, from, to, first);
    };
    let hay = &d[..to as usize];
    let gap = rest.len();
    let mut at = from as usize;
    let found = |i: usize| &hay[i + 1..][..gap] == rest;
    // Finding a near hit costs less than setting up the vectors.
    let near = hay.len().min(at.saturating_add(8));
    while at < near && hay.len() - at > gap {
        if hay[at] == first && found(at) {
            return at as u64;
        }
        at += 1;
    }
    // The first and the last byte together rule out nearly every place.
    while hay.len() - at >= gap + 64 {
        let hit = U8x64::load(hay, at).eq(first) & U8x64::load(hay, at + gap).eq(last);
        if hit.any() {
            let mut places = hit.bitmask();
            while places != 0 {
                let i = at + places.trailing_zeros() as usize;
                if found(i) {
                    return i as u64;
                }
                places &= places - 1;
            }
        }
        at += 64;
    }
    while hay.len() - at > gap {
        if hay[at] == first && hay[at + gap] == last && found(at) {
            return at as u64;
        }
        at += 1;
    }
    to
}

/// Bit `i` set where `d[at + i]` is `c`, for 64 bytes.
#[inline]
pub fn mask64(d: &[u8], at: u64, c: u8) -> u64 {
    U8x64::load(d, at as usize).eq(c).bitmask()
}

/// The JSON escape of `c`, or `None` when it stands for itself.
fn json_escape(c: u8) -> Option<[u8; 6]> {
    let short = match c {
        b'"' | b'\\' => c,
        8 => b'b',
        9 => b't',
        10 => b'n',
        12 => b'f',
        13 => b'r',
        0..32 => {
            let hex = |n: u8| if n < 10 { b'0' + n } else { b'a' + n - 10 };
            return Some([b'\\', b'u', b'0', b'0', hex(c >> 4), hex(c & 15)]);
        }
        _ => return None,
    };
    Some([b'\\', short, 0, 0, 0, 0])
}

/// Append `b` as a quoted JSON string.
pub fn push_json_str(out: &mut Bytes, b: &[u8]) {
    out.reserve(b.len() + 2);
    out.push(b'"');
    let mut from = 0;
    for (i, &c) in b.iter().enumerate() {
        if let Some(esc) = json_escape(c) {
            out.extend_from_slice(&b[from..i]);
            out.extend_from_slice(&esc[..if esc[1] == b'u' && c < 32 { 6 } else { 2 }]);
            from = i + 1;
        }
    }
    out.extend_from_slice(&b[from..]);
    out.push(b'"');
}

/// How many bytes `push_json_str` appends.
pub fn json_encoded_len(b: &[u8]) -> u64 {
    b.iter()
        .map(|&c| match json_escape(c) {
            Some(esc) if esc[1] == b'u' && c < 32 => 6,
            Some(_) => 2,
            None => 1,
        })
        .sum::<u64>()
        + 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_formatting_rounds_ties_away_from_zero() {
        for (x, p, want) in [
            (0.5, 0, "1"),
            (-0.5, 0, "-1"),
            (2.5, 0, "3"),
            (0.125, 2, "0.13"),
            (9.5, 0, "10"),
            (-99.5, 0, "-100"),
            (0.9999999, 2, "1.00"),
            (1.005, 2, "1.00"),
            (2.0 / 3.0, 2, "0.67"),
            (-0.0, 1, "-0.0"),
            (1e300, 0, &format!("{:.0}", 1e300)),
        ] {
            assert_eq!(fmt_f64_fixed(x, p), want, "{x} at {p}");
        }
    }

    #[test]
    fn integers_are_written_in_place() {
        let mut b = [0; 24];
        for x in [0, 7, -7, 10, 99, 100, i64::MAX, i64::MIN] {
            let end = write_i64(&mut b, 1, x) as usize;
            assert_eq!(&b[1..end], x.to_string().as_bytes());
        }
    }

    #[test]
    fn json_strings_measure_what_they_write() {
        let all: Vec<u8> = (0..128).collect();
        let mut out = Vec::new();
        push_json_str(&mut out, &all);
        assert_eq!(out.len() as u64, json_encoded_len(&all));
        assert!(out.starts_with(b"\"\\u0000\\u0001"));
        assert!(out.windows(4).any(|w| w == b"\\b\\t"));
        assert!(out.ends_with(b"}~\x7f\""));
    }

    #[test]
    fn searches_stop_at_their_bound() {
        assert_eq!(find_seq(b"abcabd", 0, 6, b"abd"), 3);
        assert_eq!(find_seq(b"abcabd", 0, 5, b"abd"), 5);
        assert_eq!(find_non_ascii("abcdefghijk\u{e9}".as_bytes(), 0, 13), 11);
        assert_eq!(find_non_ascii(b"abcdefghijk", 2, 11), 11);
    }

    /// The searches against plain ones: near and far hits, every bound, partial matches.
    #[test]
    fn searches_agree_with_plain_loops() {
        use crate::rt::bytes::find_byte;
        let mut seed = 7u64;
        let mut below = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for _ in 0..20_000 {
            let letters = 3 * (1 + below(3));
            let len = below(300);
            let mut letter = |high: u64| match below(high) {
                0 => 0x80 + below(3) as u8,
                _ => b'a' + below(letters) as u8,
            };
            let d: Vec<u8> = (0..len).map(|_| letter(9)).collect();
            let n: Vec<u8> = (0..len % 6).map(|_| letter(u64::MAX)).collect();
            let to = below(len + 1);
            let from = below(to + 1);
            let part = &d[from as usize..to as usize];
            let first = |f: &dyn Fn(u8) -> bool| {
                let at = part.iter().position(|c| f(*c));
                at.map_or(to, |i| from + i as u64)
            };
            assert_eq!(find_byte(&d, from, to, b'c'), first(&|c| c == b'c'));
            let two = first(&|c| c == b'c' || c == b'd');
            assert_eq!(find_byte2(&d, from, to, b'c', b'd'), two);
            let three = first(&|c| c == b'c' || c == b'd' || c == 0x81);
            assert_eq!(find_byte3(&d, from, to, b'c', b'd', 0x81), three);
            assert_eq!(find_non_ascii(&d, from, to), first(&|c| c >= 0x80));
            let at = match n.len() {
                0 => Some(0),
                k => part.windows(k).position(|w| w == n),
            };
            let want = at.map_or(to, |i| from + i as u64);
            assert_eq!(find_seq(&d, from, to, &n), want, "{d:?} {from} {to} {n:?}");
        }
        let line = [b"ab\n".repeat(21), b"\n".to_vec()].concat();
        let want = (0..64).fold(0, |m, i| m | u64::from(line[i] == b'\n') << i);
        assert_eq!(mask64(&line, 0, b'\n'), want);
    }
}
