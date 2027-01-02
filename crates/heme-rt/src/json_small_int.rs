//! The pinned `std.Json` implementations for the remaining small integers.
//! Keep the JSON token boundary, range limit, cursor and failure payload in
//! the translated reader; converting a successful u64/i64 parse afterward
//! does not preserve those details on overflow.

use crate::json::{Bad, skip_ws};
use crate::made::root::{put_i64, put_u64};
use crate::{Json, json_bad_at, try_parse_signed_in, try_parse_uint_in};

#[inline(never)]
fn get_u32_slow(bytes: &[u8], at: &mut u64) -> Result<u32, Bad> {
    let start = skip_ws(bytes, *at);
    let mut value = 0;
    let next = try_parse_uint_in(bytes, start, u64::from(u32::MAX), &mut value);
    if next != 0 {
        *at = next;
        return Ok(value as u32);
    }
    Err(json_bad_at(bytes, at, start, "u32"))
}

impl Json for u32 {
    fn to_json(&self, out: &mut [u8], at: &mut u64) {
        put_u64(out, at, u64::from(*self));
    }

    #[inline(always)]
    fn from_json(bytes: &[u8], at: &mut u64) -> Result<Self, Bad> {
        Self::from_json_at(bytes, at, 0)
    }

    #[inline(always)]
    fn from_json_at(bytes: &[u8], at: &mut u64, _depth: u64) -> Result<Self, Bad> {
        let mut value = 0;
        let next = try_parse_uint_in(bytes, *at, u64::from(Self::MAX), &mut value);
        if next != 0 {
            *at = next;
            return Ok(value as Self);
        }
        get_u32_slow(bytes, at)
    }

    fn absent() -> Result<Self, Bad> {
        Ok(0)
    }
}

impl Json for u16 {
    fn to_json(&self, out: &mut [u8], at: &mut u64) {
        put_u64(out, at, u64::from(*self));
    }

    fn from_json(bytes: &[u8], at: &mut u64) -> Result<Self, Bad> {
        Self::from_json_at(bytes, at, 0)
    }

    fn from_json_at(bytes: &[u8], at: &mut u64, _depth: u64) -> Result<Self, Bad> {
        let start = skip_ws(bytes, *at);
        let mut value = 0;
        let next = try_parse_uint_in(bytes, start, u64::from(Self::MAX), &mut value);
        if next != 0 {
            *at = next;
            return Ok(value as Self);
        }
        Err(json_bad_at(bytes, at, start, "u16"))
    }

    fn absent() -> Result<Self, Bad> {
        Ok(0)
    }
}

macro_rules! signed_json {
    ($ty:ty) => {
        impl Json for $ty {
            fn to_json(&self, out: &mut [u8], at: &mut u64) {
                put_i64(out, at, i64::from(*self));
            }

            fn from_json(bytes: &[u8], at: &mut u64) -> Result<Self, Bad> {
                Self::from_json_at(bytes, at, 0)
            }

            fn from_json_at(bytes: &[u8], at: &mut u64, _depth: u64) -> Result<Self, Bad> {
                let start = skip_ws(bytes, *at);
                let mut value = 0;
                let next = try_parse_signed_in(
                    bytes,
                    start,
                    i64::from(Self::MIN),
                    i64::from(Self::MAX),
                    &mut value,
                );
                if next != 0 {
                    *at = next;
                    return Ok(value as Self);
                }
                Err(json_bad_at(bytes, at, start, stringify!($ty)))
            }

            fn absent() -> Result<Self, Bad> {
                Ok(0)
            }
        }
    };
}

signed_json!(i8);
signed_json!(i16);

#[cfg(test)]
mod tests {
    use crate::json::{self, Token};
    use crate::{Json, json_bad_at};

    fn check_int_bounds<T: Json + PartialEq + core::fmt::Debug>(
        low: (&str, T),
        high: (&str, T),
        under: &str,
        over: &str,
    ) {
        assert_eq!(json::decode::<T>(low.0).unwrap(), low.1);
        assert_eq!(json::decode::<T>(high.0).unwrap(), high.1);
        assert!(json::decode::<T>(under).is_err());
        assert!(json::decode::<T>(over).is_err());
    }

    // The small-integer clauses of std/json_tests.blood's bounds test.
    #[test]
    fn integers_number_text_negative_zero_and_swar_pull_small_integer_bounds() {
        check_int_bounds::<u16>(("0", 0), ("65535", 65535), "-1", "65536");
        check_int_bounds::<u32>(("0", 0), ("4294967295", 4294967295), "-1", "4294967296");
        check_int_bounds::<i8>(("-128", -128), ("127", 127), "-129", "128");
        check_int_bounds::<i16>(("-32768", -32768), ("32767", 32767), "-32769", "32768");
        let short = json::decode::<u16>("-0").unwrap_err();
        let word = json::decode::<u32>("-0").unwrap_err();
        assert_eq!(
            (short.at, &*short.expected, short.found),
            (0, "u16", Token::Number)
        );
        assert_eq!(
            (word.at, &*word.expected, word.found),
            (0, "u32", Token::Number)
        );
    }

    #[test]
    fn u32_fast_and_whitespace_paths_keep_the_checked_cursor() {
        let mut at = 1;
        assert_eq!(u32::from_json(b"x4294967295,0", &mut at).unwrap(), u32::MAX);
        assert_eq!(at, 11);
        at = 1;
        assert_eq!(u32::from_json_at(b"x  19,0", &mut at, 2).unwrap(), 19);
        assert_eq!(at, 5);
        let bytes = b"x  4294967296,0";
        at = 1;
        let got = u32::from_json_at(bytes, &mut at, 9).unwrap_err();
        let mut want_at = 1;
        let want = json_bad_at(bytes, &mut want_at, 3, "u32");
        assert_eq!(at, want_at);
        assert_eq!(
            (got.at, got.expected, got.found),
            (want.at, want.expected, want.found)
        );
    }
}
