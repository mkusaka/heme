//! Translated from `std.tests.enc`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/enc_tests.blood
#[test]
#[cfg(test)]
fn hex_decode_fails_cleanly_on_short_output_buffer_without_mutating_out_or_trapping() {
    rt::testing::check(|| {
        let short = &mut rt::filled::<u8>(0xaa, 2)[..];
        let at_short: Option<u64> = match 'try_1: {
            let _ = match rt::enc::hex_decode("deadbeef", short) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(at_short == Some(4));
        assert!(short[0] == 0xaa && short[1] == 0xaa);
        let empty = &mut rt::filled::<u8>(0, 0)[..];
        assert_eq!(rt::enc::hex_decode("", empty)?, 0);
        let at_empty: Option<u64> = match 'try_2: {
            let _ = match rt::enc::hex_decode("00", empty) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(at_empty == Some(0));
        // Odd length still reports at s.len even when out is also short.
        // Odd length still reports at s.len even when out is also short.
        let at_odd: Option<u64> = match 'try_3: {
            let _ = match rt::enc::hex_decode("abcde", empty) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(at_odd == Some(5));
        // Exact-fit buffer succeeds.
        // Exact-fit buffer succeeds.
        let exact = &mut rt::filled::<u8>(0, 2)[..];
        assert_eq!(rt::enc::hex_decode("cafe", exact)?, 2);
        assert!(exact[0] == 0xca && exact[1] == 0xfe);
        Ok(())
    });
}

// std/enc_tests.blood
#[test]
#[cfg(test)]
fn hex_digit_lower_and_hex_digit_upper_match_hex_digit_in_for_all_nibbles() {
    rt::testing::check(|| {
        let lo: Str = Str::lit("0123456789abcdef");
        let hi: Str = Str::lit("0123456789ABCDEF");
        for i in 0u64..256 {
            let nib: u64 = i & 15;
            assert_eq!(rt::enc::hex_digit_lower(i), lo.as_bytes()[nib as usize]);
            assert_eq!(rt::enc::hex_digit_upper(i), hi.as_bytes()[nib as usize]);
            assert_eq!(
                rt::enc::hex_digit_lower(i),
                rt::enc::hex_digit_in(i, Case::Lower)
            );
            assert_eq!(
                rt::enc::hex_digit_upper(i),
                rt::enc::hex_digit_in(i, Case::Upper)
            );
        }
        Ok(())
    });
}

// std/enc_tests.blood
#[test]
#[cfg(test)]
fn is_lower_hex_byte_matches_all_256_bytes_and_is_lower_hex_validates_strings() {
    rt::testing::check(|| {
        assert!((*rt::enc_tests::IS_LOWER_HEX_CONST_OK));
        for i in 0u64..256 {
            let b: u8 = i as u8;
            let want: bool = (b >= b'0' && b <= b'9') || (b >= b'a' && b <= b'f');
            assert!(rt::enc::is_lower_hex_byte(b) == want);
        }
        assert!(!rt::enc::is_lower_hex_byte(b'/'));
        assert!(rt::enc::is_lower_hex_byte(b'0'));
        assert!(rt::enc::is_lower_hex_byte(b'9'));
        assert!(!rt::enc::is_lower_hex_byte(b':'));
        assert!(!rt::enc::is_lower_hex_byte(b'@'));
        assert!(!rt::enc::is_lower_hex_byte(b'A'));
        assert!(!rt::enc::is_lower_hex_byte(b'F'));
        assert!(!rt::enc::is_lower_hex_byte(b'`'));
        assert!(rt::enc::is_lower_hex_byte(b'a'));
        assert!(rt::enc::is_lower_hex_byte(b'f'));
        assert!(!rt::enc::is_lower_hex_byte(b'g'));
        // Empty string is vacuously valid; odd lengths and both SSO and heap strings are accepted.
        // Empty string is vacuously valid; odd lengths and both SSO and heap strings are accepted.
        assert!(rt::enc::is_lower_hex(""));
        assert!(rt::enc::is_lower_hex("0"));
        assert!(rt::enc::is_lower_hex("9"));
        assert!(rt::enc::is_lower_hex("a"));
        assert!(rt::enc::is_lower_hex("f"));
        assert!(rt::enc::is_lower_hex("abc"));
        assert!(rt::enc::is_lower_hex("0123456789abcdef"));
        assert!(rt::enc::is_lower_hex(
            "0123456789abcdef0123456789abcdef01234567"
        ));
        assert!(rt::enc::is_lower_hex(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        ));
        let mut all: Vec<u8> = Vec::with_capacity(256);
        for i in 0u64..256 {
            all.push(i as u8);
        }
        assert!(rt::enc::is_lower_hex(&rt::enc::hex_str(&all)));
        assert!(!rt::enc::is_lower_hex(&rt::enc::hex_str_in(
            &all,
            Case::Upper
        )));
        // Reject uppercase, ASCII boundary neighbors, prefixes, whitespace, and non-ASCII UTF-8.
        // Reject uppercase, ASCII boundary neighbors, prefixes, whitespace, and non-ASCII UTF-8.
        let bad: [Str; 17] = [
            Str::lit("A"),
            Str::lit("F"),
            Str::lit("0123456789ABCDEF"),
            Str::lit("deadBeeF"),
            Str::lit("/"),
            Str::lit(":"),
            Str::lit("`"),
            Str::lit("g"),
            Str::lit(" "),
            Str::lit("dead beef"),
            Str::lit("dead\n"),
            Str::lit("\t0"),
            Str::lit("0xdead"),
            Str::lit("é"),
            Str::lit("deadébeef"),
            Str::lit("G0123456789abcdef0123456789abcdef"),
            Str::lit("0123456789abcdef0123456789abcdefG"),
        ];
        for s in bad.iter() {
            assert!(!rt::enc::is_lower_hex(s));
        }
        assert!(!rt::enc::is_lower_hex("0123456789abcdefZ0123456789abcdef"));
        rt::enc_tests::check_hex_helpers_zero_alloc();
        Ok(())
    });
}
