//! Translated from `std.tests.simd`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/simd_tests.blood
#[test]
#[cfg(test)]
fn std_bytes_mask64_variants_find_byte3_store_u_16_32_64_le_slice_and_maskcarrier64_cover_exact_boundaries()
 {
    rt::testing::check(|| {
        let mut buf: [u8; 80] = [0x20; 80];
        for &(k, ch) in [
            (5u64, rt::simd_tests::CSV_DELIMS[0]),
            (36, rt::simd_tests::CSV_DELIMS[1]),
            (37, rt::simd_tests::CSV_DELIMS[2]),
            (68, rt::simd_tests::CSV_DELIMS[3]),
        ]
        .iter()
        {
            buf[k as usize] = ch;
        }
        assert_eq!(
            rt::bytes::mask64_4(&buf, 5, b',', b'"', b'\n', b'\r'),
            ((1u64 << 0) | (1u64 << 31) | (1u64 << 32) | (1u64 << 63))
        );
        assert_eq!(
            rt::bytes::mask64_3(&buf, 5, b',', b'"', b'\n'),
            ((1u64 << 0) | (1u64 << 31) | (1u64 << 32))
        );
        assert_eq!(
            rt::bytes::mask64_2(&buf, 5, b',', b'\r'),
            ((1u64 << 0) | (1u64 << 63))
        );
        assert_eq!(rt::bytes::mask64(&buf, 5, b'\n'), (1u64 << 32));
        for li in 0u64..64 {
            let mut single: [u8; 72] = [0x20; 72];
            single[(3 + li) as usize] = b'X';
            let want = 1u64 << li;
            assert_eq!(rt::bytes::mask64(&single, 3, b'X'), want);
            assert_eq!(rt::bytes::mask64_2(&single, 3, b'Y', b'X'), want);
            assert_eq!(rt::bytes::mask64_3(&single, 3, b'Y', b'Z', b'X'), want);
            assert_eq!(
                rt::bytes::mask64_4(&single, 3, b'Y', b'Z', b'W', b'X'),
                want
            );
            let v = U8x64::load(&single, 3);
            let (bits, hi) = rt::simd_tests::unpack_carrier64(&MaskCarrier64 {
                mask: v.eq(U8x64::splat(b'X')),
                vec: v,
            });
            assert_eq!(bits, want);
            assert_eq!(hi, (if li == 63 { b'X' } else { 0 }));
        }
        let mut far: [u8; 160] = [0x20; 160];
        far[95] = b';';
        far[159] = b'\n';
        assert_eq!(
            rt::bytes::find_byte3(&far, 0, far.len() as u64, b',', b';', b'\n'),
            95
        );
        assert_eq!(
            rt::bytes::find_byte3(&far, 96, far.len() as u64, b',', b';', b'\n'),
            159
        );
        assert_eq!(rt::bytes::find_byte3(&far, 96, 159, b',', b';', b'\n'), 159);
        {
            let dst = &mut rt::filled::<u8>(0xcc, 24)[..];
            store_u16_le(dst, 1, 0x1234);
            rt::simd_tests::assert_untouched(dst, 1, 2, &0xcc);
            assert_eq!(dst[1], 0x34);
            assert_eq!(dst[2], 0x12);
            store_u32_le(dst, 5, 0x89ab_cdef);
            assert_eq!(load_u32_le(dst, 5), 0x89ab_cdef);
            assert_eq!(dst[9], 0xcc);
            store_u64_le(dst, 11, 0x0123_4567_89ab_cdef);
            assert_eq!(load_u64_le(dst, 11), 0x0123_4567_89ab_cdef);
            assert_eq!(dst[19], 0xcc);
            Ok(())
        }
    });
}

// std/simd_tests.blood
#[test]
#[cfg(test)]
fn in_range_traps_requires_violation_when_lo_exceeds_hi() {
    rt::testing::check(|| {
        rt::simd_tests::trap_req(|| {
            let _ = U8x16::splat(0).in_range(10, 5);
        });
        rt::simd_tests::trap_req(|| {
            let _ = U8x32::splat(0).in_range(10, 5);
        });
        rt::simd_tests::trap_req(|| {
            let _ = U8x64::splat(0).in_range(10, 5);
        });
        Ok(())
    });
}
