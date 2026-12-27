//! Translated from `std.tests.enc`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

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
