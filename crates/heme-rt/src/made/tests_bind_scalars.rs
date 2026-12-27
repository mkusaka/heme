//! Translated from `std.tests.bind_scalars`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bind/scalars_tests.blood
#[test]
#[cfg(test)]
fn read_uleb128_round_trips_boundaries_accepts_overlong_10b_and_separates_truncation_from_overflow()
{
    rt::testing::check(|| {
        let empty: [u8; 0] = [];
        let s_empty: VarintStatus = rt::scalars_tests::read_uleb128_zero_alloc(&empty, 0);
        assert!(s_empty == VarintStatus::Truncated);
        assert!(s_empty == VarintStatus::Truncated); // Copy check
        let one: [u8; 2] = [0x7f, 0xff];
        assert!(
            rt::scalars_tests::read_uleb128_zero_alloc(&one, 0)
                == (VarintStatus::Ok {
                    value: 127,
                    next: 1
                })
        );
        assert!(rt::scalars_tests::read_uleb128_zero_alloc(&one, 2) == VarintStatus::Truncated);
        assert!(rt::scalars_tests::read_uleb128_zero_alloc(&one, 99) == VarintStatus::Truncated);
        assert!(
            rt::scalars_tests::read_uleb128_zero_alloc(&one, u64::MAX) == VarintStatus::Truncated
        );
        // Round-trip every 1..=10-byte u64 boundary at non-zero offsets with trailing sentinel bytes.
        // Round-trip every 1..=10-byte u64 boundary at non-zero offsets with trailing sentinel bytes.
        let cases: [u64; 21] = [
            0,
            1,
            127,
            128,
            16383,
            16384,
            (1u64 << 21) - 1,
            1u64 << 21,
            (1u64 << 28) - 1,
            1u64 << 28,
            (1u64 << 35) - 1,
            1u64 << 35,
            (1u64 << 42) - 1,
            1u64 << 42,
            (1u64 << 49) - 1,
            1u64 << 49,
            (1u64 << 56) - 1,
            1u64 << 56,
            (1u64 << 63) - 1,
            1u64 << 63,
            u64::MAX,
        ];
        for &v in cases.iter() {
            let mut scratch: [u8; 16] = [0xff; 16];
            let n: u64 = rt::bind::put_u64_varint(&mut scratch, 3, v);
            assert!(
                rt::scalars_tests::read_uleb128_zero_alloc(&scratch, 3)
                    == (VarintStatus::Ok {
                        value: v,
                        next: 3 + n
                    })
            );
            assert!(
                rt::scalars_tests::read_uleb128_zero_alloc(&scratch[..(3 + n) as usize], 3)
                    == (VarintStatus::Ok {
                        value: v,
                        next: 3 + n
                    })
            );
            if n > 1 {
                assert!(
                    rt::scalars_tests::read_uleb128_zero_alloc(&scratch[..(3 + n - 1) as usize], 3)
                        == VarintStatus::Truncated
                );
            }
        }
        // Non-canonical (overlong) zero-padded encodings up to 10 bytes are accepted.
        // Non-canonical (overlong) zero-padded encodings up to 10 bytes are accepted.
        assert!(
            rt::scalars_tests::read_uleb128_zero_alloc(&[0x80, 0x00], 0)
                == (VarintStatus::Ok { value: 0, next: 2 })
        );
        assert!(
            rt::scalars_tests::read_uleb128_zero_alloc(&[0x81, 0x80, 0x00, 0x99], 0)
                == (VarintStatus::Ok { value: 1, next: 3 })
        );
        let zero10: [u8; 10] = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00];
        assert!(
            rt::scalars_tests::read_uleb128_zero_alloc(&zero10, 0)
                == (VarintStatus::Ok { value: 0, next: 10 })
        );
        let hi10: [u8; 10] = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01];
        assert!(
            rt::scalars_tests::read_uleb128_zero_alloc(&hi10, 0)
                == (VarintStatus::Ok {
                    value: 1u64 << 63,
                    next: 10
                })
        );
        // Truncation at lengths 1..=9 of unterminated continuation bytes.
        // Truncation at lengths 1..=9 of unterminated continuation bytes.
        let cont10: [u8; 10] = [0x80; 10];
        for k in 1u64..10 {
            assert!(
                rt::scalars_tests::read_uleb128_zero_alloc(&cont10[..k as usize], 0)
                    == VarintStatus::Truncated
            );
        }
        // Overflow on 10th byte > 1 (including continuation bit 0x80 with or without an 11th byte).
        // Overflow on 10th byte > 1 (including continuation bit 0x80 with or without an 11th byte).
        assert!(rt::scalars_tests::read_uleb128_zero_alloc(&cont10, 0) == VarintStatus::Overflow);
        let ov_bytes: [u8; 4] = [0x02, 0x7f, 0x80, 0xff];
        for &last in ov_bytes.iter() {
            let bad: [u8; 10] = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, last];
            assert!(rt::scalars_tests::read_uleb128_zero_alloc(&bad, 0) == VarintStatus::Overflow);
        }
        let over11: [u8; 11] = [
            0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00,
        ];
        assert!(rt::scalars_tests::read_uleb128_zero_alloc(&over11, 0) == VarintStatus::Overflow);
        Ok(())
    });
}
