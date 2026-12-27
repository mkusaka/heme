//! Integers from text (`std.num`).
use super::ParseError;
use heme_rt::num;

#[inline(always)]
pub fn parse_i64_bytes(bytes: &[u8]) -> Result<i64, ParseError> {
    num::parse_i64_bytes(bytes).map_err(ParseError::from)
}
#[inline(always)]
pub fn parse_i64(s: &str) -> Result<i64, ParseError> {
    num::parse_i64(s).map_err(ParseError::from)
}
#[inline(always)]
pub fn parse_u64(s: &str) -> Result<u64, ParseError> {
    num::parse_u64(s).map_err(ParseError::from)
}
#[inline(always)]
pub fn parse_u64_radix(s: &str, radix: u8) -> Result<u64, ParseError> {
    num::parse_u64_radix(s, radix).map_err(ParseError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::{IntErrorKind, ParseIntError};

    fn of<T>(r: Result<T, ParseIntError>) -> Result<T, ParseError> {
        r.map_err(|e| match e.kind() {
            IntErrorKind::PosOverflow | IntErrorKind::NegOverflow => ParseError::Overflow,
            _ => ParseError::Malformed,
        })
    }

    /// Rust's parsers have the same grammar. They say which error comes first in another order when a
    /// number is too large and has a wrong byte as well, so only success counts there.
    fn same(s: &str) {
        assert_eq!(parse_i64(s).ok(), s.parse::<i64>().ok(), "{s:?}");
        assert_eq!(
            parse_i64_bytes(s.as_bytes()).ok(),
            s.parse::<i64>().ok(),
            "{s:?}"
        );
        assert_eq!(parse_u64(s).ok(), s.parse::<u64>().ok(), "{s:?}");
        for radix in [2, 8, 10, 16, 36] {
            let want = u64::from_str_radix(s, radix).ok();
            assert_eq!(
                parse_u64_radix(s, radix as u8).ok(),
                want,
                "{s:?} in {radix}"
            );
        }
        let digits = s.trim_start_matches(['+', '-']);
        if !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && s.len() - digits.len() < 2
        {
            assert_eq!(parse_i64(s), of(s.parse::<i64>()), "{s:?}");
            if !s.starts_with('-') {
                assert_eq!(parse_u64(s), of(s.parse::<u64>()), "{s:?}");
            }
        }
    }

    #[test]
    fn numbers_of_every_length_agree_with_rust() {
        let mut x = 7u64;
        for i in 0..60_000 {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let v = (x ^ (x >> 29)) >> (i % 64);
            for s in [
                format!("{v}"),
                format!("-{v}"),
                format!("+{v}"),
                format!("{v:x}"),
                format!("{v:o}"),
                format!("{v:b}"),
                format!("{v:030}"),
            ] {
                same(&s);
            }
        }
        for v in [
            i128::from(i64::MIN),
            i128::from(i64::MAX),
            i128::from(u64::MAX),
            0,
        ] {
            for d in -3..=3 {
                same(&(v + d).to_string());
                same(&format!("{:x}", (v + d).unsigned_abs()));
                same(&format!("{:o}", (v + d).unsigned_abs()));
                same(&format!("{:b}", (v + d).unsigned_abs()));
            }
        }
    }

    #[test]
    fn a_wrong_byte_at_any_place_is_refused() {
        for n in 0..70 {
            for plain in ["1".repeat(n), "0".repeat(n), "7".repeat(n)] {
                same(&plain);
                for at in 0..n {
                    for c in [
                        "/", ":", " ", "+", "-", "_", "g", "G", "@", "`", "a", "F", "\0", "\u{e9}",
                    ] {
                        same(&format!("{}{c}{}", &plain[..at], &plain[at + 1..]));
                    }
                }
            }
        }
        for s in ["", "+", "-", "+-1", "--1", "-0", "+0", "0x10", " 1", "1 "] {
            same(s);
        }
    }
}
