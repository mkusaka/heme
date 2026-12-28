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
fn base64_encode_into_matches_reference_across_alphabets_tails_bulk_boundaries_and_zero_allocs() {
    rt::testing::check(|| {
        assert!((*rt::enc_tests::B64_ENCODE_INTO_CONST_OK));
        let alphabets: [Base64; 4] = [
            Base64::Standard,
            Base64::StandardNoPad,
            Base64::Url,
            Base64::UrlNoPad,
        ];
        let mut raw: Vec<u8> = Vec::with_capacity(1600);
        for i in 0u64..1600 {
            raw.push(((i * 53 + 17) & 255) as u8);
        }
        let rv = &raw[..];
        // Empty input into an empty slice succeeds without allocating or writing.
        // Empty input into an empty slice succeeds without allocating or writing.
        let mut bytes_out: Bytes = vec![0; 100];
        for &a in alphabets.iter() {
            assert_eq!(rt::enc::base64_encoded_len(0, a), 0);
            let empty_dst = &mut bytes_out[..0];
            assert_eq!(
                rt::enc_tests::budget_base64_encode_into(b"", a, empty_dst),
                0
            );
        }
        // Lengths 0..=64 cover all pad residues, bulk8 (24/28), and the 48-byte PEM line chunk.
        // Lengths 0..=64 cover all pad residues, bulk8 (24/28), and the 48-byte PEM line chunk.
        for len in 0u64..65 {
            for &a in alphabets.iter() {
                let want: Str = rt::enc_tests::ref_b64_encode(rv, len, a);
                let need: u64 = rt::enc::base64_encoded_len(len, a);
                assert_eq!(need, want.len() as u64);
                bytes_out[need as usize] = 0xA5;
                {
                    let dst = &mut bytes_out[..(need + 1) as usize];
                    let wrote: u64 =
                        rt::enc_tests::budget_base64_encode_into(&rv[..len as usize], a, dst);
                    assert_eq!(wrote, need);
                }
                assert_eq!(
                    &*bytes_to_str(&(&bytes_out)[..need as usize]).unwrap_or_default(),
                    &*want
                );
                assert_eq!(bytes_out[need as usize], 0xA5);
            }
        }
        // Bulk512 boundary: exact 1536 B (no +4 headroom) and 1600 B (> 1540 B).
        // Bulk512 boundary: exact 1536 B (no +4 headroom) and 1600 B (> 1540 B).
        let mut exact: Vec<u8> = Vec::with_capacity(1536);
        for i in 0u64..1536 {
            exact.push(rv[i as usize]);
        }
        let mut vec_out: Vec<u8> = vec![0x5A; 2200];
        for &a in alphabets.iter() {
            let want_ex: Str = rt::enc_tests::ref_b64_encode(&exact, 1536, a);
            let need_ex: u64 = rt::enc::base64_encoded_len(1536, a);
            assert_eq!(need_ex, want_ex.len() as u64);
            {
                let guard = &mut vec_out[need_ex as usize..(need_ex + 1) as usize];
                guard[0] = 0x5A;
            }
            {
                let dst = &mut vec_out[..need_ex as usize];
                assert_eq!(
                    rt::enc_tests::budget_base64_encode_into(&exact, a, dst),
                    need_ex
                );
            }
            assert_eq!(
                &*bytes_to_str(&(&vec_out)[..need_ex as usize]).unwrap_or_default(),
                &*want_ex
            );
            assert_eq!((&vec_out)[need_ex as usize], 0x5A);
            let want_big: Str = rt::enc_tests::ref_b64_encode(rv, 1600, a);
            let need_big: u64 = rt::enc::base64_encoded_len(1600, a);
            assert_eq!(need_big, want_big.len() as u64);
            {
                let guard = &mut vec_out[need_big as usize..(need_big + 1) as usize];
                guard[0] = 0x5A;
            }
            {
                let dst = &mut vec_out[..need_big as usize];
                assert_eq!(
                    rt::enc_tests::budget_base64_encode_into(rv, a, dst),
                    need_big
                );
            }
            assert_eq!(
                &*bytes_to_str(&(&vec_out)[..need_big as usize]).unwrap_or_default(),
                &*want_big
            );
            assert_eq!((&vec_out)[need_big as usize], 0x5A);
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
