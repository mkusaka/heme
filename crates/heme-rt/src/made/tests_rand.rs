//! Translated from `std.tests.rand`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rand_tests.blood
#[test]
#[cfg(test)]
fn random_live_bytes_handles_empty_single_chunk_boundary_and_multi_chunk_lengths() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::random::Live::provide();

        let empty: Vec<u8> = rt::sys::random::bytes(0)?;
        assert_eq!(empty.len() as u64, 0);
        let short: Vec<u8> = rt::sys::random::bytes(16)?;
        assert_eq!(short.len() as u64, 16);
        let exact: Vec<u8> = rt::sys::random::bytes(rt::RAND_MAX_ENTROPY)?;
        assert_eq!(exact.len() as u64, 256);
        let over: Vec<u8> = rt::sys::random::bytes(257)?;
        assert_eq!(over.len() as u64, 257);
        let a: Vec<u8> = rt::sys::random::bytes(600)?;
        let b: Vec<u8> = rt::sys::random::bytes(600)?;
        assert!(a.len() == 600 && b.len() == 600);
        assert!(a != b);
        assert!(load_u64_be(&a, 512) != load_u64_be(&b, 512));
        Ok(())
    });
}

// std/rand_tests.blood
#[test]
#[cfg(test)]
fn rand_entropy_into_appends_0_16_and_256_bytes_cleanly() {
    rt::testing::check(|| {
        let mut out: Vec<u8> = Vec::with_capacity(272);
        {
            rt::rand_entropy_into(0, &mut out)?;
            assert_eq!(out.len() as u64, 0);
            rt::rand_entropy_into(16, &mut out)?;
            assert_eq!(out.len() as u64, 16);
            rt::rand_entropy_into(rt::RAND_MAX_ENTROPY, &mut out)?;
            assert_eq!(out.len() as u64, 272);
        }
        assert!(load_u64_be(&out, 0) != load_u64_be(&out, 256));
        Ok(())
    });
}

// std/rand_tests.blood
#[test]
#[cfg(test)]
fn rng_range_u64_matches_rng_below_and_handles_full_u64_span_and_invalid_bounds() {
    rt::testing::check(|| {
        let mut ri: Rng = rt::rand::seeded(77);
        let before: Rng = rt::rand::seeded(77);
        assert_eq!(ri.range_u64(0, 0), 0);
        assert_eq!(ri.range_u64(5, 5), 5);
        assert_eq!(ri.range_u64(5, 2), 5);
        assert_eq!(ri.range_u64(u64::MAX, 0), u64::MAX);
        assert_eq!(ri.range_u64(u64::MAX, u64::MAX), u64::MAX);
        assert!(ri == before);
        let mut rz: Rng = rt::rand::seeded(0x61c8_8646_80b5_83eb);
        let mut rz_ref: Rng = rt::rand::seeded(0x61c8_8646_80b5_83eb);
        assert_eq!(rz.range_u64(10, 13), 10 + rz_ref.below(3));
        assert!(rz == rz_ref);
        let mut r: Rng = rt::rand::seeded(0xfeed_face_cafe_0002);
        let mut r_ref: Rng = rt::rand::seeded(0xfeed_face_cafe_0002);
        assert_eq!(r.range_u64(0, 1), 0);
        let _ = r_ref.below(1);
        assert_eq!(r.range_u64(42, 43), 42);
        let _ = r_ref.below(1);
        assert_eq!(r.range_u64(u64::MAX - 1, u64::MAX), u64::MAX - 1);
        let _ = r_ref.below(1);
        for _i in 0u64..256 {
            let v: u64 = r.range_u64(0, u64::MAX);
            assert!(v == r_ref.below(u64::MAX) && v < u64::MAX);
        }
        assert!(r == r_ref);
        let mut rc: Rng = rt::rand::seeded(12345);
        let mut mask: u64 = 0;
        for _i in 0u64..256 {
            let v: u64 = rc.range_u64(10, 16);
            assert!(v >= 10 && v < 16);
            mask = mask | (1u64 << (v - 10));
        }
        assert_eq!(mask, 0x3f);
        Ok(())
    });
}

// std/rand_tests.blood
#[test]
#[cfg(test)]
fn std_rand_below_fails_eio_on_short_or_oversized_random_bytes_reads() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::RandBelowFill::provide(0);

            assert_eq!(rt::rand::below(rt::rand::Bound(3))?, 0);
        }
        for &bad_len in [9u64, 0u64, 7u64].iter() {
            {
                let _layer_3 = rt::RandBelowWrongLen::provide(bad_len, 0, 0);

                assert!(rt::rand_below_fails_eio(rt::rand::Bound(3)));
            }
        }
        for &bad_len in [17u64, 15u64].iter() {
            {
                let _layer_5 = rt::RandBelowWrongLen::provide(8, 0xff, bad_len);

                assert!(rt::rand_below_fails_eio(rt::rand::Bound(3)));
            }
        }
        Ok(())
    });
}
