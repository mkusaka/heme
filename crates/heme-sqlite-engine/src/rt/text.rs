//! Text formatting and byte scanning.

pub use super::decimal::write_i64;
pub use super::find::find as find_seq;
pub use super::find::{find_byte2, find_byte3, find_non_ascii, mask64};
pub use super::fixed::fmt_f64_fixed;
pub use super::json::{bytes_encoded_len as json_encoded_len, push_str_bytes as push_json_str};
use super::{Bytes, Malformed};

pub use heme_rt::bytes_::push_scalar;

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
    heme_rt::bytes_::push_hex(out, x, width, heme_rt::Case::Lower);
}

/// Append the bytes `s` spells in hex. Nothing is appended on failure.
pub fn push_hex_decoded(out: &mut Bytes, s: &str) -> Result<u64, Malformed> {
    heme_rt::bytes_::push_hex_decoded(out, s).map_err(|_| Malformed)
}

pub use heme_rt::spare::{SpareWriter, write_spare};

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
    fn hex_is_filled_to_its_width() {
        for x in [0, 1, 15, 16, 255, 0x1234_5678_9abc_def0, u64::MAX] {
            for w in 0..20 {
                let mut out = Bytes::new();
                push_hex_lower(&mut out, x, w);
                assert_eq!(out, format!("{x:0w$x}", w = w as usize).as_bytes());
            }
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
