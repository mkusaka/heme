//! Translated from `std.tests.num`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num_tests.blood
#[test]
#[cfg(test)]
fn unsigned_wrapping_neg_handles_zero_one_midpoint_and_max_across_all_widths() {
    rt::testing::check(|| {
        assert!((*rt::num_tests::CONST_WRAPPING_NEG_OK));
        // u8
        // u8
        assert_eq!(std::hint::black_box::<u8>(0).wrapping_neg(), 0);
        assert_eq!(std::hint::black_box::<u8>(1).wrapping_neg(), u8::MAX);
        assert_eq!(std::hint::black_box::<u8>(2).wrapping_neg(), u8::MAX - 1);
        assert_eq!(std::hint::black_box::<u8>(0x7f).wrapping_neg(), 0x81);
        assert_eq!(std::hint::black_box::<u8>(0x80).wrapping_neg(), 0x80);
        assert_eq!(std::hint::black_box::<u8>(0x81).wrapping_neg(), 0x7f);
        assert_eq!(std::hint::black_box::<u8>(u8::MAX - 1).wrapping_neg(), 2);
        assert_eq!(std::hint::black_box::<u8>(u8::MAX).wrapping_neg(), 1);
        assert_eq!(std::hint::black_box::<u8>(1).wrapping_neg(), u8::MAX);
        // u16
        // u16
        assert_eq!(std::hint::black_box::<u16>(0).wrapping_neg(), 0);
        assert_eq!(std::hint::black_box::<u16>(1).wrapping_neg(), u16::MAX);
        assert_eq!(std::hint::black_box::<u16>(2).wrapping_neg(), u16::MAX - 1);
        assert_eq!(std::hint::black_box::<u16>(0x7fff).wrapping_neg(), 0x8001);
        assert_eq!(std::hint::black_box::<u16>(0x8000).wrapping_neg(), 0x8000);
        assert_eq!(std::hint::black_box::<u16>(0x8001).wrapping_neg(), 0x7fff);
        assert_eq!(std::hint::black_box::<u16>(u16::MAX - 1).wrapping_neg(), 2);
        assert_eq!(std::hint::black_box::<u16>(u16::MAX).wrapping_neg(), 1);
        assert_eq!(std::hint::black_box::<u16>(1).wrapping_neg(), u16::MAX);
        // u32
        // u32
        assert_eq!(std::hint::black_box::<u32>(0).wrapping_neg(), 0);
        assert_eq!(std::hint::black_box::<u32>(1).wrapping_neg(), u32::MAX);
        assert_eq!(std::hint::black_box::<u32>(2).wrapping_neg(), u32::MAX - 1);
        assert_eq!(
            std::hint::black_box::<u32>(0x7fff_ffff).wrapping_neg(),
            0x8000_0001
        );
        assert_eq!(
            std::hint::black_box::<u32>(0x8000_0000).wrapping_neg(),
            0x8000_0000
        );
        assert_eq!(
            std::hint::black_box::<u32>(0x8000_0001).wrapping_neg(),
            0x7fff_ffff
        );
        assert_eq!(std::hint::black_box::<u32>(u32::MAX - 1).wrapping_neg(), 2);
        assert_eq!(std::hint::black_box::<u32>(u32::MAX).wrapping_neg(), 1);
        assert_eq!(std::hint::black_box::<u32>(1).wrapping_neg(), u32::MAX);
        // u64
        // u64
        assert_eq!(std::hint::black_box::<u64>(0).wrapping_neg(), 0);
        assert_eq!(std::hint::black_box::<u64>(1).wrapping_neg(), u64::MAX);
        assert_eq!(std::hint::black_box::<u64>(2).wrapping_neg(), u64::MAX - 1);
        assert_eq!(
            std::hint::black_box::<u64>(0x7fff_ffff_ffff_ffff).wrapping_neg(),
            0x8000_0000_0000_0001
        );
        assert_eq!(
            std::hint::black_box::<u64>(0x8000_0000_0000_0000).wrapping_neg(),
            0x8000_0000_0000_0000
        );
        assert_eq!(
            std::hint::black_box::<u64>(0x8000_0000_0000_0001).wrapping_neg(),
            0x7fff_ffff_ffff_ffff
        );
        assert_eq!(std::hint::black_box::<u64>(u64::MAX - 1).wrapping_neg(), 2);
        assert_eq!(std::hint::black_box::<u64>(u64::MAX).wrapping_neg(), 1);
        assert_eq!(std::hint::black_box::<u64>(1).wrapping_neg(), u64::MAX);
        Ok(())
    });
}

// std/num_tests.blood
#[test]
#[cfg(test)]
fn signed_wrapping_neg_handles_zero_unit_max_and_wraps_min_to_itself_across_all_widths() {
    rt::testing::check(|| {
        // i8
        // i8
        assert_eq!(std::hint::black_box::<i8>(0).wrapping_neg(), 0);
        assert_eq!(std::hint::black_box::<i8>(1).wrapping_neg(), -1);
        assert_eq!(std::hint::black_box::<i8>(-1).wrapping_neg(), 1);
        assert_eq!(std::hint::black_box::<i8>(42).wrapping_neg(), -42);
        assert_eq!(std::hint::black_box::<i8>(-42).wrapping_neg(), 42);
        assert_eq!(
            std::hint::black_box::<i8>(i8::MAX).wrapping_neg(),
            i8::MIN + 1
        );
        assert_eq!(
            std::hint::black_box::<i8>(i8::MIN + 1).wrapping_neg(),
            i8::MAX
        );
        assert_eq!(std::hint::black_box::<i8>(i8::MIN).wrapping_neg(), i8::MIN);
        assert_eq!(std::hint::black_box::<i8>(i8::MIN).wrapping_neg(), i8::MIN);
        // i16
        // i16
        assert_eq!(std::hint::black_box::<i16>(0).wrapping_neg(), 0);
        assert_eq!(std::hint::black_box::<i16>(1).wrapping_neg(), -1);
        assert_eq!(std::hint::black_box::<i16>(-1).wrapping_neg(), 1);
        assert_eq!(std::hint::black_box::<i16>(12345).wrapping_neg(), -12345);
        assert_eq!(
            std::hint::black_box::<i16>(i16::MAX).wrapping_neg(),
            i16::MIN + 1
        );
        assert_eq!(
            std::hint::black_box::<i16>(i16::MIN + 1).wrapping_neg(),
            i16::MAX
        );
        assert_eq!(
            std::hint::black_box::<i16>(i16::MIN).wrapping_neg(),
            i16::MIN
        );
        assert_eq!(
            std::hint::black_box::<i16>(i16::MIN).wrapping_neg(),
            i16::MIN
        );
        // i32
        // i32
        assert_eq!(std::hint::black_box::<i32>(0).wrapping_neg(), 0);
        assert_eq!(std::hint::black_box::<i32>(1).wrapping_neg(), -1);
        assert_eq!(std::hint::black_box::<i32>(-1).wrapping_neg(), 1);
        assert_eq!(
            std::hint::black_box::<i32>(123_456_789).wrapping_neg(),
            -123_456_789
        );
        assert_eq!(
            std::hint::black_box::<i32>(i32::MAX).wrapping_neg(),
            i32::MIN + 1
        );
        assert_eq!(
            std::hint::black_box::<i32>(i32::MIN + 1).wrapping_neg(),
            i32::MAX
        );
        assert_eq!(
            std::hint::black_box::<i32>(i32::MIN).wrapping_neg(),
            i32::MIN
        );
        assert_eq!(
            std::hint::black_box::<i32>(i32::MIN).wrapping_neg(),
            i32::MIN
        );
        // i64
        // i64
        assert_eq!(std::hint::black_box::<i64>(0).wrapping_neg(), 0);
        assert_eq!(std::hint::black_box::<i64>(1).wrapping_neg(), -1);
        assert_eq!(std::hint::black_box::<i64>(-1).wrapping_neg(), 1);
        assert_eq!(
            std::hint::black_box::<i64>(0x0123_4567_89ab_cdef).wrapping_neg(),
            -0x0123_4567_89ab_cdef
        );
        assert_eq!(
            std::hint::black_box::<i64>(i64::MAX).wrapping_neg(),
            i64::MIN + 1
        );
        assert_eq!(
            std::hint::black_box::<i64>(i64::MIN + 1).wrapping_neg(),
            i64::MAX
        );
        assert_eq!(
            std::hint::black_box::<i64>(i64::MIN).wrapping_neg(),
            i64::MIN
        );
        assert_eq!(
            std::hint::black_box::<i64>(i64::MIN).wrapping_neg(),
            i64::MIN
        );
        Ok(())
    });
}

// std/num_tests.blood
#[test]
#[cfg(test)]
fn wrapping_neg_is_an_involution_additive_inverse_and_matches_wrapping_sub_for_all_8_bit_values() {
    rt::testing::check(|| {
        for raw in 0u16..256 {
            let u = std::hint::black_box::<u8>(raw as u8);
            let nu = u.wrapping_neg();
            assert_eq!(nu, u.wrapping_neg());
            assert_eq!(nu, 0u8.wrapping_sub(u));
            assert_eq!(u.wrapping_add(nu), 0);
            assert_eq!(nu.wrapping_add(u), 0);
            assert_eq!(nu.wrapping_neg(), u);
            let u_checked: Option<u8> = match 'try_2: {
                Ok(Some(match u.checked_neg().ok_or(Overflow {}) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(Overflow {}) => None,
            };
            if u == 0 {
                assert!(u_checked == Some(nu));
            } else {
                assert!(matches!(u_checked, None));
            }
            let s = std::hint::black_box::<i8>(raw as u8 as i8);
            let ns = s.wrapping_neg();
            assert_eq!(ns, s.wrapping_neg());
            assert_eq!(ns, 0i8.wrapping_sub(s));
            assert_eq!(s.wrapping_add(ns), 0);
            assert_eq!(ns.wrapping_add(s), 0);
            assert_eq!(ns.wrapping_neg(), s);
            let s_checked: Option<i8> = match 'try_3: {
                Ok(Some(match s.checked_neg().ok_or(Overflow {}) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(Overflow {}) => None,
            };
            if s == i8::MIN {
                assert!(matches!(s_checked, None));
            } else {
                assert!(s_checked == Some(ns));
            }
        }
        Ok(())
    });
}

// std/num_tests.blood
#[test]
#[cfg(test)]
fn wrapping_neg_is_an_involution_and_additive_inverse_on_16_32_and_64_bit_integer_samples() {
    rt::testing::check(|| {
        let u16s: [u16; 9] = [0, 1, 2, 0x00ff, 0x1234, 0x7fff, 0x8000, 0xfffe, u16::MAX];
        for &raw in u16s.iter() {
            let x = std::hint::black_box::<u16>(raw);
            let nx = x.wrapping_neg();
            assert_eq!(nx, x.wrapping_neg());
            assert_eq!(nx, 0u16.wrapping_sub(x));
            assert_eq!(x.wrapping_add(nx), 0);
            assert_eq!(nx.wrapping_neg(), x);
        }
        let u32s: [u32; 9] = [
            0,
            1,
            2,
            0x0000_ffff,
            0xdead_beef,
            0x7fff_ffff,
            0x8000_0000,
            u32::MAX - 1,
            u32::MAX,
        ];
        for &raw in u32s.iter() {
            let x = std::hint::black_box::<u32>(raw);
            let nx = x.wrapping_neg();
            assert_eq!(nx, x.wrapping_neg());
            assert_eq!(nx, 0u32.wrapping_sub(x));
            assert_eq!(x.wrapping_add(nx), 0);
            assert_eq!(nx.wrapping_neg(), x);
        }
        let u64s: [u64; 9] = [
            0,
            1,
            2,
            0x0000_0000_ffff_ffff,
            0x0123_4567_89ab_cdef,
            0x7fff_ffff_ffff_ffff,
            0x8000_0000_0000_0000,
            u64::MAX - 1,
            u64::MAX,
        ];
        for &raw in u64s.iter() {
            let x = std::hint::black_box::<u64>(raw);
            let nx = x.wrapping_neg();
            assert_eq!(nx, x.wrapping_neg());
            assert_eq!(nx, 0u64.wrapping_sub(x));
            assert_eq!(x.wrapping_add(nx), 0);
            assert_eq!(nx.wrapping_neg(), x);
        }
        let i16s: [i16; 9] = [i16::MIN, i16::MIN + 1, -0x1234, -2, -1, 0, 1, 2, i16::MAX];
        for &raw in i16s.iter() {
            let x = std::hint::black_box::<i16>(raw);
            let nx = x.wrapping_neg();
            assert_eq!(nx, x.wrapping_neg());
            assert_eq!(nx, 0i16.wrapping_sub(x));
            assert_eq!(x.wrapping_add(nx), 0);
            assert_eq!(nx.wrapping_neg(), x);
        }
        let i32s: [i32; 9] = [
            i32::MIN,
            i32::MIN + 1,
            -0x1234_5678,
            -2,
            -1,
            0,
            1,
            2,
            i32::MAX,
        ];
        for &raw in i32s.iter() {
            let x = std::hint::black_box::<i32>(raw);
            let nx = x.wrapping_neg();
            assert_eq!(nx, x.wrapping_neg());
            assert_eq!(nx, 0i32.wrapping_sub(x));
            assert_eq!(x.wrapping_add(nx), 0);
            assert_eq!(nx.wrapping_neg(), x);
        }
        let i64s: [i64; 9] = [
            i64::MIN,
            i64::MIN + 1,
            -0x0123_4567_89ab_cdef,
            -2,
            -1,
            0,
            1,
            2,
            i64::MAX,
        ];
        for &raw in i64s.iter() {
            let x = std::hint::black_box::<i64>(raw);
            let nx = x.wrapping_neg();
            assert_eq!(nx, x.wrapping_neg());
            assert_eq!(nx, 0i64.wrapping_sub(x));
            assert_eq!(x.wrapping_add(nx), 0);
            assert_eq!(nx.wrapping_neg(), x);
        }
        Ok(())
    });
}

// std/num_tests.blood
#[test]
#[cfg(test)]
fn hash_for_u64_f32_f64_and_ord_for_str_perform_zero_heap_allocations() {
    rt::testing::check(|| {
        assert_eq!(
            rt::num_tests::hash_zero_alloc(&std::hint::black_box::<u64>(0)),
            0
        );
        let sample_u64 = std::hint::black_box::<u64>(0x0123_4567_89ab_cdef);
        assert_eq!(
            rt::num_tests::hash_zero_alloc(&sample_u64),
            0x0123_4567_89ab_cdef
        );
        assert_eq!(
            rt::num_tests::hash_zero_alloc(&std::hint::black_box::<u64>(u64::MAX)),
            u64::MAX
        );
        let f32_pos_zero = std::hint::black_box::<f32>(f32::from_bits(0));
        let f32_neg_zero = std::hint::black_box::<f32>(f32::from_bits(0x8000_0000));
        let f32_one_point_five = std::hint::black_box::<f32>(f32::from_bits(0x3fc0_0000));
        let f32_nan_a = std::hint::black_box::<f32>(f32::from_bits(0x7fc0_0001));
        let f32_nan_b = std::hint::black_box::<f32>(f32::from_bits(0xffc0_1234));
        assert_eq!(rt::num_tests::hash_zero_alloc(&f32_pos_zero), 0);
        assert_eq!(rt::num_tests::hash_zero_alloc(&f32_neg_zero), 0);
        assert_eq!(
            rt::num_tests::hash_zero_alloc(&f32_one_point_five),
            0x3fc0_0000
        );
        assert_eq!(rt::num_tests::hash_zero_alloc(&f32_nan_a), 0x7fc0_0000);
        assert_eq!(rt::num_tests::hash_zero_alloc(&f32_nan_b), 0x7fc0_0000);
        let f64_pos_zero = std::hint::black_box::<f64>(f64::from_bits(0));
        let f64_neg_zero = std::hint::black_box::<f64>(f64::from_bits(0x8000_0000_0000_0000));
        let f64_one = std::hint::black_box::<f64>(f64::from_bits(0x3ff0_0000_0000_0000));
        let f64_two = std::hint::black_box::<f64>(f64::from_bits(0x4000_0000_0000_0000));
        let f64_nan_a = std::hint::black_box::<f64>(f64::from_bits(0x7ff8_0000_0000_0001));
        let f64_nan_b = std::hint::black_box::<f64>(f64::from_bits(0xfff8_0000_0000_1234));
        assert_eq!(rt::num_tests::hash_zero_alloc(&f64_pos_zero), 0);
        assert_eq!(rt::num_tests::hash_zero_alloc(&f64_neg_zero), 0);
        assert_eq!(
            rt::num_tests::hash_zero_alloc(&f64_one),
            0x3ff0_0000_3ff0_0000
        );
        assert_eq!(
            rt::num_tests::hash_zero_alloc(&f64_two),
            0x4000_0000_4000_0000
        );
        assert_eq!(
            rt::num_tests::hash_zero_alloc(&f64_nan_a),
            0x7ff8_0000_7ff8_0000
        );
        assert_eq!(
            rt::num_tests::hash_zero_alloc(&f64_nan_b),
            0x7ff8_0000_7ff8_0000
        );
        let prefix = rt::text::repeat("a", 32);
        let lo = rt::str_concat(&prefix, "b");
        let lo_copy = rt::str_concat(&prefix, "b");
        let hi = rt::str_concat(&prefix, "c");
        assert!(rt::num_tests::cmp_str_zero_alloc("", "") == Ordering::Equal);
        assert!(rt::num_tests::cmp_str_zero_alloc("", &prefix) == Ordering::Less);
        assert!(rt::num_tests::cmp_str_zero_alloc(&prefix, &lo) == Ordering::Less);
        assert!(rt::num_tests::cmp_str_zero_alloc(&lo, &lo_copy) == Ordering::Equal);
        assert!(rt::num_tests::cmp_str_zero_alloc(&lo, &hi) == Ordering::Less);
        assert!(rt::num_tests::cmp_str_zero_alloc(&hi, &lo) == Ordering::Greater);
        Ok(())
    });
}

// std/num_tests.blood
#[test]
#[cfg(test)]
fn unit_implements_eq_ord_hash_and_default() {
    rt::testing::check(|| {
        let a = ();
        let b = Default::default();
        assert!(a == b);
        assert!(a == b);
        assert!(!(a != b));
        assert!(a.cmp(&b) == Ordering::Equal);
        assert!(
            !({
                let _ = a;
                false
            })
        );
        assert!(a <= b);
        assert!(a >= b);
        assert!(!(a < b));
        assert!(!(a > b));
        assert_eq!(rt::Hash::hash(&a), 0);
        assert_eq!(rt::num_tests::hash_zero_alloc(&a), 0);
        let some_unit = Some(());
        let none_unit: Option<()> = None;
        assert!(some_unit == Some(()));
        assert!(some_unit != none_unit);
        assert!(((), 1u64) == ((), 1));
        assert!(((), 1u64) < ((), 2));
        let units: Vec<()> = vec![(), ()];
        assert!(units == vec![(), ()]);
        let mut map: Map<(), u64> = rt::Map::new();
        map.insert((), 7);
        assert_eq!(map.get(&())?, 7);
        let d: UnitBox = Default::default();
        let e = UnitBox { unit: (), tag: 0 };
        let f = UnitBox { unit: (), tag: 1 };
        assert!(d == e);
        assert!(d != f);
        assert!(d.cmp(&e) == Ordering::Equal);
        assert!(d.cmp(&f) == Ordering::Less);
        assert_eq!(rt::Hash::hash(&d), rt::Hash::hash(&e));
        Ok(())
    });
}

// std/num_tests.blood
#[test]
#[cfg(test)]
fn isqrt_and_checked_saturating_arithmetic_evaluate_in_const() {
    rt::testing::check(|| {
        assert!((*rt::num_tests::CONST_ISQRT_OK));
        assert!((*rt::num_tests::CONST_CHECKED_SAT_OK));
        Ok(())
    });
}

// std/num_tests.blood
#[test]
#[cfg(test)]
fn u8_and_u16_isqrt_are_exact_for_every_value() {
    rt::testing::check(|| {
        for n in 0u32..256 {
            let r = rt::u8_::isqrt((n as u8)) as u32;
            assert!(r * r <= n);
            assert!((r + 1) * (r + 1) > n);
        }
        for n in 0u32..65536 {
            let r = rt::u16_::isqrt((n as u16)) as u32;
            assert!(r * r <= n);
            assert!((r + 1) * (r + 1) > n);
        }
        Ok(())
    });
}

// std/num_tests.blood
#[test]
#[cfg(test)]
fn u32_and_u64_isqrt_match_square_and_power_of_two_boundaries() {
    rt::testing::check(|| {
        assert_eq!(rt::u32_::isqrt(0u32), 0);
        assert_eq!(rt::u32_::isqrt(1u32), 1);
        assert_eq!(rt::u32_::isqrt(3u32), 1);
        assert_eq!(rt::u32_::isqrt(4u32), 2);
        assert_eq!(rt::u32_::isqrt((65535u32 * 65535 - 1)), 65534);
        assert_eq!(rt::u32_::isqrt((65535u32 * 65535)), 65535);
        assert_eq!(rt::u32_::isqrt(u32::MAX), 65535);
        let roots: [u64; 10] = [
            1,
            2,
            3,
            15,
            255,
            65535,
            65536,
            0x7fff_ffff,
            0x8000_0000,
            0xffff_ffff,
        ];
        for &k in roots.iter() {
            let sq = k * k;
            assert_eq!(rt::u64_::isqrt((sq - 1)), k - 1);
            assert_eq!(rt::u64_::isqrt(sq), k);
            assert_eq!(rt::u64_::isqrt((sq + 1)), k);
        }
        assert_eq!(rt::u64_::isqrt(0u64), 0);
        assert_eq!(rt::u64_::isqrt((u64::MAX - 1)), 0xffff_ffff);
        assert_eq!(rt::u64_::isqrt(u64::MAX), 0xffff_ffff);
        for sh in 0u64..64 {
            let p = 1u64 << sh;
            let vals: [u64; 3] = [p - 1, p, p.saturating_add(1)];
            for &n in vals.iter() {
                let r = rt::u64_::isqrt(n);
                assert_eq!(mul_hi(r, r), 0);
                assert!(r.wrapping_mul(r) <= n);
                if r < 0xffff_ffff {
                    assert!((r + 1) * (r + 1) > n);
                }
            }
        }
        Ok(())
    });
}

// std/num_tests.blood
#[test]
#[cfg(test)]
fn checked_add_and_sub_and_i64_saturating_add_handle_boundaries() {
    rt::testing::check(|| {
        assert_eq!(
            std::hint::black_box::<u8>(u8::MAX)
                .checked_add(0)
                .ok_or(Overflow {})
                .unwrap_or(0),
            u8::MAX
        );
        assert!(
            std::hint::black_box::<u8>(u8::MAX)
                .checked_add(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<u8>(0)
                .checked_sub(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<u16>(u16::MAX)
                .checked_add(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<u16>(0)
                .checked_sub(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<u32>(u32::MAX)
                .checked_add(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<u32>(0)
                .checked_sub(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<u64>(u64::MAX)
                .checked_add(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<u64>(0)
                .checked_sub(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i8>(i8::MAX)
                .checked_add(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i8>(i8::MIN)
                .checked_add(-1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i8>(i8::MIN)
                .checked_sub(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i8>(i8::MAX)
                .checked_sub(-1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert_eq!(
            std::hint::black_box::<i8>(i8::MIN)
                .checked_sub(-1)
                .ok_or(Overflow {})
                .unwrap_or(0),
            -127
        );
        assert_eq!(
            std::hint::black_box::<i8>(i8::MAX)
                .checked_add(-1)
                .ok_or(Overflow {})
                .unwrap_or(0),
            126
        );
        assert!(
            std::hint::black_box::<i16>(i16::MAX)
                .checked_add(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i16>(i16::MIN)
                .checked_add(-1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i16>(i16::MIN)
                .checked_sub(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i16>(i16::MAX)
                .checked_sub(-1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert_eq!(
            std::hint::black_box::<i16>(i16::MIN)
                .checked_sub(-1)
                .ok_or(Overflow {})
                .unwrap_or(0),
            i16::MIN + 1
        );
        assert_eq!(
            std::hint::black_box::<i16>(i16::MAX)
                .checked_add(-1)
                .ok_or(Overflow {})
                .unwrap_or(0),
            i16::MAX - 1
        );
        assert!(
            std::hint::black_box::<i32>(i32::MAX)
                .checked_add(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i32>(i32::MIN)
                .checked_add(-1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i32>(i32::MIN)
                .checked_sub(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i32>(i32::MAX)
                .checked_sub(-1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert_eq!(
            std::hint::black_box::<i32>(i32::MIN)
                .checked_sub(-1)
                .ok_or(Overflow {})
                .unwrap_or(0),
            i32::MIN + 1
        );
        assert_eq!(
            std::hint::black_box::<i32>(i32::MAX)
                .checked_add(-1)
                .ok_or(Overflow {})
                .unwrap_or(0),
            i32::MAX - 1
        );
        assert!(
            std::hint::black_box::<i64>(i64::MAX)
                .checked_add(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i64>(i64::MIN)
                .checked_add(-1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert_eq!(
            std::hint::black_box::<i64>(i64::MIN)
                .checked_add(i64::MAX)
                .ok_or(Overflow {})
                .unwrap_or(0),
            -1
        );
        assert!(
            std::hint::black_box::<i64>(i64::MIN)
                .checked_sub(1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert!(
            std::hint::black_box::<i64>(i64::MAX)
                .checked_sub(-1)
                .ok_or(Overflow {})
                .is_err()
        );
        assert_eq!(
            std::hint::black_box::<i64>(i64::MIN)
                .checked_sub(i64::MIN)
                .ok_or(Overflow {})
                .unwrap_or(1),
            0
        );
        assert_eq!(
            std::hint::black_box::<i64>(i64::MAX).saturating_add(i64::MAX),
            i64::MAX
        );
        assert_eq!(
            std::hint::black_box::<i64>(i64::MIN).saturating_add(i64::MIN),
            i64::MIN
        );
        Ok(())
    });
}
