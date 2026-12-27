//! Translated from `std.tests.text_builder`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/builder_tests.blood
#[test]
#[cfg(test)]
fn const_evaluation_produces_the_exact_utf_8_string() {
    rt::testing::check(|| {
        assert_eq!(&*(*rt::text::builder_tests::CONST_SAMPLE), "v=42,-7é😀");
        Ok(())
    });
}

// std/text/builder_tests.blood
#[test]
#[cfg(test)]
fn push_str_push_str_range_push_line_push_byte_push_ascii_and_traits() {
    rt::testing::check(|| {
        let mut b: Builder = rt::Builder::from_str("hello");
        {
            let c = rt::text::Ascii(b' ');
            b.push_ascii(c)
        };
        let src: Str = Str::lit("aé€😀z");
        b.push_str_range(&src, 1, 2);
        b.push_str_range(&src, 3, 7);
        b.push_str_range(&src, 10, 0);
        b.push_str_range(&src, 0, 0);
        b.push_line("!");
        b.push_line("");
        b.push_bool(true);
        {
            let byte = b'/';
            b.push_byte(byte)
        };
        b.push_bool(false);
        let want: Str = Str::lit("hello é€😀!\n\ntrue/false");
        assert_eq!(&*b.to_str(), &*want);
        assert_eq!(b.len(), want.len() as u64);
        assert!(!b.is_empty());
        assert_eq!(b.byte(0), b'h');
        assert_eq!(b.byte(b.len() - 1), b'e');
        assert_eq!(&*rt::text(&[&b]), &*want);
        let mut other: Builder = rt::Builder::with_capacity(512);
        other.push_str(&want);
        assert!(b == other);
        let empty_b: Builder = rt::Builder::new();
        assert_eq!(&*rt::text(&[&empty_b]), "");
        assert!(b != empty_b);
        // to_str returns an independent owned string unaffected by later mutation.
        // to_str returns an independent owned string unaffected by later mutation.
        let mut long_b: Builder = rt::Builder::with_capacity(128);
        long_b.push_str("0123456789abcdef0123456789abcdef");
        let snap: Str = long_b.to_str();
        long_b.zeroize();
        assert!(long_b.is_empty() && long_b.capacity() >= 128);
        long_b.push_str("replaced");
        assert_eq!(&*snap, "0123456789abcdef0123456789abcdef");
        assert_eq!(&*long_b.finish(), "replaced");
        Ok(())
    });
}

// std/text/builder_tests.blood
#[test]
#[cfg(test)]
fn push_char_and_push_scalar_cover_1_4_byte_edges_nul_surrogates_and_past_unicode() {
    rt::testing::check(|| {
        let mut b: Builder = rt::Builder::new();
        // 1-byte (including embedded NUL), 2-byte, 3-byte (beside surrogates), 4-byte edges.
        // 1-byte (including embedded NUL), 2-byte, 3-byte (beside surrogates), 4-byte edges.
        let valid_cps: Vec<u32> = vec![
            0, 0x7F, 0x80, 0xE9, 0x7FF, 0x800, 0x20AC, 0xD7FF, 0xE000, 0xFFFD, 0xFFFF, 0x10000,
            0x1F600, 0x10FFFF,
        ];
        let want_lens: Vec<u64> = vec![1, 1, 2, 2, 2, 3, 3, 3, 3, 3, 3, 4, 4, 4];
        let mut total: u64 = 0;
        for i in 0..valid_cps.len() as u64 {
            let cp: u32 = valid_cps[i as usize];
            let wrote: u64 = b.push_scalar(cp);
            assert_eq!(wrote, want_lens[i as usize]);
            total += wrote;
        }
        assert_eq!(b.len(), total);
        let s: Str = b.finish();
        assert!(rt::bytes::is_valid_utf8(s.as_bytes()));
        assert!(s.as_bytes()[0] == 0 && s.as_bytes()[1] == 0x7F);
        // push_char matches push_scalar on the same boundary scalars.
        // push_char matches push_scalar on the same boundary scalars.
        let mut bc: Builder = rt::Builder::new();
        for i in 0..valid_cps.len() as u64 {
            bc.push_char(rt::text::Char(valid_cps[i as usize]));
        }
        assert_eq!(&*bc.finish(), &*s);
        // Surrogates and values above U+10FFFF emit U+FFFD (EF BF BD).
        // Surrogates and values above U+10FFFF emit U+FFFD (EF BF BD).
        let invalid_cps: Vec<u32> =
            vec![0xD800, 0xDBFF, 0xDC00, 0xDFFF, 0x110000, 0x110001, u32::MAX];
        let mut bi: Builder = rt::Builder::new();
        for i in 0..invalid_cps.len() as u64 {
            assert_eq!(bi.push_scalar(invalid_cps[i as usize]), 3);
        }
        let out: Str = bi.finish();
        assert_eq!(out.len() as u64, invalid_cps.len() as u64 * 3);
        for i in 0..invalid_cps.len() as u64 {
            let off: u64 = i * 3;
            assert!(
                out.as_bytes()[off as usize] == 0xEF
                    && out.as_bytes()[(off + 1) as usize] == 0xBF
                    && out.as_bytes()[(off + 2) as usize] == 0xBD
            );
        }
        Ok(())
    });
}

// std/text/builder_tests.blood
#[test]
#[cfg(test)]
fn from_bytes_push_utf8_and_push_utf8_lossy_handle_valid_and_malformed_utf_8() {
    rt::testing::check(|| {
        let mut seed: Bytes = Bytes::new();
        rt::push_bytes(&mut seed, "héllo-😀".as_bytes());
        let mut b: Builder = rt::Builder::from_bytes(seed)?;
        b.push_utf8(b" world")?;
        assert_eq!(&*b.to_str(), "héllo-😀 world");
        // Overlong encodings (2-, 3-, 4-byte), surrogates, > U+10FFFF, truncated, lone continuation.
        // Overlong encodings (2-, 3-, 4-byte), surrogates, > U+10FFFF, truncated, lone continuation.
        let over2a: [u8; 2] = [0xC0, 0xAF];
        let over2b: [u8; 2] = [0xC1, 0xBF];
        let over3a: [u8; 3] = [0xE0, 0x80, 0xAF];
        let over3b: [u8; 3] = [0xE0, 0x9F, 0xBF];
        let over4a: [u8; 4] = [0xF0, 0x80, 0x80, 0xAF];
        let over4b: [u8; 4] = [0xF0, 0x8F, 0xBF, 0xBF];
        let sur_lo: [u8; 3] = [0xED, 0xA0, 0x80];
        let sur_hi: [u8; 3] = [0xED, 0xBF, 0xBF];
        let past_u: [u8; 4] = [0xF4, 0x90, 0x80, 0x80];
        let bad_ld: [u8; 1] = [0xF5];
        let bad_ff: [u8; 1] = [0xFF];
        let trunc2: [u8; 1] = [0xC3];
        let trunc3: [u8; 2] = [0xE2, 0x82];
        let trunc4: [u8; 3] = [0xF0, 0x9F, 0x98];
        let cont: [u8; 1] = [0x80];
        let prefixed: [u8; 4] = [b'o', b'k', 0xFF, b'!'];
        let keep: Str = Str::lit("héllo-😀 world");
        // Malformed offsets match std.bytes.utf8_step / std.bytes.validate_utf8 (the first invalid byte).
        // Malformed offsets match std.bytes.utf8_step / std.bytes.validate_utf8 (the first invalid byte).
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &over2a, 0, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &over2b, 0, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &over3a, 1, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &over3b, 1, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &over4a, 1, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &over4b, 1, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &sur_lo, 1, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &sur_hi, 1, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &past_u, 1, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &bad_ld, 0, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &bad_ff, 0, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &trunc2, 1, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &trunc3, 2, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &trunc4, 3, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &cont, 0, &keep);
        rt::text::builder_tests::check_push_utf8_malformed(&mut b, &prefixed, 2, &keep);
        rt::text::builder_tests::check_from_bytes_malformed(&over2a, 0);
        rt::text::builder_tests::check_from_bytes_malformed(&sur_lo, 1);
        rt::text::builder_tests::check_from_bytes_malformed(&past_u, 1);
        rt::text::builder_tests::check_from_bytes_malformed(&trunc4, 3);
        rt::text::builder_tests::check_from_bytes_malformed(&prefixed, 2);
        // Lossy append matches std.text.from_utf8_lossy on valid, mixed, and mid-sequence invalid inputs.
        // Lossy append matches std.text.from_utf8_lossy on valid, mixed, and mid-sequence invalid inputs.
        let mixed: [u8; 10] = [b'a', b'b', 0xC0, 0xAF, b'c', 0xED, 0xA0, 0x80, 0xF0, 0x9F];
        let pref_trunc: [u8; 4] = [b'o', b'k', 0xE2, 0x82];
        let mut lb: Builder = rt::Builder::from_str("pre:");
        lb.push_utf8_lossy("café:".as_bytes());
        lb.push_utf8_lossy(&over3a);
        lb.push_utf8_lossy(&sur_lo);
        lb.push_utf8_lossy(&past_u);
        lb.push_utf8_lossy(&trunc2);
        lb.push_utf8_lossy(&trunc3);
        lb.push_utf8_lossy(&trunc4);
        lb.push_utf8_lossy(&pref_trunc);
        lb.push_utf8_lossy(&mixed);
        lb.push_utf8_lossy(b":end");
        let got_lossy: Str = lb.finish();
        let want_lossy: Str = rt::text(&[
            &"pre:café:",
            &rt::text::from_utf8_lossy(&over3a),
            &rt::text::from_utf8_lossy(&sur_lo),
            &rt::text::from_utf8_lossy(&past_u),
            &rt::text::from_utf8_lossy(&trunc2),
            &rt::text::from_utf8_lossy(&trunc3),
            &rt::text::from_utf8_lossy(&trunc4),
            &rt::text::from_utf8_lossy(&pref_trunc),
            &rt::text::from_utf8_lossy(&mixed),
            &":end",
        ]);
        assert!(rt::bytes::is_valid_utf8(got_lossy.as_bytes()));
        assert_eq!(&*got_lossy, &*want_lossy);
        // into_bytes round-trips valid UTF-8 bytes without loss.
        // into_bytes round-trips valid UTF-8 bytes without loss.
        let raw_out: Bytes = b.into_bytes();
        assert_eq!(&*bytes_to_str(&raw_out)?, &*keep);
        Ok(())
    });
}

// std/text/builder_tests.blood
#[test]
#[cfg(test)]
fn sso_boundary_lengths_growth_reserve_and_zero_alloc_finish_reuse() {
    rt::testing::check(|| {
        // Exercise lengths 0..=80 across the 23/24-byte SSO and 64-byte initial Bytes block boundaries.
        // Exercise lengths 0..=80 across the 23/24-byte SSO and 64-byte initial Bytes block boundaries.
        for n in 0u64..81 {
            let want: Str = rt::text::repeat("x", n);
            let mut b: Builder = rt::Builder::with_capacity(n);
            for _ in 0..n {
                {
                    let byte = b'x';
                    b.push_byte(byte)
                };
            }
            assert_eq!(b.len(), n);
            assert_eq!(&*b.to_str(), &*want);
            assert_eq!(&*b.finish(), &*want);
        }
        // Reserve grows and keeps prior contents.
        // Reserve grows and keeps prior contents.
        let mut g: Builder = rt::Builder::from_str("abc");
        g.reserve(200);
        assert!(g.capacity() >= 203);
        let cap_after: u64 = g.capacity();
        for _ in 0u64..200 {
            g.push_byte(b'y');
        }
        assert!(g.capacity() == cap_after && g.len() == 203);
        // Zero-copy finish transfers ownership with zero heap allocations.
        // Zero-copy finish transfers ownership with zero heap allocations.
        let mut pre: Builder = rt::Builder::with_capacity(128);
        pre.push_str("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ");
        let finished: Str = rt::text::builder_tests::budget_finish_non_empty(pre);
        assert_eq!(
            &*finished,
            "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
        );
        // Repeated clear-and-reuse stays within the reserved block with zero heap allocations.
        // Repeated clear-and-reuse stays within the reserved block with zero heap allocations.
        let mut reuse: Builder = rt::Builder::with_capacity(128);
        for i in 0u64..16 {
            let head: Str =
                rt::text::builder_tests::budget_reuse_cycle(&mut reuse, "item", 0 - i as i64, i);
            assert_eq!(&*head, "item");
        }
        Ok(())
    });
}

// std/text/builder_tests.blood
#[test]
#[cfg(test)]
fn invalid_utf_8_boundaries_non_ascii_push_byte_and_capacity_overflow_trap() {
    rt::testing::check(|| {
        // Hide runtime-trapping inputs from the static contract checker.
        // Hide runtime-trapping inputs from the static contract checker.
        let z0: u64 = now_ns() >> 63;
        let hi128: u8 = 128 + z0 as u8;
        let hi255: u8 = 255 - z0 as u8;
        let umax: u64 = u64::MAX - z0;
        let four: u64 = 4 + z0;
        let two: u64 = 2 + z0;
        let one: u64 = 1 + z0;
        let zero: u64 = z0;
        // Non-ASCII byte rejected by push_byte.
        // Non-ASCII byte rejected by push_byte.
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::new();
            b.push_byte(hi128);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::new();
            b.push_byte(hi255);
        });
        // truncate inside a multi-byte scalar.
        // truncate inside a multi-byte scalar.
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::from_str("aé€😀");
            b.truncate(2);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::from_str("aé€😀");
            b.truncate(4);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::from_str("aé€😀");
            b.truncate(9);
        });
        // push_str_range on invalid boundaries, out-of-bounds, and overflow.
        // push_str_range on invalid boundaries, out-of-bounds, and overflow.
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::new();
            b.push_str_range("é", one, one);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::new();
            b.push_str_range("é", zero, one);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::new();
            b.push_str_range("é", one, zero);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::new();
            b.push_str_range("abc", four, zero);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::new();
            b.push_str_range("abc", two, two);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::new();
            b.push_str_range("abc", one, umax);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut b: Builder = rt::Builder::new();
            b.push_str_range("abc", umax, one);
        });
        // byte past end traps bounds_check.
        // byte past end traps bounds_check.
        rt::testing::expect_trap_msg("bounds_check", || {
            let b: Builder = rt::Builder::from_str("hi");
            let _ = b.byte(two);
        });
        // Capacity overflow and unsatisfiable capacities trap cleanly.
        // Capacity overflow and unsatisfiable capacities trap cleanly.
        let cap_huge: u64 = (1u64 << 48) + z0;
        rt::testing::expect_trap(|| {
            let _ = rt::Builder::with_capacity(umax);
        });
        rt::testing::expect_trap(|| {
            let _ = rt::Builder::with_capacity(cap_huge);
        });
        rt::testing::expect_trap_msg("integer_overflow", || {
            let mut b: Builder = rt::Builder::from_str("x");
            b.reserve(umax);
        });
        rt::testing::expect_trap(|| {
            let mut b: Builder = rt::Builder::new();
            b.reserve(umax);
        });
        Ok(())
    });
}
