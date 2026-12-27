//! Translated from `std.tests.num`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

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
        let mut map = rt::Map::<(), u64>::new();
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
